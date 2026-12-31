use super::*;
use crate::mozaic_catalog::SavedInput;

fn script() -> SavedScript {
    SavedScript {
        name: "cards_with_no_size".into(),
        description: "Lists queue cards that have no size yet".into(),
        language: "javascript".into(),
        extension: None,
        script: "return 1;".into(),
        uses: vec!["queue_list_items".into(), "queue_add".into()],
        changes: vec!["queue_add".into()],
        inputs: vec![SavedInput {
            name: "stage".into(),
            about: "Which column".into(),
        }],
        by: "Claude".into(),
    }
}

#[test]
fn a_saved_script_is_listed_in_its_own_group_and_opens_its_page() {
    let entry = entry(&script(), false);
    assert_eq!(entry.row.label, "Cards with no size");
    assert_eq!(entry.group.as_deref(), Some("Saved scripts"));
    assert_eq!(entry.key.as_deref(), Some(":script:cards_with_no_size"));
    assert_eq!(entry.tags, ["yours", "scripts"]);
}

#[test]
fn its_page_shows_the_script_and_removing_it_asks_first_and_nothing_runs_it() {
    let blocks = page(&script());
    let drawn = serde_json::to_string(&blocks).unwrap();
    for said in [
        "cards_with_no_size",
        "Queue list items, Queue add (changes things)",
        "stage: Which column",
        "return 1;",
        "Claude",
    ] {
        assert!(drawn.contains(said), "{said} is missing from {drawn}");
    }
    let Some(Block::Header(header)) = blocks.get(1) else {
        panic!("{drawn}");
    };
    assert_eq!(header.primary, None);
    let [remove] = header.actions.as_slice() else {
        panic!("{:?}", header.actions);
    };
    assert_eq!(remove.request, "mozaic:agent/remove-script");
    assert_eq!(remove.strm.as_deref(), Some(mozaic_agent::PACKAGE));
    assert!(remove.confirm.is_some());
    assert!(!drawn.contains("\"Run"), "{drawn}");
}
