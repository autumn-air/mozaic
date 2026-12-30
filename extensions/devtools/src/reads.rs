use mozaic_catalog::{NoteReads, NoteReadsReply};
use mozaic_reactor::Process;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::AllowReads;

const CATALOG: &str = mozaic_catalog::PACKAGE;
const NOT_ADDED: i32 = 3;
const SCRIPT: &str = "git -C \"$0\" config --get mozaic.added >/dev/null || exit 3; git -C \"$0\" config --get mozaic.reads-confirmed || echo false";

#[derive(Debug, PartialEq, Eq)]
pub struct Reads {
    pub tools: u32,
    pub confirmed: bool,
}

pub fn marked(manifest: &str) -> u32 {
    let Ok(manifest) = manifest.parse::<toml::Table>() else {
        return 0;
    };
    let count = manifest
        .get("tool")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|tool| tool.get("reads").and_then(toml::Value::as_bool) == Some(true))
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub fn settled(manifest: Option<&str>, code: Option<i32>, said: &str) -> Reads {
    let tools = match code {
        Some(NOT_ADDED) => 0,
        _ => manifest.map_or(0, marked),
    };
    Reads {
        tools,
        confirmed: said.trim() == "true",
    }
}

async fn read(tools: &Tools, folder: &str) -> Reads {
    let manifest = std::fs::read_to_string(format!("{folder}/mozaic.toml")).ok();
    let output = Process::run(&tools.command("/bin/sh", &["-c", SCRIPT, folder])).await;
    settled(manifest.as_deref(), output.code, &output.text())
}

async fn noted(folder: &str, reads: Reads) -> Result<(), String> {
    let note = NoteReads {
        folder: folder.to_owned(),
        tools: reads.tools,
        confirmed: reads.confirmed,
    };
    match mozaic_reactor::request(CATALOG, &note).await? {
        NoteReadsReply::Ok { .. } => Ok(()),
        NoteReadsReply::Err { value } => Err(value),
    }
}

pub async fn reported(folder: &str) {
    let Some(tools) = Tools::from_env() else {
        return;
    };
    let reads = read(&tools, folder).await;
    if let Err(reason) = noted(folder, reads).await {
        eprintln!("couldn't tell the catalog about {folder}'s read tools: {reason}");
    }
}

pub async fn allow(tools: Tools, name: String, on: bool, id: String) {
    customizing::answer::<AllowReads>(&id, allowed(&tools, &name, on).await);
}

async fn allowed(tools: &Tools, name: &str, on: bool) -> Result<String, String> {
    let choice = if on { "on" } else { "off" };
    let output = Process::run(&tools.cli(&["ext", "reads", name, choice])).await;
    let said = output.tail(1);
    if !output.succeeded() {
        return Err(said);
    }
    reported(&tools.folder(name)).await;
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_the_tools_a_manifest_marks_as_reads() {
        let manifest = "[[tool]]\nfunction = \"look\"\nreads = true\n\n[[tool]]\nfunction = \"act\"\n\n[[tool]]\nfunction = \"peek\"\nreads = true\n\n[[tool]]\nfunction = \"cut\"\nreads = false\n";
        assert_eq!(marked(manifest), 2);
        assert_eq!(marked("icon = \"x\""), 0);
        assert_eq!(marked("not toml ["), 0);
    }

    #[test]
    fn an_extension_that_was_not_added_has_no_reads_line_and_one_that_was_says_what_you_confirmed()
    {
        let manifest = Some("[[tool]]\nfunction = \"look\"\nreads = true\n");
        assert_eq!(
            settled(manifest, Some(NOT_ADDED), ""),
            Reads {
                tools: 0,
                confirmed: false
            }
        );
        assert_eq!(
            settled(manifest, Some(0), "false\n"),
            Reads {
                tools: 1,
                confirmed: false
            }
        );
        assert_eq!(
            settled(manifest, Some(0), "true\n"),
            Reads {
                tools: 1,
                confirmed: true
            }
        );
        assert_eq!(settled(None, Some(0), "true").tools, 0);
    }

    #[test]
    fn the_script_reads_added_and_confirmed_from_the_extensions_own_git_config() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_str().unwrap();
        let run = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(folder)
                .args(args)
                .output()
                .unwrap()
        };
        let script = || {
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", SCRIPT, folder])
                .output()
                .unwrap();
            (
                output.status.code(),
                String::from_utf8_lossy(&output.stdout).into_owned(),
            )
        };
        run(&["init", "--quiet"]);
        assert_eq!(script().0, Some(NOT_ADDED));
        run(&["config", "mozaic.added", "https://example.com/x"]);
        assert_eq!(script(), (Some(0), "false\n".to_owned()));
        run(&["config", "mozaic.reads-confirmed", "true"]);
        assert_eq!(script(), (Some(0), "true\n".to_owned()));
    }

    #[test]
    fn the_switch_is_for_the_person_only_so_it_is_not_a_tool_or_a_command() {
        let manifest: toml::Table = include_str!("../mozaic.toml").parse().unwrap();
        let kept_out = manifest["not-tools"].as_array().unwrap();
        assert!(
            kept_out
                .iter()
                .any(|name| name.as_str() == Some("allow-reads"))
        );
        let mut reaches = Vec::new();
        for (table, entries) in &manifest {
            if table == "not-tools" || table == "risk" {
                continue;
            }
            let text = entries.to_string();
            if text.contains("allow-reads") {
                reaches.push(table.clone());
            }
        }
        assert_eq!(reaches, Vec::<String>::new());
    }
}
