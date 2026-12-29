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
