use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use anyhow::Context;
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Engine, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

mod bindings {
    wasmtime::component::bindgen!({ world: "agent", path: "../wit/agent.wit" });
}

enum Inbox {
    Line(String),
    Prompt(String),
    Closed,
}

pub enum Output {
    Emit { kind: String, payload: String },
    Permission { payload: String, reply: Sender<String> },
    Stopped(String),
}

pub struct Agent {
    prompts: Sender<Inbox>,
    pub outputs: Receiver<Output>,
}

struct Host {
    wasi: WasiCtx,
    table: ResourceTable,
    stdin: ChildStdin,
    _child: Child,
    inbox: Receiver<Inbox>,
    lines: VecDeque<String>,
    prompts: VecDeque<String>,
    closed: bool,
    outputs: Sender<Output>,
}

impl WasiView for Host {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

impl Host {
    fn sort(&mut self, item: Inbox) {
        match item {
            Inbox::Line(line) => self.lines.push_back(line),
            Inbox::Prompt(prompt) => self.prompts.push_back(prompt),
            Inbox::Closed => self.closed = true,
        }
    }

    fn drain(&mut self) {
        loop {
            match self.inbox.try_recv() {
                Ok(item) => self.sort(item),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.closed = true;
                    return;
                }
            }
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self._child.kill();
    }
}

impl bindings::mozaic::agent::host::Host for Host {
    fn write_line(&mut self, line: String) {
        let _ = writeln!(self.stdin, "{line}");
        let _ = self.stdin.flush();
    }

    fn try_read_line(&mut self) -> Option<String> {
        self.drain();
        self.lines.pop_front()
    }

    fn next_prompt(&mut self) -> Option<String> {
        self.drain();
        self.prompts.pop_front()
    }

    fn wait(&mut self, timeout_ms: u32) {
        self.drain();
        if !self.lines.is_empty() || !self.prompts.is_empty() || self.closed {
            return;
        }
        match self.inbox.recv_timeout(Duration::from_millis(timeout_ms as u64)) {
            Ok(item) => self.sort(item),
            Err(RecvTimeoutError::Disconnected) => self.closed = true,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }

    fn closed(&mut self) -> bool {
        self.closed && self.lines.is_empty()
    }

    fn emit(&mut self, kind: String, payload: String) {
        let _ = self.outputs.send(Output::Emit { kind, payload });
    }

    fn request_permission(&mut self, payload: String) -> String {
        let (reply, answer) = mpsc::channel();
        if self.outputs.send(Output::Permission { payload, reply }).is_err() {
            return String::new();
        }
        answer.recv().unwrap_or_default()
    }
}

pub fn adapter() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../p2-acp/agent/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js")
}

impl Agent {
    pub fn start(component: &Path, cwd: &str, stderr_log: &Path) -> anyhow::Result<Self> {
        let (prompts, inbox) = mpsc::channel();
        let (outputs_tx, outputs) = mpsc::channel();
        let mut child = Command::new("node")
            .arg(adapter().canonicalize().context("claude-agent-acp is not installed (spike/p2-acp/agent)")?)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(stderr_log)?)
            .spawn()
            .context("starting claude-agent-acp")?;
        let stdin = child.stdin.take().context("agent stdin")?;
        let stdout = child.stdout.take().context("agent stdout")?;
        let lines = prompts.clone();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if lines.send(Inbox::Line(line)).is_err() {
                    return;
                }
            }
            let _ = lines.send(Inbox::Closed);
        });

        let engine = Engine::default();
        let component = Component::from_file(&engine, component)?;
        let cwd = cwd.to_owned();
        let stopped = outputs_tx.clone();
        thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                let mut linker = Linker::<Host>::new(&engine);
                wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
                bindings::Agent::add_to_linker::<Host, HasSelf<Host>>(&mut linker, |host| host)?;
                let host = Host {
                    wasi: WasiCtx::builder().inherit_stderr().build(),
                    table: ResourceTable::new(),
                    stdin,
                    _child: child,
                    inbox,
                    lines: VecDeque::new(),
                    prompts: VecDeque::new(),
                    closed: false,
                    outputs: outputs_tx,
                };
                let mut store = Store::new(&engine, host);
                let agent = bindings::Agent::instantiate(&mut store, &component, &linker)?;
                agent.call_run(&mut store, &cwd)?.map_err(|e| anyhow::anyhow!(e))
            })();
            let _ = stopped.send(Output::Stopped(match result {
                Ok(()) => "the agent session ended".into(),
                Err(error) => format!("{error:#}"),
            }));
        });
        Ok(Self { prompts, outputs })
    }

    pub fn ask(&self, prompt: String) {
        let _ = self.prompts.send(Inbox::Prompt(prompt));
    }

    pub fn stop(self) {
        let _ = self.prompts.send(Inbox::Closed);
    }
}
