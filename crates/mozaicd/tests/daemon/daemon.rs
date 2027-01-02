use crate::common;

use std::fs::{File, TryLockError};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{Client, Daemon, answer_where, built, repo, spawn};
use mozaic_window::{
    ActivityShows, Attach, ListContributions, Problem, ToDaemon, ToWindow, Watch, WatchActivity,
};
use mozaicd::{AlreadyRunning, Paths};
use serde_json::json;

fn watch(id: u32, stream: &str, query: &str, args: serde_json::Value) -> ToDaemon {
    ToDaemon::Watch(Watch {
        id,
        strm: stream.into(),
        query: format!("mozaic:terminal/{query}"),
        args: args.to_string(),
    })
}

#[tokio::test]
#[ignore = "loads every built extension, which the real tier builds"]
async fn every_built_extension_loads_and_the_catalog_lists_it() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    common::watch(
        &mut client,
        1,
        "mozaic:catalog",
        "mozaic:catalog/installed",
        json!({}),
    )
    .await;
    let installed = answer_where(&mut client, 1, |answer| {
        answer.as_array().is_some_and(|listed| !listed.is_empty())
    })
    .await;
    let built = std::fs::read_dir(built("extensions"))
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().path().join("mozaic.toml").is_file())
        .count();
    assert_eq!(installed.as_array().unwrap().len(), built);
}

