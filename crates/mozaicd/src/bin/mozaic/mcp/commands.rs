use anyhow::{Context, bail};
use mozaic_ui::{Command, Does, Entry};
use mozaicd::short_name;
use serde_json::{Value, json};

use super::{DONE, as_text, terminal};
use crate::daemon::Daemon;

const COMMAND: &str = "command";
const TERMINAL: &str = "mozaic:terminal";

struct Offered {
    pkg: String,
    command: Command,
}

impl Offered {
    fn id(&self) -> String {
        format!("{}/{}", short_name(&self.pkg), self.command.id)
    }

    fn unavailable(&self) -> Option<String> {
        if self.command.here == Some(true) {
            return Some("it needs where you are in the window, which only ⌘P knows".to_owned());
        }
        match self.command.front.as_deref() {
            None | Some(TERMINAL) => None,
            Some(kind) => Some(format!(
                "it goes to the {kind} panel in front of you, which only ⌘P knows"
            )),
        }
    }

    fn listed(&self) -> Value {
        let mut listed = json!({
            "command": self.id(),
            "label": self.command.label,
            "detail": self.command.detail,
        });
        if let Some(ask) = &self.command.ask {
            listed["text"] = ask.placeholder.clone().into();
        }
        if self.command.choices.is_some() {
            listed["choices"] = true.into();
        }
        if self.command.front.as_deref() == Some(TERMINAL) {
            listed["terminal"] = true.into();
        }
        if let Some(why) = self.unavailable() {
            listed["unavailable"] = why.into();
        }
        listed
    }

    fn stream(&self, arguments: &Value) -> anyhow::Result<String> {
        if let Some(why) = self.unavailable() {
            bail!("{} can't run from here: {why}", self.id());
        }
        match &self.command.front {
            Some(_) => terminal(arguments),
            None => Ok(self
                .command
                .strm
                .clone()
                .unwrap_or_else(|| self.pkg.clone())),
        }
    }
}

pub async fn listed(daemon: &mut Daemon) -> anyhow::Result<Value> {
    Ok(offered(daemon).await?.iter().map(Offered::listed).collect())
}

pub async fn run(daemon: &mut Daemon, arguments: &Value) -> anyhow::Result<String> {
    let named = arguments["command"]
        .as_str()
        .context("say which command, by its id from mozaic_commands")?;
    let offered = offered(daemon)
        .await?
        .into_iter()
        .find(|offered| offered.id() == named)
        .with_context(|| format!("no extension offers {named}; mozaic_commands lists them"))?;
    let stream = offered.stream(arguments)?;
    let (pkg, command) = (&offered.pkg, &offered.command);
    let text = arguments["text"].as_str();
    if let Some(choices) = &command.choices {
        let entries: Vec<Entry> = serde_json::from_value(
            daemon
                .request(&stream, &format!("{pkg}/{choices}"), &json!({}))
                .await?,
        )?;
        let Some(choice) = arguments["choice"].as_str() else {
            let listed: Vec<Value> = entries.iter().map(choice_listed).collect();
            return Ok(serde_json::to_string_pretty(&listed)?);
        };
        let entry = entries
            .iter()
            .find(|entry| entry.label == choice)
            .with_context(|| {
                format!("{named} has no choice `{choice}`; run it without one to list them")
            })?;
        return did(daemon, pkg, &stream, &entry.does, text).await;
    }
    let request = command
        .request
        .as_deref()
        .with_context(|| format!("{named} sends nothing"))?;
    let mut payload: Value = serde_json::from_str(command.payload.as_deref().unwrap_or("{}"))?;
    if let Some(ask) = &command.ask {
        payload[&ask.field] = asked(text, &ask.placeholder)?.into();
    }
    let answer = daemon
        .request(&stream, &format!("{pkg}/{request}"), &payload)
        .await?;
    as_text(answer, false)
}

async fn offered(daemon: &mut Daemon) -> anyhow::Result<Vec<Offered>> {
    Ok(daemon
        .contributions(COMMAND)
        .await?
        .into_iter()
        .filter_map(|offered| {
            Some(Offered {
                command: serde_json::from_str(&offered.table).ok()?,
                pkg: offered.pkg,
            })
        })
        .collect())
}

fn asked<'t>(text: Option<&'t str>, placeholder: &str) -> anyhow::Result<&'t str> {
    text.with_context(|| format!("it asks for text ({placeholder}); pass it as `text`"))
}

fn window_only(does: &Does) -> Option<&'static str> {
    match does {
        Does::Panel { .. } => Some("it brings a panel in front"),
        Does::Sheet(_) => Some("it opens a sheet"),
        Does::Note { .. } => Some("it opens the box for your notes"),
        Does::CloseWorkspace { .. } => {
            Some("it closes a workspace, asking first when panels would close")
        }
        Does::Submenu { .. } => Some("it opens a menu"),
        Does::Heading | Does::Detail(_) => Some("it only draws a heading or details"),
        Does::Request(_)
        | Does::Ask(_)
        | Does::Link { .. }
        | Does::Copy { .. }
        | Does::CopyAnswer(_)
        | Does::Setting { .. } => None,
    }
}

