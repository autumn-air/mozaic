use std::path::{Path, PathBuf};

use crate::common::repo;
use crate::your_extensions::{apart_from_git, bumped, committed, git, written};

const NOTES: &str = "/// Notes.\npackage me:notes@0.1.0;\n\ninterface facts {\n  /// A note you took.\n  record note-taken {\n    text: string,\n  }\n}\n";
const USES_GONE: &str = "interface facts {\n  use me:gone/types@0.1.0.{id};\n";
const PINNED: &str = "pinned: bool";

struct Linted {
    code: Option<i32>,
    said: String,
    failed: String,
}

fn linted(root: &Path, folder: &Path, args: &[&str]) -> Linted {
    let output = apart_from_git(env!("CARGO_BIN_EXE_mozaic"))
        .arg("lint")
        .arg(folder)
        .args(args)
        .env("HOME", root.join("home"))
        .env("MOZAIC_SDK", repo())
        .env("MOZAIC_CONFIG_DIR", root.join("config"))
        .env("MOZAIC_DATA_DIR", root.join("data"))
        .env("MOZAIC_CACHE_DIR", root.join("cache"))
        .output()
        .unwrap();
    Linted {
        code: output.status.code(),
        said: String::from_utf8_lossy(&output.stdout).into_owned(),
        failed: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn clean(linted: &Linted) -> bool {
    linted.code == Some(0) && linted.said.ends_with(" has nothing to fix\n")
}

fn with(version: &str, field: &str) -> String {
    NOTES.replace("@0.1.0;", &format!("@{version};")).replace(
        "    text: string,\n",
        &format!("    text: string,\n    {field},\n"),
    )
}

fn released(root: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = root.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    git(&folder, &["init", "--quiet"]);
    for (file, text) in files {
        written(&folder.join(file), text);
    }
    committed(&folder, "First release");
    git(&folder, &["tag", "v1"]);
    folder
}

fn notes(root: &Path, name: &str, wit: &str) -> PathBuf {
    let stubs = "use crate::me_notes::Upcasters;\n\nimpl Upcasters for Notes {}\n";
    released(
        root,
        name,
        &[("wit/notes.wit", wit), ("src/folds.rs", stubs)],
    )
}

fn then(folder: &Path, file: &str, text: &str) {
    written(&folder.join(file), text);
    committed(folder, "Change it");
}

fn at_package(folder: &Path, file: &str, message: &str) -> String {
    format!("{}:2:1: {message}\n", folder.join(file).display())
}

fn only_uncompared(root: &Path, folder: &Path, why: &str) {
    let linted = linted(root, folder, &["--since", "v1"]);
    let found: Vec<&str> = linted
        .said
        .lines()
        .filter(|line| line.ends_with(" (bump-uncompared)"))
        .collect();
    assert_eq!(linted.code, Some(1), "{}{}", linted.said, linted.failed);
    assert_eq!(found.len(), 1, "{}", linted.said);
    assert!(
        found[0].contains("couldn't compare this with v1: "),
        "{}",
        found[0]
    );
    assert!(found[0].contains(why), "{}", found[0]);
    assert!(!linted.said.contains("(bump)"), "{}", linted.said);
}

#[test]
fn a_change_already_committed_is_found_since_a_release_and_what_it_says_to_do_keeps_the_old_shape()
{
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = notes(root, "notes", NOTES);
    let wit = folder.join("wit/notes.wit");
    then(&folder, "wit/notes.wit", &with("0.1.0", PINNED));
    assert!(clean(&linted(root, &folder, &[])));

    let found = linted(root, &folder, &["--since", "v1"]);
    assert_eq!(found.code, Some(1), "{}", found.failed);
    assert_eq!(
        found.said,
        at_package(
            &folder,
            "wit/notes.wit",
            "`me:notes/note-taken` changed since v1, but me:notes is still 0.1.0, so its events already in the log won't read; keep the WIT from v1 as wit/history/notes@0.1.0.wit, set the package line to 0.2.0, then run mozaic ext bump to add the upcasters (bump)"
        )
    );

    let old = format!("{}\n", git(&folder, &["show", "v1:./wit/notes.wit"]));
    written(&folder.join("wit/history/notes@0.1.0.wit"), &old);
    written(&wit, &with("0.2.0", PINNED));
    let said = bumped(root, &folder);
    assert!(said.contains("Added note_taken_0_1_0"), "{said}");
    let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
    assert_eq!(read("wit/history/notes@0.1.0.wit"), NOTES);
    assert_eq!(read("wit/notes.wit"), with("0.2.0", PINNED));
    assert!(read("src/folds.rs").contains("fn note_taken_0_1_0("));
    assert!(clean(&linted(root, &folder, &["--since", "v1"])));
    committed(&folder, "Bump it");
    assert!(clean(&linted(root, &folder, &["--since", "v1"])));
}

#[test]
fn since_names_any_commit_and_an_only_commit_has_something_to_compare_with() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = notes(root, "notes", NOTES);
    written(&folder.join("wit/notes.wit"), &with("0.1.0", PINNED));
    assert!(clean(&linted(root, &folder, &[])));
    git(&folder, &["branch", "stable"]);
    let commit = git(&folder, &["rev-parse", "HEAD"]);
    for named in ["HEAD", "stable", commit.as_str()] {
        let found = linted(root, &folder, &["--since", named]);
        assert_eq!(found.code, Some(1), "{named}: {}", found.failed);
        assert!(
            found.said.contains(&format!("changed since {named}, but")),
            "{}",
            found.said
        );
    }
    committed(&folder, "Change it");
    then(&folder, "ABOUT.md", "Notes.\n");
    written(&folder.join("wit/notes.wit"), &with("0.1.0", "when: u64"));
    let found = linted(root, &folder, &[]);
    assert!(
        found.said.contains(
            "changed since the last commit, but me:notes is still 0.1.0, so its events already in the log won't read; run mozaic ext bump (bump)"
        ),
        "{}",
        found.said
    );
}

#[test]
fn a_version_that_moved_since_the_release_is_checked_against_what_it_promises() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (name, version, field) in [
        ("bumped", "0.2.0", PINNED),
        ("adds", "0.1.1", "pinned: option<bool>"),
    ] {
        let folder = notes(root, name, NOTES);
        then(&folder, "wit/notes.wit", &with(version, field));
        assert!(clean(&linted(root, &folder, &["--since", "v1"])), "{name}");
    }

    let folder = notes(root, "breaks", NOTES);
    then(&folder, "wit/notes.wit", &with("0.1.1", PINNED));
    assert!(clean(&linted(root, &folder, &[])));
    let found = linted(root, &folder, &["--since", "v1"]);
    assert_eq!(
        found.said,
        at_package(
            &folder,
            "wit/notes.wit",
            "`me:notes/note-taken` changed since v1, so this needs 0.2.0, not 0.1.1; keep the WIT from v1 as wit/history/notes@0.1.0.wit, set the package line to 0.2.0, then run mozaic ext bump to add the upcasters (bump)"
        )
    );
    written(&folder.join("wit/history/notes@0.1.0.wit"), NOTES);
    written(&folder.join("wit/notes.wit"), &with("0.2.0", PINNED));
    assert!(bumped(root, &folder).contains("Added note_taken_0_1_0"));
    assert!(clean(&linted(root, &folder, &["--since", "v1"])));
}

