use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use anyhow::Context;

const SCRIPT: &str = r#"printf "\0mozaic-env\0"; env -0"#;
const MARKER: &[u8] = b"\0mozaic-env\0";
const PER_SESSION: [&str; 4] = ["SHLVL", "PWD", "OLDPWD", "_"];
pub const TIMEOUT: Duration = Duration::from_secs(10);

pub type Variables = Vec<(String, String)>;

pub async fn from_login_shell(
    shell: &Path,
    home: &Path,
    timeout: Duration,
) -> anyhow::Result<Variables> {
    let output = tokio::process::Command::new(shell)
        .args(["-l", "-i", "-c", SCRIPT])
        .env("HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(timeout, output)
        .await
        .with_context(|| {
            format!(
                "your login shell ({}) didn't answer within {} s",
                shell.display(),
                timeout.as_secs_f32()
            )
        })?
        .with_context(|| format!("starting your login shell ({})", shell.display()))?;
    parse(&output.stdout).with_context(|| {
        format!(
            "your login shell ({}) printed no environment",
            shell.display()
        )
    })
}

pub fn own() -> Variables {
    std::env::vars().filter(|(name, _)| kept(name)).collect()
}

fn parse(output: &[u8]) -> Option<Variables> {
    let start = output
        .windows(MARKER.len())
        .position(|window| window == MARKER)?
        + MARKER.len();
    Some(
        output[start..]
            .split(|byte| *byte == 0)
            .filter_map(|entry| std::str::from_utf8(entry).ok()?.split_once('='))
            .filter(|(name, _)| kept(name))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
    )
}

fn kept(name: &str) -> bool {
    !name.is_empty() && !name.starts_with("MOZAIC_") && !PER_SESSION.contains(&name)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use super::{TIMEOUT, Variables, from_login_shell, parse};

    fn value<'a>(variables: &'a Variables, name: &str) -> Option<&'a str> {
        variables
            .iter()
            .find(|(found, _)| found == name)
            .map(|(_, value)| value.as_str())
    }

    fn script(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("shell");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn what_a_config_prints_before_the_marker_is_ignored() {
        let variables =
            parse(b"Welcome!\0noise=1\0mozaic-env\0EDITOR=hx\0PATH=/opt/bin:/bin\0").unwrap();
        assert_eq!(
            variables,
            vec![
                ("EDITOR".into(), "hx".into()),
                ("PATH".into(), "/opt/bin:/bin".into())
            ]
        );
    }

    #[test]
    fn mozaics_own_and_per_session_variables_are_dropped() {
        let variables = parse(
            b"\0mozaic-env\0MOZAIC_DATA_DIR=/x\0SHLVL=2\0PWD=/\0OLDPWD=/\0_=/usr/bin/env\0A=b=c\0",
        )
        .unwrap();
        assert_eq!(variables, vec![("A".into(), "b=c".into())]);
    }

    #[test]
    fn output_without_the_marker_is_no_environment() {
        assert_eq!(parse(b"PATH=/bin\0"), None);
    }

    #[tokio::test]
    async fn a_login_shell_reads_its_config_from_the_home_it_is_given() {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(
            home.path().join(".profile"),
            "echo 'Welcome!'\nexport GREETING=hello\nexport MOZAIC_SECRET=1\n",
        )
        .unwrap();
        let variables = from_login_shell(Path::new("/bin/sh"), home.path(), TIMEOUT)
            .await
            .unwrap();
        assert_eq!(value(&variables, "GREETING"), Some("hello"));
        assert_eq!(
            value(&variables, "HOME"),
            Some(home.path().to_str().unwrap())
        );
        assert_eq!(value(&variables, "MOZAIC_SECRET"), None);
        assert_eq!(value(&variables, "SHLVL"), None);
    }

    #[tokio::test]
    async fn a_shell_that_does_not_answer_in_time_is_given_up_on() {
        let dir = tempfile::tempdir().unwrap();
        let shell = script(dir.path(), "exec sleep 30");
        let error = from_login_shell(&shell, dir.path(), Duration::from_millis(200))
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("didn't answer within 0.2 s"),
            "{error:#}"
        );
    }

    #[tokio::test]
    async fn a_shell_that_prints_no_marker_has_no_environment() {
        let dir = tempfile::tempdir().unwrap();
        let shell = script(dir.path(), "echo hello");
        let error = from_login_shell(&shell, dir.path(), TIMEOUT)
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("printed no environment"),
            "{error:#}"
        );
    }
}
