use crate::{Command, Output};

const APPLES: &str = "/usr/bin/git";
const MISSING: i32 = 127;

pub fn command(script: &str, args: &[&str], cwd: &str) -> Command {
    command_past(APPLES, script, args, cwd)
}

pub fn missing(output: &Output) -> bool {
    output.code == Some(MISSING) && output.lines.is_empty()
}

fn command_past(apples: &str, script: &str, args: &[&str], cwd: &str) -> Command {
    let script = format!("{}\n{script}", silent_when_missing(apples));
    let args = [&["-c", &script, "sh"], args].concat();
    Command::new("/bin/sh", &args, cwd)
}

fn silent_when_missing(apples: &str) -> String {
    format!(
        r#"found=$(command -v git)
if [ -z "$found" ] || {{ [ "$found" -ef "{apples}" ] && ! xcode-select -p >/dev/null 2>&1; }}; then
  git() {{ return {MISSING}; }}
fi"#
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::Path;

    use super::*;

    const ASKING: &str = "git \"$@\" 2>&1";
    const TOOLS: &str = "echo /Library/Developer/CommandLineTools";
    const NO_TOOLS: &str =
        "echo 'xcode-select: error: unable to get active developer directory' >&2; exit 2";

    struct Mac(tempfile::TempDir);

    impl Mac {
        fn new(xcode_select: &str) -> Self {
            let mac = Mac(tempfile::tempdir().unwrap());
            mac.program("apples/git", "echo \"apple's $*\"");
            mac.program("apples/xcode-select", xcode_select);
            mac
        }

        fn program(&self, path: &str, body: &str) {
            let at = self.0.path().join(path);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(
                &at,
                format!("#!/bin/sh\necho \"$*\" >> \"$0.ran\"\n{body}\n"),
            )
            .unwrap();
            fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
        }

        fn ran(&self, path: &str) -> Vec<String> {
            fs::read_to_string(self.0.path().join(format!("{path}.ran")))
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect()
        }

        fn run(&self, script: &str, folders: &[&str]) -> Output {
            let root = self.0.path();
            let apples = root.join("apples/git").display().to_string();
            let cwd = root.display().to_string();
            let path: Vec<String> = folders
                .iter()
                .map(|folder| root.join(folder).display().to_string())
                .collect();
            run(
                &command_past(&apples, script, &["status", "a b"], &cwd),
                &path.join(":"),
            )
        }
    }

    fn run(command: &Command, path: &str) -> Output {
        let output = std::process::Command::new(&command.program)
            .args(&command.args)
            .current_dir(Path::new(&command.cwd))
            .env_clear()
            .env("PATH", path)
            .output()
            .unwrap();
        Output {
            code: output.status.code(),
            lines: String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_owned)
                .collect(),
        }
    }

    fn said(line: &str) -> Output {
        Output {
            code: Some(0),
            lines: vec![line.to_owned()],
        }
    }

    #[test]
    fn apples_git_without_its_tools_never_runs_and_counts_as_missing() {
        let mac = Mac::new(NO_TOOLS);
        let none_at_all = mac.run(ASKING, &["nothing"]);
        assert!(missing(&none_at_all));
        assert_eq!(mac.run(ASKING, &["apples"]), none_at_all);
        assert_eq!(mac.ran("apples/xcode-select"), ["-p"]);
        assert!(mac.ran("apples/git").is_empty());
    }

    #[test]
    fn a_script_looks_for_the_tools_once_however_often_it_asks_git() {
        let mac = Mac::new(NO_TOOLS);
        let script = "git one; (git two); git three | cat; git four || exit 4";
        assert_eq!(mac.run(script, &["apples"]).code, Some(4));
        assert_eq!(mac.ran("apples/xcode-select"), ["-p"]);
        assert!(mac.ran("apples/git").is_empty());
    }

    #[test]
    fn apples_git_runs_once_its_tools_are_there() {
        let mac = Mac::new(TOOLS);
        assert_eq!(mac.run(ASKING, &["apples"]), said("apple's status a b"));
        assert_eq!(mac.ran("apples/git"), ["status a b"]);
    }

    #[test]
    fn a_git_from_elsewhere_runs_without_looking_for_apples_tools() {
        let mac = Mac::new(NO_TOOLS);
        mac.program("brew/git", "echo \"brew's $*\"");
        assert_eq!(
            mac.run(ASKING, &["brew", "apples"]),
            said("brew's status a b")
        );
        assert!(mac.ran("apples/xcode-select").is_empty());
        assert!(mac.ran("apples/git").is_empty());
    }

    #[test]
    fn a_link_to_apples_git_is_still_apples() {
        let mac = Mac::new(NO_TOOLS);
        fs::create_dir(mac.0.path().join("links")).unwrap();
        symlink("../apples/git", mac.0.path().join("links/git")).unwrap();
        assert!(missing(&mac.run(ASKING, &["links", "apples"])));
        assert!(mac.ran("apples/git").is_empty());
    }

    #[test]
    fn the_git_that_waits_for_apples_tools_is_the_one_macos_ships() {
        assert_eq!(APPLES, "/usr/bin/git");
        let shipped = command(ASKING, &["status"], "/repo");
        let apples = command_past("/usr/bin/git", ASKING, &["status"], "/repo");
        assert_eq!(
            (shipped.program.as_str(), &shipped.args, &shipped.cwd),
            ("/bin/sh", &apples.args, &apples.cwd)
        );
        assert!(shipped.args[1].contains(APPLES));
    }
}
