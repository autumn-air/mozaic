use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

use mozaic_catalog::{Installed, NoteReads, NoteReadsReply};
use mozaic_reactor::Process;
use serde::Deserialize;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::AllowReads;
use crate::watched;

const CATALOG: &str = mozaic_catalog::PACKAGE;
const NOT_ADDED: i32 = 3;
const RECORDS: &str = ".records";
const GONE: Reads = Reads {
    tools: 0,
    confirmed: false,
};
const SCRIPT: &str = "git -C \"$0\" config --get mozaic.added >/dev/null || exit 3; git -C \"$0\" config --get mozaic.reads-confirmed || echo false";

pub type Noted = BTreeMap<String, Reads>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reads {
    pub tools: u32,
    pub confirmed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    reads_confirmed: Vec<String>,
}

fn marked(manifest: &str) -> Vec<String> {
    let Ok(manifest) = manifest.parse::<toml::Table>() else {
        return Vec::new();
    };
    manifest
        .get("tool")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|tool| tool.get("reads").and_then(toml::Value::as_bool) == Some(true))
        .filter_map(|tool| Some(tool.get("function")?.as_str()?.to_owned()))
        .collect()
}

fn counted(marked: &[String]) -> u32 {
    u32::try_from(marked.len()).unwrap_or(u32::MAX)
}

pub fn settled(manifest: Option<&str>, code: Option<i32>, said: &str) -> Reads {
    let tools = match code {
        Some(NOT_ADDED) => 0,
        _ => manifest.map_or(0, |manifest| counted(&marked(manifest))),
    };
    Reads {
        tools,
        confirmed: said.trim() == "true",
    }
}

fn by_record(manifest: Option<&str>, record: Option<&str>) -> Reads {
    let marked = manifest.map(marked).unwrap_or_default();
    let confirmed = record
        .and_then(|record| serde_json::from_str::<Record>(record).ok())
        .map(|record| record.reads_confirmed)
        .unwrap_or_default();
    Reads {
        tools: counted(&marked),
        confirmed: !marked.is_empty() && marked.iter().all(|tool| confirmed.contains(tool)),
    }
}

fn manifest_of(folder: &str) -> Option<String> {
    std::fs::read_to_string(format!("{folder}/mozaic.toml")).ok()
}

fn of_download(folder: &str) -> Reads {
    let path = Path::new(folder);
    let record = path.file_name().and_then(|name| {
        let file = format!("{}.json", name.to_str()?);
        std::fs::read_to_string(path.with_file_name(RECORDS).join(file)).ok()
    });
    by_record(manifest_of(folder).as_deref(), record.as_deref())
}

fn news(noted: &Noted, now: &Noted) -> Noted {
    let changed = now
        .iter()
        .filter(|(folder, reads)| noted.get(*folder) != Some(*reads))
        .map(|(folder, reads)| (folder.clone(), *reads));
    let gone = noted
        .keys()
        .filter(|folder| !now.contains_key(*folder))
        .map(|folder| (folder.clone(), GONE));
    changed.chain(gone).collect()
}

pub async fn follow(noted_before: &RefCell<Noted>, downloads: &[String]) {
    let now: Noted = downloads
        .iter()
        .map(|folder| (folder.clone(), of_download(folder)))
        .collect();
    let news = news(&noted_before.borrow(), &now);
    for (folder, reads) in news {
        if let Err(reason) = noted(&folder, reads).await {
            eprintln!("couldn't tell the catalog about {folder}'s read tools: {reason}");
            continue;
        }
        let mut before = noted_before.borrow_mut();
        if now.contains_key(&folder) {
            before.insert(folder, reads);
        } else {
            before.remove(&folder);
        }
    }
}

async fn read(tools: &Tools, folder: &str) -> Reads {
    if watched::downloaded(folder) {
        return of_download(folder);
    }
    let manifest = manifest_of(folder);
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
    match folder_of(tools, name) {
        Ok(Some(folder)) => reported(&folder).await,
        Ok(None) => {}
        Err(reason) => eprintln!("couldn't find {name}'s folder: {reason}"),
    }
    Ok(said)
}

fn folder_of(tools: &Tools, name: &str) -> Result<Option<String>, String> {
    if !customizing::names_a_download(name) {
        return Ok(Some(tools.folder(name)));
    }
    let installed = mozaic_reactor::query(CATALOG, &Installed {})?;
    Ok(installed
        .into_iter()
        .find(|extension| extension.pkg == name)
        .map(|extension| extension.folder))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outside_hooks;

    #[test]
    fn it_counts_the_tools_a_manifest_marks_as_reads() {
        let manifest = "[[tool]]\nfunction = \"look\"\nreads = true\n\n[[tool]]\nfunction = \"act\"\n\n[[tool]]\nfunction = \"peek\"\nreads = true\n\n[[tool]]\nfunction = \"cut\"\nreads = false\n";
        assert_eq!(marked(manifest), ["look", "peek"]);
        assert!(marked("icon = \"x\"").is_empty());
        assert!(marked("not toml [").is_empty());
    }

    const LOOK: &str = "[[tool]]\nfunction = \"look\"\nreads = true\n";
    const PEEK: &str = "[[tool]]\nfunction = \"peek\"\nreads = true\n";

    #[test]
    fn a_downloads_reads_are_confirmed_only_when_its_record_names_every_one() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("installed/kim-git");
        let records = dir.path().join("installed/.records");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&records).unwrap();
        let has = |manifest: &str| std::fs::write(folder.join("mozaic.toml"), manifest).unwrap();
        let reads = || {
            let Reads { tools, confirmed } = of_download(folder.to_str().unwrap());
            (tools, confirmed)
        };
        has(LOOK);
        assert_eq!(reads(), (1, false));
        let record = records.join("kim-git.json");
        std::fs::write(
            &record,
            r#"{"name": "kim:git", "readsConfirmed": ["look"]}"#,
        )
        .unwrap();
        assert_eq!(reads(), (1, true));
        has(&format!("{LOOK}\n{PEEK}"));
        assert_eq!(reads(), (2, false));
        has("icon = \"x\"");
        assert_eq!(reads(), (0, false));
    }

    #[test]
    fn a_downloads_reads_are_noted_when_new_or_changed_and_dropped_when_it_is_gone() {
        let reads = |tools, confirmed| Reads { tools, confirmed };
        let noted = |all: &[(&str, Reads)]| -> Noted {
            all.iter()
                .map(|(folder, reads)| ((*folder).to_owned(), *reads))
                .collect()
        };
        let before = noted(&[
            ("same", reads(1, true)),
            ("updated", reads(1, true)),
            ("gone", reads(2, true)),
        ]);
        let now = noted(&[
            ("same", reads(1, true)),
            ("updated", reads(2, false)),
            ("new", reads(0, false)),
        ]);
        assert_eq!(
            news(&before, &now),
            noted(&[
                ("updated", reads(2, false)),
                ("new", reads(0, false)),
                ("gone", GONE)
            ])
        );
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
            outside_hooks::command("git")
                .arg("-C")
                .arg(folder)
                .args(args)
                .output()
                .unwrap()
        };
        let script = || {
            let output = outside_hooks::command("/bin/sh")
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
