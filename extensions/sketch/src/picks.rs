use serde_json::{Map, Value, json};

use crate::expand::{
    AGENT_PROMPT, BLOCKS, Context, STATE, Terminal, chosen_at, is_picks, note_of, option_values,
    picks_chosen,
};

const EXPLAINED: &str = "Sends each pick above, with its note, to the agent that made this sketch.";

#[derive(Debug, PartialEq, Eq)]
pub struct Pick {
    pub question: String,
    pub answer: String,
    pub note: Option<String>,
}

pub fn send(title: &str, blocks: &[Value], context: &Context, maker: &Terminal) -> Vec<Value> {
    let picks = walked(blocks, context);
    if picks.is_empty() {
        return Vec::new();
    }
    let payload = json!({
        "text": message(title, &picks),
        "cwd": maker.folder,
        "excerpts": [],
    });
    vec![
        json!({ "_tag": "text", "value": EXPLAINED }),
        json!({
            "_tag": "primary",
            "label": "Send my picks",
            "request": AGENT_PROMPT,
            "payload": payload.to_string(),
            "strm": maker.panel,
            "confirm": null,
        }),
    ]
}

pub fn walked(blocks: &[Value], context: &Context) -> Vec<Pick> {
    let mut picks = Vec::new();
    let mut heading = None;
    walk(blocks, context, &mut heading, &mut picks);
    picks
}

pub fn message(title: &str, picks: &[Pick]) -> String {
    let mut text = format!("My picks in “{title}”:");
    for (at, pick) in picks.iter().enumerate() {
        text.push_str(&format!("\n{}. {}: {}", at + 1, pick.question, pick.answer));
        if let Some(note) = &pick.note {
            text.push_str(&format!(". Note: {note}"));
        }
    }
    text
}

