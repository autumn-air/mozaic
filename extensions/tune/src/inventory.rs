use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;
use serde_json::Value;

use crate::models::{RESEARCH, REVIEWS};
use crate::mozaic_tune::{ModelKind, ModelSeen, ModelSource};
use crate::words::{cap, has_secret};

pub const TRANSCRIPTS: usize = 20;
pub const TAIL_BYTES: u64 = 131_072;
pub const RULE_LINES: usize = 20;
const VISIT_LIMIT: usize = 20_000;
const RULE_LINE_LIMIT: usize = 300;
const SETTINGS_KEYS: [&str; 3] = ["model", "effortLevel", "modelSettings"];
const MODEL_NAMES: [&str; 4] = ["opus", "sonnet", "haiku", "fable"];
const INHERIT: &str = "inherit";
#[cfg(test)]
pub const COVERED_SETTINGS: [&str; 2] = ["model", "effort"];

#[derive(Debug, Default, PartialEq)]
pub struct Inventory {
    pub agents: Vec<(String, String)>,
    pub settings: Vec<(String, String)>,
    pub ran: Vec<(String, String)>,
    pub rules: Vec<String>,
}

pub fn review_seen(model: &str, effort: &str) -> ModelSeen {
    ModelSeen {
        kind: ModelKind::Review,
        name: REVIEWS.to_owned(),
        model: model.to_owned(),
        effort: Some(effort.to_owned()).filter(|effort| !effort.is_empty()),
        source: ModelSource::Settings,
        session: None,
    }
}

pub fn research_seen(model: &str) -> ModelSeen {
    ModelSeen {
        kind: ModelKind::Review,
        name: RESEARCH.to_owned(),
        model: model.to_owned(),
        effort: Some(crate::research::EFFORT.to_owned()),
        source: ModelSource::Settings,
        session: None,
    }
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !name.starts_with('.')
}

pub fn frontmatter_model(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    lines
        .take_while(|line| line.trim() != "---")
        .find_map(|line| line.strip_prefix("model:"))
        .map(|value| {
            value
                .trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .to_owned()
        })
        .filter(|model| !model.is_empty() && !model.eq_ignore_ascii_case(INHERIT))
}

fn agent_file(folder: &Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(folder.join(format!("{name}.md"))).ok()?;
    frontmatter_model(&text)
}

pub fn definition_model(home: &Path, cwd: Option<&str>, name: &str) -> Option<String> {
    if !plain(name) {
        return None;
    }
    cwd.and_then(|cwd| agent_file(&Path::new(cwd).join(".claude").join("agents"), name))
        .or_else(|| agent_file(&home.join(".claude").join("agents"), name))
}

fn agent_defaults(home: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(home.join(".claude").join("agents")) else {
        return Vec::new();
    };
    let mut found: Vec<(String, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            (path.extension()? == "md").then_some(())?;
            Some((
                name,
                frontmatter_model(&std::fs::read_to_string(&path).ok()?)?,
            ))
        })
        .collect();
    found.sort();
    found
}

fn settings_defaults(home: &Path) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(home.join(".claude").join("settings.json")) else {
        return Vec::new();
    };
    let Ok(Value::Object(whole)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    SETTINGS_KEYS
        .iter()
        .filter_map(|key| {
            let value = whole.get(*key)?;
            Some(((*key).to_owned(), cap(&value.to_string(), 400)))
        })
        .collect()
}

#[derive(Deserialize)]
struct Line {
    message: Option<Said>,
}

#[derive(Deserialize)]
struct Said {
    model: Option<String>,
}

pub fn ran_model(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let start = length.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut tail = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut tail).ok()?;
    let mut lines = tail.split(|byte| *byte == b'\n');
    if start > 0 {
        lines.next();
    }
    lines
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .find_map(|line| {
            let model = serde_json::from_slice::<Line>(line).ok()?.message?.model?;
            (!model.is_empty() && !model.starts_with('<')).then_some(model)
        })
}

