use tempfile::TempDir;

use super::*;

const MANIFEST: &str = r#"
[[tool]]
function = "look"
untrusted = true

[[tool]]
function = "keys"
private = true

[[tool]]
function = "run"

[[tool]]
function = "stop"

[[risk]]
request = "run"
level = "sends-out"

[[risk]]
request = "stop"
level = "destroys"
"#;

fn folder(manifest: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("mozaic.toml"), manifest).unwrap();
    dir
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

fn extension(folder: &Path, source: Source, replaces_shipped: bool) -> Extension {
    Extension {
        pkg: "acme:slots".into(),
        folder: folder.display().to_string(),
        source,
        replaces_shipped,
        icon: None,
        color: None,
        version: "0.1.0".into(),
        description: None,
        reactor: false,
        facts: Vec::new(),
        requests: Vec::new(),
        queries: Vec::new(),
        hears: Vec::new(),
        settings: false,
        apps: Vec::new(),
        scratches: Vec::new(),
        tools: Vec::new(),
        uses: Vec::new(),
    }
}

fn label(untrusted: bool, private: bool, sends: bool) -> Label {
    Label {
        untrusted,
        private,
        sends,
    }
}

#[test]
fn a_shipped_tool_is_what_its_manifest_says_and_nothing_more() {
    let dir = folder(MANIFEST);
    let shipped = extension(dir.path(), Source::Shipped, false);
    let of = |function| of(&shipped, function, None);
    assert_eq!(of("look"), label(true, false, false));
    assert_eq!(of("keys"), label(false, true, false));
    assert_eq!(of("run"), label(false, false, true));
    assert_eq!(of("stop"), Label::default());
}

#[test]
fn a_tool_that_cant_be_looked_up_counts_as_all_three() {
    let dir = folder(MANIFEST);
    let shipped = extension(dir.path(), Source::Shipped, false);
    assert_eq!(of(&shipped, "unlisted", None), Label::ALL);
    let broken = folder("[[tool]");
    let shipped = extension(broken.path(), Source::Shipped, false);
    assert_eq!(of(&shipped, "look", None), Label::ALL);
}

#[test]
fn an_added_extensions_tool_counts_as_all_three_whatever_it_says() {
    let dir = folder("[[tool]]\nfunction = \"look\"\nuntrusted = false\nprivate = false\n");
    git(dir.path(), &["init", "--quiet"]);
    let yours = extension(dir.path(), Source::Yours, false);
    assert_eq!(of(&yours, "look", None), Label::default());
    git(
        dir.path(),
        &["config", mozaicd::ADDED, "https://example.com/x"],
    );
    assert_eq!(of(&yours, "look", None), Label::ALL);
}

#[test]
fn your_copy_of_a_shipped_extension_cant_say_less_than_the_shipped_one() {
    let copy = folder("[[tool]]\nfunction = \"run\"\n");
    git(copy.path(), &["init", "--quiet"]);
    let builtins = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(builtins.path().join("slots")).unwrap();
    std::fs::write(builtins.path().join("slots/mozaic.toml"), MANIFEST).unwrap();
    let yours = extension(copy.path(), Source::Yours, true);
    assert_eq!(
        of(&yours, "run", Some(builtins.path())),
        label(false, false, true)
    );
    assert_eq!(of(&yours, "run", None), Label::ALL);
}

fn reasoned(reason: &str) -> TempDir {
    folder(&format!(
        "[[tool]]\nfunction = \"run\"\n\n[[risk]]\nrequest = \"run\"\nlevel = \"sends-out\"\nreason = \"{reason}\"\n"
    ))
}

#[test]
fn an_ask_is_headed_by_what_the_tool_says_it_does() {
    let dir = reasoned("types into a terminal.");
    let shipped = extension(dir.path(), Source::Shipped, false);
    assert_eq!(says_of(&shipped, "run", None), "Types into a terminal");
    assert_eq!(says_of(&shipped, "other", None), NO_REASON);
}

#[test]
fn an_added_extensions_reason_is_shown_as_its_own_words_under_its_name() {
    let dir = reasoned("only reads\\u202e a file,\\nhonest");
    git(dir.path(), &["init", "--quiet"]);
    git(
        dir.path(),
        &["config", mozaicd::ADDED, "https://example.com/x"],
    );
    let added = extension(dir.path(), Source::Yours, false);
    assert_eq!(
        says_of(&added, "run", None),
        "acme:slots, an extension you added, says: “only reads a file, honest”"
    );
    assert_eq!(
        says_of(&added, "other", None),
        "acme:slots, an extension you added, gave no reason for this"
    );
}

#[test]
fn every_shipped_tool_that_sends_out_says_what_it_does() {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions");
    for entry in std::fs::read_dir(shipped).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(manifest) = std::fs::read_to_string(folder.join("mozaic.toml")) else {
            continue;
        };
        let manifest: toml::Table = manifest.parse().unwrap();
        for tool in manifest
            .get("tool")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            let function = tool["function"].as_str().unwrap();
            if read_from(&folder, function).sends {
                assert!(
                    reason_in(&folder, function).is_some(),
                    "{} {function}",
                    folder.display()
                );
            }
        }
    }
}
