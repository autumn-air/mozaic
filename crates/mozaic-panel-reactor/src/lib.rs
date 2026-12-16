use mozaic_reactor::bindings::Guest;
use mozaic_reactor::{Answered, Message, Showing};
use mozaic_wit_json::{Event, WitResult};
use serde_json::{Value, json};

pub const RECORD: &str = "record-";
pub const SHOW: &str = "show";

#[derive(Debug, PartialEq)]
pub enum Step {
    Emit {
        stream: String,
        type_name: String,
        payload: String,
        caused_by: String,
    },
    Show {
        beside: Option<String>,
    },
}

pub fn plan(event: &str) -> Result<Step, String> {
    let event = Event::parse(event)?;
    let (package, name) = event
        .type_name
        .split_once('/')
        .ok_or_else(|| format!("`{}` names no request", event.type_name))?;
    if name == SHOW {
        let asked: Value =
            serde_json::from_str(event.payload.get()).map_err(|error| error.to_string())?;
        return Ok(Step::Show {
            beside: asked["beside"].as_str().map(str::to_owned),
        });
    }
    let fact = name
        .strip_prefix(RECORD)
        .ok_or_else(|| format!("a panel hears only `{RECORD}<fact>` and `{SHOW}`, not `{name}`"))?;
    Ok(Step::Emit {
        stream: event.stream,
        type_name: format!("{package}/{fact}"),
        payload: event.payload.get().to_owned(),
        caused_by: event.id,
    })
}

fn carried_out(step: Step) -> Result<(), String> {
    match step {
        Step::Emit {
            stream,
            type_name,
            payload,
            caused_by,
        } => mozaic_reactor::host::emit(&stream, &type_name, &payload, Some(&caused_by)),
        Step::Show { beside } => mozaic_reactor::show_panel(
            None,
            &json!({}),
            Showing {
                beside,
                ..Default::default()
            },
        ),
    }
}

fn done() -> Answered {
    let ok: WitResult<(), String> = WitResult::Ok { value: () };
    Answered::Now(serde_json::to_string(&ok).unwrap_or_default())
}

struct PanelReactor;

impl Guest for PanelReactor {
    fn handle(message: Message) -> Result<Option<Answered>, String> {
        match message {
            Message::Event(event) => {
                carried_out(plan(&event)?)?;
                Ok(Some(done()))
            }
            _ => Ok(None),
        }
    }
}

mozaic_reactor::bindings::export_world!(PanelReactor with_types_in mozaic_reactor::bindings);

#[cfg(test)]
mod tests {
    use super::*;

    fn request(type_name: &str, payload: Value) -> String {
        json!({
            "id": "01R",
            "seq": 4,
            "ts": 0,
            "stream": "p1",
            "source": "mozaic:window",
            "causedBy": null,
            "type": type_name,
            "version": "0.1.0",
            "payload": payload,
        })
        .to_string()
    }

    #[test]
    fn a_request_named_record_and_a_fact_records_that_fact_as_given_on_the_same_stream() {
        let step = plan(&request(
            "me:notes/record-note-added",
            json!({"text": "hi"}),
        ))
        .unwrap();
        assert_eq!(
            step,
            Step::Emit {
                stream: "p1".into(),
                type_name: "me:notes/note-added".into(),
                payload: r#"{"text":"hi"}"#.into(),
                caused_by: "01R".into(),
            }
        );
    }

    #[test]
    fn show_asks_for_the_panel_beside_a_terminal_and_anything_else_is_refused() {
        assert_eq!(
            plan(&request("me:notes/show", json!({"beside": "t1"}))).unwrap(),
            Step::Show {
                beside: Some("t1".into())
            }
        );
        assert_eq!(
            plan(&request("me:notes/show", json!({"beside": null}))).unwrap(),
            Step::Show { beside: None }
        );
        assert!(plan(&request("me:notes/other", json!({}))).is_err());
        assert!(plan("not json").is_err());
    }
}
