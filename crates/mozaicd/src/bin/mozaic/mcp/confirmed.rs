use std::path::{Path, PathBuf};

use mozaicd::Paths;

use mozaic_catalog::{Extension, Source};
use mozaic_window::OfferedTool;
use mozaicd::short_name;
use serde_json::json;

use super::records;
use crate::bump::wit_dirs;
use crate::daemon::{Daemon, POOL, socket};
use crate::pins::{self, Unconfirmed};

fn packages() -> Vec<PathBuf> {
    Paths::from_env()
        .ok()
        .and_then(|paths| wit_dirs(&paths).ok())
        .unwrap_or_default()
}

fn held_in(installed: &[Extension]) -> Vec<(&Extension, Unconfirmed)> {
    let packages = packages();
    let packages: Vec<&Path> = packages.iter().map(PathBuf::as_path).collect();
    installed
        .iter()
        .filter(|extension| extension.source != Source::Shipped)
        .filter_map(|extension| {
            pins::unconfirmed(Path::new(&extension.folder), &packages).map(|held| (extension, held))
        })
        .collect()
}

fn kept(offered: Vec<OfferedTool>, held: &[(&Extension, Unconfirmed)]) -> Vec<OfferedTool> {
    offered
        .into_iter()
        .filter(|tool| {
            !held.iter().any(|(extension, held)| {
                tool.typ
                    .split_once('/')
                    .is_some_and(|(pkg, function)| pkg == extension.pkg && held.holds(function))
            })
        })
        .collect()
}

fn said(name: &str, held: &Unconfirmed) -> (String, String) {
    let engines = matches!(held, Unconfirmed::Tools(keys) if keys.iter().all(|key| pins::engine(key).is_some()));
    if engines {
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

async fn told(extension: &Extension, held: &Unconfirmed) -> anyhow::Result<()> {
    let name = short_name(&extension.pkg);
    let (title, detail) = said(name, held);
    let raise = json!({
        "key": format!("tools-changed/{name}"),
        "severity": "warn",
        "title": title,
        "detail": detail,
        "panel": null,
        "workspace": null,
        "actions": [],
    });
    let mut daemon = Daemon::connect(&socket()?).await?;
    daemon
        .request(POOL, "mozaic:attention/raise", &raise)
        .await
        .map(drop)
}

pub(super) async fn only(offered: Vec<OfferedTool>) -> Vec<OfferedTool> {
    let Ok(installed) = records::installed().await else {
        return offered;
    };
    let held = held_in(&installed);
    for (extension, held) in &held {
        drop(told(extension, held).await);
    }
    kept(offered, &held)
}

pub(super) async fn quietly(offered: Vec<OfferedTool>) -> anyhow::Result<Vec<OfferedTool>> {
    let installed = records::installed().await?;
    Ok(kept(offered, &held_in(&installed)))
}
