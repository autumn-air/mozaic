mod agent;
mod fold;
mod log;

#[allow(dead_code)]
mod events {
    include!("../../generated/blocks_events.rs");
}

use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::thread;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use alacritty_terminal::term::TermMode;
use anyhow::Context;
use p1_vt::blocks::Mark;
use p1_vt::keys::{Key, Mods};
use p1_vt::osc::Signal;
use p1_vt::runs;
use p1_vt::session::Session;
use portable_pty::CommandBuilder;
use serde::Deserialize;
use serde_json::{json, Value};
use tungstenite::{Error as WsError, Message, WebSocket};

use events::{AgentPart, AgentTool, AgentTurnFinished, AgentTurnStarted, BlockFinished, BlockStarted, Event, OutputLine, SessionStarted, StyledRun, U64};
use std::collections::{HashMap, VecDeque};

const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const WRAPLINE: u16 = 0b1_0000;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ClientMessage {
    Hello { columns: u16, rows: u16 },
    Resize { columns: u16, rows: u16 },
    Key { key: String, ctrl: bool, alt: bool, shift: bool },
    Paste { text: String },
    #[serde(rename_all = "camelCase")]
    Permission { id: u32, option_id: String },
    CloseDoc,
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

const PRIVATE_STATE: &[&str] = &[".zsh_history", ".z", ".zsh_sessions", ".bash_history", ".lesshst", ".viminfo", ".python_history", ".node_repl_history"];

fn throwaway_home(real_home: &str) -> anyhow::Result<String> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../out/scenario-home");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    for entry in std::fs::read_dir(real_home)?.flatten() {
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if PRIVATE_STATE.contains(&text.as_ref()) || text.starts_with(".zcompdump") {
            continue;
        }
        std::os::unix::fs::symlink(entry.path(), dir.join(&name))?;
    }
    Ok(dir.canonicalize()?.to_string_lossy().into_owned())
}

fn users_zsh(last_cwd: Option<&str>) -> anyhow::Result<(CommandBuilder, String)> {
    let mut command = CommandBuilder::new("/bin/zsh");
    command.env_clear();
    command.arg("-il");
    let real_home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let home = if std::env::var_os("MOZAIC_SCENARIO").is_some() { throwaway_home(&real_home)? } else { real_home };
    command.env("HOME", &home);
    for key in ["USER", "LOGNAME", "TMPDIR"] {
        if let Ok(value) = std::env::var(key) {
            command.env(key, value);
        }
    }
    command.env("LANG", std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into()));
    command.env("SHELL", "/bin/zsh");
    command.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Mozaic");
    command.env("TERM_PROGRAM_VERSION", "0.0.0-spike");
    command.env("ZDOTDIR", concat!(env!("CARGO_MANIFEST_DIR"), "/../shell/zsh"));
    let start = last_cwd.filter(|dir| std::path::Path::new(dir).is_dir()).unwrap_or(&home);
    command.cwd(start);
    Ok((command, home))
}

struct Running {
    id: u32,
    command: String,
    cwd: String,
    started: Instant,
}

#[derive(Default)]
struct BlockTracker {
    processed: usize,
    next_id: u32,
    cwd: String,
    pending_command: Option<String>,
    running: Option<Running>,
    live_top: i64,
    asks: Vec<Ask>,
    pending_pipe: Option<String>,
    cleared_at: Option<u64>,
}

