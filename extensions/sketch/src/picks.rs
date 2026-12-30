use serde_json::{Map, Value, json};

use crate::expand::{
    BLOCKS, Context, STATE, Terminal, chosen_at, draft_of, is_draft, is_picks, note_of,
    option_values, picks_chosen, written_draft,
};
use crate::mozaic_sketch::{SentPick, SentPicks, Taken};

pub const SEND: &str = "mozaic:sketch/send";
pub const CLOSED_LINE: &str =
    "The terminal this sketch was made in is closed. Ask your agent to show it again.";
const RECOMMENDED: &str = "recommended";

#[derive(Debug, PartialEq, Eq)]
pub struct Pick {
    pub key: String,
    pub question: String,
    pub answer: String,
    pub note: Option<String>,
}

pub struct Change<'p> {
    pub pick: &'p Pick,
    pub was: Option<&'p SentPick>,
}

pub struct Sending {
    pub text: String,
    pub picks: u32,
    pub notes: u32,
    pub standing: Vec<SentPick>,
}

pub fn send(
    blocks: &[Value],
    context: &Context,
    maker: Option<&Terminal>,
    before: Option<&SentPicks>,
) -> Vec<Value> {
    let picks = walked(blocks, context);
    if picks.is_empty() {
        return Vec::new();
    }
    let mut shown = Vec::new();
    if let Some(before) = before {
        let panel = maker.map_or(before.terminal.as_str(), |maker| maker.panel.as_str());
        shown.push(sent_line(before, panel));
    }
    let changes = changes(&picks, before);
    if changes.is_empty() {
        return shown;
    }
    let label = match before {
        Some(_) => changes_label(changes.len()),
        None => "Send my picks".to_owned(),
    };
    shown.push(button("primary", &label, false));
    shown.push(button("action", "Send and close", true));
    shown
}

pub fn send_to_closed(
    blocks: &[Value],
    context: &Context,
    before: Option<&SentPicks>,
) -> Vec<Value> {
    let picks = walked(blocks, context);
    if picks.is_empty() {
        return Vec::new();
    }
    let mut shown = Vec::new();
    if let Some(before) = before {
        shown.push(sent_line(before, &before.terminal));
    }
    let changes = changes(&picks, before);
    if changes.is_empty() {
        return shown;
    }
    let label = match before {
        Some(_) => changes_label(changes.len()),
        None => "Send my picks".to_owned(),
    };
    shown.push(json!({ "_tag": "text", "value": CLOSED_LINE }));
    shown.push(waiting_button(&label));
    shown
}

fn waiting_button(label: &str) -> Value {
    json!({
        "_tag": "primary",
        "label": label,
        "request": SEND,
        "payload": json!({ "close": false }).to_string(),
        "strm": null,
        "confirm": null,
        "emphasis": "quiet",
        "icon": null,
        "hint": CLOSED_LINE,
    })
}

fn button(tag: &str, label: &str, close: bool) -> Value {
    json!({
        "_tag": tag,
        "label": label,
        "request": SEND,
        "payload": json!({ "close": close }).to_string(),
        "strm": null,
        "confirm": null,
    })
}

fn changes_label(count: usize) -> String {
    format!("Send {count} {}", plural(count, "change", "changes"))
}

fn plural(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}

pub fn standing(picks: &[Pick]) -> Vec<SentPick> {
    picks
        .iter()
        .map(|pick| SentPick {
            key: pick.key.clone(),
            question: pick.question.clone(),
            answer: pick.answer.clone(),
            note: pick.note.clone(),
        })
        .collect()
}

pub fn changes<'p>(picks: &'p [Pick], before: Option<&'p SentPicks>) -> Vec<Change<'p>> {
    let sent = before.map_or(&[][..], |before| &before.standing);
    picks
        .iter()
        .map(|pick| Change {
            pick,
            was: sent.iter().find(|sent| sent.key == pick.key),
        })
        .filter(|change| match (before, change.was) {
            (None, _) => true,
            (Some(_), None) => true,
            (Some(_), Some(was)) => {
                was.answer != change.pick.answer || was.note != change.pick.note
            }
        })
        .collect()
}

pub fn sending(title: &str, picks: &[Pick], before: Option<&SentPicks>) -> Option<Sending> {
    let changes = changes(picks, before);
    if changes.is_empty() {
        return None;
    }
    let text = match before {
        Some(_) => changed_message(title, &changes),
        None => message(title, picks),
    };
    Some(Sending {
        text,
        picks: u32::try_from(changes.len()).unwrap_or(u32::MAX),
        notes: u32::try_from(
            changes
                .iter()
                .filter(|change| change.pick.note.is_some())
                .count(),
        )
        .unwrap_or(u32::MAX),
        standing: standing(picks),
    })
}

