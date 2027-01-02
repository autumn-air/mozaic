use std::path::Path;
use std::process::Command;

use super::follow;

const OLD: &str = "package mozaic:notes@0.3.0;

interface facts {
  /// A note.
  record note-added {
    text: string,
  }

  record note-removed {
    id: u32,
  }

  variant facts {
    note-added(note-added),
    note-removed(note-removed),
  }
}
";

fn put(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn got(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap()
}

fn git_init(root: &Path) {
    let mut git = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            git.env_remove(key);
        }
    }
    assert!(
        git.args(["init", "-q"])
            .current_dir(root)
            .status()
            .unwrap()
            .success()
    );
}

fn bumped(root: &Path, current: &str) {
    put(root, "extensions/notes/wit/history/notes@0.3.0.wit", OLD);
    put(
        root,
        "extensions/notes/wit/notes.wit",
        &current.replace("@0.3.0", "@0.4.0"),
    );
}

fn followed(root: &Path) -> String {
    followed_beside(root, None)
}

fn followed_beside(root: &Path, yours: Option<&Path>) -> String {
    follow(
        &root.join("extensions/notes"),
        &root.join("extensions/notes/wit/notes.wit"),
        yours,
    )
    .unwrap()
    .join("\n")
}

fn dependent(named: &str) -> String {
    format!(
        "package mozaic:{named}@0.1.0;\n\ninterface facts {{\n  use mozaic:notes/facts@0.3.0.{{note-removed}};\n}}\n\nworld uses {{\n  import mozaic:notes/facts@0.3.0;\n}}\n"
    )
}

#[test]
fn a_dependent_that_names_nothing_that_changed_has_its_pin_updated() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(
        root,
        &OLD.replace("text: string,", "text: string,\n    by: option<string>,"),
    );
    put(
        root,
        "extensions/reader/wit/reader.wit",
        &dependent("reader"),
    );
    let said = followed(root);
    assert_eq!(
        got(root, "extensions/reader/wit/reader.wit"),
        dependent("reader").replace("notes/facts@0.3.0", "notes/facts@0.4.0")
    );
    assert!(said.contains("extensions/reader/wit/reader.wit"), "{said}");
    assert!(followed(root).is_empty(), "{}", followed(root));
}

#[test]
fn a_patch_sends_nobody_to_check_anything() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    put(root, "extensions/notes/wit/history/notes@0.3.0.wit", OLD);
    let grown = OLD.replace("id: u32,", "id: u32,\n    by: option<string>,");
    let wit = "extensions/notes/wit/notes.wit";
    put(root, wit, &grown.replace("@0.3.0", "@0.3.1"));
    put(
        root,
        "extensions/reader/wit/reader.wit",
        &dependent("reader"),
    );
    put(
        root,
        "extensions/reader/src/lib.rs",
        "use mozaic_notes::NoteRemoved;\nfn heard(_: NoteRemoved) {}\n",
    );
    put(root, "extensions/wide/wit/wide.wit", &dependent("wide"));
    put(root, "extensions/wide/mozaic.toml", &ranges(">=0.3"));
    assert_eq!(followed(root), "");
    assert_eq!(
        got(root, "extensions/reader/wit/reader.wit"),
        dependent("reader")
    );
    put(root, wit, &grown.replace("@0.3.0", "@0.4.0"));
    let said = followed(root);
    assert!(said.contains("names NoteRemoved"), "{said}");
    assert!(said.contains("extensions/wide/mozaic.toml says"), "{said}");
}

const READER: &str = "extensions/reader/wit/reader.wit";
const READERS_RANGES: &str = "extensions/reader/mozaic.toml";

fn ranges(range: &str) -> String {
    format!("# what it reads\n[uses]\n\"mozaic:notes\" = \"{range}\"\n")
}

fn beside_a_range(range: &str, wit: &str, notes: &str) -> String {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(root, notes);
    put(root, READER, wit);
    put(root, READERS_RANGES, &ranges(range));
    put(
        root,
        "extensions/reader/src/lib.rs",
        "use mozaic_notes::NoteAdded;\nfn heard(_: NoteAdded) {}\n",
    );
    let said = followed(root);
    assert_eq!(got(root, READER), wit);
    assert_eq!(got(root, READERS_RANGES), ranges(range));
    said
}

#[test]
fn a_range_the_new_version_is_out_of_is_named_and_neither_it_nor_the_pin_is_edited() {
    let said = |wit: &str, notes: &str| beside_a_range(">=0.3, <0.4", wit, notes);
    let out = "extensions/reader/mozaic.toml says it works with mozaic:notes >=0.3, <0.4, so beside 0.4.0 it's turned off. Check it against 0.4.0, then widen the range.";
    assert_eq!(said(&dependent("reader"), OLD), out);
    assert_eq!(
        said(
            &dependent("reader"),
            &OLD.replace("id: u32,", "id: string,")
        ),
        format!("{out}\n  extensions/reader/wit/reader.wit:4 names note-removed")
    );
    let unnamed = "package mozaic:reader@0.1.0;\n";
    assert_eq!(said(unnamed, OLD), out);
    let optional = dependent("reader").replace("world uses", "world optional");
    assert_eq!(
        said(&optional, OLD),
        out.replace("it's turned off", "parts that use it may not work")
    );
}

