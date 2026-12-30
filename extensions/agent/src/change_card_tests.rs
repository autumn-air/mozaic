use super::*;
use crate::changes::{CHANGING_ASK, SCRIPT_READ, options, title, told};
use crate::mozaic_agent::{ScriptEngine, SentPart};

fn change(title: &str, parts: &[(&str, &str)]) -> ListedChange {
    ListedChange {
        title: title.to_owned(),
        parts: parts
            .iter()
            .map(|(label, value)| SentPart {
                label: (*label).to_owned(),
                value: (*value).to_owned(),
            })
            .collect(),
    }
}

fn listed(changes: Vec<ListedChange>) -> ChangeList {
    ChangeList {
        by: "Claude".to_owned(),
        changes,
        script: "await mozaic.queue_move({id: 'a'});\nreturn 1;".to_owned(),
        script_read: Vec::new(),
        session_read: None,
        engine: None,
    }
}

fn ask_of(changes: usize) -> Ask {
    Ask {
        ask: format!("1{CHANGING_ASK}1"),
        tool: "t1".to_owned(),
        title: title(changes),
        options: options(changes),
    }
}

fn three() -> ChangeList {
    listed(vec![
        change("Queue move", &[("id", "code-mode"), ("column", "next")]),
        change("Queue move", &[("id", "docs"), ("column", "hold")]),
        change("Queue update", &[("id", "docs"), ("size", "small")]),
    ])
}

#[test]
fn the_card_lists_every_change_with_one_yes_and_one_no() {
    let blocks = asking(&ask_of(3), &three());
    let [
        Block::Card(card),
        Block::Facts(first),
        Block::Facts(_),
        Block::Facts(third),
        Block::Action(make),
        Block::Action(keep),
        Block::Section(fold),
        Block::Code(code),
    ] = blocks.as_slice()
    else {
        panic!("{blocks:?}");
    };
    assert_eq!(card.holds, 7);
    assert_eq!(card.badges[0].text, "3 changes");
    assert_eq!(first.title, "1. Queue move");
    assert_eq!(
        (&*third.facts[1].label, &*third.facts[1].value),
        ("size", "small")
    );
    assert_eq!(make.label, "Make 3 changes");
    assert_eq!(make.emphasis, Some(Emphasis::Primary));
    assert_eq!(keep.label, "Don't");
    assert_eq!((fold.folds, fold.closed), (Some(1), Some(true)));
    assert!(code.text.ends_with("\nreturn 1;"));
}

#[test]
fn no_always_allow_is_offered() {
    let kinds: Vec<String> = options(3).into_iter().map(|option| option.kind).collect();
    assert_eq!(kinds, ["allow_once", "reject_once"]);
    assert_eq!(options(1)[0].name, "Make 1 change");
}

#[test]
fn what_was_read_is_said_and_from_where_only_when_something_was() {
    assert!(
        !asking(&ask_of(3), &three())
            .iter()
            .any(|block| matches!(block, Block::Checklist(_)))
    );
    let read = ChangeList {
        script_read: vec!["Web page".to_owned()],
        session_read: Some("web page example.com/roadmap, 2 minutes before".to_owned()),
        ..three()
    };
    let blocks = asking(&ask_of(3), &read);
    let Some(Block::Checklist(warned)) = blocks.get(1) else {
        panic!("{blocks:?}");
    };
    assert_eq!(warned.checks[0].label, SCRIPT_READ);
    assert_eq!(
        warned.checks[1].detail.as_deref(),
        Some("web page example.com/roadmap, 2 minutes before. Check the values below.")
    );
    let inbox = told(&read);
    assert!(inbox.starts_with("1. Queue move: id \"code-mode\", column \"next\"\n2. "));
    assert!(inbox.contains("This script read untrusted text: Web page"));
}

#[test]
fn an_engine_of_an_extensions_is_named_on_the_card_and_in_the_inbox() {
    let other = ChangeList {
        script: "queue_move {\"id\":\"a\"}".to_owned(),
        engine: Some(ScriptEngine {
            language: "lines".to_owned(),
            extension: "me:lines".to_owned(),
        }),
        ..three()
    };
    let blocks = asking(&ask_of(3), &other);
    let Some(Block::Checklist(warned)) = blocks.get(1) else {
        panic!("{blocks:?}");
    };
    assert_eq!(
        warned.checks[0].label,
        "Run by the lines engine from me:lines"
    );
    assert_eq!(
        warned.checks[0].detail.as_deref(),
        Some("It could do something other than the script says. Check the values below.")
    );
    let Some(Block::Code(code)) = blocks.last() else {
        panic!("{blocks:?}");
    };
    assert_eq!(code.language.as_deref(), Some("lines"));
    assert!(told(&other).starts_with("Run by the lines engine from me:lines\n1. "));
    assert!(!told(&three()).contains("engine"));
    let Some(Block::Code(code)) = asking(&ask_of(3), &three()).pop() else {
        panic!("no script");
    };
    assert_eq!(code.language.as_deref(), Some("javascript"));
}

