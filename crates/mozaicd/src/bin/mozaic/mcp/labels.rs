use std::path::Path;
use std::process::Command;

use mozaic_catalog::{Extension, Source};
use mozaicd::{Paths, short_name};

use super::{CoreTool, records};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Label {
    pub untrusted: bool,
    pub private: bool,
    pub sends: bool,
}

impl Label {
    pub const ALL: Self = Self {
        untrusted: true,
        private: true,
        sends: true,
    };

    pub const RECORDS: Self = Self {
        untrusted: true,
        private: true,
        sends: false,
    };

    fn with(self, other: Self) -> Self {
        Self {
            untrusted: self.untrusted || other.untrusted,
            private: self.private || other.private,
            sends: self.sends || other.sends,
        }
    }

    pub fn reads(self) -> bool {
        self.untrusted || self.private
    }
}

pub(super) fn core(tool: CoreTool) -> Label {
    let plain = Label::default();
    match tool {
        CoreTool::Settings => Label {
            private: true,
            ..plain
        },
        CoreTool::Commands => plain,
        CoreTool::ChangeSetting | CoreTool::ApplyPreset => Label {
            sends: true,
            ..plain
        },
        CoreTool::RunCommand => Label::ALL,
    }
}

const NO_REASON: &str = "Sends something out";
const REASON: usize = 80;

pub(super) fn core_says(tool: CoreTool) -> &'static str {
    match tool {
        CoreTool::ChangeSetting => "Changes a setting, which can run commands",
        CoreTool::ApplyPreset => "Changes several settings at once, which can run commands",
        CoreTool::RunCommand => "Runs one of the commands in ⌘P",
        CoreTool::Settings | CoreTool::Commands => NO_REASON,
    }
}

fn hidden(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

fn reason_in(folder: &Path, function: &str) -> Option<String> {
    let manifest: toml::Table = std::fs::read_to_string(folder.join("mozaic.toml"))
        .ok()?
        .parse()
        .ok()?;
    let reason = manifest
        .get("risk")?
        .as_array()?
        .iter()
        .find(|risk| risk.get("request").and_then(toml::Value::as_str) == Some(function))?
        .get("reason")?
        .as_str()?;
    let words = reason.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown: Vec<char> = words.chars().filter(|one| !hidden(*one)).collect();
    let mut said: String = shown.iter().take(REASON).collect();
    if shown.len() > REASON {
        said.push('…');
    }
    (!said.is_empty()).then_some(said)
}

fn sentence(reason: &str) -> String {
    let mut characters = reason.trim_end_matches('.').chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

fn says_of(extension: &Extension, function: &str, builtins: Option<&Path>) -> String {
    let folder = Path::new(&extension.folder);
    if extension.source != Source::Shipped && added(folder) {
        let from = format!("{}, an extension you added,", extension.pkg);
        return reason_in(folder, function).map_or_else(
            || format!("{from} gave no reason for this"),
            |reason| format!("{from} says: “{reason}”"),
        );
    }
    let shipped = || {
        let builtins = builtins.filter(|_| extension.replaces_shipped)?;
        reason_in(&builtins.join(short_name(&extension.pkg)), function)
    };
    reason_in(folder, function)
        .or_else(shipped)
        .map_or_else(|| NO_REASON.to_owned(), |reason| sentence(&reason))
}

fn declared(manifest: &str, function: &str) -> Option<Label> {
    let manifest: toml::Table = manifest.parse().ok()?;
    let listed = |table: &str| {
        manifest
            .get(table)
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
    };
    let named = |key: &'static str| {
        move |entry: &&toml::Value| entry.get(key).and_then(toml::Value::as_str) == Some(function)
    };
    let tool = listed("tool").find(named("function"))?;
    let says = |label: &str| tool.get(label).and_then(toml::Value::as_bool) == Some(true);
    let sends = listed("risk")
        .filter(named("request"))
        .any(|risk| risk.get("level").and_then(toml::Value::as_str) == Some("sends-out"));
    Some(Label {
        untrusted: says("untrusted"),
        private: says("private"),
        sends,
    })
}

fn read_from(folder: &Path, function: &str) -> Label {
    std::fs::read_to_string(folder.join("mozaic.toml"))
        .ok()
        .and_then(|manifest| declared(&manifest, function))
        .unwrap_or(Label::ALL)
}

fn added(folder: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["config", "--get", mozaicd::ADDED])
        .output()
        .map_or(true, |output| output.status.success())
}

fn of(extension: &Extension, function: &str, builtins: Option<&Path>) -> Label {
    let folder = Path::new(&extension.folder);
    if extension.source != Source::Shipped && added(folder) {
        return Label::ALL;
    }
    let own = read_from(folder, function);
    if !extension.replaces_shipped {
        return own;
    }
    let shipped = builtins.map_or(Label::ALL, |builtins| {
        read_from(&builtins.join(short_name(&extension.pkg)), function)
    });
    own.with(shipped)
}

async fn looked_up<T>(typ: &str, read: fn(&Extension, &str, Option<&Path>) -> T) -> Option<T> {
    let (pkg, function) = typ.split_once('/')?;
    let installed = records::installed().await.unwrap_or_default();
    let builtins = Paths::from_env().ok().map(|paths| paths.builtins);
    installed
        .iter()
        .find(|extension| extension.pkg == pkg)
        .map(|extension| read(extension, function, builtins.as_deref()))
}

pub(super) async fn tool(typ: &str) -> Label {
    looked_up(typ, of).await.unwrap_or(Label::ALL)
}

pub(super) async fn says(typ: &str) -> String {
    looked_up(typ, says_of)
        .await
        .unwrap_or_else(|| NO_REASON.to_owned())
}

#[cfg(test)]
#[path = "labels_tests.rs"]
mod tests;
