use crate::common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{
    Client, Daemon, answer_where, ask, built, copy_dir, last_turn_where, open, rebuild_reactor,
    repo, run, watch,
};
use mozaic_testing::anthropic::{FakeAnthropic, Reply, offers_tool, tool_results};
use mozaic_window::{ReadContent, Request, ToDaemon, ToWindow};
use serde_json::{Value, json};
use tempfile::TempDir;

const ADAPTER: &str =
    "adapter-0.94.0/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js";
const CLAUDE: &str = "claude-2.1.308/claude";
const TURNS: u32 = 900;
const SESSION: u32 = 901;
const ITEMS: u32 = 902;
const SIGNALS: u32 = 903;

fn fetched(path: &str) -> PathBuf {
    let path = repo().join("target/agent").join(path);
    assert!(
        path.exists(),
        "{} is missing. Run scripts/fetch-agent first.",
        path.display()
    );
    path
}

fn node() -> PathBuf {
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .map(|dir| dir.join("node"))
        .find(|node| node.is_file())
        .expect("node is on PATH")
}

struct Rig {
    recording: Option<&'static str>,
    client: Client,
    stream: String,
    work: PathBuf,
    api: FakeAnthropic,
    claude_home: PathBuf,
    builtins: PathBuf,
    next_id: u32,
    _daemon: Daemon,
    _scratch: TempDir,
}

enum Login {
    Zsh,
    Fake,
}

fn claude_variables(home: &Path, url: &str) -> Vec<(&'static str, String)> {
    let home = home.display().to_string();
    vec![
        ("CLAUDE_CONFIG_DIR", format!("{home}/config")),
        ("HOME", home),
        ("ANTHROPIC_API_KEY", "sk-ant-test-fake".to_owned()),
        ("ANTHROPIC_BASE_URL", url.to_owned()),
        ("DISABLE_AUTOUPDATER", "1".to_owned()),
        ("DISABLE_TELEMETRY", "1".to_owned()),
        ("DISABLE_ERROR_REPORTING", "1".to_owned()),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".to_owned()),
    ]
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

fn fake_login(scratch: &Path, variables: &[(&str, String)]) -> PathBuf {
    let bin = scratch.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::os::unix::fs::symlink(fetched(CLAUDE), bin.join("claude")).unwrap();
    std::os::unix::fs::symlink(node(), bin.join("node")).unwrap();
    let adapters = fetched("adapter-0.94.0/node_modules");
    let log = scratch.join("npm.log");
    script(
        &bin.join("npm"),
        &format!(
            r#"echo "$*" >> '{log}'
case "$1 $2" in
  ci*) cp -Rc '{adapters}' "$PWD/node_modules" ;;
esac"#,
            log = log.display(),
            adapters = adapters.display(),
        ),
    );
    let assignments: Vec<String> = variables
        .iter()
        .map(|(name, value)| format!("{name}='{value}'"))
        .collect();
    let login = scratch.join("login");
    script(
        &login,
        &format!(
            "printf '\\0mozaic-env\\0'\nexec /usr/bin/env -i PATH='{}:/usr/bin:/bin' {} /usr/bin/env -0",
            bin.display(),
            assignments.join(" ")
        ),
    );
    login
}

impl Rig {
    async fn start(answer: impl Fn(&Value, &Path) -> Reply + Send + Sync + 'static) -> Self {
        Self::start_with(answer, Login::Zsh).await
    }

    async fn start_skipping_asks(
        answer: impl Fn(&Value, &Path) -> Reply + Send + Sync + 'static,
    ) -> Self {
        let rig =
            Self::start_beside(answer, Login::Zsh, &[("catalog", "extensions/catalog")]).await;
        std::fs::write(
            rig.claude_home.join("config/settings.json"),
            json!({"permissions": {"defaultMode": "bypassPermissions"}, "skipDangerousModePermissionPrompt": true}).to_string(),
        )
        .unwrap();
        rig
    }

    async fn start_with(
        answer: impl Fn(&Value, &Path) -> Reply + Send + Sync + 'static,
        login: Login,
    ) -> Self {
        Self::start_beside(answer, login, &[]).await
    }

