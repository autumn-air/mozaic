use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use mozaic_catalog::{Extension, Source};
use mozaic_window::{OfferedTool, ToolKind};
use mozaicd::Paths;
use serde_json::{Map, Value, json};
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::hold::{self, Note, Running, Session};
use super::labels::{self, Label};
use super::saved::{Offer, Saved};
use super::{CoreTool, Part, as_mcp, asked, offered, ours, records, theirs, tool_listed};
use crate::clashes::package_of;
use crate::daemon::{Daemon, socket};
use changes::{Asking, Change, List, Maker, Outcome, Use, Used};
use engines::{Declared, Found as Installed};
use rules::{Places, Rules};
use sandbox::{Called, Code, LIMITS, Limits, Ran, Tools};

mod changes;
mod compiled;
mod config;
mod engines;
mod rules;
mod sandbox;

pub(super) const NAME: &str = "mozaic_run_script";
pub(super) const DESCRIBE: &str = "describe";
pub(super) const INPUT: &str = "input";
const BUILT_IN: &str = crate::engines::BUILT_IN;
const DESCRIPTION: &str = "Runs a JavaScript script that calls Mozaic's tools and gives you only what it returns, so long answers stay out of your context. Use it when you would call several of these tools, when one answers much more than you need, or when you have several changes for the person to approve together. Call a tool as `await mozaic.tool_name(arguments)`, with the tool's name, without any `mcp__mozaic__` or `mcp__mozaic-act__` before it, and the arguments it takes on its own; it answers parsed JSON. `await mozaic.describe(\"tool_name\")` answers that tool's argument and answer schemas. End with `return`. When a script is likely to be useful again, offer to save it as a tool with `mozaic_save_script`. Reading tools run at once. A tool that only changes things on this machine is written down instead and answers that it is waiting: nothing changes while the script runs, and if it fails the list is dropped. When it ends, the person is shown the whole list and answers it once, unless their auto mode setting runs it without asking; then the changes are made in order, and you are told which were made. So a script can't use a change's answer. Tools that send something out, delete or destroy, or don't say how risky they are aren't there, nor are ones a permission rule denies or asks about: call those on their own. The script can't reach files or the network. Limits: 10 seconds, 128 MB, 100 calls, 25,000 characters returned, and 20,000 for a script that changes things together with what it changes.";
const LANGUAGES: &str = "`language` picks another language, run by an extension's own engine under the same limits and calling the same tools:";
const DESCRIBED: usize = 300;
const CACHE: &str = "script-engines";
const WAITING: &str = "written down, and nothing has changed yet. It is made after the script ends, if the person says yes or their auto mode runs it";

pub(super) async fn listed() -> Value {
    listing(&installed().await)
}

pub(super) async fn listed_now() -> anyhow::Result<Value> {
    Ok(listing(&declared(&records::installed().await?)))
}

fn listing(declared: &[Declared]) -> Value {
    let others = engines::offered(declared);
    let mut languages = vec![BUILT_IN];
    languages.extend(others.iter().map(|one| one.row.language.as_str()));
    let schema = json!({
        "type": "object",
        "properties": {
            "script": {"type": "string", "description": "The body of an async JavaScript function, or the script as another `language` writes it."},
            "language": {"type": "string", "enum": languages, "description": "Left out, javascript."},
        },
        "required": ["script"],
    });
    let mut description = DESCRIPTION.to_owned();
    if !others.is_empty() {
        let each: Vec<String> = others
            .iter()
            .map(|one| {
                format!(
                    "{}, from {}: {}",
                    one.row.language,
                    one.found.package,
                    described(&one.row.description)
                )
            })
            .collect();
        description = format!("{description} {LANGUAGES} {}", each.join(" "));
    }
    tool_listed(NAME, &description, schema, true)
}

fn described(description: &str) -> String {
    let words = description.split_whitespace().collect::<Vec<_>>().join(" ");
    words
        .chars()
        .filter(|one| !labels::hidden(*one))
        .take(DESCRIBED)
        .collect()
}

fn installed_as(extension: &Extension) -> Installed {
    let folder = Path::new(&extension.folder);
    let declares = std::fs::read_to_string(folder.join("mozaic.toml"))
        .is_ok_and(|manifest| manifest.contains(crate::engines::TABLE));
    Installed {
        package: extension.pkg.clone(),
        folder: folder.to_owned(),
        added: declares && extension.source != Source::Shipped && labels::added(folder),
    }
}

async fn installed() -> Vec<Declared> {
    declared(&records::installed().await.unwrap_or_default())
}

