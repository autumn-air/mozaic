use crate::common;

use std::time::Duration;

use common::{
    Client, Daemon, NONE, Received, answer_where, open, open_in, reboot_shells, run, watch,
};
use mozaic_vt::{Frame, MouseMode};
use mozaic_window::{Attach, Button, Mouse, MouseAction, ReadContent, Request, ToDaemon, ToWindow};
use serde_json::{Value, json};

fn start() -> Daemon {
    let dir = tempfile::tempdir().unwrap();
    let home = mozaic_testing::throwaway_home(dir.path(), "shell");
    Daemon::start_with(dir, |paths| paths.home = home)
}

fn finished(blocks: &Value, command: &str) -> bool {
    blocks
        .as_array()
        .unwrap()
        .iter()
        .any(|block| block["command"] == command && block["finished"] == true)
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_command_becomes_a_block_with_its_output_in_the_content_store() {
    let before = mozaic_testing::real_history();
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    watch(
        &mut client,
        2,
        &stream,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    let session = answer_where(&mut client, 2, |session| session.is_object()).await;
    assert_eq!(session["shell"], "/bin/zsh");
    assert_eq!(session["reason"], "started");
    watch(
        &mut client,
        3,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    run(&mut client, &stream, "echo mozaic-block-probe").await;
    let blocks = answer_where(&mut client, 3, |blocks| {
        finished(blocks, "echo mozaic-block-probe")
    })
    .await;
    let block = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["command"] == "echo mozaic-block-probe")
        .unwrap();
    assert_eq!(block["exitCode"], 0);
    assert_eq!(block["lines"], 1);
    let hash = block["pages"][0]["hash"].as_str().unwrap().to_owned();
    client
        .send(&ToDaemon::ReadContent(ReadContent { id: 9, hash }))
        .await;
    let text = client
        .until(|message| match message {
            ToWindow::Content(content) if content.id == 9 => Some(content.text.clone()),
            _ => None,
        })
        .await
        .expect("the page is in the content store");
    assert!(text.contains("mozaic-block-probe"), "{text}");
    drop(daemon);
    assert_eq!(before, mozaic_testing::real_history());
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_shell_keeps_running_while_the_daemon_restarts() {
    let mut daemon = start();
    let stream = {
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
        run(&mut client, &stream, "export MOZAIC_SURVIVED=yes").await;
        answer_where(&mut client, 2, |blocks| {
            finished(blocks, "export MOZAIC_SURVIVED=yes")
        })
        .await;
        stream
    };
    daemon.restart();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    open(&mut client, Some(&stream)).await;
    watch(
        &mut client,
        3,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    run(&mut client, &stream, "echo kept-$MOZAIC_SURVIVED").await;
    let blocks = answer_where(&mut client, 3, |blocks| {
        finished(blocks, "echo kept-$MOZAIC_SURVIVED")
    })
    .await;
    let block = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["command"] == "echo kept-$MOZAIC_SURVIVED")
        .unwrap();
    let hash = block["pages"][0]["hash"].as_str().unwrap().to_owned();
    client
        .send(&ToDaemon::ReadContent(ReadContent { id: 9, hash }))
        .await;
    let text = client
        .until(|message| match message {
            ToWindow::Content(content) if content.id == 9 => Some(content.text.clone()),
            _ => None,
        })
        .await
        .expect("the page is in the content store");
    assert!(text.contains("kept-yes"), "the shell restarted: {text}");
    watch(
        &mut client,
        4,
        &stream,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    let session = answer_where(&mut client, 4, |session| session.is_object()).await;
    assert_eq!(session["reason"], "started");
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_quiet_program_keeps_its_screen_through_a_daemon_restart() {
    let probe = |frame: &Frame| {
        frame.lines.iter().any(|(_, runs)| {
            runs.iter()
                .any(|run| run.text.contains("mozaic-screen-probe"))
        })
    };
    let mut daemon = start();
    let stream = {
        let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
        let stream = attached(&mut client).await;
        run(
            &mut client,
            &stream,
            "printf 'mozaic-screen-%s\\n' probe; sleep 30",
        )
        .await;
        frame_where(&mut client, probe).await;
        stream
    };
    daemon.restart();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    open(&mut client, Some(&stream)).await;
    client
        .send(&ToDaemon::Attach(Attach {
            id: 42,
            strm: stream.clone(),
        }))
        .await;
    frame_where(&mut client, probe).await;
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn an_attached_window_gets_the_screen_then_the_rows_that_change() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    client
        .send(&ToDaemon::Attach(Attach {
            id: 42,
            strm: stream.clone(),
        }))
        .await;
    let first = frame(&mut client).await;
    assert!(first.full);
    assert_eq!((first.columns, first.rows), (100, 30));
    run(&mut client, &stream, "echo mozaic-frame-probe").await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the echo never reached a frame"
        );
        let frame = frame(&mut client).await;
        if frame.lines.iter().any(|(_, runs)| {
            runs.iter()
                .any(|run| run.text.contains("mozaic-frame-probe"))
        }) {
            assert!(!frame.full);
            break;
        }
    }
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_new_terminal_starts_in_the_folder_asked_for_or_home_when_it_is_gone() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    for (id, (asked, starts)) in (2..).zip([("/usr", "/usr"), ("/no/such/folder", "")]) {
        let stream = open_in(&mut client, None, Some(asked)).await;
        watch(
            &mut client,
            id,
            &stream,
            "mozaic:terminal/current-session",
            json!({}),
        )
        .await;
        let home = daemon.paths.home.display().to_string();
        let expected = if starts.is_empty() {
            home
        } else {
            starts.to_owned()
        };
        answer_where(&mut client, id, |session| {
            session["cwd"] == expected.as_str()
        })
        .await;
    }
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_terminal_reopened_after_a_reboot_starts_in_its_last_folder() {
    let dir = tempfile::tempdir().unwrap();
    let home = mozaic_testing::throwaway_home(dir.path(), "restart");
    let mut daemon = Daemon::start_with(dir, |paths| paths.home = home.clone());
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    watch(
        &mut client,
        2,
        &stream,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    run(&mut client, &stream, "cd /usr").await;
    answer_where(&mut client, 2, |session| session["cwd"] == "/usr").await;
    client.send(&ToDaemon::Stop).await;
    daemon.join().unwrap();
    reboot_shells(&daemon.paths.held());
    let dir = std::mem::replace(&mut daemon.dir, tempfile::tempdir().unwrap());
    let daemon = Daemon::start_with(dir, |paths| paths.home = home);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    open(&mut client, Some(&stream)).await;
    watch(
        &mut client,
        2,
        &stream,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    let session = answer_where(&mut client, 2, |session| session.is_object()).await;
    assert_eq!(session["cwd"], "/usr");
    assert_eq!(session["reason"], "restarted");
    watch(
        &mut client,
        3,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    answer_where(&mut client, 3, |blocks| finished(blocks, "cd /usr")).await;
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn clear_starts_a_session_that_shows_only_the_blocks_after_it() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    watch(
        &mut client,
        2,
        &stream,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    watch(
        &mut client,
        3,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    run(&mut client, &stream, "cd /usr").await;
    answer_where(&mut client, 3, |blocks| finished(blocks, "cd /usr")).await;
    run(&mut client, &stream, "clear").await;
    let session = answer_where(&mut client, 2, |session| session["reason"] == "cleared").await;
    assert_eq!(session["cwd"], "/usr");
    run(&mut client, &stream, "echo after-clear").await;
    let blocks = answer_where(&mut client, 3, |blocks| {
        finished(blocks, "echo after-clear")
    })
    .await;
    let commands: Vec<&Value> = blocks
        .as_array()
        .unwrap()
        .iter()
        .map(|block| &block["command"])
        .collect();
    assert_eq!(commands, [&json!("echo after-clear")]);
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn closing_a_terminal_ends_its_shell_and_its_session() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    watch(
        &mut client,
        2,
        &stream,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    answer_where(&mut client, 2, |session| session["ended"] == false).await;
    client
        .send(&ToDaemon::Request(Request {
            id: 3,
            strm: stream.clone(),
            typ: "mozaic:terminal/close".into(),
            payload: "{}".into(),
        }))
        .await;
    answer_where(&mut client, 2, |session| session["ended"] == true).await;
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_long_command_is_announced_through_attention_unless_its_quiet() {
    let dir = tempfile::tempdir().unwrap();
    let home = mozaic_testing::throwaway_home(dir.path(), "shell");
    let daemon = Daemon::start_with(dir, |paths| {
        paths.home = home;
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(
            paths.settings(),
            "[extensions.\"mozaic:terminal\"]\nannounce-after = 1\nquiet-commands = [\"sleep\"]\n",
        )
        .unwrap();
    });
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    watch(
        &mut client,
        2,
        "mozaic:attention",
        "mozaic:attention/signals",
        json!({}),
    )
    .await;
    run(&mut client, &stream, "sleep 1.2").await;
    let failing = "zsh -c 'sleep 1.2; exit 3'";
    run(&mut client, &stream, failing).await;
    let signals = answer_where(&mut client, 2, |signals| {
        signals
            .as_array()
            .is_some_and(|signals| !signals.is_empty())
    })
    .await;
    let signals = signals.as_array().unwrap();
    assert_eq!(signals.len(), 1, "{signals:?}");
    let signal = &signals[0];
    assert_eq!(signal["source"], "mozaic:terminal");
    assert_eq!(signal["severity"], "bad");
    assert_eq!(signal["panel"], stream.as_str());
    assert_eq!(
        signal["title"],
        format!("{failing} failed after 1s (exit 3)")
    );
    watch(
        &mut client,
        3,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    let blocks = answer_where(&mut client, 3, |blocks| finished(blocks, failing)).await;
    let block = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["command"] == failing)
        .unwrap();
    let ask = &signal["actions"][0];
    assert_eq!(ask["label"], "Ask your agent", "{signal:?}");
    assert_eq!(ask["strm"], stream.as_str());
    assert_eq!(ask["request"], "mozaic:agent/ask-about-command");
    let asked: Value = serde_json::from_str(ask["payload"].as_str().unwrap()).unwrap();
    assert_eq!(
        asked["command"],
        block["block"].to_string().trim_matches('"')
    );
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_command_piped_to_at_runs_without_the_pipe_and_keeps_the_full_line() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    watch(
        &mut client,
        3,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    run(&mut client, &stream, "echo piped-probe | @ what is this?").await;
    let output = output_of(&mut client, "echo piped-probe | @ what is this?").await;
    assert!(output.contains("piped-probe"), "{output}");
    run(&mut client, &stream, "fc -ln -1").await;
    let history = output_of(&mut client, "fc -ln -1").await;
    assert!(
        history.contains("echo piped-probe | @ what is this?"),
        "{history}"
    );
}

async fn frame(client: &mut Client) -> Frame {
    loop {
        if let Received::Frame(bytes) = client.next().await {
            let (id, frame) = bytes.split_at(4);
            assert_eq!(u32::from_le_bytes(id.try_into().unwrap()), 42);
            return Frame::decode(frame).unwrap();
        }
    }
}

async fn frame_where(client: &mut Client, found: impl Fn(&Frame) -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !found(&frame(client).await) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no frame showed what was expected"
        );
    }
}

async fn output_of(client: &mut Client, command: &str) -> String {
    let blocks = answer_where(client, 3, |blocks| finished(blocks, command)).await;
    let block = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["command"] == command)
        .unwrap();
    let hash = block["pages"][0]["hash"].as_str().unwrap().to_owned();
    client
        .send(&ToDaemon::ReadContent(ReadContent { id: 9, hash }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Content(content) if content.id == 9 => Some(content.text.clone()),
            _ => None,
        })
        .await
        .expect("the page is in the content store")
}

async fn press(client: &mut Client, stream: &str, button: Button, column: u16, line: u16) {
    client
        .send(&ToDaemon::Mouse(Mouse {
            strm: stream.into(),
            action: MouseAction::Press { value: button },
            column,
            line,
            mods: NONE,
        }))
        .await;
}

async fn attached(client: &mut Client) -> String {
    let stream = open(client, None).await;
    client
        .send(&ToDaemon::Attach(Attach {
            id: 42,
            strm: stream.clone(),
        }))
        .await;
    watch(
        client,
        3,
        &stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    stream
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_program_that_asks_for_the_mouse_gets_its_clicks() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = attached(&mut client).await;
    let command = r"printf '\e[?1000h\e[?1006h'; read -k 9 click; printf '\e[?1000l\e[?1006l'; print -r -- ${click//$'\e'/ESC}";
    run(&mut client, &stream, command).await;
    frame_where(&mut client, |frame| frame.mouse == MouseMode::Clicks).await;
    press(&mut client, &stream, Button::Left, 4, 2).await;
    let output = output_of(&mut client, command).await;
    assert!(output.contains("ESC[<0;5;3M"), "{output}");
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn the_wheel_scrolls_a_full_screen_program_with_arrow_keys() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = attached(&mut client).await;
    let command =
        r"printf '\e[?1049h'; read -k 3 key; printf '\e[?1049l'; print -r -- ${key//$'\e'/ESC}";
    run(&mut client, &stream, command).await;
    frame_where(&mut client, |frame| frame.alt_screen).await;
    press(&mut client, &stream, Button::WheelUp, 0, 0).await;
    let output = output_of(&mut client, command).await;
    assert!(output.contains("ESC[A"), "{output}");
}

const FORGED: &str = "printf '\\e]7;file://evil/usr\\a\\e]6973;clear\\a\\e]6973;input;@;forged\\a'";

async fn forged_codes_change_nothing(client: &mut Client, stream: &str) {
    watch(
        client,
        6,
        stream,
        "mozaic:terminal/last-blocks",
        json!({"count": 10}),
    )
    .await;
    run(client, stream, FORGED).await;
    run(client, stream, "echo after-forged").await;
    answer_where(client, 6, |blocks| finished(blocks, "echo after-forged")).await;
    watch(
        client,
        7,
        stream,
        "mozaic:terminal/current-session",
        json!({}),
    )
    .await;
    let session = answer_where(client, 7, |session| session.is_object()).await;
    assert_ne!(session["reason"], "cleared", "{session}");
    assert_ne!(session["cwd"], "/usr", "{session}");
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn forged_codes_in_a_programs_output_are_not_the_shells_facts() {
    let daemon = start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let stream = open(&mut client, None).await;
    forged_codes_change_nothing(&mut client, &stream).await;
}

#[tokio::test]
#[ignore = "drives a real zsh with your config through the daemon, so it runs in the real tier"]
async fn a_terminal_kept_through_a_daemon_restart_still_ignores_forged_codes() {
    let mut daemon = start();
    let stream = {
        let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
        open(&mut client, None).await
    };
    daemon.restart();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    open(&mut client, Some(&stream)).await;
    forged_codes_change_nothing(&mut client, &stream).await;
}
