use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaicd::{BUILDING, Paths};

use crate::git;
use crate::lint::pascal;

pub const GUIDE: &str = "AGENTS.md";
const LEFT_BEHIND: [&str; 5] = ["target", ".git", BUILDING, "folds.wasm", "reactor.wasm"];
const TEMPLATE: &str = "sidebar-app";
const EXAMPLE: &str = "me:";
const BEFORE_YOU_BUILD: &str = "\n## Before you build\n\nRun `mozaic guide` first. It lists every extension installed now, made fresh each time, and `mozaic guide <name>` says what one records, does when asked, answers, and adds. It ends with the extensions in the stores. If an installed one already does this job, change that one instead; if one in a store does, offer to add it with `mozaic ext add <repo>`.\n";

pub fn new(args: &[String]) -> Result<ExitCode, String> {
    let (name, template) = match args {
        [name] => (name.as_str(), TEMPLATE),
        [name, flag, template] if flag == "--template" => (name.as_str(), template.as_str()),
        _ => return Err(crate::USAGE.to_owned()),
    };
    if !named(name) {
        return Err(format!(
            "`{name}` can't name an extension: use lowercase letters, digits, and dashes, starting with a letter, like branch-notes"
        ));
    }
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let source = paths.sdk.join("templates").join(template);
    let example = example_of(&source).ok_or_else(|| {
        format!(
            "Mozaic has no template named {template} (looked in {})",
            source.display()
        )
    })?;
    let folder = fresh_folder(&paths, name, "pick another name")?;
    copy_tree(&source, &folder, &|text: &str| {
        renamed(text, &example, name)
    })?;
    let guide = new_guide(
        &read(&folder.join(GUIDE)).unwrap_or_default(),
        &more(&paths),
    );
    seed(
        &folder,
        &guide,
        &format!("Started from the {template} template"),
    )?;
    println!(
        "{}",
        building_line(
            name,
            crate::build::cache_is_warm(&paths, crate::build::Profile::Quick)
        )
    );
    if let Err(problem) = crate::build::build(&folder, &folder) {
        eprintln!("mozaic ext new: {problem}");
        return Ok(ExitCode::from(1));
    }
    println!(
        "made {name} from the {template} template in {}; Mozaic loads it within a few seconds",
        folder.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn building_line(name: &str, warm: bool) -> String {
    if warm {
        format!("building {name}")
    } else {
        format!("building {name}; the first build takes a few minutes, later ones seconds")
    }
}

pub fn resolved(folder: &Path) -> Result<PathBuf, String> {
    folder
        .canonicalize()
        .map_err(|error| format!("{}: {error}", folder.display()))
}

pub fn named(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn example_of(template: &Path) -> Option<String> {
    let wit = std::fs::read_dir(template.join("wit"))
        .ok()
        .and_then(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .find(|path| path.extension().is_some_and(|extension| extension == "wit"))
        })
        .or_else(|| Some(template.join(crate::panel::SOURCE)).filter(|path| path.is_file()))?;
    let text = read(&wit)?;
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("package "))?;
    let named = line.strip_prefix("package ")?.split('@').next()?;
    named.strip_prefix(EXAMPLE).map(str::to_owned)
}

fn renamed(text: &str, example: &str, name: &str) -> String {
    let (snaked, spoken) = (example.replace('-', "_"), human(example));
    let spellings = [example, snaked.as_str(), spoken.as_str()];
    let mut made = String::with_capacity(text.len());
    let mut at = 0;
    while let Some((start, found)) = first_of(&spellings, text, at) {
        let end = start + found.len();
        made.push_str(&text[at..start]);
        made.push_str(&spelled(name, found, &text[..start], &text[end..]));
        at = end;
    }
    made + &text[at..]
}

fn first_of<'a>(spellings: &[&'a str], text: &str, from: usize) -> Option<(usize, &'a str)> {
    spellings
        .iter()
        .filter_map(|spelling| Some((from + text[from..].find(spelling)?, *spelling)))
        .min_by_key(|(start, _)| *start)
}

fn spelled(name: &str, found: &str, before: &str, after: &str) -> String {
    let capital = |text: &str| text.starts_with(|c: char| c.is_ascii_uppercase());
    let rust_name = before.ends_with('_') || before.ends_with("fn ") || after.starts_with('_');
    let rust_type = before.ends_with(['<', '{']) || capital(after);
    if capital(found) {
        if rust_type { pascal(name) } else { human(name) }
    } else if found.contains('_') || rust_name {
        name.replace('-', "_")
    } else {
        name.to_owned()
    }
}

fn human(name: &str) -> String {
    let spaced = name.replace('-', " ");
    let mut letters = spaced.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

struct Installed {
    folder: PathBuf,
    yours: bool,
}

fn installed_extensions(paths: &Paths) -> BTreeMap<String, Installed> {
    let mut found = BTreeMap::new();
    for (dir, yours) in [
        (paths.builtins.clone(), false),
        (paths.your_extensions(), true),
    ] {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let folder = entry.path();
            let Some(name) = folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
            else {
                continue;
            };
            if folder.join("mozaic.toml").is_file() {
                found.insert(name, Installed { folder, yours });
            }
        }
    }
    found
}