fn walk(blocks: &[Value], context: &Context, heading: &mut Option<String>, picks: &mut Vec<Pick>) {
    for block in blocks {
        let Some(object) = block.as_object() else {
            continue;
        };
        if tag_of(object) == "heading" {
            *heading = object.get("value").and_then(Value::as_str).map(unnumbered);
        }
        let Some(key) = object.get(STATE).and_then(Value::as_str) else {
            continue;
        };
        let question = heading
            .clone()
            .or_else(|| {
                object
                    .get("label")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| key.to_owned());
        let note = note_of(key, context);
        if is_picks(object) {
            let answer = ticked(object, key, context);
            picks.push(Pick {
                question,
                answer,
                note,
            });
            continue;
        }
        let at = chosen_at(object, key, context);
        let answer = option_label(&object["options"], at).unwrap_or_default();
        picks.push(Pick {
            question,
            answer,
            note,
        });
        if let Some(Value::Array(shown)) = object.get(BLOCKS)
            && let Some(Value::Array(under)) = shown.get(at)
        {
            walk(under, context, heading, picks);
        }
    }
}

fn tag_of(object: &Map<String, Value>) -> &str {
    object
        .get("_tag")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn unnumbered(heading: &str) -> String {
    let digits = heading.chars().take_while(char::is_ascii_digit).count();
    match heading[digits..].strip_prefix(". ") {
        Some(rest) if digits > 0 => rest.to_owned(),
        _ => heading.to_owned(),
    }
}

fn option_label(options: &Value, at: usize) -> Option<String> {
    options
        .get(at)
        .and_then(|option| option.get("label"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn ticked(object: &Map<String, Value>, key: &str, context: &Context) -> String {
    let chosen = picks_chosen(object, key, context);
    let options = &object["picks"]["options"];
    let labels: Vec<String> = option_values(options)
        .iter()
        .enumerate()
        .filter(|(_, value)| chosen.contains(value))
        .filter_map(|(at, _)| option_label(options, at))
        .collect();
    if labels.is_empty() {
        "nothing ticked".to_owned()
    } else {
        labels.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::expand::note_key;

    fn tabs(key: &str, labels: [&str; 2], under: [&str; 2]) -> Value {
        json!({
            "_tag": "tabs", "label": "Tabs", "chosen": "", STATE: key,
            "options": [{ "value": "a", "label": labels[0] }, { "value": "b", "label": labels[1] }],
            BLOCKS: [
                [{ "_tag": "heading", "value": under[0] }],
                [{ "_tag": "heading", "value": under[1] }],
            ],
        })
    }

    fn checklist() -> Value {
        json!({
            "_tag": "picks", "label": "Ready when", "chosen": [], STATE: "ready",
            "picks": { "many": true, "options": [
                { "value": "x", "label": "Redirects" },
                { "value": "y", "label": "Health" },
                { "value": "z", "label": "Tests" },
            ] },
        })
    }

    fn walked_with(blocks: &[Value], initial: Value, remembered: &[(&str, &str)]) -> Vec<Pick> {
        let initial = initial.as_object().cloned().unwrap_or_default();
        let remembered: BTreeMap<String, String> = remembered
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        let context = Context {
            pictures: &|_| Err("none".to_owned()),
            initial: &initial,
            remembered: &remembered,
            terminals: &[],
            home: None,
            confirms: false,
            notes: true,
        };
        walked(blocks, &context)
    }

    #[test]
    fn each_choice_is_asked_under_its_heading_with_its_picked_label_and_note() {
        let blocks = [
            json!({ "_tag": "heading", "value": "1. Long output" }),
            tabs("output", ["A · Last lines", "B · A box"], ["h", "h"]),
            json!({ "_tag": "heading", "value": "2. Rows" }),
            tabs("rows", ["A · A mark", "B · Second line"], ["h", "h"]),
        ];
        let note = note_key("rows");
        let picks = walked_with(
            &blocks,
            json!({ "rows": "b" }),
            &[(&note, r#""only for terminals""#)],
        );
        assert_eq!(
            picks,
            [
                Pick {
                    question: "Long output".to_owned(),
                    answer: "A · Last lines".to_owned(),
                    note: None,
                },
                Pick {
                    question: "Rows".to_owned(),
                    answer: "B · Second line".to_owned(),
                    note: Some("only for terminals".to_owned()),
                },
            ]
        );
        assert_eq!(
            message("Seven calls", &picks),
            "My picks in “Seven calls”:\n1. Long output: A · Last lines\n2. Rows: B · Second line. Note: only for terminals"
        );
    }

    #[test]
    fn a_choice_inside_the_picked_option_is_walked_and_one_inside_another_is_not() {
        let mut outer = tabs("outer", ["One", "Two"], ["h", "h"]);
        outer[BLOCKS] = json!([[tabs("inner", ["Deep", "Deeper"], ["h", "h"])], []]);
        let picks = walked_with(&[outer.clone()], json!({}), &[]);
        let asked: Vec<&str> = picks.iter().map(|pick| pick.question.as_str()).collect();
        assert_eq!(asked, ["Tabs", "Tabs"]);
        assert_eq!(picks[1].answer, "Deep");
        let picks = walked_with(&[outer], json!({ "outer": "b" }), &[]);
        assert_eq!(picks.len(), 1);
    }

    #[test]
    fn a_checklist_lists_every_ticked_label_or_says_nothing_is_ticked() {
        let picks = walked_with(&[checklist()], json!({ "ready": ["z", "x"] }), &[]);
        assert_eq!(picks[0].question, "Ready when");
        assert_eq!(picks[0].answer, "Redirects, Tests");
        let picks = walked_with(&[checklist()], json!({}), &[]);
        assert_eq!(picks[0].answer, "nothing ticked");
    }

    #[test]
    fn a_blank_note_counts_as_none_and_a_sketch_with_no_state_asks_nothing() {
        let note = note_key("ready");
        let picks = walked_with(&[checklist()], json!({}), &[(&note, r#""  ""#)]);
        assert_eq!(picks[0].note, None);
        assert!(
            walked_with(&[json!({ "_tag": "text", "value": "hi" })], json!({}), &[]).is_empty()
        );
    }

    #[test]
    fn a_heading_that_is_not_numbered_stays_as_written() {
        assert_eq!(unnumbered("12. Title"), "Title");
        assert_eq!(unnumbered("2024 plans"), "2024 plans");
        assert_eq!(unnumbered("Title"), "Title");
    }

    #[test]
    fn the_button_sends_the_picks_as_a_prompt_to_the_makers_terminal() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let context = Context {
            pictures: &|_| Err("none".to_owned()),
            initial: &initial,
            remembered: &none,
            terminals: &[],
            home: None,
            confirms: false,
            notes: true,
        };
        let maker = Terminal {
            panel: "panel:claude".to_owned(),
            folder: "/work/app".to_owned(),
        };
        let sent = send("Calls", &[checklist()], &context, &maker);
        assert_eq!(sent[1]["_tag"], "primary");
        assert_eq!(sent[1]["label"], "Send my picks");
        assert_eq!(sent[1]["request"], AGENT_PROMPT);
        assert_eq!(sent[1]["strm"], "panel:claude");
        let payload: Value =
            serde_json::from_str(sent[1]["payload"].as_str().expect("text")).expect("JSON");
        assert_eq!(
            payload,
            json!({
                "text": "My picks in “Calls”:\n1. Ready when: nothing ticked",
                "cwd": "/work/app",
                "excerpts": [],
            })
        );
        assert!(send("Calls", &[], &context, &maker).is_empty());
    }
}