fn choice_listed(entry: &Entry) -> Value {
    let mut listed = json!({"choice": entry.label, "description": entry.description});
    if entry.current {
        listed["current"] = true.into();
    }
    if let Does::Ask(ask) = &entry.does {
        listed["text"] = ask.placeholder.clone().into();
    }
    if let Some(why) = window_only(&entry.does) {
        listed["unavailable"] = format!("only the window can do it: {why}").into();
    }
    listed
}

async fn did(
    daemon: &mut Daemon,
    pkg: &str,
    stream: &str,
    does: &Does,
    text: Option<&str>,
) -> anyhow::Result<String> {
    match does {
        Does::Request(sent) | Does::CopyAnswer(sent) => {
            let payload: Value = serde_json::from_str(&sent.payload)?;
            let answer = daemon
                .request(stream, &format!("{pkg}/{}", sent.request), &payload)
                .await?;
            as_text(answer, false)
        }
        Does::Ask(ask) => {
            let mut payload: Value = serde_json::from_str(&ask.payload)?;
            payload[&ask.field] = asked(text, &ask.placeholder)?.into();
            let answer = daemon
                .request(stream, &format!("{pkg}/{}", ask.request), &payload)
                .await?;
            as_text(answer, false)
        }
        Does::Setting { value } => {
            for change in value {
                let saved: Value = serde_json::from_str(&change.value)?;
                daemon.save_setting(pkg, &change.key, &saved).await?;
            }
            Ok(DONE.into())
        }
        Does::Link { value } | Does::Copy { value } => Ok(value.clone()),
        Does::Panel { .. }
        | Does::Sheet(_)
        | Does::Note { .. }
        | Does::CloseWorkspace { .. }
        | Does::Submenu { .. }
        | Does::Heading
        | Does::Detail(_) => {
            bail!(
                "only the window can do that: {}",
                window_only(does).unwrap_or_default()
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(pkg: &str, table: &Value) -> Offered {
        Offered {
            pkg: pkg.into(),
            command: serde_json::from_value(table.clone()).unwrap(),
        }
    }

    #[test]
    fn a_command_is_listed_by_its_extensions_name_with_what_it_needs() {
        let repeat = offered(
            "mozaic:terminal",
            &json!({"id": "repeat", "label": "Run again", "group": "Repeat", "choices": "recent-commands", "front": "mozaic:terminal", "inline": true}),
        );
        assert_eq!(
            repeat.listed(),
            json!({"command": "terminal/repeat", "label": "Run again", "detail": null, "choices": true, "terminal": true})
        );
        let save = offered(
            "me:jar",
            &json!({"id": "save", "label": "Save a snippet…", "group": "Snippet jar", "request": "save-snippet", "ask": {"field": "text", "placeholder": "Text to keep"}}),
        );
        assert_eq!(save.listed()["text"], "Text to keep");
        assert_eq!(save.stream(&json!({})).unwrap(), "me:jar");
        let pooled = offered(
            "mozaic:workspace",
            &json!({"id": "from-template", "label": "New workspace from a template…", "group": "Workspaces", "choices": "template-menu", "strm": "mozaic:workspace"}),
        );
        assert_eq!(pooled.stream(&json!({})).unwrap(), "mozaic:workspace");
        assert_eq!(
            repeat.stream(&json!({"terminal": "terminal:a"})).unwrap(),
            "terminal:a"
        );
    }

    #[test]
    fn a_command_that_needs_where_you_are_or_another_panel_in_front_is_unavailable() {
        let here = offered(
            "mozaic:workspace",
            &json!({"id": "new-workspace", "label": "New workspace", "group": "Workspaces", "request": "new-workspace", "here": true}),
        );
        assert!(
            here.listed()["unavailable"]
                .as_str()
                .unwrap()
                .contains("where you are")
        );
        let error = here.stream(&json!({})).unwrap_err().to_string();
        assert!(
            error.starts_with("workspace/new-workspace can't run"),
            "{error}"
        );
        let web = offered(
            "me:pages",
            &json!({"id": "reload", "label": "Reload", "group": "Pages", "request": "reload", "front": "mozaic:web"}),
        );
        assert!(
            web.listed()["unavailable"]
                .as_str()
                .unwrap()
                .contains("mozaic:web")
        );
    }

    #[test]
    fn a_choice_says_what_it_asks_for_and_what_only_the_window_can_do() {
        let entry = |does: Value| -> Entry {
            serde_json::from_value(
                json!({"label": "main", "description": null, "current": true, "does": does}),
            )
            .unwrap()
        };
        assert_eq!(
            choice_listed(&entry(
                json!({"_tag": "request", "request": "run", "payload": "{}"})
            )),
            json!({"choice": "main", "description": null, "current": true})
        );
        assert_eq!(
            choice_listed(&entry(
                json!({"_tag": "ask", "request": "make", "payload": "{}", "field": "name", "placeholder": "Name"})
            ))["text"],
            "Name"
        );
        assert!(
            choice_listed(&entry(json!({"_tag": "panel", "value": "terminal:a"})))["unavailable"]
                .as_str()
                .unwrap()
                .starts_with("only the window")
        );
        assert_eq!(asked(Some("hi"), "Name").unwrap(), "hi");
        assert!(
            asked(None, "Name")
                .unwrap_err()
                .to_string()
                .contains("(Name)")
        );
    }
}
