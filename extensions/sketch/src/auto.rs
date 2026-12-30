use futures::StreamExt;
use futures::future::{Either, select};
use mozaic_agent::{ActionLevel, AskWhy, AsksFirst, AsksFirstReply, CurrentSession, SessionReads};
use mozaic_attention::{Action, Raise, Severity};
use mozaic_reactor::{Command, Process};
use mozaic_terminal::Busy;
use serde_json::{Value, json};

use crate::expand::{Asking, PRESS, WEB_SHOW, title};
use crate::mozaic_sketch::{Authored, ButtonJudged, Judged, JudgedLevel, PACKAGE, SketchAuthored};
use crate::{judge, shell};

const TERMINAL_RUN: &str = "mozaic:terminal/run";
const JUDGE_WITHIN_MS: u32 = 30_000;
const FORWARDED: [&str; 5] = [
    "MOZAIC_SOCKET",
    "MOZAIC_CONFIG_DIR",
    "MOZAIC_CACHE_DIR",
    "MOZAIC_BIN",
    "HOME",
];

pub struct Press {
    pub asking: Asking,
    pub panel: String,
    pub shown: String,
    pub path: String,
    pub author: Author,
    pub allowed: bool,
    pub given: bool,
    pub project: bool,
}

pub struct Author {
    pub revision: String,
    pub maker: Option<String>,
}

