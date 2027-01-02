use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

const FOLDERS: [&str; 3] = [".cargo/bin", ".bun/bin", ".local/bin"];

pub fn path(home: &Path, rest: &OsStr) -> OsString {
    let mut path = OsString::new();
    for folder in FOLDERS {
        path.push(home.join(folder));
        path.push(":");
    }
    path.push(rest);
    path
}

pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    if let Some(home) = std::env::var_os("HOME") {
        let rest = std::env::var_os("PATH").unwrap_or_default();
        command.env("PATH", path(Path::new(&home), &rest));
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_installers_use_come_before_the_path_mozaic_started_with() {
        assert_eq!(
            path(Path::new("/Users/kim"), OsStr::new("/usr/bin:/bin")),
            "/Users/kim/.cargo/bin:/Users/kim/.bun/bin:/Users/kim/.local/bin:/usr/bin:/bin"
        );
    }

    #[test]
    fn a_tool_is_started_with_those_folders_on_its_path() {
        let home = std::env::var_os("HOME").unwrap();
        let cargo = command("cargo");
        let (_, path) = cargo.get_envs().find(|(key, _)| *key == "PATH").unwrap();
        let first = Path::new(&home).join(".cargo/bin");
        assert_eq!(std::env::split_paths(path.unwrap()).next().unwrap(), first);
    }
}
