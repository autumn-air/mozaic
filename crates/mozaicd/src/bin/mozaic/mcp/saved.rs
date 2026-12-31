use mozaic_window::OfferedTool;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::sync::oneshot;

use super::hold::{Session, Stop};
use super::{CoreTool, script, tool_listed};
use crate::daemon::{Daemon, socket};

pub(super) const SAVE: &str = "mozaic_save_script";
pub(super) const KEPT_ON: &str = "mozaic:agent";
pub(super) const KEPT: &str = "mozaic:agent/saved-scripts";
const NOWHERE_TO_ASK: &str =
    "a script can only be saved in a session Mozaic started, where the person can be asked";
const SAVE_DESCRIPTION: &str = "Offers to save a `mozaic_run_script` script as a tool that any of the person's agents can call by name. Offer it when a script you wrote is likely to be useful again. The person is shown its name, what it does, the tools it uses, and the script, and it's saved only if they say yes, whatever their auto mode. To change or fix one, read it first with `agent_read_saved_script`, then offer the same name again: they're shown what differs, and the saved one keeps running until they say yes. `uses` is every tool the script calls, and a saved script can call no others. It can do only what a script can, under the rules at the time it runs. To take inputs, name them in `inputs` and read them in the script with `await mozaic.input()`, which answers an object of the text given.";
const RUNS: &str = "A script the person saved as a tool.";
const CHANGES: &str = "It changes things, which the person is asked about as for a script.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Input {
    pub name: String,
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Saved {
    pub name: String,
    pub description: String,
    pub language: String,
    pub extension: Option<String>,
    pub script: String,
    pub uses: Vec<String>,
    pub changes: Vec<String>,
    pub inputs: Vec<Input>,
}

#[derive(Deserialize)]
struct Approved {
    script: Saved,
}

pub(super) async fn kept_by(daemon: &mut Daemon) -> anyhow::Result<Vec<Saved>> {
    let answer = daemon.query(KEPT_ON, KEPT, &json!({})).await?;
    let approved: Vec<Approved> = serde_json::from_value(answer)?;
    Ok(approved.into_iter().map(|one| one.script).collect())
}

pub(super) async fn kept() -> Vec<Saved> {
    let asked = async { kept_by(&mut Daemon::connect(&socket()?).await?).await };
    asked.await.unwrap_or_default()
}

pub(super) fn shadows(name: &str, offered: &[OfferedTool]) -> bool {
    CoreTool::named(name).is_some()
        || [SAVE, script::NAME, script::DESCRIBE, script::INPUT].contains(&name)
        || offered.iter().any(|tool| tool.name == name)
}

pub(super) fn clashing<'a>(kept: &'a [Saved], offered: &[OfferedTool]) -> Vec<&'a Saved> {
    kept.iter()
        .filter(|saved| shadows(&saved.name, offered))
        .collect()
}

pub(super) fn listing(kept: &[Saved], offered: &[OfferedTool]) -> Vec<Value> {
    kept.iter()
        .filter(|saved| !shadows(&saved.name, offered))
        .map(as_mcp)
        .collect()
}

fn as_mcp(saved: &Saved) -> Value {
    let properties: Map<String, Value> = saved
        .inputs
        .iter()
        .map(|input| {
            let takes = json!({"type": "string", "description": input.about});
            (input.name.clone(), takes)
        })
        .collect();
    let mut description = format!("{} {RUNS}", saved.description);
    if !saved.changes.is_empty() {
        description = format!("{description} {CHANGES}");
    }
    let schema = json!({"type": "object", "properties": properties, "required": []});
    tool_listed(&saved.name, &description, schema, true)
}

pub(super) fn save_listed() -> Value {
    let text = |about: &str| json!({"type": "string", "description": about});
    let schema = json!({
        "type": "object",
        "properties": {
            "name": text("The tool's name: 3 to 48 small letters, digits, and underscores, such as cards_with_no_size. It can't be a tool's that exists."),
            "description": text("What it does, on one line of at most 200 characters."),
            "script": text("The script, as `mozaic_run_script` takes it."),
            "language": text("Left out, javascript."),
            "uses": {"type": "array", "items": {"type": "string"}, "description": "Every tool the script calls, by name, without any `mcp__mozaic__` before it."},
            "inputs": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {"name": {"type": "string"}, "about": {"type": "string"}},
                    "required": ["name", "about"],
                },
                "description": "At most 5 optional text inputs, each with a line about it.",
            },
        },
        "required": ["name", "description", "script", "uses"],
    });
    tool_listed(SAVE, SAVE_DESCRIPTION, schema, false)
}

