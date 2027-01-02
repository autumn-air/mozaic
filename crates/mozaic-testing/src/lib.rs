pub mod anthropic;

use std::os::unix::fs::PermissionsExt;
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

const LISTING_TOOLS: [&str; 7] = [
    "/bin/sh",
    "/bin/test",
    "/usr/bin/awk",
    "/usr/bin/find",
    "/usr/bin/sort",
    "/usr/bin/tr",
    "/usr/bin/xargs",
];

pub fn path_without_git(under: &Path) -> String {
    let dir = under.join("without-git");
    std::fs::create_dir_all(&dir).expect("creating a folder of programs");
    for tool in LISTING_TOOLS {
        let name = Path::new(tool).file_name().expect("a program has a name");
        std::os::unix::fs::symlink(tool, dir.join(name)).expect("linking a program");
    }
    dir.display().to_string()
}

pub fn path_without_apples_tools(under: &Path) -> String {
    let dir = under.join("without-apples-tools");
    std::fs::create_dir_all(&dir).expect("creating a folder of programs");
    let program = dir.join("xcode-select");
    std::fs::write(&program, "#!/bin/sh\n[ -e \"$0.installed\" ] || exit 2\n")
        .expect("writing a stand-in xcode-select");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
        .expect("making the stand-in xcode-select run");
    format!("{}:/usr/bin:/bin", dir.display())
}

pub fn install_apples_tools(under: &Path) {
    std::fs::write(
        under.join("without-apples-tools/xcode-select.installed"),
        "",
    )
    .expect("installing the stand-in tools");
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
