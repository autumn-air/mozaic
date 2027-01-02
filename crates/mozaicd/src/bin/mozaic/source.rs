use std::path::{Path, PathBuf};

use crate::{git, panel};

const SKIPPED: [&str; 3] = [".git", "target", "node_modules"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub sha: String,
    pub subject: String,
    pub requested: Option<String>,
    pub build_scripts: Vec<String>,
    pub proc_macros: Vec<String>,
    pub direct: usize,
    pub locked: Option<usize>,
    pub compiles: bool,
}

pub fn compiles(folder: &Path) -> bool {
    folder.join("Cargo.toml").is_file() || panel::is_panel(folder)
}

fn manifests(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if path.is_dir() {
                if !SKIPPED.iter().any(|skipped| name == *skipped) {
                    pending.push(path);
                }
            } else if name == "Cargo.toml" {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn relative(folder: &Path, path: &Path) -> String {
    path.strip_prefix(folder)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn table_of(path: &Path) -> Option<toml::Table> {
    std::fs::read_to_string(path).ok()?.parse().ok()
}

fn direct_dependencies(manifest: &toml::Table) -> usize {
    ["dependencies", "build-dependencies"]
        .iter()
        .filter_map(|key| manifest.get(*key)?.as_table())
        .map(toml::Table::len)
        .sum()
}

fn declares_build_script(crate_folder: &Path, manifest: &toml::Table) -> bool {
    crate_folder.join("build.rs").is_file()
        || manifest
            .get("package")
            .and_then(|package| package.get("build"))
            .is_some_and(|build| build.as_str().is_some() || build.as_bool() == Some(true))
}

fn is_proc_macro(manifest: &toml::Table) -> bool {
    manifest
        .get("lib")
        .and_then(|lib| lib.get("proc-macro"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
}

fn locked_packages(folder: &Path) -> Option<usize> {
    let lock = table_of(&folder.join("Cargo.lock"))?;
    let packages = lock.get("package")?.as_array()?;
    Some(
        packages
            .iter()
            .filter(|package| package.get("source").is_some())
            .count(),
    )
}

pub fn inspect(folder: &Path, url: &str, requested: Option<&str>) -> Result<Source, String> {
    let mut source = Source {
        url: url.to_owned(),
        sha: git::run_outside_hooks(folder, &["rev-parse", "HEAD"])?,
        subject: git::run_outside_hooks(folder, &["log", "-1", "--format=%s"])?,
        requested: requested.map(str::to_owned),
        locked: locked_packages(folder),
        compiles: compiles(folder),
        ..Source::default()
    };
    for path in manifests(folder) {
        let Some(manifest) = table_of(&path) else {
            continue;
        };
        let crate_folder = path.parent().unwrap_or(folder);
        source.direct += direct_dependencies(&manifest);
        if declares_build_script(crate_folder, &manifest) {
            source.build_scripts.push(relative(folder, crate_folder));
        }
        if is_proc_macro(&manifest) {
            source.proc_macros.push(relative(folder, crate_folder));
        }
    }
    Ok(source)
}

fn crates_named(folders: &[String]) -> String {
    folders
        .iter()
        .map(|folder| {
            if folder.is_empty() {
                "its own crate".to_owned()
            } else {
                folder.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

pub fn shown(source: &Source) -> String {
    let pinned = source
        .requested
        .as_ref()
        .map_or_else(String::new, |rev| format!(" (you asked for {rev})"));
    let build = if source.build_scripts.is_empty() {
        "no build.rs of its own".to_owned()
    } else {
        format!("runs a build.rs: {}", crates_named(&source.build_scripts))
    };
    let macros = if source.proc_macros.is_empty() {
        "no proc-macro crate of its own".to_owned()
    } else {
        format!(
            "holds a proc-macro crate: {}",
            crates_named(&source.proc_macros)
        )
    };
    let dependencies = match source.locked {
        Some(locked) => format!(
            "{} direct, {locked} in all (Cargo.lock); each can run its own build.rs and proc macros",
            source.direct
        ),
        None => format!(
            "{} direct, and no Cargo.lock to say how many more; each can run its own build.rs and proc macros",
            source.direct
        ),
    };
    let heading = if source.compiles {
        "Building it runs code from this repository on your Mac"
    } else {
        "It has nothing to compile, so building it runs none of its code"
    };
    format!(
        "{heading}\n  repo     {}\n  commit   {}{pinned}\n  message  {}\n  {build}\n  {macros}\n  depends on {dependencies}\n",
        source.url, source.sha, source.subject
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        for args in [
            vec!["init", "--quiet"],
            vec!["add", "--all"],
            vec![
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@localhost",
                "commit",
                "--quiet",
                "--message",
                "First look",
            ],
        ] {
            git::run_outside_hooks(dir.path(), &args).unwrap();
        }
        dir
    }

    #[test]
    fn a_repo_with_a_build_script_and_a_macro_crate_says_so() {
        let dir = repo(&[
            (
                "Cargo.toml",
                "[package]\nname = \"x\"\n[dependencies]\nserde = \"1\"\n[build-dependencies]\ncc = \"1\"\n",
            ),
            ("build.rs", "fn main() {}"),
            (
                "macros/Cargo.toml",
                "[package]\nname = \"m\"\n[lib]\nproc-macro = true\n[dependencies]\nsyn = \"2\"\n",
            ),
            (
                "Cargo.lock",
                "[[package]]\nname = \"x\"\n[[package]]\nname = \"serde\"\nsource = \"registry+x\"\n[[package]]\nname = \"cc\"\nsource = \"registry+x\"\n",
            ),
        ]);
        let source = inspect(dir.path(), "/theirs", Some("v1")).unwrap();
        assert_eq!(source.sha.len(), 40);
        assert_eq!(source.subject, "First look");
        assert_eq!(source.build_scripts, ["".to_owned()]);
        assert_eq!(source.proc_macros, ["macros".to_owned()]);
        assert_eq!(source.direct, 3);
        assert_eq!(source.locked, Some(2));
        let said = shown(&source);
        assert!(said.contains("runs a build.rs: its own crate"), "{said}");
        assert!(said.contains("holds a proc-macro crate: macros"), "{said}");
        assert!(said.contains("3 direct, 2 in all"), "{said}");
        assert!(said.contains(&format!("commit   {} (you asked for v1)", source.sha)));
    }

    #[test]
    fn a_plain_repo_says_it_has_none() {
        let dir = repo(&[("mozaic.toml", "")]);
        let said = shown(&inspect(dir.path(), "/theirs", None).unwrap());
        assert!(said.contains("no build.rs of its own"), "{said}");
        assert!(said.contains("no proc-macro crate of its own"), "{said}");
        assert!(said.contains("0 direct, and no Cargo.lock"), "{said}");
    }

    #[test]
    fn only_a_repo_with_a_crate_or_a_panel_is_said_to_run_code_when_built() {
        let heading = |file: &str| {
            let dir = repo(&[("mozaic.toml", ""), (file, "")]);
            let said = shown(&inspect(dir.path(), "/theirs", None).unwrap());
            said.lines().next().unwrap().to_owned()
        };
        let runs = "Building it runs code from this repository on your Mac";
        assert_eq!(heading("Cargo.toml"), runs);
        assert_eq!(heading("src/panel.rs"), runs);
        assert_eq!(
            heading("ABOUT.md"),
            "It has nothing to compile, so building it runs none of its code"
        );
    }
}
