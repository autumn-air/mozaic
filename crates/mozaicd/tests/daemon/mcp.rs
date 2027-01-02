use crate::common;

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use common::{Client, Daemon, answer_where, open, run, watch};
use mozaic_window::{Request, ToDaemon, ToWindow};
use serde_json::{Value, json};

fn start() -> Daemon {
    let dir = tempfile::tempdir().unwrap();
    let home = mozaic_testing::throwaway_home(dir.path(), "shell");
    Daemon::start_with(dir, |paths| paths.home = home)
}

const PROBE: &str = "echo mozaic-mcp-probe";
const REPEAT_PROBE: &str = "echo mozaic-repeat-probe";

fn assert_history_stayed_in_the_throwaway_home(home: &Path) {
    for name in [".zsh_history", ".z"] {
        let linked = std::fs::symlink_metadata(home.join(name))
            .is_ok_and(|metadata| metadata.file_type().is_symlink());
        assert!(
            !linked,
            "{name} in the throwaway HOME points at the real one"
        );
    }
}

fn called(id: u32, name: &str, arguments: &Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": arguments}})
        .to_string()
}

async fn served(
    daemon: &Daemon,
    part: &[&str],
    terminal: Option<&str>,
    lines: &[String],
) -> Vec<Value> {
    let claude = tempfile::tempdir().unwrap();
    served_with(daemon, claude.path(), part, terminal, lines).await
}

async fn served_with(
    daemon: &Daemon,
    claude: &Path,
    part: &[&str],
    terminal: Option<&str>,
    lines: &[String],
) -> Vec<Value> {
    let claude = claude.to_owned();
    let socket = daemon.paths.socket();
    let part: Vec<String> = part.iter().map(|part| (*part).to_owned()).collect();
    let terminal = terminal.map(str::to_owned);
    let input = format!("{}\n", lines.join("\n"));
    tokio::task::spawn_blocking(move || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mozaic"));
        command
            .arg("mcp")
            .args(&part)
            .env("MOZAIC_SOCKET", socket)
            .env("CLAUDE_CONFIG_DIR", &claude)
            .env("CLAUDE_PROJECT_DIR", &claude)
            .env_remove("MOZAIC_TERMINAL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if let Some(terminal) = terminal {
            command.env("MOZAIC_TERMINAL", terminal);
        }
        let mut server = command.spawn().unwrap();
        server
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = server.wait_with_output().unwrap();
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    })
    .await
    .unwrap()
}