#[derive(Debug)]
pub(super) struct Offer {
    pub name: String,
    pub description: String,
    pub script: String,
    pub language: Value,
    pub uses: Vec<String>,
    pub inputs: Vec<Input>,
}

pub(super) fn read_offer(arguments: &Value) -> Result<Offer, String> {
    let text = |key: &str| {
        arguments[key]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("say `{key}`, as text"))
    };
    let mut uses: Vec<String> = serde_json::from_value(arguments["uses"].clone())
        .map_err(|_| "say `uses`, the names of the tools the script calls".to_owned())?;
    let mut named = std::collections::HashSet::new();
    uses.retain(|tool| named.insert(tool.clone()));
    let inputs = match &arguments["inputs"] {
        Value::Null => Vec::new(),
        given => serde_json::from_value(given.clone())
            .map_err(|_| "each of `inputs` takes `name` and `about`".to_owned())?,
    };
    Ok(Offer {
        name: text("name")?,
        description: text("description")?,
        script: text("script")?,
        language: arguments["language"].clone(),
        uses,
        inputs,
    })
}

pub(super) fn given(saved: &Saved, arguments: &Value) -> Result<Value, String> {
    let given = match arguments {
        Value::Null => Map::new(),
        Value::Object(given) => given.clone(),
        _ => return Err(format!("{} takes its inputs as an object", saved.name)),
    };
    for (name, value) in &given {
        if !saved.inputs.iter().any(|input| &input.name == name) {
            return Err(format!("{} takes no input called {name}", saved.name));
        }
        if !value.is_string() {
            return Err(format!("{}'s input {name} is text", saved.name));
        }
    }
    Ok(Value::Object(given))
}

async fn saving(arguments: &Value) -> Result<Saved, String> {
    let offer = read_offer(arguments)?;
    let said = |error: anyhow::Error| format!("{error:#}");
    let mut daemon = Daemon::connect(&socket().map_err(said)?)
        .await
        .map_err(said)?;
    let every = daemon.tools().await.map_err(said)?;
    if shadows(&offer.name, &every) {
        return Err(format!(
            "there's already a tool called {}, so a saved script can't take that name",
            offer.name
        ));
    }
    script::saving(offer).await
}

pub(super) async fn save(
    arguments: Value,
    call: Option<String>,
    mut cancelled: oneshot::Receiver<()>,
    waiting: impl FnMut(),
) -> Option<Value> {
    let said = match Session::here().filter(Session::is_marked) {
        None => Err(NOWHERE_TO_ASK.to_owned()),
        Some(session) => match asked(&session, &arguments, call.as_deref()).await {
            Err(why) => Err(why),
            Ok((name, ticket)) => match session.granted(ticket, &mut cancelled, waiting).await {
                Ok(()) => Ok(format!(
                    "Saved. Your agents can now call it as the tool `{name}`."
                )),
                Err(Stop::Cancelled) => return None,
                Err(Stop::Refused(why)) => Err(why),
            },
        },
    };
    Some(match said {
        Ok(text) => json!({"content": [{"type": "text", "text": text}]}),
        Err(why) => super::errored(&format!("Nothing was saved: {why}")),
    })
}

async fn asked(
    session: &Session<super::hold::Running>,
    arguments: &Value,
    call: Option<&str>,
) -> Result<(String, Value), String> {
    let saved = saving(arguments).await?;
    let name = saved.name.clone();
    let ticket = session.save_ticket(call, &saved).await?;
    Ok((name, ticket))
}

pub(super) async fn run(
    saved: Saved,
    arguments: Value,
    call: Option<String>,
    cancelled: oneshot::Receiver<()>,
    waiting: impl FnMut(),
) -> Option<Value> {
    if let Some(why) = script::ruled_out(&saved.name) {
        return Some(super::errored(&why));
    }
    let input = match given(&saved, &arguments) {
        Ok(input) => input,
        Err(why) => return Some(super::errored(&why)),
    };
    let language = Value::String(saved.language);
    let to_run = script::Run {
        source: saved.script,
        language,
        extension: Some(saved.extension),
        only: Some(saved.uses),
        input,
    };
    script::run(to_run, call, cancelled, waiting).await
}

#[cfg(test)]
#[path = "saved_tests.rs"]
mod tests;