fn newest_transcripts(root: &Path, most: usize) -> Vec<(String, PathBuf)> {
    let mut visited = 0;
    let mut found: Vec<(SystemTime, String, PathBuf)> = Vec::new();
    let projects = std::fs::read_dir(root).into_iter().flatten().flatten();
    for project in projects {
        for session in std::fs::read_dir(project.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let folder = session.path().join("subagents");
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                visited += 1;
                if visited > VISIT_LIMIT {
                    break;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some(id) = name
                    .strip_prefix("agent-")
                    .and_then(|rest| rest.strip_suffix(".jsonl"))
                else {
                    continue;
                };
                let when = entry
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                found.push((when, id.to_owned(), entry.path()));
            }
        }
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.0));
    found.truncate(most);
    found.into_iter().map(|(_, id, path)| (id, path)).collect()
}

fn ran_on(home: &Path) -> Vec<(String, String)> {
    newest_transcripts(&home.join(".claude").join("projects"), TRANSCRIPTS)
        .into_iter()
        .filter_map(|(id, path)| Some((id, ran_model(&path)?)))
        .collect()
}

fn names_a_model(line: &str) -> bool {
    let lowered = line.to_lowercase();
    MODEL_NAMES.iter().any(|name| lowered.contains(name))
}

fn model_lines(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && names_a_model(line) && !has_secret(line))
        .map(|line| cap(line, RULE_LINE_LIMIT))
}

fn rules(home: &Path) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut take = |text: &str| {
        for line in model_lines(text) {
            if found.len() < RULE_LINES && !found.contains(&line) {
                found.push(line);
            }
        }
    };
    if let Ok(text) = std::fs::read_to_string(home.join(".claude").join("CLAUDE.md")) {
        take(&text);
    }
    let projects = home.join(".claude").join("projects");
    let mut folders: Vec<PathBuf> = std::fs::read_dir(projects)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("memory").join("MEMORY.md"))
        .collect();
    folders.sort();
    for index in folders {
        if let Ok(text) = std::fs::read_to_string(index) {
            take(&text);
        }
    }
    found
}