pub fn changed_message(title: &str, changes: &[Change]) -> String {
    let mut text = format!("My changed picks in “{title}”:");
    for (at, change) in changes.iter().enumerate() {
        let Change { pick, was } = change;
        text.push_str(&format!("\n{}. {}: ", at + 1, pick.question));
        match was {
            Some(was) if was.answer != pick.answer => {
                text.push_str(&format!("changed from {} to {}", was.answer, pick.answer));
            }
            _ => text.push_str(&format!("still {}", pick.answer)),
        }
        match (&pick.note, was.and_then(|was| was.note.as_ref())) {
            (Some(note), _) => text.push_str(&format!(". Note: {note}")),
            (None, Some(_)) => text.push_str(". Note taken away"),
            (None, None) => {}
        }
    }
    text
}

pub fn sent_line(sent: &SentPicks, terminal: &str) -> Value {
    let SentPicks {
        at,
        took,
        picks,
        notes,
        ..
    } = sent;
    let count = *picks as usize;
    let mut what = format!("{picks} {}", plural(count, "pick", "picks"));
    if *notes > 0 {
        what.push_str(&format!(
            " and {notes} {}",
            plural(*notes as usize, "note", "notes")
        ));
    }
    let did = match took {
        Taken::Started => "Claude started on them",
        Taken::Steered => "Claude added them to the turn it's in",
        Taken::Queued => "Claude will read them after its current turn",
    };
    json!({
        "_tag": "row",
        "tone": "ok",
        "label": format!("Sent ✓ {what} to Claude · {did}"),
        "detail": null,
        "panel": terminal,
        "at": at,
    })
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
                key: key.to_owned(),
                question,
                answer,
                note,
            });
            continue;
        }
        let at = chosen_at(object, key, context);
        let answer = answered(object, at, key, context);
        picks.push(Pick {
            key: key.to_owned(),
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

fn answered(object: &Map<String, Value>, at: usize, key: &str, context: &Context) -> String {
    let label = option_label(&object["options"], at).unwrap_or_default();
    let value = option_values(&object["options"]).into_iter().nth(at);
    let recommended = object.get(RECOMMENDED).and_then(Value::as_str);
    let answer = match (&value, recommended) {
        (Some(value), Some(recommended)) if value == recommended => {
            format!("{label} (recommended)")
        }
        _ => label,
    };
    match value.and_then(|value| edited(object, at, key, &value, context)) {
        Some(text) => format!("{answer} (edited): “{text}”"),
        None => answer,
    }
}

fn edited(
    object: &Map<String, Value>,
    at: usize,
    key: &str,
    option: &str,
    context: &Context,
) -> Option<String> {
    let Some(Value::Array(shown)) = object.get(BLOCKS) else {
        return None;
    };
    let under = shown.get(at)?.as_array()?;
    let written = written_draft(under.iter().find(|block| is_draft(block))?);
    draft_of(key, option, context)
        .map(|text| text.trim().to_owned())
        .filter(|text| text != written.trim())
}

fn tag_of(object: &Map<String, Value>) -> &str {
    object
        .get("_tag")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub fn unnumbered(heading: &str) -> String {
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
    use crate::expand::Trust;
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
            trust: Trust::Own,
            asking: None,
            notes: true,
            read_untrusted: false,
        };
        walked(blocks, &context)
    }

    #[test]
    fn an_options_pick_says_when_it_was_the_recommended_one() {
        let options = json!({
            "_tag": "options", "label": "Where", "chosen": "", STATE: "where", "recommended": "both",
            "options": [
                { "value": "both", "label": "Banner and reply", "pros": [], "cons": [] },
                { "value": "reply", "label": "Only the reply", "pros": [], "cons": [] },
            ],
        });
        let answers = |chosen: &str| {
            walked_with(
                std::slice::from_ref(&options),
                json!({ "where": chosen }),
                &[],
            )
            .into_iter()
            .map(|pick| pick.answer)
            .collect::<Vec<_>>()
        };
        assert_eq!(answers("both"), ["Banner and reply (recommended)"]);
        assert_eq!(answers("reply"), ["Only the reply"]);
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
                    key: "output".to_owned(),
                    question: "Long output".to_owned(),
                    answer: "A · Last lines".to_owned(),
                    note: None,
                },
                Pick {
                    key: "rows".to_owned(),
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

    fn posting(draft: &str) -> Vec<Value> {
        let mut post = tabs(
            "twice",
            ["Post as a comment (recommended)", "Leave it"],
            ["h", "h"],
        );
        post[BLOCKS] = json!([[{
            "_tag": "ask", "label": "Comment", "draft": true, "openText": draft,
            "asked": { "request": crate::expand::DRAFT, "payload": "{}", "field": "text", "placeholder": "" },
        }], []]);
        vec![
            json!({ "_tag": "heading", "value": "1. A retry sends twice" }),
            post,
        ]
    }

    #[test]
    fn an_edited_draft_goes_out_in_place_of_the_draft_marked_edited() {
        let key = crate::expand::draft_key("twice", "a");
        let picks = walked_with(
            &posting("Should this ask the server first?"),
            json!({}),
            &[(&key, r#""Ask the server first.""#)],
        );
        assert_eq!(
            message("Review", &picks),
            "My picks in “Review”:\n1. A retry sends twice: Post as a comment (recommended) (edited): “Ask the server first.”"
        );
    }

    #[test]
    fn a_draft_left_as_written_or_blank_goes_out_as_the_plain_pick() {
        let key = crate::expand::draft_key("twice", "a");
        for kept in [r#""Should this ask the server first? ""#, r#""  ""#] {
            let picks = walked_with(
                &posting("Should this ask the server first?"),
                json!({}),
                &[(&key, kept)],
            );
            assert_eq!(picks[0].answer, "Post as a comment (recommended)");
        }
        let picks = walked_with(&posting("Should this ask?"), json!({}), &[]);
        assert_eq!(picks[0].answer, "Post as a comment (recommended)");
    }

    #[test]
    fn editing_a_draft_again_after_sending_is_a_change_to_send() {
        let key = crate::expand::draft_key("twice", "a");
        let sent = |text: &str| {
            let picks = walked_with(
                &posting("Draft"),
                json!({}),
                &[(&key, &format!("{text:?}"))],
            );
            standing(&picks)
        };
        let before = SentPicks {
            terminal: "panel:t".to_owned(),
            at: mozaic_wit_json::U64(1),
            took: Taken::Started,
            picks: 1,
            notes: 0,
            standing: sent("First words"),
        };
        let picks = walked_with(&posting("Draft"), json!({}), &[(&key, r#""Second words""#)]);
        let sending = sending("Review", &picks, Some(&before)).expect("a change");
        assert!(sending.text.contains("changed from"));
        assert!(sending.text.contains("(edited): “Second words”"));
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

    fn context_of<'c>(
        initial: &'c Map<String, Value>,
        remembered: &'c BTreeMap<String, String>,
    ) -> Context<'c> {
        Context {
            pictures: &|_| Err("none".to_owned()),
            initial,
            remembered,
            terminals: &[],
            home: None,
            trust: Trust::Own,
            asking: None,
            notes: true,
            read_untrusted: false,
        }
    }

    fn maker() -> Terminal {
        Terminal {
            panel: "panel:claude".to_owned(),
            folder: "/work/app".to_owned(),
        }
    }

    fn sent_picks(took: Taken, standing: Vec<SentPick>, picks: u32, notes: u32) -> SentPicks {
        SentPicks {
            terminal: "panel:claude".to_owned(),
            at: mozaic_wit_json::U64(52_320_000),
            took,
            picks,
            notes,
            standing,
        }
    }

    fn sent_pick(key: &str, answer: &str, note: Option<&str>) -> SentPick {
        SentPick {
            key: key.to_owned(),
            question: key.to_uppercase(),
            answer: answer.to_owned(),
            note: note.map(str::to_owned),
        }
    }

    fn pick_of(key: &str, answer: &str, note: Option<&str>) -> Pick {
        Pick {
            key: key.to_owned(),
            question: key.to_uppercase(),
            answer: answer.to_owned(),
            note: note.map(str::to_owned),
        }
    }

    #[test]
    fn before_anything_is_sent_there_is_send_my_picks_and_send_and_close_asking_the_sketch_to_send()
    {
        let initial = Map::new();
        let none = BTreeMap::new();
        let context = context_of(&initial, &none);
        let shown = send(&[checklist()], &context, Some(&maker()), None);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0]["_tag"], "primary");
        assert_eq!(shown[0]["label"], "Send my picks");
        assert_eq!(shown[0]["request"], SEND);
        assert_eq!(shown[0]["payload"], r#"{"close":false}"#);
        assert_eq!(shown[0]["strm"], Value::Null);
        assert_eq!(shown[1]["_tag"], "action");
        assert_eq!(shown[1]["label"], "Send and close");
        assert_eq!(shown[1]["payload"], r#"{"close":true}"#);
        assert!(send(&[], &context, Some(&maker()), None).is_empty());
    }

    #[test]
    fn for_a_closed_terminal_send_my_picks_is_drawn_quiet_under_the_reason() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let context = context_of(&initial, &none);
        let shown = send_to_closed(&[checklist()], &context, None);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0]["value"], CLOSED_LINE);
        assert_eq!(shown[1]["label"], "Send my picks");
        assert_eq!(shown[1]["emphasis"], "quiet");
        assert!(send_to_closed(&[], &context, None).is_empty());
    }

    #[test]
    fn with_no_terminal_to_send_to_send_my_picks_is_still_drawn() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let context = context_of(&initial, &none);
        let shown = send(&[checklist()], &context, None, None);
        assert_eq!(shown[0]["label"], "Send my picks");
        let before = sent_picks(Taken::Started, Vec::new(), 1, 0);
        let again = send(&[checklist()], &context, None, Some(&before));
        assert_eq!(again[0]["panel"], before.terminal);
    }

    #[test]
    fn what_is_sent_first_is_every_pick_and_a_later_send_is_only_what_changed() {
        let first = [pick_of("a", "X", None), pick_of("b", "Y", Some("why"))];
        let sending = sending("Calls", &first, None).expect("something to send");
        assert_eq!(sending.text, message("Calls", &first));
        assert_eq!((sending.picks, sending.notes), (2, 1));
        assert_eq!(sending.standing.len(), 2);

        let before = sent_picks(Taken::Started, standing(&first), 2, 1);
        assert!(super::sending("Calls", &first, Some(&before)).is_none());

        let later = [
            pick_of("a", "Z", None),
            pick_of("b", "Y", Some("why")),
            pick_of("c", "W", None),
        ];
        let again = super::sending("Calls", &later, Some(&before)).expect("changes");
        assert_eq!(
            again.text,
            "My changed picks in “Calls”:\n1. A: changed from X to Z\n2. C: still W"
        );
        assert_eq!((again.picks, again.notes), (2, 0));
        assert_eq!(again.standing.len(), 3);
    }

    #[test]
    fn a_changed_note_is_sent_with_its_pick_and_a_note_taken_away_says_so() {
        let before = sent_picks(
            Taken::Started,
            vec![sent_pick("a", "X", None), sent_pick("b", "Y", Some("why"))],
            2,
            1,
        );
        let now = [pick_of("a", "X", Some("because")), pick_of("b", "Y", None)];
        let again = super::sending("Calls", &now, Some(&before)).expect("changes");
        assert_eq!(
            again.text,
            "My changed picks in “Calls”:\n1. A: still X. Note: because\n2. B: still Y. Note taken away"
        );
        assert_eq!((again.picks, again.notes), (2, 1));
    }

    #[test]
    fn once_sent_a_line_says_what_the_agent_did_with_it_and_the_button_returns_only_for_changes() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let context = context_of(&initial, &none);
        let nothing_ticked = standing(&walked(&[checklist()], &context));
        let before = sent_picks(Taken::Steered, nothing_ticked, 4, 1);
        let shown = send(&[checklist()], &context, Some(&maker()), Some(&before));
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0]["_tag"], "row");
        assert_eq!(shown[0]["panel"], "panel:claude");
        assert_eq!(
            shown[0]["label"],
            "Sent ✓ 4 picks and 1 note to Claude · Claude added them to the turn it's in"
        );
        assert_eq!(shown[0]["at"], json!(mozaic_wit_json::U64(52_320_000)));

        let ticked = BTreeMap::from([("ready".to_owned(), r#"["x"]"#.to_owned())]);
        let context = context_of(&initial, &ticked);
        let shown = send(&[checklist()], &context, Some(&maker()), Some(&before));
        assert_eq!(shown.len(), 3);
        assert_eq!(shown[1]["label"], "Send 1 change");
        assert_eq!(shown[2]["label"], "Send and close");
    }

    #[test]
    fn the_line_names_each_way_the_agent_took_the_picks_and_counts_one_in_the_singular() {
        let line = |took, picks, notes| {
            sent_line(&sent_picks(took, Vec::new(), picks, notes), "panel:t")["label"]
                .as_str()
                .expect("a label")
                .to_owned()
        };
        assert_eq!(
            line(Taken::Started, 1, 0),
            "Sent ✓ 1 pick to Claude · Claude started on them"
        );
        assert_eq!(
            line(Taken::Queued, 3, 1),
            "Sent ✓ 3 picks and 1 note to Claude · Claude will read them after its current turn"
        );
    }
}
