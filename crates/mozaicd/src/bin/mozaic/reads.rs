use std::path::Path;
use std::process::ExitCode;

use mozaicd::{ADDED, Paths, READS_CONFIRMED};

use crate::{git, prompt};

fn flagged(folder: &Path) -> Result<Vec<String>, String> {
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

fn set(folder: &Path, on: bool) -> Result<(), String> {
    if mozaicd::downloaded(folder) {
        let mut record = mozaicd::installed::record(folder)?;
        record.reads_confirmed = if on { flagged(folder)? } else { Vec::new() };
        return mozaicd::installed::keep(folder, &record);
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

pub fn ask(folder: &Path, package: &str, yes: bool) -> Result<(), String> {
    let name = mozaicd::installed::named(folder, package);
    let tools = flagged(folder)?;
    if tools.is_empty() {
        return Ok(());
    }
    println!("{name} marks these tools as reads: {}", tools.join(", "));
    let allowed = !yes
        && prompt::answerable()
        && prompt::confirmed(
            "Let your agent call these without asking when Quiet reads is on?",
            false,
        );
    set(folder, allowed)?;
    println!("{}", answered(folder, package, allowed));
    Ok(())
}

fn answered(folder: &Path, package: &str, allowed: bool) -> String {
    let name = mozaicd::installed::named(folder, package);
    if allowed {
        format!("{name}'s read tools skip the question when Quiet reads is on")
    } else {
        format!(
            "your agent will ask before each of {name}'s tools; mozaic ext reads {name} on lets it call the read tools without asking"
        )
    }
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let (name, choice) = match args {
        [name] => (name, None),
        [name, choice] if choice == "on" || choice == "off" => (name, Some(choice == "on")),
        _ => return Err(crate::USAGE.to_owned()),
    };
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let folder = paths.your_extensions().join(name);
    if std::fs::symlink_metadata(&folder).is_err() {
        return Err(format!("you have no extension named {name}"));
    }
    if git::run(&folder, &["config", "--get", ADDED]).is_err() {
        return Err(format!(
            "{name} wasn't added from a git URL, so its read tools aren't held back"
        ));
    }
    if let Some(on) = choice {
        set(&folder, on)?;
    }
    let tools = flagged(&folder)?;
    let said = match (tools.is_empty(), confirmed(&folder)) {
        (true, _) => format!("{name} marks no tools as reads"),
        (false, true) => format!(
            "{name}'s read tools ({}) skip the question when Quiet reads is on",
            tools.join(", ")
        ),
        (false, false) => format!(
            "your agent asks before each of {name}'s tools, including {}",
            tools.join(", ")
        ),
    };
    println!("{said}");
    Ok(ExitCode::SUCCESS)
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
    fn an_extension_whose_folder_is_gone_is_held_back() {
        let dir = tempfile::tempdir().unwrap();
        assert!(held_back(&dir.path().join("extensions/queue")));
    }

    #[test]
    fn what_asks_first_is_named_for_the_command_that_reaches_it() {
        let yours = answered(Path::new("/c/extensions/git"), "kim:git", false);
        assert!(yours.contains("mozaic ext reads git on"), "{yours}");
        let theirs = answered(Path::new("/d/installed/kim-git"), "kim:git", false);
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
