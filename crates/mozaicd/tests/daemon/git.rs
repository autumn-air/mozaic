use crate::common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{Client, Daemon, answer_where, ask, open_in, run, watch};
use serde_json::{Value, json};

const SOON: Duration = Duration::from_secs(5);
const PANEL: &str = "file:a";

struct Window {
    client: Client,
    watched: u32,
}

impl Window {
    async fn connect(daemon: &Daemon) -> Self {
        Window {
            client: Client::connect(&daemon.paths.socket()).await.unwrap(),
            watched: 0,
        }
    }

    async fn shows(&mut self, stream: &str, query: &str, found: impl Fn(&Value) -> bool) {
        self.watched += 1;
        watch(&mut self.client, self.watched, stream, query, json!({})).await;
        answer_where(&mut self.client, self.watched, found).await;
    }

    async fn repo(&mut self, stream: &str, branch: &str, changed: u64) {
        self.shows(stream, "mozaic:git/current-repo", |repo| {
            repo["branch"] == branch && repo["changed"] == changed
        })
        .await;
    }

    async fn file(&mut self, unstaged: bool, staged: bool) {
        self.shows(PANEL, "mozaic:git/file-status", |file| {
            file["unstaged"] == unstaged && file["staged"] == staged
        })
        .await;
    }

    async fn terminal_in(&mut self, folder: &Path) -> String {
        let folder = folder.display().to_string();
        open_in(&mut self.client, None, Some(&folder)).await
    }

    async fn panel_on(&mut self, path: &Path) {
        for (request, payload) in [
            (
                "mozaic:file/open-file",
                json!({"path": path.display().to_string(), "view": "read"}),
            ),
            ("mozaic:file/load", json!({})),
        ] {
            let reply = ask(&mut self.client, 1, PANEL, request, payload).await;
            assert_eq!(reply["_tag"], "ok", "{request}: {reply}");
        }
    }
}

fn start() -> Daemon {
    let dir = tempfile::tempdir().unwrap();
    let home = mozaic_testing::throwaway_home(dir.path(), "shell");
    Daemon::start_with(dir, |paths| paths.home = home)
}

fn git_in(folder: &Path, args: &[&str]) {
    let mut command = std::process::Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let identity = [
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.hooksPath=/dev/null",
    ];
    let status = command
        .args(identity)
        .args(args)
        .current_dir(folder)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn repository(under: &Path) -> PathBuf {
    let root = under.canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git_in(&root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("notes.md"), "one\n").unwrap();
    git_in(&root, &["add", "."]);
    git_in(&root, &["commit", "-q", "-m", "first"]);
    root
}

#[tokio::test]
#[ignore = "drives a real zsh and git through the daemon, so it runs in the real tier"]
async fn what_git_shows_catches_up_when_another_program_changes_the_repo() {
    let daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let root = repository(scratch.path());
    let tree = root.with_file_name("tree");
    let tree_path = tree.display().to_string();
    git_in(&root, &["worktree", "add", "-q", "-b", "side", &tree_path]);
    let mut window = Window::connect(&daemon).await;
    let main = window.terminal_in(&root).await;
    window.repo(&main, "main", 0).await;
    let side = window.terminal_in(&tree).await;
    window.repo(&side, "side", 0).await;
    window.panel_on(&root.join("notes.md")).await;
    window.file(false, false).await;
    window.client.patience = SOON;

    git_in(&root, &["switch", "-q", "-c", "other"]);
    window.repo(&main, "other", 0).await;
    std::fs::write(root.join("notes.md"), "two\n").unwrap();
    window.file(true, false).await;
    git_in(&root, &["add", "notes.md"]);
    window.file(false, true).await;
    window.repo(&main, "other", 1).await;
    git_in(&root, &["commit", "-q", "-m", "second"]);
    window.file(false, false).await;
    window.repo(&main, "other", 0).await;
    git_in(&tree, &["switch", "-q", "-c", "beside"]);
    window.repo(&side, "beside", 0).await;
    git_in(&tree, &["commit", "-q", "--allow-empty", "-m", "third"]);
    git_in(&tree, &["branch", "-q", "--set-upstream-to=other"]);
    window
        .shows(&side, "mozaic:git/current-repo", |repo| repo["ahead"] == 1)
        .await;
}

#[tokio::test]
#[ignore = "drives a real zsh and git through the daemon, so it runs in the real tier"]
async fn what_git_showed_is_still_kept_current_after_mozaic_restarts() {
    let mut daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let root = repository(scratch.path());
    let stream = {
        let mut window = Window::connect(&daemon).await;
        let stream = window.terminal_in(&root).await;
        window.repo(&stream, "main", 0).await;
        stream
    };
    daemon.restart();
    let mut window = Window::connect(&daemon).await;
    window.repo(&stream, "main", 0).await;
    window.client.patience = SOON;
    git_in(&root, &["switch", "-q", "-c", "after"]);
    window.repo(&stream, "after", 0).await;
}

fn start_without_apples_tools(programs: &Path) -> Daemon {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("homes/bare");
    std::fs::create_dir_all(&home).unwrap();
    let path = mozaic_testing::path_without_apples_tools(programs);
    for file in [".profile", ".zshrc"] {
        std::fs::write(home.join(file), format!("export PATH='{path}'\n")).unwrap();
    }
    Daemon::start_with(dir, |paths| paths.home = home)
}

#[tokio::test]
#[ignore = "drives a real zsh and git through the daemon, so it runs in the real tier"]
async fn git_shows_nothing_until_apples_tools_are_installed_and_then_needs_no_restart() {
    let scratch = tempfile::tempdir().unwrap();
    let daemon = start_without_apples_tools(scratch.path());
    let root = repository(scratch.path());
    std::fs::write(root.join(".gitignore"), "ignored/\n").unwrap();
    std::fs::create_dir(root.join("ignored")).unwrap();
    std::fs::write(root.join("ignored/found.md"), "one\n").unwrap();
    git_in(&root, &["add", "."]);
    git_in(&root, &["commit", "-q", "-m", "second"]);
    let folder = root.display().to_string();
    let mut window = Window::connect(&daemon).await;
    let main = window.terminal_in(&root).await;
    let switch = json!({"name": "side", "create": true});
    let resolve = json!({"text": "found.md", "folder": folder, "turn": 0});

    let refused = ask(
        &mut window.client,
        1,
        &main,
        "mozaic:git/switch-branch",
        switch,
    )
    .await;
    assert_eq!(refused["value"], "git isn't installed", "{refused}");
    window
        .shows(&main, "mozaic:git/current-repo", Value::is_null)
        .await;
    let walked = ask(
        &mut window.client,
        2,
        "panel:a",
        "mozaic:agent/resolve-path",
        resolve.clone(),
    )
    .await;
    assert_eq!(
        walked["value"],
        json!([format!("{folder}/ignored/found.md")])
    );

    mozaic_testing::install_apples_tools(scratch.path());
    run(&mut window.client, &main, "true").await;
    window.repo(&main, "main", 0).await;
    let listed = ask(
        &mut window.client,
        3,
        "panel:a",
        "mozaic:agent/resolve-path",
        resolve,
    )
    .await;
    assert_eq!(listed["value"], json!([]));
}
