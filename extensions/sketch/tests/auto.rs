use std::time::Duration;

use mozaic_agent::{ReadNote, ReadsNoted, SessionStarted as ClaudeStarted};
use mozaic_attention::{Signal, Signals};
use mozaic_sketch::{
    Allow, AnswerPress, Close, Drawing, Drawn, How, Link, Open, Pressed, Show, Shown, StateChanged,
    StateValue,
};
use mozaic_terminal::{SessionReason, SessionStarted};
use mozaic_test::{Rig, Spawned, until};
use mozaic_ui::Block;
use mozaic_wit_json::WitResult;
use serde_json::{Value, json};

const CLAUDE: &str = "panel:claude";
const PANEL: &str = "panel:sketch";
const DRAWN: &str = "Your agent drew this panel, so Mozaic asks first.";

fn rig(mode: &str) -> Rig {
    let settings = format!("[extensions.\"mozaic:agent\"]\nauto-mode = \"{mode}\"\n");
    let rig = Rig::with_settings(
        &[
            "extensions/sketch",
            "extensions/agent",
            "extensions/terminal",
            "extensions/attention",
        ],
        &settings,
    );
    rig.log(
        CLAUDE,
        &SessionStarted {
            shell: "zsh".to_owned(),
            cwd: "/tmp".to_owned(),
            reason: SessionReason::Started,
        },
    );
    rig.log(
        CLAUDE,
        &ClaudeStarted {
            provider: "claude".to_owned(),
            session_id: "s1".to_owned(),
            cwd: "/tmp".to_owned(),
            agent_version: "1".to_owned(),
            adapter_version: None,
            mode: None,
            modes: Vec::new(),
            steering: false,
            options: Vec::new(),
        },
    );
    rig
}

fn read_the_web(rig: &Rig) {
    rig.log(
        CLAUDE,
        &ReadsNoted {
            notes: vec![ReadNote {
                what: "web page https://example.com".to_owned(),
                untrusted: true,
                private: false,
            }],
        },
    );
}

fn button(request: &str, payload: &Value) -> Value {
    json!({ "action": { "label": "Go", "request": request, "payload": payload, "strm": CLAUDE } })
}

fn run(command: &str) -> Value {
    button("mozaic:terminal/run", &json!({ "command": command }))
}

fn sketch_of(button: &Value) -> String {
    serde_json::to_string(&json!({ "sketch": 1, "title": "Buttons", "blocks": [button] }))
        .expect("a sketch encodes")
}

fn drawn(rig: &Rig) -> Vec<Block> {
    let drawing: Drawing = rig.query(PANEL, &Drawn {}).expect("drawn");
    serde_json::from_str(&rig.read(&drawing.blocks.hash)).expect("blocks")
}

fn panel(rig: &Rig, button: &Value) -> Shown {
    let show = Show {
        path: None,
        sketch: Some(sketch_of(button)),
        beside: None,
    };
    let WitResult::Ok { value: shown } = rig.request(CLAUDE, &show) else {
        panic!("shown");
    };
    open(rig, &shown.path);
    shown
}

fn open(rig: &Rig, path: &str) {
    let open = Open {
        path: path.to_owned(),
        maker: Some(CLAUDE.to_owned()),
        pinned: None,
    };
    assert_eq!(rig.request(PANEL, &open), WitResult::Ok { value: () });
}

fn press_of(rig: &Rig) -> Pressed {
    let Some(Block::Action(action)) = drawn(rig).into_iter().next() else {
        panic!("a button");
    };
    assert_eq!(action.request, "mozaic:sketch/press");
    let relay: Value = serde_json::from_str(&action.payload).expect("JSON");
    let text = |key: &str| relay[key].as_str().expect("text").to_owned();
    Pressed {
        button: text("button"),
        given: false,
        id: text("id"),
        request: text("request"),
        payload: text("payload"),
        strm: relay["strm"].as_str().map(str::to_owned),
        what: text("what"),
        detail: text("detail"),
    }
}

fn card(rig: &Rig) -> Option<String> {
    drawn(rig).into_iter().find_map(|block| match block {
        Block::Banner(banner) => banner.detail,
        _ => None,
    })
}

