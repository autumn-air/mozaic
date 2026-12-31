use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context;
use hold::{CANCELLED, Note, Session};
use labels::Label;
use mozaic_window::{OfferedTool, ToolKind};
use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::clashes::{Clash, clashes};
use crate::daemon::{Daemon, socket};

mod commands;
mod confirmed;
mod hold;
mod labels;
mod listing;
mod notices;
mod records;
mod saved;
mod script;
pub(crate) mod settings;

pub async fn risk_of(request: &str) -> Value {
    let (level, reason) = labels::level(request).await;
    json!({"level": level.said(), "reason": reason})
}

const VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];
const NEWEST: &str = "2025-06-18";
const INSTRUCTIONS: &str = "These tools see Mozaic's workspaces, panels, and terminals.";
const DONE: &str = "Done.";
const LOOK_EVERY: Duration = Duration::from_secs(30);
const RECONNECT: Duration = Duration::from_secs(5);
const LOOK_WITHIN: Duration = Duration::from_secs(10);
const WAITING_TO_SEND: &str = "Waiting for the person to say whether to send this";
const WAITING_TO_CHANGE: &str = "Waiting for the person to say whether to make these changes";
const WAITING_TO_SAVE: &str = "Waiting for the person to say whether to save this";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    Reads,
    Acts,
}

impl Part {
    pub fn named(args: &[String]) -> Option<Self> {
        match args {
            [] => Some(Self::All),
            [part] if part == "reads" => Some(Self::Reads),
            [part] if part == "acts" => Some(Self::Acts),
            _ => None,
        }
    }

    fn reads(self) -> bool {
        self.shows(true)
    }

    fn acts(self) -> bool {
        self.shows(false)
    }

    fn shows(self, reads: bool) -> bool {
        match self {
            Self::All => true,
            Self::Reads => reads,
            Self::Acts => !reads,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CoreTool {
    Settings,
    ChangeSetting,
    ApplyPreset,
    Commands,
    RunCommand,
}

impl CoreTool {
    const ALL: [Self; 5] = [
        Self::Settings,
        Self::ChangeSetting,
        Self::ApplyPreset,
        Self::Commands,
        Self::RunCommand,
    ];

    fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Settings => "mozaic_settings",
            Self::ChangeSetting => "mozaic_change_setting",
            Self::ApplyPreset => "mozaic_apply_preset",
            Self::Commands => "mozaic_commands",
            Self::RunCommand => "mozaic_run_command",
        }
    }

    fn reads(self) -> bool {
        matches!(self, Self::Settings | Self::Commands)
    }

    fn description(self) -> &'static str {
        match self {
            Self::Settings => {
                "Every extension's settings, and Mozaic's own: each setting's key, its value now, and what it takes, with the presets the extension offers. Change one with mozaic_change_setting, or apply a preset with mozaic_apply_preset."
            }
            Self::ChangeSetting => {
                "Changes one of an extension's settings, or Mozaic's own, as Settings does: `key` is the setting's key from mozaic_settings and `value` what it takes there. Leaving out `value` puts back its default."
            }
            Self::ApplyPreset => {
                "Applies one of an extension's presets, as Settings does, setting every value it names. `preset` is its id from mozaic_settings."
            }
            Self::Commands => {
                "The commands extensions add to ⌘P, by id: each one's label, the text it asks for, whether it lists choices, whether it goes to a terminal, and why it can't run from here when it can't. Run one with mozaic_run_command."
            }
            Self::RunCommand => {
                "Runs one of ⌘P's commands from mozaic_commands, as picking it there does. One that lists choices, run without `choice`, answers them; run it again with the `choice` you pick. `text` is what the command or its choice asks for."
            }
        }
    }

