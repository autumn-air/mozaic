use mozaic_queue::{Add, ListItems, Move, MoveCard, Newcomer, Next, Show, Size, Stage, Update};
use mozaic_test::Rig;
use mozaic_wit_json::WitResult;

const STREAM: &str = "mozaic:queue";

fn newcomer(title: &str) -> Newcomer {
    Newcomer {
        title: title.to_owned(),
        summary: Some("What it is.".to_owned()),
        said: Some("Please".to_owned()),
        asked: Some("2026-12-09".to_owned()),
        project: Some("/work/mozaic".to_owned()),
        stage: None,
        size: None,
        restarts: None,
        numbers: None,
        brief: None,
        sketch: None,
        origin: None,
        note: None,
        question: None,
        touches: Vec::new(),
    }
}

fn update(id: &str) -> Update {
    Update {
        id: id.to_owned(),
        stage: None,
        size: None,
        restarts: None,
        numbers: None,
        brief: None,
        sketch: None,
        note: None,
        question: None,
        said: None,
        summary: None,
    }
}

fn added(rig: &Rig, titles: &[&str]) -> Vec<String> {
    let items = titles.iter().map(|title| newcomer(title)).collect();
    match rig.request(STREAM, &Add { items }) {
        WitResult::Ok { value } => value,
        WitResult::Err { value } => panic!("add refused: {value}"),
    }
}

fn ids(rig: &Rig, stage: Option<Stage>) -> Vec<String> {
    rig.query(STREAM, &ListItems { stage })
        .into_iter()
        .map(|item| item.id)
        .collect()
}

#[test]
fn a_list_of_items_is_added_at_once_as_ideas_with_their_own_ids() {
    let rig = Rig::new(&["extensions/queue"]);
    let made = added(&rig, &["Fix the links", "Fix the links", "Link colors"]);
    assert_eq!(made, ["fix-the-links", "fix-the-links-2", "link-colors"]);
    let items = rig.query(
        STREAM,
        &ListItems {
            stage: Some(Stage::Idea),
        },
    );
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].said.as_deref(), Some("Please"));
    assert_eq!(items[0].summary.as_deref(), Some("What it is."));
    assert_eq!(items[0].project.as_deref(), Some("/work/mozaic"));
}

#[test]
fn an_item_with_no_title_or_an_empty_list_is_refused() {
    let rig = Rig::new(&["extensions/queue"]);
    assert!(matches!(
        rig.request(STREAM, &Add { items: Vec::new() }),
        WitResult::Err { .. }
    ));
    assert!(matches!(
        rig.request(
            STREAM,
            &Add {
                items: vec![newcomer("  ")]
            }
        ),
        WitResult::Err { .. }
    ));
}

#[test]
fn update_changes_parts_and_a_new_stage_goes_to_the_end_of_its_column() {
    let rig = Rig::new(&["extensions/queue"]);
    added(&rig, &["One", "Two"]);
    let mut change = update("one");
    change.size = Some(Size::M);
    change.numbers = Some("D520".to_owned());
    change.note = Some("Started".to_owned());
    change.stage = Some(Stage::Next);
    change.said = Some("Make it so".to_owned());
    change.summary = Some("What it is now.".to_owned());
    assert!(matches!(rig.request(STREAM, &change), WitResult::Ok { .. }));
    let mut other = update("two");
    other.stage = Some(Stage::Next);
    rig.request(STREAM, &other);
    let one = rig.query(
        STREAM,
        &ListItems {
            stage: Some(Stage::Next),
        },
    );
    assert_eq!(one[0].id, "one");
    assert_eq!(one[0].numbers.as_deref(), Some("D520"));
    assert_eq!(one[0].size, Some(Size::M));
    assert_eq!(one[0].said.as_deref(), Some("Make it so"));
    assert_eq!(one[0].summary.as_deref(), Some("What it is now."));
    assert_eq!(ids(&rig, Some(Stage::Next)), ["one", "two"]);
    assert!(matches!(
        rig.request(STREAM, &update("missing")),
        WitResult::Err { .. }
    ));
    let mut missing = update("missing");
    missing.note = Some("x".to_owned());
    assert!(matches!(
        rig.request(STREAM, &missing),
        WitResult::Err { .. }
    ));
}