#[test]
fn a_committed_change_that_only_adds_to_a_fact_needs_just_a_patch() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let added = "pinned: option<bool>";
    for (name, released, needed) in [("early", "0.1.0", "0.1.1"), ("stable", "1.4.2", "2.0.0")] {
        let first = NOTES.replace("@0.1.0;", &format!("@{released};"));
        let folder = notes(root, name, &first);
        then(&folder, "wit/notes.wit", &with(released, added));
        let found = linted(root, &folder, &["--since", "v1"]);
        let advice = format!("set the package line to {needed}, then run mozaic ext bump");
        assert!(found.said.contains(&advice), "{}", found.said);
        written(
            &folder.join(format!("wit/history/notes@{released}.wit")),
            &first,
        );
        written(&folder.join("wit/notes.wit"), &with(needed, added));
        let said = bumped(root, &folder);
        assert!(said.contains("Added note_taken_"), "{said}");
        assert!(clean(&linted(root, &folder, &["--since", "v1"])));
    }
}

#[test]
fn an_extension_that_wasnt_there_or_had_another_name_has_nothing_to_compare_with() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let repo = released(root, "repo", &[("README.md", "Extensions.\n")]);
    then(&repo, "notes/wit/notes.wit", NOTES);
    assert!(clean(&linted(
        root,
        &repo.join("notes"),
        &["--since", "v1"]
    )));

    let folder = notes(root, "renamed", NOTES);
    let renamed = with("0.1.0", PINNED).replace("me:notes", "me:jots");
    then(&folder, "wit/notes.wit", &renamed);
    assert!(clean(&linted(root, &folder, &["--since", "v1"])));
}

