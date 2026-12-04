use std::io::ErrorKind;
use std::net::TcpListener;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use alacritty_terminal::term::TermMode;
use anyhow::Context;
use p1_vt::keys::{Key, Mods};
use p1_vt::osc::Signal;
use p1_vt::runs;
use p1_vt::session::Session;
use serde::Deserialize;
use serde_json::json;
use tungstenite::{Error as WsError, Message};

const FRAME_INTERVAL: Duration = Duration::from_millis(16);

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ClientMessage {
    Hello { columns: u16, rows: u16 },
    Resize { columns: u16, rows: u16 },
    Key { key: String, ctrl: bool, alt: bool, shift: bool },
    Metrics { report: serde_json::Value },
}

fn dom_key(name: &str) -> Option<Key> {
    Some(match name {
        "Enter" => Key::Enter,
        "Tab" => Key::Tab,
        "Backspace" => Key::Backspace,
        "Escape" => Key::Escape,
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "ArrowLeft" => Key::Left,
        "ArrowRight" => Key::Right,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Insert" => Key::Insert,
        "Delete" => Key::Delete,
        other if other.chars().count() == 1 => Key::Char(other.chars().next()?),
        other => Key::F(other.strip_prefix('F')?.parse().ok()?),
    })
}

#[derive(Default)]
struct Stats {
    frames: u64,
    bytes: u64,
    capture_us: Vec<u64>,
}

impl Stats {
    fn report(&mut self) -> serde_json::Value {
        self.capture_us.sort_unstable();
        let pct = |p: f64| self.capture_us.get(((self.capture_us.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0);
        json!({ "framesSent": self.frames, "bytesSent": self.bytes, "captureAndEncodeUs": { "p50": pct(0.5), "p95": pct(0.95), "max": pct(1.0) } })
    }
}

fn run_scenario(session: Arc<Session>, checkpoints: Sender<String>) -> anyhow::Result<()> {
    let wait = Duration::from_secs(30);
    let checkpoint = |name: &str| {
        let _ = checkpoints.send(name.to_owned());
        thread::sleep(Duration::from_millis(400));
    };
    let finish = |command: &str| -> anyhow::Result<()> {
        let prompts = session.count(&Signal::InputStart);
        session.type_text(command)?;
        session.key(Key::Enter, Mods::NONE)?;
        session.wait_until(command, wait, |s| s.count(&Signal::InputStart) > prompts)
    };
    session.wait_until("first prompt", wait, |s| s.count(&Signal::InputStart) > 0)?;
    checkpoint("prompt");
    finish("seq 1 300000")?;
    checkpoint("seq");
    finish("cat /usr/share/dict/words")?;
    checkpoint("cat");

    let prompts = session.count(&Signal::InputStart);
    session.type_text("vim -u NONE -N /usr/share/dict/words")?;
    session.key(Key::Enter, Mods::NONE)?;
    session.wait_until("vim", wait, |s| s.mode().contains(TermMode::ALT_SCREEN))?;
    checkpoint("vim-open");
    for _ in 0..240 {
        session.key(Key::PageDown, Mods::NONE)?;
        thread::sleep(Duration::from_millis(8));
    }
    checkpoint("vim-paged");
    session.type_text(":q!")?;
    session.key(Key::Enter, Mods::NONE)?;
    session.wait_until("vim to quit", wait, |s| s.count(&Signal::InputStart) > prompts)?;

    let prompts = session.count(&Signal::InputStart);
    session.type_text("top -s 1")?;
    session.key(Key::Enter, Mods::NONE)?;
    thread::sleep(Duration::from_millis(2500));
    checkpoint("top");
    session.type_text("q")?;
    session.wait_until("top to quit", wait, |s| s.count(&Signal::InputStart) > prompts)?;
    checkpoint("done");
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let scenario = std::env::var_os("MOZAIC_P4_SCENARIO").is_some();
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../out");
    std::fs::create_dir_all(&out_dir)?;
    let listener = TcpListener::bind("127.0.0.1:7777")?;
    println!("daemon: listening on ws://127.0.0.1:7777 (scenario: {scenario})");
    let (stream, _) = listener.accept()?;
    stream.set_nodelay(true)?;
    let mut ws = tungstenite::accept(stream).map_err(|e| anyhow::anyhow!("handshake: {e}"))?;

    let Message::Text(hello) = ws.read()? else { anyhow::bail!("expected hello") };
    let ClientMessage::Hello { columns, rows } = serde_json::from_str(&hello)? else { anyhow::bail!("expected hello") };
    ws.get_mut().set_read_timeout(Some(Duration::from_millis(1)))?;
    let session = Arc::new(Session::spawn(p1_vt::zsh_with_integration(), columns, rows)?);
    println!("daemon: zsh started at {columns}×{rows}");

    let (checkpoint_tx, checkpoints) = mpsc::channel::<String>();
    if scenario {
        let session = session.clone();
        thread::spawn(move || {
            if let Err(error) = run_scenario(session, checkpoint_tx) {
                eprintln!("daemon: scenario failed: {error:#}");
            }
        });
    }

    let mut stats = Stats::default();
    let mut next_frame = Instant::now();
    let mut last_cursor = None;
    loop {
        match ws.read() {
            Ok(Message::Text(text)) => match serde_json::from_str::<ClientMessage>(&text).context("client message")? {
                ClientMessage::Key { key, ctrl, alt, shift } => {
                    if let Some(key) = dom_key(&key) {
                        session.key(key, Mods { ctrl, alt, shift })?;
                    }
                }
                ClientMessage::Resize { columns, rows } => session.resize(columns, rows)?,
                ClientMessage::Metrics { report } => {
                    let summary = json!({ "renderer": report, "daemon": stats.report() });
                    std::fs::write(out_dir.join("metrics.json"), serde_json::to_string_pretty(&summary)?)?;
                    println!("daemon: metrics written to out/metrics.json");
                }
                ClientMessage::Hello { .. } => {}
            },
            Ok(Message::Close(_)) | Err(WsError::ConnectionClosed | WsError::AlreadyClosed) => break,
            Ok(_) => {}
            Err(WsError::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(e.into()),
        }
        while let Ok(name) = checkpoints.try_recv() {
            ws.send(Message::Text(json!({ "type": "checkpoint", "name": name }).to_string().into()))?;
        }
        let now = Instant::now();
        if now >= next_frame {
            next_frame = (next_frame + FRAME_INTERVAL).max(now);
            let started = Instant::now();
            let frame = session.frame();
            let cursor = Some((frame.cursor_line, frame.cursor_column, frame.cursor_visible));
            if frame.full || !frame.lines.is_empty() || cursor != last_cursor {
                last_cursor = cursor;
                let bytes = runs::encode(&frame);
                stats.capture_us.push(started.elapsed().as_micros() as u64);
                stats.frames += 1;
                stats.bytes += bytes.len() as u64;
                ws.send(Message::Binary(bytes.into()))?;
            }
        }
    }
    println!("daemon: client disconnected");
    Ok(())
}
