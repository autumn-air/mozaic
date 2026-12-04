use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command as Process, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::bail;
use serde_json::{Value, json};
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

wasmtime::component::bindgen!({ world: "reactor", path: "../wit" });

use mozaic::p9::host::Command;

const FUEL: u64 = 5_000_000_000;
const IDLE: Duration = Duration::from_secs(3);
const DEADLINE: Duration = Duration::from_secs(180);
const FIRST_PROMPT: &str = "Reply with exactly one word: pong";
const SECOND_PROMPT: &str = "Write a 400-word story about a lighthouse keeper.";

enum Incoming {
    Output(u32, Vec<u8>),
    Exited(u32),
}

struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    children: Vec<(Child, Option<ChildStdin>)>,
    incoming: Sender<Incoming>,
    emitted: Vec<(String, Value)>,
    transcript: File,
    started: Instant,
    env: Vec<(String, String)>,
    stderr_log: PathBuf,
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl State {
    fn record(&mut self, direction: &str, kind: &str, payload: Value) {
        let entry = json!({ "ms": self.started.elapsed().as_millis() as u64, "dir": direction, "kind": kind, "payload": payload });
        drop(writeln!(self.transcript, "{entry}"));
    }

    fn stop_children(&mut self) {
        for (child, _) in &mut self.children {
            drop(child.kill());
        }
    }
}

impl mozaic::p9::messages::Host for State {}

impl mozaic::p9::host::Host for State {
    fn spawn(&mut self, command: Command) -> u32 {
        let id = u32::try_from(self.children.len()).unwrap_or(u32::MAX);
        let spawned = Process::new(&command.program)
            .args(&command.args)
            .current_dir(&command.cwd)
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(&self.stderr_log).map_or_else(|_| Stdio::null(), Stdio::from))
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                println!("[host] couldn't spawn {}: {error}", command.program);
                drop(self.incoming.send(Incoming::Exited(id)));
                return id;
            }
        };
        let stdin = child.stdin.take();
        if let Some(mut stdout) = child.stdout.take() {
            let incoming = self.incoming.clone();
            thread::spawn(move || {
                let mut buffer = [0_u8; 8192];
                while let Ok(read @ 1..) = stdout.read(&mut buffer) {
                    if incoming.send(Incoming::Output(id, buffer[..read].to_vec())).is_err() {
                        return;
                    }
                }
                drop(incoming.send(Incoming::Exited(id)));
            });
        }
        self.children.push((child, stdin));
        id
    }

    fn write(&mut self, process: u32, bytes: Vec<u8>) {
        let text = String::from_utf8_lossy(&bytes).trim_end().to_owned();
        self.record("out", "jsonrpc", serde_json::from_str(&text).unwrap_or(Value::String(text)));
        if let Some((_, Some(stdin))) = self.children.get_mut(process as usize) {
            drop(stdin.write_all(&bytes).and_then(|()| stdin.flush()));
        }
    }

    fn emit(&mut self, kind: String, payload: String) {
        let value: Value = serde_json::from_str(&payload).unwrap_or(Value::String(payload));
        match (kind.as_str(), value["sessionUpdate"].as_str()) {
            ("update", Some("agent_message_chunk")) => print!("{}", value["content"]["text"].as_str().unwrap_or("")),
            ("update", Some(other)) => println!("\n[update] {other}"),
            _ => println!("\n[{kind}] {}", truncate(&value.to_string(), 160)),
        }
        drop(std::io::stdout().flush());
        self.record("emit", &kind, value.clone());
        self.emitted.push((kind, value));
    }
}

#[derive(Default)]
struct Calls {
    by_kind: BTreeMap<&'static str, (u32, Duration, Duration, u64)>,
}

impl Calls {
    fn record(&mut self, kind: &'static str, took: Duration, fuel: u64) {
        let entry = self.by_kind.entry(kind).or_default();
        entry.0 += 1;
        entry.1 += took;
        entry.2 = entry.2.max(took);
        entry.3 = entry.3.max(fuel);
    }

    fn report(&self) {
        for (kind, (count, total, longest, fuel)) in &self.by_kind {
            println!(
                "[host] {kind}: {count} calls, {:?} average, {longest:?} longest, {fuel} fuel at most",
                *total / (*count).max(1)
            );
        }
    }
}

fn deliver(store: &mut Store<State>, reactor: &Reactor, message: Message, calls: &mut Calls) -> anyhow::Result<()> {
    let kind = match &message {
        Message::Event(_) => "event",
        Message::Output(_) => "output",
        Message::Exited(_) => "exited",
    };
    store.set_fuel(FUEL)?;
    let started = Instant::now();
    reactor.call_handle(&mut *store, &message)?;
    calls.record(kind, started.elapsed(), FUEL - store.get_fuel()?);
    Ok(())
}

fn event(kind: &str, payload: &str) -> Message {
    Message::Event((kind.to_owned(), payload.to_owned()))
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        format!("{}…", text.chars().take(max).collect::<String>())
    }
}

