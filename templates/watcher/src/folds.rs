use mozaic_ui::{Block, EmptyState, Row, Tone};
use mozaic_wit_json::{Event, U64};
use serde::{Deserialize, Serialize};

use crate::me_file_watch::{
    Changed, Fold, PanelNameReply, Upcasters, ViewReply, WatchedReply, Watching,
};

const TITLE: &str = "File watch";
const KEPT: usize = 20;

#[derive(Default, Serialize, Deserialize)]
pub struct Changes {
    path: Option<String>,
    latest: Vec<(u64, Option<u32>)>,
}

fn change(at: u64, lines: Option<u32>) -> Block {
    let (label, detail, tone) = match lines {
        Some(1) => ("Changed", Some("1 line".to_owned()), Tone::Info),
        Some(lines) => ("Changed", Some(format!("{lines} lines")), Tone::Info),
        None => ("Can't be read", None, Tone::Warn),
    };
    Block::Row(Row {
        label: label.to_owned(),
        detail,
        tone: Some(tone),
        at: Some(U64(at)),
        ..Default::default()
    })
}

impl Fold for Changes {
    fn watching(&mut self, event: Event<Watching>) -> Result<(), String> {
        let path = Some(event.payload.path);
        if self.path != path {
            self.path = path;
            self.latest.clear();
        }
        Ok(())
    }

    fn changed(&mut self, event: Event<Changed>) -> Result<(), String> {
        self.latest.insert(0, (event.ts, event.payload.lines));
        self.latest.truncate(KEPT);
        Ok(())
    }

    fn view(&self) -> ViewReply {
        let Some(path) = &self.path else {
            return vec![Block::Text {
                value: "No file yet.".to_owned(),
            }];
        };
        let mut blocks = vec![Block::Heading {
            value: path.clone(),
        }];
        if self.latest.is_empty() {
            blocks.push(Block::Empty(EmptyState {
                title: "No changes yet".to_owned(),
                detail: Some("Save the file and the change shows here.".to_owned()),
                ..Default::default()
            }));
        }
        blocks.extend(self.latest.iter().map(|&(at, lines)| change(at, lines)));
        blocks
    }

    fn panel_name(&self) -> PanelNameReply {
        self.path
            .as_deref()
            .map_or(TITLE, |path| path.rsplit('/').next().unwrap_or(path))
            .to_owned()
    }

    fn watched(&self) -> WatchedReply {
        self.path.clone()
    }
}

impl Upcasters for Changes {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_panel_lists_its_files_changes_newest_first_and_starts_over_for_another_file() {
        let mut folded = mozaic_fold::folded!(Changes, crate::me_file_watch);
        assert_eq!(folded.ask("watched", json!({})), serde_json::Value::Null);
        folded.fold("watching", json!({"path": "/notes/plan.md"}));
        assert_eq!(folded.ask("panel-name", json!({})), "plan.md");
        assert_eq!(folded.ask("view", json!({}))[1]["title"], "No changes yet");
        folded.fold("changed", json!({"path": "/notes/plan.md", "lines": 2}));
        folded.fold("changed", json!({"path": "/notes/plan.md"}));
        let view = folded.ask("view", json!({}));
        assert_eq!(view[1]["label"], "Can't be read");
        assert_eq!(view[2]["detail"], "2 lines");
        mozaic_test::reads_well(&view);
        folded.fold("watching", json!({"path": "/notes/other.md"}));
        assert_eq!(folded.ask("view", json!({}))[1]["title"], "No changes yet");
    }
}
