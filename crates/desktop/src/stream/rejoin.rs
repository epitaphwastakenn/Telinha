use super::*;
use sealscreen_engine::realtime::Publisher;

const patience: Duration = Duration::from_secs(5 * 60);
const firstTries: u32 = 3;
const attemptLimit: Duration = Duration::from_secs(75);

type Attempt = anyhow::Result<Publisher>;

pub(super) enum Line {
    Steady,
    Dropped,
    Down,
    Recovered,
    Fresh(Box<Publisher>),
}

pub(super) struct Rejoin {
    since: Instant,
    tries: u32,
    refusals: u32,
    next: Instant,
    attempt: Option<(Instant, crossbeam_channel::Receiver<Attempt>)>,
}

pub(super) fn refused(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    ["(HTTP 401)", "(HTTP 403)", "(HTTP 404)"].iter().any(|code| text.contains(code))
}

fn backoff(tries: u32) -> Duration {
    Duration::from_millis([500, 1_000, 2_000, 4_000].get(tries as usize).copied().unwrap_or(5_000))
}

pub(super) fn first_connection(connect: impl Fn() -> Attempt) -> Attempt {
    let mut tries = 0;
    loop {
        match connect() {
            Err(error) if tries + 1 < firstTries && !refused(&error) => {
                stream_log(&format!("não conectou, tentando de novo: {error:#}"));
                thread::sleep(backoff(tries));
                tries += 1;
            }
            result => return result,
        }
    }
}

impl Rejoin {
    fn new() -> Self {
        Self { since: Instant::now(), tries: 0, refusals: 0, next: Instant::now(), attempt: None }
    }

    pub fn step(slot: &mut Option<Self>, publisher: &Publisher, broken: bool, connect: impl FnOnce() -> Attempt + Send + 'static) -> anyhow::Result<Line> {
        let Some(rejoin) = slot else {
            if !broken && !publisher.lost() {
                return Ok(Line::Steady);
            }
            stream_log(&format!("a conexão caiu ({}), reconectando", publisher.state()));
            *slot = Some(Self::new());
            return Ok(Line::Dropped);
        };
        let healthy = !broken && publisher.connected();
        let Some((asked_at, attempt)) = &rejoin.attempt else {
            if healthy {
                stream_log(&format!("a conexão voltou sozinha em {:.1} s", rejoin.since.elapsed().as_secs_f32()));
                *slot = None;
                return Ok(Line::Recovered);
            }
            if Instant::now() >= rejoin.next {
                let (tx, rx) = bounded(1);
                thread::spawn(move || {
                    if let Err(crossbeam_channel::SendError(Ok(late))) = tx.send(connect()) {
                        let _ = late.retire();
                    }
                });
                rejoin.attempt = Some((Instant::now(), rx));
            }
            return Ok(Line::Down);
        };
        let result = match attempt.try_recv() {
            Ok(result) => result,
            Err(crossbeam_channel::TryRecvError::Empty) if asked_at.elapsed() < attemptLimit => return Ok(Line::Down),
            Err(crossbeam_channel::TryRecvError::Empty) => Err(anyhow::anyhow!("a tentativa não terminou a tempo")),
            Err(crossbeam_channel::TryRecvError::Disconnected) => Err(anyhow::anyhow!("a tentativa foi interrompida")),
        };
        match result {
            Ok(fresh) if healthy => {
                stream_log("a conexão antiga voltou antes da nova");
                thread::spawn(move || fresh.retire());
                *slot = None;
                Ok(Line::Recovered)
            }
            Ok(fresh) => {
                stream_log(&format!("reconectado em {:.1} s, {} tentativas", rejoin.since.elapsed().as_secs_f32(), rejoin.tries + 1));
                *slot = None;
                Ok(Line::Fresh(Box::new(fresh)))
            }
            Err(error) => {
                stream_log(&format!("não reconectou: {error:#}"));
                rejoin.refusals = if refused(&error) { rejoin.refusals + 1 } else { 0 };
                if rejoin.refusals >= 2 || rejoin.since.elapsed() >= patience {
                    return Err(error.context("a conexão caiu e não voltou"));
                }
                rejoin.next = Instant::now() + backoff(rejoin.tries);
                (rejoin.tries, rejoin.attempt) = (rejoin.tries + 1, None);
                Ok(Line::Down)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_answers_that_will_not_change_count_as_refusals() {
        assert!(refused(&anyhow::anyhow!("sem acesso ao grupo (HTTP 403)").context("falha ao conectar")));
        assert!(!refused(&anyhow::anyhow!("erro interno (HTTP 500)")));
        assert!(!refused(&anyhow::anyhow!("limite (HTTP 429)")));
        assert!(!refused(&anyhow::anyhow!("tempo esgotado")));
    }

    #[test]
    fn tries_get_further_apart_and_stay_frequent() {
        let waits: Vec<u128> = (0..8).map(|tries| backoff(tries).as_millis()).collect();
        assert!(waits.windows(2).all(|pair| pair[0] <= pair[1]));
        assert_eq!(waits[7], 5_000);
    }
}
