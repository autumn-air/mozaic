use crate::common;

use common::{Client, Daemon, answer_where, ask, built, mozaic_command, watch};
use mozaic_window::{ListContributions, PutContent, ReadContent, ToDaemon, ToWindow};
use serde_json::{Value, json};

const PANEL: &str = "file:a";
const FILES: &str = "panel:files";
const POOL: &str = "mozaic:workspace";

fn start() -> Daemon {
    let dir = tempfile::tempdir().unwrap();
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in ["terminal", "workspace", "file"] {
        std::os::unix::fs::symlink(built("extensions").join(name), builtins.join(name)).unwrap();
    }
    Daemon::start_with(dir, |paths| paths.builtins = builtins)
}

fn ok(reply: &Value) -> Value {
    assert_eq!(reply["_tag"], "ok", "{reply}");
    reply["value"].clone()
}

async fn read(client: &mut Client, id: u32, hash: &str) -> String {
    client
        .send(&ToDaemon::ReadContent(ReadContent {
            id,
            hash: hash.into(),
        }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Content(content) if content.id == id => content.text.clone(),
            _ => None,
        })
        .await
}

async fn read_bytes(client: &mut Client, id: u32, hash: &str) -> Option<Vec<u8>> {
    client
        .send(&ToDaemon::ReadBytes(ReadContent {
            id,
            hash: hash.into(),
        }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Bytes(read) if read.id == id => Some(read.data.clone().map(|data| data.0)),
            _ => None,
        })
        .await
}

async fn put(client: &mut Client, id: u32, text: &str) -> Value {
    client
        .send(&ToDaemon::PutContent(PutContent {
            id,
            kind: "file-text".into(),
            text: text.into(),
        }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Stored(stored) if stored.id == id => {
                Some(json!({"hash": stored.hash, "bytes": stored.bytes.0.to_string()}))
            }
            _ => None,
        })
        .await
}

#[tokio::test]
#[ignore = "loads the built file extension, which the real tier builds"]
async fn a_file_panel_reads_saves_and_refuses_to_overwrite_a_change_it_hasnt_seen() {
    let daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("plan.md");
    std::fs::write(&path, "# Plan\n").unwrap();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let path_text = path.display().to_string();
    ok(&ask(
        &mut client,
        1,
        PANEL,
        "mozaic:file/open-file",
        json!({"path": path_text, "view": "read"}),
    )
    .await);
    let loaded = ok(&ask(&mut client, 2, PANEL, "mozaic:file/load", json!({})).await);
    let base = loaded["content"]["hash"].as_str().unwrap().to_owned();
    assert_eq!(read(&mut client, 3, &base).await, "# Plan\n");
    let edited = put(&mut client, 4, "# Plan\n- ship it\n").await;
    ok(&ask(
        &mut client,
        5,
        PANEL,
        "mozaic:file/save",
        json!({"content": edited, "base": base}),
    )
    .await);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "# Plan\n- ship it\n"
    );
    let stale = ask(
        &mut client,
        6,
        PANEL,
        "mozaic:file/save",
        json!({"content": edited, "base": base}),
    )
    .await;
    assert_eq!(stale["_tag"], "err", "{stale}");
    assert!(
        stale["value"].as_str().unwrap().contains("changed on disk"),
        "{stale}"
    );
}

#[tokio::test]
#[ignore = "loads the built file extension, which the real tier builds"]
async fn a_window_hears_when_an_open_file_changes_on_disk() {
    let daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("notes.txt");
    std::fs::write(&path, "one\n").unwrap();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    ok(&ask(
        &mut client,
        1,
        PANEL,
        "mozaic:file/open-file",
        json!({"path": path.display().to_string(), "view": "edit"}),
    )
    .await);
    watch(&mut client, 2, PANEL, "mozaic:file/file", json!({})).await;
    answer_where(&mut client, 2, |file| file["view"] == "edit").await;
    ok(&ask(&mut client, 3, PANEL, "mozaic:file/load", json!({})).await);
    let swapped = scratch.path().join("notes.txt.tmp");
    for (written, saved) in [("one\ntwo\n", &path), ("one\ntwo\nthree\n", &swapped)] {
        std::thread::sleep(std::time::Duration::from_millis(20));
        let changed = std::time::Instant::now();
        std::fs::write(saved, written).unwrap();
        if saved != &path {
            std::fs::rename(saved, &path).unwrap();
        }
        client
            .until(|message| match message {
                ToWindow::Live(live)
                    if live.typ == "mozaic:file/file-changed" && live.strm == PANEL =>
                {
                    Some(())
                }
                _ => None,
            })
            .await;
        assert!(
            changed.elapsed() < std::time::Duration::from_millis(300),
            "heard after {:?}, so the change was found by a timer rather than a watch",
            changed.elapsed()
        );
    }
}

