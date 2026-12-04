pub mod anthropic;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

const PRIVATE_STATE: &[&str] = &[
    ".zsh_history",
    ".z",
    ".zsh_sessions",
    ".bash_history",
    ".lesshst",
    ".viminfo",
    ".python_history",
    ".node_repl_history",
];

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME is set"))
}

pub fn throwaway_home(under: &Path, name: &str) -> PathBuf {
    let dir = under.join("homes").join(name);
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).expect("creating a throwaway HOME");
    for entry in std::fs::read_dir(home()).expect("reading HOME").flatten() {
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if PRIVATE_STATE.contains(&name.as_ref()) || name.starts_with(".zcompdump") {
            continue;
        }
        std::os::unix::fs::symlink(entry.path(), dir.join(&file_name))
            .expect("linking a dotfile into the throwaway HOME");
    }
    dir
}

#[derive(Debug, PartialEq, Eq)]
pub struct History(Option<SystemTime>, Option<SystemTime>);

pub fn real_history() -> History {
    let modified = |name: &str| {
        std::fs::metadata(home().join(name))
            .and_then(|metadata| metadata.modified())
            .ok()
    };
    History(modified(".zsh_history"), modified(".z"))
}

pub fn golden(path: &Path, actual: &str) {
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(path, actual).expect("writing a golden file");
        return;
    }
    let expected = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        expected == actual,
        "{} is out of date. Rerun with UPDATE_GOLDEN=1 and review the diff.",
        path.display()
    );
}
