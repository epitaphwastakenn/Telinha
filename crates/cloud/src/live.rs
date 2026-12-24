use crate::http::tls_config;
use crate::types::RoomEvent;
use anyhow::{Context, Result, anyhow};
use std::sync::OnceLock;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_tungstenite::WebSocketStream;

type LiveSocket = WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

pub(crate) fn live_runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("telinha-live")
            .enable_io()
            .enable_time()
            .build()
            .expect("live runtime")
    })
}

async fn connect_tcp(host: &str, port: u16) -> Result<tokio::net::TcpStream> {
    let addrs = crate::net::ordered(tokio::net::lookup_host((host, port)).await?);
    let mut failure = anyhow!("endereço sem IP");
    for addr in addrs {
        match tokio::time::timeout(std::time::Duration::from_secs(6), tokio::net::TcpStream::connect(addr)).await {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) => failure = anyhow!(error),
            Err(_) => failure = anyhow!("tempo esgotado ao conectar"),
        }
    }
    Err(failure)
}

fn pokes() -> &'static tokio::sync::watch::Sender<u64> {
    static POKES: OnceLock<tokio::sync::watch::Sender<u64>> = OnceLock::new();
    POKES.get_or_init(|| tokio::sync::watch::channel(0).0)
}

pub fn poke_passive() {
    pokes().send_modify(|count| *count += 1);
}

pub(crate) async fn open_live_socket(url: &str, token: &str, resume: bool, passive: bool) -> Result<LiveSocket> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = url.into_client_request()?;
    request.headers_mut().insert(tungstenite::http::header::AUTHORIZATION, format!("Bearer {token}").parse()?);
    if resume {
        request.headers_mut().insert("x-resume", "1".parse()?);
    }
    if passive {
        request.headers_mut().insert("x-passive", "1".parse()?);
    }
    let uri = request.uri();
    let tls = uri.scheme_str() == Some("wss");
    let host = uri.host().context("endereço sem host")?.trim_matches(['[', ']']).to_string();
    let port = uri.port_u16().unwrap_or(if tls { 443 } else { 80 });
    let stream = connect_tcp(&host, port).await?;
    stream.set_nodelay(true)?;
    let connector = if tls {
        tokio_tungstenite::Connector::Rustls(tokio::task::spawn_blocking(tls_config).await??)
    } else {
        tokio_tungstenite::Connector::Plain
    };
    let (socket, _) = tokio_tungstenite::client_async_tls_with_config(request, stream, None, Some(connector))
        .await
        .map_err(|error| anyhow!("{error}"))?;
    Ok(socket)
}

async fn stopped(stop: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        if *stop.borrow_and_update() {
            return;
        }
        if stop.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

async fn close_live_socket<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>) {
    use futures_util::StreamExt;
    let handshake = async {
        if socket.close(None).await.is_ok() {
            while let Some(Ok(_)) = socket.next().await {}
        }
    };
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), handshake).await;
}

async fn send_live<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>, text: String) -> bool {
    use futures_util::SinkExt;
    let sending = socket.send(tokio_tungstenite::tungstenite::Message::text(text));
    matches!(tokio::time::timeout(std::time::Duration::from_secs(10), sending).await, Ok(Ok(())))
}

pub(crate) async fn live_task<S: AsyncRead + AsyncWrite + Unpin, F: Future<Output = Result<WebSocketStream<S>>>>(
    connect: impl Fn(bool) -> F,
    mut outbound: tokio::sync::mpsc::Receiver<String>,
    mut stop: tokio::sync::watch::Receiver<bool>,
    passive: bool,
    on_event: impl Fn(Result<RoomEvent, String>) -> bool + Send + Sync + 'static,
) {
    use futures_util::StreamExt;
    use std::time::Duration;
    use tokio_tungstenite::tungstenite::Message;
    let mut resume = false;
    let mut failures: u32 = 0;
    let mut outbound_open = true;
    let mut poke = pokes().subscribe();
    loop {
        let connected = tokio::select! {
            biased;
            _ = stopped(&mut stop) => return,
            result = tokio::time::timeout(Duration::from_secs(20), connect(resume)) => {
                result.map_err(|_| anyhow!("tempo esgotado")).and_then(|result| result)
            }
        };
        match connected {
            Ok(mut socket) => {
                while outbound.try_recv().is_ok() {}
                resume = true;
                failures = 0;
                let period = Duration::from_secs(if passive { 240 } else { 15 });
                let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
                ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                let mut answer: Option<tokio::time::Instant> = None;
                poke.borrow_and_update();
                loop {
                    tokio::select! {
                        biased;
                        _ = stopped(&mut stop) => {
                            close_live_socket(&mut socket).await;
                            return;
                        }
                        payload = outbound.recv(), if outbound_open => match payload {
                            Some(payload) => {
                                if !send_live(&mut socket, payload).await {
                                    break;
                                }
                            }
                            None => outbound_open = false,
                        },
                        message = socket.next() => match message {
                            Some(Ok(Message::Text(text))) => {
                                answer = None;
                                if text == "pong" {
                                    continue;
                                }
                                if let Ok(event) = serde_json::from_str(&text) {
                                    if !on_event(Ok(event)) {
                                        close_live_socket(&mut socket).await;
                                        return;
                                    }
                                }
                            }
                            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                            Some(Ok(_)) => {}
                        },
                        _ = ping.tick() => {
                            if !send_live(&mut socket, "ping".into()).await {
                                break;
                            }
                            answer.get_or_insert(tokio::time::Instant::now() + Duration::from_secs(if passive { 20 } else { 40 }));
                        }
                        changed = poke.changed(), if passive => {
                            if changed.is_err() || !send_live(&mut socket, "ping".into()).await {
                                break;
                            }
                            answer.get_or_insert(tokio::time::Instant::now() + Duration::from_secs(20));
                        }
                        _ = tokio::time::sleep_until(answer.unwrap_or_else(tokio::time::Instant::now)), if answer.is_some() => break,
                    }
                }
            }
            Err(_) => failures += 1,
        }
        if !on_event(Ok(RoomEvent { kind: "live.reconnecting".into(), ..Default::default() })) {
            return;
        }
        let delay = Duration::from_secs(3u64.saturating_mul(1 + failures as u64).min(60));
        tokio::select! {
            biased;
            _ = stopped(&mut stop) => return,
            _ = tokio::time::sleep(delay) => {}
            _ = poke.changed(), if passive => {}
        }
    }
}

