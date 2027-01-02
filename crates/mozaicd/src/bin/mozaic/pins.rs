use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use mozaic_witgen::{Catalog, Entry, WitPackage};
use serde_json::json;

use crate::bump::{package_wit, read};
use crate::engines;

const PINNED: &str = "mozaic.tool-pins";
const LISTED_ONCE: [(&str, &str); 2] = [("tool", "function"), ("risk", "request")];

pub type Definitions = BTreeMap<String, String>;

pub struct Change {
    pub function: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

fn entry<'a>(
    manifest: &'a toml::Table,
    table: &str,
    key: &str,
    name: &str,
) -> Option<&'a toml::Value> {
    manifest
        .get(table)?
        .as_array()?
        .iter()
        .find(|entry| entry.get(key).and_then(toml::Value::as_str) == Some(name))
}

fn manifest_of(folder: &Path) -> Result<toml::Table, String> {
    let path = folder.join("mozaic.toml");
    read(&path)?
        .parse()
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn listed_twice(manifest: &toml::Table) -> Option<String> {
    LISTED_ONCE.iter().find_map(|(table, key)| {
        let mut seen = HashSet::new();
        manifest
            .get(*table)?
            .as_array()?
            .iter()
            .filter_map(|entry| entry.get(key)?.as_str())
            .find(|name| !seen.insert(*name))
            .map(|name| {
                format!(
                    "mozaic.toml has more than one [[{table}]] for {name:?}; its tools can be confirmed once there is only one"
                )
            })
    })
}

pub fn repeated(folder: &Path) -> Option<String> {
    listed_twice(&manifest_of(folder).ok()?)
}

pub fn definitions(folder: &Path, packages: &[&Path]) -> Result<Definitions, String> {
    let wit = package_wit(folder)?;
    let own = wit.parent().map(Path::to_path_buf);
    let beside: Vec<&Path> = packages.iter().copied().chain(own.as_deref()).collect();
    let loaded = WitPackage::load_beside(&wit, &beside).map_err(|error| format!("{error:#}"))?;
    let catalog =
        Catalog::new(&loaded.resolve, loaded.package).map_err(|error| format!("{error:#}"))?;
    let package = &loaded.resolve.packages[loaded.package].name;
    let package = format!("{}:{}", package.namespace, package.name);
    let manifest = manifest_of(folder)?;
    if let Some(why) = listed_twice(&manifest) {
        return Err(why);
    }
    let listed = manifest
        .get("tool")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten();
    let mut defined = Definitions::new();
    for tool in listed {
        let function = tool
            .get("function")
            .and_then(toml::Value::as_str)
            .ok_or("a [[tool]] has no function")?;
        let typ = format!("{package}/{function}");
        let arguments = match catalog.get(&typ) {
            Some(Entry::Query { args, .. }) => args,
            Some(Entry::Request { payload, .. }) => payload,
            _ => continue,
        };
        let definition = json!({
            "tool": tool,
            "risk": entry(&manifest, "risk", "request", function),
            "description": catalog.doc(&typ),
            "arguments": mozaicd::json_schema(&arguments.describe()),
        });
        let definition =
            serde_json::to_string_pretty(&definition).map_err(|error| error.to_string())?;
        defined.insert(function.to_owned(), definition);
    }
    defined.extend(engines::definitions(folder, &manifest));
    Ok(defined)
}

fn git(folder: &Path, args: &[&str], input: Option<&str>) -> Result<Option<String>, String> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let failed = |error: std::io::Error| format!("running git: {error}");
    let mut child = command.spawn().map_err(failed)?;
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        stdin.write_all(input.as_bytes()).map_err(failed)?;
    }
    let output = child.wait_with_output().map_err(failed)?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned()))
}

fn done(said: Option<String>) -> Result<String, String> {
    said.ok_or_else(|| "git couldn't keep the tools' definitions".to_owned())
}

pub fn pin(folder: &Path, definitions: &Definitions) -> Result<(), String> {
    let text = serde_json::to_string(definitions).map_err(|error| error.to_string())?;
    let kept = done(git(folder, &["hash-object", "-w", "--stdin"], Some(&text))?)?;
    done(git(folder, &["config", PINNED, &kept], None)?)?;
    Ok(())
}