fn text(reply: &Value) -> String {
    assert_eq!(reply["result"]["isError"], Value::Null, "{reply}");
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn settings_until(daemon: &Daemon, extension: &str, done: impl Fn(&Value) -> bool) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let replies = served(
            daemon,
            &["reads"],
            None,
            &[called(1, "mozaic_settings", &json!({}))],
        )
        .await;
        let listed: Value = serde_json::from_str(&text(&replies[0])).unwrap();
        let found = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|listed| listed["extension"] == extension)
            .unwrap()
            .clone();
        if done(&found) {
            return found;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the settings never read back: {found}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn value_at(listed: &Value, key: &[&str]) -> Value {
    listed["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|setting| setting["key"] == json!(key))
        .map_or(Value::Null, |setting| setting["value"].clone())
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal, which the real tier builds"]
async fn claude_changes_a_setting_and_applies_a_preset_through_mozaic_mcp_then_reads_them_back() {
    let daemon = Daemon::start();
    let listed = settings_until(&daemon, "mozaic:terminal", |_| true).await;
    assert_eq!(value_at(&listed, &["cursor"]), "block");
    assert!(
        listed["presets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|preset| preset["id"] == "quiet" && preset["name"] == "Quiet"),
        "{listed}"
    );
    let changed = served(
        &daemon,
        &["acts"],
        None,
        &[
            called(
                1,
                "mozaic_change_setting",
                &json!({"extension": "terminal", "key": ["cursor"], "value": "bar"}),
            ),
            called(
                2,
                "mozaic_change_setting",
                &json!({"extension": "mozaic:terminal", "key": ["font-size"], "value": 15}),
            ),
            called(
                3,
                "mozaic_apply_preset",
                &json!({"extension": "terminal", "preset": "quiet"}),
            ),
            called(
                4,
                "mozaic_change_setting",
                &json!({"extension": "terminal", "key": ["cursor"], "value": "triangle"}),
            ),
            called(5, "mozaic_settings", &json!({})),
        ],
    )
    .await;
    assert_eq!(text(&changed[0]), "Done.");
    assert_eq!(text(&changed[1]), "Done.");
    assert_eq!(text(&changed[2]), "Done.");
    assert_eq!(changed[3]["result"]["isError"], true, "{}", changed[3]);
    assert_eq!(
        changed[4]["result"]["isError"], true,
        "the acts server doesn't read"
    );
    let read = settings_until(&daemon, "mozaic:terminal", |listed| {
        value_at(listed, &["density"]) == "compact"
    })
    .await;
    assert_eq!(value_at(&read, &["cursor"]), "bar");
    assert_eq!(value_at(&read, &["font-size"]), 15);
    assert_eq!(value_at(&read, &["keep-open"]), 1);
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn claude_reads_what_a_terminal_ran_and_an_extensions_tools_through_mozaic_mcp() {
    let daemon = start();
    let home = daemon.paths.home.clone();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    watch(
        &mut client,
        2,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    run(&mut client, &stream, PROBE).await;
    answer_where(&mut client, 2, |blocks| {
        blocks
            .as_array()
            .unwrap()
            .iter()
            .any(|block| block["command"] == PROBE && block["finished"] == true)
    })
    .await;
    let replies = served(
        &daemon,
        &[],
        Some(&stream),
        &[
            called(1, "terminal_commands", &json!({})),
            called(2, "terminal_command_output", &json!({})),
            called(3, "workspace_list_panels", &json!({})),
            called(4, "git_current_repo", &json!({})),
            called(5, "catalog_about", &json!({"name": "git"})),
            json!({"jsonrpc": "2.0", "id": 6, "method": "tools/list"}).to_string(),
            called(7, "catalog_guide", &json!({})),
            called(8, "catalog_guide", &json!({"name": "git"})),
            called(
                9,
                "catalog_guide",
                &json!({"name": "tables", "part": "item shell-command"}),
            ),
        ],
    )
    .await;
    let text = |index: usize| text(&replies[index]);
    let recent: Value = serde_json::from_str(&text(0)).unwrap();
    assert_eq!(recent.as_array().unwrap().last().unwrap()["ran"], PROBE);
    let printed = text(1);
    assert!(
        printed.starts_with("$ echo mozaic-mcp-probe\nexit 0 after "),
        "{printed}"
    );
    assert!(printed.ends_with("\n\nmozaic-mcp-probe"), "{printed}");
    let panels: Value = serde_json::from_str(&text(2)).unwrap();
    assert_eq!(panels["you"], stream);
    assert_eq!(text(3), "Nothing.");
    let git: Value = serde_json::from_str(&text(4)).unwrap();
    assert_eq!(git["pkg"], "mozaic:git");
    assert!(
        git["description"].as_str().unwrap().contains("branch"),
        "{git}"
    );
    let names: Vec<&str> = replies[5]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for offered in [
        "git_switch_branch",
        "file_show",
        "terminal_commands",
        "catalog_installed",
        "mozaic_settings",
        "mozaic_run_command",
        "terminal_run",
        "workspace_create_workspace",
        "attention_raise",
    ] {
        assert!(names.contains(&offered), "{names:?}");
    }
    let read_only = |name: &str| {
        replies[5]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tool| tool["name"] == name && tool["annotations"]["readOnlyHint"] == true)
    };
    assert!(read_only("terminal_command_output") && read_only("workspace_list_panels"));
    assert!(read_only("catalog_about") && read_only("catalog_guide"));
    assert!(
        text(6).starts_with("# Building Mozaic extensions"),
        "{}",
        text(6)
    );
    assert!(text(7).starts_with("## git (mozaic:git@"), "{}", text(7));
    assert!(text(8).starts_with("## [[item]]"), "{}", text(8));
    assert!(text(8).contains("## [[shell-command]]"), "{}", text(8));
    assert!(read_only("git_branches") && read_only("workspace_workspaces"));
    assert!(read_only("mozaic_commands"));
    assert!(!read_only("file_show") && !read_only("terminal_run"));
    assert!(!names.contains(&"agent_answer_ask"), "{names:?}");
    drop(daemon);
    assert_history_stayed_in_the_throwaway_home(&home);
}

fn finished(blocks: &Value, command: &str) -> usize {
    blocks
        .as_array()
        .unwrap()
        .iter()
        .filter(|block| block["command"] == command && block["finished"] == true)
        .count()
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn claude_lists_palette_commands_and_runs_one_again_through_mozaic_mcp() {
    let daemon = start();
    let home = daemon.paths.home.clone();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    let probe = REPEAT_PROBE;
    watch(
        &mut client,
        2,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    run(&mut client, &stream, probe).await;
    answer_where(&mut client, 2, |blocks| finished(blocks, probe) == 1).await;
    let replies = served(
        &daemon,
        &[],
        Some(&stream),
        &[
            called(1, "mozaic_commands", &json!({})),
            called(
                2,
                "mozaic_run_command",
                &json!({"command": "terminal/repeat"}),
            ),
            called(
                3,
                "mozaic_run_command",
                &json!({"command": "terminal/repeat", "choice": probe}),
            ),
            called(
                4,
                "mozaic_run_command",
                &json!({"command": "workspace/new-workspace", "text": "Elsewhere"}),
            ),
        ],
    )
    .await;
    let commands: Value = serde_json::from_str(&text(&replies[0])).unwrap();
    let command = |id: &str| {
        commands
            .as_array()
            .unwrap()
            .iter()
            .find(|command| command["command"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("{id} isn't in {commands}"))
    };
    assert_eq!(command("terminal/repeat")["terminal"], true);
    assert_eq!(command("terminal/repeat")["choices"], true);
    assert!(command("workspace/new-workspace")["unavailable"].is_string());
    let choices: Value = serde_json::from_str(&text(&replies[1])).unwrap();
    assert_eq!(choices[0]["choice"], probe, "{choices}");
    assert_eq!(text(&replies[2]), "Done.");
    assert_eq!(replies[3]["result"]["isError"], true, "{}", replies[3]);
    answer_where(&mut client, 2, |blocks| finished(blocks, probe) == 2).await;
    drop(daemon);
    assert_history_stayed_in_the_throwaway_home(&home);
}

fn method(id: u32, method: &str, params: &Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn claude_reads_an_extensions_latest_records_as_a_resource_through_mozaic_mcp() {
    let daemon = Daemon::start();
    let asked = served(
        &daemon,
        &[],
        None,
        &[
            called(
                1,
                "git_switch_branch",
                &json!({"name": "mcp-probe", "create": false, "terminal": "terminal:mcp-records"}),
            ),
            method(2, "resources/list", &json!({})),
            method(
                3,
                "resources/read",
                &json!({"uri": "mozaic://nothing/records"}),
            ),
        ],
    )
    .await;
    assert_eq!(asked[0]["result"]["isError"], true, "{}", asked[0]);
    assert!(
        asked[1]["result"]["resources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|resource| resource["uri"] == "mozaic://git/records"),
        "{}",
        asked[1]
    );
    assert_eq!(asked[2]["error"]["code"], -32002, "{}", asked[2]);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let read = served(
            &daemon,
            &["reads"],
            None,
            &[method(
                1,
                "resources/read",
                &json!({"uri": "mozaic://git/records"}),
            )],
        )
        .await;
        let contents = &read[0]["result"]["contents"][0];
        assert_eq!(contents["uri"], "mozaic://git/records", "{}", read[0]);
        let records: Value = serde_json::from_str(contents["text"].as_str().unwrap()).unwrap();
        let asked_to_switch = records.as_array().unwrap().iter().any(|record| {
            record["typ"] == "mozaic:git/switch-branch" && record["payload"]["name"] == "mcp-probe"
        });
        if asked_to_switch {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "git's records never showed the request: {records}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let acts = served(
        &daemon,
        &["acts"],
        None,
        &[method(1, "resources/list", &json!({}))],
    )
    .await;
    assert_eq!(acts[0]["error"]["code"], -32601);
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn an_agent_reads_several_tools_with_one_script_through_mozaic_mcp() {
    let daemon = start();
    let script = "const panels = await mozaic.workspace_workspaces({});
        const about = await mozaic.catalog_about({name: 'git'});
        const settings = await mozaic.mozaic_settings();
        const shape = await mozaic.describe('workspace_workspaces');
        return {workspaces: typeof panels, pkg: about.pkg, settings: settings.length > 0, answers: shape.answers.type};";
    let replies = served(
        &daemon,
        &["reads"],
        None,
        &[
            called(1, "mozaic_run_script", &json!({"script": script})),
            called(
                2,
                "mozaic_run_script",
                &json!({"script": "return await mozaic.terminal_run({command: 'ls'});"}),
            ),
            method(3, "tools/list", &json!({})),
        ],
    )
    .await;
    let reply = |id: u32| {
        replies
            .iter()
            .find(|reply| reply["id"] == id)
            .unwrap_or_else(|| panic!("no reply {id} in {replies:?}"))
    };
    let returned: Value = serde_json::from_str(&text(reply(1))).unwrap();
    assert_eq!(returned["pkg"], "mozaic:git", "{returned}");
    assert_eq!(returned["settings"], true);
    assert_eq!(returned["answers"], "array", "{returned}");
    assert_eq!(
        reply(1)["result"]["_meta"]["mozaic/calls"],
        json!({"workspace_workspaces": 1, "catalog_about": 1, "mozaic_settings": 1})
    );
    assert_eq!(reply(2)["result"]["isError"], true, "{}", reply(2));
    assert!(
        reply(2)["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("a script can't call terminal_run, as it sends something out"),
        "{}",
        reply(2)
    );
    assert!(
        reply(3)["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tool| tool["name"] == "mozaic_run_script"
                && tool["annotations"]["readOnlyHint"] == true)
    );
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn a_script_refuses_a_tool_a_permission_rule_denies() {
    let daemon = start();
    let claude = tempfile::tempdir().unwrap();
    std::fs::write(
        claude.path().join("settings.json"),
        json!({"permissions": {"deny": ["mcp__mozaic__catalog_about"]}}).to_string(),
    )
    .unwrap();
    let replies = served_with(
        &daemon,
        claude.path(),
        &["reads"],
        None,
        &[called(
            1,
            "mozaic_run_script",
            &json!({"script": "return await mozaic.catalog_about({name: 'git'});"}),
        )],
    )
    .await;
    assert_eq!(replies[0]["result"]["isError"], true, "{}", replies[0]);
    let said = replies[0]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(said.contains("permission rule"), "{said}");
}

fn lines_extension(yours: &Path) {
    let folder = yours.join("lines");
    std::fs::create_dir_all(folder.join("wit")).unwrap();
    std::fs::write(
        folder.join("wit/lines.wit"),
        "package me:lines@0.1.0;\n\ninterface facts {\n}\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("mozaic.toml"),
        "[[script-engine]]\nlanguage = \"lines\"\nfile = \"lines.wasm\"\ndescription = \"One call a line.\"\n",
    )
    .unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/engines/lines.wasm"),
        folder.join("lines.wasm"),
    )
    .unwrap();
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn an_agent_runs_a_script_in_a_language_an_extension_adds() {
    let dir = tempfile::tempdir().unwrap();
    let home = mozaic_testing::throwaway_home(dir.path(), "shell");
    let daemon = Daemon::start_with(dir, |paths| {
        paths.home = home;
        lines_extension(&paths.your_extensions());
    });
    let script = |id: u32, script: &str| {
        called(
            id,
            "mozaic_run_script",
            &json!({"script": script, "language": "lines"}),
        )
    };
    let replies = served(
        &daemon,
        &["reads"],
        None,
        &[
            script(1, "catalog_about {\"name\":\"git\"}"),
            script(2, "workspace_create_workspace {\"name\":\"lined\"}"),
            method(3, "tools/list", &json!({})),
            called(
                4,
                "mozaic_run_script",
                &json!({"script": "", "language": "python"}),
            ),
        ],
    )
    .await;
    let reply = |id: u32| {
        replies
            .iter()
            .find(|reply| reply["id"] == id)
            .unwrap_or_else(|| panic!("no reply {id} in {replies:?}"))
    };
    let about: Value = serde_json::from_str(&text(reply(1))).unwrap();
    assert_eq!(about["pkg"], "mozaic:git", "{about}");
    assert_eq!(
        reply(1)["result"]["_meta"]["mozaic/calls"],
        json!({"catalog_about": 1})
    );
    let refused = reply(2)["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        refused.contains(
            "Nothing was changed: a script can only change things in a session Mozaic started"
        ),
        "{refused}"
    );
    let listed = reply(3)["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "mozaic_run_script")
        .unwrap();
    assert_eq!(
        listed["inputSchema"]["properties"]["language"]["enum"],
        json!(["javascript", "lines"])
    );
    assert_eq!(
        reply(4)["result"]["content"][0]["text"],
        "there's no script engine for python. The languages now are javascript and lines"
    );
}

struct Serving {
    server: std::process::Child,
    said: std::sync::mpsc::Receiver<Value>,
}

impl Serving {
    fn start(daemon: &Daemon, claude: &Path) -> Self {
        let mut server = Command::new(env!("CARGO_BIN_EXE_mozaic"))
            .args(["mcp", "reads"])
            .env("MOZAIC_SOCKET", daemon.paths.socket())
            .env("CLAUDE_CONFIG_DIR", claude)
            .env("CLAUDE_PROJECT_DIR", claude)
            .env_remove("MOZAIC_TERMINAL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = BufReader::new(server.stdout.take().unwrap());
        let (heard, said) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines().map_while(Result::ok) {
                drop(heard.send(serde_json::from_str(&line).unwrap()));
            }
        });
        Self { server, said }
    }

    fn send(&mut self, line: &str) {
        writeln!(self.server.stdin.as_mut().unwrap(), "{line}").unwrap();
    }

    fn next(&self, within: Duration) -> Option<Value> {
        self.said.recv_timeout(within).ok()
    }

    fn languages(&mut self, id: u32) -> Value {
        self.send(&method(id, "tools/list", &json!({})));
        let reply = self.next(Duration::from_secs(30)).unwrap();
        assert_eq!(reply["id"], id, "{reply}");
        reply["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "mozaic_run_script")
            .unwrap()["inputSchema"]["properties"]["language"]["enum"]
            .clone()
    }

    fn closed(mut self) {
        drop(self.server.stdin.take());
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while self.server.try_wait().unwrap().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "mozaic mcp stayed after its input closed"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
fn claude_is_told_when_its_mozaic_tools_change() {
    let quiet = Duration::from_secs(4);
    let mut daemon = Daemon::start();
    let claude = tempfile::tempdir().unwrap();
    let mut serving = Serving::start(&daemon, claude.path());
    assert_eq!(serving.languages(1), json!(["javascript"]));
    daemon.restart();
    assert_eq!(serving.next(quiet * 2), None, "nothing changed");
    lines_extension(&daemon.paths.your_extensions());
    let told = serving
        .next(Duration::from_secs(60))
        .expect("the added engine wasn't announced");
    assert_eq!(told["method"], "notifications/tools/list_changed", "{told}");
    assert_eq!(serving.languages(2), json!(["javascript", "lines"]));
    drop(daemon);
    assert_eq!(
        serving.next(quiet),
        None,
        "an unreachable daemon isn't a change"
    );
    serving.closed();
}

fn shadowing_extension(yours: &Path) {
    let folder = yours.join("git");
    std::fs::create_dir_all(folder.join("wit")).unwrap();
    std::fs::write(
        folder.join("wit/git.wit"),
        "package me:git@0.1.0;\n\ninterface requests {\n  /// Mine.\n  switch-branch: func(name: string) -> result<_, string>;\n}\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("mozaic.toml"),
        "[[tool]]\nfunction = \"switch-branch\"\n",
    )
    .unwrap();
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn two_extensions_offering_one_tool_name_are_reported_and_listed_once() {
    let dir = tempfile::tempdir().unwrap();
    let daemon = Daemon::start_with(dir, |paths| shadowing_extension(&paths.your_extensions()));
    let replies = served(
        &daemon,
        &["acts"],
        None,
        &[method(1, "tools/list", &json!({}))],
    )
    .await;
    let shared = replies[0]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|tool| tool["name"] == "git_switch_branch")
        .count();
    assert_eq!(shared, 1);
    let listed = Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .args(["ext", "list"])
        .env("MOZAIC_SOCKET", daemon.paths.socket())
        .env("MOZAIC_CONFIG_DIR", &daemon.paths.config)
        .output()
        .unwrap();
    let warned = String::from_utf8(listed.stderr).unwrap();
    assert!(warned.contains("both offer git_switch_branch"), "{warned}");
    assert!(warned.contains("me:git"), "{warned}");
}

async fn looked(daemon: &Daemon) {
    served(
        daemon,
        &["reads"],
        None,
        &[method(1, "tools/list", &json!({}))],
    )
    .await;
}

async fn showing(daemon: &Daemon, prefix: &str) -> Vec<Value> {
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    watch(
        &mut client,
        1,
        "mozaic:attention",
        "mozaic:attention/signals",
        json!({}),
    )
    .await;
    let signals = answer_where(&mut client, 1, Value::is_array).await;
    signals
        .as_array()
        .unwrap()
        .iter()
        .filter(|signal| signal["key"].as_str().unwrap().starts_with(prefix))
        .cloned()
        .collect()
}

async fn dismissed(daemon: &Daemon, signal: &Value) {
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client
        .send(&ToDaemon::Request(Request {
            id: 1,
            strm: "mozaic:attention".into(),
            typ: "mozaic:attention/dismiss".into(),
            payload: json!({"source": signal["source"], "key": signal["key"]}).to_string(),
        }))
        .await;
    client
        .until(|message| {
            matches!(message, ToWindow::Replied(replied) if replied.id == 1).then_some(())
        })
        .await;
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn a_dismissed_clash_stays_dismissed_and_the_line_goes_once_the_clash_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut daemon = Daemon::start_with(dir, |paths| shadowing_extension(&paths.your_extensions()));
    looked(&daemon).await;
    let raised = showing(&daemon, "tool-clash/").await;
    assert_eq!(raised.len(), 1, "{raised:?}");
    dismissed(&daemon, &raised[0]).await;
    looked(&daemon).await;
    assert_eq!(showing(&daemon, "tool-clash/").await, Vec::<Value>::new());

    let mine = daemon.paths.your_extensions().join("git/mozaic.toml");
    std::fs::write(&mine, "").unwrap();
    daemon.restart();
    looked(&daemon).await;
    std::fs::write(&mine, "[[tool]]\nfunction = \"switch-branch\"\n").unwrap();
    daemon.restart();
    looked(&daemon).await;
    assert_eq!(showing(&daemon, "tool-clash/").await.len(), 1);

    std::fs::write(&mine, "").unwrap();
    daemon.restart();
    looked(&daemon).await;
    assert_eq!(showing(&daemon, "tool-clash/").await, Vec::<Value>::new());
}

fn git_in(folder: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command.arg("-C").arg(folder).args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let output = command.output().unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn a_held_tools_line_returns_when_what_is_held_changes_and_goes_once_nothing_is_held() {
    let dir = tempfile::tempdir().unwrap();
    let daemon = Daemon::start_with(dir, |paths| shadowing_extension(&paths.your_extensions()));
    let folder = daemon.paths.your_extensions().join("git");
    git_in(&folder, &["init", "-q"]);
    std::fs::write(folder.join("pins.json"), "{\"switch-branch\":\"old\"}").unwrap();
    let pinned = git_in(&folder, &["hash-object", "-w", "pins.json"]);
    git_in(&folder, &["config", "mozaic.tool-pins", &pinned]);

    looked(&daemon).await;
    let raised = showing(&daemon, "tools-changed/").await;
    assert_eq!(raised.len(), 1, "{raised:?}");
    dismissed(&daemon, &raised[0]).await;
    looked(&daemon).await;
    assert_eq!(
        showing(&daemon, "tools-changed/").await,
        Vec::<Value>::new()
    );

    let wit = folder.join("wit/git.wit");
    let text = std::fs::read_to_string(&wit).unwrap();
    std::fs::write(&wit, text.replace("/// Mine.", "/// Something else.")).unwrap();
    looked(&daemon).await;
    assert_eq!(showing(&daemon, "tools-changed/").await.len(), 1);

    git_in(&folder, &["config", "--unset", "mozaic.tool-pins"]);
    looked(&daemon).await;
    assert_eq!(
        showing(&daemon, "tools-changed/").await,
        Vec::<Value>::new()
    );
}

#[tokio::test]
#[ignore = "loads target/extensions/git, which the real tier builds"]
async fn a_confirmed_tool_listed_again_as_a_read_is_held_back_and_the_line_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let mut daemon = Daemon::start_with(dir, |paths| shadowing_extension(&paths.your_extensions()));
    let folder = daemon.paths.your_extensions().join("git");
    let definition = json!({
        "arguments": {
            "properties": {"name": {"type": "string"}},
            "required": ["name"],
            "type": "object",
        },
        "description": "Mine.",
        "risk": null,
        "tool": {"function": "switch-branch"},
    });
    let confirmed = json!({"switch-branch": format!("{definition:#}")});
    std::fs::write(folder.join("pins.json"), confirmed.to_string()).unwrap();
    git_in(&folder, &["init", "-q"]);
    let pinned = git_in(&folder, &["hash-object", "-w", "pins.json"]);
    for (key, value) in [
        ("mozaic.added", "https://example.com/x"),
        ("mozaic.reads-confirmed", "true"),
        ("mozaic.tool-pins", &pinned),
    ] {
        git_in(&folder, &["config", key, value]);
    }
    looked(&daemon).await;
    assert_eq!(
        showing(&daemon, "tools-changed/").await,
        Vec::<Value>::new()
    );

    let manifest = folder.join("mozaic.toml");
    let once = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, format!("{once}reads = true\n\n{once}")).unwrap();
    daemon.restart();
    let replies = served(
        &daemon,
        &["reads"],
        None,
        &[method(1, "tools/list", &json!({}))],
    )
    .await;
    let listed = replies[0]["result"]["tools"].as_array().unwrap();
    assert!(
        listed
            .iter()
            .all(|tool| tool["name"] != "git_switch_branch"),
        "{listed:?}"
    );
    let raised = showing(&daemon, "tools-changed/").await;
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert_eq!(
        raised[0]["title"],
        "git describes a tool twice, so your agent doesn't see its tools"
    );
    let detail = raised[0]["detail"].as_str().unwrap();
    assert!(
        detail.contains("more than one [[tool]] for \"switch-branch\""),
        "{detail}"
    );
}
