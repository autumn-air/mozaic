use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use mozaic_window::ToWindow;
use serde_json::{Value, json};
use tokio::net::UnixListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use super::*;

const LONG: Duration = Duration::from_secs(600);
const SOON: Duration = Duration::from_millis(20);

fn tool(name: &str, description: &str) -> Value {
    json!({"name": name, "description": description})
}

async fn announced(heard: Option<Vec<Value>>, now: Vec<Option<Vec<Value>>>) -> Vec<Value> {
    let shared = Arc::new(Mutex::new(Heard::default()));
    if let Some(list) = &heard {
        shared.lock().unwrap().answered(list);
    }
    let (look, looks) = mpsc::channel(8);
    let (replies, mut queued) = mpsc::unbounded_channel();
    for _ in &now {
        look.send(()).await.unwrap();
    }
    drop(look);
    let mut now = now.into_iter();
    announce(
        shared,
        looks,
        move || {
            let next = now.next().flatten();
            async move { next }
        },
        replies,
    )
    .await;
    let mut said = Vec::new();
    while let Some(one) = queued.recv().await {
        said.push(one);
    }
    said
}

fn changed() -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"})
}

#[tokio::test]
async fn nothing_is_announced_before_the_client_has_listed_the_tools() {
    assert!(
        announced(None, vec![Some(vec![tool("a", "A.")])])
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn a_changed_list_is_announced_once() {
    let before = vec![tool("a", "A.")];
    for after in [
        vec![tool("a", "A."), tool("b", "B.")],
        vec![tool("a", "Another.")],
        vec![],
    ] {
        let said = announced(Some(before.clone()), vec![Some(after.clone()), Some(after)]).await;
        assert_eq!(said, [changed()]);
    }
}

#[tokio::test]
async fn the_same_tools_in_another_order_or_no_answer_announce_nothing() {
    let before = vec![tool("a", "A."), tool("b", "B.")];
    let turned = vec![tool("b", "B."), tool("a", "A.")];
    assert!(
        announced(Some(before), vec![Some(turned), None])
            .await
            .is_empty()
    );
}

#[test]
fn a_look_overtaken_by_a_new_listing_is_taken_again() {
    let mut heard = Heard::default();
    assert_eq!(heard.listings(), None);
    heard.answered(&[tool("a", "A.")]);
    let since = heard.listings().unwrap();
    heard.answered(&[tool("b", "B.")]);
    assert_eq!(heard.found(since, &[tool("a", "A.")]), Looked::Overtaken);
}

async fn looked(looks: &mut mpsc::Receiver<()>) {
    tokio::time::timeout(Duration::from_secs(5), looks.recv())
        .await
        .expect("no look was asked for")
        .unwrap();
}

#[tokio::test]
async fn a_look_is_asked_for_on_connecting_on_a_reload_and_after_the_daemon_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("d.sock");
    let (look, mut looks) = mpsc::channel(8);
    let following = tokio::spawn(follow(socket.clone(), LONG, SOON, look));
    tokio::time::sleep(SOON * 3).await;
    assert!(looks.try_recv().is_err(), "nothing answers the socket yet");
    for _ in 0..2 {
        let listener = UnixListener::bind(&socket).unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let mut daemon = tokio_tungstenite::accept_async(stream).await.unwrap();
        looked(&mut looks).await;
        for message in [
            ToWindow::Restarted {
                value: "me:x".into(),
            },
            ToWindow::ExtensionsChanged,
        ] {
            let text = serde_json::to_string(&message).unwrap();
            daemon.send(Message::Text(text.into())).await.unwrap();
        }
        looked(&mut looks).await;
        assert!(looks.try_recv().is_err());
        daemon.close(None).await.unwrap();
        while daemon.next().await.is_some() {}
        drop(listener);
        std::fs::remove_file(&socket).unwrap();
    }
    following.abort();
}

#[tokio::test]
async fn a_look_is_asked_for_now_and_then_for_changes_the_daemon_doesnt_announce() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("d.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let (look, mut looks) = mpsc::channel(1);
    let following = tokio::spawn(follow(socket, SOON, SOON, look));
    let (stream, _) = listener.accept().await.unwrap();
    let _daemon = tokio_tungstenite::accept_async(stream).await.unwrap();
    for _ in 0..3 {
        looked(&mut looks).await;
    }
    following.abort();
}
