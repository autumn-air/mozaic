use std::path::Path;

use mozaic_catalog::{Extension, Installed, Source};
use mozaic_quote::fenced;
use mozaic_terminal::{CommandOutput, CommandOutputReply};
use mozaic_ui::{Here, Selection};
use mozaic_wit_json::U64;
use mozaic_workspace::{ListPanels, ListPanelsReply};

use crate::checkout;
use crate::customizing::{self, Making, Tools, Watching};
use crate::mozaic_devtools::{ChangeHere, ChangeWithClaude, FeedbackAbout, Settings};
use crate::names::{WINDOW, folder_name, subject};
use crate::watched;

const CATALOG: &str = mozaic_catalog::PACKAGE;
const TERMINAL: &str = mozaic_terminal::PACKAGE;
const WORKSPACES: &str = mozaic_workspace::PACKAGE;
const FROM_A_COMMAND: &str = "From a command in the terminal:";
const CHANGING: &str = "I'd like a change to Mozaic's {name} extension:\n\n{text}\n\n{check} Make it in this copy of {name}: change what's needed, run `mozaic test`, and commit with a message that says what changed. Mozaic rebuilds and loads the copy each time a file changes, so tell me how to try it. Ask me when you can't tell what I mean.";

fn name_of(extension: &Extension) -> String {
    if extension.source != Source::Shipped && watched::downloaded(&extension.folder) {
        extension.pkg.clone()
    } else {
        folder_name(&extension.folder)
    }
}

fn changeable(name: &str) -> Result<(), String> {
    if customizing::names_a_download(name) {
        return Err(format!(
            "{name} is a download. Change it with your agent… on its page in Extensions makes your own copy to change"
        ));
    }
    customizing::checked(name)
}

pub fn about_kind(kind: Option<&str>, installed: &[Extension]) -> String {
    kind.map(|kind| kind.split('/').next().unwrap_or(kind))
        .and_then(|package| installed.iter().find(|extension| extension.pkg == package))
        .map_or_else(|| WINDOW.to_owned(), name_of)
}

pub fn about_here(here: Option<&Here>, installed: &[Extension]) -> String {
    let front = here.and_then(|here| here.panels.iter().find(|panel| panel.front));
    about_kind(front.map(|panel| panel.kind.as_str()), installed)
}

