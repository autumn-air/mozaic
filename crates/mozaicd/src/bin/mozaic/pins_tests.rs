use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::downloads;

const MANIFEST: &str =
    "[[tool]]\nfunction = \"look\"\nreads = true\n\n[[tool]]\nfunction = \"act\"\n";

fn wit(look: &str) -> String {
    format!(
        "package t:tooled@0.1.0;\n\ninterface facts {{\n  record seen {{\n    name: string,\n  }}\n}}\n\ninterface folds {{\n  use facts.{{seen}};\n}}\n\ninterface requests {{\n  /// {look}\n  look: func(name: string) -> result<_, string>;\n  /// Acts.\n  act: func() -> result<_, string>;\n}}\n"
    )
}

fn write_extension(folder: &Path) {
    std::fs::create_dir_all(folder.join("wit")).unwrap();
    std::fs::write(folder.join("wit/tooled.wit"), wit("Looks.")).unwrap();
    std::fs::write(folder.join("mozaic.toml"), MANIFEST).unwrap();
}

fn extension() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    write_extension(dir.path());
    git(dir.path(), &["init", "--quiet"], None).unwrap();
    dir
}

fn download(data: &Path) -> PathBuf {
    let folder = downloads::folder_of(data, "t:tooled");
    write_extension(&folder);
    folder
}

fn confirm(dir: &Path) {
    pin(dir, &definitions(dir, &[]).unwrap()).unwrap();
}

#[test]
fn an_extension_nobody_pinned_holds_nothing_back() {
    assert_eq!(unconfirmed(extension().path(), &[]), None);
}

#[test]
fn a_download_without_a_record_it_can_read_has_every_tool_held_back() {
    let dir = tempfile::tempdir().unwrap();
    let folder = download(dir.path());
    assert_eq!(unconfirmed(&folder, &[]), Some(Unconfirmed::All));
    git(&folder, &["init", "--quiet"], None).unwrap();
    assert_eq!(unconfirmed(&folder, &[]), Some(Unconfirmed::All));
    let now = definitions(&folder, &[]).unwrap();
    assert!(pin(&folder, &now).is_err());
    assert!(!confirmed(&folder, "look", &now["look"]));
    let record = dir.path().join("installed/.records/t-tooled.json");
    std::fs::create_dir_all(record.parent().unwrap()).unwrap();
    std::fs::write(record, "{").unwrap();
    assert_eq!(unconfirmed(&folder, &[]), Some(Unconfirmed::All));
}

#[test]
fn a_downloads_tools_are_confirmed_in_its_record_outside_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = download(dir.path());
    downloads::recorded(&folder, "t:tooled");
    let all = vec!["act".to_owned(), "look".to_owned()];
    assert_eq!(unconfirmed(&folder, &[]), Some(Unconfirmed::Tools(all)));
    confirm(&folder);
    assert_eq!(unconfirmed(&folder, &[]), None);
    assert!(!folder.join(".git").exists());
    std::fs::write(folder.join("wit/tooled.wit"), wit("Sends.")).unwrap();
    assert_eq!(
        unconfirmed(&folder, &[]),
        Some(Unconfirmed::Tools(vec!["look".to_owned()]))
    );
}

#[test]
fn an_extension_whose_folder_is_gone_has_every_tool_held_back() {
    let dir = tempfile::tempdir().unwrap();
    let yours = dir.path().join("extensions/tooled");
    assert_eq!(unconfirmed(&yours, &[]), Some(Unconfirmed::All));
    let theirs = download(dir.path());
    downloads::recorded(&theirs, "t:tooled");
    confirm(&theirs);
    let look = definitions(&theirs, &[]).unwrap()["look"].clone();
    assert!(confirmed(&theirs, "look", &look));
    std::fs::remove_dir_all(&theirs).unwrap();
    assert_eq!(unconfirmed(&theirs, &[]), Some(Unconfirmed::All));
    assert!(!confirmed(&theirs, "look", &look));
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