async fn list(client: &mut Client, id: u32, folder: &std::path::Path) -> Value {
    let path = folder.display().to_string();
    ok(&ask(
        client,
        id,
        FILES,
        "mozaic:file/list-folder",
        json!({"path": path, "beside": null}),
    )
    .await)
}

async fn folders_changed(client: &mut Client) -> Vec<String> {
    client
        .until(|message| match message {
            ToWindow::Live(live)
                if live.typ == "mozaic:file/folders-changed" && live.strm == FILES =>
            {
                let changed: Value = serde_json::from_str(&live.payload).unwrap();
                Some(serde_json::from_value(changed["folders"].clone()).unwrap())
            }
            _ => None,
        })
        .await
}

#[tokio::test]
#[ignore = "loads the built file extension and watches the real filesystem, which the real tier does"]
async fn a_tree_hears_when_a_folder_it_listed_changes_and_not_one_it_didnt() {
    let daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("repo");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let named = |folder: &std::path::Path| vec![folder.display().to_string()];
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.patience = std::time::Duration::from_secs(40);
    let here = json!({"workspace": null, "panels": [], "chosen": null, "home": "/", "folders": [root.display().to_string()]});
    watch(
        &mut client,
        1,
        FILES,
        "mozaic:file/explorer",
        json!({"here": here}),
    )
    .await;
    answer_where(&mut client, 1, |tree| {
        tree[0]["changed"] == "folders-changed"
    })
    .await;
    assert_eq!(list(&mut client, 2, &root).await[0]["label"], "src");
    std::fs::write(root.join("README.md"), "# Repo\n").unwrap();
    assert_eq!(folders_changed(&mut client).await, named(&root));
    std::fs::write(root.join("src/lib.rs"), "").unwrap();
    std::fs::write(root.join("notes.md"), "").unwrap();
    assert_eq!(folders_changed(&mut client).await, named(&root));
    list(&mut client, 3, &root.join("src")).await;
    std::fs::create_dir(root.join("src/deep")).unwrap();
    assert_eq!(folders_changed(&mut client).await, named(&root.join("src")));
}

#[tokio::test]
#[ignore = "loads the built file extension, which the real tier builds"]
async fn only_an_existing_file_by_its_full_path_opens() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    for (id, path) in [(1, "plan.md"), (2, "/nowhere/plan.md")] {
        let reply = ask(
            &mut client,
            id,
            PANEL,
            "mozaic:file/open-file",
            json!({"path": path, "view": "read"}),
        )
        .await;
        assert_eq!(reply["_tag"], "err", "{path}: {reply}");
    }
}

#[tokio::test]
#[ignore = "runs the built mozaic CLI against the file extension, which the real tier builds"]
async fn mozaic_open_in_a_terminal_asks_windows_to_show_the_file_beside_it() {
    let daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("plan.md");
    std::fs::write(&path, "# Plan\n").unwrap();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    watch(
        &mut client,
        1,
        POOL,
        "mozaic:workspace/workspaces",
        json!({}),
    )
    .await;
    let data = daemon.paths.data.clone();
    let folder = scratch.path().to_owned();
    let opened = tokio::task::spawn_blocking(move || {
        mozaic_command(&data)
            .args(["open", "plan.md"])
            .current_dir(folder)
            .env("MOZAIC_SOCKET", data.join("mozaicd.sock"))
            .env("MOZAIC_TERMINAL", "terminal:here")
            .output()
            .unwrap()
    });
    let output = opened.await.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let wanted = client
        .until(|message| match message {
            ToWindow::PanelWanted(wanted) => Some(wanted.clone()),
            _ => None,
        })
        .await;
    let shown = path.canonicalize().unwrap().display().to_string();
    assert_eq!(wanted.kind, "mozaic:file");
    assert_eq!(
        serde_json::from_str::<Value>(&wanted.args).unwrap(),
        json!({"path": shown})
    );
    assert_eq!(wanted.key.as_deref(), Some(shown.as_str()));
    assert_eq!(wanted.beside.as_deref(), Some("terminal:here"));
    assert_eq!(wanted.line, None);
}

