use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::labels::Label;
use crate::daemon::{Daemon, socket};

pub const MARKER: &str = "MOZAIC_ASKS_BEFORE_SENDING";
const NO_SESSION: &str = "there's no agent session in this terminal";
const ANSWERING: [&str; 2] = ["mozaic:agent/answer-ask", "agent/answer-ask"];
const LOOK_EVERY: Duration = Duration::from_millis(500);
const LOOKS_PER_PROGRESS: u32 = 20;
pub const CANCELLED: &str = "the call was cancelled, so nothing was sent";

pub enum Stop {
    Cancelled,
    Refused(String),
}

pub trait Agent {
    async fn asked(&self, typ: &str, payload: Value) -> Result<Value, String>;
}

pub struct Running {
    terminal: String,
}

impl Agent for Running {
    async fn asked(&self, typ: &str, payload: Value) -> Result<Value, String> {
        let said = |error: anyhow::Error| format!("{error:#}");
        let socket = socket().map_err(said)?;
        let mut daemon = Daemon::connect(&socket).await.map_err(said)?;
        daemon
            .request(&self.terminal, &format!("mozaic:agent/{typ}"), &payload)
            .await
            .map_err(said)
    }
}

pub struct Session<A> {
    agent: A,
    marked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub what: String,
    pub label: Label,
}

impl Session<Running> {
    pub fn here() -> Option<Self> {
        let terminal = std::env::var("MOZAIC_TERMINAL").ok();
        let marked = std::env::var_os(MARKER).is_some();
        terminal
            .or_else(|| marked.then(String::new))
            .map(|terminal| Self {
                agent: Running { terminal },
                marked,
            })
    }
}

fn refused(why: &str) -> String {
    format!("Mozaic didn't send this: {why}")
}

impl<A: Agent> Session<A> {
    fn without(&self, error: &str) -> Result<(), String> {
        if !self.marked && (error == NO_SESSION || error.contains("mozaic:agent")) {
            return Ok(());
        }
        Err(error.to_owned())
    }

    pub async fn note(&self, notes: &[Note]) -> Result<(), String> {
        let notes: Vec<Value> = notes
            .iter()
            .filter(|note| note.label.reads())
            .map(|note| {
                json!({
                    "what": note.what,
                    "untrusted": note.label.untrusted,
                    "private": note.label.private,
                })
            })
            .collect();
        if notes.is_empty() {
            return Ok(());
        }
        match self.agent.asked("note-reads", json!({"notes": notes})).await {
            Ok(_) => Ok(()),
            Err(error) => self.without(&error).map_err(|error| {
                format!(
                    "Mozaic couldn't keep a record of this read, so it isn't giving it to you: {error}"
                )
            }),
        }
    }

    pub async fn may_hold_both(&self, notes: &[Note]) -> bool {
        let read = |kind: &str, of: fn(Label) -> bool, kept: &Value| {
            !kept[kind].is_null() || notes.iter().any(|note| of(note.label))
        };
        match self.agent.asked("session-reads", json!({})).await {
            Ok(kept) => {
                read("untrusted", |label| label.untrusted, &kept)
                    && read("private", |label| label.private, &kept)
            }
            Err(error) => self.without(&error).is_err(),
        }
    }

    pub async fn ticket(
        &self,
        call: Option<&str>,
        says: &str,
        tool: &str,
        arguments: &Value,
    ) -> Result<Option<Value>, String> {
        let mut sent = vec![json!({"label": "Tool", "value": tool})];
        sent.extend(parts(arguments));
        let asked = json!({"call": call, "says": says, "parts": sent});
        match self.agent.asked("ask-to-send", asked).await {
            Ok(ticket) => Ok(Some(json!({ "ticket": ticket }))),
            Err(error) => self
                .without(&error)
                .map(|()| None)
                .map_err(|error| refused(&error)),
        }
    }

    pub async fn allowed(
        &self,
        ticket: Value,
        cancelled: &mut oneshot::Receiver<()>,
        waiting: impl FnMut(),
    ) -> Result<(), String> {
        self.granted(ticket, cancelled, waiting)
            .await
            .map_err(|stop| match stop {
                Stop::Cancelled => CANCELLED.to_owned(),
                Stop::Refused(why) => refused(&why),
            })
    }

    pub async fn granted(
        &self,
        ticket: Value,
        cancelled: &mut oneshot::Receiver<()>,
        mut waiting: impl FnMut(),
    ) -> Result<(), Stop> {
        for look in 1.. {
            let verdict = self
                .agent
                .asked("send-verdict", ticket.clone())
                .await
                .map_err(Stop::Refused)?;
            let said = verdict["said"].as_str().unwrap_or("it wasn't allowed");
            match verdict["state"].as_str() {
                Some("go") if cancelled.try_recv() == Err(oneshot::error::TryRecvError::Empty) => {
                    return Ok(());
                }
                Some("waiting") => {}
                Some("go") => return Err(Stop::Cancelled),
                _ => return Err(Stop::Refused(said.to_owned())),
            }
            if look % LOOKS_PER_PROGRESS == 0 {
                waiting();
            }
            tokio::select! {
                _ = &mut *cancelled => break,
                () = tokio::time::sleep(LOOK_EVERY) => {}
            }
        }
        drop(self.agent.asked("drop-send", ticket).await);
        Err(Stop::Cancelled)
    }

    pub async fn change_ticket(
        &self,
        call: Option<&str>,
        changes: Vec<Value>,
        script: &str,
        read: &[String],
        engine: Option<Value>,
    ) -> Result<Value, String> {
        let mut asked = json!({"call": call, "changes": changes, "script": script, "read": read});
        if let Some(engine) = engine {
            asked["engine"] = engine;
        }
        let ticket = self.agent.asked("ask-to-change", asked).await?;
        Ok(json!({ "ticket": ticket }))
    }

    pub async fn save_ticket(
        &self,
        call: Option<&str>,
        script: &impl serde::Serialize,
    ) -> Result<Value, String> {
        let asked = json!({"call": call, "script": script});
        let ticket = self.agent.asked("ask-to-save", asked).await?;
        Ok(json!({ "ticket": ticket }))
    }

    pub async fn ran(&self, mut ticket: Value, made: usize, why: Option<&str>) {
        ticket["made"] = made.into();
        ticket["why"] = why.into();
        drop(self.agent.asked("note-ran", ticket).await);
    }

    pub fn is_marked(&self) -> bool {
        self.marked
    }
}

#[cfg(test)]
impl<A> Session<A> {
    pub fn marked(agent: A) -> Self {
        Self {
            agent,
            marked: true,
        }
    }

    pub fn unmarked(agent: A) -> Self {
        Self {
            agent,
            marked: false,
        }
    }
}

pub fn parts(arguments: &Value) -> Vec<Value> {
    arguments
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(label, value)| {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            json!({"label": label, "value": value})
        })
        .collect()
}

pub fn title(tool: &str) -> String {
    let mut words = tool.replace('_', " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

pub fn answers_asks(arguments: &Value) -> bool {
    match arguments {
        Value::String(text) => ANSWERING
            .iter()
            .any(|name| text == name || text.contains(&format!("\"{name}\""))),
        Value::Array(items) => items.iter().any(answers_asks),
        Value::Object(fields) => fields.values().any(answers_asks),
        _ => false,
    }
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
