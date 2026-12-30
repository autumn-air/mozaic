use serde_json::json;

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
use crate::mozaic_agent::AskOption;
use crate::mozaic_agent::{ChangeList, ListedChange, ScriptEngine};

pub const CHANGING_ASK: &str = "-change-";
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const MAKE: &str = "make";
#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub const KEEP: &str = "dont";
pub const SCRIPT_READ: &str = "This script read untrusted text";
const SESSION_READ: &str = "This session read untrusted text";

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn title(changes: usize) -> String {
    format!("Make {}", counted(changes))
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn options(changes: usize) -> Vec<AskOption> {
    [
        (MAKE, title(changes), "allow_once"),
        (KEEP, "Don't".to_owned(), "reject_once"),
    ]
    .map(|(id, name, kind)| AskOption {
        id: id.to_owned(),
        name,
        kind: kind.to_owned(),
    })
    .into()
}

pub fn counted(changes: usize) -> String {
    let plural = if changes == 1 { "" } else { "s" };
    format!("{changes} change{plural}")
}

fn unseen(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{00ad}'
                | '\u{034f}'
                | '\u{061c}'
                | '\u{115f}'
                | '\u{1160}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{3164}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{e0000}'..='\u{e007f}'
        )
}

pub fn spelled(text: &str, newline: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\n' => shown.push_str(newline),
            '\t' => shown.push('⇥'),
            one if unseen(one) => shown.push_str(&format!("⟨U+{:04X}⟩", u32::from(one))),
            one => shown.push(one),
        }
    }
    shown
}

pub fn on_one_line(text: &str) -> String {
    spelled(text, "⏎ ")
}

pub fn in_words(change: &ListedChange) -> String {
    let parts: Vec<String> = change
        .parts
        .iter()
        .map(|part| {
            format!(
                "{} {}",
                on_one_line(&part.label),
                json!(on_one_line(&part.value))
            )
        })
        .collect();
    if parts.is_empty() {
        change.title.clone()
    } else {
        format!("{}: {}", change.title, parts.join(", "))
    }
}

pub fn reads(listed: &ChangeList) -> Vec<(&'static str, String)> {
    let script = (!listed.script_read.is_empty()).then(|| listed.script_read.join(", "));
    [
        (SCRIPT_READ, script),
        (SESSION_READ, listed.session_read.clone()),
    ]
    .into_iter()
    .filter_map(|(label, read)| Some((label, on_one_line(&read?))))
    .collect()
}

pub fn run_by(engine: &ScriptEngine) -> String {
    format!(
        "Run by the {} engine from {}",
        on_one_line(&engine.language),
        on_one_line(&engine.extension)
    )
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub fn told(listed: &ChangeList) -> String {
    listed
        .engine
        .as_ref()
        .map(run_by)
        .into_iter()
        .chain(
            listed
                .changes
                .iter()
                .enumerate()
                .map(|(at, change)| format!("{}. {}", at + 1, in_words(change))),
        )
        .chain(
            reads(listed)
                .into_iter()
                .map(|(label, read)| format!("{label}: {read}")),
        )
        .collect::<Vec<_>>()
        .join("\n")
}
