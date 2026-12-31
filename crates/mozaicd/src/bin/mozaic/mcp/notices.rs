use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use serde_json::json;

use super::{confirmed, records, saved, theirs};
use crate::clashes::{Clash, clashes};
use crate::daemon::{Daemon, POOL, socket};

const RAISED: &str = "mcp-notices.json";
const TURN: &str = "mcp-notices.lock";
const TAKE_WITHIN: Duration = Duration::from_secs(10);
const TRY_EVERY: Duration = Duration::from_millis(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Notice {
    pub key: String,
    pub title: String,
    pub detail: String,
    pub mark: String,
}

impl Notice {
    pub(super) fn shadowed(saved: &saved::Saved) -> Self {
        let name = &saved.name;
        let detail = format!(
            "A tool is called {name} now, so your agent gets that one. Offer the saved script under another name, or remove it in Extensions"
        );
        Self {
            key: format!("saved-script-clash/{name}"),
            title: format!("The saved script {name} can't run"),
            mark: detail.clone(),
            detail,
        }
    }

    pub(super) fn clash(clash: &Clash) -> Self {
        let Clash {
            answers, hidden, ..
        } = clash;
        let detail = clash.detail();
        Self {
            key: format!("tool-clash/{answers}/{hidden}"),
            title: format!("{answers} and {hidden} have tools with the same names"),
            mark: detail.clone(),
            detail,
        }
    }
}

pub(super) type Raised = BTreeMap<String, String>;

pub(super) trait Inbox {
    async fn raise(&mut self, notice: &Notice) -> anyhow::Result<()>;
    async fn clear(&mut self, key: &str) -> anyhow::Result<()>;
}

impl Inbox for Daemon {
    async fn raise(&mut self, notice: &Notice) -> anyhow::Result<()> {
        let raise = json!({
            "key": notice.key,
            "severity": "warn",
            "title": notice.title,
            "detail": notice.detail,
            "panel": null,
            "workspace": null,
            "actions": [],
        });
        self.request(POOL, "mozaic:attention/raise", &raise)
            .await
            .map(drop)
    }

    async fn clear(&mut self, key: &str) -> anyhow::Result<()> {
        self.request(POOL, "mozaic:attention/clear", &json!({"key": key}))
            .await
            .map(drop)
    }
}

pub(super) async fn settle(raised: &mut Raised, now: &[Notice], inbox: &mut impl Inbox) {
    let gone: Vec<String> = raised
        .keys()
        .filter(|key| !now.iter().any(|notice| notice.key == **key))
        .cloned()
        .collect();
    for key in gone {
        if inbox.clear(&key).await.is_ok() {
            raised.remove(&key);
        }
    }
    for notice in now {
        if raised.get(&notice.key) != Some(&notice.mark) && inbox.raise(notice).await.is_ok() {
            raised.insert(notice.key.clone(), notice.mark.clone());
        }
    }
}

pub(super) fn read(folder: &Path) -> Raised {
    std::fs::read(folder.join(RAISED))
        .ok()
        .and_then(|kept| serde_json::from_slice(&kept).ok())
        .unwrap_or_default()
}

pub(super) fn keep(folder: &Path, raised: &Raised) -> anyhow::Result<()> {
    let written = folder.join(format!("{RAISED}.tmp"));
    std::fs::write(&written, serde_json::to_vec(raised)?)?;
    std::fs::rename(&written, folder.join(RAISED))?;
    Ok(())
}

pub(super) async fn turn(folder: &Path) -> Option<File> {
    let file = File::options()
        .create(true)
        .append(true)
        .open(folder.join(TURN))
        .ok()?;
    loop {
        match file.try_lock() {
            Ok(()) => return Some(file),
            Err(TryLockError::WouldBlock) => tokio::time::sleep(TRY_EVERY).await,
            Err(TryLockError::Error(_)) => return Some(file),
        }
    }
}

async fn wanted(daemon: &mut Daemon) -> anyhow::Result<Vec<Notice>> {
    let installed = records::installed().await?;
    let offered = daemon.tools().await?;
    let scripts = saved::kept_by(daemon).await.unwrap_or_default();
    let shadowed = saved::clashing(&scripts, &offered);
    let (kept, mut notices) = confirmed::held(offered.clone(), &installed);
    notices.extend(shadowed.into_iter().map(Notice::shadowed));
    notices.extend(
        clashes(&theirs(kept, super::Part::All))
            .iter()
            .map(Notice::clash),
    );
    Ok(notices)
}

async fn reconciled() -> anyhow::Result<()> {
    let socket = socket()?;
    let folder = socket.parent().context("the socket has no folder")?;
    let _turn = turn(folder).await;
    let mut daemon = Daemon::connect(&socket).await?;
    let now = wanted(&mut daemon).await?;
    let mut raised = read(folder);
    settle(&mut raised, &now, &mut daemon).await;
    keep(folder, &raised)
}

pub(super) async fn reconcile() {
    drop(tokio::time::timeout(TAKE_WITHIN, reconciled()).await);
}

#[cfg(test)]
#[path = "notices_tests.rs"]
mod tests;