#[test]
fn a_list_an_extensions_engine_made_without_asking_says_whose() {
    let blocks = ran(&ChangesRan {
        turn: 1,
        by: "Claude".to_owned(),
        changes: three().changes,
        made: 3,
        why: None,
        engine: Some(ScriptEngine {
            language: "lines".to_owned(),
            extension: "me:lines".to_owned(),
        }),
    });
    let Some(Block::Checklist(list)) = blocks.get(1) else {
        panic!("{blocks:?}");
    };
    assert_eq!(list.checks.len(), 4);
    assert_eq!(
        list.checks[0].label,
        "Run by the lines engine from me:lines"
    );
    assert_eq!(
        list.checks[0].detail.as_deref(),
        Some("It could do something other than the script says.")
    );
}

#[test]
fn a_value_cant_hide_a_change_or_pass_for_another_line() {
    let sly = "a\n4. Done\u{202e}\u{200b}\r\u{e0041}";
    let list = listed(vec![change("Queue add", &[("title", sly)])]);
    let shown = "a⏎ 4. Done⟨U+202E⟩⟨U+200B⟩⟨U+000D⟩⟨U+E0041⟩";
    let blocks = asking(&ask_of(1), &list);
    let Block::Facts(facts) = &blocks[1] else {
        panic!("{blocks:?}");
    };
    assert_eq!(facts.facts[0].value, shown);
    assert_eq!(facts.facts[0].quoted, Some(true));
    assert_eq!(told(&list).lines().count(), 1);
    let quoting = listed(vec![change("Queue add", &[("title", "\", size \"big")])]);
    assert_eq!(told(&quoting), "1. Queue add: title \"\\\", size \\\"big\"");
}

#[test]
fn a_long_value_is_shown_whole() {
    let long = "x".repeat(5_000);
    let list = listed(vec![change("Queue add", &[("title", &long)])]);
    let Block::Facts(facts) = &asking(&ask_of(1), &list)[1] else {
        panic!("no facts");
    };
    assert_eq!(facts.facts[0].value, long);
}

#[test]
fn a_list_that_stopped_says_what_was_made_what_failed_and_what_didnt_run() {
    let blocks = ran(&ChangesRan {
        turn: 1,
        by: "Claude".to_owned(),
        changes: three().changes,
        made: 1,
        why: Some("no card has that id".to_owned()),
        engine: None,
    });
    let [Block::Card(card), Block::Checklist(list)] = blocks.as_slice() else {
        panic!("{blocks:?}");
    };
    assert_eq!(card.badges[0].text, "1 of 3 made");
    let said: Vec<(Tone, &str)> = list
        .checks
        .iter()
        .map(|check| (check.tone, check.detail.as_deref().unwrap_or_default()))
        .collect();
    assert_eq!(
        said,
        [
            (Tone::Ok, "done"),
            (Tone::Bad, "no card has that id"),
            (Tone::Idle, "not run")
        ]
    );
}

#[test]
fn a_list_that_ran_without_the_card_says_what_it_changed() {
    let blocks = ran(&ChangesRan {
        turn: 1,
        by: "Claude".to_owned(),
        changes: three().changes,
        made: 3,
        why: None,
        engine: None,
    });
    let [Block::Card(card), Block::Checklist(list)] = blocks.as_slice() else {
        panic!("{blocks:?}");
    };
    assert_eq!(card.said.as_deref(), Some("made these changes"));
    assert_eq!(
        (&*card.badges[0].text, card.badges[0].tone),
        ("3 of 3 made", Some(Tone::Ok))
    );
    assert_eq!(list.checks.len(), 3);
    assert_eq!(
        list.checks[0].label,
        "Queue move: id \"code-mode\", column \"next\""
    );
    assert!(
        list.checks
            .iter()
            .all(|check| check.tone == Tone::Ok && check.detail.as_deref() == Some("done"))
    );
}
