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
    git::run(folder, &["config", "--get", READS_CONFIRMED]).is_ok_and(|said| said == "true")
}

fn set(folder: &Path, on: bool) -> Result<(), String> {
    git::run(
        folder,
        &["config", READS_CONFIRMED, if on { "true" } else { "false" }],
    )
    .map(drop)
}

pub fn held_back(folder: &Path) -> bool {
    git::run(folder, &["config", "--get", ADDED]).is_ok() && !confirmed(folder)
}

pub fn ask(folder: &Path, name: &str, yes: bool) -> Result<(), String> {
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
    if allowed {
        println!("{name}'s read tools skip the question when Quiet reads is on");
    } else {
        println!(
            "your agent will ask before each of {name}'s tools; mozaic ext reads {name} on lets it call the read tools without asking"
        );
    }
    Ok(())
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
