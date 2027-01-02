use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use mozaicd::installed::{self, Found, Record};
use mozaicd::{ADDED, Paths, READS_CONFIRMED};

use crate::prebuilt::{Answer, say};
use crate::{git, staging};

pub const QUESTION: &str = "Let your agent call these without asking when Quiet reads is on?";

pub fn flagged(folder: &Path) -> Result<Vec<String>, String> {
    let path = folder.join("mozaic.toml");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: toml::Table = text
        .parse()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(manifest
        .get("tool")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|tool| tool.get("reads").and_then(toml::Value::as_bool) == Some(true))
        .filter_map(|tool| tool.get("function")?.as_str().map(str::to_owned))
        .collect())
}

fn confirmed(folder: &Path) -> bool {
    if mozaicd::downloaded(folder) {
        return match (mozaicd::installed::record(folder), flagged(folder)) {
            (Ok(record), Ok(tools)) => tools
                .iter()
                .all(|tool| record.reads_confirmed.contains(tool)),
            _ => false,
        };
    }
    git::run(folder, &["config", "--get", READS_CONFIRMED]).is_ok_and(|said| said == "true")
}

struct Seen {
    record: Record,
    tools: Vec<String>,
}

impl Seen {
    fn of(folder: &Path) -> Result<Self, String> {
        Ok(Seen {
            record: installed::record(folder)?,
            tools: flagged(folder)?,
        })
    }
}

fn answer(folder: &Path, seen: Option<Seen>) -> Result<(), String> {
    let _alone = staging::alone_with(folder, staging::WAIT)?;
    let mut record = installed::record(folder)?;
    record.reads_confirmed = match seen {
        Some(seen) if seen.record != record => {
            return Err(staging::changed_meanwhile(&record.package));
        }
        Some(seen) => seen.tools,
        None => Vec::new(),
    };
    installed::keep(folder, &record)
}

fn set(folder: &Path, on: bool) -> Result<(), String> {
    if mozaicd::downloaded(folder) {
        let seen = on.then(|| Seen::of(folder)).transpose()?;
        return answer(folder, seen);
    }
    git::run(
        folder,
        &["config", READS_CONFIRMED, if on { "true" } else { "false" }],
    )
    .map(drop)
}

pub fn held_back(folder: &Path) -> bool {
    mozaicd::added(folder) && !confirmed(folder)
}

pub fn ask(
    folder: &Path,
    package: &str,
    answer: Answer,
    out: &mut dyn Write,
) -> Result<(), String> {
    let name = mozaicd::installed::named(folder, package);
    let tools = flagged(folder)?;
    if tools.is_empty() {
        return Ok(());
    }
    say(out, &format!("{}\n", marked(name, &tools)))?;
    let allowed = answer.is_some_and(|ask| ask(QUESTION));
    set(folder, allowed)?;
    say(out, &format!("{}\n", answered(name, allowed)))
}

pub fn marked(name: &str, tools: &[String]) -> String {
    format!("{name} marks these tools as reads: {}", tools.join(", "))
}

pub fn answered(name: &str, allowed: bool) -> String {
    if allowed {
        format!("{name}'s read tools skip the question when Quiet reads is on")
    } else {
        format!(
            "your agent will ask before each of {name}'s tools; mozaic ext reads {name} on lets it call the read tools without asking"
        )
    }
}

pub fn asked_first(name: &str, tools: &[String]) -> String {
    format!(
        "your agent will ask before each use of {}; mozaic ext reads {name} on lets it call {name}'s read tools without asking",
        tools.join(", ")
    )
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let (name, choice) = match args {
        [name] => (name, None),
        [name, choice] if choice == "on" || choice == "off" => (name, Some(choice == "on")),
        _ => return Err(crate::USAGE.to_owned()),
    };
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    println!("{}", chosen(&paths, name, choice)?);
    Ok(ExitCode::SUCCESS)
}

