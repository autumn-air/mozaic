use super::*;
use crate::saving::options;
use serde_json::{Value, json};

fn script(description: &str, text: &str) -> SavedScript {
    SavedScript {
        name: "cards_with_no_size".to_owned(),
        description: description.to_owned(),
        language: "javascript".to_owned(),
        extension: None,
        script: text.to_owned(),
        uses: vec!["queue_list_items".to_owned()],
        changes: Vec::new(),
        inputs: Vec::new(),
    }
}

fn offer(before: Option<SavedScript>, difference: Option<&str>) -> SaveOffer {
    SaveOffer {
        by: "Claude".to_owned(),
        script: script("Lists queue cards that have no size yet", "return 1;"),
        before,
        difference: difference.map(str::to_owned),
        session_read: None,
    }
}

fn drawn(offer: &SaveOffer) -> Vec<Block> {
    let ask = Ask {
        ask: "1-save-1".to_owned(),
        tool: "call".to_owned(),
        title: "Save cards_with_no_size as a tool".to_owned(),
        options: options(offer.before.is_some()),
    };
    asking(&ask, offer)
}

fn headline(blocks: &[Block]) -> (String, String) {
    let Some(Block::Card(card)) = blocks.first() else {
        panic!("{blocks:?}");
    };
    assert_eq!(card.holds as usize, blocks.len() - 1);
    (card.said.clone().unwrap(), card.badges[0].text.clone())
}

fn written(blocks: &[Block]) -> String {
    serde_json::to_string(blocks).unwrap()
}

#[test]
fn a_new_tool_shows_its_name_what_it_does_what_it_uses_and_its_script_folded() {
    let card = drawn(&offer(None, None));
    let text = written(&card);
    assert_eq!(
        headline(&card),
        ("wants to save a tool".to_owned(), "uses 1 tool".to_owned())
    );
    for said in [
        "cards_with_no_size",
        "Lists queue cards that have no size yet",
        "Queue list items",
        "Save it",
        "Don't",
        "Show the script",
        "return 1;",
    ] {
        assert!(text.contains(said), "{said} is missing from {text}");
    }
    assert!(!text.contains("Inputs"), "{text}");
}

#[test]
fn a_change_shows_the_lines_and_what_the_description_was() {
    let before = script("Lists cards", "return 0;");
    let card = drawn(&offer(
        Some(before),
        Some("@@ -1 +1 @@\n-return 0;\n+return 1;\n"),
    ));
    let text = written(&card);
    assert_eq!(
        headline(&card),
        (
            "wants to change a tool".to_owned(),
            "1 line changed".to_owned()
        )
    );
    assert!(text.contains("diff javascript"), "{text}");
    assert!(text.contains("Save the change"), "{text}");
    let Some(Block::Facts(facts)) = card.iter().find(|block| matches!(block, Block::Facts(_)))
    else {
        panic!("{text}");
    };
    let changed: Vec<(&str, Option<&str>)> = facts
        .facts
        .iter()
        .map(|fact| (fact.label.as_str(), fact.was.as_deref()))
        .collect();
    assert_eq!(
        changed,
        [("What it does", Some("Lists cards")), ("Uses", None)]
    );
}

#[test]
fn its_buttons_answer_the_ask_and_nothing_else() {
    let sent: Vec<(String, Value)> = drawn(&offer(None, None))
        .into_iter()
        .filter_map(|block| match block {
            Block::Action(action) => Some((
                action.request,
                serde_json::from_str(&action.payload).unwrap(),
            )),
            _ => None,
        })
        .collect();
    let answer = |chosen: &str| {
        (
            "mozaic:agent/answer-ask".to_owned(),
            json!({"ask": "1-save-1", "chosen": chosen}),
        )
    };
    assert_eq!(sent, [answer("save"), answer("dont")]);
}

#[test]
fn what_the_session_read_is_warned_about() {
    let mut read = offer(None, None);
    read.session_read = Some("web page x, 2 minutes before".to_owned());
    assert!(written(&drawn(&read)).contains("This session read untrusted text"));
}
