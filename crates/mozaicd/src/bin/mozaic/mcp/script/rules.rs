use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;

const MANAGED: &str = "/Library/Application Support/ClaudeCode";
pub(super) const READS: &str = "mcp__mozaic";
pub(super) const ACTS: &str = "mcp__mozaic-act";
const PROJECT_FILES: [&str; 2] = ["settings.json", "settings.local.json"];

pub(super) struct Places {
    managed: PathBuf,
    user: Option<PathBuf>,
    start: Option<PathBuf>,
}

impl Places {
    pub(super) fn here() -> Self {
        let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        Self {
            managed: MANAGED.into(),
            user: set("CLAUDE_CONFIG_DIR")
                .map(PathBuf::from)
                .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".claude"))),
            start: set("CLAUDE_PROJECT_DIR")
                .map(PathBuf::from)
                .or_else(|| std::env::current_dir().ok()),
        }
    }

    fn files(&self) -> Result<Vec<PathBuf>, PathBuf> {
        let mut files = vec![self.managed.join("managed-settings.json")];
        files.extend(drop_ins(&self.managed.join("managed-settings.d"))?);
        files.extend(self.user.iter().map(|user| user.join("settings.json")));
        if let Some(start) = &self.start {
            for folder in project_folders(start)? {
                let claude = folder.join(".claude");
                files.extend(PROJECT_FILES.map(|name| claude.join(name)));
            }
        }
        Ok(files)
    }
}

fn drop_ins(folder: &Path) -> Result<Vec<PathBuf>, PathBuf> {
    let unreadable = |_| folder.to_owned();
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(unreadable(error)),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(unreadable)?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn project_folders(start: &Path) -> Result<Vec<PathBuf>, PathBuf> {
    let mut folders = vec![start.to_owned()];
    let Some(root) = start
        .ancestors()
        .find(|folder| folder.join(".git").exists())
    else {
        return Ok(folders);
    };
    folders.push(root.to_owned());
    folders.extend(main_checkout(root)?);
    folders.dedup();
    Ok(folders)
}

fn main_checkout(root: &Path) -> Result<Option<PathBuf>, PathBuf> {
    let link = root.join(".git");
    if link.is_dir() {
        return Ok(None);
    }
    let said = std::fs::read_to_string(&link).map_err(|_| link.clone())?;
    let Some(git_dir) = said.trim().strip_prefix("gitdir:") else {
        return Err(link);
    };
    let git_dir = root.join(git_dir.trim());
    let common = match std::fs::read_to_string(git_dir.join("commondir")) {
        Ok(common) => git_dir.join(common.trim()),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(git_dir.join("commondir")),
    };
    let common = common.canonicalize().map_err(|_| common.clone())?;
    Ok(common.parent().map(Path::to_owned))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Deny,
    Ask,
}

impl Kind {
    const ALL: [Self; 2] = [Self::Deny, Self::Ask];

    fn key(self) -> &'static str {
        match self {
            Self::Deny => "deny",
            Self::Ask => "ask",
        }
    }
}

#[derive(Debug)]
struct Rule {
    kind: Kind,
    tools: String,
    file: PathBuf,
}

impl Rule {
    fn covers(&self, server: &str, tool: &str) -> bool {
        self.tools == server || matches(&self.tools, &format!("{server}__{tool}"))
    }

    fn refusal(&self, tool: &str) -> String {
        let file = self.file.display();
        match self.kind {
            Kind::Deny => {
                format!("a script can't call {tool}, as a permission rule in {file} denies it")
            }
            Kind::Ask => format!(
                "a script can't call {tool}, as a permission rule in {file} asks about it. Call the tool on its own, outside a script, where the rule can ask"
            ),
        }
    }
}

fn matches(pattern: &str, name: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else {
        return pattern == name;
    };
    let Some(mut name) = name.strip_prefix(start) else {
        return false;
    };
    let mut parts: Vec<&str> = rest.split('*').collect();
    let end = parts.pop().unwrap_or_default();
    for part in parts {
        let Some(found) = name.find(part) else {
            return false;
        };
        name = &name[found + part.len()..];
    }
    name.ends_with(end)
}

fn rules_in(file: &Path) -> Result<Vec<Rule>, PathBuf> {
    let unreadable = || file.to_owned();
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(unreadable()),
    };
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let settings: Value = serde_json::from_str(text).map_err(|_| unreadable())?;
    let settings = settings.as_object().ok_or_else(unreadable)?;
    let Some(permissions) = settings.get("permissions") else {
        return Ok(Vec::new());
    };
    let permissions = permissions.as_object().ok_or_else(unreadable)?;
    let mut rules = Vec::new();
    for kind in Kind::ALL {
        let Some(listed) = permissions.get(kind.key()) else {
            continue;
        };
        for rule in listed.as_array().ok_or_else(unreadable)? {
            let rule = rule.as_str().ok_or_else(unreadable)?;
            let tools = rule.split_once('(').map_or(rule, |(tools, _)| tools);
            rules.push(Rule {
                kind,
                tools: tools.trim().to_owned(),
                file: file.to_owned(),
            });
        }
    }
    Ok(rules)
}

pub(super) struct Rules(Result<Vec<Rule>, PathBuf>);

#[cfg(test)]
impl Default for Rules {
    fn default() -> Self {
        Self(Ok(Vec::new()))
    }
}

impl Rules {
    #[cfg(test)]
    pub(super) fn of_deny(tools: &str) -> Self {
        Self(Ok(vec![Rule {
            kind: Kind::Deny,
            tools: tools.to_owned(),
            file: "settings.json".into(),
        }]))
    }

    pub(super) fn read(places: &Places) -> Self {
        Self(places.files().and_then(|files| {
            let mut rules = Vec::new();
            for file in files {
                rules.extend(rules_in(&file)?);
            }
            Ok(rules)
        }))
    }

    pub(super) fn refusal(&self, server: &str, tool: &str) -> Option<String> {
        match &self.0 {
            Err(file) => Some(format!(
                "a script can't call {tool}, as {} couldn't be read as settings, so its permission rules aren't known. Call the tool on its own, outside a script",
                file.display()
            )),
            Ok(rules) => Kind::ALL.into_iter().find_map(|kind| {
                rules
                    .iter()
                    .find(|rule| rule.kind == kind && rule.covers(server, tool))
                    .map(|rule| rule.refusal(tool))
            }),
        }
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