struct Ask {
    prompt: String,
    attachment: Option<String>,
    note: Option<String>,
    cwd: String,
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            if c != '\r' {
                out.push(c);
            }
            continue;
        }
        match chars.next() {
            Some('[') => {
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(next) = chars.next() {
                    if next == '\u{7}' || (next == '\u{1b}' && chars.peek() == Some(&'\\')) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn plain_text(captured: &[Vec<p1_vt::frame::FrameCell>]) -> String {
    let mut text = String::new();
    for cells in captured {
        let line: String = cells.iter().filter(|cell| cell.flags & 0b100_0000 == 0).map(|cell| cell.c).collect();
        let wrapped = cells.last().is_some_and(|cell| cell.flags & WRAPLINE != 0);
        if wrapped {
            text.push_str(&line);
        } else {
            text.push_str(line.trim_end());
            text.push('\n');
        }
    }
    text
}

fn command_before_pipe(line: &str) -> &str {
    let mut end = line.len();
    while let Some(bar) = line[..end].rfind('|') {
        let after = line[bar + 1..].trim_start();
        let doubled = bar > 0 && line.as_bytes()[bar - 1] == b'|';
        if after.starts_with('@') && !doubled {
            return line[..bar].trim_end();
        }
        end = bar;
    }
    line
}

fn piped_ask(question: String, output: &str, command: &str, exit: Option<i32>, cwd: String) -> Ask {
    let command = command_before_pipe(command);
    let output = strip_ansi(output);
    let output = output.trim_end();
    let lines = output.lines().count();
    let exit_text = exit.map(|code| code.to_string()).unwrap_or_else(|| "unknown".into());
    let shown = if output.is_empty() { "(no output)" } else { output };
    Ask {
        prompt: question,
        attachment: Some(format!("\n\nI ran `{command}` in {cwd} (exit {exit_text}). Its terminal output:\n```\n{shown}\n```")),
        note: Some(format!("the output of `{command}` (exit {exit_text}, {lines} {})", if lines == 1 { "line" } else { "lines" })),
        cwd,
    }
}

fn output_lines(captured: Vec<Vec<p1_vt::frame::FrameCell>>) -> Vec<OutputLine> {
    captured
        .iter()
        .map(|cells| OutputLine {
            wrapped: cells.last().is_some_and(|cell| cell.flags & WRAPLINE != 0),
            runs: runs::runs(cells)
                .into_iter()
                .map(|r| StyledRun { text: r.text, fg: r.fg, bg: r.bg, flags: r.flags, cells: r.cells as u16 })
                .collect(),
        })
        .collect()
}

impl BlockTracker {
    fn advance(&mut self, session: &Session, marks: &[Mark]) -> Vec<Event> {
        let mut events = Vec::new();
        for (offset, mark) in marks[self.processed..].iter().enumerate() {
            let index = self.processed + offset;
            match &mark.signal {
                Signal::Cwd(path) => {
                    if *path != self.cwd {
                        self.cwd = path.clone();
                        events.push(Event::CwdChanged { value: path.clone() });
                    }
                }
                Signal::PromptStart => self.live_top = mark.line,
                Signal::CommandLine(text) => self.pending_command = Some(text.clone()),
                Signal::OutputStart => {
                    self.next_id += 1;
                    let command = self.pending_command.take().unwrap_or_default();
                    events.push(Event::BlockStarted(BlockStarted { block: self.next_id, command: command.clone(), cwd: self.cwd.clone() }));
                    self.running = Some(Running { id: self.next_id, command, cwd: self.cwd.clone(), started: Instant::now() });
                }
                Signal::CommandFinished { exit } => {
                    if let Some(running) = self.running.take() {
                        let captured = session.take_output(index).unwrap_or_default();
                        if let Some(question) = self.pending_pipe.take() {
                            self.asks.push(piped_ask(question, &plain_text(&captured), &running.command, *exit, running.cwd.clone()));
                        }
                        events.push(Event::BlockFinished(BlockFinished {
                            block: running.id,
                            command: running.command,
                            cwd: running.cwd,
                            exit_code: *exit,
                            duration_ms: running.started.elapsed().as_millis().min(u32::MAX as u128) as u32,
                            hidden_lines: 0,
                            lines: output_lines(captured),
                        }));
                    }
                }
                Signal::AgentPrompt { prompt, input: None } => {
                    self.asks.push(Ask { prompt: prompt.clone(), attachment: None, note: None, cwd: self.cwd.clone() })
                }
                Signal::AgentPrompt { prompt, input: Some(input) } => {
                    self.asks.push(piped_ask(prompt.clone(), input, "the previous command", None, self.cwd.clone()));
                }
                Signal::AgentAboutNextCommand(question) => self.pending_pipe = Some(question.clone()),
                Signal::OpenDoc(path) => events.push(Event::DocOpened { value: path.clone() }),
                Signal::Clear => {
                    self.cleared_at = Some(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or_default());
                }
                Signal::InputStart => {}
            }
        }
        self.processed = marks.len();
        events
    }
}

struct Turn {
    turn: u32,
    prompt: String,
    cwd: String,
    note: Option<String>,
    text: String,
    tools: Vec<(String, AgentTool)>,
    parts: Vec<AgentPart>,
    started: Instant,
}

impl Turn {
    fn finish(self, stop_reason: String) -> Event {
        Event::AgentTurnFinished(AgentTurnFinished {
            turn: self.turn,
            prompt: self.prompt,
            cwd: self.cwd,
            context_note: self.note,
            text: self.text,
            tools: self.tools.into_iter().map(|(_, tool)| tool).collect(),
            parts: Some(self.parts),
            stop_reason,
            duration_ms: self.started.elapsed().as_millis().min(u32::MAX as u128) as u32,
        })
    }
}

#[derive(Default)]
struct Conversation {
    agent: Option<agent::Agent>,
    session_cwd: Option<String>,
    next_turn: u32,
    turns: VecDeque<Turn>,
    permissions: HashMap<u32, Sender<String>>,
    pending_permission_messages: HashMap<u32, Value>,
    next_permission: u32,
}

fn shorten(path: &str, cwd: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Some(rest) = path.strip_prefix(&format!("{cwd}/")) {
        return rest.to_owned();
    }
    match path.strip_prefix(&home) {
        Some(rest) if !home.is_empty() => format!("~{rest}"),
        _ => path.to_owned(),
    }
}

fn quoted(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    let clipped: String = line.chars().take(60).collect();
    if clipped.len() < text.len() { format!("“{clipped}…”") } else { format!("“{clipped}”") }
}

fn explain(raw: &Value, kind: &str, title: &str, cwd: &str) -> String {
    let field = |name: &str| raw[name].as_str().filter(|s| !s.trim().is_empty());
    if let Some(description) = field("description") {
        return description.to_owned();
    }
    if let Some(path) = field("file_path").or_else(|| field("notebook_path")) {
        let short = shorten(path, cwd);
        let lines = field("content").map(|c| c.lines().count());
        return match (kind, lines) {
            ("read", _) => format!("Read {short}"),
            (_, Some(n)) => format!("Write {short} ({n} lines)"),
            _ => format!("Edit {short}"),
        };
    }
    if let Some(pattern) = field("pattern") {
        let place = field("path").map(|p| format!(" in {}", shorten(p, cwd))).unwrap_or_default();
        return format!("Search for {}{place}", quoted(pattern));
    }
    if let Some(url) = field("url") {
        return format!("Fetch {url}");
    }
    if let Some(query) = field("query") {
        return format!("Search the web for {}", quoted(query));
    }
    if raw["todos"].is_array() {
        return "Update the to-do list".to_owned();
    }
    title.lines().next().unwrap_or(title).chars().take(80).collect()
}

fn tool_input(raw: &Value) -> Option<String> {
    if let Some(command) = raw["command"].as_str() {
        return Some(command.to_owned());
    }
    raw.as_object().filter(|o| !o.is_empty()).and_then(|_| serde_json::to_string_pretty(raw).ok())
}

fn tool_json(turn: u32, index: usize, tool: &AgentTool) -> Value {
    json!({ "type": "agentTool", "turn": turn, "index": index, "tool": tool })
}

impl Conversation {
    fn ask(&mut self, ask: Ask, out: &std::path::Path) -> anyhow::Result<Event> {
        let Ask { prompt, attachment, note: attachment_note, cwd } = ask;
        if self.agent.is_none() {
            self.agent = Some(agent::Agent::start(&out.join("agent.wasm"), &cwd, &out.join("agent-stderr.log"))?);
            self.session_cwd = Some(cwd.clone());
            println!("daemon: started the Claude agent session in {cwd}");
        }
        let cwd_note = (self.session_cwd.as_deref() != Some(cwd.as_str())).then(|| format!("The user's shell is now in {cwd}."));
        let mut sent = match &cwd_note {
            Some(note) => format!("[Mozaic context: {note}]\n\n{prompt}"),
            None => prompt.clone(),
        };
        if let Some(attachment) = &attachment {
            sent.push_str(attachment);
        }
        let note = match (cwd_note, attachment_note) {
            (Some(a), Some(b)) => Some(format!("{a} Also {b}")),
            (a, b) => a.or(b),
        };
        self.agent.as_ref().unwrap().ask(sent);
        self.next_turn += 1;
        let turn = self.next_turn;
        self.turns.push_back(Turn { turn, prompt: prompt.clone(), cwd: cwd.clone(), note, text: String::new(), tools: Vec::new(), parts: Vec::new(), started: Instant::now() });
        Ok(Event::AgentTurnStarted(AgentTurnStarted { turn, prompt, cwd }))
    }

    fn apply_update(&mut self, update: &Value) -> Option<Value> {
        let turn = self.turns.front_mut()?;
        match update["sessionUpdate"].as_str()? {
            "agent_message_chunk" => {
                let text = update["content"]["text"].as_str()?;
                turn.text.push_str(text);
                match turn.parts.last_mut() {
                    Some(AgentPart::Text { value }) => value.push_str(text),
                    _ => turn.parts.push(AgentPart::Text { value: text.to_owned() }),
                }
                Some(json!({ "type": "agentText", "turn": turn.turn, "text": text }))
            }
            "tool_call" => {
                let title = update["title"].as_str().unwrap_or("tool").to_owned();
                let kind = update["kind"].as_str().unwrap_or("other").to_owned();
                let raw = &update["rawInput"];
                let tool = AgentTool {
                    explanation: Some(explain(raw, &kind, &title, &turn.cwd)),
                    input: tool_input(raw),
                    title,
                    kind,
                    status: update["status"].as_str().unwrap_or("pending").to_owned(),
                    output: String::new(),
                    exit_code: None,
                };
                turn.tools.push((update["toolCallId"].as_str().unwrap_or_default().to_owned(), tool));
                let index = turn.tools.len() - 1;
                turn.parts.push(AgentPart::Tool { value: index as u32 });
                Some(tool_json(turn.turn, index, &turn.tools[index].1))
            }
            "tool_call_update" => {
                let id = update["toolCallId"].as_str()?;
                let index = turn.tools.iter().position(|(tool_id, _)| tool_id == id)?;
                let tool = &mut turn.tools[index].1;
                if let Some(status) = update["status"].as_str() {
                    tool.status = status.to_owned();
                }
                if let Some(title) = update["title"].as_str() {
                    tool.title = title.to_owned();
                }
                let raw = &update["rawInput"];
                if raw.as_object().is_some_and(|o| !o.is_empty()) {
                    tool.explanation = Some(explain(raw, &tool.kind, &tool.title, &turn.cwd));
                    tool.input = tool_input(raw);
                }
                if let Some(data) = update["_meta"]["terminal_output"]["data"].as_str() {
                    tool.output.push_str(data);
                }
                if let Some(code) = update["_meta"]["terminal_exit"]["exit_code"].as_i64() {
                    tool.exit_code = Some(code as i32);
                }
                Some(tool_json(turn.turn, index, tool))
            }
            _ => None,
        }
    }

    fn poll(&mut self) -> (Vec<Event>, Vec<Value>) {
        let (mut events, mut live) = (Vec::new(), Vec::new());
        let Some(agent) = &self.agent else { return (events, live) };
        let outputs: Vec<agent::Output> = agent.outputs.try_iter().collect();
        for output in outputs {
            match output {
                agent::Output::Emit { kind, payload } => {
                    let value: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
                    match kind.as_str() {
                        "update" => live.extend(self.apply_update(&value)),
                        "turn-finished" => events.extend(self.turns.pop_front().map(|t| t.finish(value["stopReason"].as_str().unwrap_or("end_turn").to_owned()))),
                        "turn-failed" => events.extend(self.turns.pop_front().map(|t| t.finish(format!("error: {}", value["error"].as_str().unwrap_or("unknown"))))),
                        other => println!("daemon: agent {other}"),
                    }
                }
                agent::Output::Permission { payload, reply } => {
                    self.next_permission += 1;
                    let id = self.next_permission;
                    let request: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
                    let details: Vec<String> = request["toolCall"]["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|item| item["content"]["text"].as_str().map(str::to_owned))
                        .chain(request["toolCall"]["rawInput"]["plan"].as_str().map(str::to_owned))
                        .collect();
                    let tool_call = request["toolCall"]["toolCallId"].as_str().unwrap_or_default();
                    let tool_index = self.turns.front().and_then(|t| t.tools.iter().position(|(tool_id, _)| tool_id == tool_call));
                    let message = json!({
                        "type": "permission",
                        "id": id,
                        "toolIndex": tool_index,
                        "turn": self.turns.front().map(|t| t.turn),
                        "title": request["toolCall"]["title"],
                        "details": details.first(),
                        "options": request["options"],
                    });
                    println!("daemon: Claude asked permission #{id}: {}", request["toolCall"]["title"].as_str().unwrap_or("?"));
                    self.permissions.insert(id, reply);
                    self.pending_permission_messages.insert(id, message.clone());
                    live.push(message);
                }
                agent::Output::Stopped(reason) => {
                    println!("daemon: agent stopped: {reason}");
                    self.agent = None;
                    self.session_cwd = None;
                    events.extend(self.turns.drain(..).map(|t| t.finish(format!("error: {reason}"))));
                    break;
                }
            }
        }
        (events, live)
    }

    fn reset(&mut self) -> Vec<Event> {
        if let Some(agent) = self.agent.take() {
            agent.stop();
            println!("daemon: cleared; the next @ starts a new Claude session");
        }
        self.session_cwd = None;
        self.permissions.clear();
        self.pending_permission_messages.clear();
        self.turns.drain(..).map(|turn| turn.finish("cancelled: cleared".into())).collect()
    }

    fn answer(&mut self, id: u32, option_id: String) -> Option<Value> {
        let reply = self.permissions.remove(&id)?;
        println!("daemon: permission #{id} answered: {option_id}");
        self.pending_permission_messages.remove(&id);
        let _ = reply.send(option_id.clone());
        Some(json!({ "type": "permissionResolved", "id": id, "optionId": option_id }))
    }
}

struct Stream {
    log: log::EventLog,
    fold: fold::Fold,
    state: Option<String>,
    seq: i64,
    since_snapshot: u32,
}

fn snapshot_every() -> u32 {
    std::env::var("MOZAIC_SNAPSHOT_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(25)
}

impl Stream {
    fn open(db: &std::path::Path, fold: &std::path::Path) -> anyhow::Result<Self> {
        let log = log::EventLog::open(db)?;
        let mut fold = fold::Fold::load(fold)?;
        let started = Instant::now();
        let (mut seq, mut state) = match log.latest_snapshot()? {
            Some((seq, state)) => (seq, Some(state)),
            None => (0, None),
        };
        let snapshot_seq = seq;
        let tail = log.events_after(seq)?;
        for (event_seq, payload) in &tail {
            state = Some(fold.apply(state.as_deref(), payload)?);
            seq = *event_seq;
        }
        println!("daemon: replayed {} events after the snapshot at seq {snapshot_seq} in {:?}", tail.len(), started.elapsed());
        Ok(Self { log, fold, state, seq, since_snapshot: tail.len() as u32 })
    }

    fn record(&mut self, event: &Event) -> anyhow::Result<(i64, Value)> {
        let value = serde_json::to_value(event)?;
        let payload = value.to_string();
        let kind = value["_tag"].as_str().unwrap_or("unknown").to_owned();
        self.seq = self.log.append(&kind, &payload)?;
        self.state = Some(self.fold.apply(self.state.as_deref(), &payload)?);
        self.since_snapshot += 1;
        if self.since_snapshot >= snapshot_every() {
            self.log.save_snapshot(self.seq, self.state.as_deref().unwrap_or_default())?;
            self.since_snapshot = 0;
        }
        Ok((self.seq, value))
    }

    fn snapshot_message(&self) -> anyhow::Result<Value> {
        let state: Value = match &self.state {
            Some(json) => serde_json::from_str(json)?,
            None => json!({ "items": [], "cwd": "" }),
        };
        Ok(json!({ "type": "snapshot", "seq": self.seq, "state": state }))
    }
}

struct Client {
    ws: WebSocket<TcpStream>,
    last_cursor: Option<(u16, u16, bool)>,
    last_live: Option<(i64, bool)>,
}

impl Client {
    fn send_text(&mut self, value: &Value) -> bool {
        self.ws.send(Message::Text(value.to_string().into())).is_ok()
    }
}

fn attach(tcp: TcpStream, session: &Session, stream: &Stream, conversation: &Conversation) -> anyhow::Result<Client> {
    tcp.set_nonblocking(false)?;
    tcp.set_nodelay(true)?;
    let mut ws = tungstenite::accept(tcp).map_err(|e| anyhow::anyhow!("handshake: {e}"))?;
    let Message::Text(hello) = ws.read()? else { anyhow::bail!("expected hello") };
    let ClientMessage::Hello { columns, rows } = serde_json::from_str(&hello)? else { anyhow::bail!("expected hello") };
    ws.get_mut().set_read_timeout(Some(Duration::from_millis(1)))?;
    session.resize(columns, rows)?;
    session.reset_frames();
    let mut client = Client { ws, last_cursor: None, last_live: None };
    client.send_text(&stream.snapshot_message()?);
    for turn in &conversation.turns {
        let tools: Vec<&AgentTool> = turn.tools.iter().map(|(_, tool)| tool).collect();
        client.send_text(&json!({ "type": "agentLive", "turn": turn.turn, "prompt": turn.prompt, "cwd": turn.cwd, "parts": turn.parts, "tools": tools }));
    }
    for message in conversation.pending_permission_messages.values() {
        client.send_text(message);
    }
    println!("daemon: window attached at {columns}×{rows} (snapshot at seq {})", stream.seq);
    Ok(client)
}

struct DocWatch {
    path: String,
    seen: Option<Option<(SystemTime, u64)>>,
}

const MAX_DOC_BYTES: u64 = 2 * 1024 * 1024;

impl DocWatch {
    fn new(path: String) -> Self {
        Self { path, seen: None }
    }

    fn changed_content(&mut self) -> Option<Value> {
        let stamp = std::fs::metadata(&self.path).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if self.seen == Some(stamp) {
            return None;
        }
        self.seen = Some(stamp);
        let markdown = match stamp {
            Some((_, len)) if len > MAX_DOC_BYTES => format!("*This file is {len} bytes, larger than the panel shows.*"),
            Some(_) => std::fs::read_to_string(&self.path).unwrap_or_else(|e| format!("*Could not read the file: {e}*")),
            None => "*The file doesn't exist.*".to_owned(),
        };
        Some(json!({ "type": "doc", "path": self.path, "markdown": markdown }))
    }
}

fn handle(client: &mut Client, session: &Session, conversation: &mut Conversation, outbox: &mut Vec<Event>) -> anyhow::Result<bool> {
    loop {
        match client.ws.read() {
            Ok(Message::Text(text)) => match serde_json::from_str::<ClientMessage>(&text).context("client message")? {
                ClientMessage::Key { key, ctrl, alt, shift } => {
                    if let Some(key) = dom_key(&key) {
                        session.key(key, Mods { ctrl, alt, shift })?;
                    }
                }
                ClientMessage::Paste { text } => {
                    if session.mode().contains(TermMode::BRACKETED_PASTE) {
                        session.write(format!("\x1b[200~{text}\x1b[201~").as_bytes())?;
                    } else {
                        session.write(text.as_bytes())?;
                    }
                }
                ClientMessage::Resize { columns, rows } => session.resize(columns, rows)?,
                ClientMessage::CloseDoc => outbox.push(Event::DocClosed),
                ClientMessage::Permission { id, option_id } => {
                    if let Some(resolved) = conversation.answer(id, option_id) {
                        client.send_text(&resolved);
                    }
                }
                ClientMessage::Hello { .. } => {}
            },
            Ok(Message::Close(_)) | Err(WsError::ConnectionClosed | WsError::AlreadyClosed) => return Ok(false),
            Ok(_) => {}
            Err(WsError::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Ok(true),
            Err(_) => return Ok(false),
        }
    }
}

fn main() -> anyhow::Result<()> {
    let scenario = std::env::var_os("MOZAIC_SCENARIO").is_some();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../out");
    std::fs::create_dir_all(&out)?;
    let db = out.join(if scenario { "scenario.db" } else { "mozaic.db" });
    let mut stream = Stream::open(&db, &out.join("fold.wasm"))?;
    let mut doc = stream
        .state
        .as_deref()
        .and_then(|state| serde_json::from_str::<Value>(state).ok())
        .and_then(|state| state["doc"].as_str().map(|path| DocWatch::new(path.to_owned())));

    let listener = TcpListener::bind("127.0.0.1:7777")?;
    listener.set_nonblocking(true)?;
    println!("daemon: listening on ws://127.0.0.1:7777 (log: {})", db.display());

    let last_cwd = stream
        .state
        .as_deref()
        .and_then(|state| serde_json::from_str::<Value>(state).ok())
        .and_then(|state| state["cwd"].as_str().filter(|cwd| !cwd.is_empty()).map(str::to_owned));
    let (command, home) = users_zsh(last_cwd.as_deref())?;
    if let Some(cwd) = &last_cwd {
        println!("daemon: starting the shell in the last directory, {cwd}");
    }
    let session = Session::spawn(command, 120, 40)?;
    let started_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    stream.record(&Event::SessionStarted(SessionStarted { shell: "zsh".into(), home, started_at_ms: U64(started_at) }))?;

    let mut tracker = BlockTracker { next_id: stream.log.highest("block", "block")?, ..BlockTracker::default() };
    let mut conversation = Conversation { next_turn: stream.log.highest("agentTurn", "turn")?, ..Conversation::default() };
    let mut outbox: Vec<Event> = Vec::new();
    let mut client: Option<Client> = None;
    let mut next_frame = Instant::now();
    while !session.closed() {
        match listener.accept() {
            Ok((tcp, _)) => match attach(tcp, &session, &stream, &conversation) {
                Ok(attached) => {
                    client = Some(attached);
                    if let Some(d) = doc.as_mut() {
                        d.seen = None;
                    }
                }
                Err(error) => eprintln!("daemon: attach failed: {error:#}"),
            },
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.into()),
        }
        if let Some(c) = client.as_mut() {
            if !handle(c, &session, &mut conversation, &mut outbox)? {
                println!("daemon: window detached; the shell keeps running");
                client = None;
            }
        } else {
            thread::sleep(Duration::from_millis(2));
        }

        let now = Instant::now();
        if now < next_frame {
            continue;
        }
        next_frame = (next_frame + FRAME_INTERVAL).max(now);

        let marks = session.marks();
        let mut events = std::mem::take(&mut outbox);
        events.extend(tracker.advance(&session, &marks));
        if let Some(at) = tracker.cleared_at.take() {
            events.extend(conversation.reset());
            events.push(Event::StreamCleared { value: U64(at) });
        }
        for ask in std::mem::take(&mut tracker.asks) {
            match conversation.ask(ask, &out) {
                Ok(event) => events.push(event),
                Err(error) => eprintln!("daemon: could not ask the agent: {error:#}"),
            }
        }
        let (agent_events, live_messages) = conversation.poll();
        events.extend(agent_events);
        for event in events {
            match &event {
                Event::DocOpened { value } => doc = Some(DocWatch::new(value.clone())),
                Event::DocClosed => doc = None,
                _ => {}
            }
            let (seq, value) = stream.record(&event)?;
            if let Some(c) = client.as_mut() {
                c.send_text(&json!({ "type": "event", "seq": seq, "event": value }));
            }
        }
        let Some(c) = client.as_mut() else { continue };
        for message in &live_messages {
            c.send_text(message);
        }
        if let Some(content) = doc.as_mut().and_then(DocWatch::changed_content) {
            c.send_text(&content);
        }
        let fullscreen = session.mode().contains(TermMode::ALT_SCREEN);
        let top = if fullscreen { 0 } else { session.viewport_row(tracker.live_top).max(0) };
        if c.last_live != Some((top, fullscreen)) {
            c.last_live = Some((top, fullscreen));
            c.send_text(&json!({ "type": "live", "top": top, "fullscreen": fullscreen }));
        }
        let frame = session.frame();
        let cursor = Some((frame.cursor_line, frame.cursor_column, frame.cursor_visible));
        if frame.full || !frame.lines.is_empty() || cursor != c.last_cursor {
            c.last_cursor = cursor;
            if c.ws.send(Message::Binary(runs::encode(&frame).into())).is_err() {
                client = None;
            }
        }
    }
    println!("daemon: the shell exited");
    Ok(())
}
