use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::SystemTime;

use mozaic_reactor::{Restarted, Watch};
use mozaic_wit_json::{Answer, Event};
use mozaic_workspace::Workspaces;

use crate::me_file_watch::{
    Changed, PACKAGE, Reactor, WatchFile, WatchFileReply, Watched, Watching,
};

struct WatchedFile {
    path: String,
    seen: Option<SystemTime>,
    watch: Watch,
}

type Files = Rc<RefCell<HashMap<String, WatchedFile>>>;

#[derive(Default)]
pub struct Watcher {
    files: Files,
}

fn modified(path: &str) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|file| file.modified())
        .ok()
}

fn lines(path: &str) -> Option<u32> {
    let text = std::fs::read(path).ok()?;
    u32::try_from(String::from_utf8_lossy(&text).lines().count()).ok()
}

fn notice(path: &str, lines: Option<u32>) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match lines {
        Some(_) => format!("{name} changed"),
        None => format!("{name} can't be read"),
    }
}

fn next_change(files: &Files, stream: &str) -> Option<Changed> {
    let mut files = files.borrow_mut();
    let file = files.get_mut(stream)?;
    let now = modified(&file.path);
    if now == file.seen {
        return None;
    }
    file.seen = now;
    Some(Changed {
        lines: lines(&file.path),
        path: file.path.clone(),
    })
}

async fn following(files: Files, stream: String, watch: Watch) {
    while watch.changed().await {
        let Some(changed) = next_change(&files, &stream) else {
            continue;
        };
        if let Err(reason) = mozaic_reactor::emit(&stream, &changed, None) {
            eprintln!("couldn't record a change to {}: {reason}", changed.path);
        }
        mozaic_reactor::notify(&notice(&changed.path, changed.lines), &changed.path, false);
    }
}

impl Watcher {
    fn follow(&self, stream: &str, path: &str) {
        let watch = Watch::start(path);
        let file = WatchedFile {
            path: path.to_owned(),
            seen: modified(path),
            watch,
        };
        if let Some(before) = self.files.borrow_mut().insert(stream.to_owned(), file) {
            before.watch.stop();
        }
        mozaic_reactor::spawn(following(Rc::clone(&self.files), stream.to_owned(), watch));
    }
}

impl Restarted for Watcher {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        let workspaces = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {})?;
        for panel in workspaces.iter().flat_map(|workspace| &workspace.panels) {
            if panel.kind == PACKAGE
                && let Some(path) = mozaic_reactor::query(&panel.panel, &Watched {})?
            {
                self.follow(&panel.panel, &path);
            }
        }
        Ok(())
    }
}

impl Reactor for Watcher {
    fn watch_file(&mut self, event: Event<WatchFile>) -> Result<Answer<WatchFileReply>, String> {
        let path = event.payload.path;
        if let Err(error) = std::fs::metadata(&path) {
            let value = format!("couldn't watch {path}: {error}");
            return Ok(Answer::Now(WatchFileReply::Err { value }));
        }
        let watching = Watching { path: path.clone() };
        mozaic_reactor::emit(&event.stream, &watching, Some(&event.id))?;
        self.follow(&event.stream, &path);
        Ok(Answer::Now(WatchFileReply::Ok { value: () }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_names_the_file_and_says_whether_it_can_still_be_read() {
        assert_eq!(notice("/notes/plan.md", Some(3)), "plan.md changed");
        assert_eq!(notice("/notes/plan.md", None), "plan.md can't be read");
    }
}
