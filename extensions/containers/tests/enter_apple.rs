use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

const FAKE_CONTAINER: &str = r#"#!/bin/sh
echo "$*" >> "$CONTAINER_LOG"
case "$1 $2" in
  "system status") [ ! -e "$CONTAINER_DOWN" ]; exit $? ;;
  "system start") rm -f "$CONTAINER_DOWN"; exit 0 ;;
esac
case "$1" in
  list) case "$*" in *--all*) [ -n "$CONTAINER_HAS" ] && echo "$CONTAINER_HAS" ;; *) [ -n "$CONTAINER_RUNNING" ] && echo "$CONTAINER_RUNNING" ;; esac ;;
  exec) case "$*" in *"command -v zsh"*) [ -z "$CONTAINER_NO_ZSH" ] ;; esac ;;
esac
exit 0
"#;

fn enter(dir: &Path, extra: &[(&str, &str)]) -> (Output, Vec<String>) {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let container = bin.join("container");
    std::fs::write(&container, FAKE_CONTAINER).unwrap();
    std::fs::set_permissions(&container, std::fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("container.log");
    let output = Command::new("/bin/sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/enter-apple.sh"))
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("CONTAINER_LOG", &log)
        .env("HOME", dir)
        .env("ZDOTDIR", "/mozaic/shell/zsh")
        .env("MOZAIC_CONTAINER_NAME", "mozaic-app-1a2b3c4d")
        .env("MOZAIC_CONTAINER_FOLDER", "/work/app")
        .env("MOZAIC_CONTAINER_CWD", "/work/app/src")
        .env("MOZAIC_CONTAINER_IMAGE", "base:zsh")
        .env("MOZAIC_CONTAINER_PORTS", "3000 8080:80")
        .envs(extra.iter().copied())
        .output()
        .unwrap();
    let ran = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    (output, ran)
}

#[test]
fn a_folder_without_a_container_gets_one_with_its_folder_and_a_mac_folder_for_claude_then_a_zsh() {
    let dir = tempfile::tempdir().unwrap();
    let (output, ran) = enter(dir.path(), &[]);
    assert!(output.status.success(), "{output:?}");
    let shared = format!(
        "{}/Library/Application Support/Mozaic/containers",
        dir.path().display()
    );
    assert_eq!(
        ran,
        [
            "system status".to_owned(),
            "list --quiet".to_owned(),
            "list --all --quiet".to_owned(),
            format!(
                "run --detach --init --name mozaic-app-1a2b3c4d --label dev.mozaic.folder=/work/app --mount type=bind,source=/work/app,target=/work/app --mount type=bind,source=/mozaic/shell/zsh,target=/mozaic/shell/zsh,readonly --mount type=bind,source={shared},target=/opt/mozaic --workdir /work/app --env CLAUDE_CONFIG_DIR=/opt/mozaic/claude --env IS_SANDBOX=1 --publish 3000:3000 --publish 8080:80 --entrypoint tail base:zsh -f /dev/null"
            ),
            "exec --user 0 mozaic-app-1a2b3c4d sh -c mkdir -p /opt/mozaic/claude && chmod 777 /opt/mozaic/claude; ln -sf /opt/mozaic/bin/claude /usr/local/bin/claude".to_owned(),
            "exec mozaic-app-1a2b3c4d sh -c command -v zsh".to_owned(),
            "exec --interactive --tty --workdir /work/app/src --env TERM --env COLORTERM --env TERM_PROGRAM --env MOZAIC_TERMINAL --env ZDOTDIR --env MOZAIC_TERMINAL_KEY --env MOZAIC_KEEP_PROMPT_EOL_MARK mozaic-app-1a2b3c4d zsh -il".to_owned(),
        ]
    );
    assert!(Path::new(&shared).join("claude").is_dir());
}

#[test]
fn services_that_arent_running_are_started_in_the_terminal_where_the_kernel_question_shows() {
    let dir = tempfile::tempdir().unwrap();
    let down = dir.path().join("down");
    std::fs::write(&down, "").unwrap();
    let (output, ran) = enter(dir.path(), &[("CONTAINER_DOWN", down.to_str().unwrap())]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(ran[..2], ["system status", "system start"]);
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("Starting Apple's container services")
    );
}

#[test]
fn a_stopped_container_starts_a_running_one_is_joined_and_rebuild_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let (_, ran) = enter(
        dir.path(),
        &[
            ("CONTAINER_HAS", "mozaic-app-1a2b3c4d"),
            ("CONTAINER_NO_ZSH", "1"),
        ],
    );
    assert_eq!(ran[3], "start mozaic-app-1a2b3c4d");
    let running = tempfile::tempdir().unwrap();
    let (_, ran) = enter(
        running.path(),
        &[("CONTAINER_RUNNING", "mozaic-app-1a2b3c4d")],
    );
    assert!(
        ran.iter()
            .all(|line| !line.starts_with("run ") && !line.starts_with("start "))
    );
    let rebuilt = tempfile::tempdir().unwrap();
    let (_, ran) = enter(
        rebuilt.path(),
        &[
            ("CONTAINER_RUNNING", "mozaic-app-1a2b3c4d"),
            ("MOZAIC_CONTAINER_REBUILD", "1"),
        ],
    );
    assert_eq!(ran[1], "delete --force mozaic-app-1a2b3c4d");
}

#[test]
fn a_devcontainer_dockerfile_is_built_with_container_build_and_run_from_that_image() {
    let dir = tempfile::tempdir().unwrap();
    let (_, ran) = enter(
        dir.path(),
        &[
            (
                "MOZAIC_CONTAINER_DOCKERFILE",
                "/work/app/.devcontainer/Dockerfile",
            ),
            ("MOZAIC_CONTAINER_CONTEXT", "/work/app/.devcontainer/.."),
        ],
    );
    assert_eq!(
        ran[3],
        "build --tag mozaic-app-1a2b3c4d --file /work/app/.devcontainer/Dockerfile /work/app/.devcontainer/.."
    );
    assert!(
        ran[4].ends_with("--entrypoint tail mozaic-app-1a2b3c4d -f /dev/null"),
        "{}",
        ran[4]
    );
}

#[test]
fn without_apples_container_it_says_where_to_get_it_and_ends() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new("/bin/sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/enter-apple.sh"))
        .env_clear()
        .env("MOZAIC_ONLY_PATH", "1")
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", dir.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Apple's container isn't installed"));
}