    fn schema(self) -> Value {
        let extension = json!({
            "type": "string",
            "description": "The extension, by its package, such as mozaic:terminal, or its name, such as terminal; mozaic for Mozaic's own settings.",
        });
        match self {
            Self::Settings => json!({"type": "object", "properties": {}, "required": []}),
            Self::ChangeSetting => json!({
                "type": "object",
                "properties": {
                    "extension": extension,
                    "key": {"type": "array", "items": {"type": "string"}, "description": "The setting's key from mozaic_settings."},
                    "value": {"description": "Its new value, as mozaic_settings says it takes."},
                },
                "required": ["extension", "key"],
            }),
            Self::ApplyPreset => json!({
                "type": "object",
                "properties": {
                    "extension": extension,
                    "preset": {"type": "string", "description": "The preset's id from mozaic_settings."},
                },
                "required": ["extension", "preset"],
            }),
            Self::Commands => json!({"type": "object", "properties": {}, "required": []}),
            Self::RunCommand => json!({
                "type": "object",
                "properties": {
                    "command": {"type": "string", "description": "The command's id from mozaic_commands, such as terminal/repeat."},
                    "text": {"type": "string", "description": "What the command or its choice asks for."},
                    "choice": {"type": "string", "description": "The choice to pick, as the command listed it."},
                    "terminal": {"type": "string", "description": "For a command that goes to a terminal, the terminal's id from workspace_list_panels. Leave it out for the terminal you're running in."},
                },
                "required": ["command"],
            }),
        }
    }

    fn listed(self) -> Value {
        tool_listed(self.name(), self.description(), self.schema(), self.reads())
    }

    async fn run(self, arguments: &Value) -> anyhow::Result<String> {
        let mut daemon = Daemon::connect(&socket()?).await?;
        match self {
            Self::Settings => Ok(serde_json::to_string_pretty(
                &settings::listed(&mut daemon).await?,
            )?),
            Self::ChangeSetting => settings::change(&mut daemon, arguments)
                .await
                .map(|()| DONE.into()),
            Self::ApplyPreset => settings::apply(&mut daemon, arguments)
                .await
                .map(|()| DONE.into()),
            Self::Commands => Ok(serde_json::to_string_pretty(
                &commands::listed(&mut daemon).await?,
            )?),
            Self::RunCommand => commands::run(&mut daemon, arguments).await,
        }
    }
}

#[derive(Debug, PartialEq)]
enum Reply {
    Nothing,
    Now(Value),
    List(Value),
    Call(Call),
    Cancelled(Value),
    Resources(Value),
    Read { id: Value, uri: String },
}

#[derive(Debug, PartialEq)]
struct Call {
    id: Value,
    name: String,
    arguments: Value,
    meta: Value,
}

enum Target {
    Core(CoreTool),
    Theirs(OfferedTool),
    Saved(Box<saved::Saved>),
}

impl Target {
    async fn found(part: Part, name: &str) -> Option<Self> {
        if let Some(tool) = ours(part).find(|tool| tool.name() == name) {
            return Some(Self::Core(tool));
        }
        let offered = offered().await;
        if !saved::shadows(name, &offered) && part.reads() {
            let kept = saved::kept().await;
            let saved = kept.into_iter().find(|saved| saved.name == name)?;
            return Some(Self::Saved(Box::new(saved)));
        }
        theirs(offered, part)
            .into_iter()
            .find(|tool| tool.name == name)
            .map(Self::Theirs)
    }

    async fn label(&self) -> Label {
        match self {
            Self::Core(tool) => labels::core(*tool),
            Self::Theirs(tool) => labels::tool(&tool.typ).await,
            Self::Saved(_) => Label::default(),
        }
    }

    async fn says(&self) -> String {
        match self {
            Self::Core(tool) => labels::core_says(*tool).to_owned(),
            Self::Theirs(tool) => labels::says(&tool.typ).await,
            Self::Saved(saved) => saved.description.clone(),
        }
    }

    async fn run(&self, arguments: &Value) -> anyhow::Result<String> {
        match self {
            Self::Core(tool) => tool.run(arguments).await,
            Self::Theirs(tool) => extension(tool, arguments).await,
            Self::Saved(saved) => anyhow::bail!("{} runs as a script", saved.name),
        }
    }
}

struct Calling {
    call: Call,
    target: Target,
    label: Label,
}

impl Calling {
    async fn of(part: Part, call: Call) -> Result<Self, Value> {
        let refused = |said: &str| answered(call.id.clone(), &errored(said));
        if hold::answers_asks(&call.arguments) {
            return Err(refused(
                "Mozaic didn't run this: it names the request that answers what Mozaic asks about, which is only for the person",
            ));
        }
        let Some(target) = Target::found(part, &call.name).await else {
            return Err(refused(&format!("Mozaic has no tool called {}", call.name)));
        };
        let label = target.label().await;
        Ok(Self {
            call,
            target,
            label,
        })
    }

