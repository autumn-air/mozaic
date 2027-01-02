use std::path::{Path, PathBuf};

use mozaicd::Paths;

use super::notices::Notice;
use super::records;
use crate::bump::wit_dirs;
use crate::clashes::package_of;
use crate::engines;
use crate::pins::{self, Unconfirmed};
use mozaic_catalog::{Extension, Source};
use mozaic_window::OfferedTool;
use mozaicd::installed;

fn packages() -> Vec<PathBuf> {
    Paths::from_env()
        .ok()
        .and_then(|paths| wit_dirs(&paths).ok())
        .unwrap_or_default()
}

fn held_now(installed: &[Extension]) -> Vec<(&Extension, Unconfirmed)> {
    let packages = packages();
    let packages: Vec<&Path> = packages.iter().map(PathBuf::as_path).collect();
    held_in(installed, &packages)
}

fn held_in<'a>(
    installed: &'a [Extension],
    packages: &[&Path],
) -> Vec<(&'a Extension, Unconfirmed)> {
    installed
        .iter()
        .filter(|extension| extension.source != Source::Shipped)
        .filter_map(|extension| {
            pins::unconfirmed(Path::new(&extension.folder), packages).map(|held| (extension, held))
        })
        .collect()
}

fn kept(offered: Vec<OfferedTool>, held: &[(&Extension, Unconfirmed)]) -> Vec<OfferedTool> {
    offered
        .into_iter()
        .filter(|tool| {
            !held.iter().any(|(extension, held)| {
                tool.typ.split_once('/').is_some_and(|(_, function)| {
                    package_of(tool) == extension.pkg && held.holds(function)
                })
            })
        })
        .collect()
}

fn said(name: &str, held: &Unconfirmed) -> (String, String) {
    let only_engines = matches!(held, Unconfirmed::Tools(keys) if keys.iter().all(|key| pins::engine(key).is_some()));
    if only_engines {
        return (
            format!("{name}'s script engine isn't confirmed, so scripts can't run on it"),
            format!("Run mozaic ext tools {name} to see it and confirm it"),
        );
    }
    (
        format!("{name}'s tools changed, so your agent doesn't see them"),
        format!("Run mozaic ext tools {name} to see the change and confirm it"),
    )
}

fn said_of_gone(name: &str) -> (String, String) {
    (
        format!("{name}'s folder is gone, so your agent doesn't see its tools"),
        "It keeps running until Mozaic restarts".to_owned(),
    )
}

fn told(extension: &Extension, held: &Unconfirmed, packages: &[&Path]) -> Notice {
    let folder = Path::new(&extension.folder);
    let name = installed::named(folder, &extension.pkg);
    let (title, detail) = if folder.is_dir() {
        said(name, held)
    } else {
        said_of_gone(name)
    };
    Notice {
        key: format!("tools-changed/{name}"),
        title,
        detail,
        mark: pins::mark(folder, packages, held),
    }
}

fn offers_any(extension: &Extension) -> bool {
    !extension.tools.is_empty() || !engines::rows_in(Path::new(&extension.folder)).is_empty()
}

fn noticed(held: &[(&Extension, Unconfirmed)], packages: &[&Path]) -> Vec<Notice> {
    held.iter()
        .filter(|(extension, held)| *held != Unconfirmed::All || offers_any(extension))
        .map(|(extension, held)| told(extension, held, packages))
        .collect()
}

pub(super) fn held(
    offered: Vec<OfferedTool>,
    installed: &[Extension],
) -> (Vec<OfferedTool>, Vec<Notice>) {
    let packages = packages();
    let packages: Vec<&Path> = packages.iter().map(PathBuf::as_path).collect();
    let held = held_in(installed, &packages);
    let notices = noticed(&held, &packages);
    (kept(offered, &held), notices)
}

pub(super) async fn only(offered: Vec<OfferedTool>) -> Vec<OfferedTool> {
    let Ok(installed) = records::installed().await else {
        return offered;
    };
    kept(offered, &held_now(&installed))
}

pub(super) async fn quietly(offered: Vec<OfferedTool>) -> anyhow::Result<Vec<OfferedTool>> {
    let installed = records::installed().await?;
    Ok(kept(offered, &held_now(&installed)))
}

#[cfg(test)]
#[path = "confirmed_tests.rs"]
mod tests;