pub fn read(home: &Path) -> Inventory {
    Inventory {
        agents: agent_defaults(home),
        settings: settings_defaults(home),
        ran: ran_on(home),
        rules: rules(home),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn an_agents_model_is_read_from_its_frontmatter_and_inherit_means_none() {
        let text = "---\nname: coder\nmodel: \"sonnet\"\n---\nmodel: opus in the body";
        assert_eq!(frontmatter_model(text).as_deref(), Some("sonnet"));
        assert_eq!(frontmatter_model("---\nmodel: inherit\n---\n"), None);
        assert_eq!(frontmatter_model("no frontmatter\nmodel: opus"), None);
    }

    #[test]
    fn defaults_come_from_the_agents_files_and_only_three_keys_of_the_settings_file() {
        let home = tempfile::tempdir().unwrap();
        let claude = home.path().join(".claude");
        write(
            &claude.join("agents").join("coder.md"),
            "---\nmodel: haiku\n---\n",
        );
        write(
            &claude.join("agents").join("plain.md"),
            "---\nname: plain\n---\n",
        );
        write(
            &claude.join("settings.json"),
            r#"{"model":"opus","effortLevel":"xhigh","modelSettings":{"a":{"effortLevel":"high"}},"env":{"TOKEN":"ghp_abcdefghijklmnopqrstuvwxyz0123"},"hooks":{}}"#,
        );
        let inventory = read(home.path());
        assert_eq!(
            inventory.agents,
            vec![("coder".to_owned(), "haiku".to_owned())]
        );
        let keys: Vec<&str> = inventory
            .settings
            .iter()
            .map(|(key, _)| key.as_str())
            .collect();
        assert_eq!(keys, ["model", "effortLevel", "modelSettings"]);
        assert!(!format!("{:?}", inventory.settings).contains("ghp_"));
        assert_eq!(
            definition_model(home.path(), None, "coder").as_deref(),
            Some("haiku")
        );
        assert_eq!(definition_model(home.path(), None, "../coder"), None);
        assert_eq!(definition_model(home.path(), None, "plain"), None);
    }

    #[test]
    fn a_project_agent_beats_the_one_in_your_home() {
        let home = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        write(
            &home.path().join(".claude/agents/coder.md"),
            "---\nmodel: haiku\n---\n",
        );
        write(
            &project.path().join(".claude/agents/coder.md"),
            "---\nmodel: sonnet\n---\n",
        );
        let cwd = project.path().to_str().unwrap();
        assert_eq!(
            definition_model(home.path(), Some(cwd), "coder").as_deref(),
            Some("sonnet")
        );
    }

    #[test]
    fn the_model_a_subagent_ran_on_is_the_last_one_in_the_tail_of_its_transcript_and_no_text_is_kept()
     {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join(".claude/projects/-work/uuid-1/subagents");
        let long = "x".repeat(TAIL_BYTES as usize + 10);
        let transcript = format!(
            "{{\"type\":\"assistant\",\"message\":{{\"model\":\"claude-opus-5-5\",\"content\":\"{long}\"}}}}\n{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"private words\"}}}}\n{{\"type\":\"assistant\",\"message\":{{\"model\":\"claude-sonnet-5\",\"content\":\"hi\"}}}}\n{{\"type\":\"assistant\",\"message\":{{\"model\":\"<synthetic>\"}}}}\n{{\"type\":\"user\",\"message\":\"a string\"}}\n"
        );
        write(&folder.join("agent-abc123.jsonl"), &transcript);
        write(&folder.join("notes.txt"), "not a transcript");
        let inventory = read(home.path());
        assert_eq!(
            inventory.ran,
            vec![("abc123".to_owned(), "claude-sonnet-5".to_owned())]
        );
        assert!(!format!("{inventory:?}").contains("private words"));
    }

    #[test]
    fn only_the_newest_twenty_transcripts_are_read() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join(".claude/projects/-work/uuid-1/subagents");
        for n in 0..(TRANSCRIPTS + 5) {
            write(
                &folder.join(format!("agent-a{n}.jsonl")),
                "{\"message\":{\"model\":\"claude-opus-5\"}}\n",
            );
        }
        assert_eq!(read(home.path()).ran.len(), TRANSCRIPTS);
    }

    #[test]
    fn her_rules_for_the_reviewer_are_only_the_lines_that_name_a_model_and_at_most_twenty() {
        let home = tempfile::tempdir().unwrap();
        let claude = home.path().join(".claude");
        write(
            &claude.join("CLAUDE.md"),
            "# Rules\n- Be brief\n- BUILD helpers always sonnet\n- token ghp_abcdefghijklmnopqrstuvwxyz0123 opus\n",
        );
        let many: String = (0..30).map(|n| format!("- use haiku for {n}\n")).collect();
        write(
            &claude.join("projects/-a/memory/MEMORY.md"),
            &format!("{many}- unrelated\n"),
        );
        let rules = read(home.path()).rules;
        assert_eq!(rules.len(), RULE_LINES);
        assert_eq!(rules[0], "- BUILD helpers always sonnet");
        assert!(rules.iter().all(|line| names_a_model(line)));
        assert!(!rules.iter().any(|line| line.contains("ghp_")));
    }

    #[test]
    fn every_model_or_effort_setting_tune_ups_has_has_a_row_in_the_inventory() {
        let toml = include_str!("../mozaic.toml");
        let settings = toml
            .split("[settings]")
            .nth(1)
            .and_then(|rest| rest.split("\n[").next())
            .unwrap();
        let keys: Vec<&str> = settings
            .lines()
            .filter_map(|line| line.split_once('=').map(|(key, _)| key.trim()))
            .collect();
        assert!(keys.contains(&"model"));
        for key in keys
            .iter()
            .filter(|key| **key == "model" || key.contains("effort"))
        {
            assert!(COVERED_SETTINGS.contains(key), "{key} has no inventory row");
        }
        let seen = review_seen("opus", "high");
        assert_eq!(
            (seen.model.as_str(), seen.effort.as_deref(), seen.kind),
            ("opus", Some("high"), ModelKind::Review)
        );
    }
}