fn installed() -> Result<Vec<Extension>, String> {
    mozaic_reactor::query(CATALOG, &Installed {})
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

pub enum Context {
    Quoted(Option<String>),
    Command(U64),
}

pub fn context_of(selection: &Selection) -> Context {
    let command = selection
        .entry
        .as_deref()
        .filter(|_| selection.about.as_deref() == Some(TERMINAL))
        .and_then(|entry| entry.parse().ok());
    match command {
        Some(command) => Context::Command(U64(command)),
        None => Context::Quoted(mozaic_quote::quoted(selection)),
    }
}

pub fn from_command(output: &str) -> String {
    format!("{FROM_A_COMMAND}\n{}", fenced(output))
}

async fn command_output(panel: &str, command: U64) -> Result<String, String> {
    let asked = CommandOutput {
        command: Some(command),
    };
    match mozaic_reactor::request(panel, &asked).await? {
        CommandOutputReply::Ok { value } => Ok(value),
        CommandOutputReply::Err { value } => Err(value),
    }
}

async fn kind_of(panel: &str) -> Option<String> {
    let ListPanelsReply::Ok { value } = mozaic_reactor::request(WORKSPACES, &ListPanels {})
        .await
        .ok()?
    else {
        return None;
    };
    value
        .workspaces
        .into_iter()
        .flat_map(|workspace| workspace.panels)
        .find(|listed| listed.panel == panel)
        .map(|listed| listed.kind)
}

async fn context_of_selection(selection: &Selection) -> Option<String> {
    match context_of(selection) {
        Context::Quoted(quoted) => quoted,
        Context::Command(command) => match command_output(&selection.panel, command).await {
            Ok(output) => Some(from_command(&output)),
            Err(reason) => {
                eprintln!("couldn't read the command's output: {reason}");
                mozaic_quote::quoted(selection)
            }
        },
    }
}

async fn about_selection(selection: &Selection) -> Result<String, String> {
    let kind = match &selection.about {
        Some(about) => Some(about.clone()),
        None => kind_of(&selection.panel).await,
    };
    Ok(about_kind(kind.as_deref(), &installed()?))
}

pub async fn about(tools: Tools, id: String, watching: Watching, payload: FeedbackAbout) {
    let FeedbackAbout { selection, text } = payload;
    let result = async {
        let name = about_selection(&selection).await?;
        let context = context_of_selection(&selection).await;
        changed(&tools, &id, &watching, name, text, context).await
    }
    .await;
    customizing::answer::<FeedbackAbout>(&id, result);
}

pub async fn here(tools: Tools, id: String, watching: Watching, payload: ChangeHere) {
    let ChangeHere { here, text } = payload;
    let result = async {
        let name = about_here(here.as_ref(), &installed()?);
        changed(&tools, &id, &watching, name, text, None).await
    }
    .await;
    customizing::answer::<ChangeHere>(&id, result);
}

fn given(context: Option<&str>) -> Option<&str> {
    context.filter(|context| !context.trim().is_empty())
}

fn asked(text: &str, context: Option<&str>) -> String {
    match given(context) {
        Some(context) => format!("{}\n\n{context}", quoted(text)),
        None => quoted(text),
    }
}

pub fn title(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned()
}

pub fn changing(name: &str, asked: &str) -> String {
    CHANGING
        .replace("{check}", checkout::CHECK_FIRST)
        .replace("{name}", name)
        .replace("{text}", asked)
}

pub fn answered(name: &str, in_checkout: Option<&str>) -> String {
    let place = match in_checkout {
        Some(folder) => format!("in {folder}, on a branch of Mozaic's checkout"),
        None => format!("in the Extension: {name} workspace"),
    };
    format!("Asked Claude to change {} {place}", subject(name))
}

pub fn quoted(text: &str) -> String {
    let lines: Vec<String> = text
        .trim()
        .lines()
        .map(|line| format!("> {line}").trim_end().to_owned())
        .collect();
    lines.join("\n")
}

pub async fn change(tools: Tools, id: String, watching: Watching, payload: ChangeWithClaude) {
    let ChangeWithClaude {
        text,
        about,
        context,
        ..
    } = payload;
    let result = changed(&tools, &id, &watching, about, text, context).await;
    customizing::answer::<ChangeWithClaude>(&id, result);
}

async fn changed(
    tools: &Tools,
    id: &str,
    watching: &Watching,
    name: String,
    text: String,
    context: Option<String>,
) -> Result<String, String> {
    if title(&text).is_empty() {
        return Err("Say what you'd like first".to_owned());
    }
    changeable(&name)?;
    let settings: Settings = mozaic_reactor::settings()?;
    let checkout = if name == WINDOW {
        Some(checkout::window_checkout(&settings, tools.sdk(), &home())?)
    } else {
        checkout::core_checkout(&settings, tools.sdk(), &home(), &name)?
    };
    let folder = checkout
        .as_ref()
        .map_or_else(|| tools.folder(&name), |checkout| checkout.folder.clone());
    let making = checkout.is_none() && !Path::new(&folder).join(".git").is_dir();
    if making {
        customizing::made(tools, &name, id, watching, Making::Copy).await?;
    }
    let terminal = if making {
        customizing::waited_terminal(&name, &folder).await?
    } else {
        customizing::started_terminal(&name, &folder).await?
    };
    let asked = asked(&text, context.as_deref());
    let prompt = match &checkout {
        Some(checkout) => checkout::changing(&name, &asked, checkout, &settings.build),
        None => changing(&name, &asked),
    };
    customizing::prompted(&terminal, &folder, prompt).await?;
    Ok(answered(
        &name,
        checkout.as_ref().map(|checkout| checkout.folder.as_str()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mozaic_ui::NearbyPanel;

    fn extension(pkg: &str, folder: &str) -> Extension {
        serde_json::from_value(serde_json::json!({
            "pkg": pkg, "version": "0.1.0", "description": null, "source": "shipped",
            "replacesShipped": false, "folder": folder, "reactor": true, "facts": [],
            "requests": [], "queries": [], "hears": [], "settings": false, "apps": [],
            "scratches": [], "tools": [], "uses": []
        }))
        .unwrap()
    }

    fn here(kind: &str) -> Here {
        Here {
            workspace: None,
            panels: vec![
                NearbyPanel {
                    panel: "p1".to_owned(),
                    kind: "mozaic:file".to_owned(),
                    title: "notes.md".to_owned(),
                    folder: None,
                    front: false,
                },
                NearbyPanel {
                    panel: "p2".to_owned(),
                    kind: kind.to_owned(),
                    title: "home".to_owned(),
                    folder: None,
                    front: true,
                },
            ],
            chosen: None,
            home: "/Users/me".to_owned(),
            folders: None,
        }
    }

    #[test]
    fn changing_it_is_about_the_extension_of_the_panel_in_front_or_else_the_window() {
        let installed = [
            extension("mozaic:terminal", "/sdk/target/extensions/terminal"),
            extension("mozaic:git", "/Users/me/.config/mozaic/extensions/git"),
            extension("mozaic:devtools", "/sdk/target/extensions/devtools"),
        ];
        assert_eq!(
            about_here(Some(&here("mozaic:terminal")), &installed),
            "terminal"
        );
        assert_eq!(
            about_here(Some(&here("mozaic:devtools/sheet")), &installed),
            "devtools"
        );
        assert_eq!(about_here(Some(&here("me:gone")), &installed), "window");
        assert_eq!(about_here(None, &installed), "window");
    }

    fn selection(text: &str) -> Selection {
        Selection {
            panel: "terminal:1".to_owned(),
            path: None,
            first_line: None,
            last_line: None,
            text: text.to_owned(),
            url: None,
            title: None,
            entry: None,
            about: None,
            key: None,
            picture: None,
        }
    }

    fn quoted_as(selection: &Selection) -> Option<String> {
        match context_of(selection) {
            Context::Quoted(quoted) => quoted,
            Context::Command(command) => panic!("asks the terminal for command {}", command.0),
        }
    }

    #[test]
    fn what_you_right_clicked_is_quoted_as_claude_gets_it() {
        assert_eq!(
            quoted_as(&selection("hello")).as_deref(),
            Some("From the text I selected:\n```\nhello\n```")
        );
        let turn = Selection {
            entry: Some("4".to_owned()),
            title: Some("why does it fail?".to_owned()),
            about: Some("mozaic:agent".to_owned()),
            key: None,
            ..selection("")
        };
        assert_eq!(
            quoted_as(&turn).as_deref(),
            Some("I'm looking at “why does it fail?”.")
        );
        let bare = Selection {
            about: Some("mozaic:git".to_owned()),
            key: None,
            ..selection("")
        };
        assert_eq!(quoted_as(&bare), None);
    }

    #[test]
    fn a_command_block_is_quoted_from_the_terminals_output() {
        let command = Selection {
            entry: Some("17".to_owned()),
            title: Some("npm test".to_owned()),
            about: Some("mozaic:terminal".to_owned()),
            key: None,
            ..selection("")
        };
        assert!(matches!(context_of(&command), Context::Command(U64(17))));
        assert_eq!(
            from_command("$ npm test\nexit 1 after 2.1s, 4 lines\n\nnope"),
            "From a command in the terminal:\n```\n$ npm test\nexit 1 after 2.1s, 4 lines\n\nnope\n```"
        );
    }

    #[test]
    fn what_you_right_clicked_is_about_the_extension_that_drew_it() {
        let installed = [
            extension("mozaic:terminal", "/sdk/target/extensions/terminal"),
            extension("mozaic:web", "/sdk/target/extensions/web"),
        ];
        assert_eq!(about_kind(Some("mozaic:web"), &installed), "web");
        assert_eq!(
            about_kind(Some("mozaic:terminal/x"), &installed),
            "terminal"
        );
        assert_eq!(about_kind(Some("me:gone"), &installed), "window");
        assert_eq!(about_kind(None, &installed), "window");
    }

    #[test]
    fn changing_a_download_from_what_it_drew_never_reaches_a_folder_of_yours_and_says_where_to() {
        let mut download = extension("kim:git", "/data/installed/kim-git");
        download.source = Source::Yours;
        let mut yours = extension("me:kim-git", "/me/extensions/kim-git");
        yours.source = Source::Yours;
        let installed = [download, yours];
        let download = about_kind(Some("kim:git/panel"), &installed);
        assert_eq!(download, "kim:git");
        assert_eq!(
            changeable(&download).unwrap_err(),
            "kim:git is a download. Change it with your agent… on its page in Extensions makes your own copy to change"
        );
        let yours = about_kind(Some("me:kim-git"), &installed);
        assert_eq!(yours, "kim-git");
        assert_eq!(changeable(&yours), Ok(()));
        assert!(changeable("kim:git:x").is_err());
    }

    #[test]
    fn the_context_goes_after_the_note_for_claude() {
        let context = "From `/repo/app.rs`, line 9:\n```\nx\n```";
        assert_eq!(
            asked("It crashes", Some(context)),
            format!("> It crashes\n\n{context}")
        );
        assert_eq!(asked("It crashes", Some("")), "> It crashes");
    }

    #[test]
    fn claude_is_told_what_you_wrote_and_to_change_this_copy() {
        assert_eq!(
            changing("git", "> Show ahead counts").replace(checkout::CHECK_FIRST, "{check}"),
            "I'd like a change to Mozaic's git extension:\n\n> Show ahead counts\n\n{check} Make it in this copy of git: change what's needed, run `mozaic test`, and commit with a message that says what changed. Mozaic rebuilds and loads the copy each time a file changes, so tell me how to try it. Ask me when you can't tell what I mean."
        );
    }

    #[test]
    fn change_it_with_claude_says_where_claude_is_working() {
        assert_eq!(
            answered("git", None),
            "Asked Claude to change git in the Extension: git workspace"
        );
        assert_eq!(
            answered("window", Some("/Users/me/source/mozaic")),
            "Asked Claude to change Mozaic's window in /Users/me/source/mozaic, on a branch of Mozaic's checkout"
        );
    }

    #[test]
    fn claude_gets_what_you_wrote_quoted() {
        assert_eq!(
            quoted("\nShow ahead counts\n\nPlease\n"),
            "> Show ahead counts\n>\n> Please"
        );
        assert_eq!(title("\n  Show ahead counts \nmore"), "Show ahead counts");
    }
}
