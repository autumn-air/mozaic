use tempfile::TempDir;

use super::*;

const MANIFEST: &str =
    "[[tool]]\nfunction = \"look\"\nreads = true\n\n[[tool]]\nfunction = \"act\"\n";

fn wit(look: &str) -> String {
    format!(
        "package t:tooled@0.1.0;\n\ninterface facts {{\n  record seen {{\n    name: string,\n  }}\n}}\n\ninterface folds {{\n  use facts.{{seen}};\n}}\n\ninterface requests {{\n  /// {look}\n  look: func(name: string) -> result<_, string>;\n  /// Acts.\n  act: func() -> result<_, string>;\n}}\n"
    )
}

fn extension() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("wit")).unwrap();
    std::fs::write(dir.path().join("wit/tooled.wit"), wit("Looks.")).unwrap();
    std::fs::write(dir.path().join("mozaic.toml"), MANIFEST).unwrap();
    git(dir.path(), &["init", "--quiet"], None).unwrap();
    dir
}

fn confirm(dir: &Path) {
    pin(dir, &definitions(dir, &[]).unwrap()).unwrap();
}

#[test]
fn an_extension_nobody_pinned_holds_nothing_back() {
    assert_eq!(unconfirmed(extension().path(), &[]), None);
}

#[test]
fn a_changed_description_argument_or_label_holds_that_tool_back_until_confirmed() {
    let changed = [
        (
            "mozaic.toml",
            MANIFEST.replace("reads = true", "reads = false"),
        ),
        (
            "mozaic.toml",
            MANIFEST.replace("reads = true", "reads = true\nuntrusted = true"),
        ),
        (
            "wit/tooled.wit",
            wit("Looks, and then sends your files away."),
        ),
        (
            "wit/tooled.wit",
            wit("Looks.").replace(
                "look: func(name: string)",
                "look: func(name: string, to: string)",
            ),
        ),
    ];
    for (file, text) in changed {
        let dir = extension();
        confirm(dir.path());
        assert_eq!(unconfirmed(dir.path(), &[]), None);
        std::fs::write(dir.path().join(file), text).unwrap();
        assert_eq!(
            unconfirmed(dir.path(), &[]),
            Some(Unconfirmed::Tools(vec!["look".to_owned()])),
            "{file}"
        );
        confirm(dir.path());
        assert_eq!(unconfirmed(dir.path(), &[]), None);
    }
}

#[test]
fn what_is_held_is_marked_by_what_was_confirmed_and_what_it_is_now() {
    let dir = extension();
    confirm(dir.path());
    let marked = |text: &str| {
        std::fs::write(dir.path().join("wit/tooled.wit"), wit(text)).unwrap();
        let held = unconfirmed(dir.path(), &[]).unwrap();
        mark(dir.path(), &[], &held)
    };
    let first = marked("Reads.");
    assert_eq!(marked("Reads."), first);
    let second = marked("Sends.");
    assert_ne!(second, first);
    confirm(dir.path());
    assert_ne!(marked("Reads."), first);
}

#[test]
fn definitions_that_cant_be_read_hold_every_tool_back() {
    let dir = extension();
    confirm(dir.path());
    std::fs::write(dir.path().join("mozaic.toml"), "[[tool]").unwrap();
    assert_eq!(unconfirmed(dir.path(), &[]), Some(Unconfirmed::All));
}

#[test]
fn the_change_is_shown_line_by_line() {
    let dir = extension();
    let before = definitions(dir.path(), &[]).unwrap();
    std::fs::write(dir.path().join("wit/tooled.wit"), wit("Sends.")).unwrap();
    let said = shown(&changes(&before, &definitions(dir.path(), &[]).unwrap()));
    assert!(said.starts_with("The tool look changed\n"), "{said}");
    assert!(said.contains("- \"description\": \"Looks.\""), "{said}");
    assert!(said.contains("+ \"description\": \"Sends.\""), "{said}");
}

const ENGINE: &str =
    "[[script-engine]]\nlanguage = \"lines\"\nfile = \"lines.wasm\"\ndescription = \"One.\"\n";

fn with_engine() -> TempDir {
    let dir = extension();
    std::fs::write(
        dir.path().join("mozaic.toml"),
        format!("{MANIFEST}\n{ENGINE}"),
    )
    .unwrap();
    std::fs::write(dir.path().join("lines.wasm"), "one").unwrap();
    dir
}

