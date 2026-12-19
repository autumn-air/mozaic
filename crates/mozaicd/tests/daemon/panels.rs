use crate::common;

use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use common::{Client, Daemon, answer_where, ask, built, repo, watch};
use mozaic_window::{ToDaemon, ToWindow};
use serde_json::{Value, json};

const BUILDING: Duration = Duration::from_secs(600);

fn mozaic(config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .args(args)
        .env_remove("MOZAIC_TERMINAL")
        .env_remove("MOZAIC_SOCKET")
        .env("MOZAIC_CONFIG_DIR", config)
        .env("MOZAIC_DATA_DIR", built("customized"))
        .env("MOZAIC_BUILTINS", built("extensions"))
        .env("MOZAIC_SDK", repo())
        .env("CARGO_TARGET_DIR", built("customized/target"))
        .output()
        .unwrap()
}

fn succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

async fn recorded(
    client: &mut Client,
    id: u32,
    stream: &str,
    request: &str,
    payload: Value,
) -> Value {
    client
        .send(&ToDaemon::Request(mozaic_window::Request {
            id,
            strm: stream.into(),
            typ: request.into(),
            payload: payload.to_string(),
        }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Replied(replied) if replied.id == id => {
                Some(serde_json::from_str(&replied.reply).unwrap())
            }
            ToWindow::Error(problem) if problem.id == Some(id) => {
                Some(json!({ "_tag": "err", "value": problem.reason }))
            }
            _ => None,
        })
        .await
}

fn has_label(label: &'static str) -> impl Fn(&Value) -> bool {
    move |blocks| {
        blocks
            .as_array()
            .is_some_and(|blocks| blocks.iter().any(|block| block["label"] == label))
    }
}

#[tokio::test]
#[ignore = "builds the panel template and loads the built extensions, which the real tier does"]
async fn a_panel_built_from_the_template_records_a_buttons_request_as_its_fact_and_redraws_from_the_fold()
 {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let started = Instant::now();
    let made = mozaic(&config, &["ext", "new", "tally", "--template", "panel"]);
    succeeded(&made);
    eprintln!("first build of a panel: {:?}", started.elapsed());
    assert!(started.elapsed() < BUILDING);
    let folder = config.join("extensions/tally");
    for file in [
        "mozaic.toml",
        "panel.wit",
        "src/panel.rs",
        "folds.wasm",
        "reactor.wasm",
    ] {
        assert!(folder.join(file).is_file(), "{file}");
    }
    assert!(!folder.join("Cargo.toml").exists());
    assert_eq!(
        std::fs::read_to_string(folder.join("mozaic.toml"))
            .unwrap()
            .lines()
            .count(),
        3
    );
    let tested = mozaic(&config, &["test", folder.to_str().unwrap()]);
    succeeded(&tested);

    let daemon = Daemon::start_with(dir, |_| {});
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    watch(&mut client, 1, "p1", "me:tally/view", json!({})).await;
    let empty = answer_where(&mut client, 1, |blocks| blocks[0]["value"] == "Tally: 0").await;
    assert_eq!(empty.as_array().unwrap().len(), 3);
    assert_eq!(empty[2]["_tag"], "include", "{empty}");
    assert_eq!(empty[2]["query"], "mozaic:git/current-repo", "{empty}");

    let ok = recorded(
        &mut client,
        2,
        "p1",
        "me:tally/record-line-added",
        json!({"text": "first"}),
    )
    .await;
    assert_eq!(ok["_tag"], "ok", "{ok}");
    let drawn = answer_where(&mut client, 1, has_label("first")).await;
    assert_eq!(drawn[0]["value"], "Tally: 1");

    let refused = recorded(
        &mut client,
        3,
        "p1",
        "me:tally/record-line-added",
        json!({"text": 5}),
    )
    .await;
    assert_eq!(refused["_tag"], "failed", "{refused}");
    assert!(
        refused["value"]
            .as_str()
            .unwrap()
            .contains("expected a string")
    );
    let other = ask(
        &mut client,
        4,
        "p2",
        "me:tally/record-line-added",
        json!({"text": "elsewhere"}),
    )
    .await;
    assert_eq!(other["_tag"], "ok");

    let source = folder.join("src/panel.rs");
    let text = std::fs::read_to_string(&source).unwrap();
    std::fs::write(&source, text.replace("\"Tally: {}\"", "\"Tally now: {}\"")).unwrap();
    let edited = Instant::now();
    succeeded(&mozaic(&config, &["build", folder.to_str().unwrap()]));
    let built_in = edited.elapsed();
    let redrawn = answer_where(&mut client, 1, |blocks| {
        blocks[0]["value"] == "Tally now: 1"
    })
    .await;
    eprintln!(
        "edit to build: {built_in:?}, edit to redraw: {:?}",
        edited.elapsed()
    );
    assert_eq!(redrawn[1]["label"], "first");
}
