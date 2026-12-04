use crate::common;

use common::{Client, Daemon};
use mozaic_window::{Request, ToDaemon, ToWindow};
use serde_json::{Value, json};

fn bare(name: &str) -> Value {
    json!({
        "name": name,
        "glyph": null,
        "color": "teal",
        "panels": [{
            "id": "shell",
            "kind": "mozaic:terminal",
            "cwd": "/usr",
            "run": "ls",
            "path": null,
            "view": null,
        }],
        "groups": [],
        "places": [],
        "collapsed": [],
        "collapsedGroups": [],
        "view": null,
    })
}

async fn ask(client: &mut Client, id: u32, request: &str, payload: Value) -> Value {
    client
        .send(&ToDaemon::Request(Request {
            id,
            strm: "mozaic:workspace".into(),
            typ: format!("mozaic:workspace/{request}"),
            payload: payload.to_string(),
        }))
        .await;
    let reply = client
        .until(|message| match message {
            ToWindow::Replied(replied) if replied.id == id => Some(replied.reply.clone()),
            _ => None,
        })
        .await;
    serde_json::from_str(&reply).unwrap()
}

#[tokio::test]
#[ignore = "starts the daemon with the built extensions, which the real tier builds"]
async fn workspace_saves_lists_and_reads_templates_beside_your_settings() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let save = |replace: bool| json!({"file": "finance-ui", "template": bare("Finance UI"), "replace": replace});
    assert_eq!(
        ask(&mut client, 1, "save-template", save(false)).await,
        json!({"_tag": "ok", "value": null})
    );
    assert!(
        daemon
            .paths
            .config
            .join("workspaces/finance-ui.toml")
            .is_file()
    );
    assert_eq!(
        ask(&mut client, 2, "save-template", save(false)).await,
        json!({"_tag": "err", "value": "finance-ui.toml already exists"})
    );
    assert_eq!(
        ask(&mut client, 3, "save-template", save(true)).await["_tag"],
        "ok"
    );
    assert_eq!(
        ask(&mut client, 4, "list-templates", json!({})).await,
        json!({"_tag": "ok", "value": [{"file": "finance-ui", "name": "Finance UI"}]})
    );
    assert_eq!(
        ask(
            &mut client,
            5,
            "read-template",
            json!({"file": "finance-ui"})
        )
        .await,
        json!({"_tag": "ok", "value": bare("Finance UI")})
    );
    let outside = ask(
        &mut client,
        6,
        "read-template",
        json!({"file": "../settings"}),
    )
    .await;
    assert_eq!(outside["_tag"], "err");
    assert!(
        outside["value"]
            .as_str()
            .unwrap()
            .contains("can't name a template file")
    );
}