fn clean_env(node: &Path) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = ["HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "SHELL", "CLAUDE_CONFIG_DIR"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok().map(|value| (key.to_owned(), value)))
        .collect();
    let node_dir = node.parent().map(|dir| dir.display().to_string()).unwrap_or_default();
    env.push(("PATH".into(), format!("{node_dir}:/usr/bin:/bin:/usr/sbin:/sbin")));
    env
}

enum Phase {
    Starting,
    First(Instant),
    Idle(Instant, u32),
    Second { sent: Instant, cancelled: Option<Instant> },
    Done,
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, guest, adapter, node, workdir] = args.as_slice() else {
        bail!("usage: host <guest.wasm> <claude-agent-acp index.js> <node> <workdir>");
    };
    let workdir = PathBuf::from(workdir).canonicalize()?;
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../out");
    std::fs::create_dir_all(&out)?;

    let mut config = Config::new();
    config.consume_fuel(true);
    let engine = Engine::new(&config)?;
    let mut linker = Linker::<State>::new(&engine);
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
    Reactor::add_to_linker::<State, HasSelf<State>>(&mut linker, |state| state)?;
    let component = Component::from_file(&engine, guest)?;
    let (incoming, receiver) = mpsc::channel();
    let state = State {
        wasi: WasiCtx::builder().inherit_stderr().build(),
        table: ResourceTable::new(),
        children: Vec::new(),
        incoming,
        emitted: Vec::new(),
        transcript: File::create(out.join("transcript.jsonl"))?,
        started: Instant::now(),
        env: clean_env(Path::new(node)),
        stderr_log: out.join("agent-stderr.log"),
    };
    let mut store = Store::new(&engine, state);
    store.set_fuel(FUEL)?;
    let reactor = Reactor::instantiate(&mut store, &component, &linker)?;
    let mut calls = Calls::default();

    let begun = Instant::now();
    let start = json!({ "program": node, "args": [adapter], "cwd": workdir }).to_string();
    deliver(&mut store, &reactor, event("start", &start), &mut calls)?;
    let mut phase = Phase::Starting;
    let deadline = begun + DEADLINE;

    while !matches!(phase, Phase::Done) {
        let emitted = std::mem::take(&mut store.data_mut().emitted);
        for (kind, value) in emitted {
            match (kind.as_str(), &mut phase) {
                ("failed", _) => {
                    store.data_mut().stop_children();
                    bail!("the reactor failed: {value}");
                }
                ("permission-asked", _) => {
                    store.data_mut().stop_children();
                    bail!("Claude asked for permission. The probe never answers one, so it stopped here.");
                }
                ("session-ready", Phase::Starting) => {
                    println!("[host] session ready {:?} after start", begun.elapsed());
                    deliver(&mut store, &reactor, event("prompt", FIRST_PROMPT), &mut calls)?;
                    phase = Phase::First(Instant::now());
                }
                ("turn-finished", Phase::First(sent)) => {
                    println!("\n[host] first turn: {} in {:?}", value["stopReason"], sent.elapsed());
                    phase = Phase::Idle(Instant::now(), 0);
                }
                ("update", Phase::Second { sent, cancelled: cancelled @ None })
                    if value["sessionUpdate"] == "agent_message_chunk" =>
                {
                    println!("\n[host] first words of the second turn {:?} after the prompt; cancelling", sent.elapsed());
                    deliver(&mut store, &reactor, event("cancel", ""), &mut calls)?;
                    *cancelled = Some(Instant::now());
                }
                ("turn-finished", Phase::Second { cancelled, .. }) => {
                    let after = cancelled.map(|at| at.elapsed());
                    println!("\n[host] second turn: {} {after:?} after the cancel", value["stopReason"]);
                    deliver(&mut store, &reactor, event("stop", ""), &mut calls)?;
                    phase = Phase::Done;
                }
                _ => {}
            }
        }
        if matches!(phase, Phase::Done) {
            break;
        }
        let wait = match phase {
            Phase::Idle(since, _) => IDLE.saturating_sub(since.elapsed()),
            _ => deadline.saturating_duration_since(Instant::now()),
        };
        match receiver.recv_timeout(wait) {
            Ok(Incoming::Output(id, bytes)) => {
                if let Phase::Idle(_, messages) = &mut phase {
                    *messages += 1;
                }
                deliver(&mut store, &reactor, Message::Output((id, bytes)), &mut calls)?;
            }
            Ok(Incoming::Exited(id)) => deliver(&mut store, &reactor, Message::Exited((id, None)), &mut calls)?,
            Err(RecvTimeoutError::Timeout) => match phase {
                Phase::Idle(_, messages) => {
                    println!("[host] idle for {IDLE:?}: {messages} messages delivered, so no polling while nothing happens");
                    deliver(&mut store, &reactor, event("prompt", SECOND_PROMPT), &mut calls)?;
                    phase = Phase::Second { sent: Instant::now(), cancelled: None };
                }
                _ => {
                    store.data_mut().stop_children();
                    bail!("nothing finished within {DEADLINE:?}");
                }
            },
            Err(RecvTimeoutError::Disconnected) => bail!("every process ended"),
        }
    }
    store.data_mut().stop_children();
    println!("[host] done in {:?}", begun.elapsed());
    calls.report();
    Ok(())
}