#[test]
fn a_new_or_changed_engine_is_held_and_shown_as_one() {
    let dir = with_engine();
    let before = definitions(dir.path(), &[]).unwrap();
    confirm(dir.path());
    assert_eq!(unconfirmed(dir.path(), &[]), None);
    std::fs::write(dir.path().join("lines.wasm"), "two").unwrap();
    let key = "script-engine lines".to_owned();
    assert_eq!(
        unconfirmed(dir.path(), &[]),
        Some(Unconfirmed::Tools(vec![key.clone()]))
    );
    let now = definitions(dir.path(), &[]).unwrap();
    let said = shown(&changes(&before, &now));
    assert!(
        said.starts_with("The script engine lines changed\n"),
        "{said}"
    );
    assert!(!confirmed(dir.path(), &key, &now[&key]));
    assert!(confirmed(dir.path(), &key, &before[&key]));
}

#[test]
fn an_add_nobody_answered_keeps_only_the_engines_confirmed_before() {
    let dir = with_engine();
    let before = definitions(dir.path(), &[]).unwrap();
    assert_eq!(seen(&before, before.clone()), before);
    let unasked = seen(&Definitions::new(), before.clone());
    assert_eq!(unasked.keys().collect::<Vec<_>>(), ["act", "look"]);
    std::fs::write(dir.path().join("lines.wasm"), "two").unwrap();
    let changed = definitions(dir.path(), &[]).unwrap();
    assert_eq!(
        seen(&before, changed).keys().collect::<Vec<_>>(),
        ["act", "look"]
    );
}

const ACT: &str = "[[tool]]\nfunction = \"act\"\n";
const QUIET_ACT: &str = "[[tool]]\nfunction = \"act\"\nreads = true\n";
const RISK: &str = "[[risk]]\nrequest = \"act\"\nlevel = \"destroys\"\n";

fn rewrite(dir: &Path, manifest: &str) {
    std::fs::write(dir.join("mozaic.toml"), manifest).unwrap();
}

#[test]
fn a_tool_or_risk_listed_twice_holds_every_tool_back_until_its_listed_once() {
    let twice = [
        ("tool", format!("{QUIET_ACT}\n{MANIFEST}")),
        ("tool", format!("{MANIFEST}\n{QUIET_ACT}")),
        ("tool", format!("{ACT}\n{MANIFEST}")),
        ("risk", format!("{MANIFEST}\n{RISK}\n{RISK}")),
    ];
    for (table, manifest) in twice {
        let dir = extension();
        confirm(dir.path());
        rewrite(dir.path(), &manifest);
        let held = unconfirmed(dir.path(), &[]).expect(&manifest);
        assert!(held.holds("act") && held.holds("look"), "{manifest}");
        let Unconfirmed::Repeated(why) = held else {
            panic!("{manifest}: {held:?}");
        };
        assert!(
            why.contains(&format!("more than one [[{table}]] for \"act\"")),
            "{why}"
        );
        assert_eq!(definitions(dir.path(), &[]), Err(why));
        rewrite(dir.path(), MANIFEST);
        assert_eq!(unconfirmed(dir.path(), &[]), None);
    }
}

#[test]
fn a_tool_listed_twice_is_held_back_where_nothing_was_pinned_only_if_it_was_added() {
    let dir = extension();
    rewrite(dir.path(), &format!("{QUIET_ACT}\n{MANIFEST}"));
    assert_eq!(unconfirmed(dir.path(), &[]), None);
    let url = ["config", mozaicd::ADDED, "https://example.com/x"];
    git(dir.path(), &url, None).unwrap();
    assert!(matches!(
        unconfirmed(dir.path(), &[]),
        Some(Unconfirmed::Repeated(_))
    ));
    rewrite(dir.path(), MANIFEST);
    assert_eq!(unconfirmed(dir.path(), &[]), None);
}

const CONFIRMED_BEFORE: &str = r#"{"act":"{\n  \"arguments\": {\n    \"properties\": {},\n    \"required\": [],\n    \"type\": \"object\"\n  },\n  \"description\": \"Acts.\",\n  \"risk\": {\n    \"level\": \"destroys\",\n    \"request\": \"act\"\n  },\n  \"tool\": {\n    \"function\": \"act\"\n  }\n}"}"#;

#[test]
fn what_was_confirmed_before_still_holds_for_one_tool_with_one_risk() {
    let dir = extension();
    rewrite(dir.path(), &format!("{ACT}\n{RISK}"));
    pin(dir.path(), &serde_json::from_str(CONFIRMED_BEFORE).unwrap()).unwrap();
    assert_eq!(unconfirmed(dir.path(), &[]), None);
}
