use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Context;
use serde_json::{json, Value};
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Engine, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

wasmtime::component::bindgen!({ world: "probe", path: "../wit" });

struct AgentProcess {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    pending: VecDeque<String>,
    closed: bool,
}

impl AgentProcess {
    fn spawn(program: &str, args: &[&str], cwd: &Path, stderr_log: &Path) -> anyhow::Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(stderr_log)?)
            .spawn()
            .with_context(|| format!("spawning {program}"))?;
        let stdin = child.stdin.take().context("agent stdin")?;
        let stdout = child.stdout.take().context("agent stdout")?;
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, stdin, lines, pending: VecDeque::new(), closed: false })
    }
}

struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    agent: AgentProcess,
    transcript: File,
    started: Instant,
    permissions_asked: usize,
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

impl State {
    fn record(&mut self, direction: &str, kind: &str, payload: Value) {
        let entry = json!({ "ms": self.started.elapsed().as_millis() as u64, "dir": direction, "kind": kind, "payload": payload });
        let _ = writeln!(self.transcript, "{entry}");
    }
}

impl mozaic::p2::agent_process::Host for State {
    fn write_line(&mut self, line: String) {
        self.record("out", "jsonrpc", serde_json::from_str(&line).unwrap_or(Value::String(line.clone())));
        let _ = writeln!(self.agent.stdin, "{line}");
        let _ = self.agent.stdin.flush();
    }

    fn try_read_line(&mut self) -> Option<String> {
        let line = self.agent.pending.pop_front().or_else(|| match self.agent.lines.try_recv() {
            Ok(line) => Some(line),
            Err(TryRecvError::Disconnected) => {
                self.agent.closed = true;
                None
            }
            Err(TryRecvError::Empty) => None,
        })?;
        self.record("in", "jsonrpc", serde_json::from_str(&line).unwrap_or(Value::String(line.clone())));
        Some(line)
    }

    fn wait_for_input(&mut self, timeout_ms: u32) {
        if !self.agent.pending.is_empty() {
            return;
        }
        match self.agent.lines.recv_timeout(Duration::from_millis(timeout_ms as u64)) {
            Ok(line) => self.agent.pending.push_back(line),
            Err(RecvTimeoutError::Disconnected) => self.agent.closed = true,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }

    fn closed(&mut self) -> bool {
        self.agent.closed && self.agent.pending.is_empty()
    }
}

impl mozaic::p2::bus::Host for State {
    fn emit(&mut self, kind: String, payload: String) {
        let value: Value = serde_json::from_str(&payload).unwrap_or(Value::String(payload));
        print_event(&kind, &value);
        self.record("bus", &kind, value);
    }

    fn request_permission(&mut self, payload: String) -> String {
        let request: Value = serde_json::from_str(&payload).unwrap_or_default();
        self.permissions_asked += 1;
        let options = request["options"].as_array().cloned().unwrap_or_default();
        let chosen = options
            .iter()
            .find(|o| o["kind"] == "allow_once")
            .or_else(|| options.first())
            .and_then(|o| o["optionId"].as_str())
            .unwrap_or_default()
            .to_owned();
        println!(
            "\n[permission] {} → options {:?} → choosing {chosen}",
            request["toolCall"]["title"].as_str().unwrap_or("?"),
            options.iter().map(|o| o["optionId"].as_str().unwrap_or("?")).collect::<Vec<_>>()
        );
        self.record("bus", "session/request_permission", request);
        chosen
    }
}

fn print_event(kind: &str, value: &Value) {
    match (kind, value["sessionUpdate"].as_str()) {
        ("session/update", Some("agent_message_chunk")) => print!("{}", value["content"]["text"].as_str().unwrap_or("")),
        ("session/update", Some("tool_call")) => println!("\n[tool_call] {} ({})", value["title"].as_str().unwrap_or("?"), value["status"].as_str().unwrap_or("?")),
        ("session/update", Some("tool_call_update")) => {
            let meta = &value["_meta"];
            println!(
                "\n[tool_call_update] status={} meta_keys={:?}",
                value["status"].as_str().unwrap_or("-"),
                meta.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default()
            );
        }
        ("session/update", Some(other)) => println!("\n[session/update] {other}"),
        _ => println!("[{kind}] {}", truncate(&value.to_string(), 160)),
    }
    let _ = std::io::stdout().flush();
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max { text.to_owned() } else { format!("{}…", text.chars().take(max).collect::<String>()) }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, guest, adapter, workdir, prompt] = args.as_slice() else {
        anyhow::bail!("usage: host <guest.wasm> <claude-agent-acp index.js> <workdir> <prompt>");
    };
    let workdir = PathBuf::from(workdir).canonicalize()?;
    let adapter = PathBuf::from(adapter).canonicalize()?;
    let adapter = adapter.to_string_lossy();
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../out");
    std::fs::create_dir_all(&out_dir)?;

    let engine = Engine::default();
    let mut linker = Linker::<State>::new(&engine);
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
    Probe::add_to_linker::<State, HasSelf<State>>(&mut linker, |state| state)?;

    let load_started = Instant::now();
    let component = Component::from_file(&engine, guest)?;
    let state = State {
        wasi: WasiCtx::builder().inherit_stderr().build(),
        table: ResourceTable::new(),
        agent: AgentProcess::spawn("node", &[&adapter], &workdir, &out_dir.join("agent-stderr.log"))?,
        transcript: File::create(out_dir.join("transcript.jsonl"))?,
        started: Instant::now(),
        permissions_asked: 0,
    };
    let mut store = Store::new(&engine, state);
    let probe = Probe::instantiate(&mut store, &component, &linker)?;
    println!("[host] component loaded and instantiated in {:?}", load_started.elapsed());

    let turn_started = Instant::now();
    let result = probe.call_run(&mut store, prompt, &workdir.to_string_lossy())?;
    let state = store.data_mut();
    println!("\n\n[host] turn finished in {:?}; permission requests answered: {}", turn_started.elapsed(), state.permissions_asked);
    match result {
        Ok(text) => println!("[host] final agent text: {}", truncate(&text, 400)),
        Err(error) => println!("[host] guest error: {error}"),
    }
    let _ = state.agent.child.kill();
    Ok(())
}
