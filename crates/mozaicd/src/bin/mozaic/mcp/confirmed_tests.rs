use super::*;
use crate::downloads;

const TOOL: &str = "[[tool]]\nfunction = \"look\"\n";
const ENGINE: &str =
    "[[script-engine]]\nlanguage = \"lines\"\nfile = \"lines.wasm\"\ndescription = \"One.\"\n";

fn extension(folder: &Path, pkg: &str, tools: &[&str]) -> Extension {
    serde_json::from_value(serde_json::json!({
        "pkg": pkg, "version": "0.1.0", "description": null, "source": "yours",
        "replacesShipped": false, "folder": folder, "reactor": true, "facts": [],
        "requests": [], "queries": [], "hears": [], "settings": false, "apps": [],
        "scratches": [], "tools": tools, "uses": []
    }))
    .unwrap()
}

fn written(folder: &Path, pkg: &str, manifest: &str) {
    std::fs::create_dir_all(folder.join("wit")).unwrap();
    std::fs::write(folder.join("mozaic.toml"), manifest).unwrap();
    let wit = format!(
        "package {pkg}@0.1.0;\n\ninterface requests {{\n  look: func() -> result<_, string>;\n}}\n"
    );
    std::fs::write(folder.join("wit/git.wit"), wit).unwrap();
}

fn notices(installed: &[Extension]) -> Vec<Notice> {
    noticed(&held_in(installed, &[]), &[])
}

#[test]
fn a_downloads_notice_has_its_whole_package_beside_yours_of_that_name() {
    let dir = tempfile::tempdir().unwrap();
    let yours = dir.path().join("extensions/git");
    written(&yours, "me:git", TOOL);
    for args in [
        ["init", "--quiet"].as_slice(),
        &["config", "mozaic.tool-pins", "gone"],
    ] {
        downloads::git(&yours, args);
    }
    let theirs = downloads::folder_of(dir.path(), "kim:git");
    written(&theirs, "kim:git", TOOL);
    let found = notices(&[
        extension(&yours, "me:git", &["look"]),
        extension(&theirs, "kim:git", &["look"]),
    ]);
    let keys: Vec<&str> = found.iter().map(|notice| notice.key.as_str()).collect();
    assert_eq!(keys, ["tools-changed/git", "tools-changed/kim:git"]);
    assert!(found[0].detail.contains("mozaic ext tools git "));
    assert!(found[1].detail.contains("mozaic ext tools kim:git "));
    assert!(found[1].title.starts_with("kim:git's tools"));
}

#[test]
fn an_extension_whose_folder_is_gone_isnt_said_to_have_changed() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("extensions/git");
    let found = notices(&[extension(&gone, "me:git", &["look"])]);
    assert_eq!(
        found[0].title,
        "git's folder is gone, so your agent doesn't see its tools"
    );
    assert_eq!(found[0].detail, "It keeps running until Mozaic restarts");
    assert_eq!(notices(&[extension(&gone, "me:git", &[])]), []);
}

#[test]
fn a_download_without_a_record_is_noticed_only_when_it_offers_something() {
    let dir = tempfile::tempdir().unwrap();
    let folder = downloads::folder_of(dir.path(), "kim:git");
    written(&folder, "kim:git", "");
    assert_eq!(notices(&[extension(&folder, "kim:git", &[])]), []);
    written(&folder, "kim:git", ENGINE);
    assert_eq!(notices(&[extension(&folder, "kim:git", &[])]).len(), 1);
}
