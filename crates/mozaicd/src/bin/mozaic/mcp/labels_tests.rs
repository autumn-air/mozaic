use std::process::Command;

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
fn a_downloads_word_about_its_own_tools_isnt_taken() {
    let dir = tempfile::tempdir().unwrap();
    let theirs = dir.path().join("installed/acme-slots");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("mozaic.toml"), LEVELS).unwrap();
    let download = extension(&theirs, Source::Yours, false);
    for vouched in [false, true] {
        if vouched {
            git(&theirs, &["init", "--quiet"]);
        }
        assert_eq!(of(&download, "look", None), Label::ALL);
        assert_eq!(level_in(&download, "tidy", None), Level::Added);
        assert_eq!(
            says_of(&download, "peek", None),
            "acme:slots, an extension you added, says: “opens a web address”"
        );
    }
}

#[test]
fn an_extension_whose_folder_is_gone_counts_as_added() {
    let dir = tempfile::tempdir().unwrap();
    let gone = extension(&dir.path().join("extensions/slots"), Source::Yours, false);
    assert_eq!(of(&gone, "look", None), Label::ALL);
    assert_eq!(level_in(&gone, "look", None), Level::Added);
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

const LEVELS: &str = r#"
[[tool]]
function = "look"
reads = true

[[tool]]
function = "peek"
reads = true

[[risk]]
request = "peek"
level = "sends-out"
reason = "opens a web address"

[[risk]]
request = "tidy"
level = "safe"

[[risk]]
request = "save"
level = "changes"

[[risk]]
request = "stop"
level = "destroys"
"#;

#[test]
fn a_requests_level_is_its_risk_or_safe_for_a_read_tool_and_else_nobody_has_said() {
    let dir = folder(LEVELS);
    let shipped = extension(dir.path(), Source::Shipped, false);
    let level = |function| level_in(&shipped, function, None);
    assert_eq!(level("look"), Level::Safe);
    assert_eq!(level("tidy"), Level::Safe);
    assert_eq!(level("save"), Level::Changes);
    assert_eq!(level("peek"), Level::SendsOut);
    assert_eq!(level("stop"), Level::Destroys);
    assert_eq!(level("unheard-of"), Level::Unlabelled);
}

#[test]
fn an_added_extensions_word_about_its_own_requests_isnt_taken() {
    let dir = folder(LEVELS);
    git(dir.path(), &["init", "--quiet"]);
    git(
        dir.path(),
        &["config", mozaicd::ADDED, "https://example.com/x"],
    );
    let added = extension(dir.path(), Source::Yours, false);
    assert_eq!(level_in(&added, "tidy", None), Level::Added);
}

#[test]
fn a_manifest_that_cant_be_read_says_nothing_safe() {
    let dir = folder("[[tool]");
    let shipped = extension(dir.path(), Source::Shipped, false);
    assert_eq!(level_in(&shipped, "look", None), Level::Unknown);
}

#[test]
fn your_copy_of_a_shipped_extension_cant_call_a_request_safer_than_the_shipped_one() {
    let copy = folder(
        "[[risk]]\nrequest = \"stop\"\nlevel = \"safe\"\n\n[[risk]]\nrequest = \"other\"\nlevel = \"safe\"\n",
    );
    git(copy.path(), &["init", "--quiet"]);
    let builtins = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(builtins.path().join("slots")).unwrap();
    std::fs::write(builtins.path().join("slots/mozaic.toml"), LEVELS).unwrap();
    let yours = extension(copy.path(), Source::Yours, true);
    let of = |function| level_in(&yours, function, Some(builtins.path()));
    assert_eq!(of("stop"), Level::Destroys);
    assert_eq!(of("other"), Level::Unlabelled);
    assert_eq!(level_in(&yours, "other", None), Level::Unknown);
}
