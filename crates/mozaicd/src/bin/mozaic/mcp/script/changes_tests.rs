use std::cell::RefCell;
use std::collections::VecDeque;

use mozaic_window::ToolKind;
use serde_json::json;

use super::*;

#[derive(Default)]
struct Fake {
    verdicts: RefCell<VecDeque<Value>>,
    failing: Option<(usize, &'static str)>,
    changed_from: Option<usize>,
    looked: RefCell<usize>,
    log: RefCell<Vec<String>>,
    heard: RefCell<Vec<(String, Value)>>,
}

impl Agent for &Fake {
    async fn asked(&self, typ: &str, payload: Value) -> Result<Value, String> {
        self.log.borrow_mut().push(typ.to_owned());
        self.heard.borrow_mut().push((typ.to_owned(), payload));
        Ok(match typ {
            "ask-to-change" => json!("change-1"),
            "send-verdict" => self
                .verdicts
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| verdict("waiting", None)),
            _ => Value::Null,
        })
    }
}

impl Maker for &Fake {
    async fn unchanged(&self, _change: &Change) -> bool {
        let at = *self.looked.borrow();
        *self.looked.borrow_mut() += 1;
        self.changed_from.is_none_or(|from| at < from)
    }

    async fn make(&self, change: &Change) -> Result<Value, String> {
        let made = self
            .log
            .borrow()
            .iter()
            .filter(|line| line.starts_with("made"))
            .count();
        self.log.borrow_mut().push(format!(
            "made {} {} {}",
            change.tool, change.stream, change.payload
        ));
        match self.failing {
            Some((at, why)) if at == made => Err(why.to_owned()),
            _ => Ok(Value::Null),
        }
    }
}

fn verdict(state: &str, said: Option<&str>) -> Value {
    json!({"state": state, "said": said})
}

fn answering(verdicts: Vec<Value>) -> Fake {
    Fake {
        verdicts: RefCell::new(verdicts.into()),
        ..Fake::default()
    }
}

fn going() -> Fake {
    answering(vec![verdict("go", None)])
}

fn tool(name: &str, strm: Option<&str>) -> OfferedTool {
    OfferedTool {
        name: name.into(),
        typ: "mozaic:queue/move".into(),
        kind: ToolKind::Request,
        description: "Moves a card.".into(),
        schema: json!({"type": "object", "properties": {"id": {}, "column": {}, "note": {}}})
            .to_string(),
        reads: false,
        strm: strm.map(str::to_owned),
        answers: None,
    }
}

fn moving(id: &str) -> Change {
    Change::written(
        &tool("queue_move", Some("mozaic:queue")),
        Label::default(),
        &json!({"id": id, "column": "next"}),
        None,
    )
    .unwrap()
}

fn list(ids: &[&str]) -> List {
    let mut list = List::default();
    for id in ids {
        list.add(moving(id)).unwrap();
    }
    list
}

async fn ran(fake: &Fake, ids: &[&str]) -> Outcome {
    let (_keep, mut cancelled) = oneshot::channel();
    let session = Session::marked(fake);
    let asking = Asking {
        call: Some("toolu_1"),
        script: "return 1",
        read: &[],
        engine: None,
    };
    list(ids)
        .run(Some(&session), &fake, &asking, &mut cancelled, || {})
        .await
}

fn log(fake: &Fake) -> Vec<String> {
    fake.log.borrow().clone()
}

