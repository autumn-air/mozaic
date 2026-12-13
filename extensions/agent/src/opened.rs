use std::collections::HashMap;

use mozaic_ui::{Block, OpenedPanels, Sent, Step, Tone};
use mozaic_wit_json::U64;
use serde::{Deserialize, Serialize};
use serde_json::json;

const KEPT: usize = 200;
const CLEAR: &str = "clear-opened";
const STYLE: &str = "opened-notice";
const STILL_GOING: [&str; 2] = ["pending", "in progress"];

#[derive(Clone, Serialize, Deserialize)]
struct Landed {
    panel: String,
    turn: u32,
    tool: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Opened {
    landed: Vec<Landed>,
    unseen: Vec<String>,
}

#[derive(Default)]
pub struct Notes {
    tools: HashMap<String, Vec<String>>,
    unseen: Vec<String>,
    anchor: Option<String>,
    here: bool,
    running: HashMap<String, u64>,
}

fn notice(panels: Vec<String>, floating: bool) -> Block {
    let payload = json!({ "panels": panels }).to_string();
    Block::Opened(OpenedPanels {
        panels,
        style: Some(STYLE.to_owned()),
        floating,
        seen: Sent {
            request: CLEAR.to_owned(),
            payload,
        },
    })
}

impl Opened {
    pub fn land(&mut self, panel: String, turn: u32, tool: Option<String>) {
        if !self.unseen.contains(&panel) {
            self.unseen.push(panel.clone());
        }
        self.landed.retain(|landed| landed.panel != panel);
        self.landed.push(Landed { panel, turn, tool });
        let extra = self.landed.len().saturating_sub(KEPT);
        self.landed.drain(..extra);
    }

    pub fn seen(&mut self) {
        self.unseen.clear();
    }

    pub fn looked_at(&mut self, panels: &[String]) {
        self.unseen.retain(|panel| !panels.contains(panel));
    }

    pub fn notes(&self, turn: u32) -> Notes {
        let mut notes = Notes::default();
        for landed in self.landed.iter().filter(|landed| landed.turn == turn) {
            if let Some(tool) = &landed.tool {
                notes
                    .tools
                    .entry(tool.clone())
                    .or_default()
                    .push(landed.panel.clone());
            }
        }
        let live: Vec<&Landed> = self
            .landed
            .iter()
            .filter(|landed| self.unseen.contains(&landed.panel))
            .collect();
        notes.here = live.iter().any(|landed| landed.turn == turn);
        notes.anchor = live
            .iter()
            .rev()
            .find(|landed| landed.turn == turn)
            .and_then(|landed| landed.tool.clone());
        notes.unseen = self.unseen.clone();
        notes
    }

    pub fn floating(&self) -> Option<Block> {
        (!self.unseen.is_empty()).then(|| notice(self.unseen.clone(), true))
    }
}

impl Notes {
    pub fn running<'a>(mut self, commands: impl Iterator<Item = (&'a str, u64)>) -> Notes {
        self.running = commands.map(|(id, at)| (id.to_owned(), at)).collect();
        self
    }

    pub fn mark(&self, steps: &mut [Step]) {
        for step in steps {
            step.opened = self.tools.get(&step.id).cloned();
            step.running_since = self
                .running
                .get(&step.id)
                .filter(|_| step.tone == Tone::Idle && STILL_GOING.contains(&step.chip.as_str()))
                .map(|at| U64(*at));
        }
    }

    pub fn anchored(&self, holds: impl Fn(&str) -> bool) -> Option<Block> {
        let anchor = self.anchor.as_deref()?;
        holds(anchor).then(|| notice(self.unseen.clone(), false))
    }

    pub fn trailing(&self) -> Option<Block> {
        (self.here && self.anchor.is_none()).then(|| notice(self.unseen.clone(), false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panels(block: Block) -> (Vec<String>, bool) {
        let Block::Opened(opened) = block else {
            panic!("expected an opened notice, got {block:?}")
        };
        (opened.panels, opened.floating)
    }

    #[test]
    fn a_panel_lands_on_the_tool_that_opened_it_and_its_notice_stays_until_seen() {
        let mut opened = Opened::default();
        opened.land("panel:a".to_owned(), 1, Some("web_show".to_owned()));
        opened.land("panel:b".to_owned(), 1, Some("web_show_2".to_owned()));
        let notes = opened.notes(1);
        assert_eq!(notes.tools["web_show"], vec!["panel:a"]);
        assert!(notes.anchored(|id| id == "other").is_none());
        let line = notes
            .anchored(|id| ["x", "web_show_2"].contains(&id))
            .map(panels);
        assert_eq!(
            line,
            Some((vec!["panel:a".to_owned(), "panel:b".to_owned()], false))
        );
        assert_eq!(
            opened.floating().map(panels).map(|(_, float)| float),
            Some(true)
        );
        opened.seen();
        assert!(opened.floating().is_none());
        assert!(opened.notes(1).anchored(|id| id == "web_show_2").is_none());
        assert_eq!(opened.notes(1).tools["web_show"], vec!["panel:a"]);
    }

    fn step(id: &str, tone: Tone, chip: &str) -> Step {
        Step {
            id: id.to_owned(),
            tone,
            chip: chip.to_owned(),
            title: id.to_owned(),
            explained: None,
            note: None,
            files: Vec::new(),
            diffs: Vec::new(),
            texts: Vec::new(),
            answers: Vec::new(),
            open: false,
            opened: None,
            running_since: None,
        }
    }

    #[test]
    fn a_step_running_a_command_says_when_it_began_and_one_waiting_or_done_does_not() {
        let notes = Opened::default()
            .notes(1)
            .running([("a", 5), ("b", 6), ("c", 7)].into_iter());
        let mut steps = [
            step("a", Tone::Idle, "pending"),
            step("b", Tone::Warn, "needs approval"),
            step("c", Tone::Ok, "✓"),
            step("d", Tone::Idle, "in progress"),
        ];
        notes.mark(&mut steps);
        let began: Vec<Option<u64>> = steps
            .iter()
            .map(|step| step.running_since.as_ref().map(|at| at.0))
            .collect();
        assert_eq!(began, [Some(5), None, None, None]);
    }

    #[test]
    fn a_notice_belongs_to_the_turn_that_opened_the_panel_and_one_with_no_tool_trails() {
        let mut opened = Opened::default();
        opened.land("panel:a".to_owned(), 2, None);
        assert!(opened.notes(1).trailing().is_none());
        assert!(opened.notes(2).trailing().is_some());
        assert!(opened.notes(2).anchored(|id| id == "web_show").is_none());
    }

    #[test]
    fn opening_a_panel_again_moves_it_and_the_history_is_capped() {
        let mut opened = Opened::default();
        for at in 0..(KEPT + 5) {
            opened.land(format!("panel:{at}"), 1, None);
        }
        assert_eq!(opened.landed.len(), KEPT);
        opened.land("panel:204".to_owned(), 1, None);
        assert_eq!(opened.landed.len(), KEPT);
        assert_eq!(opened.unseen.len(), KEPT + 5);
    }
}