fn chosen(paths: &Paths, name: &str, choice: Option<bool>) -> Result<String, String> {
    let (folder, name) = match staging::found(paths, name)? {
        None => return Err(format!("you have no extension named {name}")),
        Some(Found::Download(download)) => (download.folder, download.name),
        Some(Found::Yours(folder)) => {
            if git::run(&folder, &["config", "--get", ADDED]).is_err() {
                return Err(format!(
                    "{name} wasn't added from a git URL, so its read tools aren't held back"
                ));
            }
            (folder, name.to_owned())
        }
    };
    if let Some(on) = choice {
        set(&folder, on)?;
    }
    let tools = flagged(&folder)?;
    Ok(match (tools.is_empty(), confirmed(&folder)) {
        (true, _) => format!("{name} marks no tools as reads"),
        (false, true) => format!(
            "{name}'s read tools ({}) skip the question when Quiet reads is on",
            tools.join(", ")
        ),
        (false, false) => format!(
            "your agent asks before each of {name}'s tools, including {}",
            tools.join(", ")
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads;

    const LOOK: &str = "[[tool]]\nfunction = \"look\"\nreads = true\n";

    fn download(data: &Path, manifest: &str) -> std::path::PathBuf {
        let folder = downloads::folder_of(data, "kim:git");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mozaic.toml"), manifest).unwrap();
        folder
    }

    #[test]
    fn a_downloads_read_tools_are_confirmed_by_name_so_one_an_update_adds_is_held_back() {
        let dir = tempfile::tempdir().unwrap();
        let folder = download(dir.path(), LOOK);
        assert!(held_back(&folder));
        assert!(set(&folder, true).is_err());
        downloads::recorded(&folder, "kim:git");
        assert!(held_back(&folder));
        set(&folder, true).unwrap();
        assert!(!held_back(&folder));
        let named = || mozaicd::installed::record(&folder).unwrap().reads_confirmed;
        assert_eq!(named(), ["look"]);
        download(
            dir.path(),
            &format!("{LOOK}\n[[tool]]\nfunction = \"peek\"\nreads = true\n"),
        );
        assert!(held_back(&folder));
        set(&folder, true).unwrap();
        assert_eq!(named(), ["look", "peek"]);
        assert!(!held_back(&folder));
        set(&folder, false).unwrap();
        assert!(named().is_empty());
        assert!(held_back(&folder));
    }

    #[test]
    fn a_downloads_answers_wait_for_another_command_to_finish_changing_downloads() {
        let dir = tempfile::tempdir().unwrap();
        let folder = downloads::installed(dir.path(), "kim:git", "0.1.0");
        std::fs::write(folder.join("mozaic.toml"), LOOK).unwrap();
        downloads::waits_its_turn(dir.path(), || set(&folder, true).unwrap());
        assert!(!held_back(&folder));
        let tools = crate::pins::Definitions::from([("look".to_owned(), "it".to_owned())]);
        downloads::waits_its_turn(dir.path(), || crate::pins::pin(&folder, &tools).unwrap());
        assert_eq!(mozaicd::installed::record(&folder).unwrap().tools, tools);
    }

    #[test]
    fn a_yes_to_the_read_tools_you_saw_never_covers_ones_an_update_brought_since() {
        let dir = tempfile::tempdir().unwrap();
        let folder = download(dir.path(), LOOK);
        downloads::recorded(&folder, "kim:git");
        let seen = Seen::of(&folder).unwrap();
        download(
            dir.path(),
            &format!("{LOOK}\n[[tool]]\nfunction = \"peek\"\nreads = true\n"),
        );
        let updated = mozaicd::installed::Record {
            version: "0.2.0".to_owned(),
            ..downloads::record_of("kim:git")
        };
        mozaicd::installed::keep(&folder, &updated).unwrap();
        assert_eq!(
            answer(&folder, Some(seen)).unwrap_err(),
            "kim:git changed while you were looking at it; run it again"
        );
        assert_eq!(mozaicd::installed::record(&folder).unwrap(), updated);
        answer(&folder, Some(Seen::of(&folder).unwrap())).unwrap();
        assert!(!held_back(&folder));
        answer(&folder, None).unwrap();
        assert!(held_back(&folder));
    }

    #[test]
    fn reads_reaches_a_download_by_its_short_name_and_confirms_the_tools_it_has_now() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        let folder = downloads::installed(&paths.data, "kim:git", "0.1.0");
        std::fs::write(folder.join("mozaic.toml"), LOOK).unwrap();
        assert_eq!(
            chosen(&paths, "git", None).unwrap(),
            "your agent asks before each of kim:git's tools, including look"
        );
        assert_eq!(
            chosen(&paths, "git", Some(true)).unwrap(),
            "kim:git's read tools (look) skip the question when Quiet reads is on"
        );
        assert!(!held_back(&folder));
        chosen(&paths, "kim:git", Some(false)).unwrap();
        assert!(held_back(&folder));
        downloads::holding(&paths.your_extensions().join("git"), "me:git", "0.1.0");
        assert_eq!(
            chosen(&paths, "git", Some(true)).unwrap_err(),
            "git wasn't added from a git URL, so its read tools aren't held back"
        );
        assert!(held_back(&folder));
        assert_eq!(
            chosen(&paths, "nothing", None).unwrap_err(),
            "you have no extension named nothing"
        );
    }

    #[test]
    fn an_extension_whose_folder_is_gone_is_held_back() {
        let dir = tempfile::tempdir().unwrap();
        assert!(held_back(&dir.path().join("extensions/queue")));
    }

    #[test]
    fn what_asks_first_is_named_for_the_command_that_reaches_it() {
        let asked = |folder: &str| {
            answered(
                mozaicd::installed::named(Path::new(folder), "kim:git"),
                false,
            )
        };
        let yours = asked("/c/extensions/git");
        assert!(yours.contains("mozaic ext reads git on"), "{yours}");
        let theirs = asked("/d/installed/kim-git");
        assert!(theirs.contains("mozaic ext reads kim:git on"), "{theirs}");
    }

    #[test]
    fn the_tools_an_extension_marks_as_reads_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("mozaic.toml"),
            "[[tool]]\nfunction = \"look\"\nreads = true\n\n[[tool]]\nfunction = \"act\"\n\n[[tool]]\nfunction = \"peek\"\nreads = true\n",
        )
        .unwrap();
        assert_eq!(flagged(dir.path()).unwrap(), ["look", "peek"]);
    }

    #[test]
    fn what_you_confirm_is_kept_in_the_extensions_own_git_config() {
        let dir = tempfile::tempdir().unwrap();
        git::run(dir.path(), &["init", "--quiet"]).unwrap();
        assert!(!confirmed(dir.path()));
        set(dir.path(), true).unwrap();
        assert!(confirmed(dir.path()));
        set(dir.path(), false).unwrap();
        assert!(!confirmed(dir.path()));
    }
}