#[test]
fn move_sets_a_place_and_moving_to_dropped_drops() {
    let rig = Rig::new(&["extensions/queue"]);
    added(&rig, &["A", "B", "C"]);
    for id in ["a", "b", "c"] {
        rig.request(
            STREAM,
            &Move {
                id: id.to_owned(),
                stage: Stage::Next,
                place: None,
            },
        );
    }
    rig.request(
        STREAM,
        &Move {
            id: "c".to_owned(),
            stage: Stage::Next,
            place: Some(0),
        },
    );
    assert_eq!(ids(&rig, Some(Stage::Next)), ["c", "a", "b"]);
    rig.request(
        STREAM,
        &Move {
            id: "a".to_owned(),
            stage: Stage::Dropped,
            place: None,
        },
    );
    assert_eq!(ids(&rig, Some(Stage::Next)), ["c", "b"]);
    assert_eq!(ids(&rig, Some(Stage::Dropped)), ["a"]);
    assert!(matches!(
        rig.request(
            STREAM,
            &Move {
                id: "zzz".to_owned(),
                stage: Stage::Next,
                place: None
            },
        ),
        WitResult::Err { .. }
    ));
}

#[test]
fn next_answers_the_first_up_next_item_that_fits_the_lane() {
    let rig = Rig::new(&["extensions/queue"]);
    let mut big = newcomer("Big");
    big.stage = Some(Stage::Next);
    big.size = Some(Size::L);
    let mut small = newcomer("Small");
    small.stage = Some(Stage::Next);
    small.size = Some(Size::S);
    small.touches = vec!["agent".to_owned()];
    rig.request(
        STREAM,
        &Add {
            items: vec![big, small],
        },
    );
    let fits = |size, avoid: &[&str]| {
        rig.query(
            STREAM,
            &Next {
                size,
                avoid: avoid.iter().map(|each| (*each).to_owned()).collect(),
            },
        )
        .map(|item| item.id)
    };
    assert_eq!(fits(Size::L, &[]).as_deref(), Some("big"));
    assert_eq!(fits(Size::M, &[]).as_deref(), Some("small"));
    assert_eq!(fits(Size::M, &["agent"]), None);
}

fn dragged(card: &str, column: &str, before: Option<&str>) -> MoveCard {
    MoveCard {
        card: card.to_owned(),
        column: column.to_owned(),
        before: before.map(str::to_owned),
    }
}

#[test]
fn a_dragged_card_sets_your_order_and_a_drop_where_claude_works_is_refused() {
    let rig = Rig::new(&["extensions/queue"]);
    added(&rig, &["A", "B", "C"]);
    for id in ["a", "b", "c"] {
        let queued = dragged(id, "next", None);
        assert!(matches!(rig.request(STREAM, &queued), WitResult::Ok { .. }));
    }
    assert_eq!(ids(&rig, Some(Stage::Next)), ["a", "b", "c"]);
    rig.request(STREAM, &dragged("c", "next", Some("a")));
    assert_eq!(ids(&rig, Some(Stage::Next)), ["c", "a", "b"]);
    rig.request(STREAM, &dragged("c", "next", None));
    assert_eq!(ids(&rig, Some(Stage::Next)), ["a", "b", "c"]);
    let refused = rig.request(STREAM, &dragged("a", "building", None));
    let WitResult::Err { value } = refused else {
        panic!("a drop into Building was accepted");
    };
    assert!(value.starts_with("Claude moves cards into"));
    assert_eq!(ids(&rig, Some(Stage::Next)), ["a", "b", "c"]);
    rig.request(STREAM, &dragged("b", "idea", None));
    assert_eq!(ids(&rig, Some(Stage::Idea)), ["b"]);
}

#[test]
fn showing_an_item_is_remembered_for_the_app() {
    let rig = Rig::new(&["extensions/queue"]);
    added(&rig, &["A"]);
    let shown = Show {
        id: Some("a".to_owned()),
    };
    assert!(matches!(rig.request(STREAM, &shown), WitResult::Ok { .. }));
}