    async fn held(&self) -> Result<Option<Value>, String> {
        match Session::here() {
            Some(session) if self.label.sends => {
                session
                    .ticket(
                        self.call.meta["claudecode/toolUseId"].as_str(),
                        &self.target.says().await,
                        &hold::title(&self.call.name),
                        &self.call.arguments,
                    )
                    .await
            }
            _ => Ok(None),
        }
    }

    async fn once_allowed(
        self,
        ticket: Value,
        replies: mpsc::UnboundedSender<Value>,
        mut cancelled: oneshot::Receiver<()>,
    ) -> Option<Value> {
        let allowed = match Session::here() {
            Some(session) => {
                let token = &self.call.meta["progressToken"];
                let waiting = still_waiting(&replies, token, WAITING_TO_SEND);
                session.allowed(ticket, &mut cancelled, waiting).await
            }
            None => Err("Mozaic didn't send this: it couldn't ask".to_owned()),
        };
        match allowed {
            Ok(()) => Some(self.ran().await),
            Err(said) if said == CANCELLED => None,
            Err(said) => Some(answered(self.call.id, &errored(&said))),
        }
    }

    async fn ran(self) -> Value {
        let Self {
            call,
            target,
            label,
        } = self;
        let ran = target.run(&call.arguments).await;
        let note = Note {
            what: hold::title(&call.name),
            label,
        };
        if let Some(session) = Session::here()
            && let Err(said) = session.note(&[note]).await
        {
            return answered(call.id, &errored(&said));
        }
        let result = match ran {
            Ok(text) => json!({"content": [{"type": "text", "text": text}]}),
            Err(error) => errored(&format!("{error:#}")),
        };
        answered(call.id, &result)
    }
}

async fn saving(
    call: Call,
    replies: mpsc::UnboundedSender<Value>,
    cancelled: oneshot::Receiver<()>,
) {
    let token = &call.meta["progressToken"];
    let waiting = still_waiting(&replies, token, WAITING_TO_SAVE);
    let tool_use = call.meta["claudecode/toolUseId"]
        .as_str()
        .map(str::to_owned);
    if let Some(said) = saved::save(call.arguments, tool_use, cancelled, waiting).await {
        drop(replies.send(answered(call.id, &said)));
    }
}

async fn ran_saved(
    saved: saved::Saved,
    call: Call,
    replies: mpsc::UnboundedSender<Value>,
    cancelled: oneshot::Receiver<()>,
) {
    let token = &call.meta["progressToken"];
    let waiting = still_waiting(&replies, token, WAITING_TO_CHANGE);
    let tool_use = call.meta["claudecode/toolUseId"]
        .as_str()
        .map(str::to_owned);
    let ran = saved::run(saved, call.arguments, tool_use, cancelled, waiting).await;
    if let Some(ran) = ran {
        drop(replies.send(answered(call.id, &ran)));
    }
}

async fn scripted(
    call: Call,
    replies: mpsc::UnboundedSender<Value>,
    cancelled: oneshot::Receiver<()>,
) {
    let token = &call.meta["progressToken"];
    let waiting = still_waiting(&replies, token, WAITING_TO_CHANGE);
    let tool_use = call.meta["claudecode/toolUseId"]
        .as_str()
        .map(str::to_owned);
    let ran = script::called(call.arguments, tool_use, cancelled, waiting).await;
    if let Some(ran) = ran {
        drop(replies.send(answered(call.id, &ran)));
    }
}

fn errored(said: &str) -> Value {
    json!({"content": [{"type": "text", "text": said}], "isError": true})
}

fn still_waiting(
    replies: &mpsc::UnboundedSender<Value>,
    token: &Value,
    message: &'static str,
) -> impl FnMut() + use<> {
    let replies = replies.clone();
    let token = token.clone();
    let mut progress = 0;
    move || {
        progress += 1;
        if !token.is_null() {
            drop(replies.send(json!({
                "jsonrpc": "2.0",
                "method": "notifications/progress",
                "params": {
                    "progressToken": token,
                    "progress": progress,
                    "message": message,
                },
            })));
        }
    }
}

async fn read_record(uri: &str) -> anyhow::Result<Vec<Value>> {
    let contents = records::read(uri).await?;
    if let Some(session) = Session::here() {
        let note = Note {
            what: uri.to_owned(),
            label: Label::RECORDS,
        };
        session.note(&[note]).await.map_err(anyhow::Error::msg)?;
    }
    Ok(contents)
}

pub async fn serve(part: Part) -> anyhow::Result<()> {
    let input = BufReader::new(tokio::io::stdin());
    serve_over(part, input, tokio::io::stdout()).await
}

