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
    follow(
        &root.join("extensions/notes"),
        &root.join("extensions/notes/wit/notes.wit"),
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
