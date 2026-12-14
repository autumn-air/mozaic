use std::path::{Path, PathBuf};

use mozaicd::{Paths, trashed};
use toml_edit::{DocumentMut, Item};

use crate::bump::{package_of, package_wit, read};

const TABLES: [&str; 2] = ["extensions", "folds"];

pub struct Plan {
    pub package: String,
    folders: Vec<PathBuf>,
    settings: Option<Edit>,
}

struct Edit {
    path: PathBuf,
    before: String,
    after: String,
}

pub fn plan(paths: &Paths, folder: &Path) -> Result<Plan, String> {
    let package = package_of(&read(&package_wit(folder)?)?)
        .ok_or_else(|| {
            format!(
                "{} has no versioned package line in its WIT",
                folder.display()
            )
        })?
        .name;
    let folders = [
        paths.extension_data(&package),
        paths.extension_cache(&package),
        paths.your_presets(&package),
    ]
    .into_iter()
    .filter(|path| path.exists())
    .collect();
    let settings = settings_edit(&paths.settings(), &package)?;
    Ok(Plan {
        package,
        folders,
        settings,
    })
}

fn settings_edit(path: &Path, package: &str) -> Result<Option<Edit>, String> {
    let Ok(before) = std::fs::read_to_string(path) else {
        return Ok(None);
    };
    let Some(after) =
        without_tables(&before, package).map_err(|error| format!("{}: {error}", path.display()))?
    else {
        return Ok(None);
    };
    Ok(Some(Edit {
        path: path.to_owned(),
        before,
        after,
    }))
}

fn without_tables(text: &str, package: &str) -> Result<Option<String>, String> {
    let mut document: DocumentMut = text.parse().map_err(|error| format!("{error}"))?;
    let mut changed = false;
    for name in TABLES {
        if let Some(table) = document.get_mut(name).and_then(Item::as_table_like_mut) {
            changed |= table.remove(package).is_some();
        }
    }
    Ok(changed.then(|| document.to_string()))
}

impl Plan {
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .folders
            .iter()
            .map(|path| format!("  move to the Trash: {}", path.display()))
            .collect();
        if let Some(edit) = &self.settings {
            lines.push(format!(
                "  remove its settings (\"{}\") from {} (a copy goes to the Trash)",
                self.package,
                edit.path.display()
            ));
        }
        lines
    }

    pub fn apply(&self, paths: &Paths) -> Result<Vec<String>, String> {
        let mut done = Vec::new();
        for folder in &self.folders {
            let name = folder
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let into = trashed(paths, folder, &name)?;
            done.push(format!("{} is in the Trash as {into}", folder.display()));
        }
        if let Some(edit) = &self.settings {
            let copy = edit.path.with_extension("toml.before-forget");
            std::fs::write(&copy, &edit.before)
                .map_err(|error| format!("{}: {error}", copy.display()))?;
            let into = trashed(paths, &copy, "settings.toml")?;
            std::fs::write(&edit.path, &edit.after)
                .map_err(|error| format!("{}: {error}", edit.path.display()))?;
            done.push(format!(
                "its settings are out of {}, and the old file is in the Trash as {into}",
                edit.path.display()
            ));
        }
        Ok(done)
    }
}

pub const HISTORY_STAYS: &str = "Its history stays in the event log, and its content stays in the content store; see docs/your-data.md.";