async fn serve_over(
    part: Part,
    input: impl AsyncBufRead + Unpin,
    output: impl AsyncWrite + Unpin + Send + 'static,
) -> anyhow::Result<()> {
    let mut lines = input.lines();
    let (replies, queued) = mpsc::unbounded_channel();
    let writer = tokio::spawn(written(output, queued));
    let heard = Arc::new(Mutex::new(listing::Heard::default()));
    let mut watching = None;
    let mut waiting: HashMap<String, oneshot::Sender<()>> = HashMap::new();
    while let Some(line) = lines.next_line().await? {
        let reply = match reply(part, &line) {
            Reply::Nothing => continue,
            Reply::Now(reply) => reply,
            Reply::List(id) => {
                let tools = listed(part).await;
                heard
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .answered(&tools);
                watching.get_or_insert_with(|| watched(part, Arc::clone(&heard), replies.clone()));
                answered(id, &json!({"tools": tools}))
            }
            Reply::Call(call) if call.name == script::NAME && part.reads() => {
                let (cancel, cancelled) = oneshot::channel();
                waiting.insert(call.id.to_string(), cancel);
                tokio::spawn(scripted(call, replies.clone(), cancelled));
                continue;
            }
            Reply::Call(call) if call.name == saved::SAVE && part.acts() => {
                if hold::answers_asks(&call.arguments) {
                    answered(
                        call.id,
                        &errored(
                            "Mozaic didn't save this: it names the request that answers what Mozaic asks about, which is only for the person",
                        ),
                    )
                } else {
                    let (cancel, cancelled) = oneshot::channel();
                    waiting.insert(call.id.to_string(), cancel);
                    tokio::spawn(saving(call, replies.clone(), cancelled));
                    continue;
                }
            }
            Reply::Call(call) => match Calling::of(part, call).await {
                Err(refused) => refused,
                Ok(Calling {
                    call,
                    target: Target::Saved(saved),
                    ..
                }) => {
                    let (cancel, cancelled) = oneshot::channel();
                    waiting.insert(call.id.to_string(), cancel);
                    tokio::spawn(ran_saved(*saved, call, replies.clone(), cancelled));
                    continue;
                }
                Ok(calling) => match calling.held().await {
                    Err(said) => answered(calling.call.id, &errored(&said)),
                    Ok(None) => calling.ran().await,
                    Ok(Some(ticket)) => {
                        let (cancel, cancelled) = oneshot::channel();
                        waiting.insert(calling.call.id.to_string(), cancel);
                        let sending = replies.clone();
                        tokio::spawn(async move {
                            let allowed = calling.once_allowed(ticket, sending.clone(), cancelled);
                            if let Some(reply) = allowed.await {
                                drop(sending.send(reply));
                            }
                        });
                        continue;
                    }
                },
            },
            Reply::Cancelled(id) => {
                if let Some(cancel) = waiting.remove(&id.to_string()) {
                    cancel.send(()).unwrap_or(());
                }
                continue;
            }
            Reply::Resources(id) => answered(id, &json!({"resources": records::listed().await})),
            Reply::Read { id, uri } => match read_record(&uri).await {
                Ok(contents) => answered(id, &json!({"contents": contents})),
                Err(error) => failed(id, -32002, &format!("{error:#}")),
            },
        };
        if replies.send(reply).is_err() {
            break;
        }
    }
    drop(waiting);
    for task in watching.into_iter().flatten() {
        task.abort();
    }
    drop(replies);
    writer.await?
}

fn watched(
    part: Part,
    heard: Arc<Mutex<listing::Heard>>,
    replies: mpsc::UnboundedSender<Value>,
) -> Vec<JoinHandle<()>> {
    let Ok(socket) = socket() else {
        return Vec::new();
    };
    let (look, looks) = mpsc::channel(1);
    let now = move || async move {
        notices::reconcile().await;
        listed_now(part).await
    };
    vec![
        tokio::spawn(listing::follow(socket, LOOK_EVERY, RECONNECT, look)),
        tokio::spawn(listing::announce(heard, looks, now, replies)),
    ]
}

async fn written(
    mut output: impl AsyncWrite + Unpin,
    mut queued: mpsc::UnboundedReceiver<Value>,
) -> anyhow::Result<()> {
    while let Some(reply) = queued.recv().await {
        output.write_all(format!("{reply}\n").as_bytes()).await?;
        output.flush().await?;
    }
    Ok(())
}