fn declared(extensions: &[Extension]) -> Vec<Declared> {
    let found: Vec<Installed> = extensions.iter().map(installed_as).collect();
    engines::declared(&found)
}

struct Engine {
    declared: Declared,
    wasm: Vec<u8>,
}

impl Engine {
    async fn chosen(language: &Value) -> Result<Option<Self>, String> {
        let language = match language {
            Value::Null => return Ok(None),
            Value::String(language) if language == BUILT_IN => return Ok(None),
            Value::String(language) => language,
            _ => return Err("say `language` as a name, such as javascript".to_owned()),
        };
        let declared = installed().await;
        let (one, wasm) = engines::pick(&declared, language)?;
        Ok(Some(Self {
            declared: one.clone(),
            wasm,
        }))
    }

    fn note(&self) -> Option<Note> {
        self.declared.found.added.then(|| Note {
            what: format!("what {} wrote", self.declared.said()),
            label: Label {
                untrusted: true,
                ..Label::default()
            },
        })
    }

    fn package(&self) -> &str {
        &self.declared.found.package
    }

    fn used(&self) -> Used<'_> {
        Used {
            language: &self.declared.row.language,
            extension: &self.declared.found.package,
        }
    }
}

fn code(engine: Option<&Engine>) -> Result<Code, String> {
    let Some(engine) = engine else {
        return Code::built_in()
            .map_err(|error| format!("the script engine didn't start: {error:#}"));
    };
    let cache = Paths::from_env()
        .map_err(|error| format!("{error:#}"))?
        .cache
        .join(CACHE);
    Code::added(&engine.wasm, &cache)
        .map_err(|why| format!("{} can't run: {why}", engine.declared.said()))
}

pub(super) struct Run {
    pub source: String,
    pub language: Value,
    pub extension: Option<Option<String>>,
    pub only: Option<Vec<String>>,
    pub input: Value,
}

pub(super) async fn called(
    arguments: Value,
    call: Option<String>,
    cancelled: oneshot::Receiver<()>,
    waiting: impl FnMut(),
) -> Option<Value> {
    let Some(source) = arguments["script"].as_str().map(str::to_owned) else {
        let said = Err("say what to run, in `script`".to_owned());
        return Some(result(said, &[]));
    };
    let asked = Run {
        source,
        language: arguments["language"].clone(),
        extension: None,
        only: None,
        input: json!({}),
    };
    run(asked, call, cancelled, waiting).await
}

pub(super) async fn run(
    asked: Run,
    call: Option<String>,
    mut cancelled: oneshot::Receiver<()>,
    waiting: impl FnMut(),
) -> Option<Value> {
    let Run {
        source: script,
        language,
        extension,
        only,
        input,
    } = asked;
    let engine = match Engine::chosen(&language).await {
        Ok(engine) => engine,
        Err(reason) => return Some(result(Err(reason), &[])),
    };
    if let Some(approved) = extension
        && approved.as_deref() != engine.as_ref().map(Engine::package)
    {
        let said = Err(
            "the engine for this script's language comes from somewhere else than when it was saved. Offer it again with mozaic_save_script"
                .to_owned(),
        );
        return Some(result(said, &[]));
    }
    let tools = Mozaic::new(Handle::current(), only, input);
    let notes = Arc::clone(&tools.notes);
    let list = Arc::clone(&tools.list);
    let source = script.clone();
    let ran = tokio::task::spawn_blocking(move || {
        let code = code(engine.as_ref())?;
        if let Some(note) = engine.as_ref().and_then(Engine::note) {
            tools
                .notes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(note);
        }
        Ok::<_, String>((ran(&code, &script, LIMITS, tools), engine))
    })
    .await;
    let notes = read(&notes);
    let session = Session::here();
    let recorded = match &session {
        Some(session) => session.note(&notes).await,
        None => Ok(()),
    };
    let list = std::mem::take(&mut *list.lock().unwrap_or_else(PoisonError::into_inner));
    let (ran, engine) = match ran {
        Ok(Ok(ran)) => ran,
        Ok(Err(reason)) => return Some(result(Err(reason), &[])),
        Err(error) => {
            let said = Err(format!("the script engine failed: {error}"));
            return Some(result(said, &[]));
        }
    };
    let returned = recorded.and(ran.returned);
    if list.changes.is_empty() {
        return Some(result(returned, &ran.tools));
    }
    let returned = match returned {
        Ok(returned) => returned,
        Err(reason) => {
            let dropped = format!("{reason}\n\nNothing was changed, as the script failed.");
            return Some(result(Err(dropped), &ran.tools));
        }
    };
    let untrusted = untrusted(&notes);
    let asking = Asking {
        call: call.as_deref(),
        script: &source,
        read: &untrusted,
        engine: engine.as_ref().map(Engine::used),
    };
    let outcome = list
        .run(session.as_ref(), &Here, &asking, &mut cancelled, waiting)
        .await;
    let said = match outcome {
        Outcome::Cancelled => return None,
        Outcome::Refused(why) => Err(format!("{returned}\n\nNothing was changed: {why}")),
        Outcome::Made { answers, stopped } => {
            let answers = kept(session.as_ref(), &list, answers).await;
            let report = list.report(&answers, stopped.as_deref());
            let text = format!("{returned}\n\n{}", shortened(report, LIMITS.characters));
            match stopped {
                None => Ok(text),
                Some(_) => Err(text),
            }
        }
    };
    Some(result(said, &ran.tools))
}