#[tokio::test]
#[ignore = "loads the built file extension, which the real tier builds"]
async fn a_doc_shows_an_image_by_its_full_path_and_nothing_that_isnt_one() {
    let daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let image = scratch.path().join("diagram.PNG");
    let pixels: Vec<u8> = vec![
        0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0xff, 0x80,
    ];
    std::fs::write(&image, &pixels).unwrap();
    std::fs::write(scratch.path().join("notes.txt"), "not an image").unwrap();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let mut asked = 0;
    let mut image_of = |path: String| {
        asked += 1;
        (asked, json!({ "path": path }))
    };
    let (id, payload) = image_of(image.display().to_string());
    let shown = ok(&ask(&mut client, id, PANEL, "mozaic:file/image", payload).await);
    let hash = shown["hash"].as_str().unwrap().to_owned();
    assert_eq!(shown["bytes"], pixels.len().to_string());
    assert_eq!(read_bytes(&mut client, 50, &hash).await, Some(pixels));
    assert_eq!(
        read_bytes(&mut client, 51, "nothing-by-this-hash").await,
        None
    );
    for (path, refusal) in [
        (
            scratch.path().join("notes.txt").display().to_string(),
            "isn't an image",
        ),
        ("diagram.png".to_owned(), "isn't an absolute path"),
        (
            scratch.path().join("gone.png").display().to_string(),
            "couldn't read",
        ),
    ] {
        let (id, payload) = image_of(path);
        let reply = ask(&mut client, id, PANEL, "mozaic:file/image", payload).await;
        assert_eq!(reply["_tag"], "err", "{reply}");
        assert!(
            reply["value"].as_str().unwrap().contains(refusal),
            "{reply}"
        );
    }
}

#[tokio::test]
#[ignore = "loads the built file extension, which the real tier builds"]
async fn a_note_adds_to_the_end_of_its_file_making_the_folder_first() {
    let daemon = start();
    let scratch = tempfile::tempdir().unwrap();
    let notes = scratch.path().join("Notes/Mozaic.md");
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    for (id, text) in [(1, "## First\n\none\n"), (2, "## Second\n\ntwo\n")] {
        let reply = ask(
            &mut client,
            id,
            POOL,
            "mozaic:file/append",
            json!({"path": notes, "text": text}),
        )
        .await;
        ok(&reply);
    }
    assert_eq!(
        std::fs::read_to_string(&notes).unwrap(),
        "## First\n\none\n## Second\n\ntwo\n"
    );
    let refused = ask(
        &mut client,
        3,
        POOL,
        "mozaic:file/append",
        json!({"path": "Notes/Mozaic.md", "text": "x"}),
    )
    .await;
    assert_eq!(refused["_tag"], "err", "{refused}");
}

#[tokio::test]
#[ignore = "loads the built terminal, workspace, and file extensions, which the real tier builds"]
async fn file_declares_the_content_mozaic_may_clear() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client
        .send(&ToDaemon::ListContributions(ListContributions {
            id: 1,
            kind: "swept-content".into(),
        }))
        .await;
    let swept = client
        .until(|message| match message {
            ToWindow::Contributions(listed) if listed.id == 1 => Some(listed.offered.clone()),
            _ => None,
        })
        .await;
    let kinds: Vec<(String, Value)> = swept
        .into_iter()
        .map(|offered| (offered.pkg, serde_json::from_str(&offered.table).unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [
            (
                "mozaic:file".to_owned(),
                json!({"kind": "file-text", "maxAge": null, "maxSize": null})
            ),
            (
                "mozaic:file".to_owned(),
                json!({"kind": "image", "maxAge": null, "maxSize": null})
            ),
        ]
    );
}
