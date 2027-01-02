use std::path::Path;
use std::process::Command;

use super::*;

fn manifest(language: &str) -> String {
    format!(
        "[[script-engine]]\nlanguage = \"{language}\"\nfile = \"engine.wasm\"\ndescription = \"One call a line.\"\n"
    )
}

fn extension(root: &Path, name: &str, language: &str, added: bool) -> Found {
    let folder = root.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("mozaic.toml"), manifest(language)).unwrap();
    std::fs::write(folder.join("engine.wasm"), name).unwrap();
    Found {
        package: format!("me:{name}"),
        folder,
        added,
    }
}

fn git(folder: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.arg("-C").arg(folder).args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    assert!(command.status().unwrap().success());
}

fn confirm(found: &Found) {
    let manifest = std::fs::read_to_string(found.folder.join("mozaic.toml"))
        .unwrap()
        .parse()
        .unwrap();
    crate::pins::pin(
        &found.folder,
        &crate::engines::definitions(&found.folder, &manifest),
    )
    .unwrap();
}

fn languages(declared: &[Declared]) -> Vec<&str> {
    offered(declared)
        .iter()
        .map(|one| one.row.language.as_str())
        .collect()
}

fn why_not(declared: &[Declared], language: &str) -> String {
    pick(declared, language).unwrap_err()
}

#[test]
fn your_own_extensions_engine_is_offered_and_read() {
    let dir = tempfile::tempdir().unwrap();
    let found = declared(&[extension(dir.path(), "lines", "lines", false)]);
    assert_eq!(languages(&found), ["lines"]);
    let (engine, wasm) = pick(&found, "lines").unwrap();
    assert_eq!(wasm, b"lines");
    assert_eq!(engine.said(), "the lines engine from me:lines");
}

#[test]
fn an_unknown_language_says_which_exist() {
    let dir = tempfile::tempdir().unwrap();
    let found = declared(&[extension(dir.path(), "lines", "lines", false)]);
    assert_eq!(
        why_not(&found, "python"),
        "there's no script engine for python. The languages now are javascript and lines"
    );
    assert_eq!(
        why_not(&[], "python"),
        "there's no script engine for python. The only language now is javascript"
    );
}

#[test]
fn a_language_two_extensions_offer_names_both_and_is_offered_by_neither() {
    let dir = tempfile::tempdir().unwrap();
    let found = declared(&[
        extension(dir.path(), "one", "lines", false),
        extension(dir.path(), "two", "lines", false),
    ]);
    assert_eq!(languages(&found), Vec::<&str>::new());
    assert_eq!(
        why_not(&found, "lines"),
        "a script can't be run as lines, as me:one and me:two both offer it"
    );
}

#[test]
fn an_added_extensions_engine_waits_to_be_confirmed_and_again_when_it_changes() {
    let dir = tempfile::tempdir().unwrap();
    let theirs = extension(dir.path(), "theirs", "lines", true);
    git(&theirs.folder, &["init", "--quiet"]);
    let waiting = "the lines engine from me:theirs isn't confirmed, so nothing runs on it. The person can read it and confirm it with `mozaic ext tools theirs` in a terminal of their own";
    let found = declared(std::slice::from_ref(&theirs));
    assert_eq!(languages(&found), Vec::<&str>::new());
    assert_eq!(why_not(&found, "lines"), waiting);
    confirm(&theirs);
    assert_eq!(languages(&found), ["lines"]);
    assert_eq!(pick(&found, "lines").unwrap().1, b"theirs");
    std::fs::write(theirs.folder.join("engine.wasm"), "changed").unwrap();
    assert_eq!(why_not(&found, "lines"), waiting);
}

#[test]
fn a_downloads_engine_is_confirmed_by_its_whole_package_beside_yours_of_that_name() {
    let dir = tempfile::tempdir().unwrap();
    let yours = extension(&dir.path().join("extensions"), "git", "ours", true);
    let theirs = Found {
        package: "kim:git".to_owned(),
        ..extension(&dir.path().join("installed"), "kim-git", "theirs", true)
    };
    git(&yours.folder, &["init", "--quiet"]);
    let found = declared(&[yours, theirs.clone()]);
    let command = |language| {
        let why = why_not(&found, language);
        why.split('`').nth(1).unwrap().to_owned()
    };
    assert_eq!(command("ours"), "mozaic ext tools git");
    assert_eq!(command("theirs"), "mozaic ext tools kim:git");
    crate::downloads::recorded(&theirs.folder, "kim:git");
    assert_eq!(languages(&found), Vec::<&str>::new());
    confirm(&theirs);
    assert_eq!(languages(&found), ["theirs"]);
}

#[test]
fn an_unconfirmed_engine_doesnt_take_a_language_from_yours() {
    let dir = tempfile::tempdir().unwrap();
    let theirs = extension(dir.path(), "theirs", "lines", true);
    git(&theirs.folder, &["init", "--quiet"]);
    let yours = extension(dir.path(), "yours", "lines", false);
    let found = declared(&[theirs, yours]);
    assert_eq!(pick(&found, "lines").unwrap().1, b"yours");
}

#[test]
fn a_missing_file_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let yours = extension(dir.path(), "lines", "lines", false);
    std::fs::remove_file(yours.folder.join("engine.wasm")).unwrap();
    let found = declared(&[yours]);
    assert_eq!(languages(&found), Vec::<&str>::new());
    let why = why_not(&found, "lines");
    assert!(
        why.starts_with("the lines engine from me:lines can't run: reading engine.wasm: "),
        "{why}"
    );
}