pub enum Decision {
    Run,
    Ask { why: String, lasting: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum From {
    Declared(Option<String>),
    Haiku,
    Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Level(ActionLevel, From),
    Unsure(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    Nothing,
    Untrusted(String),
    Unseen,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Risk {
    Declared(ActionLevel, Option<String>),
    Unlabelled,
    Refused(&'static str),
}

pub fn risk(said: &str) -> Risk {
    let said: Value = serde_json::from_str(said.trim()).unwrap_or_default();
    let reason = said["reason"].as_str().map(str::to_owned);
    let level = match said["level"].as_str() {
        Some("safe") => ActionLevel::Safe,
        Some("changes") => ActionLevel::Changes,
        Some("sends-out") => ActionLevel::SendsOut,
        Some("destroys") => ActionLevel::Destroys,
        Some("unlabelled") => return Risk::Unlabelled,
        Some("added") => return Risk::Refused("It's from an extension you added"),
        Some("unknown") => return Risk::Refused("Mozaic doesn't know what this request does"),
        _ => return Risk::Refused("Mozaic couldn't look up what this does"),
    };
    Risk::Declared(level, reason)
}

pub fn button_key(asking: &Asking) -> String {
    json!([asking.request, asking.payload, asking.strm]).to_string()
}

fn judged(level: JudgedLevel) -> Found {
    let level = match level {
        JudgedLevel::Safe => ActionLevel::Safe,
        JudgedLevel::Changes => ActionLevel::Changes,
        JudgedLevel::WideChange => ActionLevel::WideChange,
        JudgedLevel::SendsOut => ActionLevel::SendsOut,
        JudgedLevel::Destroys => ActionLevel::Destroys,
        JudgedLevel::Unsure => {
            return Found::Unsure("Haiku couldn't tell what this does".to_owned());
        }
    };
    Found::Level(level, From::Haiku)
}

fn spelled(why: AskWhy, from: &From) -> String {
    let says = |what: &str, fallback: &str| match from {
        From::Declared(Some(reason)) => format!("{reason}. {fallback}"),
        From::Haiku => format!("Haiku says this {what}. {fallback}"),
        From::Declared(None) | From::Command => format!("This {what}. {fallback}"),
    };
    match why {
        AskWhy::SendsOut => says("sends something out", "Sending something out always asks."),
        AskWhy::Destroys => says(
            "removes or overwrites something for good",
            "That always asks.",
        ),
        AskWhy::WideChange => says(
            "is a wide change, or one that's hard to put back",
            "Auto asks first.",
        ),
        AskWhy::AlwaysAsk | AskWhy::Unknown | AskWhy::ReadUntrusted => {
            "Mozaic asks first.".to_owned()
        }
    }
}

pub fn detail(why: AskWhy, found: &Found, read: &Read, drawn: &str) -> String {
    match (why, found, read) {
        (AskWhy::AlwaysAsk, ..) => drawn.to_owned(),
        (AskWhy::Unknown, Found::Unsure(said), _) => format!("{said}, so Mozaic asks first."),
        (AskWhy::ReadUntrusted, _, Read::Untrusted(what)) => format!(
            "Your agent had read text someone else wrote ({what}), so Mozaic asks before this changes anything."
        ),
        (AskWhy::ReadUntrusted, ..) => {
            "Mozaic didn't see who wrote this version of the sketch, so it asks before this changes anything.".to_owned()
        }
        (why, Found::Level(_, from), _) => spelled(why, from),
        (why, Found::Unsure(_), _) => spelled(why, &From::Command),
    }
}

fn command(program: &str, args: &[String]) -> Command {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut command = Command::new(program, &args, "/");
    command.env = FORWARDED
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
        .collect();
    command
}

async fn ran(command: Command, within: u32) -> Result<(Option<i32>, String), String> {
    let process = Process::start(&command);
    let finished = Box::pin(async move {
        let lines: Vec<String> = process.lines().collect().await;
        (process.exited().await, lines.join("\n"))
    });
    match select(finished, Box::pin(mozaic_reactor::sleep(within))).await {
        Either::Left((finished, _)) => Ok(finished),
        Either::Right(_) => {
            process.kill();
            Err("it didn't answer in time".to_owned())
        }
    }
}

async fn looked_up(request: &str) -> Risk {
    let Ok(bin) = std::env::var("MOZAIC_BIN") else {
        return Risk::Refused("Mozaic couldn't look up what this does");
    };
    let asked = command(
        &format!("{bin}/mozaic"),
        &["risk".to_owned(), request.to_owned()],
    );
    match ran(asked, JUDGE_WITHIN_MS).await {
        Ok((Some(0), said)) => risk(&said),
        _ => Risk::Refused("Mozaic couldn't look up what this does"),
    }
}

async fn asked_haiku(press: &Press) -> Found {
    let input = judge::input(&press.asking.request, &press.asking.payload);
    let asked = command("/bin/sh", &judge::arguments(&input));
    let answered = ran(asked, JUDGE_WITHIN_MS)
        .await
        .and_then(|(code, said)| judge::answer(code, &said));
    let level = match answered {
        Ok(level) => level,
        Err(why) => return Found::Unsure(format!("Haiku couldn't be asked ({why})")),
    };
    let kept = ButtonJudged {
        path: press.path.clone(),
        button: button_key(&press.asking),
        level,
    };
    if let Err(reason) = mozaic_reactor::emit(PACKAGE, &kept, None) {
        eprintln!("keeping what Haiku said: {reason}");
    }
    judged(level)
}

async fn judged_once(press: &Press) -> Found {
    let known = Judged {
        path: press.path.clone(),
        button: button_key(&press.asking),
    };
    match mozaic_reactor::query(PACKAGE, &known) {
        Ok(Some(level)) => judged(level),
        _ => asked_haiku(press).await,
    }
}

fn typed_command(payload: &str) -> Option<String> {
    let payload: Value = serde_json::from_str(payload).ok()?;
    payload["command"].as_str().map(str::to_owned)
}

async fn shell_found(press: &Press) -> Found {
    let unsure = |why: &str| Found::Unsure(why.to_owned());
    let Some(typed) = typed_command(&press.asking.payload) else {
        return unsure("Mozaic can't see the command");
    };
    let Some(terminal) = press.asking.strm.as_deref() else {
        return unsure("Mozaic can't see which terminal this goes to");
    };
    match mozaic_reactor::query(terminal, &Busy {}) {
        Ok(false) if shell::read_only(&typed) => Found::Level(ActionLevel::Safe, From::Command),
        Ok(false) => judged_once(press).await,
        Ok(true) => unsure("This would be typed into whatever the terminal is busy running"),
        Err(_) => unsure("Mozaic couldn't check the terminal"),
    }
}

async fn found(press: &Press) -> Found {
    if press.asking.payload.len() > judge::LONGEST {
        return Found::Unsure("It's too long for Mozaic to judge".to_owned());
    }
    match looked_up(&press.asking.request).await {
        Risk::Refused(why) => Found::Unsure(why.to_owned()),
        _ if press.asking.request == TERMINAL_RUN => shell_found(press).await,
        Risk::Declared(level, reason) => Found::Level(level, From::Declared(reason)),
        Risk::Unlabelled => judged_once(press).await,
    }
}

pub fn read_before(path: &str, author: &Author) -> Read {
    let authored = Authored {
        path: path.to_owned(),
        revision: author.revision.clone(),
    };
    let Ok(Some(authorship)) = mozaic_reactor::query(PACKAGE, &authored) else {
        return Read::Unseen;
    };
    if let Some(what) = authorship.untrusted {
        return Read::Untrusted(what);
    }
    let Some(maker) = author.maker.as_deref() else {
        return Read::Nothing;
    };
    match mozaic_reactor::query(maker, &SessionReads {}) {
        Ok(reads) => reads
            .untrusted
            .map_or(Read::Nothing, |read| Read::Untrusted(read.what)),
        Err(_) => Read::Unseen,
    }
}

pub fn carried_out(read: &Read) -> Option<String> {
    match read {
        Read::Nothing => None,
        Read::Untrusted(what) => Some(format!(
            "Your agent had read text someone else wrote ({what}), and a web address can carry data out, so Mozaic asks before opening it."
        )),
        Read::Unseen => Some(
            "Mozaic didn't see who wrote this version of the sketch, and a web address can carry data out, so it asks before opening it."
                .to_owned(),
        ),
    }
}

async fn asks_first(level: ActionLevel, untrusted: bool) -> Result<Option<AskWhy>, String> {
    let asked = AsksFirst {
        levels: vec![level],
        untrusted,
    };
    match mozaic_reactor::request(mozaic_agent::PACKAGE, &asked).await? {
        AsksFirstReply::Ok { value } => Ok(value),
        AsksFirstReply::Err { value } => Err(value),
    }
}

fn may_be_remembered(found: &Found) -> bool {
    matches!(found, Found::Level(level, _) if *level != ActionLevel::Destroys)
}

fn ask(why: String, lasting: bool) -> Decision {
    Decision::Ask { why, lasting }
}

async fn web_page(press: &Press) -> Decision {
    match carried_out(&read_before(&press.path, &press.author)) {
        Some(why) if !press.allowed => ask(why, true),
        _ => Decision::Run,
    }
}

pub async fn decide(press: &Press) -> Decision {
    if press.asking.request == WEB_SHOW {
        return web_page(press).await;
    }
    let found = found(press).await;
    let lasting = may_be_remembered(&found);
    if press.allowed && lasting {
        return Decision::Run;
    }
    let level = match &found {
        Found::Level(level, _) => *level,
        Found::Unsure(_) => ActionLevel::Unknown,
    };
    let drawn = &press.asking.detail;
    if press.project {
        return ask(drawn.clone(), lasting);
    }
    let read = read_before(&press.path, &press.author);
    let unread = |reason: String| {
        ask(
            format!("Mozaic couldn't read auto mode ({reason})."),
            lasting,
        )
    };
    match asks_first(level, read != Read::Nothing).await {
        Ok(None) if !press.given => Decision::Run,
        Ok(None) => ask(drawn.clone(), lasting),
        Ok(Some(AskWhy::AlwaysAsk)) if level == ActionLevel::Destroys => {
            ask(detail(AskWhy::Destroys, &found, &read, drawn), lasting)
        }
        Ok(Some(why)) => ask(detail(why, &found, &read, drawn), lasting),
        Err(reason) => unread(reason),
    }
}

pub fn saw_written(terminal: &str, path: &str, revision: impl FnOnce() -> Option<String>) {
    if !matches!(
        mozaic_reactor::query(terminal, &CurrentSession {}),
        Ok(Some(_))
    ) {
        return;
    }
    let untrusted = match mozaic_reactor::query(terminal, &SessionReads {}) {
        Ok(reads) => reads.untrusted.map(|read| read.what),
        Err(_) => Some("something Mozaic couldn't check".to_owned()),
    };
    let Some(revision) = revision() else {
        return;
    };
    let authored = SketchAuthored {
        path: path.to_owned(),
        revision,
        untrusted,
    };
    if let Err(reason) = mozaic_reactor::emit(PACKAGE, &authored, None) {
        eprintln!("keeping who wrote {path}: {reason}");
    }
}

pub fn inbox_key(asking: &Asking) -> String {
    format!("run-{}", asking.id)
}

pub fn inbox_line(press: &Press, asking: &Asking) -> Raise {
    let strm = asking.strm.clone().unwrap_or_else(|| press.panel.clone());
    let action = |label: &str, how: &str| Action {
        label: label.to_owned(),
        strm: PACKAGE.to_owned(),
        request: PRESS.to_owned(),
        payload: json!({
            "id": asking.id,
            "ticket": asking.ticket,
            "request": asking.request,
            "payload": asking.payload,
            "strm": strm,
            "how": how,
        })
        .to_string(),
        emphasis: None,
    };
    Raise {
        key: inbox_key(asking),
        severity: Severity::Warn,
        title: title(asking).replacen("This panel", "A panel", 1),
        detail: Some(asking.detail.clone()),
        panel: press.author.maker.clone(),
        workspace: None,
        actions: vec![action("Run once", "once"), action("Don't", "cancel")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking(payload: &str) -> Asking {
        Asking {
            id: "0123456789abcdef".into(),
            request: TERMINAL_RUN.into(),
            payload: payload.into(),
            strm: Some("panel:t".into()),
            what: "“ls”".into(),
            detail: "Your agent drew this panel, so Mozaic asks first.".into(),
            button: String::new(),
            ticket: "t".into(),
            lasting: true,
        }
    }

    #[test]
    fn a_changed_payload_or_terminal_is_another_button() {
        let one = button_key(&asking("{\"command\":\"ls\"}"));
        assert_ne!(one, button_key(&asking("{\"command\":\"ls -a\"}")));
        let mut moved = asking("{\"command\":\"ls\"}");
        moved.strm = Some("panel:u".into());
        assert_ne!(one, button_key(&moved));
    }

    #[test]
    fn what_the_command_line_says_of_a_request_is_read_or_refused() {
        assert_eq!(
            risk(r#"{"level":"sends-out","reason":"Pushes commits"}"#),
            Risk::Declared(ActionLevel::SendsOut, Some("Pushes commits".into()))
        );
        assert_eq!(
            risk(r#"{"level":"unlabelled","reason":null}"#),
            Risk::Unlabelled
        );
        for refused in [r#"{"level":"added"}"#, r#"{"level":"unknown"}"#, "oops", ""] {
            assert!(matches!(risk(refused), Risk::Refused(_)), "{refused}");
        }
    }

    #[test]
    fn the_card_says_why_it_asks() {
        let drawn = "Your agent drew this panel, so Mozaic asks first.";
        let pushes = Found::Level(
            ActionLevel::SendsOut,
            From::Declared(Some("Pushes commits".into())),
        );
        assert_eq!(
            detail(AskWhy::AlwaysAsk, &pushes, &Read::Nothing, drawn),
            drawn
        );
        assert_eq!(
            detail(AskWhy::SendsOut, &pushes, &Read::Nothing, drawn),
            "Pushes commits. Sending something out always asks."
        );
        assert_eq!(
            detail(
                AskWhy::Destroys,
                &Found::Level(ActionLevel::Destroys, From::Haiku),
                &Read::Nothing,
                drawn
            ),
            "Haiku says this removes or overwrites something for good. That always asks."
        );
        let changes = Found::Level(ActionLevel::Changes, From::Haiku);
        assert_eq!(
            detail(
                AskWhy::ReadUntrusted,
                &changes,
                &Read::Untrusted("web page x".into()),
                drawn
            ),
            "Your agent had read text someone else wrote (web page x), so Mozaic asks before this changes anything."
        );
        assert!(
            detail(AskWhy::ReadUntrusted, &changes, &Read::Unseen, drawn)
                .starts_with("Mozaic didn't see who wrote this version")
        );
        assert_eq!(
            detail(
                AskWhy::Unknown,
                &Found::Unsure("Haiku couldn't be asked (it didn't answer in time)".into()),
                &Read::Nothing,
                drawn
            ),
            "Haiku couldn't be asked (it didn't answer in time), so Mozaic asks first."
        );
    }

    #[test]
    fn a_line_in_the_inbox_answers_the_same_question_as_the_card() {
        let press = Press {
            asking: asking("{\"command\":\"git push\"}"),
            panel: "panel:sketch".into(),
            shown: "/p".into(),
            path: "/p".into(),
            author: Author {
                revision: "r".into(),
                maker: Some("panel:claude".into()),
            },
            allowed: false,
            given: false,
            project: false,
        };
        let raise = inbox_line(&press, &press.asking);
        let labels: Vec<&str> = raise
            .actions
            .iter()
            .map(|action| action.label.as_str())
            .collect();
        assert_eq!(labels, ["Run once", "Don't"]);
        for (action, how) in raise.actions.iter().zip(["once", "cancel"]) {
            assert_eq!(action.request, PRESS);
            let relay: Value = serde_json::from_str(&action.payload).expect("JSON");
            assert_eq!(relay["ticket"], "t");
            assert_eq!(relay["how"], how);
            assert_eq!(relay["payload"], press.asking.payload);
            assert_eq!(relay["strm"], "panel:t");
        }
    }
}
