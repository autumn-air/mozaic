use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use mozaic_window::OfferedTool;
use serde_json::{Map, Value, json};
use tokio::runtime::Handle;

use super::hold::{self, Note, Running, Session};
use super::labels::{self, Label};
use super::{CoreTool, Part, as_mcp, asked, offered, ours, theirs, tool_listed};
use rules::{Places, Rules};
use sandbox::{Called, LIMITS, Limits, Ran, Tools};

mod config;
mod rules;
mod sandbox;

pub(super) const NAME: &str = "mozaic_run_script";
const DESCRIBE: &str = "describe";
const DESCRIPTION: &str = "Runs a JavaScript script that calls Mozaic's reading tools and gives you only what it returns, so long answers stay out of your context. Use it when you would call several of these tools, or when one answers much more than you need. Call a tool as `await mozaic.tool_name(arguments)`, with the tool's name, without any `mcp__mozaic__` before it, and the arguments it takes on its own; it answers parsed JSON. `await mozaic.describe(\"tool_name\")` answers that tool's argument and answer schemas. End with `return`. Tools that change anything aren't there, nor are ones a permission rule denies or asks about, and the script can't reach files or the network. Limits: 10 seconds, 128 MB, 100 calls, 25,000 characters returned.";

pub(super) fn listed() -> Value {
    let schema = json!({
        "type": "object",
        "properties": {
            "script": {"type": "string", "description": "The body of an async JavaScript function."},
        },
        "required": ["script"],
    });
    tool_listed(NAME, DESCRIPTION, schema, true)
}

pub(super) async fn called(arguments: Value) -> Value {
    let Some(script) = arguments["script"].as_str().map(str::to_owned) else {
        return result(Err("say what to run, in `script`".to_owned()), &[]);
    };
    let tools = Mozaic::new(Handle::current());
    let notes = Arc::clone(&tools.notes);
    let ran = tokio::task::spawn_blocking(move || ran(&script, LIMITS, tools)).await;
    let notes = read(&notes);
    let recorded = match Session::here() {
        Some(session) => session.note(&notes).await,
        None => Ok(()),
    };
    match (ran, recorded) {
        (Ok(ran), Ok(())) => result(ran.returned, &ran.tools),
        (Ok(ran), Err(reason)) => result(Err(reason), &ran.tools),
        (Err(error), _) => result(Err(format!("the script engine failed: {error}")), &[]),
    }
}

fn read(notes: &Mutex<Vec<Note>>) -> Vec<Note> {
    notes.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn ran(script: &str, limits: Limits, tools: impl Tools + 'static) -> Ran {
    let ran = sandbox::run(script, limits, tools);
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
}

impl Toolbox {
    fn new(offered: Vec<OfferedTool>, rules: Rules) -> Self {
        Self {
            offered: theirs(offered, Part::Reads),
            rules,
        }
    }

    fn find(&self, name: &str) -> Result<Found<'_>, String> {
        let found = self.named(name)?;
        match self.rules.refusal(name) {
            Some(refusal) => Err(refusal),
            None => Ok(found),
        }
    }

    fn named(&self, name: &str) -> Result<Found<'_>, String> {
        if let Some(tool) = ours(Part::Reads).find(|tool| tool.name() == name) {
            return Ok(Found::Core(tool));
        }
        let named: Vec<&OfferedTool> = self
            .offered
            .iter()
            .filter(|tool| tool.name == name)
            .collect();
        match named[..] {
            [tool] => Ok(Found::Extension(tool)),
            [] => Err(format!(
                "Mozaic has no tool a script can call named {name}. A script calls only the tools that read"
            )),
            _ => Err(format!(
                "a script can't call {name}, as {} both offer it",
                named
                    .iter()
                    .map(|tool| extension_of(tool))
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

fn extension_of(tool: &OfferedTool) -> &str {
    tool.typ
        .split_once('/')
        .map_or(&tool.typ, |(package, _)| package)
}

struct Mozaic {
    runtime: Handle,
    toolbox: Option<Toolbox>,
    session: Arc<Option<Session<Running>>>,
    notes: Arc<Mutex<Vec<Note>>>,
}

impl Mozaic {
    fn new(runtime: Handle) -> Self {
        Self {
            runtime,
            toolbox: None,
            session: Arc::new(Session::here()),
            notes: Arc::default(),
        }
    }

    fn toolbox(&mut self, left: Duration) -> Result<&Toolbox, String> {
        if self.toolbox.is_none() {
            let listed = self
                .runtime
                .block_on(async { tokio::time::timeout(left, offered()).await })
                .map_err(|_| "mozaicd didn't list its tools in time".to_owned())?;
            self.toolbox = Some(Toolbox::new(listed, Rules::read(&Places::here())));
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

#[cfg(test)]
#[path = "script_tests.rs"]
mod tests;
