use std::path::{Path, PathBuf};

use anyhow::Context;

use crate::Paths;
use crate::extensions;
use crate::paths::folder_of;
use crate::settings::{self, Manifest};

const SHIPPED: &str = "mozaic:";
const FORMERLY_SHIPPED: &str = "dev.mozaic.";
const PACKAGE: &str = "package ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renamed {
    pub former: String,
    pub package: String,
}

fn package_in(root: &Path) -> Option<String> {
    let file = extensions::package_file(&root.join("wit")).ok()?;
    let text = std::fs::read_to_string(file).ok()?;
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(PACKAGE))?;
    let named = line.strip_prefix(PACKAGE)?.trim_end_matches(';').trim();
    Some(named.split('@').next().unwrap_or(named).to_owned())
}

pub fn former_name(declared: Option<&str>, package: &str) -> Option<String> {
    let former = match declared {
        Some(id) => id.to_owned(),
        None => format!("{FORMERLY_SHIPPED}{}", package.strip_prefix(SHIPPED)?),
    };
    (former != package).then_some(former)
}

fn renames(roots: &[PathBuf]) -> Vec<Renamed> {
    let mut found: Vec<Renamed> = Vec::new();
    for root in roots {
        let Some(package) = package_in(root) else {
            continue;
        };
        let declared = Manifest::load(&root.join("mozaic.toml"))
            .ok()
            .and_then(|manifest| manifest.id);
        let Some(former) = former_name(declared.as_deref(), &package) else {
            continue;
        };
        if !found.iter().any(|each| each.former == former) {
            found.push(Renamed { former, package });
        }
    }
    found
}

fn unused(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    let mut candidate = PathBuf::from(backup);
    let mut count = 1;
    while candidate.exists() {
        let mut numbered = path.as_os_str().to_owned();
        numbered.push(format!(".bak.{count}"));
        candidate = PathBuf::from(numbered);
        count += 1;
    }
    candidate
}

fn renamed_settings(paths: &Paths, renames: &[Renamed]) -> anyhow::Result<Option<String>> {
    let path = paths.settings();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let pairs: Vec<(String, String)> = renames
        .iter()
        .map(|renamed| (renamed.former.clone(), renamed.package.clone()))
        .collect();
    let Some(edited) = settings::renamed_tables(&text, &pairs)? else {
        return Ok(None);
    };
    let backup = unused(&path);
    std::fs::write(&backup, &text).with_context(|| format!("writing {}", backup.display()))?;
    settings::write(&path, &edited)?;
    Ok(Some(format!(
        "named your settings by package in {}, keeping the old file as {}",
        path.display(),
        backup.display()
    )))
}

fn moved_folders(paths: &Paths, renames: &[Renamed]) -> Vec<String> {
    let parents = [
        paths.presets(),
        paths.data.join("extensions"),
        paths.cache.join("extensions"),
    ];
    let mut notes = Vec::new();
    for renamed in renames {
        for parent in &parents {
            let (old, new) = (
                parent.join(&renamed.former),
                parent.join(folder_of(&renamed.package)),
            );
            if !old.is_dir() || new.exists() {
                continue;
            }
            match std::fs::rename(&old, &new) {
                Ok(()) => notes.push(format!("moved {} to {}", old.display(), new.display())),
                Err(error) => notes.push(format!("couldn't move {}: {error}", old.display())),
            }
        }
    }
    notes
}

pub fn migrate(paths: &Paths) -> anyhow::Result<Vec<String>> {
    let mut roots = Vec::new();
    for dir in [&paths.builtins, &paths.your_extensions()] {
        roots.extend(extensions::roots(dir).unwrap_or_default());
    }
    let renames = renames(&roots);
    if renames.is_empty() {
        return Ok(Vec::new());
    }
    let mut notes: Vec<String> = renamed_settings(paths, &renames)?.into_iter().collect();
    notes.extend(moved_folders(paths, &renames));
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shipped_extension_was_named_dev_mozaic_and_yours_by_the_id_it_declared() {
        assert_eq!(
            former_name(None, "mozaic:git"),
            Some("dev.mozaic.git".to_owned())
        );
        assert_eq!(
            former_name(Some("me.notes"), "me:notes"),
            Some("me.notes".to_owned())
        );
        assert_eq!(former_name(None, "me:notes"), None);
        assert_eq!(former_name(Some("mozaic:git"), "mozaic:git"), None);
    }

    #[test]
    fn settings_and_folders_take_the_package_name_once_with_the_old_file_kept() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        let git = dir.path().join("git");
        std::fs::create_dir_all(git.join("wit")).unwrap();
        std::fs::write(git.join("mozaic.toml"), "").unwrap();
        std::fs::write(
            git.join("wit/git.wit"),
            "/// Follows repos.\npackage mozaic:git@0.1.0;\n",
        )
        .unwrap();
        let renames = renames(std::slice::from_ref(&git));
        assert_eq!(
            renames,
            [Renamed {
                former: "dev.mozaic.git".into(),
                package: "mozaic:git".into(),
            }]
        );
        let text = "# mine\n[extensions.\"dev.mozaic.git\"]\nshow = true\n\n[folds.\"dev.mozaic.git\"]\nmemory = \"1GB\"\n";
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(paths.settings(), text).unwrap();
        std::fs::create_dir_all(paths.presets().join("dev.mozaic.git")).unwrap();
        std::fs::write(paths.presets().join("dev.mozaic.git/mine.toml"), "").unwrap();
        let note = renamed_settings(&paths, &renames).unwrap().unwrap();
        assert!(note.contains("keeping the old file"), "{note}");
        assert_eq!(
            std::fs::read_to_string(paths.settings()).unwrap(),
            "# mine\n[extensions.\"mozaic:git\"]\nshow = true\n\n[folds.\"mozaic:git\"]\nmemory = \"1GB\"\n"
        );
        let mut kept = paths.settings().into_os_string();
        kept.push(".bak");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), text);
        assert!(renamed_settings(&paths, &renames).unwrap().is_none());
        let moved = moved_folders(&paths, &renames);
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert!(paths.presets().join("mozaic-git/mine.toml").is_file());
        assert!(moved_folders(&paths, &renames).is_empty());
    }
}