#[test]
fn a_range_that_takes_in_the_new_version_is_named_only_when_its_extension_names_what_changed() {
    let said = |notes: &str| beside_a_range(">=0.3, <0.5", &dependent("reader"), notes);
    assert_eq!(said(OLD), "");
    let changed = OLD
        .replace("id: u32,", "id: string,")
        .replace("text: string,", "text: u32,");
    assert_eq!(
        said(&changed),
        "extensions/reader/mozaic.toml says it works with mozaic:notes >=0.3, <0.5, which takes in 0.4.0, but it names what changed. Check these:\n  extensions/reader/wit/reader.wit:4 names note-removed\n  extensions/reader/src/lib.rs:1 names NoteAdded"
    );
}

#[test]
fn a_range_is_named_once_for_an_extension_with_two_wit_files() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(root, &OLD.replace("id: u32,", "id: string,"));
    put(root, READERS_RANGES, &ranges("0.3"));
    put(root, READER, &dependent("reader"));
    put(
        root,
        "extensions/reader/wit/second.wit",
        &dependent("second"),
    );
    let said = followed(root);
    assert_eq!(said.matches("says it works with").count(), 1, "{said}");
    for file in ["reader.wit:4", "second.wit:4"] {
        assert_eq!(said.matches(file).count(), 1, "{said}");
    }
}

#[test]
fn a_range_on_another_package_leaves_the_pin_to_be_updated() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(root, OLD);
    put(root, READER, &dependent("reader"));
    put(
        root,
        READERS_RANGES,
        "[uses]\nmozaic = \">=0.2\"\n\"mozaic:agent\" = \"0.13\"\n",
    );
    followed(root);
    assert!(got(root, READER).contains("@0.4.0"));
}

#[test]
fn a_pin_beside_ranges_that_cant_be_read_is_left_and_named() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(root, OLD);
    put(root, READER, &dependent("reader"));
    put(root, READERS_RANGES, &ranges("0.3+"));
    assert_eq!(
        followed(root),
        "extensions/reader/wit/reader.wit depends on mozaic:notes, but its ranges can't be read, so its pin is left as it is: mozaic.toml's [uses]: \"mozaic:notes\" = \"0.3+\" isn't a range of versions, such as \">=0.13, <0.15\""
    );
    assert_eq!(got(root, READER), dependent("reader"));
}

#[test]
fn ranges_in_your_extensions_outside_the_checkout_are_listed_and_never_edited() {
    let around = tempfile::tempdir().unwrap();
    let base = around.path().canonicalize().unwrap();
    let (root, yours) = (base.join("checkout"), base.join("yours"));
    std::fs::create_dir_all(&root).unwrap();
    git_init(&root);
    bumped(&root, OLD);
    for (name, range) in [
        ("closed", ">=0.3, <0.4"),
        ("open", ">=0.3"),
        ("older", "0.2"),
    ] {
        put(&yours, &format!("{name}/wit/{name}.wit"), &dependent(name));
        put(&yours, &format!("{name}/mozaic.toml"), &ranges(range));
    }
    put(&yours, "panel/panel.wit", &dependent("panel"));
    put(&yours, "panel/mozaic.toml", &ranges("0.3"));
    let listed = |name: &str, range: &str| {
        format!(
            "{}:3 says it works with mozaic:notes {range}, outside this checkout, so it isn't edited.",
            yours.join(name).join("mozaic.toml").display()
        )
    };
    assert_eq!(
        followed_beside(&root, Some(&yours)),
        [listed("closed", ">=0.3, <0.4"), listed("panel", "0.3")].join("\n")
    );
    assert_eq!(got(&yours, "closed/wit/closed.wit"), dependent("closed"));
    assert_eq!(got(&yours, "closed/mozaic.toml"), ranges(">=0.3, <0.4"));
}

#[test]
fn a_dependent_whose_wit_uses_a_changed_record_is_only_named() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(root, &OLD.replace("id: u32,", "id: string,"));
    put(
        root,
        "extensions/reader/wit/reader.wit",
        &dependent("reader"),
    );
    let said = followed(root);
    assert_eq!(
        got(root, "extensions/reader/wit/reader.wit"),
        dependent("reader")
    );
    assert!(
        said.contains("extensions/reader/wit/reader.wit:4") && said.contains("note-removed"),
        "{said}"
    );
}

