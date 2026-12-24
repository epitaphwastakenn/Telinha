use super::*;
use crate::types::RoomEvent;
use anyhow::bail;
use std::sync::{Arc, Mutex};
use futures_util::{SinkExt, StreamExt};
use proptest::prelude::*;
use std::time::Duration;
use tokio::{io::DuplexStream, sync::{mpsc, watch}, time::{Instant, sleep, timeout}};
use tokio_tungstenite::tungstenite::{Message, protocol::Role};

#[derive(Clone, Debug)]
enum Round {
    Refuse,
    NeverAnswers,
    Drops { events: u8, after: u64 },
    GoesSilent { events: u8 },
    StopsReading,
}

fn rounds() -> impl Strategy<Value = Vec<Round>> {
    let round = prop_oneof![
        3 => Just(Round::Refuse),
        1 => Just(Round::NeverAnswers),
        3 => (0u8..4, 1u64..100).prop_map(|(events, after)| Round::Drops { events, after }),
        2 => (0u8..4).prop_map(|events| Round::GoesSilent { events }),
        1 => Just(Round::StopsReading)
    ];
    prop::collection::vec(round, 0..12)
}

#[derive(Clone, Debug, PartialEq)]
enum Seen {
    Attempt { resume: bool },
    Event(String),
    Reconnecting,
}

type Log = Arc<Mutex<Vec<(Instant, Seen)>>>;

fn note(log: &Log, seen: Seen) {
    log.lock().unwrap().push((Instant::now(), seen));
}

async fn say(socket: &mut WebSocketStream<DuplexStream>, name: &str) {
    let _ = socket.send(Message::text(format!(r#"{{"type":"{name}"}}"#))).await;
}

async fn answer_pings(socket: &mut WebSocketStream<DuplexStream>) {
    while let Some(Ok(message)) = socket.next().await {
        if message.to_text().is_ok_and(|text| text == "ping") && socket.send(Message::text("pong")).await.is_err() {
            return;
        }
    }
}

async fn serve(io: DuplexStream, round: Option<Round>, turn: usize) {
    let mut socket = WebSocketStream::from_raw_socket(io, Role::Server, None).await;
    match round {
        Some(Round::Drops { events, after }) => {
            for i in 0..events {
                say(&mut socket, &format!("{turn}.{i}")).await;
            }
            let _ = timeout(Duration::from_secs(after), answer_pings(&mut socket)).await;
        }
        Some(Round::GoesSilent { events }) => {
            for i in 0..events {
                say(&mut socket, &format!("{turn}.{i}")).await;
            }
            while let Some(Ok(_)) = socket.next().await {}
        }
        Some(_) => std::future::pending().await,
        None => {
            say(&mut socket, "back").await;
            answer_pings(&mut socket).await;
        }
    }
}

struct Sim {
    log: Log,
    outbound: mpsc::Sender<String>,
    stop: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

fn start(rounds: Vec<Round>) -> Sim {
    let log = Log::default();
    let (outbound, outbound_rx) = mpsc::channel(256);
    let (stop, stop_rx) = watch::channel(false);
    let (attempts, events) = (log.clone(), log.clone());
    let turn = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let connect = move |resume| {
        note(&attempts, Seen::Attempt { resume });
        let turn = turn.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let round = rounds.get(turn).cloned();
        async move {
            match round {
                Some(Round::Refuse) => bail!("recusado"),
                Some(Round::NeverAnswers) => std::future::pending().await,
                round => {
                    let (near, far) = tokio::io::duplex(512);
                    tokio::spawn(serve(far, round, turn));
                    Ok(WebSocketStream::from_raw_socket(near, Role::Client, None).await)
                }
            }
        }
    };
    let on_event = move |event: Result<RoomEvent, String>| {
        let kind = event.unwrap().kind;
        note(&events, if kind == "live.reconnecting" { Seen::Reconnecting } else { Seen::Event(kind) });
        true
    };
    let task = tokio::spawn(live_task(connect, outbound_rx, stop_rx, false, on_event));
    Sim { log, outbound, stop, task }
}

fn simulate(run: impl Future<Output = Result<(), TestCaseError>>) -> Result<(), TestCaseError> {
    tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap().block_on(run)
}

fn expected(rounds: &[Round]) -> Vec<Seen> {
    let mut seen = Vec::new();
    let mut resume = false;
    for (turn, round) in rounds.iter().enumerate() {
        seen.push(Seen::Attempt { resume });
        resume |= !matches!(round, Round::Refuse | Round::NeverAnswers);
        if let Round::Drops { events, .. } | Round::GoesSilent { events } = round {
            seen.extend((0..*events).map(|i| Seen::Event(format!("{turn}.{i}"))));
        }
        seen.push(Seen::Reconnecting);
    }
    seen.extend([Seen::Attempt { resume }, Seen::Event("back".into())]);
    seen
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn always_comes_back(rounds in rounds(), chatter in any::<bool>()) {
        simulate(async {
            let sim = start(rounds.clone());
            let outbound = sim.outbound.clone();
            let talking = tokio::spawn(async move {
                while chatter {
                    let _ = outbound.try_send("x".repeat(100));
                    sleep(Duration::from_secs(1)).await;
                }
            });
            sleep(Duration::from_secs(150 * (rounds.len() as u64 + 1) + 600)).await;
            talking.abort();
            let log = sim.log.lock().unwrap().clone();
            let seen: Vec<Seen> = log.iter().map(|(_, seen)| seen.clone()).collect();
            prop_assert_eq!(seen, expected(&rounds));

            let mut failures = 0;
            let mut turn = 0;
            for pair in log.windows(2) {
                let waited = (pair[1].0 - pair[0].0).as_secs();
                match (&pair[0].1, &pair[1].1) {
                    (Seen::Reconnecting, Seen::Attempt { .. }) => {
                        failures = if matches!(rounds[turn], Round::Refuse | Round::NeverAnswers) { failures + 1 } else { 0 };
                        turn += 1;
                        prop_assert_eq!(waited, (3 * (1 + failures)).min(60));
                    }
                    (_, Seen::Reconnecting) => prop_assert!(waited <= 100, "{waited}s para notar a queda"),
                    _ => {}
                }
            }
            Ok(())
        })?;
    }

    #[test]
    fn stopping_never_hangs(rounds in rounds(), at in 0u64..400) {
        simulate(async {
            let sim = start(rounds);
            for _ in 0..at {
                let _ = sim.outbound.try_send("x".repeat(100));
                sleep(Duration::from_secs(1)).await;
            }
            sim.stop.send_replace(true);
            let ended = timeout(Duration::from_secs(13), sim.task).await;
            prop_assert!(ended.is_ok(), "a conexão continuou viva depois de parar");
            Ok(())
        })?;
    }
}
