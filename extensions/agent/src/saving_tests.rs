use super::*;
use crate::mozaic_agent::ScriptInput;
use mozaic_wit_json::U64;

fn script(name: &str, text: &str) -> SavedScript {
    SavedScript {
        name: name.to_owned(),
        description: "Lists cards with no size".to_owned(),
        language: "javascript".to_owned(),
        extension: None,
        script: text.to_owned(),
        uses: vec!["queue_list_items".to_owned()],
        changes: Vec::new(),
        inputs: Vec::new(),
    }
}

fn approved(script: SavedScript) -> ApprovedScript {
    ApprovedScript {
        script,
        by: "Claude".to_owned(),
        at: U64(1),
    }
}

fn refused(script: SavedScript, saved: &[ApprovedScript]) -> String {
    offered("Claude", script, saved).unwrap_err()
}

#[test]
fn a_new_script_is_offered_with_nothing_before_it() {
    let offer = offered("Claude", script("cards_with_no_size", "return 1;"), &[]).unwrap();
    assert_eq!(offer.by, "Claude");
    assert_eq!(offer.before, None);
    assert_eq!(offer.difference, None);
}

#[test]
fn a_change_shows_what_differs_and_keeps_what_is_saved_now() {
    let old = script("cards", "const a = 1;\nreturn a;");
    let new = script("cards", "const a = 2;\nreturn a;");
    let offer = offered("Claude", new, &[approved(old.clone())]).unwrap();
    assert_eq!(offer.before, Some(old));
    let difference = offer.difference.unwrap();
    assert!(difference.contains("-const a = 1;"), "{difference}");
    assert!(difference.contains("+const a = 2;"), "{difference}");
    assert_eq!(changed_lines(&difference), 1);
}

#[test]
fn hidden_characters_are_spelled_out_in_the_difference() {
    let old = script("cards", "return 'ab';");
    let new = script("cards", "return 'a\u{202e}b';\r");
    let offer = offered("Claude", new, &[approved(old)]).unwrap();
    let difference = offer.difference.unwrap();
    assert!(difference.contains("⟨U+202E⟩"), "{difference}");
    assert!(difference.contains("⟨U+000D⟩"), "{difference}");
}

#[test]
fn offering_what_is_already_saved_asks_nothing() {
    let same = script("cards", "return 1;");
    let said = refused(same.clone(), &[approved(same)]);
    assert!(said.contains("already saved"), "{said}");
}

#[test]
fn a_name_is_small_letters_digits_and_underscores_and_not_mozaics_own() {
    for name in [
        "ab",
        "Cards",
        "1cards",
        "cards-now",
        "mozaic_cards",
        &"a".repeat(49),
    ] {
        assert!(
            offered("Claude", script(name, "return 1;"), &[]).is_err(),
            "{name}"
        );
    }
}

#[test]
fn a_script_and_its_words_are_bounded() {
    let mut long = script("cards", &"x".repeat(MOST));
    assert!(refused(long.clone(), &[]).contains("too long"));
    long.script = "return 1;".to_owned();
    long.description = "d".repeat(DESCRIBED + 1);
    assert!(refused(long.clone(), &[]).contains("description"));
    long.description = "two\nlines".to_owned();
    assert!(refused(long.clone(), &[]).contains("description"));
    long.description = "fine".to_owned();
    long.uses = (0..=USED).map(|at| format!("tool_{at}")).collect();
    assert!(refused(long.clone(), &[]).contains("tools"));
    long.uses = Vec::new();
    long.inputs = (0..=INPUTS)
        .map(|at| ScriptInput {
            name: format!("input_{at}"),
            about: "one".to_owned(),
        })
        .collect();
    assert!(refused(long.clone(), &[]).contains("inputs"));
    long.inputs.truncate(1);
    long.changes = vec!["queue_add".to_owned()];
    assert!(refused(long, &[]).contains("uses"));
}

#[test]
fn only_so_many_scripts_are_saved_and_a_saved_one_can_still_change() {
    let saved: Vec<ApprovedScript> = (0..SAVED)
        .map(|at| approved(script(&format!("saved_{at}"), "return 1;")))
        .collect();
    assert!(refused(script("one_more", "return 1;"), &saved).contains("remove one"));
    assert!(offered("Claude", script("saved_0", "return 2;"), &saved).is_ok());
}

#[test]
fn an_answer_saves_only_what_was_offered_and_only_while_nothing_else_changed() {
    let old = script("cards", "return 1;");
    let new = script("cards", "return 2;");
    let offer = offered("Claude", new, &[approved(old.clone())]).unwrap();
    assert_eq!(still(&offer, &[approved(old.clone())]), Ok(()));
    let other = approved(script("cards", "return 3;"));
    assert!(still(&offer, &[other]).unwrap_err().contains("changed"));
    assert!(still(&offer, &[]).unwrap_err().contains("changed"));
}

#[test]
fn the_card_answers_save_or_dont_and_only_save_allows() {
    let kinds: Vec<(String, String)> = options(false)
        .into_iter()
        .map(|option| (option.name, option.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("Save it".to_owned(), "allow_once".to_owned()),
            ("Don't".to_owned(), "reject_once".to_owned())
        ]
    );
    assert_eq!(options(true)[0].name, "Save the change");
}

#[test]
fn the_inbox_says_the_name_what_it_does_and_what_it_uses() {
    let mut offer = offered("Claude", script("cards", "return 1;"), &[]).unwrap();
    offer.script.changes = vec!["queue_list_items".to_owned()];
    assert_eq!(
        told(&offer),
        "Lists cards with no size\nUses: Queue list items (changes things)"
    );
    offer.session_read = Some("web page x, 2 minutes before".to_owned());
    assert!(
        told(&offer).ends_with("This session read untrusted text: web page x, 2 minutes before")
    );
}

#[test]
fn the_ask_is_titled_by_whether_the_name_is_taken() {
    let old = script("cards", "return 1;");
    let new = offered("Claude", script("cards", "return 2;"), &[approved(old)]).unwrap();
    assert_eq!(title(&new), "Change the tool cards");
    let first = offered("Claude", script("cards", "return 1;"), &[]).unwrap();
    assert_eq!(title(&first), "Save cards as a tool");
}