fn untrusted(notes: &[Note]) -> Vec<String> {
    let mut read: Vec<String> = Vec::new();
    for note in notes.iter().filter(|note| note.label.untrusted) {
        if !read.contains(&note.what) {
            read.push(note.what.clone());
        }
    }
    read
}

async fn kept(session: Option<&Session<Running>>, list: &List, answers: Vec<Value>) -> Vec<Value> {
    let notes: Vec<Note> = list
        .changes
        .iter()
        .take(answers.len() + 1)
        .map(|change| Note {
            what: hold::title(&change.tool),
            label: change.label,
        })
        .collect();
    match session {
        Some(session) if session.note(&notes).await.is_err() => vec![Value::Null; answers.len()],
        _ => answers,
    }
}

struct Here;

impl Maker for Here {
    async fn unchanged(&self, change: &Change) -> bool {
        let offered = theirs(offered().await, Part::Acts);
        let mut named = offered.iter().filter(|tool| tool.name == change.tool);
        let (Some(tool), None) = (named.next(), named.next()) else {
            return false;
        };
        let label = labels::tool(&tool.typ).await;
        let level = labels::level(&tool.typ).await.0;
        *tool == change.defined
            && label == change.label
            && changes::use_of(level, label) == Use::Later
            && Rules::read(&Places::here())
                .refusal(rules::ACTS, &change.tool)
                .is_none()
    }

    async fn make(&self, change: &Change) -> Result<Value, String> {
        let said = |error: anyhow::Error| format!("{error:#}");
        let mut daemon = Daemon::connect(&socket().map_err(said)?)
            .await
            .map_err(said)?;
        let Change {
            defined,
            stream,
            payload,
            ..
        } = change;
        match defined.kind {
            ToolKind::Query => daemon.query(stream, &defined.typ, payload).await,
            ToolKind::Request => daemon.request(stream, &defined.typ, payload).await,
        }
        .map_err(said)
    }
}