#[derive(Clone, Copy)]
enum Answering {
    Risk(&'static str),
    Haiku(&'static str),
    NoHaiku,
}

fn answer(spawned: &Spawned, answering: Answering) {
    let said = match answering {
        Answering::Risk(level) => {
            assert!(spawned.program.ends_with("/mozaic"), "{}", spawned.program);
            assert_eq!(spawned.args[0], "risk");
            json!({ "level": level, "reason": null }).to_string()
        }
        Answering::Haiku(level) => {
            assert_eq!(spawned.program, "/bin/sh");
            assert_eq!(spawned.args.last().map(String::as_str), Some("haiku"));
            json!({ "is_error": false, "structured_output": { "level": level } }).to_string()
        }
        Answering::NoHaiku => {
            spawned.send_line("sh: claude: command not found");
            spawned.exit(Some(127));
            return;
        }
    };
    spawned.send_line(&said);
    spawned.exit(Some(0));
}

fn press(rig: &Rig, pressed: &Pressed, answers: &[Answering]) -> bool {
    let answers = answers.to_vec();
    let reply = if answers.is_empty() {
        rig.request(PANEL, pressed)
    } else {
        rig.request_driving_each(PANEL, pressed, move |spawned| {
            for answering in answers {
                answer(&spawned(), answering);
            }
        })
    };
    assert!(
        rig.spawned_within(Duration::from_millis(200)).is_none(),
        "something ran that wasn't expected"
    );
    match reply {
        WitResult::Ok { value } => value,
        WitResult::Err { value } => panic!("{value}"),
    }
}

fn pressed_once(mode: &str, button: &Value, answers: &[Answering]) -> (bool, Option<String>) {
    let rig = rig(mode);
    panel(&rig, button);
    let ran = press(&rig, &press_of(&rig), answers);
    (ran, card(&rig))
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn always_ask_asks_for_everything_and_looks_up_only_what_may_be_remembered() {
    let rig = rig("always-ask");
    panel(&rig, &run("ls"));
    assert!(!press(
        &rig,
        &press_of(&rig),
        &[Answering::Risk("sends-out")]
    ));
    assert_eq!(card(&rig).as_deref(), Some(DRAWN));
    assert_eq!(
        answers(&rig),
        ["Run once", "Cancel", "Always allow this button"]
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn what_only_reads_runs_and_a_read_only_command_asks_no_model() {
    for mode in ["auto", "never-ask"] {
        let safe = button("mozaic:git/branches", &json!({}));
        assert!(pressed_once(mode, &safe, &[Answering::Risk("safe")]).0);
        assert!(pressed_once(mode, &run("git status"), &[Answering::Risk("sends-out")]).0);
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn small_changes_run_and_sending_out_or_destroying_asks_whatever_the_setting() {
    let change = button("mozaic:git/switch-branch", &json!({ "name": "dev" }));
    for mode in ["auto", "never-ask"] {
        let rig = rig(mode);
        panel(&rig, &change);
        for level in ["sends-out", "destroys", "added", "unknown"] {
            let asks = [Answering::Risk(level)];
            assert!(!press(&rig, &press_of(&rig), &asks), "{mode} {level}");
            assert!(card(&rig).is_some(), "{mode} {level}");
            let runs = [Answering::Risk("changes")];
            assert!(press(&rig, &press_of(&rig), &runs), "{mode} {level}");
            assert_eq!(card(&rig), None, "{mode} {level}");
        }
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn what_haiku_says_sends_out_or_destroys_or_cant_tell_asks_whatever_the_setting() {
    for mode in ["auto", "never-ask"] {
        let rig = rig(mode);
        for level in ["sends-out", "destroys", "unsure"] {
            panel(&rig, &run(&format!("make {level}")));
            let answers = [Answering::Risk("sends-out"), Answering::Haiku(level)];
            assert!(!press(&rig, &press_of(&rig), &answers), "{mode} {level}");
        }
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn auto_asks_before_a_wide_change_and_never_ask_runs_it() {
    let answers = [
        Answering::Risk("sends-out"),
        Answering::Haiku("wide-change"),
    ];
    let (ran, asked) = pressed_once("auto", &run("mv ~/a ~/b"), &answers);
    assert!(!ran);
    assert!(
        asked
            .expect("a card")
            .starts_with("Haiku says this is a wide change")
    );
    assert!(pressed_once("never-ask", &run("mv ~/a ~/b"), &answers).0);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn once_the_session_read_untrusted_text_a_change_asks_and_a_read_still_runs() {
    for mode in ["auto", "never-ask"] {
        for before in [true, false] {
            let rig = rig(mode);
            if before {
                read_the_web(&rig);
            }
            panel(
                &rig,
                &button("mozaic:git/switch-branch", &json!({ "name": "dev" })),
            );
            if !before {
                read_the_web(&rig);
            }
            assert!(!press(&rig, &press_of(&rig), &[Answering::Risk("changes")]));
            assert!(
                card(&rig)
                    .expect("a card")
                    .contains("web page https://example.com")
            );
            assert!(press(&rig, &press_of(&rig), &[Answering::Risk("safe")]));
            assert_eq!(card(&rig), None);
        }
    }
}

fn asks_as_unseen(rig: &Rig) {
    assert!(!press(rig, &press_of(rig), &[Answering::Risk("changes")]));
    assert!(
        card(rig)
            .expect("a card")
            .starts_with("Mozaic didn't see who wrote this version")
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_version_nobody_was_seen_writing_asks_before_it_changes_anything() {
    let rig = rig("never-ask");
    let change = button("mozaic:git/switch-branch", &json!({ "name": "dev" }));
    let shown = panel(&rig, &change);
    let other = button("mozaic:git/switch-branch", &json!({ "name": "other" }));
    std::fs::write(&shown.path, sketch_of(&other)).expect("saved behind its back");
    open(&rig, &shown.path);
    asks_as_unseen(&rig);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_save_the_open_panel_picks_up_isnt_taken_as_its_agents() {
    let rig = rig("never-ask");
    let change = button("mozaic:git/switch-branch", &json!({ "name": "dev" }));
    let shown = panel(&rig, &change);
    let before = press_of(&rig).payload;
    let other = button("mozaic:git/switch-branch", &json!({ "name": "other" }));
    std::fs::write(&shown.path, sketch_of(&other)).expect("saved behind its back");
    until("the panel to draw what was saved", || {
        (press_of(&rig).payload != before).then_some(())
    });
    asks_as_unseen(&rig);
    let show = Show {
        path: Some(shown.path.clone()),
        sketch: None,
        beside: None,
    };
    assert!(matches!(rig.request(CLAUDE, &show), WitResult::Ok { .. }));
    assert!(press(&rig, &press_of(&rig), &[Answering::Risk("changes")]));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_button_is_judged_once_and_again_when_it_changes() {
    let rig = rig("auto");
    panel(&rig, &run("make one"));
    let asked = [Answering::Risk("sends-out"), Answering::Haiku("changes")];
    assert!(press(&rig, &press_of(&rig), &asked));
    assert!(press(
        &rig,
        &press_of(&rig),
        &[Answering::Risk("sends-out")]
    ));
    panel(&rig, &run("make two"));
    open(&rig, &panel(&rig, &run("make two")).path);
    let changed = [Answering::Risk("sends-out"), Answering::Haiku("destroys")];
    assert!(!press(&rig, &press_of(&rig), &changed));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_model_that_cant_answer_asks_says_why_and_is_tried_again() {
    let rig = rig("never-ask");
    panel(&rig, &run("make one"));
    let failing = [Answering::Risk("sends-out"), Answering::NoHaiku];
    assert!(!press(&rig, &press_of(&rig), &failing));
    assert_eq!(
        card(&rig).as_deref(),
        Some("Haiku couldn't be asked (sh: claude: command not found), so Mozaic asks first.")
    );
    let then = [Answering::Risk("sends-out"), Answering::Haiku("safe")];
    assert!(press(&rig, &press_of(&rig), &then));
}

fn answers(rig: &Rig) -> Vec<String> {
    drawn(rig)
        .into_iter()
        .find_map(|block| match block {
            Block::Banner(banner) => Some(
                banner
                    .primary
                    .into_iter()
                    .chain(banner.actions)
                    .map(|action| action.label)
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

fn ticket(rig: &Rig) -> String {
    let payload = drawn(rig)
        .into_iter()
        .find_map(|block| match block {
            Block::Banner(banner) => banner.primary.map(|action| action.payload),
            _ => None,
        })
        .expect("a card");
    let relay: Value = serde_json::from_str(&payload).expect("JSON");
    relay["ticket"].as_str().expect("a ticket").to_owned()
}

fn answered(rig: &Rig, ticket: &str, how: How) -> WitResult<(), String> {
    rig.request(
        PANEL,
        &AnswerPress {
            ticket: ticket.to_owned(),
            how,
        },
    )
}

fn destroying() -> [Answering; 2] {
    [Answering::Risk("sends-out"), Answering::Haiku("destroys")]
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn something_that_destroys_is_never_offered_always_allow_and_its_refused_if_asked() {
    for mode in ["always-ask", "auto", "never-ask"] {
        let rig = rig(mode);
        panel(&rig, &run("make gone"));
        let pressed = press_of(&rig);
        assert!(!press(&rig, &pressed, &destroying()), "{mode}");
        assert_eq!(answers(&rig), ["Run once", "Cancel"], "{mode}");
        let ticket = ticket(&rig);
        assert!(matches!(
            answered(&rig, &ticket, How::Always),
            WitResult::Err { .. }
        ));
        let allow = Allow { id: pressed.id };
        assert!(matches!(rig.request(PANEL, &allow), WitResult::Err { .. }));
        assert_eq!(
            answered(&rig, &ticket, How::Once),
            WitResult::Ok { value: () }
        );
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn an_allowed_button_runs_until_it_turns_out_to_destroy() {
    let rig = rig("always-ask");
    let button = button("mozaic:git/switch-branch", &json!({ "name": "dev" }));
    panel(&rig, &button);
    assert!(!press(&rig, &press_of(&rig), &[Answering::Risk("changes")]));
    assert_eq!(
        answered(&rig, &ticket(&rig), How::Always),
        WitResult::Ok { value: () }
    );
    assert!(press(&rig, &press_of(&rig), &[Answering::Risk("changes")]));
    assert!(!press(
        &rig,
        &press_of(&rig),
        &[Answering::Risk("destroys")]
    ));
    assert_eq!(answers(&rig), ["Run once", "Cancel"]);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_button_allowed_under_the_old_short_key_is_asked_about_again() {
    let rig = rig("always-ask");
    let button = button("mozaic:git/switch-branch", &json!({ "name": "dev" }));
    let shown = panel(&rig, &button);
    let id = press_of(&rig).id;
    rig.log(
        "mozaic:sketch",
        &StateChanged {
            path: shown.path,
            state: StateValue {
                key: format!("_allowed#{id}"),
                value: "true".to_owned(),
            },
        },
    );
    assert!(!press(&rig, &press_of(&rig), &[Answering::Risk("changes")]));
}

fn web() -> Value {
    button(
        "mozaic:web/show",
        &json!({ "url": "https://example.com/a" }),
    )
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_web_page_opens_at_once_until_untrusted_text_was_read_under_every_setting() {
    for mode in ["always-ask", "auto", "never-ask"] {
        let rig = rig(mode);
        panel(&rig, &web());
        assert!(press(&rig, &press_of(&rig), &[]), "{mode}");
        let link = Link {
            url: "https://example.com/b".to_owned(),
        };
        assert_eq!(rig.request(PANEL, &link), WitResult::Ok { value: None });
        read_the_web(&rig);
        assert!(!press(&rig, &press_of(&rig), &[]), "{mode}");
        assert!(card(&rig).expect("a card").contains("can carry data out"));
        let WitResult::Ok { value: Some(why) } = rig.request(PANEL, &link) else {
            panic!("a link asks");
        };
        assert!(why.contains("web page https://example.com"));
    }
}

fn inbox(rig: &Rig) -> Option<Signal> {
    let signals: Vec<Signal> = rig.query("mozaic:attention", &Signals {});
    signals.into_iter().next()
}

fn run_from_the_inbox(line: &Signal) -> AnswerPress {
    let relay: Value = serde_json::from_str(&line.actions[0].payload).expect("JSON");
    assert_eq!(line.actions[0].request, "mozaic:sketch/press");
    assert_eq!(relay["how"], "once");
    AnswerPress {
        ticket: relay["ticket"].as_str().expect("a ticket").to_owned(),
        how: How::Once,
    }
}

fn closed_while_judged(rig: &Rig) -> Signal {
    let pressed = press_of(rig);
    let answering = |spawned: Spawned| {
        let judging = spawned.program == "/bin/sh";
        answer(
            &spawned,
            if judging {
                Answering::Haiku("destroys")
            } else {
                Answering::Risk("sends-out")
            },
        );
    };
    let (ran, closed) = rig.request_interrupted((PANEL, &pressed), (PANEL, &Close {}), answering);
    assert_eq!(ran, WitResult::Ok { value: false });
    assert_eq!(closed, WitResult::Ok { value: () });
    until("a line in the Inbox", || inbox(rig))
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_question_answered_in_one_place_cant_run_again_from_the_other() {
    for inbox_first in [true, false] {
        let rig = rig("auto");
        let shown = panel(&rig, &run("make gone"));
        let line = closed_while_judged(&rig);
        assert_eq!(line.title, "A panel wants to run “make gone”.");
        open(&rig, &shown.path);
        let from_inbox = run_from_the_inbox(&line);
        assert_eq!(ticket(&rig), from_inbox.ticket);
        let from_card = AnswerPress {
            ticket: ticket(&rig),
            how: How::Once,
        };
        let (first, second) = if inbox_first {
            (from_inbox, from_card)
        } else {
            (from_card, from_inbox)
        };
        assert_eq!(rig.request(PANEL, &first), WitResult::Ok { value: () });
        assert!(matches!(rig.request(PANEL, &second), WitResult::Err { .. }));
        assert_eq!(card(&rig), None);
        until("the line cleared", || inbox(&rig).is_none().then_some(()));
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn two_answers_at_nearly_the_same_moment_run_it_once() {
    let rig = rig("auto");
    panel(&rig, &run("make gone"));
    assert!(!press(&rig, &press_of(&rig), &destroying()));
    let answer = AnswerPress {
        ticket: ticket(&rig),
        how: How::Once,
    };
    let (first, second) = rig.request_together(PANEL, &answer, &answer);
    let ran = [first, second]
        .iter()
        .filter(|reply| matches!(reply, WitResult::Ok { .. }))
        .count();
    assert_eq!(ran, 1);
}