/// A room's live connection, run as a task on one shared runtime thread. Dropping it
/// (or `stop`) closes the socket at once; `detach` lets it run until its callback
/// returns `false`.
pub struct LiveRoomHandle {
    pub(crate) outbound: tokio::sync::mpsc::Sender<String>,
    pub(crate) stop: Option<tokio::sync::watch::Sender<bool>>,
}

impl LiveRoomHandle {
    pub fn send(&self, payload: String) -> bool {
        self.outbound.try_send(payload).is_ok()
    }

    pub fn stop(&self) {
        if let Some(stop) = &self.stop {
            stop.send_replace(true);
        }
    }

    pub fn detach(mut self) {
        self.stop = None;
    }
}

impl Drop for LiveRoomHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod simulation;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Api;

    #[test]
    fn live_room_sends_receives_resumes_and_stops() {
        use futures_util::{SinkExt, StreamExt};
        use std::time::Duration;
        use tokio_tungstenite::tungstenite::{Message, handshake::server::{Request, Response}};
        let listener = live_runtime().block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (seen_tx, seen) = std::sync::mpsc::channel::<String>();
        live_runtime().spawn(async move {
            for round in 0..2 {
                let (stream, _) = listener.accept().await.unwrap();
                let header = seen_tx.clone();
                let mut socket = tokio_tungstenite::accept_hdr_async(stream, move |request: &Request, response: Response| {
                    let resume = request.headers().get("x-resume").is_some();
                    let _ = header.send(format!("resume={resume}"));
                    Ok(response)
                })
                .await
                .unwrap();
                if round == 0 {
                    socket.send(Message::text(r#"{"type":"member.online","user_id":"u1"}"#)).await.unwrap();
                    let Some(Ok(Message::Text(text))) = socket.next().await else { panic!() };
                    let _ = seen_tx.send(text.to_string());
                    socket.close(None).await.unwrap();
                } else {
                    socket.send(Message::text(r#"{"type":"member.offline","user_id":"u1"}"#)).await.unwrap();
                    while let Some(Ok(message)) = socket.next().await {
                        if message.is_close() {
                            let _ = seen_tx.send("closed".into());
                            break;
                        }
                    }
                }
            }
        });
        let api = Api { base: format!("http://127.0.0.1:{port}"), token: Some("t".into()) };
        let (event_tx, events) = std::sync::mpsc::channel::<String>();
        let handle = api
            .spawn_live_room("g", move |event| {
                let _ = event_tx.send(event.map(|event| event.kind).unwrap_or_default());
                true
            })
            .unwrap();
        let wait = Duration::from_secs(10);
        assert_eq!(seen.recv_timeout(wait).unwrap(), "resume=false");
        assert_eq!(events.recv_timeout(wait).unwrap(), "member.online");
        assert!(handle.send("hello".into()));
        assert_eq!(seen.recv_timeout(wait).unwrap(), "hello");
        assert_eq!(events.recv_timeout(wait).unwrap(), "live.reconnecting");
        assert_eq!(seen.recv_timeout(wait).unwrap(), "resume=true");
        assert_eq!(events.recv_timeout(wait).unwrap(), "member.offline");
        drop(handle);
        assert_eq!(seen.recv_timeout(wait).unwrap(), "closed");
    }
}
