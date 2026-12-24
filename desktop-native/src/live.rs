//! Live updates: Supabase Realtime over a websocket (the Phoenix protocol), the same private
//! channel the website joins in `server/lib/client.ts` `connectLive`. Payloads only say *what*
//! changed (never message text); the app fetches details through the API.
//!
//! One thread, blocking reads with a timeout: it wakes for a frame or every few seconds to send the
//! heartbeat, so it costs nothing while idle. Reconnects by itself and then says "reconnected" so
//! the app can catch up on what it missed.

use serde_json::{Value, json};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

#[derive(Debug, Clone)]
pub struct LiveEvent {
    pub event: String,
    pub payload: Value,
}

impl LiveEvent {
    pub fn str(&self, k: &str) -> Option<&str> {
        self.payload.get(k).and_then(|v| v.as_str())
    }
    pub fn bool(&self, k: &str) -> bool {
        self.payload.get(k).and_then(|v| v.as_bool()).unwrap_or(false)
    }
}

pub struct Live {
    stop: Arc<AtomicBool>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

const HEARTBEAT: Duration = Duration::from_secs(25);

impl Live {
    /// Join `realtime:<inbox>`; every broadcast goes to `on_event` (from the live thread).
    pub fn start(url: &str, key: &str, inbox: &str, on_event: impl Fn(LiveEvent) + Send + 'static) -> Live {
        let stop = Arc::new(AtomicBool::new(false));
        // testing: JACE_REALTIME_URL points at a local realtime server (only with JACE_API_BASE)
        let (url, key) = match std::env::var("JACE_REALTIME_URL") {
            Ok(u) if std::env::var_os("JACE_API_BASE").is_some() => (u, if key.is_empty() { "test" } else { key }),
            _ => (url.to_string(), key),
        };
        if url.is_empty() || key.is_empty() || inbox.is_empty() {
            return Live { stop };
        }
        let base = url.trim_end_matches('/').replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
        let ws_url = format!("{base}/realtime/v1/websocket?apikey={}&vsn=1.0.0", crate::api::enc(key));
        let topic = format!("realtime:{inbox}");
        let s = stop.clone();
        std::thread::Builder::new()
            .name("live".into())
            .spawn(move || {
                let mut first = true;
                let mut backoff = 1u64;
                while !s.load(Ordering::Relaxed) {
                    let started = Instant::now();
                    match run(&ws_url, &topic, &s, &on_event, first) {
                        Ok(()) => {}
                        Err(e) => eprintln!("live: {e}"),
                    }
                    first = false;
                    if s.load(Ordering::Relaxed) {
                        break;
                    }
                    // connected for a while: retry soon; failing straight away: back off (up to 60 s)
                    if started.elapsed() > Duration::from_secs(60) {
                        backoff = 1;
                    }
                    std::thread::sleep(Duration::from_secs(backoff));
                    backoff = (backoff * 2).min(60);
                }
            })
            .ok();
        Live { stop }
    }
}

fn set_timeout(ws: &WebSocket<MaybeTlsStream<TcpStream>>, d: Duration) {
    let sock: &TcpStream = match ws.get_ref() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::Rustls(s) => &s.sock,
        _ => return,
    };
    let _ = sock.set_read_timeout(Some(d));
    let _ = sock.set_nodelay(true);
}

fn run(url: &str, topic: &str, stop: &AtomicBool, on_event: &impl Fn(LiveEvent), first: bool) -> Result<(), String> {
    let (mut ws, _) = tungstenite::connect(url).map_err(|e| format!("connect: {e}"))?;
    set_timeout(&ws, Duration::from_secs(5));
    let mut r = 1u64;
    let mut send = |ws: &mut WebSocket<MaybeTlsStream<TcpStream>>, topic: &str, event: &str, payload: Value| {
        r += 1;
        let msg = json!({ "topic": topic, "event": event, "payload": payload, "ref": r.to_string(), "join_ref": "1" });
        ws.send(Message::text(msg.to_string()))
    };
    let join = json!({ "config": { "broadcast": { "ack": false, "self": false }, "presence": { "key": "" }, "private": false } });
    send(&mut ws, topic, "phx_join", join).map_err(|e| format!("join: {e}"))?;
    let mut beat = Instant::now();
    let mut joined = false;
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = ws.close(None);
            return Ok(());
        }
        if beat.elapsed() >= HEARTBEAT {
            send(&mut ws, "phoenix", "heartbeat", json!({})).map_err(|e| format!("heartbeat: {e}"))?;
            beat = Instant::now();
        }
        match ws.read() {
            Ok(Message::Text(text)) => {
                let Ok(obj) = serde_json::from_str::<Value>(text.as_str()) else { continue };
                let event = obj.get("event").and_then(|e| e.as_str()).unwrap_or("");
                match event {
                    "broadcast" => {
                        let inner = obj.get("payload").cloned().unwrap_or(Value::Null);
                        if let Some(name) = inner.get("event").and_then(|e| e.as_str()) {
                            let payload = inner.get("payload").cloned().unwrap_or(json!({}));
                            on_event(LiveEvent { event: name.to_string(), payload });
                        }
                    }
                    "phx_reply" if !joined && obj.get("topic").and_then(|t| t.as_str()) == Some(topic) => {
                        let ok = obj.pointer("/payload/status").and_then(|s| s.as_str()) == Some("ok");
                        if !ok {
                            return Err(format!("join refused: {}", obj.pointer("/payload/response").unwrap_or(&Value::Null)));
                        }
                        joined = true;
                        if !first {
                            on_event(LiveEvent { event: "reconnected".into(), payload: json!({}) });
                        }
                    }
                    "phx_error" | "phx_close" if obj.get("topic").and_then(|t| t.as_str()) == Some(topic) => {
                        return Err(event.to_string());
                    }
                    _ => {}
                }
            }
            Ok(Message::Ping(p)) => {
                let _ = ws.send(Message::Pong(p));
            }
            Ok(Message::Close(_)) => return Err("closed by server".into()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) =>
            {
                // no frame for a while: loop round for the heartbeat / stop check
            }
            Err(e) => return Err(format!("read: {e}")),
        }
    }
}
