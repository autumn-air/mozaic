use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

pub fn folder_of(data: &Path, package: &str) -> PathBuf {
    data.join("installed").join(package.replace(':', "-"))
}

pub fn recorded(folder: &Path, package: &str) {
    let record = json!({
        "format": 1,
        "package": package,
        "version": "0.1.0",
        "repo": "https://github.com/kim/extension",
        "commit": "1a2b3c4d5e6f1a2b3c4d5e6f1a2b3c4d5e6f1a2b",
        "source": {"kind": "github", "tag": "v0.1.0", "pinned": false},
        "archive": {"size": 1, "sha256": "ab"},
        "files": [],
        "installedAt": "2027-01-01T09:12:00Z",
        "tools": {},
        "readsConfirmed": [],
    });
    mozaicd::installed::keep(folder, &serde_json::from_value(record).unwrap()).unwrap();
}

pub fn git(folder: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.arg("-C").arg(folder).args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    assert!(command.status().unwrap().success());
}
