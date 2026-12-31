use mozaic_ui::{Action, Badge, Block, Code, Fact, Facts, Header, ListEntry, Row};
use serde_json::json;

use crate::mozaic_catalog::SavedScript;
use crate::page::{color_of, initials, showing};

pub const PREFIX: &str = ":script:";
pub const GROUP: &str = "Saved scripts";
pub const TAG: &str = "scripts";
const SUBTITLE: &str = "Saved script";
const REMOVE: &str = "remove-script";
const AGENT: &str = mozaic_agent::PACKAGE;
const REMOVE_LABEL: &str = "Remove…";
const GONE: &str = "This saved script was removed.";

pub fn pkg_of(script: &SavedScript) -> String {
    format!("{PREFIX}{}", script.name)
}

pub fn title(name: &str) -> String {
    let mut words = name.replace('_', " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

fn used(script: &SavedScript) -> String {
    let each: Vec<String> = script
        .uses
        .iter()
        .map(|tool| {
            if script.changes.contains(tool) {
                format!("{} (changes things)", title(tool))
            } else {
                title(tool)
            }
        })
        .collect();
    if each.is_empty() {
        "No tools".to_owned()
    } else {
        each.join(", ")
    }
}

pub fn entry(script: &SavedScript, current: bool) -> ListEntry {
    let label = title(&script.name);
    let pkg = pkg_of(script);
    ListEntry {
        row: Row {
            tone: None,
            label: label.clone(),
            detail: None,
            panel: None,
            at: None,
        },
        actions: Vec::new(),
        key: Some(pkg.clone()),
        glyph: Some(initials(&label)),
        color: Some(color_of(&script.name).to_owned()),
        current,
        open: Some(showing(format!("More about {label}"), Some(&pkg))),
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: None,
        controls: Vec::new(),
        badges: Vec::new(),
        edge: None,
        tags: vec![crate::page::YOURS.to_owned(), TAG.to_owned()],
        group: Some(GROUP.to_owned()),
        mark: None,
        hint: Some(script.description.clone()),
        detail_lines: None,
        unfold: None,
    }
}

fn removing(script: &SavedScript) -> Action {
    Action {
        label: REMOVE_LABEL.to_owned(),
        request: format!("{AGENT}/{REMOVE}"),
        payload: json!({ "name": script.name }).to_string(),
        strm: Some(AGENT.to_owned()),
        confirm: Some(format!(
            "Remove {}? Your agents won't have the tool any more.",
            title(&script.name)
        )),
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn fact(label: &str, value: String) -> Fact {
    Fact {
        label: label.to_owned(),
        value,
        tone: None,
        quoted: None,
        detail: None,
        was: None,
        change: None,
        aside: None,
    }
}

fn facts(script: &SavedScript) -> Block {
    let mut facts = vec![
        fact("Tool your agents call", script.name.clone()),
        fact("Uses", used(script)),
    ];
    if !script.inputs.is_empty() {
        let inputs: Vec<String> = script
            .inputs
            .iter()
            .map(|input| format!("{}: {}", input.name, input.about))
            .collect();
        facts.push(fact("Inputs", inputs.join("; ")));
    }
    if let Some(extension) = &script.extension {
        let run_by = format!("{}, run by {extension}", script.language);
        facts.push(fact("Language", run_by));
    }
    facts.push(fact("Offered by", script.by.clone()));
    Block::Facts(Facts {
        title: "About".to_owned(),
        facts,
        rows: Some(true),
    })
}

pub fn page(script: &SavedScript) -> Vec<Block> {
    let label = title(&script.name);
    vec![
        Block::Back(showing("All extensions".to_owned(), None)),
        Block::Header(Header {
            rename: None,
            title: label.clone(),
            subtitle: Some(SUBTITLE.to_owned()),
            description: Some(script.description.clone()),
            glyph: Some(initials(&label)),
            color: Some(color_of(&script.name).to_owned()),
            icon: None,
            badges: Vec::<Badge>::new(),
            primary: None,
            actions: vec![removing(script)],
            menu: Vec::new(),
        }),
        facts(script),
        Block::Section(mozaic_ui::SectionHeading {
            title: "Script".to_owned(),
            count: None,
            folds: None,
            closed: None,
            sort: None,
            actions: Vec::new(),
            priority: None,
            remember: None,
            check: None,
            rename: None,
        }),
        Block::Code(Code {
            text: script.script.clone(),
            language: Some(script.language.clone()),
        }),
    ]
}

pub fn gone() -> Vec<Block> {
    vec![
        Block::Back(showing("All extensions".to_owned(), None)),
        Block::Text {
            value: GONE.to_owned(),
        },
    ]
}

#[cfg(test)]
#[path = "scripts_tests.rs"]
mod tests;