#[test]
fn a_dependent_whose_code_names_a_changed_record_is_only_named() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(
        root,
        &OLD.replace("text: string,", "text: string,\n    by: option<string>,"),
    );
    put(
        root,
        "extensions/reader/wit/reader.wit",
        &dependent("reader"),
    );
    put(
        root,
        "extensions/reader/src/lib.rs",
        "use mozaic_notes::NoteAdded;\nfn heard(_: NoteAdded) {}\n",
    );
    let said = followed(root);
    assert_eq!(
        got(root, "extensions/reader/wit/reader.wit"),
        dependent("reader")
    );
    assert!(
        said.contains("extensions/reader/src/lib.rs:1") && said.contains("NoteAdded"),
        "{said}"
    );
}

#[test]
fn a_record_that_holds_a_changed_one_counts_as_changed() {
    let old = "record inner { a: u32 }\nrecord outer { held: list<inner> }\n";
    let new = "record inner { a: string }\nrecord outer { held: list<inner> }\n";
    let changed = super::changed(old, new);
    assert!(
        changed.contains("inner") && changed.contains("outer"),
        "{changed:?}"
    );
    assert!(super::changed(old, &format!("/// Said.\n{old}record more {{ b: u32 }}\n")).is_empty());
}

#[test]
fn files_outside_the_checkout_and_ignored_ones_are_never_touched() {
    let around = tempfile::tempdir().unwrap();
    let root = around.path().join("checkout");
    std::fs::create_dir(&root).unwrap();
    git_init(&root);
    bumped(&root, OLD);
    put(
        around.path(),
        "outside/wit/outside.wit",
        &dependent("outside"),
    );
    put(&root, ".gitignore", "built/\n");
    put(&root, "built/wit/built.wit", &dependent("built"));
    std::fs::create_dir_all(root.join("extensions/linked/wit")).unwrap();
    std::os::unix::fs::symlink(
        around.path().join("outside/wit/outside.wit"),
        root.join("extensions/linked/wit/linked.wit"),
    )
    .unwrap();
    std::os::unix::fs::symlink(around.path().join("outside"), root.join("extensions/whole"))
        .unwrap();
    followed(&root);
    assert_eq!(
        got(around.path(), "outside/wit/outside.wit"),
        dependent("outside")
    );
    assert_eq!(got(&root, "built/wit/built.wit"), dependent("built"));
}

#[test]
fn a_pin_that_already_accepted_neither_version_is_left_and_named() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    git_init(root);
    bumped(root, OLD);
    let stale = dependent("reader").replace("@0.3.0", "@0.2.0");
    put(root, "extensions/reader/wit/reader.wit", &stale);
    let said = followed(root);
    assert_eq!(got(root, "extensions/reader/wit/reader.wit"), stale);
    assert!(said.contains("0.2.0"), "{said}");
}

#[test]
fn without_a_git_checkout_dependents_beside_it_are_only_named() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    bumped(root, OLD);
    put(
        root,
        "extensions/reader/wit/reader.wit",
        &dependent("reader"),
    );
    let said = followed(root);
    assert_eq!(
        got(root, "extensions/reader/wit/reader.wit"),
        dependent("reader")
    );
    assert!(said.contains("reader.wit"), "{said}");
}

#[test]
fn dependents_in_your_extensions_outside_the_checkout_are_listed_and_never_edited() {
    let around = tempfile::tempdir().unwrap();
    let base = around.path().canonicalize().unwrap();
    let root = base.join("checkout");
    let yours = base.join("yours");
    std::fs::create_dir_all(&root).unwrap();
    git_init(&root);
    bumped(&root, OLD);
    put(&yours, "mine/wit/mine.wit", &dependent("mine"));
    put(
        &yours,
        "ahead/wit/ahead.wit",
        &dependent("ahead").replace("@0.3.0", "@0.4.0"),
    );
    put(
        &yours,
        "stale/wit/stale.wit",
        &dependent("stale").replace("@0.3.0", "@0.2.0"),
    );
    put(&base, "elsewhere/wit/linked.wit", &dependent("linked"));
    std::os::unix::fs::symlink(base.join("elsewhere"), yours.join("linked")).unwrap();
    put(
        &root,
        "extensions/within/wit/within.wit",
        &dependent("within"),
    );
    std::os::unix::fs::symlink(root.join("extensions/within"), yours.join("within")).unwrap();

    let said = followed_beside(&root, Some(&yours));
    for (file, lines) in [
        ("yours/mine/wit/mine.wit", [4, 8]),
        ("elsewhere/wit/linked.wit", [4, 8]),
    ] {
        for line in lines {
            let listed = format!(
                "{}:{line} pins mozaic:notes@0.3.0",
                base.join(file).display()
            );
            assert!(said.contains(&listed), "{listed}\n{said}");
        }
    }
    assert!(!said.contains("ahead.wit"), "{said}");
    assert!(!said.contains("stale.wit"), "{said}");
    assert_eq!(said.matches("within.wit").count(), 1, "{said}");
    assert_eq!(got(&yours, "mine/wit/mine.wit"), dependent("mine"));
    assert_eq!(got(&base, "elsewhere/wit/linked.wit"), dependent("linked"));
}
