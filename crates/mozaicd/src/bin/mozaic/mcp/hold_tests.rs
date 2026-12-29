use std::cell::RefCell;
use std::collections::VecDeque;

use super::*;

#[derive(Default)]
struct Fake {
    verdicts: RefCell<VecDeque<Result<Value, String>>>,
    unreachable: Option<&'static str>,
    reads: Value,
    heard: RefCell<Vec<(String, Value)>>,
}

impl Agent for &Fake {
    async fn asked(&self, typ: &str, payload: Value) -> Result<Value, String> {
        self.heard.borrow_mut().push((typ.to_owned(), payload));
        if let Some(error) = self.unreachable {
            return Err(error.to_owned());
        }
        match typ {
            "ask-to-send" => Ok(json!("send-1")),
            "session-reads" => Ok(self.reads.clone()),
            "send-verdict" => self
                .verdicts
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| verdict("waiting", None)),
            _ => Ok(Value::Null),
        }
    }
}

#[expect(clippy::unnecessary_wraps)]
fn verdict(state: &str, said: Option<&str>) -> Result<Value, String> {
    Ok(json!({"state": state, "said": said}))
}

fn answering(verdicts: Vec<Result<Value, String>>) -> Fake {
    Fake {
        verdicts: RefCell::new(verdicts.into()),
        ..Fake::default()
    }
}

fn session(agent: &Fake, marked: bool) -> Session<&Fake> {
    Session { agent, marked }
}

fn heard(fake: &Fake) -> Vec<String> {
    fake.heard
        .borrow()
        .iter()
        .map(|(typ, _)| typ.clone())
        .collect()
}

async fn held(agent: &Fake, marked: bool) -> Result<(), String> {
    let (_keep, mut cancelled) = oneshot::channel();
    let session = session(agent, marked);
    let arguments = json!({"command": "curl example.com", "terminal": null});
    match session
        .ticket(
            Some("toolu_1"),
            "Types into a terminal",
            "Terminal run",
            &arguments,
        )
        .await?
    {
        Some(ticket) => session.allowed(ticket, &mut cancelled, || {}).await,
        None => Ok(()),
    }
}

#[tokio::test(start_paused = true)]
async fn a_call_waits_until_it_is_allowed_and_says_exactly_what_would_be_sent() {
    let fake = answering(vec![verdict("waiting", None), verdict("go", None)]);
    assert_eq!(held(&fake, true).await, Ok(()));
    assert_eq!(
        heard(&fake),
        ["ask-to-send", "send-verdict", "send-verdict"]
    );
    assert_eq!(
        fake.heard.borrow()[0].1,
        json!({"call": "toolu_1", "says": "Types into a terminal", "parts": [
            {"label": "Tool", "value": "Terminal run"},
            {"label": "command", "value": "curl example.com"},
        ]})
    );
}

#[tokio::test(start_paused = true)]
async fn a_refusal_or_a_ticket_agent_lost_sends_nothing() {
    let fake = answering(vec![verdict("refused", Some("You said not to send it"))]);
    assert_eq!(
        held(&fake, true).await,
        Err("Mozaic didn't send this: You said not to send it".to_owned())
    );
    let fake = answering(vec![Err(
        "Mozaic isn't holding that call any more".to_owned()
    )]);
    assert!(held(&fake, true).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_call_takes_its_ask_back_and_a_late_yes_sends_nothing() {
    let fake = answering(vec![verdict("waiting", None), verdict("go", None)]);
    let (cancel, mut cancelled) = oneshot::channel();
    cancel.send(()).unwrap();
    let held = session(&fake, true)
        .allowed(json!({"ticket": "send-1"}), &mut cancelled, || {})
        .await;
    assert_eq!(held, Err(CANCELLED.to_owned()));
    assert_eq!(heard(&fake), ["send-verdict", "drop-send"]);
}

#[tokio::test(start_paused = true)]
async fn a_long_wait_says_it_is_still_waiting() {
    let mut verdicts: Vec<_> = (0..40).map(|_| verdict("waiting", None)).collect();
    verdicts.push(verdict("go", None));
    let fake = answering(verdicts);
    let (_keep, mut cancelled) = oneshot::channel();
    let mut said = 0;
    session(&fake, true)
        .allowed(json!({"ticket": "send-1"}), &mut cancelled, || said += 1)
        .await
        .unwrap();
    assert_eq!(said, 2);
}

#[tokio::test(start_paused = true)]
async fn an_agent_that_cant_be_reached_refuses_an_agents_session_and_no_other() {
    for error in ["mozaicd isn't running", NO_SESSION] {
        let fake = Fake {
            unreachable: Some(error),
            ..Fake::default()
        };
        assert!(held(&fake, true).await.is_err(), "{error}");
    }
    let fake = Fake {
        unreachable: Some(NO_SESSION),
        ..Fake::default()
    };
    assert_eq!(held(&fake, false).await, Ok(()));
    let fake = Fake {
        unreachable: Some("mozaicd isn't running"),
        ..Fake::default()
    };
    assert!(held(&fake, false).await.is_err());
}

#[tokio::test]
async fn a_read_that_cant_be_recorded_isnt_given() {
    let note = [Note {
        what: "terminal command-output".to_owned(),
        label: Label::ALL,
    }];
    let fake = Fake {
        unreachable: Some("the log is full"),
        ..Fake::default()
    };
    let said = session(&fake, true).note(&note).await.unwrap_err();
    assert!(said.starts_with("Mozaic couldn't keep a record"), "{said}");
    let quiet = [Note {
        what: "queue next".to_owned(),
        label: Label::default(),
    }];
    assert_eq!(session(&fake, true).note(&quiet).await, Ok(()));
}

#[tokio::test]
async fn what_the_session_and_a_script_read_add_up() {
    let fake = Fake {
        reads: json!({"untrusted": {"what": "a page", "at": 1}, "private": null}),
        ..Fake::default()
    };
    let session = session(&fake, true);
    assert!(!session.may_hold_both(&[]).await);
    let private = Note {
        what: "settings".to_owned(),
        label: Label {
            private: true,
            ..Label::default()
        },
    };
    assert!(session.may_hold_both(&[private]).await);
}

#[test]
fn a_tool_cant_be_given_the_request_that_answers_an_ask() {
    for arguments in [
        json!({"actions": [{"request": "mozaic:agent/answer-ask"}]}),
        json!({"sketch": "{\"request\": \"mozaic:agent/answer-ask\"}"}),
    ] {
        assert!(answers_asks(&arguments), "{arguments}");
    }
    assert!(!answers_asks(
        &json!({"said": "why does answer-ask exist?"})
    ));
}
