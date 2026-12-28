use serde::{Deserialize, Serialize};

use mozaic_ui::{
    Action, Badge, Banner, Block, EmptyState, Grouping, Item, ListEntry, Listing, Row,
    SectionHeading, Tone,
};

use crate::mozaic_devtools::{DeployFailed, DeployHeld, DeployLanded, MergedChange};

const DEPLOY_NOW: &str = "mozaic:devtools/deploy-now";
const CONFIRM: &str = "Install it now? Every Claude restarts and the helpers they started stop.";
const NOTHING: &str = "Nothing is waiting. A merge to main deploys itself.";
const UP_TO_DATE: &str = "Up to date";
const UP_TO_DATE_ICON: &str = "update";
const DECISION_COLOR: &str = "blue";

#[derive(Default, Serialize, Deserialize)]
pub struct Deploys {
    held: Option<DeployHeld>,
    landed: Option<DeployLanded>,
    fresh: bool,
    failed: Option<String>,
    asked: bool,
}

fn listed(names: &[String]) -> String {
    names.join(", ")
}

fn item(text: &str, tone: Tone, detail: String) -> Item {
    Item {
        text: text.to_owned(),
        detail: Some(detail),
        tone: Some(tone),
        menu: Vec::new(),
        more: None,
        popover: None,
        placing: None,
    }
}

fn section(title: &str, count: usize, folded: bool) -> Block {
    Block::Section(SectionHeading {
        rename: None,
        title: title.to_owned(),
        count: Some(count.to_string()),
        folds: folded.then_some(1),
        closed: folded.then_some(true),
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    })
}

fn listing(entries: Vec<ListEntry>) -> Block {
    Block::Listing(Listing {
        selectable: None,
        entries,
        grouping: Grouping::AsGiven,
        fold_in_front: false,
        empty: None,
        reorder: None,
        stacked: None,
        fold_groups: None,
    })
}

fn try_again() -> Action {
    Action {
        label: "Try again".to_owned(),
        request: DEPLOY_NOW.to_owned(),
        payload: "{}".to_owned(),
        strm: None,
        confirm: Some(CONFIRM.to_owned()),
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn deploy_now() -> Action {
    Action {
        label: "Deploy now".to_owned(),
        request: DEPLOY_NOW.to_owned(),
        payload: "{}".to_owned(),
        strm: None,
        confirm: Some(CONFIRM.to_owned()),
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn merged_entry(merged: &MergedChange) -> ListEntry {
    ListEntry {
        row: Row {
            tone: None,
            label: merged.title.clone(),
            detail: Some(merged.commit.clone()),
            panel: None,
            at: None,
        },
        badges: merged
            .decision
            .iter()
            .map(|decision| Badge {
                text: decision.clone(),
                tone: None,
                color: Some(DECISION_COLOR.to_owned()),
            })
            .collect(),
        ..Default::default()
    }
}

fn landed_entry(name: &str) -> ListEntry {
    ListEntry {
        row: Row {
            tone: Some(Tone::Ok),
            label: name.to_owned(),
            detail: None,
            panel: None,
            at: None,
        },
        ..Default::default()
    }
}

fn landed_rows(landed: &DeployLanded) -> Vec<Block> {
    let mut blocks = vec![
        section("Landed", landed.landed.len(), false),
        listing(
            landed
                .landed
                .iter()
                .map(|name| landed_entry(name))
                .collect(),
        ),
    ];
    if !landed.merged.is_empty() {
        blocks.push(section("Merged", landed.merged.len(), true));
        blocks.push(listing(landed.merged.iter().map(merged_entry).collect()));
    }
    blocks
}

impl Deploys {
    pub fn held(&mut self, held: DeployHeld) {
        self.held = Some(held);
        self.failed = None;
    }

    pub fn landed(&mut self, landed: DeployLanded) {
        self.held = None;
        self.failed = None;
        self.asked = false;
        if !landed.landed.is_empty() {
            self.landed = Some(landed);
            self.fresh = true;
        }
    }

    pub fn failed(&mut self, failed: DeployFailed) {
        self.held = None;
        self.asked = false;
        self.failed = Some(failed.problem);
    }

    pub fn dropped(&mut self) {
        self.held = None;
        self.asked = false;
    }

    pub fn asked(&mut self, asked: bool) {
        self.asked = asked;
    }

    pub fn seen(&mut self, commits: &[String]) {
        let landed: Vec<&String> = self
            .landed
            .iter()
            .flat_map(|landed| landed.merged.iter().map(|merged| &merged.commit))
            .collect();
        if landed.iter().copied().eq(commits.iter()) {
            self.fresh = false;
        }
    }

    pub fn wants_deploy_now(&self) -> bool {
        self.asked
    }

    pub fn status(&self) -> Option<Item> {
        if let Some(held) = &self.held {
            let detail = format!(
                "Mozaic update waiting: installs {} once no Claude is mid-work",
                listed(&held.held)
            );
            return Some(item("Update waiting", Tone::Warn, detail));
        }
        if let Some(problem) = &self.failed {
            let detail = format!("The last update failed: {problem}");
            return Some(item("Update failed", Tone::Bad, detail));
        }
        let landed = self.landed.as_ref().filter(|_| self.fresh)?;
        let detail = format!("Updated: {}", listed(&landed.landed));
        Some(item("Updated", Tone::Ok, detail))
    }

    pub fn blocks(&self) -> Vec<Block> {
        let mut blocks = Vec::new();
        if let Some(held) = &self.held {
            blocks.push(self.waiting(held));
        }
        if let Some(problem) = &self.failed {
            blocks.push(Block::Banner(Banner {
                details: None,
                tone: Tone::Bad,
                title: "The last update failed".to_owned(),
                detail: Some("Everything running is as it was.".to_owned()),
                output: Some(problem.clone()),
                primary: None,
                actions: vec![try_again()],
            }));
        }
        if let Some(landed) = &self.landed {
            blocks.extend(landed_rows(landed));
        }
        if blocks.is_empty() {
            blocks.push(Block::Empty(EmptyState {
                icon: Some(UP_TO_DATE_ICON.to_owned()),
                title: UP_TO_DATE.to_owned(),
                detail: Some(NOTHING.to_owned()),
                action: None,
            }));
        }
        blocks
    }

    fn waiting(&self, held: &DeployHeld) -> Block {
        let detail = if self.asked {
            "Deploy now was asked for: it installs at the next check.".to_owned()
        } else {
            format!(
                "Installing {} restarts every Claude, so it waits until none is running a tool, has a subagent working, or waits on you.",
                listed(&held.held)
            )
        };
        Block::Banner(Banner {
            details: None,
            tone: Tone::Warn,
            title: "Update waiting".to_owned(),
            detail: Some(detail),
            output: Some(held.why.clone()).filter(|why| !why.trim().is_empty()),
            primary: (!self.asked).then(deploy_now),
            actions: Vec::new(),
        })
    }
}