#[tokio::test]
#[ignore = "loads every built extension, which the real tier builds"]
async fn a_window_gets_every_extensions_tables_of_a_kind() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client
        .send(&ToDaemon::ListContributions(ListContributions {
            id: 1,
            kind: "theme".into(),
        }))
        .await;
    let listed = client
        .until(|message| match message {
            ToWindow::Contributions(listed) if listed.id == 1 => Some(listed.clone()),
            _ => None,
        })
        .await;
    let themes: Vec<(String, String)> = listed
        .offered
        .iter()
        .map(|offered| {
            let table: serde_json::Value = serde_json::from_str(&offered.table).unwrap();
            (
                offered.pkg.clone(),
                table["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        themes,
        ["frappe", "latte", "macchiato", "mocha"]
            .map(|id| ("mozaic:canvas".to_owned(), id.to_owned()))
    );
}

async fn contributions(
    client: &mut Client,
    id: u32,
    kind: &str,
) -> Vec<(String, serde_json::Value)> {
    client
        .send(&ToDaemon::ListContributions(ListContributions {
            id,
            kind: kind.into(),
        }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Contributions(listed) if listed.id == id => Some(
                listed
                    .offered
                    .iter()
                    .map(|offered| {
                        (
                            offered.pkg.clone(),
                            serde_json::from_str(&offered.table).unwrap(),
                        )
                    })
                    .collect(),
            ),
            _ => None,
        })
        .await
}

#[tokio::test]
#[ignore = "loads every built extension, which the real tier builds"]
async fn extensions_offer_places_and_fill_each_others() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let places: Vec<String> = contributions(&mut client, 1, "place")
        .await
        .into_iter()
        .map(|(pkg, place)| format!("{pkg}/{}", place["id"].as_str().unwrap()))
        .collect();
    assert_eq!(
        places,
        [
            "mozaic:canvas/suggestions",
            "mozaic:file/root",
            "mozaic:file/tools",
            "mozaic:terminal/prompt.head",
            "mozaic:terminal/prompt.where",
            "mozaic:terminal/prompt.status",
            "mozaic:workspace/row",
        ]
    );
    let items: Vec<String> = contributions(&mut client, 2, "item")
        .await
        .into_iter()
        .map(|(pkg, item)| {
            format!(
                "{pkg}/{} in {}",
                item["query"].as_str().unwrap(),
                item["place"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        items,
        [
            "mozaic:attention/waiting-in in mozaic:workspace/row",
            "mozaic:containers/chip in mozaic:terminal/prompt.where",
            "mozaic:containers/server-chips in mozaic:terminal/prompt.where",
            "mozaic:git/current-branch in mozaic:terminal/prompt.where",
            "mozaic:git/current-branch in mozaic:file/root",
            "mozaic:git/file-tools in mozaic:file/tools",
            "mozaic:terminal/folder in mozaic:terminal/prompt.head",
            "mozaic:terminal/port-chips in mozaic:terminal/prompt.where",
            "mozaic:workspace/suggestion in mozaic:canvas/suggestions",
        ]
    );
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn health_reports_a_live_writer() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.send(&ToDaemon::Health).await;
    let ToWindow::Health(health) = client.receive().await else {
        panic!("expected a health report");
    };
    assert_eq!(health.writer, "ok");
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn a_watch_answers_at_once() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client
        .send(&watch(1, "terminal:new", "current-session", json!({})))
        .await;
    let ToWindow::Answer(answer) = client.receive().await else {
        panic!("expected an answer");
    };
    assert_eq!((answer.id, answer.answer.as_str()), (1, "null"));
    client
        .send(&watch(
            2,
            "terminal:new",
            "last-blocks",
            json!({"count": 50}),
        ))
        .await;
    let ToWindow::Answer(answer) = client.receive().await else {
        panic!("expected an answer");
    };
    assert_eq!((answer.id, answer.answer.as_str()), (2, "[]"));
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn a_watch_of_an_unknown_query_is_unanswered() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client
        .send(&watch(3, "terminal:new", "no-such-query", json!({})))
        .await;
    let ToWindow::Unanswered(unanswered) = client.receive().await else {
        panic!("expected an unanswered watch");
    };
    assert_eq!(unanswered.id, 3);
    assert!(!unanswered.stopped);
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn an_unreadable_message_gets_an_error() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.send_text("{\"_tag\": \"surprise\"}".into()).await;
    assert!(matches!(
        client.receive().await,
        ToWindow::Error(Problem { id: None, .. })
    ));
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn a_failed_request_is_answered_with_its_id() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client
        .send(&ToDaemon::Attach(Attach {
            id: 17,
            strm: "terminal:none".into(),
        }))
        .await;
    let ToWindow::Error(problem) = client.receive().await else {
        panic!("expected an error");
    };
    assert_eq!(problem.id, Some(17));
    assert_eq!(problem.reason, "no terminal is open on `terminal:none`");
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn only_the_owner_can_open_the_socket_and_its_folder() {
    let daemon = Daemon::start();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&daemon.paths.socket()), 0o600);
    assert_eq!(mode(&daemon.paths.data), 0o700);
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn a_second_daemon_refuses_to_start_while_one_serves() {
    let daemon = Daemon::start();
    let error = spawn(daemon.paths.clone()).join().unwrap().unwrap_err();
    assert!(error.to_string().contains("already running"), "{error}");
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn stop_ends_the_daemon_and_removes_its_socket() {
    let mut daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.send(&ToDaemon::Stop).await;
    daemon.join().unwrap();
    assert!(!daemon.paths.socket().exists());
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn a_socket_left_by_a_crashed_daemon_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path()).unwrap();
    drop(std::os::unix::net::UnixListener::bind(dir.path().join("mozaicd.sock")).unwrap());
    let mut daemon = Daemon::start_with(dir, |_| {});
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.send(&ToDaemon::Stop).await;
    daemon.join().unwrap();
}

const REFUSES_WITHIN: Duration = Duration::from_secs(20);

fn without_extensions(paths: &mut Paths) {
    paths.builtins = paths.data.join("builtins");
    std::fs::create_dir_all(&paths.builtins).unwrap();
}

fn bare(dir: &Path) -> Paths {
    let mut paths = Paths::under(dir, &repo());
    without_extensions(&mut paths);
    paths
}

fn lock_of(dir: &Path) -> File {
    File::options()
        .create(true)
        .append(true)
        .open(dir.join("daemon.lock"))
        .unwrap()
}

fn held_lock(dir: &Path) -> File {
    let lock = lock_of(dir);
    lock.try_lock().unwrap();
    lock
}

fn ends_within(limit: Duration, mut ended: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while !ended() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

fn refusal(paths: Paths) -> anyhow::Error {
    let serving = spawn(paths);
    assert!(
        ends_within(REFUSES_WITHIN, || serving.is_finished()),
        "the daemon started instead of refusing"
    );
    serving.join().unwrap().unwrap_err()
}

#[test]
fn a_daemon_refuses_a_folder_another_holds_before_it_opens_anything() {
    let dir = tempfile::tempdir().unwrap();
    let paths = bare(dir.path());
    let _held = held_lock(dir.path());
    let error = refusal(paths.clone());
    assert_eq!(
        error.downcast_ref::<AlreadyRunning>().unwrap().data,
        paths.data
    );
    assert!(!paths.log().exists());
}

#[test]
fn a_daemon_starts_once_the_folder_is_free_again() {
    let dir = tempfile::tempdir().unwrap();
    let held = held_lock(dir.path());
    refusal(bare(dir.path()));
    drop(held);
    let daemon = Daemon::start_with(dir, without_extensions);
    assert!(daemon.paths.log().exists());
}

#[tokio::test]
async fn a_daemon_holds_its_folder_until_it_has_stopped() {
    let mut daemon = Daemon::start_with(tempfile::tempdir().unwrap(), without_extensions);
    let lock = lock_of(&daemon.paths.data);
    assert_eq!(lock.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert!(matches!(lock.try_lock(), Err(TryLockError::WouldBlock)));
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.send(&ToDaemon::Stop).await;
    daemon.join().unwrap();
    lock.try_lock().unwrap();
}

#[tokio::test]
async fn a_daemon_says_its_version_when_a_window_connects() {
    let daemon = Daemon::start_with(tempfile::tempdir().unwrap(), without_extensions);
    let stream = tokio::net::UnixStream::connect(daemon.paths.socket())
        .await
        .unwrap();
    let (_, answered) = tokio_tungstenite::client_async("ws://mozaicd/", stream)
        .await
        .unwrap();
    assert_eq!(answered.headers()["x-mozaic-version"], mozaicd::VERSION);
}

#[test]
fn a_daemon_holds_its_folder_until_its_databases_are_closed() {
    let dir = tempfile::tempdir().unwrap();
    let paths = bare(dir.path());
    let serving = tokio::runtime::Runtime::new().unwrap();
    let served = serving.spawn(mozaicd::serve(paths.clone()));
    assert!(ends_within(REFUSES_WITHIN, || {
        std::os::unix::net::UnixStream::connect(paths.socket()).is_ok()
    }));
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let mut client = Client::connect(&paths.socket()).await.unwrap();
        client
            .send(&ToDaemon::WatchActivity(WatchActivity {
                id: 1,
                pkg: "mozaic:terminal".into(),
                shows: ActivityShows::Records,
                count: 10,
            }))
            .await;
        client
            .until(|message| matches!(message, ToWindow::Activity(_)).then_some(()))
            .await;
        client.send(&ToDaemon::Stop).await;
        served.await.unwrap().unwrap();
    });
    let lock = lock_of(dir.path());
    assert!(matches!(lock.try_lock(), Err(TryLockError::WouldBlock)));
    drop(serving);
    lock.try_lock().unwrap();
}

#[test]
fn a_daemon_refuses_the_same_way_when_an_older_one_answers_without_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let paths = bare(dir.path());
    let _older = std::os::unix::net::UnixListener::bind(paths.socket()).unwrap();
    let error = refusal(paths.clone());
    assert!(error.is::<AlreadyRunning>(), "{error:#}");
    assert!(!paths.log().exists());
}

#[test]
fn a_daemon_starts_when_its_folder_cannot_be_locked() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("daemon.lock")).unwrap();
    let daemon = Daemon::start_with(dir, without_extensions);
    assert!(daemon.paths.log().exists());
}

#[test]
fn a_refused_daemon_exits_with_75_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let paths = bare(dir.path());
    let _held = held_lock(dir.path());
    let mut daemon = Command::new(env!("CARGO_BIN_EXE_mozaicd"))
        .env("HOME", &paths.home)
        .env("MOZAIC_DATA_DIR", &paths.data)
        .env("MOZAIC_CACHE_DIR", &paths.cache)
        .env("MOZAIC_CONFIG_DIR", &paths.config)
        .env("MOZAIC_BUILTINS", &paths.builtins)
        .env_remove("MOZAIC_SOCKET")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut status = None;
    let ended = ends_within(REFUSES_WITHIN, || {
        status = daemon.try_wait().unwrap();
        status.is_some()
    });
    if !ended {
        daemon.kill().unwrap();
        daemon.wait().unwrap();
    }
    let mut said = String::new();
    daemon.stderr.unwrap().read_to_string(&mut said).unwrap();
    assert_eq!(status.and_then(|status| status.code()), Some(75), "{said}");
    assert_eq!(
        said,
        format!(
            "mozaicd: another mozaicd is already running or starting on {}\n",
            paths.data.display()
        )
    );
}