fn reply(part: Part, line: &str) -> Reply {
    if line.trim().is_empty() {
        return Reply::Nothing;
    }
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Reply::Now(failed(Value::Null, -32700, "that isn't JSON"));
    };
    let params = &message["params"];
    if message["method"] == "notifications/cancelled" {
        return Reply::Cancelled(params["requestId"].clone());
    }
    let (Some(id), Some(method)) = (message.get("id"), message["method"].as_str()) else {
        return Reply::Nothing;
    };
    match method {
        "initialize" => Reply::Now(answered(id.clone(), &initialized(part, params))),
        "ping" => Reply::Now(answered(id.clone(), &json!({}))),
        "tools/list" => Reply::List(id.clone()),
        "tools/call" => match params["name"].as_str() {
            Some(name) => Reply::Call(Call {
                id: id.clone(),
                name: name.to_owned(),
                arguments: params["arguments"].clone(),
                meta: params["_meta"].clone(),
            }),
            None => Reply::Now(failed(id.clone(), -32602, "which tool?")),
        },
        "resources/list" if part.reads() => Reply::Resources(id.clone()),
        "resources/templates/list" if part.reads() => {
            Reply::Now(answered(id.clone(), &json!({"resourceTemplates": []})))
        }
        "resources/read" if part.reads() => match params["uri"].as_str() {
            Some(uri) => Reply::Read {
                id: id.clone(),
                uri: uri.to_owned(),
            },
            None => Reply::Now(failed(id.clone(), -32602, "which resource?")),
        },
        _ => Reply::Now(failed(id.clone(), -32601, "Mozaic has no such method")),
    }
}