pub fn list() -> Result<ExitCode, String> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    for (name, Installed { folder, yours }) in installed_extensions(&paths) {
        let mine = if yours { " (yours)" } else { "" };
        println!("{name}{mine}: {}", package_doc(&folder));
        if let Some(wit) = wit_file(&folder) {
            println!("  {}", wit.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn new_guide(template: &str, more: &str) -> String {
    format!("{template}{BEFORE_YOU_BUILD}{more}")
}

pub fn more(paths: &Paths) -> String {
    let guide = paths.sdk.join("docs/extensions");
    format!(
        "\n## More\n\nMozaic's guide to extensions is {}, with a walkthrough beside it ({}). Read it before a change bigger than a few lines.\n",
        guide.join("README.md").display(),
        guide.join("walkthrough.md").display()
    )
}

fn wit_file(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder.join("wit"))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .find(|path| path.extension().is_some_and(|extension| extension == "wit"))
        .or_else(|| Some(folder.join(crate::panel::SOURCE)).filter(|path| path.is_file()))
}

fn package_doc(folder: &Path) -> String {
    let doc: Vec<String> = wit_file(folder)
        .and_then(|path| read(&path))
        .unwrap_or_default()
        .lines()
        .map_while(|line| line.strip_prefix("///").map(|doc| doc.trim().to_owned()))
        .collect();
    if doc.is_empty() {
        "it doesn't say what it does yet".to_owned()
    } else {
        doc.join(" ")
    }
}

pub fn fresh_folder(paths: &Paths, name: &str, instead: &str) -> Result<PathBuf, String> {
    let folder = paths.your_extensions().join(name);
    if std::fs::symlink_metadata(&folder).is_ok() {
        return Err(format!("{} already exists, so {instead}", folder.display()));
    }
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let folder = resolved(&folder)?;
    crate::build::mark_building(&folder)?;
    Ok(folder)
}

pub fn copy_tree(from: &Path, to: &Path, renamed: &dyn Fn(&str) -> String) -> Result<(), String> {
    let entries =
        std::fs::read_dir(from).map_err(|error| format!("{}: {error}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", from.display()))?;
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if LEFT_BEHIND.contains(&file_name.as_str()) {
            continue;
        }
        let (source, copy) = (entry.path(), to.join(renamed(&file_name)));
        if source.is_dir() {
            std::fs::create_dir_all(&copy)
                .map_err(|error| format!("{}: {error}", copy.display()))?;
            copy_tree(&source, &copy, renamed)?;
            continue;
        }
        let bytes =
            std::fs::read(&source).map_err(|error| format!("{}: {error}", source.display()))?;
        let contents = match String::from_utf8(bytes) {
            Ok(text) => renamed(&text).into_bytes(),
            Err(binary) => binary.into_bytes(),
        };
        std::fs::write(&copy, contents).map_err(|error| format!("{}: {error}", copy.display()))?;
    }
    Ok(())
}

pub fn ignore(folder: &Path) -> Result<(), String> {
    let made = if crate::panel::is_panel(folder) {
        "/wit/\n"
    } else {
        ""
    };
    write(
        &folder.join(".gitignore"),
        &format!("/{BUILDING}\n/folds.wasm\n/reactor.wasm\n{made}"),
    )
}

pub fn seed(folder: &Path, guide: &str, message: &str) -> Result<(), String> {
    ignore(folder)?;
    write(&folder.join(GUIDE), guide)?;
    write(&folder.join("CLAUDE.md"), &format!("@{GUIDE}\n"))?;
    git::run(folder, &["init", "--quiet"])?;
    write(
        &folder.join(".git/info/exclude"),
        &format!("/{GUIDE}\n/CLAUDE.md\n"),
    )?;
    git::run(folder, &["add", "--all"])?;
    git::run(
        folder,
        &[
            "-c",
            "user.name=Mozaic",
            "-c",
            "user.email=mozaic@localhost",
            "commit",
            "--quiet",
            "--message",
            message,
        ],
    )?;
    Ok(())
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rust_templates_guide_names_its_files_the_loop_and_the_agents_tools() {
        let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
        let mut checked = 0;
        for entry in std::fs::read_dir(templates).unwrap().flatten() {
            let folder = entry.path();
            if !folder.join("Cargo.toml").is_file() {
                continue;
            }
            let guide = read(&folder.join(GUIDE)).unwrap();
            for named in [
                "Cargo.toml",
                "src/lib.rs",
                "cargo test",
                "devtools_yours",
                "devtools_run_tests",
            ] {
                assert!(guide.contains(named), "{} lacks {named}", folder.display());
            }
            checked += 1;
        }
        assert!(checked >= 6);
    }

    #[test]
    fn ext_new_says_only_building_when_the_cache_is_warm() {
        assert_eq!(building_line("pr-watch", true), "building pr-watch");
    }

    #[test]
    fn ext_new_says_the_first_build_takes_minutes_when_the_cache_is_cold() {
        assert_eq!(
            building_line("pr-watch", false),
            "building pr-watch; the first build takes a few minutes, later ones seconds"
        );
    }

    #[test]
    fn a_new_folder_under_a_linked_config_is_named_by_its_real_path() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        std::os::unix::fs::symlink(&real, &paths.config).unwrap();
        let folder = fresh_folder(&paths, "notes", "pick another name").unwrap();
        assert_eq!(
            folder,
            real.canonicalize().unwrap().join("extensions/notes")
        );
        assert!(folder.join(BUILDING).is_file());
    }

    #[test]
    fn a_folder_reached_through_a_link_builds_by_its_resolved_path() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(resolved(&link).unwrap(), real.canonicalize().unwrap());
        assert!(resolved(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn a_new_extensions_guide_sends_its_agent_to_mozaic_guide_in_place_of_a_list() {
        let guide = new_guide("# Your new extension: Pr watch\n", "\n## More\n");
        assert!(guide.starts_with("# Your new extension: Pr watch\n\n## Before you build\n"));
        assert!(guide.contains("Run `mozaic guide` first."));
        assert!(guide.contains("`mozaic guide <name>` says what one records"));
        assert!(guide.ends_with("\n## More\n"));
        assert!(!guide.contains("Already installed"));
    }

    fn templates() -> Vec<(PathBuf, String)> {
        let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
        let found: Vec<(PathBuf, String)> = std::fs::read_dir(templates)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter_map(|folder| example_of(&folder).map(|example| (folder, example)))
            .collect();
        assert!(found.len() >= 9);
        found
    }

    fn files(folder: &Path) -> Vec<(PathBuf, String)> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(files(&path));
            } else if let Some(text) = read(&path) {
                found.push((path, text));
            }
        }
        found
    }

    fn outside_strings(rust: &str) -> String {
        rust.replace("\\\"", "").split('"').step_by(2).collect()
    }

    #[test]
    fn every_templates_code_spells_a_name_with_dashes_as_rust_does() {
        for (folder, example) in templates() {
            for name in [
                "port-names".to_owned(),
                "open-port-names".to_owned(),
                format!("{example}-list"),
            ] {
                let dir = tempfile::tempdir().unwrap();
                copy_tree(&folder, dir.path(), &|text: &str| {
                    renamed(text, &example, &name)
                })
                .unwrap();
                let snake = name.replace('-', "_");
                for (path, text) in files(dir.path()) {
                    let at = path.display();
                    let kind = path.extension().unwrap_or_default();
                    if kind == "rs" {
                        let code = outside_strings(&text);
                        assert!(!code.contains(&name), "{at}: {code}");
                        assert!(!code.contains(&human(&name)), "{at}: {code}");
                        if path.ends_with("src/lib.rs") {
                            assert!(code.contains(&format!("mod me_{snake} {{")), "{at}: {code}");
                        }
                    } else if kind == "toml" || kind == "wit" {
                        assert!(!text.contains(&snake), "{at}: {text}");
                    }
                    if kind == "wit" {
                        assert!(
                            text.contains(&format!("package me:{name}@")),
                            "{at}: {text}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_template_takes_a_name_without_a_dash_as_it_is_in_every_spelling() {
        for (folder, example) in templates() {
            for (path, text) in files(&folder) {
                assert_eq!(
                    renamed(&text, &example, "scribe"),
                    text.replace(&example, "scribe")
                        .replace(&example.replace('-', "_"), "scribe")
                        .replace(&human(&example), "Scribe"),
                    "{}",
                    path.display()
                );
            }
        }
    }

    #[test]
    fn an_example_of_one_word_takes_a_name_with_dashes_by_what_is_around_it() {
        let text = "me:jot; mod me_jot; fn jot(event: Event<Jot>) -> JotReply; use me_jot::{Jot, Noted}; \"Jot\"; let jot_kept";
        assert_eq!(
            renamed(text, "jot", "port-names"),
            "me:port-names; mod me_port_names; fn port_names(event: Event<PortNames>) -> PortNamesReply; use me_port_names::{PortNames, Noted}; \"Port names\"; let port_names_kept"
        );
    }

    #[test]
    fn a_name_that_holds_the_example_is_put_in_once() {
        let text = "package me:jot; mod me_jot; title = \"Jot\"";
        assert_eq!(
            renamed(text, "jot", "jot-list"),
            "package me:jot-list; mod me_jot_list; title = \"Jot list\""
        );
        assert_eq!(
            renamed(text, "jot", "jots"),
            "package me:jots; mod me_jots; title = \"Jots\""
        );
        assert_eq!(
            renamed(text, "jot", "me"),
            "package me:me; mod me_me; title = \"Me\""
        );
    }

    #[test]
    fn a_template_is_renamed_in_every_spelling_its_example_uses() {
        let text = "package me:branch-notes; mod me_branch_notes; title = \"Branch notes\"";
        assert_eq!(
            renamed(text, "branch-notes", "pr-watch"),
            "package me:pr-watch; mod me_pr_watch; title = \"Pr watch\""
        );
        assert!(named("pr-watch2"));
        assert!(!named("PR"));
        assert!(!named("2watch"));
        assert!(!named("../git"));
    }
}
