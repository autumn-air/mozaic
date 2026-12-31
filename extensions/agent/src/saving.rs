use crate::changes::on_one_line;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
use crate::changes::spelled;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
use crate::mozaic_agent::SaveOffer;
use crate::mozaic_agent::SavedScript;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
use crate::mozaic_agent::{ApprovedScript, AskOption};

pub const SAVING_ASK: &str = "-save-";
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const SAVE: &str = "save";
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const MOST: usize = 20_000;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const DESCRIBED: usize = 200;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const USED: usize = 20;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const INPUTS: usize = 5;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const SAVED: usize = 30;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
const NAME: std::ops::RangeInclusive<usize> = 3..=48;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
const CONTEXT: usize = 2;
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
const SESSION_READ: &str = "This session read untrusted text";

pub fn words(tool: &str) -> String {
    let mut words = on_one_line(tool).replace('_', " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

pub fn used(script: &SavedScript) -> Vec<String> {
    script
        .uses
        .iter()
        .map(|tool| {
            if script.changes.contains(tool) {
                format!("{} (changes things)", words(tool))
            } else {
                words(tool)
            }
        })
        .collect()
}

pub fn uses_line(script: &SavedScript) -> String {
    match used(script) {
        used if used.is_empty() => "No tools".to_owned(),
        used => used.join(", "),
    }
}

#[cfg(any(test, feature = "folds"))]
pub fn changed_lines(difference: &str) -> usize {
    let starting = |mark: char| {
        difference
            .lines()
            .filter(|line| line.starts_with(mark))
            .count()
    };
    starting('+').max(starting('-'))
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn title(offer: &SaveOffer) -> String {
    let name = on_one_line(&offer.script.name);
    match offer.before {
        Some(_) => format!("Change the tool {name}"),
        None => format!("Save {name} as a tool"),
    }
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn options(change: bool) -> Vec<AskOption> {
    let yes = if change { "Save the change" } else { "Save it" };
    [(SAVE, yes, "allow_once"), ("dont", "Don't", "reject_once")]
        .map(|(id, name, kind)| AskOption {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: kind.to_owned(),
        })
        .into()
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn told(offer: &SaveOffer) -> String {
    let script = &offer.script;
    let mut lines = vec![
        on_one_line(&script.description),
        format!("Uses: {}", uses_line(script)),
    ];
    if let Some(read) = &offer.session_read {
        lines.push(format!("{SESSION_READ}: {}", on_one_line(read)));
    }
    lines.join("\n")
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
fn named(name: &str) -> bool {
    NAME.contains(&name.len())
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || one == '_')
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
fn one_line(text: &str, most: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= most && on_one_line(text) == text
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
fn written(script: &SavedScript) -> usize {
    let inputs = script
        .inputs
        .iter()
        .flat_map(|input| [&input.name, &input.about]);
    [&script.script, &script.name, &script.description]
        .into_iter()
        .chain(&script.uses)
        .chain(inputs)
        .map(|text| text.chars().count())
        .sum()
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
fn fits(script: &SavedScript) -> Result<(), String> {
    if !named(&script.name) || script.name.starts_with("mozaic_") {
        return Err("a saved script's name is 3 to 48 small letters, digits, and underscores, starting with a letter, and not with mozaic_".to_owned());
    }
    if script.script.trim().is_empty() {
        return Err("there's no script to save".to_owned());
    }
    if written(script) > MOST {
        return Err(format!(
            "the script is too long to show the person: it and its words come to over {MOST} characters"
        ));
    }
    if !one_line(&script.description, DESCRIBED) {
        return Err(format!(
            "say what it does in `description`, on one line of at most {DESCRIBED} characters"
        ));
    }
    if script.uses.len() > USED || !script.uses.iter().all(|tool| named(tool)) {
        return Err(format!("a saved script names at most {USED} tools it uses"));
    }
    if !script.changes.iter().all(|tool| script.uses.contains(tool)) {
        return Err("every tool that changes things is one the script uses".to_owned());
    }
    let inputs = &script.inputs;
    let told_apart = inputs
        .iter()
        .enumerate()
        .all(|(at, input)| inputs[..at].iter().all(|other| other.name != input.name));
    if inputs.len() > INPUTS
        || !told_apart
        || !inputs
            .iter()
            .all(|input| named(&input.name) && one_line(&input.about, DESCRIBED))
    {
        return Err(format!(
            "a saved script takes at most {INPUTS} inputs, each with its own name of 3 to 48 small letters, digits, and underscores, and a line about it"
        ));
    }
    Ok(())
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
fn saved_as<'a>(saved: &'a [ApprovedScript], name: &str) -> Option<&'a SavedScript> {
    saved
        .iter()
        .map(|approved| &approved.script)
        .find(|script| script.name == name)
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
fn difference(before: &str, after: &str) -> Option<String> {
    let shown = |script: &str| {
        let lines: Vec<String> = script.split('\n').map(|line| spelled(line, "")).collect();
        format!("{}\n", lines.join("\n"))
    };
    let (before, after) = (shown(before), shown(after));
    (before != after).then(|| {
        similar::TextDiff::from_lines(&before, &after)
            .unified_diff()
            .context_radius(CONTEXT)
            .to_string()
    })
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn offered(
    by: &str,
    script: SavedScript,
    saved: &[ApprovedScript],
) -> Result<SaveOffer, String> {
    fits(&script)?;
    let before = saved_as(saved, &script.name);
    if before == Some(&script) {
        return Err(format!(
            "{} is already saved exactly like this, so there's nothing to approve",
            script.name
        ));
    }
    if before.is_none() && saved.len() >= SAVED {
        return Err(format!(
            "{SAVED} scripts are saved already: the person can remove one in Extensions"
        ));
    }
    Ok(SaveOffer {
        by: by.to_owned(),
        difference: before.and_then(|before| difference(&before.script, &script.script)),
        before: before.cloned(),
        script,
        session_read: None,
    })
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn still(offer: &SaveOffer, saved: &[ApprovedScript]) -> Result<(), String> {
    let now = saved_as(saved, &offer.script.name);
    if now != offer.before.as_ref() {
        return Err(
            "it changed since you were asked, so it wasn't saved. Offer it again".to_owned(),
        );
    }
    if now.is_none() && saved.len() >= SAVED {
        return Err(format!("{SAVED} scripts are saved already"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "saving_tests.rs"]
mod tests;