fn made(fake: &Fake) -> Vec<String> {
    log(fake)
        .into_iter()
        .filter(|line| line.starts_with("made"))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn nothing_changes_before_the_answer() {
    let fake = answering(vec![
        verdict("waiting", None),
        verdict("waiting", None),
        verdict("go", None),
    ]);
    ran(&fake, &["a"]).await;
    assert_eq!(
        log(&fake),
        [
            "ask-to-change",
            "send-verdict",
            "send-verdict",
            "send-verdict",
            r#"made queue_move mozaic:queue {"column":"next","id":"a","note":null}"#,
            "note-ran",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn saying_no_changes_nothing() {
    let fake = answering(vec![verdict(
        "refused",
        Some("You said not to make these changes"),
    )]);
    assert_eq!(
        ran(&fake, &["a", "b"]).await,
        Outcome::Refused("You said not to make these changes".to_owned())
    );
    assert_eq!(made(&fake), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn what_runs_is_what_was_shown_in_order() {
    let fake = going();
    ran(&fake, &["a", "b"]).await;
    let shown = fake.heard.borrow()[0].1.clone();
    assert_eq!(
        shown,
        json!({"call": "toolu_1", "script": "return 1", "read": [], "changes": [
            {"title": "Queue move", "parts": [{"label": "column", "value": "next"}, {"label": "id", "value": "a"}]},
            {"title": "Queue move", "parts": [{"label": "column", "value": "next"}, {"label": "id", "value": "b"}]},
        ]})
    );
    assert_eq!(made(&fake).len(), 2);
    assert!(made(&fake)[0].contains(r#""id":"a""#));
    assert!(made(&fake)[1].contains(r#""id":"b""#));
}

#[tokio::test(start_paused = true)]
async fn an_extensions_engine_is_named_to_the_card() {
    let fake = going();
    let (_keep, mut cancelled) = oneshot::channel();
    let asking = Asking {
        call: None,
        script: "queue_move {}",
        read: &[],
        engine: Some(Used {
            language: "lines",
            extension: "me:lines",
        }),
    };
    list(&["a"])
        .run(
            Some(&Session::marked(&fake)),
            &&fake,
            &asking,
            &mut cancelled,
            || {},
        )
        .await;
    assert_eq!(
        fake.heard.borrow()[0].1["engine"],
        json!({"language": "lines", "extension": "me:lines"})
    );
}

#[tokio::test(start_paused = true)]
async fn a_list_that_was_all_made_is_reported_too() {
    let fake = going();
    ran(&fake, &["a", "b"]).await;
    assert_eq!(
        fake.heard.borrow().last().unwrap(),
        &(
            "note-ran".to_owned(),
            json!({"ticket": "change-1", "made": 2, "why": null})
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_failure_stops_the_rest_and_is_reported() {
    let fake = Fake {
        failing: Some((1, "no card has that id")),
        ..going()
    };
    let outcome = ran(&fake, &["a", "b", "c"]).await;
    assert_eq!(
        outcome,
        Outcome::Made {
            answers: vec![Value::Null],
            stopped: Some("no card has that id".to_owned())
        }
    );
    assert_eq!(made(&fake).len(), 2);
    assert_eq!(
        fake.heard.borrow().last().unwrap(),
        &(
            "note-ran".to_owned(),
            json!({"ticket": "change-1", "made": 1, "why": "no card has that id"})
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_tool_that_changed_since_the_list_was_made_stops_it() {
    let fake = Fake {
        changed_from: Some(1),
        ..going()
    };
    let outcome = ran(&fake, &["a", "b"]).await;
    assert_eq!(
        outcome,
        Outcome::Made {
            answers: vec![Value::Null],
            stopped: Some(CHANGED.to_owned())
        }
    );
    assert_eq!(made(&fake).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_call_takes_its_ask_back_and_a_late_yes_makes_nothing() {
    let fake = answering(vec![verdict("waiting", None), verdict("go", None)]);
    let (cancel, mut cancelled) = oneshot::channel();
    cancel.send(()).unwrap();
    let session = Session::marked(&fake);
    let asking = Asking {
        call: None,
        script: "",
        read: &[],
        engine: None,
    };
    let outcome = list(&["a"])
        .run(Some(&session), &&fake, &asking, &mut cancelled, || {})
        .await;
    assert_eq!(outcome, Outcome::Cancelled);
    assert_eq!(made(&fake), Vec::<String>::new());
    assert_eq!(log(&fake).last().unwrap(), "drop-send");
}

#[tokio::test(start_paused = true)]
async fn without_a_session_mozaic_started_nothing_is_asked_or_made() {
    let fake = going();
    let (_keep, mut cancelled) = oneshot::channel();
    let asking = Asking {
        call: None,
        script: "",
        read: &[],
        engine: None,
    };
    let unmarked = Session::unmarked(&fake);
    for session in [None, Some(&unmarked)] {
        let outcome = list(&["a"])
            .run(session, &&fake, &asking, &mut cancelled, || {})
            .await;
        assert_eq!(outcome, Outcome::Refused(NOWHERE_TO_ASK.to_owned()));
    }
    assert_eq!(log(&fake), Vec::<String>::new());
}

#[test]
fn only_what_changes_things_here_is_written_down() {
    let plain = Label::default();
    let sends = Label {
        sends: true,
        ..plain
    };
    assert_eq!(use_of(Level::Changes, plain), Use::Later);
    assert_eq!(use_of(Level::Safe, plain), Use::Now);
    for (level, label, why) in [
        (Level::Safe, sends, "sends something out"),
        (Level::Changes, sends, "sends something out"),
        (Level::SendsOut, plain, "sends something out"),
        (Level::Destroys, plain, "deletes or destroys something"),
        (Level::Unlabelled, plain, "doesn't say how risky it is"),
        (Level::Added, plain, "is from an extension you added"),
        (Level::Unknown, plain, "Mozaic can't tell what it does"),
    ] {
        let Use::No(said) = use_of(level, label) else {
            panic!("{level:?} is let through");
        };
        assert!(said.contains(why), "{level:?}: {said}");
    }
}

#[test]
fn a_change_takes_only_the_arguments_its_tool_names() {
    let pooled = tool("queue_move", Some("mozaic:queue"));
    let written = |tool: &OfferedTool, arguments: Value| {
        Change::written(tool, Label::default(), &arguments, Some("terminal:here"))
    };
    let refused = |arguments: Value| written(&pooled, arguments).err().unwrap();
    assert!(refused(json!({"Make 0 changes": 1})).contains("takes no argument"));
    assert!(refused(json!({"terminal": "terminal:b"})).contains("takes no argument"));
    assert!(refused(json!([1])).contains("arguments as an object"));
    assert!(refused(json!({"note": "mozaic:agent/answer-ask"})).contains("only for the person"));
    let here = tool("file_show", None);
    let own = written(&here, json!({"id": 2})).unwrap();
    assert_eq!(own.stream, "terminal:here");
    assert_eq!(own.parts, [json!({"label": "id", "value": "2"})]);
    let other = written(&here, json!({"terminal": "terminal:b"})).unwrap();
    assert_eq!(other.stream, "terminal:b");
    assert_eq!(
        other.parts,
        [json!({"label": "terminal", "value": "terminal:b"})]
    );
}

#[test]
fn a_list_too_long_to_show_is_refused() {
    let mut list = List::default();
    let long = "x".repeat(MOST / 2);
    let change = || {
        Change::written(
            &tool("queue_move", Some("q")),
            Label::default(),
            &json!({"note": long}),
            None,
        )
        .unwrap()
    };
    list.add(change()).unwrap();
    assert!(list.add(change()).unwrap_err().contains("too long"));
}

#[test]
fn the_report_says_what_was_made_what_failed_and_what_didnt_run() {
    let changes = list(&["a", "b", "c"]);
    assert_eq!(
        changes.report(&[json!({"id": "a"})], Some("no card has that id")),
        "Made 1 of 3 changes, then stopped. Nothing after the failure ran.\nMade: 1. queue_move: {\"id\":\"a\"}\nFailed: 2. queue_move: no card has that id\nNot run: 3. queue_move"
    );
    assert_eq!(
        list(&["a"]).report(&[Value::Null], None),
        "Made 1 of 1 changes.\nMade: 1. queue_move: Done."
    );
}