fn read(notes: &Mutex<Vec<Note>>) -> Vec<Note> {
    notes.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn ran(code: &Code, script: &str, limits: Limits, tools: impl Tools + 'static) -> Ran {
    let ran = sandbox::run(code, script, limits, tools);
    let returned = match ran.returned {
        Ok(json) => fitting(shown(json), limits.characters),
        Err(reason) => Err(shortened(reason, limits.characters)),
    };
    Ran {
        returned,
        tools: ran.tools,
    }
}

fn shown(json: String) -> String {
    match serde_json::from_str(&json) {
        Ok(Value::Null) => "Nothing.".to_owned(),
        Ok(Value::String(text)) => text,
        _ => json,
    }
}

fn fitting(text: String, limit: usize) -> Result<String, String> {
    let length = text.chars().count();
    if length <= limit {
        return Ok(text);
    }
    Err(format!(
        "the script returned {length} characters, over the limit of {limit}. Return less: filter the answers, pick fields, or count them"
    ))
}

fn shortened(reason: String, limit: usize) -> String {
    let length = reason.chars().count();
    if length <= limit {
        return reason;
    }
    let start: String = reason.chars().take(limit).collect();
    format!("{start}\n(an error of {length} characters, cut at {limit})")
}

fn result(returned: Result<String, String>, tools: &[(String, u32)]) -> Value {
    let failed = returned.is_err();
    let text = returned.unwrap_or_else(|reason| reason);
    let counts: Map<String, Value> = tools
        .iter()
        .map(|(tool, times)| (tool.clone(), json!(times)))
        .collect();
    let mut result = json!({
        "content": [
            {"type": "text", "text": text},
            {"type": "text", "text": record(tools)},
        ],
        "_meta": {"mozaic/calls": counts},
    });
    if failed {
        result["isError"] = true.into();
    }
    result
}

fn record(tools: &[(String, u32)]) -> String {
    if tools.is_empty() {
        return "Tools this script called: none.".to_owned();
    }
    let each: Vec<String> = tools
        .iter()
        .map(|(tool, times)| format!("{tool} ×{times}"))
        .collect();
    format!("Tools this script called: {}.", each.join(", "))
}

enum Found<'a> {
    Core(CoreTool),
    Extension(&'a OfferedTool),
}

struct Toolbox {
    offered: Vec<OfferedTool>,
    rules: Rules,
    only: Option<Vec<String>>,
}

impl Toolbox {
    fn new(offered: Vec<OfferedTool>, rules: Rules) -> Self {
        Self {
            offered: theirs(offered, Part::All),
            rules,
            only: None,
        }
    }

    fn limited_to(self, only: Option<Vec<String>>) -> Self {
        Self { only, ..self }
    }

    fn find(&self, name: &str) -> Result<Found<'_>, String> {
        if let Some(only) = &self.only
            && !only.iter().any(|tool| tool == name)
        {
            return Err(format!(
                "a saved script can call only the tools it listed when it was saved, and {name} isn't one. Offer it again with mozaic_save_script"
            ));
        }
        let found = self.named(name)?;
        let server = match &found {
            Found::Extension(tool) if !tool.reads => rules::ACTS,
            _ => rules::READS,
        };
        match self.rules.refusal(server, name) {
            Some(refusal) => Err(refusal),
            None => Ok(found),
        }
    }

    fn named(&self, name: &str) -> Result<Found<'_>, String> {
        if let Some(tool) = ours(Part::Reads).find(|tool| tool.name() == name) {
            return Ok(Found::Core(tool));
        }
        if CoreTool::named(name).is_some() {
            return Err(alone(
                name,
                "it can send out or change what your agent may do",
            ));
        }
        let named: Vec<&OfferedTool> = self
            .offered
            .iter()
            .filter(|tool| tool.name == name)
            .collect();
        match named[..] {
            [tool] => Ok(Found::Extension(tool)),
            [] => Err(format!("Mozaic has no tool a script can call named {name}")),
            _ => Err(format!(
                "a script can't call {name}, as {} both offer it",
                named
                    .iter()
                    .map(|tool| package_of(tool))
                    .collect::<Vec<_>>()
                    .join(" and ")
            )),
        }
    }

    fn describe(&self, name: &str) -> Result<Value, String> {
        let (listed, answers) = match self.find(name)? {
            Found::Core(tool) => (tool.listed(), None),
            Found::Extension(tool) => (as_mcp(tool), tool.answers.as_deref()),
        };
        Ok(json!({
            "name": name,
            "description": listed["description"],
            "arguments": listed["inputSchema"],
            "answers": answers.and_then(|schema| serde_json::from_str::<Value>(schema).ok()),
        }))
    }
}

fn alone(tool: &str, why: &str) -> String {
    format!("a script can't call {tool}, as {why}. Call {tool} on its own, outside a script")
}

struct Mozaic {
    runtime: Handle,
    toolbox: Option<Toolbox>,
    session: Arc<Option<Session<Running>>>,
    notes: Arc<Mutex<Vec<Note>>>,
    list: Arc<Mutex<List>>,
    only: Option<Vec<String>>,
    input: Value,
}

impl Mozaic {
    fn new(runtime: Handle, only: Option<Vec<String>>, input: Value) -> Self {
        Self {
            only,
            input,
            runtime,
            toolbox: None,
            session: Arc::new(Session::here()),
            notes: Arc::default(),
            list: Arc::default(),
        }
    }

    fn toolbox(&mut self, left: Duration) -> Result<&Toolbox, String> {
        if self.toolbox.is_none() {
            let listed = self
                .runtime
                .block_on(async { tokio::time::timeout(left, offered()).await })
                .map_err(|_| "mozaicd didn't list its tools in time".to_owned())?;
            let toolbox = Toolbox::new(listed, Rules::read(&Places::here()));
            self.toolbox = Some(toolbox.limited_to(self.only.clone()));
        }
        self.toolbox
            .as_ref()
            .ok_or_else(|| "the tools weren't listed".to_owned())
    }
}

