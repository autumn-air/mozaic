use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use mozaic_window::ToWindow;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::{Instant, interval_at, sleep};

use super::saved;
use crate::daemon::Daemon;

#[derive(Default)]
pub(super) struct Heard {
    list: Option<Vec<Value>>,
    listings: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Looked {
    Same,
    Changed,
    Overtaken,
}

impl Heard {
    pub(super) fn answered(&mut self, list: &[Value]) {
        self.list = Some(sorted(list));
        self.listings += 1;
    }

    fn listings(&self) -> Option<u64> {
        self.list.as_ref().map(|_| self.listings)
    }

    fn found(&mut self, since: u64, list: &[Value]) -> Looked {
        if since != self.listings {
            return Looked::Overtaken;
        }
        let list = Some(sorted(list));
        if list == self.list {
            return Looked::Same;
        }
        self.list = list;
        Looked::Changed
    }
}

fn sorted(list: &[Value]) -> Vec<Value> {
    let mut list = list.to_vec();
    list.sort_by_cached_key(|tool| tool["name"].as_str().unwrap_or_default().to_owned());
    list
}

fn locked(heard: &Mutex<Heard>) -> std::sync::MutexGuard<'_, Heard> {
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) async fn announce<F, Now>(
    heard: Arc<Mutex<Heard>>,
    mut looks: mpsc::Receiver<()>,
    mut gather: F,
    replies: mpsc::UnboundedSender<Value>,
) where
    F: FnMut() -> Now,
    Now: Future<Output = Option<Vec<Value>>>,
{
    while looks.recv().await.is_some() {
        loop {
            let Some(since) = locked(&heard).listings() else {
                break;
            };
            let Some(list) = gather().await else {
                break;
            };
            let looked = locked(&heard).found(since, &list);
            if looked == Looked::Overtaken {
                continue;
            }
            if looked == Looked::Changed {
                drop(replies.send(json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/tools/list_changed",
                })));
            }
            break;
        }
    }
}

pub(super) async fn follow(
    socket: PathBuf,
    every: Duration,
    retry: Duration,
    look: mpsc::Sender<()>,
) {
    while !look.is_closed() {
        if let Ok(daemon) = Daemon::connect(&socket).await {
            while_connected(daemon, every, &look).await;
        }
        sleep(retry).await;
    }
}

async fn while_connected(mut daemon: Daemon, every: Duration, look: &mpsc::Sender<()>) {
    look.try_send(()).ok();
    let watched = daemon.watch(saved::KEPT_ON, saved::KEPT).await.ok();
    let mut ticks = interval_at(Instant::now() + every, every);
    loop {
        let reloaded = daemon.until(|message| {
            let saved = matches!(&message, ToWindow::Answer(answer) if Some(answer.id) == watched);
            (saved || matches!(message, ToWindow::ExtensionsChanged)).then_some(Ok(()))
        });
        tokio::select! {
            told = reloaded => if told.is_err() {
                return;
            },
            _ = ticks.tick() => {}
        }
        look.try_send(()).ok();
    }
}

#[cfg(test)]
#[path = "listing_tests.rs"]
mod tests;
