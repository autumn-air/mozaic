use mozaic_window::OfferedTool;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::super::hold::{self, Agent, Session, Stop};
use super::super::labels::{Label, Level};
use super::super::payload;

pub const MOST: usize = 20_000;
pub const CHANGED: &str = "its tool changed since the list was made";
pub const NOWHERE_TO_ASK: &str = "a script can only change things in a session Mozaic started, where the person can be asked. Call each tool on its own";
const ANSWER: usize = 500;

#[derive(Debug, PartialEq, Eq)]
pub enum Use {
    Now,
    Later,
    No(&'static str),
}

pub fn use_of(level: Level, label: Label) -> Use {
    let sends = "it sends something out";
    match level {
        Level::Safe | Level::Changes if label.sends => Use::No(sends),
        Level::Safe => Use::Now,
        Level::Changes => Use::Later,
        Level::SendsOut => Use::No(sends),
        Level::Destroys => Use::No("it deletes or destroys something"),
        Level::Unlabelled => Use::No("its extension doesn't say how risky it is"),
        Level::Added => Use::No("it is from an extension you added"),
        Level::Unknown => Use::No("Mozaic can't tell what it does"),
    }
}

pub struct Change {
    pub tool: String,
    pub defined: OfferedTool,
    pub label: Label,
    pub stream: String,
    pub payload: Value,
    pub parts: Vec<Value>,
}

impl Change {
    pub fn written(
        tool: &OfferedTool,
        label: Label,
        arguments: &Value,
        here: Option<&str>,
    ) -> Result<Self, String> {
        let name = &tool.name;
        if hold::answers_asks(arguments) {
            return Err(format!(
                "a script can't call {name} with this, as it names the request that answers what Mozaic asks about, which is only for the person"
            ));
        }
        let given = match arguments {
            Value::Object(given) => given.clone(),
            Value::Null => serde_json::Map::new(),
            _ => return Err(format!("{name} takes its arguments as an object")),
        };
        let schema: Value = serde_json::from_str(&tool.schema).unwrap_or_default();
        let takes = |key: &str| {
            key == "terminal" && tool.strm.is_none() || !schema["properties"][key].is_null()
        };
        if let Some(key) = given.keys().find(|key| !takes(key)) {
            return Err(format!("{name} takes no argument called {key}"));
        }
        let stream = tool
            .strm
            .as_deref()
            .or_else(|| arguments["terminal"].as_str())
            .or(here)
            .ok_or("say which terminal, by its id from workspace_list_panels")?;
        Ok(Self {
            tool: name.clone(),
            defined: tool.clone(),
            label,
            stream: stream.to_owned(),
            payload: payload(tool, arguments),
            parts: hold::parts(arguments),
        })
    }

    fn length(&self) -> usize {
        self.parts
            .iter()
            .flat_map(|part| [&part["label"], &part["value"]])
            .filter_map(Value::as_str)
            .map(|text| text.chars().count())
            .sum()
    }

    fn shown(&self) -> Value {
        json!({"title": hold::title(&self.tool), "parts": self.parts})
    }
}

pub trait Maker {
    async fn unchanged(&self, change: &Change) -> bool;
    async fn make(&self, change: &Change) -> Result<Value, String>;
}

#[derive(Clone, Copy)]
pub struct Used<'a> {
    pub language: &'a str,
    pub extension: &'a str,
}

pub struct Asking<'a> {
    pub call: Option<&'a str>,
    pub script: &'a str,
    pub read: &'a [String],
    pub engine: Option<Used<'a>>,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Cancelled,
    Refused(String),
    Made {
        answers: Vec<Value>,
        stopped: Option<String>,
    },
}

#[derive(Default)]
pub struct List {
    pub changes: Vec<Change>,
    length: usize,
}

impl List {
    pub fn add(&mut self, change: Change) -> Result<(), String> {
        let length = self.length + change.length();
        if length > MOST {
            return Err(too_long());
        }
        self.length = length;
        self.changes.push(change);
        Ok(())
    }

    pub async fn run<A: Agent, M: Maker>(
        &self,
        session: Option<&Session<A>>,
        maker: &M,
        asking: &Asking<'_>,
        cancelled: &mut oneshot::Receiver<()>,
        waiting: impl FnMut(),
    ) -> Outcome {
        let Some(session) = session.filter(|session| session.is_marked()) else {
            return Outcome::Refused(NOWHERE_TO_ASK.to_owned());
        };
        if self.length + asking.script.chars().count() > MOST {
            return Outcome::Refused(too_long());
        }
        let shown = self.changes.iter().map(Change::shown).collect();
        let engine = asking
            .engine
            .map(|used| json!({"language": used.language, "extension": used.extension}));
        let ticket = match session
            .change_ticket(asking.call, shown, asking.script, asking.read, engine)
            .await
        {
            Ok(ticket) => ticket,
            Err(why) => return Outcome::Refused(why),
        };
        match session.granted(ticket.clone(), cancelled, waiting).await {
            Ok(()) => {}
            Err(Stop::Cancelled) => return Outcome::Cancelled,
            Err(Stop::Refused(why)) => return Outcome::Refused(why),
        }
        let (answers, stopped) = self.made(maker, cancelled).await;
        session.ran(ticket, answers.len(), stopped.as_deref()).await;
        Outcome::Made { answers, stopped }
    }

    async fn made<M: Maker>(
        &self,
        maker: &M,
        cancelled: &mut oneshot::Receiver<()>,
    ) -> (Vec<Value>, Option<String>) {
        let mut answers = Vec::new();
        for change in &self.changes {
            if cancelled.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
                return (answers, Some("the call was cancelled".to_owned()));
            }
            if !maker.unchanged(change).await {
                return (answers, Some(CHANGED.to_owned()));
            }
            match maker.make(change).await {
                Ok(answer) => answers.push(answer),
                Err(why) => return (answers, Some(why)),
            }
        }
        (answers, None)
    }

    pub fn report(&self, answers: &[Value], stopped: Option<&str>) -> String {
        let (made, all) = (answers.len(), self.changes.len());
        let mut lines = vec![match stopped {
            None => format!("Made {made} of {all} changes."),
            Some(_) => format!(
                "Made {made} of {all} changes, then stopped. Nothing after the failure ran."
            ),
        }];
        for (at, change) in self.changes.iter().enumerate() {
            let number = format!("{}. {}", at + 1, change.tool);
            lines.push(match (answers.get(at), stopped) {
                (Some(answer), _) => format!("Made: {number}: {}", said(answer)),
                (None, Some(why)) if at == made => format!("Failed: {number}: {why}"),
                _ => format!("Not run: {number}"),
            });
        }
        lines.join("\n")
    }
}

fn too_long() -> String {
    format!(
        "the list is too long to show the person: the script and what it would change come to over {MOST} characters. Make fewer changes in each script"
    )
}

fn said(answer: &Value) -> String {
    let text = match answer {
        Value::Null => return "Done.".to_owned(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if text.chars().count() <= ANSWER {
        return text;
    }
    let start: String = text.chars().take(ANSWER).collect();
    format!("{start}…")
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
