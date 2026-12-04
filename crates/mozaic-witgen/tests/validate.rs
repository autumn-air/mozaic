mod common;

use mozaic_witgen::{Invalid, Validator};
use serde_json::Value;
use wit_parser::{Resolve, Type};

fn validator(name: &str) -> Validator {
    common::type_validator("tests/fixtures/terminal.wit", name)
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn fixture_json_is_valid() {
    let text = std::fs::read_to_string(common::path("tests/fixtures/fixture.json")).unwrap();
    assert_eq!(validator("fixture").validate(&json(&text)), Ok(()));
}

#[test]
fn every_invalid_event_is_rejected_with_its_path() {
    let event = validator("event");
    let reasons: String = common::invalid_cases()
        .iter()
        .map(|c| {
            let verdict = match serde_json::from_str::<Value>(c.event.get()) {
                Ok(value) => match event.validate(&value) {
                    Ok(()) => "accepted".to_owned(),
                    Err(invalid) => invalid.to_string(),
                },
                Err(error) => format!("unparsable: {error}"),
            };
            format!("{}: {verdict}\n", c.case)
        })
        .collect();
    assert!(!reasons.contains(": accepted\n"), "{reasons}");
    common::golden("tests/fixtures/invalid-reasons.txt", &reasons);
}

#[test]
fn a_result_arm_without_a_payload_must_be_null() {
    let reply =
        json(r#"{"outcome": {"_tag": "ok", "value": "b"}, "ack": {"_tag": "ok", "value": 1}}"#);
    assert_eq!(
        validator("run-reply").validate(&reply),
        Err(Invalid {
            path: ".ack.value".into(),
            reason: "expected null, found a number".into(),
        })
    );
}

#[test]
fn a_list_item_is_named_by_its_index() {
    let chunk = json(r#"{"_tag": "output", "block": "b", "stream": "stdout", "lines": ["a", 2]}"#);
    let invalid = validator("event").validate(&chunk).unwrap_err();
    assert_eq!(invalid.path, ".lines[1]");
}

#[test]
fn types_without_a_json_encoding_are_refused_up_front() {
    let mut resolve = Resolve::default();
    resolve
        .push_str(
            "nested.wit",
            "package t:nested; interface i { record r { a: option<option<u8>> } }",
        )
        .unwrap();
    let (id, _) = resolve
        .types
        .iter()
        .find(|(_, def)| def.name.as_deref() == Some("r"))
        .unwrap();
    let error = Validator::new(&resolve, Type::Id(id)).err().unwrap();
    assert!(error.to_string().contains("option<option<T>>"), "{error}");
}