impl Tools for Mozaic {
    fn call(&mut self, tool: &str, arguments: &str, left: Duration) -> Called {
        let runtime = self.runtime.clone();
        let session = Arc::clone(&self.session);
        let notes = Arc::clone(&self.notes);
        let list = Arc::clone(&self.list);
        if tool == INPUT {
            return not_run(Ok(self.input.to_string()));
        }
        let toolbox = match self.toolbox(left) {
            Ok(toolbox) => toolbox,
            Err(reason) => return not_run(Err(reason)),
        };
        let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
        if tool == DESCRIBE {
            let name = arguments.as_str().unwrap_or_default();
            return not_run(
                toolbox
                    .describe(name)
                    .map(|described| described.to_string()),
            );
        }
        let found = match toolbox.find(tool) {
            Ok(found) => found,
            Err(reason) => return not_run(Err(reason)),
        };
        let label = runtime.block_on(label(&found));
        if let Found::Extension(acting) = &found
            && !acting.reads
        {
            let level = runtime.block_on(labels::level(&acting.typ)).0;
            match changes::use_of(level, label) {
                Use::No(why) => return not_run(Err(alone(tool, why))),
                Use::Later => return written(&list, acting, label, &arguments),
                Use::Now if hold::answers_asks(&arguments) => {
                    return not_run(Err(alone(tool, "it names what answers Mozaic's asks")));
                }
                Use::Now => {}
            }
        }
        if label.sends
            && let Some(session) = session.as_ref()
            && runtime.block_on(session.may_hold_both(&read(&notes)))
        {
            return not_run(Err(format!(
                "a script can't call {tool}, as it sends out and this session has read text others wrote and private data. Call it on its own, outside a script, so the person can be asked"
            )));
        }
        let note = Note {
            what: hold::title(tool),
            label,
        };
        notes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(note);
        let answer = runtime.block_on(async {
            tokio::time::timeout(left, answer(found, &arguments))
                .await
                .map_err(|_| format!("{tool} didn't answer in time"))?
                .map_err(|error| format!("{tool}: {error:#}"))
        });
        Called {
            answer: answer.map(|answer| answer.to_string()),
            tool_ran: true,
        }
    }
}

fn written(list: &Mutex<List>, tool: &OfferedTool, label: Label, arguments: &Value) -> Called {
    let here = std::env::var("MOZAIC_TERMINAL").ok();
    let added = Change::written(tool, label, arguments, here.as_deref()).and_then(|change| {
        list.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(change)
    });
    match added {
        Ok(()) => Called {
            answer: Ok(json!({ "waiting": WAITING }).to_string()),
            tool_ran: true,
        },
        Err(reason) => not_run(Err(reason)),
    }
}

fn not_run(answer: Result<String, String>) -> Called {
    Called {
        answer,
        tool_ran: false,
    }
}

async fn label(found: &Found<'_>) -> Label {
    match found {
        Found::Core(tool) => labels::core(*tool),
        Found::Extension(tool) => labels::tool(&tool.typ).await,
    }
}

async fn answer(found: Found<'_>, arguments: &Value) -> anyhow::Result<Value> {
    match found {
        Found::Core(tool) => {
            let text = tool.run(arguments).await?;
            Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
        }
        Found::Extension(tool) => asked(tool, arguments).await,
    }
}

fn covered(name: &str, rules: &Rules) -> Option<String> {
    rules
        .refusal(rules::READS, NAME)
        .map(|why| format!("Mozaic didn't run {name}, as it runs as a script and {why}"))
}

pub(super) fn ruled_out(name: &str) -> Option<String> {
    covered(name, &Rules::read(&Places::here()))
}

async fn changes(toolbox: &Toolbox, name: &str) -> Result<bool, String> {
    let Found::Extension(tool) = toolbox.find(name)? else {
        return Ok(false);
    };
    if tool.reads {
        return Ok(false);
    }
    let label = labels::tool(&tool.typ).await;
    match changes::use_of(labels::level(&tool.typ).await.0, label) {
        Use::No(why) => Err(alone(name, why)),
        Use::Later => Ok(true),
        Use::Now => Ok(false),
    }
}

pub(super) async fn saving(offer: Offer) -> Result<Saved, String> {
    let engine = Engine::chosen(&offer.language).await?;
    let toolbox = Toolbox::new(offered().await, Rules::read(&Places::here()));
    let mut changing = Vec::new();
    for tool in &offer.uses {
        if changes(&toolbox, tool).await? {
            changing.push(tool.clone());
        }
    }
    Ok(Saved {
        name: offer.name,
        description: offer.description,
        language: engine
            .as_ref()
            .map_or(BUILT_IN, |engine| &engine.declared.row.language)
            .to_owned(),
        extension: engine.as_ref().map(|engine| engine.package().to_owned()),
        script: offer.script,
        uses: offer.uses,
        changes: changing,
        inputs: offer.inputs,
    })
}

#[cfg(test)]
#[path = "script_tests.rs"]
mod tests;