fn answered(id: Value, result: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn failed(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn initialized(part: Part, params: &Value) -> Value {
    let asked = params["protocolVersion"].as_str().unwrap_or(NEWEST);
    let tools = json!({"listChanged": true});
    let capabilities = if part.reads() {
        json!({"tools": tools, "resources": {}})
    } else {
        json!({"tools": tools})
    };
    json!({
        "protocolVersion": if VERSIONS.contains(&asked) { asked } else { NEWEST },
        "capabilities": capabilities,
        "serverInfo": {"name": "mozaic", "version": env!("CARGO_PKG_VERSION")},
        "instructions": std::env::var("MOZAIC_MCP_INSTRUCTIONS").unwrap_or_else(|_| INSTRUCTIONS.to_owned()),
    })
}

async fn offered() -> Vec<OfferedTool> {
    let Ok(socket) = socket() else {
        return Vec::new();
    };
    match Daemon::connect(&socket).await {
        Ok(mut daemon) => confirmed::only(daemon.tools().await.unwrap_or_default()).await,
        Err(_) => Vec::new(),
    }
}

fn theirs(offered: Vec<OfferedTool>, part: Part) -> Vec<OfferedTool> {
    offered
        .into_iter()
        .filter(|tool| part.shows(tool.reads) && !is_ours(&tool.name))
        .collect()
}

fn answering(mut offered: Vec<OfferedTool>) -> Vec<OfferedTool> {
    let mut seen = HashSet::new();
    offered.retain(|tool| seen.insert(tool.name.clone()));
    offered
}

fn is_ours(name: &str) -> bool {
    name == script::NAME || name == saved::SAVE || CoreTool::named(name).is_some()
}

fn ours(part: Part) -> impl Iterator<Item = CoreTool> {
    CoreTool::ALL
        .into_iter()
        .filter(move |tool| part.shows(tool.reads()))
}

struct Scripts {
    run: Value,
    saved: Vec<saved::Saved>,
}

async fn listed(part: Part) -> Vec<Value> {
    let offered = offered().await;
    notices::reconcile().await;
    let scripts = match part.reads() {
        true => Some(Scripts {
            run: script::listed().await,
            saved: saved::kept().await,
        }),
        false => None,
    };
    composed(part, offered, scripts)
}

pub(crate) async fn clashing() -> anyhow::Result<Vec<Clash>> {
    let mut daemon = Daemon::connect(&socket()?).await?;
    let offered = confirmed::quietly(daemon.tools().await?).await?;
    Ok(clashes(&theirs(offered, Part::All)))
}

async fn listed_now(part: Part) -> Option<Vec<Value>> {
    let gathered = async {
        let mut daemon = Daemon::connect(&socket()?).await?;
        let offered = confirmed::quietly(daemon.tools().await?).await?;
        let scripts = match part.reads() {
            true => Some(Scripts {
                run: script::listed_now().await?,
                saved: saved::kept_by(&mut daemon).await.unwrap_or_default(),
            }),
            false => None,
        };
        anyhow::Ok(composed(part, offered, scripts))
    };
    tokio::time::timeout(LOOK_WITHIN, gathered).await.ok()?.ok()
}

fn composed(part: Part, offered: Vec<OfferedTool>, scripts: Option<Scripts>) -> Vec<Value> {
    let saved = scripts
        .as_ref()
        .map(|scripts| saved::listing(&scripts.saved, &offered))
        .unwrap_or_default();
    let theirs = answering(theirs(offered, part));
    ours(part)
        .map(CoreTool::listed)
        .chain(part.acts().then(saved::save_listed))
        .chain(scripts.map(|scripts| scripts.run))
        .chain(theirs.iter().map(as_mcp))
        .chain(saved)
        .collect()
}

fn tool_listed(name: &str, description: &str, schema: Value, reads: bool) -> Value {
    let mut listed = json!({
        "name": name,
        "description": description,
        "inputSchema": schema,
    });
    if reads {
        listed["annotations"] = json!({"readOnlyHint": true});
    }
    listed
}

fn as_mcp(tool: &OfferedTool) -> Value {
    let mut schema: Value = serde_json::from_str(&tool.schema).unwrap_or_else(|_| json!({}));
    schema["type"] = "object".into();
    if tool.strm.is_none() {
        schema["properties"]["terminal"] = json!({
            "type": "string",
            "description": "What it's asked on: a terminal's or another panel's id from workspace_list_panels, or a workspace's from workspace_workspaces. Leave it out for the terminal you're running in.",
        });
    }
    tool_listed(&tool.name, &tool.description, schema, tool.reads)
}

fn payload(tool: &OfferedTool, arguments: &Value) -> Value {
    let mut payload = match arguments {
        Value::Object(_) => arguments.clone(),
        _ => json!({}),
    };
    let schema: Value = serde_json::from_str(&tool.schema).unwrap_or_default();
    if let Some(fields) = payload.as_object_mut() {
        fields.remove("terminal");
        for key in schema["properties"]
            .as_object()
            .into_iter()
            .flat_map(|named| named.keys())
        {
            fields.entry(key.clone()).or_insert(Value::Null);
        }
    }
    payload
}

fn terminal(arguments: &Value) -> anyhow::Result<String> {
    arguments["terminal"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| std::env::var("MOZAIC_TERMINAL").ok())
        .context("say which terminal, by its id from workspace_list_panels")
}

fn as_text(answer: Value, reads: bool) -> anyhow::Result<String> {
    Ok(match answer {
        Value::Null if reads => "Nothing.".into(),
        Value::Null => DONE.into(),
        Value::String(text) => text,
        answer => serde_json::to_string_pretty(&answer)?,
    })
}

async fn extension(tool: &OfferedTool, arguments: &Value) -> anyhow::Result<String> {
    as_text(asked(tool, arguments).await?, tool.reads)
}

async fn asked(tool: &OfferedTool, arguments: &Value) -> anyhow::Result<Value> {
    let stream = match &tool.strm {
        Some(stream) => stream.clone(),
        None => terminal(arguments)?,
    };
    let payload = payload(tool, arguments);
    let mut daemon = Daemon::connect(&socket()?).await?;
    match tool.kind {
        ToolKind::Query => daemon.query(&stream, &tool.typ, &payload).await,
        ToolKind::Request => daemon.request(&stream, &tool.typ, &payload).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now_from(part: Part, line: &str) -> Value {
        match reply(part, line) {
            Reply::Now(value) => value,
            other => panic!("{line} got {other:?}"),
        }
    }

    fn now(line: &str) -> Value {
        now_from(Part::All, line)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn another_call_is_answered_while_a_script_runs_and_after_it_is_stopped() {
        use tokio::io::AsyncReadExt;
        let lines = [
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "mozaic_run_script", "arguments": {"script": "for (;;) {}"}}}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}),
        ]
        .map(|line| line.to_string())
        .join("\n");
        let (output, mut read) = tokio::io::duplex(1 << 16);
        let input = BufReader::new(std::io::Cursor::new(lines.into_bytes()));
        serve_over(Part::Reads, input, output).await.unwrap();
        let mut written = String::new();
        read.read_to_string(&mut written).await.unwrap();
        let replies: Vec<Value> = written
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(replies[0]["id"], 2);
        assert_eq!(replies[1]["id"], 1);
        assert_eq!(replies[1]["result"]["isError"], true);
        assert_eq!(
            replies[1]["result"]["content"][0]["text"],
            "the script ran longer than 10 seconds"
        );
    }

    #[test]
    fn initialize_agrees_on_a_version_mozaic_speaks_and_offers_tools_and_records_to_read() {
        let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{}}}"#;
        let agreed = now(initialize);
        assert_eq!(agreed["id"], 1);
        assert_eq!(agreed["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(
            agreed["result"]["capabilities"],
            json!({"tools": {"listChanged": true}, "resources": {}})
        );
        assert_eq!(
            now_from(Part::Acts, initialize)["result"]["capabilities"],
            json!({"tools": {"listChanged": true}})
        );
        let newer = now(
            r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2099-01-01"}}"#,
        );
        assert_eq!(newer["result"]["protocolVersion"], NEWEST);
    }

    #[test]
    fn records_are_listed_and_read_only_where_mozaic_reads() {
        let list = r#"{"jsonrpc":"2.0","id":7,"method":"resources/list"}"#;
        assert_eq!(reply(Part::Reads, list), Reply::Resources(json!(7)));
        assert_eq!(now_from(Part::Acts, list)["error"]["code"], -32601);
        assert_eq!(
            now_from(
                Part::Reads,
                r#"{"jsonrpc":"2.0","id":10,"method":"resources/templates/list"}"#
            )["result"],
            json!({"resourceTemplates": []})
        );
        assert_eq!(
            reply(
                Part::All,
                r#"{"jsonrpc":"2.0","id":8,"method":"resources/read","params":{"uri":"mozaic://git/records"}}"#
            ),
            Reply::Read {
                id: json!(8),
                uri: "mozaic://git/records".into(),
            }
        );
        assert_eq!(
            now(r#"{"jsonrpc":"2.0","id":9,"method":"resources/read","params":{}}"#)["error"]["code"],
            -32602
        );
    }

    #[test]
    fn tools_split_into_reads_and_acts_and_calls_are_handed_on() {
        assert_eq!(
            reply(
                Part::All,
                r#"{"jsonrpc":"2.0","id":"a","method":"tools/list"}"#
            ),
            Reply::List(json!("a"))
        );
        assert_eq!(
            reply(
                Part::All,
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"workspace_list_panels","arguments":{}}}"#
            ),
            Reply::Call(Call {
                id: json!(3),
                name: "workspace_list_panels".into(),
                arguments: json!({}),
                meta: Value::Null,
            })
        );
        assert_eq!(
            reply(
                Part::All,
                r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#
            ),
            Reply::Cancelled(json!(3))
        );
        assert!(Part::Reads.shows(true) && !Part::Reads.shows(false));
        assert!(Part::Acts.shows(false) && !Part::Acts.shows(true));
        assert_eq!(Part::named(&["reads".into()]), Some(Part::Reads));
        assert_eq!(Part::named(&["writes".into()]), None);
    }

    #[test]
    fn an_extension_tool_takes_a_terminal_unless_it_names_its_stream() {
        let tool = OfferedTool {
            name: "git_current_repo".into(),
            typ: "mozaic:git/current-repo".into(),
            kind: ToolKind::Query,
            description: "The repo.".into(),
            schema: json!({"type": "object", "properties": {}, "required": []}).to_string(),
            reads: true,
            strm: None,
            answers: None,
        };
        let listed = as_mcp(&tool);
        assert_eq!(listed["name"], "git_current_repo");
        assert_eq!(listed["annotations"]["readOnlyHint"], true);
        assert_eq!(
            listed["inputSchema"]["properties"]["terminal"]["type"],
            "string"
        );
        let pooled = as_mcp(&OfferedTool {
            reads: false,
            strm: Some("mozaic:workspace".into()),
            ..tool
        });
        assert_eq!(pooled["inputSchema"]["properties"]["terminal"], Value::Null);
        assert_eq!(pooled["annotations"], Value::Null);
    }

    #[test]
    fn the_core_offers_its_own_tools_split_into_reads_and_acts_and_wins_a_shared_name() {
        let names = |part: Part| -> Vec<&str> { ours(part).map(CoreTool::name).collect() };
        assert_eq!(names(Part::Reads), ["mozaic_settings", "mozaic_commands"]);
        assert_eq!(
            names(Part::Acts),
            [
                "mozaic_change_setting",
                "mozaic_apply_preset",
                "mozaic_run_command"
            ]
        );
        let listed = CoreTool::Settings.listed();
        assert_eq!(listed["annotations"]["readOnlyHint"], true);
        assert_eq!(listed["inputSchema"]["type"], "object");
        assert_eq!(CoreTool::ApplyPreset.listed()["annotations"], Value::Null);
        assert_eq!(
            CoreTool::named("mozaic_change_setting"),
            Some(CoreTool::ChangeSetting)
        );
        let tool = |name: &str| OfferedTool {
            name: name.into(),
            typ: "acme:mozaic/settings".into(),
            kind: ToolKind::Query,
            description: String::new(),
            schema: "{}".into(),
            reads: true,
            strm: None,
            answers: None,
        };
        let kept: Vec<String> = theirs(
            vec![tool("mozaic_settings"), tool("mozaic_history")],
            Part::All,
        )
        .into_iter()
        .map(|tool| tool.name)
        .collect();
        assert_eq!(kept, ["mozaic_history"]);
    }

    #[test]
    fn saving_is_offered_where_mozaic_acts_and_saved_scripts_where_it_reads() {
        let kept = || saved::Saved {
            name: "cards_with_no_size".into(),
            description: "Lists.".into(),
            language: "javascript".into(),
            extension: None,
            script: "return 1;".into(),
            uses: Vec::new(),
            changes: Vec::new(),
            inputs: Vec::new(),
        };
        let names = |part: Part| -> Vec<String> {
            let scripts = part.reads().then(|| Scripts {
                run: json!({"name": script::NAME}),
                saved: vec![kept()],
            });
            composed(part, Vec::new(), scripts)
                .iter()
                .map(|tool| tool["name"].as_str().unwrap().to_owned())
                .collect()
        };
        let reads = names(Part::Reads);
        assert!(reads.contains(&"cards_with_no_size".to_owned()));
        assert!(!reads.contains(&saved::SAVE.to_owned()));
        let acts = names(Part::Acts);
        assert!(acts.contains(&saved::SAVE.to_owned()));
        assert!(!acts.contains(&"cards_with_no_size".to_owned()));
        assert!(!names(Part::All).iter().any(|name| name.contains("answer")));
    }

    #[test]
    fn a_shared_name_is_listed_once_as_the_extension_that_answers_it() {
        let tool = |typ: &str| OfferedTool {
            name: "git_current_repo".into(),
            typ: typ.into(),
            kind: ToolKind::Query,
            description: typ.into(),
            schema: "{}".into(),
            reads: true,
            strm: None,
            answers: None,
        };
        let offered = vec![tool("me:git/current-repo"), tool("mozaic:git/current-repo")];
        let listed = composed(Part::Reads, offered, None);
        let shared: Vec<&Value> = listed
            .iter()
            .filter(|listed| listed["name"] == "git_current_repo")
            .collect();
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0]["description"], "me:git/current-repo");
    }

    #[test]
    fn arguments_left_out_are_sent_as_null_and_the_terminal_isnt_sent() {
        let tool = OfferedTool {
            name: "terminal_command_output".into(),
            typ: "mozaic:terminal/command-output".into(),
            kind: ToolKind::Request,
            description: "What a command printed.".into(),
            schema: json!({"type": "object", "properties": {"command": {"type": "string"}}, "required": []}).to_string(),
            reads: true,
            strm: None,
            answers: None,
        };
        assert_eq!(
            payload(&tool, &json!({"terminal": "terminal:a"})),
            json!({"command": null})
        );
        assert_eq!(
            payload(&tool, &json!({"command": "7"})),
            json!({"command": "7"})
        );
    }

    #[test]
    fn notifications_get_no_reply_and_unknown_methods_or_bad_json_get_errors() {
        assert_eq!(
            reply(
                Part::All,
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
            ),
            Reply::Nothing
        );
        assert_eq!(reply(Part::All, "  "), Reply::Nothing);
        assert_eq!(
            now(r#"{"jsonrpc":"2.0","id":4,"method":"prompts/list"}"#)["error"]["code"],
            -32601
        );
        assert_eq!(now("{not json")["error"]["code"], -32700);
        assert_eq!(
            now(r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#)["result"],
            json!({})
        );
    }
}
