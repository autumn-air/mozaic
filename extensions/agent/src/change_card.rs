use std::collections::HashMap;

use mozaic_ui::{
    Action, Badge, Block, Card, Check, Checklist, Code, Emphasis, Fact, Facts, SectionHeading, Tone,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::changes::{counted, in_words, on_one_line, reads, run_by, spelled};
use crate::mozaic_agent::{
    Ask, AskOption, ChangeList, ChangesRan, ListedChange, PACKAGE, SaveOffer, ScriptEngine,
};

const WANTS: &str = "wants to make these changes";
const STOPPED: &str = "stopped at a change that failed";
const MADE: &str = "made these changes";
const CHECK_VALUES: &str = "Check the values below.";
const SHOW_SCRIPT: &str = "Show the script";
const BUILT_IN: &str = "javascript";
const OTHER_THAN_SAID: &str = "It could do something other than the script says.";

#[derive(Default, Serialize, Deserialize)]
pub struct Lists {
    pub asked: HashMap<String, ChangeList>,
    pub ran: HashMap<u32, Vec<ChangesRan>>,
    #[serde(default)]
    pub saving: HashMap<String, SaveOffer>,
}

impl Lists {
    pub fn clear(&mut self) {
        self.asked.clear();
        self.ran.clear();
        self.saving.clear();
    }
}

fn card(holds: usize, by: &str, said: &str, badge: Badge) -> Block {
    Block::Card(Card {
        holds: u32::try_from(holds).unwrap_or(u32::MAX),
        person: Some(by.to_owned()),
        title: None,
        path: None,
        said: Some(said.to_owned()),
        badges: vec![badge],
        label: None,
        color: Some("purple".to_owned()),
        actions: Vec::new(),
        rail: false,
        priority: None,
    })
}

pub fn headed(by: &str, said: &str, badge: Badge, held: Vec<Block>) -> Vec<Block> {
    std::iter::once(card(held.len(), by, said, badge))
        .chain(held)
        .collect()
}

pub fn warned(label: String, detail: String) -> Check {
    Check {
        tone: Tone::Warn,
        label,
        detail: Some(detail),
        chips: Vec::new(),
    }
}

fn engine_check(engine: &ScriptEngine, after: &str) -> Check {
    warned(run_by(engine), format!("{OTHER_THAN_SAID}{after}"))
}

fn warning(listed: &ChangeList) -> Option<Block> {
    let checks: Vec<Check> = listed
        .engine
        .iter()
        .map(|engine| engine_check(engine, &format!(" {CHECK_VALUES}")))
        .chain(
            reads(listed)
                .into_iter()
                .map(|(label, read)| warned(label.to_owned(), format!("{read}. {CHECK_VALUES}"))),
        )
        .collect();
    (!checks.is_empty()).then_some(Block::Checklist(Checklist {
        checks,
        numbered: None,
    }))
}

fn change_facts(at: usize, change: &ListedChange) -> Block {
    Block::Facts(Facts {
        title: format!("{}. {}", at + 1, change.title),
        facts: change
            .parts
            .iter()
            .map(|part| Fact {
                label: on_one_line(&part.label),
                value: on_one_line(&part.value),
                tone: None,
                quoted: Some(true),
                detail: None,
                was: None,
                change: None,
                aside: None,
            })
            .collect(),
        rows: Some(true),
    })
}

pub fn button(ask: &Ask, option: &AskOption) -> Block {
    Block::Action(Action {
        label: option.name.clone(),
        request: format!("{PACKAGE}/answer-ask"),
        payload: json!({ "ask": ask.ask, "chosen": option.id }).to_string(),
        strm: None,
        confirm: None,
        emphasis: (option.kind == "allow_once").then_some(Emphasis::Primary),
        icon: None,
        hint: None,
    })
}

pub fn script_fold(script: &str, language: &str) -> [Block; 2] {
    [
        Block::Section(SectionHeading {
            title: SHOW_SCRIPT.to_owned(),
            count: None,
            folds: Some(1),
            closed: Some(true),
            sort: None,
            actions: Vec::new(),
            priority: None,
            remember: None,
            check: None,
            rename: None,
        }),
        Block::Code(Code {
            text: spelled(script, "\n"),
            language: Some(language.to_owned()),
        }),
    ]
}

pub fn asking(ask: &Ask, listed: &ChangeList) -> Vec<Block> {
    let changes = listed.changes.iter().enumerate();
    let held: Vec<Block> = warning(listed)
        .into_iter()
        .chain(changes.map(|(at, change)| change_facts(at, change)))
        .chain(ask.options.iter().map(|option| button(ask, option)))
        .chain(script_fold(
            &listed.script,
            listed
                .engine
                .as_ref()
                .map_or(BUILT_IN, |engine| &engine.language),
        ))
        .collect();
    let badge = Badge {
        text: counted(listed.changes.len()),
        tone: None,
        color: None,
    };
    headed(&listed.by, WANTS, badge, held)
}

pub fn ran(said: &ChangesRan) -> Vec<Block> {
    let made = said.made as usize;
    let engine = said.engine.iter().map(|engine| engine_check(engine, ""));
    let changes = said.changes.iter().enumerate().map(|(at, change)| {
        let (tone, detail) = match at.cmp(&made) {
            std::cmp::Ordering::Less => (Tone::Ok, "done".to_owned()),
            std::cmp::Ordering::Equal => (
                Tone::Bad,
                on_one_line(said.why.as_deref().unwrap_or_default()),
            ),
            std::cmp::Ordering::Greater => (Tone::Idle, "not run".to_owned()),
        };
        Check {
            tone,
            label: in_words(change),
            detail: Some(detail),
            chips: Vec::new(),
        }
    });
    let checks = engine.chain(changes).collect();
    let (heading, tone) = match said.why {
        Some(_) => (STOPPED, Tone::Bad),
        None => (MADE, Tone::Ok),
    };
    let badge = Badge {
        text: format!("{made} of {} made", said.changes.len()),
        tone: Some(tone),
        color: None,
    };
    let list = Block::Checklist(Checklist {
        checks,
        numbered: None,
    });
    headed(&said.by, heading, badge, vec![list])
}

#[cfg(test)]
#[path = "change_card_tests.rs"]
mod tests;