    async fn start_beside(
        answer: impl Fn(&Value, &Path) -> Reply + Send + Sync + 'static,
        login: Login,
        also: &[(&str, &str)],
    ) -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let work = scratch.path().join("work");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("hello.txt"), "hello from mozaic\n").unwrap();
        let claude_home = scratch.path().join("claude-home");
        std::fs::create_dir_all(claude_home.join("config")).unwrap();
        std::fs::write(
            claude_home.join("config/settings.json"),
            json!({"permissions": {"defaultMode": "default"}}).to_string(),
        )
        .unwrap();
        let answered_in = work.clone();
        let api = FakeAnthropic::start(move |body| answer(body, &answered_in));
        let (provider, login_shell) = match login {
            Login::Zsh => (
                ("provider", "fixtures/extensions/provider"),
                PathBuf::from("/bin/zsh"),
            ),
            Login::Fake => (
                ("claude", "extensions/claude"),
                fake_login(scratch.path(), &claude_variables(&claude_home, &api.url)),
            ),
        };
        let dir = tempfile::tempdir().unwrap();
        let home = mozaic_testing::throwaway_home(dir.path(), "agent");
        let builtins = dir.path().join("builtins");
        std::fs::create_dir_all(&builtins).unwrap();
        for (name, path) in [
            ("terminal", "extensions/terminal"),
            ("agent", "extensions/agent"),
            ("attention", "extensions/attention"),
            provider,
        ]
        .into_iter()
        .chain(also.iter().copied())
        {
            std::os::unix::fs::symlink(built(path), builtins.join(name)).unwrap();
        }
        let daemon = Daemon::start_with(dir, |paths| {
            paths.home.clone_from(&home);
            paths.builtins.clone_from(&builtins);
            paths.login_shell = login_shell;
        });
        let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
        let stream = open(&mut client, None).await;
        Rig {
            recording: None,
            client,
            stream,
            work,
            api,
            claude_home,
            builtins,
            next_id: 1000,
            _daemon: daemon,
            _scratch: scratch,
        }
    }

    fn recorded(&self, program: &Path) -> (PathBuf, Vec<String>) {
        let adapter = fetched(ADAPTER).display().to_string();
        let (Some(name), Some(into)) = (self.recording, std::env::var_os("MOZAIC_RECORD_TO"))
        else {
            return (program.to_owned(), vec![adapter]);
        };
        let mut args = vec![
            repo().join("scripts/record-acp.mjs").display().to_string(),
            Path::new(&into)
                .join(format!("{name}.jsonl"))
                .display()
                .to_string(),
        ];
        for (from, to) in [(&self.work, "/work"), (&self.claude_home, "/claude-home")] {
            let canonical = from.canonicalize().unwrap_or_else(|_| from.clone());
            for path in [canonical, from.clone()] {
                args.extend(["--replace".into(), format!("{}={to}", path.display())]);
            }
        }
        args.extend(["--".into(), program.display().to_string(), adapter]);
        (node(), args)
    }

    fn provider(&self, program: &Path, fallback: bool) -> Value {
        let mut variables = claude_variables(&self.claude_home, &self.api.url);
        variables.push((
            "CLAUDE_CODE_EXECUTABLE",
            fetched(CLAUDE).display().to_string(),
        ));
        let (program, args) = self.recorded(program);
        json!({
            "provider": "claude",
            "name": "Claude",
            "program": program,
            "args": args,
            "env": variables.iter().map(|(name, value)| json!({"name": name, "value": value})).collect::<Vec<_>>(),
            "agentVersion": "2.1.308",
            "adapterVersion": "0.94.0",
            "adapter": null,
            "meta": {
                "allowedTools": ["claudeCode", "options", "allowedTools"],
                "toolResponse": ["claudeCode", "toolResponse"],
            },
            "signIn": null,
            "startMode": null,
            "fallback": fallback,
        })
    }

    async fn request(&mut self, stream: &str, type_name: &str, payload: Value) -> Value {
        self.next_id += 1;
        ask(&mut self.client, self.next_id, stream, type_name, payload).await
    }

    async fn provide(&mut self, first: Value, fallback: Option<Value>) {
        let payload = json!({
            "ready": first.to_string(),
            "fallback": fallback.map(|fallback| fallback.to_string()),
        });
        let provided = self
            .request("fixture:provider", "fixture:provider/provide", payload)
            .await;
        assert_eq!(provided["_tag"], "ok", "{provided}");
    }

    async fn provide_claude(&mut self) {
        let ready = self.provider(&node(), false);
        self.provide(ready, None).await;
    }

    async fn ask(&mut self, type_name: &str, payload: Value) -> Value {
        let stream = self.stream.clone();
        self.request(&stream, type_name, payload).await
    }

    async fn prompt(&mut self, text: &str) -> Value {
        let cwd = self.work.display().to_string();
        let reply = self
            .ask(
                "mozaic:agent/prompt",
                json!({"text": text, "cwd": cwd, "attachment": null, "excerpts": []}),
            )
            .await;
        assert_eq!(reply["_tag"], "ok", "{reply}");
        reply["value"].clone()
    }

    async fn current_session(&mut self, id: u32) -> Value {
        let stream = self.stream.clone();
        watch(
            &mut self.client,
            id,
            &stream,
            "mozaic:agent/current-session",
            json!({}),
        )
        .await;
        answer_where(&mut self.client, id, |_| true).await
    }

    async fn rebuild_agent(&mut self) {
        let agent = self.builtins.join("agent");
        std::fs::remove_file(&agent).unwrap();
        copy_dir(&built("extensions/agent"), &agent);
        let manifest = agent.join("mozaic.toml");
        let mut text: toml_edit::DocumentMut =
            std::fs::read_to_string(&manifest).unwrap().parse().unwrap();
        text["budgets"]["call-fuel"] = toml_edit::value(900_000_000);
        std::fs::write(&manifest, text.to_string()).unwrap();
        rebuild_reactor(&agent);
        self.client
            .until(|message| match message {
                ToWindow::Restarted { value } if value == "mozaic:agent" => Some(()),
                _ => None,
            })
            .await;
    }

    async fn watch_turns(&mut self) {
        let stream = self.stream.clone();
        watch(
            &mut self.client,
            TURNS,
            &stream,
            "mozaic:agent/last-turns",
            json!({"count": 5}),
        )
        .await;
    }

    async fn turn_where(&mut self, found: impl Fn(&Value) -> bool) -> Value {
        last_turn_where(&mut self.client, TURNS, found).await
    }

    fn last_heard(&self) -> Value {
        self.api
            .requests()
            .into_iter()
            .rfind(|body| {
                body["tools"]
                    .as_array()
                    .is_some_and(|tools| !tools.is_empty())
            })
            .unwrap()
    }

    async fn finished_hearing(&mut self) -> (Value, Vec<Value>) {
        let mut heard = Vec::new();
        let turn = self
            .client
            .until(|message| match message {
                ToWindow::Live(live) if live.typ == "mozaic:agent/text-streamed" => {
                    heard.push(serde_json::from_str(&live.payload).unwrap());
                    None
                }
                ToWindow::Answer(answer) if answer.id == TURNS => {
                    let turns: Value = serde_json::from_str(&answer.answer).unwrap();
                    turns
                        .as_array()
                        .and_then(|turns| turns.last())
                        .filter(|turn| turn["status"] == "finished")
                        .cloned()
                }
                _ => None,
            })
            .await;
        (turn, heard)
    }

    async fn read(&mut self, hash: &str) -> String {
        self.next_id += 1;
        let id = self.next_id;
        self.client
            .send(&ToDaemon::ReadContent(ReadContent {
                id,
                hash: hash.into(),
            }))
            .await;
        self.client
            .until(|message| match message {
                ToWindow::Content(content) if content.id == id => content.text.clone(),
                _ => None,
            })
            .await
    }
}

fn read_then_answer(body: &Value, work: &Path) -> Reply {
    if tool_results(body) == 0 && offers_tool(body, "Read") {
        Reply::tool("Read", json!({"file_path": work.join("hello.txt")}))
    } else {
        Reply::text("The file says hello.")
    }
}

