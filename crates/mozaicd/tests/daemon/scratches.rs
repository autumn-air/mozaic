use crate::common;

use common::{Client, Daemon, answer_where, ask, built, watch};
use serde_json::json;

const SCRATCH: &str = "mozaic:scratch";

#[tokio::test]
#[ignore = "loads the built terminal, agent, scratch, and catalog extensions, which the real tier builds"]
async fn scratch_offers_each_installed_kind_and_keeps_its_scratches_in_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in ["terminal", "agent", "scratch", "catalog"] {
        std::os::unix::fs::symlink(built("extensions").join(name), builtins.join(name)).unwrap();
    }
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let menu = ask(
        &mut client,
        1,
        SCRATCH,
        "mozaic:scratch/new-scratch-menu",
        json!({}),
    )
    .await;
    let labels: Vec<&str> = menu["value"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["Ask Claude", "HTTP / JSON", "Shell"]);
    let http = &menu["value"][1]["does"];
    assert_eq!(http["_tag"], "sheet");
    assert_eq!(
        (&http["request"], &http["panel"], &http["input"]["_tag"]),
        (
            &json!("start-scratch"),
            &json!("mozaic:terminal"),
            &json!("command")
        )
    );

    let replies = [
        (
            "open-scratch",
            json!({"panel": "terminal:1", "kind": "mozaic:terminal", "cwd": "/tmp"}),
        ),
        (
            "open-scratch",
            json!({"panel": "terminal:2", "kind": "mozaic:terminal", "cwd": "/tmp"}),
        ),
        (
            "choose-scratch",
            json!({"panel": "terminal:1", "kind": "mozaic:terminal/shell"}),
        ),
        (
            "run-scratch",
            json!({"panel": "terminal:1", "kind": "mozaic:terminal/shell", "text": "pwd"}),
        ),
        ("keep-scratch", json!({"panel": "terminal:1"})),
    ];
    for (id, (request, payload)) in (2..).zip(replies) {
        let reply = ask(
            &mut client,
            id,
            SCRATCH,
            &format!("mozaic:scratch/{request}"),
            payload,
        )
        .await;
        assert_eq!(reply["_tag"], "ok", "{request}: {reply}");
    }
    let refused = ask(
        &mut client,
        9,
        SCRATCH,
        "mozaic:scratch/run-scratch",
        json!({"panel": "terminal:1", "kind": "mozaic:terminal/shell", "text": "ls"}),
    )
    .await;
    assert_eq!(refused["_tag"], "err", "{refused}");

    watch(&mut client, 10, SCRATCH, "mozaic:scratch/open", json!({})).await;
    let open = answer_where(&mut client, 10, |_| true).await;
    assert_eq!(
        open,
        json!([{"panel": "terminal:2", "kind": "mozaic:terminal", "cwd": "/tmp", "used": false}])
    );
    watch(&mut client, 11, SCRATCH, "mozaic:scratch/recent", json!({})).await;
    assert_eq!(
        answer_where(&mut client, 11, |_| true).await,
        json!([{"kind": "mozaic:terminal/shell", "text": "pwd"}])
    );
}

#[tokio::test]
#[ignore = "loads the built terminal, agent, and scratch extensions and drives a real zsh, which the real tier does"]
async fn scratch_keeps_a_shell_ready_starts_a_scratch_in_it_and_ends_its_shell_when_closed() {
    let dir = tempfile::tempdir().unwrap();
    let folders = tempfile::tempdir().unwrap();
    let (here, elsewhere) = (
        folders.path().join("here"),
        folders.path().join("elsewhere"),
    );
    std::fs::create_dir_all(&here).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    let (here, elsewhere) = (here.display().to_string(), elsewhere.display().to_string());
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in ["terminal", "agent", "scratch"] {
        std::os::unix::fs::symlink(built("extensions").join(name), builtins.join(name)).unwrap();
    }
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();

    let seated = ask(
        &mut client,
        1,
        SCRATCH,
        "mozaic:scratch/seat-spare",
        json!({"cwd": here}),
    )
    .await;
    assert_eq!(seated["_tag"], "ok", "{seated}");
    watch(&mut client, 2, SCRATCH, "mozaic:scratch/open", json!({})).await;
    let open = answer_where(&mut client, 2, |open| {
        open.as_array().is_some_and(|open| open.len() == 1)
    })
    .await;
    let spare = open[0]["panel"].as_str().unwrap().to_owned();
    assert_eq!(
        (&open[0]["cwd"], &open[0]["used"]),
        (&json!(here), &json!(false))
    );

    let shell = json!({"kind": "mozaic:terminal/shell", "cwd": here});
    let started = ask(
        &mut client,
        3,
        SCRATCH,
        "mozaic:scratch/start-scratch",
        shell,
    )
    .await;
    assert_eq!(started, json!({"_tag": "ok", "value": spare}));
    let fresh = json!({"kind": "mozaic:terminal/shell", "cwd": elsewhere});
    let other = ask(
        &mut client,
        4,
        SCRATCH,
        "mozaic:scratch/start-scratch",
        fresh,
    )
    .await;
    assert_eq!(other["_tag"], "ok", "{other}");
    assert_ne!(other["value"], json!(spare));

    watch(
        &mut client,
        5,
        &spare,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    answer_where(&mut client, 5, |session| session["ended"] == false).await;
    let closed = ask(
        &mut client,
        6,
        SCRATCH,
        "mozaic:scratch/close-scratch",
        json!({"panel": spare}),
    )
    .await;
    assert_eq!(closed["_tag"], "ok", "{closed}");
    answer_where(&mut client, 5, |session| session["ended"] == true).await;
}

#[tokio::test]
#[ignore = "loads the built terminal, scratch, and catalog extensions, which the real tier builds"]
async fn scratch_loads_without_agent_and_the_catalog_says_it_does_without() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in ["terminal", "scratch", "catalog"] {
        std::os::unix::fs::symlink(built("extensions").join(name), builtins.join(name)).unwrap();
    }
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let menu = ask(
        &mut client,
        1,
        SCRATCH,
        "mozaic:scratch/new-scratch-menu",
        json!({}),
    )
    .await;
    let labels: Vec<&str> = menu["value"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["HTTP / JSON", "Shell"]);
    watch(
        &mut client,
        2,
        "mozaic:catalog",
        "mozaic:catalog/installed",
        json!({}),
    )
    .await;
    let installed = answer_where(&mut client, 2, |installed| {
        installed.as_array().is_some_and(|installed| {
            installed
                .iter()
                .any(|extension| extension["pkg"] == SCRATCH)
        })
    })
    .await;
    let scratch = installed
        .as_array()
        .unwrap()
        .iter()
        .find(|extension| extension["pkg"] == SCRATCH)
        .unwrap();
    let uses = scratch["uses"].as_array().unwrap();
    assert!(
        uses.contains(&json!({"pkg": "mozaic:agent", "optional": true, "installed": false})),
        "{uses:?}"
    );
    assert!(
        uses.contains(&json!({"pkg": "mozaic:terminal", "optional": false, "installed": true})),
        "{uses:?}"
    );
    assert!(
        uses.iter()
            .all(|used| used["pkg"] != "mozaic:ui" && used["pkg"] != "mozaic:common"),
        "{uses:?}"
    );
}
