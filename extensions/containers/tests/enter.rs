use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

const FAKE_DOCKER: &str = r#"#!/bin/sh
echo "$*" >> "$DOCKER_LOG"
case "$1" in
  info) [ -z "$DOCKER_DOWN" ] && [ ! -e "$DOCKER_DOWN_FILE" ] ;;
  inspect) [ -n "$DOCKER_HAS" ] && echo "$DOCKER_HAS" ;;
  exec) case "$*" in *"command -v zsh"*) [ -z "$DOCKER_NO_ZSH" ] ;; esac ;;
esac
"#;

fn enter(dir: &Path, extra: &[(&str, &str)]) -> (Output, Vec<String>) {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let docker = bin.join("docker");
    std::fs::write(&docker, FAKE_DOCKER).unwrap();
    std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("docker.log");
    let output = Command::new("/bin/sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/enter.sh"))
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("DOCKER_LOG", &log)
        .env("MOZAIC_DOCKER_APP", dir.join("no-docker-app"))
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
fn a_folder_without_a_container_gets_one_with_its_folder_at_the_same_path_then_a_zsh_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let (output, ran) = enter(dir.path(), &[]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        ran,
        [
            "info",
            "inspect -f {{.State.Running}} mozaic-app-1a2b3c4d",
            "run -d --init --name mozaic-app-1a2b3c4d --label dev.mozaic.folder=/work/app -v /work/app:/work/app -v /mozaic/shell/zsh:/mozaic/shell/zsh:ro -v mozaic-agents:/opt/mozaic -w /work/app -e CLAUDE_CONFIG_DIR=/opt/mozaic/claude -e IS_SANDBOX=1 -p 3000:3000 -p 8080:80 --entrypoint tail base:zsh -f /dev/null",
            "exec -u 0 mozaic-app-1a2b3c4d sh -c mkdir -p /opt/mozaic/claude && chmod 777 /opt/mozaic/claude; ln -sf /opt/mozaic/bin/claude /usr/local/bin/claude",
            "exec mozaic-app-1a2b3c4d sh -c command -v zsh",
            "exec -it -w /work/app/src -e TERM -e COLORTERM -e TERM_PROGRAM -e MOZAIC_TERMINAL -e ZDOTDIR -e MOZAIC_TERMINAL_KEY -e MOZAIC_KEEP_PROMPT_EOL_MARK mozaic-app-1a2b3c4d zsh -il",
        ]
    );
}

#[test]
fn a_stopped_container_starts_and_rebuild_replaces_a_running_one() {
    let dir = tempfile::tempdir().unwrap();
    let (_, ran) = enter(
        dir.path(),
        &[("DOCKER_HAS", "false"), ("DOCKER_NO_ZSH", "1")],
    );
    assert_eq!(ran[2], "start mozaic-app-1a2b3c4d");
    assert_eq!(
        ran.last().unwrap(),
        "exec -it -w /work/app/src -e TERM -e COLORTERM -e TERM_PROGRAM -e MOZAIC_TERMINAL mozaic-app-1a2b3c4d sh -c command -v bash >/dev/null && exec bash -l || exec sh -l"
    );
    let rebuilt = tempfile::tempdir().unwrap();
    let (_, ran) = enter(
        rebuilt.path(),
        &[("DOCKER_HAS", "true"), ("MOZAIC_CONTAINER_REBUILD", "1")],
    );
    assert_eq!(ran[1], "rm -f mozaic-app-1a2b3c4d");
}

#[test]
fn docker_not_running_says_so_and_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (output, ran) = enter(dir.path(), &[("DOCKER_DOWN", "1")]);
    assert!(!output.status.success());
    assert_eq!(ran, ["info"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("Docker isn't running"));
}

#[test]
fn docker_desktop_that_is_installed_but_not_running_is_opened_and_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("Docker.app");
    std::fs::create_dir(&app).unwrap();
    let down = dir.path().join("down");
    std::fs::write(&down, "").unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let open = bin.join("open");
    std::fs::write(
        &open,
        "#!/bin/sh\necho \"open $*\" >> \"$DOCKER_LOG\"\nrm -f \"$DOCKER_DOWN_FILE\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (output, ran) = enter(
        dir.path(),
        &[
            ("MOZAIC_DOCKER_APP", app.to_str().unwrap()),
            ("DOCKER_DOWN_FILE", down.to_str().unwrap()),
        ],
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(ran[0], "info");
    assert_eq!(ran[1], format!("open -a {}", app.display()));
    assert_eq!(ran[2], "info");
    assert!(String::from_utf8_lossy(&output.stdout).contains("Starting Docker Desktop"));
}
