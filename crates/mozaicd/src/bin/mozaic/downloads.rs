use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use mozaicd::installed::{File, Record};
use serde_json::json;
use sha2::{Digest, Sha256};

pub fn folder_of(data: &Path, package: &str) -> PathBuf {
    data.join("installed").join(package.replace(':', "-"))
}

pub fn holding(folder: &Path, package: &str, version: &str) -> PathBuf {
    std::fs::create_dir_all(folder.join("wit")).unwrap();
    std::fs::write(folder.join("mozaic.toml"), "").unwrap();
    std::fs::write(
        folder.join("wit/extension.wit"),
        format!("/// Keeps a queue.\npackage {package}@{version};\n"),
    )
    .unwrap();
    folder.to_owned()
}

pub fn installed(data: &Path, package: &str, version: &str) -> PathBuf {
    let folder = holding(&folder_of(data, package), package, version);
    recorded(&folder, package);
    folder
}

pub fn snapshot(folder: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut found: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| {
            if path.is_dir() {
                let inside = snapshot(&path);
                std::iter::once((path, None)).chain(inside).collect()
            } else {
                let held = std::fs::read(&path).ok();
                vec![(path, held)]
            }
        })
        .collect();
    found.sort();
    found
}

pub fn files_in(folder: &Path) -> Vec<File> {
    snapshot(folder)
        .into_iter()
        .filter_map(|(path, held)| {
            let held = held?;
            Some(File {
                path: path.strip_prefix(folder).unwrap().display().to_string(),
                size: held.len() as u64,
                sha256: format!("{:x}", Sha256::digest(&held)),
            })
        })
        .collect()
}

pub fn recorded(folder: &Path, package: &str) {
    mozaicd::installed::keep(folder, &record_of(package)).unwrap();
}

pub fn record_of(package: &str) -> Record {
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
    serde_json::from_value(record).unwrap()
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

pub fn waits_its_turn(data: &Path, change: impl FnOnce() + Send) {
    let changing = crate::staging::alone(&data.join("installed"), Duration::ZERO).unwrap();
    std::thread::scope(|scope| {
        let change = scope.spawn(change);
        std::thread::sleep(Duration::from_millis(80));
        assert!(!change.is_finished());
        drop(changing);
    });
}
