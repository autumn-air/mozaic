mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::{Client, Daemon, answer_where, ask, built, last_turn_where, open, repo, watch};
use serde_json::{Value, json};
use tempfile::TempDir;

const TURNS: u32 = 900;
const PROVIDER: u32 = 901;
const PATIENCE: Duration = Duration::from_secs(120);

struct Live {
    client: Client,
    stream: String,
    work: TempDir,
    next_id: u32,
    _daemon: Daemon,
}

impl Live {
    async fn start() -> Self {
        let config = std::env::var("CLAUDE_CONFIG_DIR")
            .expect("run the live tests with scripts/live-agent, which points CLAUDE_CONFIG_DIR at the test login (D93)");
        assert!(
            PathBuf::from(&config).join("settings.json").is_file(),
            "{config}/settings.json is missing; scripts/live-agent writes it"
        );
        let dir = tempfile::tempdir().unwrap();
        let home = mozaic_testing::throwaway_home(dir.path(), "live");
        let builtins = dir.path().join("builtins");
        std::fs::create_dir_all(&builtins).unwrap();
        for name in ["terminal", "agent", "claude"] {
            std::os::unix::fs::symlink(built("extensions").join(name), builtins.join(name))
                .unwrap();
        }
        let daemon = Daemon::start_with(dir, |paths| {
            paths.home.clone_from(&home);
            paths.builtins = builtins;
            paths.login_shell = PathBuf::from("/bin/zsh");
        });
        let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
        client.patience = PATIENCE;
        let stream = open(&mut client, None).await;
        let mut live = Live {
            client,
            stream,
            work: tempfile::tempdir().unwrap(),
            next_id: 1000,
            _daemon: daemon,
        };
        let cwd = live.cwd();
        let wanted = live
            .ask("mozaic:agent/agent-wanted", json!({"cwd": cwd}))
            .await;
        assert_eq!(wanted["_tag"], "ok", "{wanted}");
        watch(
            &mut live.client,
            PROVIDER,
            "mozaic:agent",
            "mozaic:agent/current-provider",
            json!({}),
        )
        .await;
        answer_where(&mut live.client, PROVIDER, |provider| !provider.is_null()).await;
        let stream = live.stream.clone();
        watch(
            &mut live.client,
            TURNS,
            &stream,
            "mozaic:agent/last-turns",
            json!({"count": 5}),
        )
        .await;
        live
    }

    fn cwd(&self) -> String {
        self.work.path().display().to_string()
    }

    async fn ask(&mut self, type_name: &str, payload: Value) -> Value {
        self.next_id += 1;
        let stream = self.stream.clone();
        ask(&mut self.client, self.next_id, &stream, type_name, payload).await
    }

    async fn prompt(&mut self, text: &str) -> Value {
        let cwd = self.cwd();
        let reply = self
            .ask(
                "mozaic:agent/prompt",
                json!({"text": text, "cwd": cwd, "attachment": null, "excerpts": []}),
            )
            .await;
        assert_eq!(reply["_tag"], "ok", "{reply}");
        reply["value"].clone()
    }

    async fn turn_where(&mut self, found: impl Fn(&Value) -> bool) -> Value {
        last_turn_where(&mut self.client, TURNS, found).await
    }
}

fn text(turn: &Value) -> String {
    turn["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["_tag"] == "text")
        .filter_map(|part| part["value"].as_str())
        .collect()
}

#[tokio::test]
#[ignore = "talks to real Claude with the test login (D93); run it with scripts/live-agent"]
async fn real_claude_answers_a_plain_prompt() {
    let mut live = Live::start().await;
    live.prompt("Reply with exactly one word: pong").await;
    let turn = live.turn_where(|turn| turn["status"] != "running").await;
    assert_eq!(turn["stopReason"], "end_turn", "{turn}");
    assert!(text(&turn).to_lowercase().contains("pong"), "{turn}");
}

#[tokio::test]
#[ignore = "talks to real Claude with the test login (D93); run it with scripts/live-agent"]
async fn real_claude_asks_before_running_a_command_and_a_rejection_stops_it() {
    let mut live = Live::start().await;
    live.prompt("Use your Bash tool to run exactly this command, nothing else: touch live-marker")
        .await;
    let asking = live
        .turn_where(|turn| {
            turn["status"] != "running"
                || turn["asking"]
                    .as_array()
                    .is_some_and(|asks| !asks.is_empty())
        })
        .await;
    let ask = &asking["asking"][0];
    assert!(ask.is_object(), "Claude finished without asking: {asking}");
    let reject = ask["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["kind"] == "reject_once")
        .expect("a way to reject")["id"]
        .clone();
    let answered = live
        .ask(
            "mozaic:agent/answer-ask",
            json!({"ask": ask["ask"], "chosen": reject}),
        )
        .await;
    assert_eq!(answered["_tag"], "ok", "{answered}");
    let turn = live.turn_where(|turn| turn["status"] != "running").await;
    assert!(!live.work.path().join("live-marker").exists());
    let rejected = turn["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|tool| tool["answered"] == "rejected");
    assert!(rejected, "{turn}");
}

#[tokio::test]
#[ignore = "talks to real Claude with the test login (D93); run it with scripts/live-agent"]
async fn a_steer_reaches_a_real_running_turn() {
    let mut live = Live::start().await;
    live.prompt("Count from 1 to 60, one number per line, and nothing else.")
        .await;
    live.turn_where(|turn| turn["status"] == "running").await;
    assert_eq!(
        live.prompt("Stop counting now and reply with just the word: stopped")
            .await,
        "steered"
    );
    let turn = live.turn_where(|turn| turn["status"] != "running").await;
    let steered = turn["parts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|part| part["_tag"] == "steered");
    assert!(steered, "{turn}");
}