pub fn pinned(folder: &Path) -> Result<Option<Definitions>, String> {
    let Some(kept) = git(folder, &["config", "--get", PINNED], None)? else {
        return Ok(None);
    };
    let text = done(git(folder, &["cat-file", "blob", &kept], None)?)?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("the confirmed tools couldn't be read: {error}"))
}

pub fn confirmed(folder: &Path, key: &str, definition: &str) -> bool {
    matches!(pinned(folder), Ok(Some(pinned)) if pinned.get(key).is_some_and(|kept| kept == definition))
}

pub fn engine(key: &str) -> Option<&str> {
    key.strip_prefix(engines::TABLE)?.strip_prefix(' ')
}

pub fn seen(before: &Definitions, now: Definitions) -> Definitions {
    now.into_iter()
        .filter(|(key, definition)| engine(key).is_none() || before.get(key) == Some(definition))
        .collect()
}

pub fn changes(before: &Definitions, after: &Definitions) -> Vec<Change> {
    after
        .iter()
        .filter(|(function, definition)| before.get(*function) != Some(*definition))
        .map(|(function, definition)| Change {
            function: function.clone(),
            before: before.get(function).cloned(),
            after: Some(definition.clone()),
        })
        .chain(
            before
                .iter()
                .filter(|(function, _)| !after.contains_key(*function))
                .map(|(function, definition)| Change {
                    function: function.clone(),
                    before: Some(definition.clone()),
                    after: None,
                }),
        )
        .collect()
}

pub fn shown(changes: &[Change]) -> String {
    let mut out = String::new();
    for change in changes {
        let kind = match (&change.before, &change.after) {
            (None, _) => "is new",
            (_, None) => "is gone",
            _ => "changed",
        };
        let what = engine(&change.function).map_or_else(
            || format!("tool {}", change.function),
            |language| format!("script engine {language}"),
        );
        out.push_str(&format!("The {what} {kind}\n"));
        let before: Vec<&str> = change.before.iter().flat_map(|text| text.lines()).collect();
        let after: Vec<&str> = change.after.iter().flat_map(|text| text.lines()).collect();
        for line in before.iter().filter(|line| !after.contains(line)) {
            out.push_str(&format!("  - {}\n", line.trim()));
        }
        for line in after.iter().filter(|line| !before.contains(line)) {
            out.push_str(&format!("  + {}\n", line.trim()));
        }
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unconfirmed {
    All,
    Repeated(String),
    Tools(Vec<String>),
}

impl Unconfirmed {
    pub fn holds(&self, function: &str) -> bool {
        match self {
            Self::All | Self::Repeated(_) => true,
            Self::Tools(tools) => tools.iter().any(|tool| tool == function),
        }
    }
}

pub fn mark(folder: &Path, packages: &[&Path], held: &Unconfirmed) -> String {
    let now = definitions(folder, packages).map(|mut now| {
        now.retain(|function, _| held.holds(function));
        now
    });
    json!([pinned(folder), now]).to_string()
}

fn was_added(folder: &Path) -> bool {
    !matches!(
        git(folder, &["config", "--get", mozaicd::ADDED], None),
        Ok(None)
    )
}

pub fn unconfirmed(folder: &Path, packages: &[&Path]) -> Option<Unconfirmed> {
    let pinned = match pinned(folder) {
        Ok(None) => {
            return repeated(folder)
                .filter(|_| was_added(folder))
                .map(Unconfirmed::Repeated);
        }
        Ok(Some(pinned)) => pinned,
        Err(_) => return Some(Unconfirmed::All),
    };
    if let Some(why) = repeated(folder) {
        return Some(Unconfirmed::Repeated(why));
    }
    let Ok(now) = definitions(folder, packages) else {
        return Some(Unconfirmed::All);
    };
    let changed: Vec<String> = changes(&pinned, &now)
        .into_iter()
        .filter(|change| change.after.is_some())
        .map(|change| change.function)
        .collect();
    (!changed.is_empty()).then_some(Unconfirmed::Tools(changed))
}

#[cfg(test)]
#[path = "pins_tests.rs"]
mod tests;
