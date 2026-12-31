use mozaic_ui::{Badge, Block, Checklist, Code, Fact, Facts};

use crate::change_card::{button, headed, script_fold, warned};
use crate::changes::on_one_line;
use crate::mozaic_agent::{Ask, SaveOffer, SavedScript};
use crate::saving::{changed_lines, uses_line, words};

const WANTS_TO_SAVE: &str = "wants to save a tool";
const WANTS_TO_CHANGE: &str = "wants to change a tool";
const DIFF: &str = "diff";
const USES: &str = "Uses";
const SESSION_READ: &str = "This session read untrusted text";

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn badge(offer: &SaveOffer) -> Badge {
    let text = match (&offer.before, &offer.difference) {
        (None, _) => format!("uses {}", counted(offer.script.uses.len(), "tool", "tools")),
        (Some(_), Some(difference)) => format!(
            "{} changed",
            counted(changed_lines(difference), "line", "lines")
        ),
        (Some(_), None) => "same script".to_owned(),
    };
    Badge {
        text,
        tone: None,
        color: None,
    }
}

fn inputs_line(script: &SavedScript) -> String {
    let inputs: Vec<String> = script
        .inputs
        .iter()
        .map(|input| format!("{}: {}", input.name, on_one_line(&input.about)))
        .collect();
    if inputs.is_empty() {
        "None".to_owned()
    } else {
        inputs.join("; ")
    }
}

fn language_line(script: &SavedScript) -> String {
    match &script.extension {
        Some(extension) => format!(
            "{}, run by {}",
            on_one_line(&script.language),
            on_one_line(extension)
        ),
        None => on_one_line(&script.language),
    }
}

fn said(script: &SavedScript) -> [(&'static str, String); 5] {
    [
        ("Name", on_one_line(&script.name)),
        ("What it does", on_one_line(&script.description)),
        (USES, uses_line(script)),
        ("Inputs", inputs_line(script)),
        ("Language", language_line(script)),
    ]
}

fn shown(label: &str, changing: bool, was: Option<&str>, script: &SavedScript) -> bool {
    if changing {
        return was.is_some();
    }
    match label {
        "Inputs" => !script.inputs.is_empty(),
        "Language" => script.extension.is_some(),
        _ => true,
    }
}

fn facts(offer: &SaveOffer) -> Option<Block> {
    let before = offer.before.as_ref().map(said);
    let facts: Vec<Fact> = said(&offer.script)
        .into_iter()
        .enumerate()
        .filter_map(|(at, (label, value))| {
            let was = before.as_ref().map(|before| before[at].1.as_str());
            let was = was.filter(|was| *was != value);
            let kept = label == USES || shown(label, offer.before.is_some(), was, &offer.script);
            kept.then(|| Fact {
                label: label.to_owned(),
                was: was.map(str::to_owned),
                value,
                tone: None,
                quoted: Some(true),
                detail: None,
                change: None,
                aside: None,
            })
        })
        .collect();
    (!facts.is_empty()).then(|| {
        Block::Facts(Facts {
            title: words(&offer.script.name),
            facts,
            rows: Some(true),
        })
    })
}

fn warning(offer: &SaveOffer) -> Option<Block> {
    offer.session_read.as_ref().map(|read| {
        Block::Checklist(Checklist {
            checks: vec![warned(
                SESSION_READ.to_owned(),
                format!("{}. Read the script below.", on_one_line(read)),
            )],
            numbered: None,
        })
    })
}

fn difference(offer: &SaveOffer) -> Option<Block> {
    offer.difference.as_ref().map(|difference| {
        Block::Code(Code {
            text: difference.clone(),
            language: Some(format!("{DIFF} {}", offer.script.language)),
        })
    })
}

pub fn asking(ask: &Ask, offer: &SaveOffer) -> Vec<Block> {
    let held: Vec<Block> = warning(offer)
        .into_iter()
        .chain(difference(offer))
        .chain(facts(offer))
        .chain(ask.options.iter().map(|option| button(ask, option)))
        .chain(script_fold(&offer.script.script, &offer.script.language))
        .collect();
    let said = match offer.before {
        Some(_) => WANTS_TO_CHANGE,
        None => WANTS_TO_SAVE,
    };
    headed(&offer.by, said, badge(offer), held)
}

#[cfg(test)]
#[path = "save_card_tests.rs"]
mod tests;