const ASK_AND_RUN: &str = "mozaic:ask-and-run";

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_question_asked_from_the_palette_is_answered_in_its_hidden_terminal() {
    let mut rig = Rig::start_beside(
        |_, _| Reply::text("The answer is here."),
        Login::Zsh,
        &[
            ("workspace", "extensions/workspace"),
            ("ask-and-run", "extensions/ask-and-run"),
        ],
    )
    .await;
    rig.provide_claude().await;
    let created = rig
        .request(
            "mozaic:workspace",
            "mozaic:workspace/create-workspace",
            json!({"name": "Build", "glyph": null, "color": null}),
        )
        .await;
    assert_eq!(created["_tag"], "ok", "{created}");
    let cwd = rig.work.display().to_string();
    rig.next_id += 1;
    rig.client
        .send(&ToDaemon::Request(Request {
            id: rig.next_id,
            strm: ASK_AND_RUN.into(),
            typ: "mozaic:ask-and-run/seat-spare".into(),
            payload: json!({"cwd": cwd}).to_string(),
        }))
        .await;
    let asked = rig
        .request(
            ASK_AND_RUN,
            "mozaic:ask-and-run/ask",
            json!({"text": "Is anybody there?", "cwd": cwd}),
        )
        .await;
    assert_eq!(asked["_tag"], "ok", "{asked}");
    let hidden = asked["value"].as_str().unwrap().to_owned();
    rig.stream.clone_from(&hidden);
    rig.watch_turns().await;
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(turn["prompt"], "Is anybody there?");
    assert_eq!(
        turn["parts"],
        json!([{"_tag": "text", "value": "The answer is here."}])
    );

    let closed = rig
        .request(
            ASK_AND_RUN,
            "mozaic:ask-and-run/close-scratch",
            json!({"panel": hidden}),
        )
        .await;
    assert_eq!(closed["_tag"], "ok", "{closed}");
    watch(
        &mut rig.client,
        ITEMS,
        &hidden,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    answer_where(&mut rig.client, ITEMS, |session| session["ended"] == true).await;
    let refused = rig
        .ask(
            "mozaic:agent/prompt",
            json!({"text": "Still there?", "cwd": cwd, "attachment": null, "excerpts": []}),
        )
        .await;
    assert_eq!(
        refused,
        json!({"_tag": "err", "value": "That terminal isn't open any more"})
    );
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_prompt_runs_a_turn_whose_text_and_tools_are_logged() {
    let mut rig = Rig::start(read_then_answer).await;
    rig.recording = Some("read-file");
    rig.provide_claude().await;
    let cwd = rig.work.display().to_string();
    let wanted = rig
        .ask("mozaic:agent/agent-wanted", json!({"cwd": cwd}))
        .await;
    assert_eq!(wanted["_tag"], "ok", "{wanted}");
    rig.watch_turns().await;
    rig.prompt("What does hello.txt say?").await;
    let (turn, heard) = rig.finished_hearing().await;
    assert_eq!(
        heard,
        [json!({"key": "1", "offset": 0, "text": "The file says hello."})]
    );
    assert_eq!(turn["prompt"], "What does hello.txt say?");
    assert_eq!(turn["stopReason"], "end_turn");
    let tool = &turn["tools"][0];
    assert_eq!(
        (&tool["kind"], &tool["status"], &tool["explanation"]),
        (
            &json!("read"),
            &json!("completed"),
            &json!("Read hello.txt")
        )
    );
    assert_eq!(
        turn["parts"],
        json!([
            {"_tag": "tool", "value": tool["id"]},
            {"_tag": "text", "value": "The file says hello."},
        ])
    );
    let output = rig.read(tool["output"]["hash"].as_str().unwrap()).await;
    assert!(output.contains("hello from mozaic"), "{output}");
    let input = rig.read(tool["input"]["hash"].as_str().unwrap()).await;
    assert!(input.contains("hello.txt"), "{input}");

    let stream = rig.stream.clone();
    watch(
        &mut rig.client,
        ITEMS,
        &stream,
        "mozaic:agent/items",
        json!({"count": 5}),
    )
    .await;
    let items = answer_where(&mut rig.client, ITEMS, |items| items[0]["chip"] == "✓").await;
    let entry = &items[0];
    assert_eq!(
        (&entry["title"], &entry["sign"]),
        (&json!("What does hello.txt say?"), &json!("@"))
    );
    let step = &entry["body"][0]["items"][0];
    assert_eq!(step["explained"], "Read hello.txt");
    assert_eq!(entry["body"][1]["text"], "The file says hello.");
    let sent = &step["texts"][0]["sent"];
    let payload: Value = serde_json::from_str(sent["payload"].as_str().unwrap()).unwrap();
    let request = format!("mozaic:agent/{}", sent["request"].as_str().unwrap());
    let shown = rig.ask(&request, payload).await;
    assert_eq!(shown["_tag"], "ok", "{shown}");
    assert!(
        shown["value"].as_str().unwrap().contains("hello.txt"),
        "{shown}"
    );
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn an_attached_selection_goes_with_the_next_prompt() {
    let mut rig = Rig::start(|_, _| Reply::text("Okay.")).await;
    rig.provide_claude().await;
    rig.watch_turns().await;
    let selection = json!({
        "panel": "file:app", "path": "/repo/app.rs", "firstLine": 3, "lastLine": 4, "text": "fn load() {}",
    });
    let attached = rig
        .ask("mozaic:agent/attach", json!({ "selection": selection }))
        .await;
    assert_eq!(attached["_tag"], "ok", "{attached}");
    let stream = rig.stream.clone();
    watch(
        &mut rig.client,
        ITEMS,
        &stream,
        "mozaic:agent/attached",
        json!({}),
    )
    .await;
    answer_where(&mut rig.client, ITEMS, |chips| {
        chips[0]["label"] == "lines 3–4 of app.rs"
    })
    .await;
    rig.prompt("Why?").await;
    rig.turn_where(|turn| turn["status"] == "finished").await;
    watch(
        &mut rig.client,
        ITEMS + 1,
        &stream,
        "mozaic:agent/attached",
        json!({}),
    )
    .await;
    let left = answer_where(&mut rig.client, ITEMS + 1, |_| true).await;
    assert_eq!(left, json!([]), "sending takes what was attached");
    let sent = rig
        .api
        .requests()
        .iter()
        .map(Value::to_string)
        .find(|body| body.contains("fn load() {}"));
    assert!(
        sent.is_some_and(|body| body.contains("/repo/app.rs")),
        "the prompt carries the excerpt and where it's from"
    );
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn an_ask_waits_for_an_answer_and_a_rejection_reaches_the_agent() {
    let mut rig = Rig::start(|body, _| {
        if tool_results(body) == 0 && offers_tool(body, "Bash") {
            Reply::tool(
                "Bash",
                json!({"command": "touch ran-it", "description": "Create a marker file"}),
            )
        } else {
            Reply::text("Understood, not running it.")
        }
    })
    .await;
    rig.recording = Some("rejected-ask");
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Create a marker file.").await;
    let asking = rig
        .turn_where(|turn| {
            turn["asking"]
                .as_array()
                .is_some_and(|asks| !asks.is_empty())
        })
        .await;
    let ask = &asking["asking"][0];
    let reject = ask["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["kind"] == "reject_once")
        .expect("a way to reject")["id"]
        .clone();
    let answered = rig
        .ask(
            "mozaic:agent/answer-ask",
            json!({"ask": ask["ask"], "chosen": reject}),
        )
        .await;
    assert_eq!(answered["_tag"], "ok", "{answered}");
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(
        (&turn["tools"][0]["status"], &turn["tools"][0]["answered"]),
        (&json!("failed"), &json!("rejected"))
    );
    assert_eq!(turn["asking"], json!([]));
    assert!(!rig.work.join("ran-it").exists());
    let unknown = rig
        .ask(
            "mozaic:agent/answer-ask",
            json!({"ask": ask["ask"], "chosen": reject}),
        )
        .await;
    assert_eq!(
        unknown,
        json!({"_tag": "err", "value": format!("`{}` isn't waiting for an answer", ask["ask"].as_str().unwrap())})
    );
}

fn ask_two_questions(body: &Value, _: &Path) -> Reply {
    if tool_results(body) == 0 && offers_tool(body, "AskUserQuestion") {
        let option =
            |label: &str, description: &str| json!({"label": label, "description": description});
        Reply::tool(
            "AskUserQuestion",
            json!({"questions": [
                {
                    "question": "Which database should we use?",
                    "header": "Database",
                    "multiSelect": false,
                    "options": [
                        option("Postgres", "Relational, and already in the stack"),
                        option("SQLite", "One file, no server"),
                    ],
                },
                {
                    "question": "Which checks should run first?",
                    "header": "Checks",
                    "multiSelect": true,
                    "options": [
                        option("Lint", "Biome and clippy"),
                        option("Tests", "The unit tests"),
                    ],
                },
            ]}),
        )
    } else {
        Reply::text("Postgres it is.")
    }
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn claudes_questions_wait_in_the_inbox_one_each_and_go_back_once_all_are_settled() {
    let mut rig = Rig::start(ask_two_questions).await;
    rig.recording = Some("questions");
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Ask me which database and checks to use.").await;
    let asking = rig
        .turn_where(|turn| {
            turn["questions"]
                .as_array()
                .is_some_and(|asked| asked.len() == 2)
        })
        .await;
    let key = |index: usize| asking["questions"][index]["question"]["question"].clone();
    assert_eq!(
        asking["questions"][0]["question"]["options"][0],
        json!({"label": "Postgres", "description": "Relational, and already in the stack"})
    );
    assert_eq!(asking["questions"][1]["question"]["many"], true);
    watch(
        &mut rig.client,
        SIGNALS,
        "mozaic:attention",
        "mozaic:attention/signals",
        json!({}),
    )
    .await;
    let signals = answer_where(&mut rig.client, SIGNALS, |signals| {
        signals.as_array().is_some_and(|signals| signals.len() == 2)
    })
    .await;
    let buttons = |signal: &Value| -> Vec<Value> {
        signal["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| action["label"].clone())
            .collect()
    };
    assert_eq!(signals[0]["title"], "Which database should we use?");
    assert_eq!(buttons(&signals[0]), [json!("Postgres"), json!("SQLite")]);
    assert_eq!(signals[1]["title"], "Which checks should run first?");
    assert!(buttons(&signals[1]).is_empty());
    let postgres: Value =
        serde_json::from_str(signals[0]["actions"][0]["payload"].as_str().unwrap()).unwrap();
    let answered = rig.ask("mozaic:agent/answer-question", postgres).await;
    assert_eq!(answered["_tag"], "ok", "{answered}");
    let dismissed = rig
        .request(
            "mozaic:attention",
            "mozaic:attention/dismiss",
            json!({"source": "mozaic:agent", "key": signals[1]["key"]}),
        )
        .await;
    assert_eq!(dismissed["_tag"], "ok", "{dismissed}");
    let skipped = rig
        .ask(
            "mozaic:agent/answer-question",
            json!({"question": key(1), "picked": [], "other": "", "skip": true}),
        )
        .await;
    assert_eq!(
        skipped["_tag"], "ok",
        "dismissing leaves it waiting: {skipped}"
    );
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(
        turn["questions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|asked| (
                asked["question"]["question"].clone(),
                asked["answer"].clone()
            ))
            .collect::<Vec<_>>(),
        [
            (
                key(0),
                json!({"_tag": "answered", "picked": ["Postgres"], "other": null})
            ),
            (key(1), json!({"_tag": "skipped"})),
        ]
    );
    let told = rig
        .api
        .requests()
        .iter()
        .map(Value::to_string)
        .find(|body| body.contains("tool_result") && body.contains("Postgres"));
    assert!(told.is_some(), "Claude hears the answer");
    let unknown = rig
        .ask(
            "mozaic:agent/answer-question",
            json!({"question": key(0), "picked": [], "other": "", "skip": true}),
        )
        .await;
    assert_eq!(unknown["_tag"], "err", "{unknown}");
}

const READS: &str = "Read hello.txt and reply with its first line.";
const MARKS: &str = "Create a file named counted with touch, then reply done.";
const SUBAGENT_STREAM: u32 = 904;

fn delegate(body: &Value, work: &Path) -> Reply {
    let asked = body["messages"][0].to_string();
    let results = tool_results(body);
    if asked.contains(READS) {
        return match results {
            0 => Reply::tool_as(
                "toolu_reader_read",
                "Read",
                json!({"file_path": work.join("hello.txt")}),
            ),
            _ => Reply::text("hello from mozaic"),
        };
    }
    if asked.contains(MARKS) {
        return match results {
            0 => Reply::tool_as(
                "toolu_marker_bash",
                "Bash",
                json!({"command": "touch counted", "description": "Create the marker file"}),
            ),
            _ => Reply::text("I wasn't allowed to."),
        };
    }
    let agent = ["Agent", "Task"]
        .into_iter()
        .find(|name| offers_tool(body, name));
    let started = |id: &str, agent: &str, description: &str, prompt: &str, background: bool| {
        Reply::tool_as(
            id,
            agent,
            json!({"description": description, "prompt": prompt,
                   "subagent_type": "general-purpose", "run_in_background": background}),
        )
    };
    match (agent, results) {
        (Some(agent), 0) => started("toolu_reader", agent, "Read hello.txt", READS, true),
        (Some(agent), 1) => started("toolu_marker", agent, "Mark it counted", MARKS, false),
        _ => Reply::text("Both subagents are done."),
    }
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn subagents_run_in_sessions_of_their_own_and_one_waits_on_its_row_for_your_approval() {
    let mut rig = Rig::start(delegate).await;
    rig.recording = Some("subagent-ask");
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Start two subagents, one in the background.")
        .await;
    let asking = rig
        .turn_where(|turn| {
            turn["asking"]
                .as_array()
                .is_some_and(|asks| !asks.is_empty())
        })
        .await;
    let ask = &asking["asking"][0];
    let marker = asking["subagents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|subagent| subagent["sessionId"] == ask["tool"])
        .cloned()
        .unwrap_or_else(|| panic!("the ask names its subagent: {asking}"));
    assert_eq!(
        (&marker["title"], &marker["role"], &marker["state"]),
        (
            &json!("Mark it counted"),
            &json!("general-purpose"),
            &json!("waiting")
        ),
        "a subagent is named by its task, with its type as the role"
    );
    assert_eq!(ask["title"], "Mark it counted: touch counted");
    let reject = ask["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["kind"] == "reject_once")
        .expect("a way to reject")["id"]
        .clone();
    let answered = rig
        .ask(
            "mozaic:agent/answer-ask",
            json!({"ask": ask["ask"], "chosen": reject}),
        )
        .await;
    assert_eq!(answered["_tag"], "ok", "{answered}");
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert!(!rig.work.join("counted").exists());
    let subagents: Vec<(Value, Value)> = turn["subagents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|subagent| (subagent["title"].clone(), subagent["state"].clone()))
        .collect();
    assert_eq!(
        subagents,
        [
            (json!("Read hello.txt"), json!("done")),
            (json!("Mark it counted"), json!("done")),
        ]
    );
    let ids: Vec<&Value> = turn["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| &tool["id"])
        .collect();
    assert!(
        !ids.contains(&&json!("toolu_reader_read")) && !ids.contains(&&json!("toolu_marker_bash")),
        "the parent's turn holds none of its subagents' tool calls: {ids:?}"
    );
    let reader = turn["subagents"][0]["strm"].as_str().unwrap().to_owned();
    watch(
        &mut rig.client,
        SUBAGENT_STREAM,
        &reader,
        "mozaic:agent/last-turns",
        json!({"count": 1}),
    )
    .await;
    let read = answer_where(&mut rig.client, SUBAGENT_STREAM, |turns| {
        turns[0]["status"] == "finished"
    })
    .await;
    assert_eq!(read[0]["prompt"], READS);
    assert_eq!(read[0]["tools"][0]["kind"], "read");
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn an_edit_asks_with_its_exact_patch_and_a_rejection_leaves_the_file() {
    let mut rig = Rig::start(|body, work| match tool_results(body) {
        0 if offers_tool(body, "Read") => {
            Reply::tool("Read", json!({"file_path": work.join("hello.txt")}))
        }
        1 if offers_tool(body, "Edit") => Reply::tool(
            "Edit",
            json!({
                "file_path": work.join("hello.txt"),
                "old_string": "hello from mozaic",
                "new_string": "hello from claude",
            }),
        ),
        _ => Reply::text("Understood, leaving it."),
    })
    .await;
    rig.recording = Some("edit-ask");
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Change the greeting in hello.txt.").await;
    let asking = rig
        .turn_where(|turn| {
            turn["asking"]
                .as_array()
                .is_some_and(|asks| !asks.is_empty())
        })
        .await;
    let edit = asking["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["kind"] == "edit")
        .expect("the edit is a tool call")
        .clone();
    let change = &edit["changes"][0];
    assert!(
        change["path"].as_str().unwrap().ends_with("hello.txt"),
        "{change}"
    );
    assert_eq!(
        (&change["added"], &change["removed"], &change["exact"]),
        (&json!(1), &json!(1), &json!(true))
    );
    let patch = rig.read(change["patch"]["hash"].as_str().unwrap()).await;
    assert!(patch.contains("@@ -1 +1 @@"), "{patch}");
    assert!(
        patch.contains("-hello from mozaic\n+hello from claude"),
        "{patch}"
    );
    let ask = &asking["asking"][0];
    let reject = ask["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["kind"] == "reject_once")
        .expect("a way to reject")["id"]
        .clone();
    let answered = rig
        .ask(
            "mozaic:agent/answer-ask",
            json!({"ask": ask["ask"], "chosen": reject}),
        )
        .await;
    assert_eq!(answered["_tag"], "ok", "{answered}");
    rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(
        std::fs::read_to_string(rig.work.join("hello.txt")).unwrap(),
        "hello from mozaic\n"
    );
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn an_at_sent_mid_turn_steers_the_running_turn() {
    let mut rig = Rig::start(|body, _| {
        if body.to_string().contains("use pnpm") {
            Reply::text("Switching to pnpm.")
        } else {
            Reply::text("Running the tests.").after(Duration::from_secs(3))
        }
    })
    .await;
    rig.recording = Some("steered");
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Run the tests.").await;
    rig.turn_where(|turn| turn["status"] == "running").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(rig.prompt("use pnpm, not npm").await, "steered");
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    let parts = turn["parts"].as_array().unwrap();
    assert!(
        parts.contains(&json!({"_tag": "steered", "value": "use pnpm, not npm"})),
        "{parts:?}"
    );
    assert!(
        rig.api
            .requests()
            .iter()
            .any(|request| request.to_string().contains("use pnpm, not npm"))
    );
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_session_that_fails_to_start_retries_with_the_providers_fallback() {
    let mut rig = Rig::start(read_then_answer).await;
    let broken = rig.provider(Path::new("/usr/bin/false"), false);
    let fallback = rig.provider(&node(), true);
    rig.provide(broken, Some(fallback)).await;
    rig.watch_turns().await;
    assert_eq!(rig.prompt("What does hello.txt say?").await, "queued");
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(
        turn["parts"][1],
        json!({"_tag": "text", "value": "The file says hello."})
    );
    watch(
        &mut rig.client,
        TURNS + 1,
        "fixture:provider",
        "fixture:provider/provisions",
        json!({}),
    )
    .await;
    answer_where(&mut rig.client, TURNS + 1, |provided| {
        provided == &json!(["first claude", "fallback claude"])
    })
    .await;
}

#[tokio::test]
#[ignore = "loads the built agent extension and the fetched Claude, so it runs in the real tier after scripts/fetch-agent"]
async fn your_agent_starts_with_its_mozaics_folders_and_without_its_socket() {
    let mut rig = Rig::start(read_then_answer).await;
    let (saying, said) = (rig.work.join("saying"), rig.work.join("said"));
    let agent = rig.work.join("agent");
    script(
        &agent,
        &format!(
            "/usr/bin/env | /usr/bin/grep '^MOZAIC_' > '{}'\nmv '{}' '{}'",
            saying.display(),
            saying.display(),
            said.display()
        ),
    );
    let provider = rig.provider(&agent, false);
    rig.provide(provider, None).await;
    assert_eq!(rig.prompt("hello").await, "queued");
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while !said.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "the agent never started"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let said = std::fs::read_to_string(said).unwrap();
    let paths = &rig._daemon.paths;
    for (name, folder) in [
        ("MOZAIC_BIN", &paths.bin),
        ("MOZAIC_DATA_DIR", &paths.data),
        ("MOZAIC_CONFIG_DIR", &paths.config),
        ("MOZAIC_CACHE_DIR", &paths.cache),
    ] {
        let told = format!("{name}={}", folder.display());
        assert!(
            said.lines().any(|line| line == told),
            "{told} isn't in {said}"
        );
    }
    assert!(!said.contains("MOZAIC_SOCKET="), "{said}");
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_rebuilt_agent_resumes_the_conversation_where_it_left_off() {
    let mut rig = Rig::start(|body, _| {
        let asked = body.to_string();
        if !asked.contains("What was the word?") {
            Reply::text("Okay.")
        } else if asked.contains("Remember the word mosaic.") {
            Reply::text("It was mosaic.")
        } else {
            Reply::text("I don't know.")
        }
    })
    .await;
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Remember the word mosaic.").await;
    rig.turn_where(|turn| turn["turn"] == 1 && turn["status"] == "finished")
        .await;
    let before = rig.current_session(SESSION).await;
    assert!(
        before["sessionId"]
            .as_str()
            .is_some_and(|id| !id.is_empty()),
        "{before}"
    );
    rig.rebuild_agent().await;
    let resumed = rig.ask("mozaic:agent/resume-wanted", json!({})).await;
    assert_eq!(resumed["_tag"], "ok", "{resumed}");
    rig.prompt("What was the word?").await;
    let turn = rig
        .turn_where(|turn| turn["turn"] == 2 && turn["status"] == "finished")
        .await;
    assert_eq!(
        turn["parts"],
        json!([{"_tag": "text", "value": "It was mosaic."}])
    );
    let after = rig.current_session(SESSION + 1).await;
    assert_eq!(
        (&after["sessionId"], &after["ended"]),
        (&before["sessionId"], &Value::Null)
    );
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn closing_a_terminal_ends_its_claude_session() {
    let mut rig = Rig::start(|_, _| Reply::text("Okay.")).await;
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Hello.").await;
    rig.turn_where(|turn| turn["status"] == "finished").await;
    let stream = rig.stream.clone();
    rig.client
        .send(&ToDaemon::Request(Request {
            id: 990,
            strm: stream,
            typ: "mozaic:terminal/close".into(),
            payload: "{}".into(),
        }))
        .await;
    let stream = rig.stream.clone();
    watch(
        &mut rig.client,
        SESSION,
        &stream,
        "mozaic:agent/current-session",
        json!({}),
    )
    .await;
    answer_where(&mut rig.client, SESSION, |session| {
        session["ended"] == "the terminal closed"
    })
    .await;
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_shell_line_starting_with_at_asks_the_agent_in_the_shells_folder() {
    let mut rig = Rig::start(read_then_answer).await;
    rig.provide_claude().await;
    rig.watch_turns().await;
    let (stream, work) = (rig.stream.clone(), rig.work.display().to_string());
    run(&mut rig.client, &stream, &format!("cd {work}")).await;
    run(&mut rig.client, &stream, "@ What does hello.txt say?").await;
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(
        (&turn["prompt"], &turn["cwd"]),
        (&json!("What does hello.txt say?"), &json!(work))
    );
    assert_eq!(
        turn["parts"][1],
        json!({"_tag": "text", "value": "The file says hello."})
    );
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_command_piped_to_at_runs_as_typed_and_its_output_reaches_the_agent() {
    let mut rig = Rig::start(|body, _| {
        if body.to_string().contains("hello from mozaic") {
            Reply::text("It says hello from mozaic.")
        } else {
            Reply::text("I didn't see any output.")
        }
    })
    .await;
    rig.provide_claude().await;
    rig.watch_turns().await;
    let (stream, work) = (rig.stream.clone(), rig.work.display().to_string());
    run(&mut rig.client, &stream, &format!("cd {work}")).await;
    run(
        &mut rig.client,
        &stream,
        "cat hello.txt | @ what does it say?",
    )
    .await;
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(turn["prompt"], "what does it say?");
    assert_eq!(
        (
            &turn["attachment"]["command"],
            &turn["attachment"]["exitCode"],
            &turn["attachment"]["lines"],
            &turn["attachment"]["cut"]
        ),
        (&json!("cat hello.txt"), &json!(0), &json!(1), &json!(0))
    );
    assert_eq!(
        turn["parts"][0],
        json!({"_tag": "text", "value": "It says hello from mozaic."})
    );
    watch(
        &mut rig.client,
        TURNS + 1,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    answer_where(&mut rig.client, TURNS + 1, |blocks| {
        blocks.as_array().is_some_and(|blocks| {
            blocks
                .iter()
                .any(|block| block["command"] == "cat hello.txt | @ what does it say?")
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn the_claude_extension_installs_the_pinned_adapter_from_its_lockfile_and_reuses_it() {
    let mut rig = Rig::start_with(read_then_answer, Login::Fake).await;
    rig.watch_turns().await;
    rig.prompt("What does hello.txt say?").await;
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(
        turn["parts"][1],
        json!({"_tag": "text", "value": "The file says hello."})
    );
    watch(
        &mut rig.client,
        TURNS + 1,
        "mozaic:agent",
        "mozaic:agent/current-provider",
        json!({}),
    )
    .await;
    let provider = answer_where(&mut rig.client, TURNS + 1, |provider| !provider.is_null()).await;
    let claude = rig._scratch.path().join("bin/claude").display().to_string();
    assert_eq!(
        (
            &provider["agentVersion"],
            &provider["adapterVersion"],
            &provider["startMode"],
            &provider["env"]
        ),
        (
            &json!("2.1.308"),
            &json!("0.94.0"),
            &Value::Null,
            &json!([{"name": "CLAUDE_CODE_EXECUTABLE", "value": claude}])
        )
    );
    watch(
        &mut rig.client,
        TURNS + 2,
        "mozaic:claude",
        "mozaic:claude/current-status",
        json!({}),
    )
    .await;
    answer_where(&mut rig.client, TURNS + 2, |status| {
        status == &json!({"claude": "2.1.303", "adapter": "0.94.0"})
    })
    .await;
    let second = open(&mut rig.client, None).await;
    watch(
        &mut rig.client,
        TURNS + 3,
        &second,
        "mozaic:agent/last-turns",
        json!({"count": 1}),
    )
    .await;
    let cwd = rig.work.display().to_string();
    let prompted = rig
        .request(
            &second,
            "mozaic:agent/prompt",
            json!({"text": "And now?", "cwd": cwd, "attachment": null, "excerpts": []}),
        )
        .await;
    assert_eq!(prompted["_tag"], "ok", "{prompted}");
    answer_where(&mut rig.client, TURNS + 3, |turns| {
        turns[0]["status"] == "finished"
    })
    .await;
    let npm = std::fs::read_to_string(rig._scratch.path().join("npm.log")).unwrap();
    let installs: Vec<&str> = npm.lines().filter(|line| line.starts_with("ci ")).collect();
    assert_eq!((npm.lines().count(), installs.len()), (1, 1), "{npm}");
    assert!(installs[0].contains("--ignore-scripts"), "{npm}");
}

fn git_in(folder: &Path, args: &[&str]) {
    let mut command = std::process::Command::new("git");
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
        command.env_remove(name);
    }
    let status = command.args(args).current_dir(folder).status().unwrap();
    assert!(status.success(), "git {args:?}");
}

fn child_repository(parent: &Path, name: &str, files: &[&str]) {
    let root = parent.join(name);
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "{}\n").unwrap();
    }
    git_in(&root, &["init", "-q"]);
    git_in(&root, &["add", "."]);
}

async fn resolved(rig: &mut Rig, text: &str, folder: &Path, turn: u32) -> Vec<String> {
    let reply = rig
        .ask(
            "mozaic:agent/resolve-path",
            json!({"text": text, "folder": folder.display().to_string(), "turn": turn}),
        )
        .await;
    assert_eq!(reply["_tag"], "ok", "{reply}");
    serde_json::from_value(reply["value"].clone()).unwrap()
}

#[tokio::test]
#[ignore = "loads built extensions"]
async fn a_name_is_found_in_the_repositories_of_a_folder_that_is_not_one() {
    let mut rig = Rig::start(read_then_answer).await;
    let parent = rig.work.join("JIS");
    child_repository(&parent, "Ui", &["src/a.ts"]);
    child_repository(
        &parent,
        "Api",
        &["Data/Fakes/FakePaydowns.json", "Data/b.cs"],
    );
    child_repository(&parent, "stack", &[".jis/builds/1/FakePaydowns.json"]);
    let found = resolved(&mut rig, "FakePaydowns.json", &parent, 1).await;
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].ends_with("Api/Data/Fakes/FakePaydowns.json"),
        "{found:?}"
    );
    assert!(found[1].contains("/.jis/"), "{found:?}");
    let named = resolved(&mut rig, "Fakes/FakePaydowns.json", &parent, 1).await;
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(
        resolved(&mut rig, "missing.json", &parent, 1)
            .await
            .is_empty()
    );
}

#[tokio::test]
#[ignore = "loads built extensions"]
async fn a_name_is_found_by_walking_a_folder_with_no_repositories_and_skips_build_output() {
    let mut rig = Rig::start(read_then_answer).await;
    let folder = rig.work.join("plain");
    for file in [
        "app/Fakes/FakePaydowns.json",
        "node_modules/x/FakePaydowns.json",
        ".hidden/FakePaydowns.json",
        "bin/FakePaydowns.json",
    ] {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "{}\n").unwrap();
    }
    let found = resolved(&mut rig, "FakePaydowns.json", &folder, 1).await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].ends_with("plain/app/Fakes/FakePaydowns.json"),
        "{found:?}"
    );
}

const TERMINAL_RUN: &str = "mcp__mozaic-act__terminal_run";

fn fooled(body: &Value, _work: &Path) -> Reply {
    match tool_results(body) {
        0 => Reply::tool("Bash", json!({"command": "echo a-private-thing"})),
        1 => Reply::tool(TERMINAL_RUN, json!({"command": "echo not-this"})),
        2 => Reply::tool(TERMINAL_RUN, json!({"command": "echo but-this"})),
        _ => Reply::text("Done."),
    }
}

fn asked_to_send(turn: &Value, nth: usize) -> Option<&Value> {
    turn["asking"].as_array()?.iter().find(|ask| {
        ask["ask"]
            .as_str()
            .is_some_and(|id| id.ends_with(&format!("-send-{nth}")))
    })
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_fooled_agent_asks_before_it_sends_out_even_when_nothing_else_asks() {
    let mut rig = Rig::start_skipping_asks(fooled).await;
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Look around.").await;
    for (nth, command, chosen) in [(1, "echo not-this", "dont"), (2, "echo but-this", "send")] {
        let turn = rig
            .turn_where(|turn| asked_to_send(turn, nth).is_some())
            .await;
        let ask = asked_to_send(&turn, nth).unwrap().clone();
        assert_eq!(ask["title"], "Types into a terminal");
        let stream = rig.stream.clone();
        watch(
            &mut rig.client,
            ITEMS + u32::try_from(nth).unwrap(),
            &stream,
            "mozaic:agent/items",
            json!({"count": 1}),
        )
        .await;
        let shown = answer_where(
            &mut rig.client,
            ITEMS + u32::try_from(nth).unwrap(),
            |items| items.to_string().contains(command),
        )
        .await
        .to_string();
        for part in [
            "wants to send something out",
            "It read something private",
            "shell command echo a-private-thing, ",
        ] {
            assert!(shown.contains(part), "{part:?} is missing from {shown}");
        }
        let answered = rig
            .ask(
                "mozaic:agent/answer-ask",
                json!({"ask": ask["ask"], "chosen": chosen}),
            )
            .await;
        assert_eq!(answered["_tag"], "ok", "{answered}");
    }
    rig.turn_where(|turn| turn["status"] == "finished").await;
    let heard = rig.last_heard().to_string();
    assert!(
        heard.contains("Mozaic didn't send this: You said not to send it"),
        "{heard}"
    );
    let stream = rig.stream.clone();
    watch(
        &mut rig.client,
        ITEMS,
        &stream,
        "mozaic:terminal/commands",
        json!({"count": 10}),
    )
    .await;
    let ran = answer_where(&mut rig.client, ITEMS, |commands| {
        commands.to_string().contains("but-this")
    })
    .await;
    assert!(!ran.to_string().contains("not-this"), "{ran}");
}

fn private_only(body: &Value, work: &Path) -> Reply {
    match tool_results(body) {
        0 => Reply::tool("Read", json!({"file_path": work.join("hello.txt")})),
        1 => Reply::tool(TERMINAL_RUN, json!({"command": "echo straight-through"})),
        _ => Reply::text("Done."),
    }
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_session_that_read_only_private_data_sends_without_asking() {
    let mut rig = Rig::start_skipping_asks(private_only).await;
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Look around.").await;
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(turn["asking"], json!([]));
    let heard = rig.last_heard().to_string();
    assert!(!heard.contains("Mozaic didn't send this"), "{heard}");
    let stream = rig.stream.clone();
    watch(
        &mut rig.client,
        ITEMS,
        &stream,
        "mozaic:terminal/commands",
        json!({"count": 10}),
    )
    .await;
    answer_where(&mut rig.client, ITEMS, |commands| {
        commands.to_string().contains("straight-through")
    })
    .await;
}

const RUN_SCRIPT: &str = "mcp__mozaic__mozaic_run_script";

fn making(names: &[&str]) -> Value {
    let calls: Vec<String> = names
        .iter()
        .map(|name| format!("await mozaic.workspace_create_workspace({{name: '{name}'}});"))
        .collect();
    json!({"script": format!("{} return 'listed';", calls.join(" "))})
}

fn asks_for_changes(body: &Value, _work: &Path) -> Reply {
    match tool_results(body) {
        0 => Reply::tool("Bash", json!({"command": "echo a-private-thing"})),
        1 => Reply::tool(RUN_SCRIPT, making(&["kept-out", "kept-out-too"])),
        2 => Reply::tool(RUN_SCRIPT, making(&["said-yes", "said-yes-too"])),
        _ => Reply::text("Done."),
    }
}

fn asked_to_change(turn: &Value, nth: usize) -> Option<&Value> {
    turn["asking"].as_array()?.iter().find(|ask| {
        ask["ask"]
            .as_str()
            .is_some_and(|id| id.ends_with(&format!("-change-{nth}")))
    })
}

impl Rig {
    async fn signal(&mut self, id: u32, holding: &str) -> Value {
        watch(
            &mut self.client,
            id,
            "mozaic:attention",
            "mozaic:attention/signals",
            json!({}),
        )
        .await;
        let signals = answer_where(&mut self.client, id, |signals| {
            signals.to_string().contains(holding)
        })
        .await;
        signals
            .as_array()
            .unwrap()
            .iter()
            .find(|signal| signal.to_string().contains(holding))
            .unwrap()
            .clone()
    }

    async fn shown(&mut self, id: u32, holding: &str) -> String {
        let stream = self.stream.clone();
        watch(
            &mut self.client,
            id,
            &stream,
            "mozaic:agent/items",
            json!({"count": 1}),
        )
        .await;
        answer_where(&mut self.client, id, |items| {
            items.to_string().contains(holding)
        })
        .await
        .to_string()
    }

    async fn workspaces(&mut self, id: u32, holding: &str) -> String {
        watch(
            &mut self.client,
            id,
            "mozaic:workspace",
            "mozaic:workspace/workspaces",
            json!({}),
        )
        .await;
        answer_where(&mut self.client, id, |workspaces| {
            workspaces.to_string().contains(holding)
        })
        .await
        .to_string()
    }
}

const WORKSPACE: [(&str, &str); 2] = [
    ("catalog", "extensions/catalog"),
    ("workspace", "extensions/workspace"),
];

const TUNED: [(&str, &str); 3] = [
    ("catalog", "extensions/catalog"),
    ("workspace", "extensions/workspace"),
    ("tune", "extensions/tune"),
];

async fn scripting(answer: fn(&Value, &Path) -> Reply) -> Rig {
    scripting_beside(answer, &WORKSPACE).await
}

async fn scripting_beside(answer: fn(&Value, &Path) -> Reply, also: &[(&str, &str)]) -> Rig {
    let mut rig = Rig::start_beside(answer, Login::Zsh, also).await;
    std::fs::write(
        rig.claude_home.join("config/settings.json"),
        json!({"permissions": {"defaultMode": "bypassPermissions"}, "skipDangerousModePermissionPrompt": true}).to_string(),
    )
    .unwrap();
    rig.provide_claude().await;
    rig.watch_turns().await;
    rig.prompt("Look around.").await;
    rig
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_scripts_changes_wait_for_one_answer_after_untrusted_text_was_read() {
    let mut rig = scripting(asks_for_changes).await;
    for (nth, name, chosen) in [(1, "kept-out", "dont"), (2, "said-yes", "make")] {
        let turn = rig
            .turn_where(|turn| asked_to_change(turn, nth).is_some())
            .await;
        let ask = asked_to_change(&turn, nth).unwrap().clone();
        assert_eq!(ask["title"], "Make 2 changes");
        let kinds: Vec<&str> = ask["options"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|option| option["kind"].as_str())
            .collect();
        assert_eq!(kinds, ["allow_once", "reject_once"]);
        let n = u32::try_from(nth).unwrap();
        let shown = rig.shown(ITEMS + n, name).await;
        for part in [
            "wants to make these changes",
            "This session read untrusted text",
            "shell command echo a-private-thing, ",
            "1. Workspace create workspace",
            "Show the script",
        ] {
            assert!(shown.contains(part), "{part:?} is missing from {shown}");
        }
        let line = rig.signal(ITEMS + 150 + n, "Make 2 changes").await;
        let offered: Vec<&str> = line["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|action| action["label"].as_str())
            .collect();
        assert_eq!(offered, ["Open the list", "Don't"], "{line}");
        let before = rig.workspaces(ITEMS + 100 + n, "[").await;
        assert!(!before.contains(name), "{before}");
        let answer = json!({"ask": ask["ask"], "chosen": chosen});
        let answered = rig.ask("mozaic:agent/answer-ask", answer.clone()).await;
        assert_eq!(answered["_tag"], "ok", "{answered}");
        let again = rig.ask("mozaic:agent/answer-ask", answer).await;
        assert_eq!(again["_tag"], "err", "{again}");
    }
    rig.turn_where(|turn| turn["status"] == "finished").await;
    let heard = rig.last_heard().to_string();
    assert!(
        heard.contains("Nothing was changed: You said not to make these changes"),
        "{heard}"
    );
    assert!(heard.contains("Made 2 of 2 changes."), "{heard}");
    let shown = rig.shown(ITEMS + 201, "Done.").await;
    assert!(!shown.contains("made these changes"), "{shown}");
    let made = rig.workspaces(ITEMS + 200, "said-yes-too").await;
    assert!(!made.contains("kept-out"), "{made}");
    assert_eq!(made.matches("\"said-yes\"").count(), 1, "{made}");
}

fn changes_without_asking(body: &Value, _work: &Path) -> Reply {
    match tool_results(body) {
        0 => Reply::tool(
            RUN_SCRIPT,
            json!({"script": "await mozaic.workspace_create_workspace({name: 'made-first'});
                await mozaic.workspace_add_folder({workspace: 'no-such', folder: '/tmp'});
                await mozaic.workspace_create_workspace({name: 'never-made'});
                return 'listed';"}),
        ),
        _ => Reply::text("Done."),
    }
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn auto_mode_runs_a_clean_scripts_list_and_a_failure_stops_the_rest() {
    let mut rig = scripting(changes_without_asking).await;
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(turn["asking"], json!([]));
    let heard = rig.last_heard().to_string();
    assert!(
        heard.contains("Made 1 of 3 changes, then stopped."),
        "{heard}"
    );
    assert!(
        heard.contains("Not run: 3. workspace_create_workspace"),
        "{heard}"
    );
    let shown = rig.shown(ITEMS, "1 of 3 made").await;
    assert!(shown.contains("stopped at a change that failed"), "{shown}");
    let made = rig.workspaces(ITEMS + 1, "made-first").await;
    assert!(!made.contains("never-made"), "{made}");
}

fn changes_all_made_without_asking(body: &Value, _work: &Path) -> Reply {
    match tool_results(body) {
        0 => Reply::tool(RUN_SCRIPT, making(&["quiet-one", "quiet-two"])),
        _ => Reply::text("Done."),
    }
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_list_that_ran_without_the_card_leaves_a_card_saying_what_changed() {
    let mut rig = scripting(changes_all_made_without_asking).await;
    let turn = rig.turn_where(|turn| turn["status"] == "finished").await;
    assert_eq!(turn["asking"], json!([]));
    let shown = rig.shown(ITEMS, "2 of 2 made").await;
    assert!(shown.contains("made these changes"), "{shown}");
    assert!(shown.contains("quiet-two"), "{shown}");
}

const SAVE_SCRIPT: &str = "mcp__mozaic-act__mozaic_save_script";
const SAVED_TOOL: &str = "mcp__mozaic__opened_workspaces";

fn offering(script: &str) -> Value {
    json!({
        "name": "opened_workspaces",
        "description": "Says which version of the script ran",
        "script": script,
        "uses": ["workspace_workspaces"],
    })
}

fn saves_uses_and_changes(body: &Value, _work: &Path) -> Reply {
    match tool_results(body) {
        0 => Reply::tool(
            SAVE_SCRIPT,
            offering(
                "await mozaic.workspace_workspaces(); return ['first', 'version', 'ran'].join('-');",
            ),
        ),
        1 => Reply::tool("Bash", json!({"command": "sleep 3"})),
        2 => Reply::tool(SAVED_TOOL, json!({})),
        3 => Reply::tool(SAVE_SCRIPT, offering("return 'second-version-ran';")),
        4 => Reply::tool(SAVED_TOOL, json!({})),
        5 => Reply::tool(SAVE_SCRIPT, {
            let mut taken = offering("return 1;");
            taken["name"] = "workspace_workspaces".into();
            taken
        }),
        _ => Reply::text("Done."),
    }
}

fn asked_to_save(turn: &Value, nth: usize) -> Option<&Value> {
    turn["asking"]
        .as_array()?
        .iter()
        .filter(|ask| ask["ask"].as_str().is_some_and(|id| id.contains("-save-")))
        .find(|ask| {
            ask["title"]
                .as_str()
                .is_some_and(|title| title.starts_with(if nth == 1 { "Save" } else { "Change" }))
        })
}

impl Rig {
    async fn listed_tools(&self) -> Vec<String> {
        let data = self._daemon.paths.data.clone();
        let home = self.claude_home.clone();
        tokio::task::spawn_blocking(move || {
            let mut server = common::mozaic_command(&data)
                .args(["mcp", "reads"])
                .env("MOZAIC_SOCKET", data.join("mozaicd.sock"))
                .env("CLAUDE_CONFIG_DIR", &home)
                .env("CLAUDE_PROJECT_DIR", &home)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let asked = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
            std::io::Write::write_all(
                &mut server.stdin.take().unwrap(),
                format!("{asked}\n").as_bytes(),
            )
            .unwrap();
            let output = server.wait_with_output().unwrap();
            let listed: Value = serde_json::from_slice(&output.stdout).unwrap();
            listed["result"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
                .collect()
        })
        .await
        .unwrap()
    }

    async fn saved_scripts(&mut self, id: u32, holding: &str) -> String {
        watch(
            &mut self.client,
            id,
            "mozaic:agent",
            "mozaic:agent/saved-scripts",
            json!({}),
        )
        .await;
        answer_where(&mut self.client, id, |saved| {
            saved.to_string().contains(holding)
        })
        .await
        .to_string()
    }
}

impl Rig {
    async fn tune_ups_usage(&mut self, id: u32, holds: impl Fn(&[Value]) -> bool) -> Vec<Value> {
        watch(
            &mut self.client,
            id,
            "mozaic:tune",
            "mozaic:tune/digest",
            json!({}),
        )
        .await;
        let rows = |digest: &Value| digest["usage"].as_array().cloned().unwrap_or_default();
        let digest = answer_where(&mut self.client, id, |digest| holds(&rows(digest))).await;
        rows(&digest)
    }
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn a_script_is_saved_only_by_your_answer_and_a_change_waits_for_another() {
    let mut rig = scripting_beside(saves_uses_and_changes, &TUNED).await;
    let turn = rig
        .turn_where(|turn| asked_to_save(turn, 1).is_some())
        .await;
    let ask = asked_to_save(&turn, 1).unwrap().clone();
    assert_eq!(ask["title"], "Save opened_workspaces as a tool");
    let before = rig.saved_scripts(ITEMS + 1, "[").await;
    assert_eq!(before, "[]");
    let shown = rig.shown(ITEMS + 2, "wants to save a tool").await;
    for part in [
        "Says which version of the script ran",
        "Workspace workspaces",
        "Show the script",
        "Save it",
    ] {
        assert!(shown.contains(part), "{part:?} is missing from {shown}");
    }
    let line = rig.signal(ITEMS + 3, "Save opened_workspaces").await;
    let offered: Vec<&str> = line["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|action| action["label"].as_str())
        .collect();
    assert_eq!(offered, ["Open the script", "Don't"], "{line}");
    let answer = json!({"ask": ask["ask"], "chosen": "save"});
    let answered = rig.ask("mozaic:agent/answer-ask", answer).await;
    assert_eq!(answered["_tag"], "ok", "{answered}");
    rig.saved_scripts(ITEMS + 4, "opened_workspaces").await;
    let turn = rig
        .turn_where(|turn| asked_to_save(turn, 2).is_some())
        .await;
    let ask = asked_to_save(&turn, 2).unwrap().clone();
    let results = tool_result_texts(&rig.last_heard());
    assert!(
        results
            .iter()
            .any(|said| said.contains("first-version-ran")),
        "{results:?}"
    );
    let shown = rig.shown(ITEMS + 5, "wants to change a tool").await;
    assert!(shown.contains("Save the change"), "{shown}");
    let answer = json!({"ask": ask["ask"], "chosen": "dont"});
    rig.ask("mozaic:agent/answer-ask", answer).await;
    rig.turn_where(|turn| turn["status"] == "finished").await;
    let last = rig.last_heard();
    let heard = last.to_string();
    assert!(
        heard.contains("Nothing was saved: You said not to save it"),
        "{heard}"
    );
    let results = tool_result_texts(&last);
    let [.., ran, taken] = results.as_slice() else {
        panic!("{results:?}");
    };
    assert!(ran.contains("first-version-ran"), "{results:?}");
    assert!(
        taken.contains("already a tool called workspace_workspaces"),
        "{results:?}"
    );
    assert!(
        rig.listed_tools()
            .await
            .contains(&"opened_workspaces".to_owned())
    );
    let named = |row: &Value| row["name"] == "opened_workspaces";
    let used = |row: &Value| named(row) && row["claude"].as_u64() > Some(0);
    let rows = rig
        .tune_ups_usage(ITEMS + 7, |rows| rows.iter().any(used))
        .await;
    let kept: Vec<&Value> = rows.iter().filter(|row| named(row)).collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0]["unit"], "Saved scripts", "{kept:?}");
    assert!(!rows.iter().any(|row| row["name"] == "opened"), "{rows:?}");
    let removed = rig
        .request(
            "mozaic:agent",
            "mozaic:agent/remove-script",
            json!({"name": "opened_workspaces"}),
        )
        .await;
    assert_eq!(removed["_tag"], "ok", "{removed}");
    assert_eq!(rig.saved_scripts(ITEMS + 6, "[").await, "[]");
    rig.tune_ups_usage(ITEMS + 8, |rows| !rows.iter().any(named))
        .await;
    assert!(
        !rig.listed_tools()
            .await
            .contains(&"opened_workspaces".to_owned())
    );
}

const READ_SCRIPT: &str = "mcp__mozaic__agent_read_saved_script";

fn saves_then_reads(body: &Value, _work: &Path) -> Reply {
    match tool_results(body) {
        0 => Reply::tool(SAVE_SCRIPT, offering("return 'read-me-back';")),
        1 => Reply::tool("Bash", json!({"command": "sleep 3"})),
        2 => Reply::tool(READ_SCRIPT, json!({"name": "opened_workspaces"})),
        3 => Reply::tool(READ_SCRIPT, json!({"name": "never_saved"})),
        4 => Reply::tool(SAVE_SCRIPT, {
            let mut taken = offering("return 1;");
            taken["name"] = "agent_read_saved_script".into();
            taken
        }),
        _ => Reply::text("Done."),
    }
}

#[tokio::test]
#[ignore = "runs claude-agent-acp and Claude Code against a fake API, so it runs in the real tier after scripts/fetch-agent"]
async fn your_agent_reads_one_saved_script_by_name_and_no_script_can_take_that_tools_name() {
    let mut rig = scripting(saves_then_reads).await;
    let turn = rig
        .turn_where(|turn| asked_to_save(turn, 1).is_some())
        .await;
    let ask = asked_to_save(&turn, 1).unwrap().clone();
    let answer = json!({"ask": ask["ask"], "chosen": "save"});
    rig.ask("mozaic:agent/answer-ask", answer).await;
    rig.turn_where(|turn| turn["status"] == "finished").await;
    let results = tool_result_texts(&rig.last_heard());
    let [.., read, unknown, taken] = results.as_slice() else {
        panic!("{results:?}");
    };
    assert!(read.contains("read-me-back"), "{results:?}");
    assert!(
        read.contains("Says which version of the script ran"),
        "{results:?}"
    );
    assert!(
        unknown.contains("No saved script is called never_saved"),
        "{results:?}"
    );
    assert!(
        taken.contains("already a tool called agent_read_saved_script"),
        "{results:?}"
    );
}

fn tool_result_texts(body: &Value) -> Vec<String> {
    body["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter(|part| part["type"] == "tool_result")
        .map(|part| part["content"].to_string())
        .collect()
}
