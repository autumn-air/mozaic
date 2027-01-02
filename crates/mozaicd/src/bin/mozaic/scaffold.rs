use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaicd::installed::{self, Download};
use mozaicd::{BUILDING, Paths};

use crate::bump::package_in;
use crate::doctor::Needs;
use crate::{doctor, git};

pub const GUIDE: &str = "AGENTS.md";
const CLAUDE: &str = "CLAUDE.md";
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
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let source = paths.sdk.join("templates").join(template);
    let example = example_of(&source).ok_or_else(|| {
        format!(
            "Mozaic has no template named {template} (looked in {})",
            source.display()
        )
    })?;
    if let Some(stopped) = doctor::refused(&paths, Needs::to_make(&source)) {
        return Ok(stopped);
    }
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
    text.replace(example, name)
        .replace(&example.replace('-', "_"), &name.replace('-', "_"))
        .replace(&human(example), &human(name))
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
    whose: String,
}

fn installed_extensions(paths: &Paths) -> Vec<(String, Installed)> {
    let mut found = BTreeMap::new();
    for (dir, whose) in [
        (paths.builtins.clone(), ""),
        (paths.your_extensions(), " (yours)"),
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
                let whose = whose.to_owned();
                found.insert(name, Installed { folder, whose });
            }
        }
    }
    let downloads = installed::downloads(paths).unwrap_or_default();
    let mut all: Vec<(String, Installed)> = found
        .into_iter()
        .chain(
            downloads
                .into_iter()
                .filter(|download| download.folder.join("mozaic.toml").is_file())
                .map(|download| {
                    let whose = downloaded(paths, &download);
                    let Download { folder, name } = download;
                    (name, Installed { folder, whose })
                }),
        )
        .collect();
    all.sort_by(|(one, _), (other, _)| one.cmp(other));
    all
}

fn downloaded(paths: &Paths, Download { folder, name }: &Download) -> String {
    let version = package_in(folder).map_or_else(String::new, |own| format!(", {}", own.version));
    let under = match installed::holding(&paths.your_extensions(), name) {
        Some(_) => "; your fork runs in its place",
        None => "",
    };
    format!(" (downloaded{version}{under})")
}

pub fn list() -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    for line in listed(&paths) {
        println!("{line}");
    }
    Ok(ExitCode::SUCCESS)
}

fn listed(paths: &Paths) -> Vec<String> {
    installed_extensions(paths)
        .into_iter()
        .flat_map(|(name, Installed { folder, whose })| {
            let said = format!("{name}{whose}: {}", package_doc(&folder));
            let wit = wit_file(&folder).map(|wit| format!("  {}", wit.display()));
            std::iter::once(said).chain(wit)
        })
        .collect()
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

pub fn built_files(folder: &Path) -> String {
    let made = if crate::panel::is_panel(folder) {
        "/wit/\n"
    } else {
        ""
    };
    format!("/{BUILDING}\n/folds.wasm\n/reactor.wasm\n{made}")
}

pub fn ignore(folder: &Path) -> Result<(), String> {
    write(&folder.join(".gitignore"), &built_files(folder))
}

pub fn guides(guide: &str) -> [(&'static str, String); 2] {
    [(GUIDE, guide.to_owned()), (CLAUDE, format!("@{GUIDE}\n"))]
}

pub fn seed(folder: &Path, guide: &str, message: &str) -> Result<(), String> {
    ignore(folder)?;
    for (file, text) in guides(guide) {
        write(&folder.join(file), &text)?;
    }
    git::run(folder, &["init", "--quiet"])?;
    write(
        &folder.join(".git/info/exclude"),
        &format!("/{GUIDE}\n/{CLAUDE}\n"),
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

pub fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads;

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
    fn a_download_is_listed_by_its_whole_name_beside_yours_and_the_shipped_ones() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        let headed = || -> Vec<String> {
            listed(&paths)
                .into_iter()
                .filter(|line| !line.starts_with(' '))
                .collect()
        };
        downloads::holding(&paths.builtins.join("git"), "mozaic:git", "0.1.0");
        downloads::holding(&paths.builtins.join("web"), "mozaic:web", "0.1.0");
        downloads::installed(&paths.data, "kim:git", "0.3.0");
        assert_eq!(
            headed(),
            [
                "git: Keeps a queue.",
                "kim:git (downloaded, 0.3.0): Keeps a queue.",
                "web: Keeps a queue.",
            ]
        );
        downloads::holding(
            &paths.your_extensions().join("kim-git"),
            "me:kim-git",
            "0.1.0",
        );
        downloads::holding(&paths.your_extensions().join("git"), "kim:git", "0.4.0");
        std::fs::create_dir_all(paths.installed().join("kim-half")).unwrap();
        assert_eq!(
            headed(),
            [
                "git (yours): Keeps a queue.",
                "kim-git (yours): Keeps a queue.",
                "kim:git (downloaded, 0.3.0; your fork runs in its place): Keeps a queue.",
                "web: Keeps a queue.",
            ]
        );
        assert!(listed(&paths).contains(&format!(
            "  {}",
            paths
                .installed()
                .join("kim-git/wit/extension.wit")
                .display()
        )));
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