#[test]
fn what_it_cant_compare_with_a_release_is_a_finding_of_its_own_on_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let gone = NOTES.replace("interface facts {\n", USES_GONE);
    for version in ["0.1.0", "0.1.1"] {
        let folder = notes(root, &format!("gone-{version}"), &gone);
        then(&folder, "wit/notes.wit", &with(version, PINNED));
        assert!(clean(&linted(root, &folder, &[])), "{version}");
        only_uncompared(root, &folder, "me:gone");
    }

    let folder = notes(root, "out-of-range", NOTES);
    let needs = format!("{NOTES}\nworld uses {{\n  import me:gone/facts@0.1.0;\n}}\n");
    written(
        &folder.join("mozaic.toml"),
        "[uses]\n\"me:gone\" = \">=0.1, <0.2\"\n",
    );
    then(&folder, "wit/notes.wit", &needs);
    only_uncompared(root, &folder, "it works with me:gone >=0.1, <0.2");

    let folder = notes(root, "no-version", &NOTES.replace("@0.1.0;", ";"));
    then(&folder, "wit/notes.wit", &with("0.1.0", PINNED));
    only_uncompared(root, &folder, "no versioned package line");

    let folder = notes(root, "earlier", &with("0.2.0", PINNED));
    then(&folder, "wit/notes.wit", NOTES);
    only_uncompared(root, &folder, "me:notes was 0.2.0 there and is 0.1.0 now");

    let folder = notes(root, "moved", NOTES);
    std::fs::remove_file(folder.join("wit/notes.wit")).unwrap();
    then(&folder, "wit/jots.wit", &with("0.1.0", PINNED));
    only_uncompared(root, &folder, "its WIT was wit/notes.wit there");
}

const TALLY: &str = "/// A list.\npackage me:tally@0.1.0;\n\ninterface facts {\n  /// A line was added.\n  record line-added {\n    text: string,\n  }\n}\n";

#[test]
fn a_panel_is_compared_by_the_wit_mozaic_makes_from_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let panel = |name: &str, wit: &str| {
        released(
            root,
            name,
            &[("panel.wit", wit), ("src/panel.rs", "struct Panel;\n")],
        )
    };
    let changed = TALLY.replace(
        "    text: string,\n",
        "    text: string,\n    count: u32,\n",
    );

    let folder = panel("tally", TALLY);
    then(&folder, "ABOUT.md", "A list.\n");
    assert!(clean(&linted(root, &folder, &["--since", "v1"])));
    then(&folder, "panel.wit", &changed);
    assert!(clean(&linted(root, &folder, &[])));
    let found = linted(root, &folder, &["--since", "v1"]);
    assert_eq!(
        found.said,
        at_package(
            &folder,
            "panel.wit",
            "`me:tally/line-added` changed since v1, but me:tally is still 0.1.0, so its events already in the log won't read; a panel has no upcasters, so put it back and add something new beside it, or set the package line to 0.2.0 (bump)"
        )
    );

    let requests = format!("{TALLY}\ninterface requests {{\n}}\n");
    let folder = panel("unreadable", &requests);
    then(&folder, "panel.wit", &changed);
    only_uncompared(root, &folder, "panel.wit declares `interface requests`");

    let folder = panel("grown", TALLY);
    std::fs::remove_file(folder.join("panel.wit")).unwrap();
    std::fs::remove_file(folder.join("src/panel.rs")).unwrap();
    then(&folder, "wit/tally.wit", &changed);
    only_uncompared(root, &folder, "its WIT was panel.wit there");
}

#[test]
fn a_ref_git_doesnt_know_is_an_error_and_not_nothing_to_fix() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = notes(root, "notes", NOTES);
    let refused = |folder: &Path, args: &[&str], why: &str| {
        let linted = linted(root, folder, args);
        assert_eq!(linted.code, Some(2), "{args:?}: {}", linted.said);
        assert_eq!(linted.said, "", "{args:?}");
        assert!(linted.failed.contains(why), "{args:?}: {}", linted.failed);
    };
    for named in ["v9", "-v1", "--all", "^HEAD", "", "HEAD:wit", "v1..HEAD"] {
        let why = format!("`{named}` isn't a commit, tag or branch git knows in ");
        refused(&folder, &["--since", named], &why);
    }
    refused(&folder, &["--since"], "usage: mozaic stop");
    refused(&folder, &["--since", "v1", "v2"], "usage: mozaic stop");
    let bare = root.join("bare");
    written(&bare.join("wit/bare.wit"), NOTES);
    refused(&bare, &["--since", "HEAD"], "needs a git repository");
    refused(
        &root.join("nowhere"),
        &["--since", "HEAD"],
        "nowhere isn't a folder",
    );
}
