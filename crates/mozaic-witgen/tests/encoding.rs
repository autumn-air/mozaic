mod common;

#[allow(dead_code)]
mod events {
    include!("generated/mozaic_terminal.rs");
}

#[allow(dead_code)]
mod options {
    include!("generated/mozaic_options.rs");
}

use events::*;
use mozaic_wit_json::{Bytes, F32, F64, S64, U64, WitResult};
use options::{Marks, Nested, Picked, Row, Rows};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn fixture() -> Fixture {
    let session = "s-1".to_owned();
    Fixture {
        events: vec![
            Event::BlockStarted(BlockStarted {
                session: session.clone(),
                block: "b-1".into(),
                command: "echo \"hi\" | tr a-z A-Z; printf 'tab\\t'".into(),
                cwd: "/Users/me/My Repo".into(),
                started_at_ms: U64(u64::MAX),
            }),
            Event::BlockExited(BlockExited {
                session: session.clone(),
                block: "b-1".into(),
                exit_code: Some(-2_147_483_648),
                duration_ms: U64(9_007_199_254_740_993),
                flags: BlockFlags {
                    collapsed: true,
                    pinned: false,
                    has_error: true,
                },
            }),
            Event::BlockExited(BlockExited {
                session: session.clone(),
                block: "b-2".into(),
                exit_code: None,
                duration_ms: U64(0),
                flags: BlockFlags::default(),
            }),
            Event::Output(OutputChunk {
                block: "b-1".into(),
                stream: StreamKind::Stderr,
                lines: vec!["".into(), "🙂 naïve ✓".into(), "\u{0}\u{1b}[31m".into()],
            }),
            Event::Output(OutputChunk {
                block: "b-1".into(),
                stream: StreamKind::Stdout,
                lines: vec![],
            }),
            Event::CwdChanged(CwdChanged {
                session: session.clone(),
                path: "/tmp".into(),
                source: CwdSource::Prompt,
                cursor: Some(Cursor {
                    line: S64(i64::MIN),
                    column: u32::MAX,
                }),
            }),
            Event::CwdChanged(CwdChanged {
                session: session.clone(),
                path: "/".into(),
                source: CwdSource::Process { value: 4242 },
                cursor: None,
            }),
            Event::CwdChanged(CwdChanged {
                session: session.clone(),
                path: "~".into(),
                source: CwdSource::Manual {
                    value: "typed".into(),
                },
                cursor: None,
            }),
            Event::Sample(Sample {
                data: Bytes(vec![0, 1, 127, 128, 255]),
                byte: u8::MAX,
                ratio: F64(0.1 + 0.2),
                scale: F32(0.1),
                small: -128,
                medium: 65535,
                first: '🙂',
                span: (u32::MAX, i16::MIN),
                enabled: true,
            }),
            Event::Cleared,
            Event::Renamed {
                value: "build #2".into(),
            },
        ],
        replies: vec![
            RunReply {
                outcome: WitResult::Ok {
                    value: "b-9".into(),
                },
                ack: WitResult::Ok { value: () },
            },
            RunReply {
                outcome: WitResult::Err {
                    value: RunError::SessionNotFound {
                        value: "s-404".into(),
                    },
                },
                ack: WitResult::Err {
                    value: "nope".into(),
                },
            },
            RunReply {
                outcome: WitResult::Err {
                    value: RunError::SessionBusy,
                },
                ack: WitResult::Ok { value: () },
            },
        ],
    }
}

#[test]
fn fixture_json_is_what_rust_writes() {
    let json = serde_json::to_string_pretty(&fixture()).unwrap() + "\n";
    common::golden("tests/fixtures/fixture.json", &json);
}

#[test]
fn fixture_json_decodes_to_the_fixture() {
    let text = std::fs::read_to_string(common::path("tests/fixtures/fixture.json")).unwrap();
    assert_eq!(serde_json::from_str::<Fixture>(&text).unwrap(), fixture());
}

#[test]
fn rust_rejects_invalid_events_except_where_serde_is_lax() {
    let cases = common::invalid_cases();
    let accepted: Vec<&str> = cases
        .iter()
        .filter(|c| serde_json::from_str::<Event>(c.event.get()).is_ok())
        .map(|c| c.case.as_str())
        .collect();
    let lax: Vec<&str> = cases
        .iter()
        .filter(|c| c.serde_accepts)
        .map(|c| c.case.as_str())
        .collect();
    assert_eq!(accepted, lax);
}

fn read<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| error.to_string())
}

fn unset_row() -> Row {
    Row {
        label: "x".into(),
        note: None,
        aliased: None,
        marks: Marks { bold: true },
    }
}

#[test]
fn records_variants_and_flags_read_a_key_they_do_not_know() {
    let row = json!({"label": "x", "marks": {"bold": true, "faint": true}, "extra": 1});
    assert_eq!(read(row.clone()), Ok(unset_row()));

    let mut picked = row;
    picked["_tag"] = json!("row");
    assert_eq!(read(picked), Ok(Picked::Row(unset_row())));
    assert_eq!(
        read(json!({"_tag": "note", "value": "n", "extra": 1})),
        Ok(Picked::Note {
            value: Some("n".into())
        })
    );
}

#[test]
fn the_arguments_of_a_query_refuse_a_key_they_do_not_know() {
    let error = read::<Rows>(json!({"after": 1, "nte": "n"})).unwrap_err();
    assert!(error.starts_with("unknown field `nte`"), "{error}");
}

#[test]
fn an_unset_option_is_left_out_of_a_record_and_of_a_querys_arguments() {
    assert_eq!(
        serde_json::to_value(unset_row()).unwrap(),
        json!({"label": "x", "marks": {"bold": true}})
    );
    let rows = |after, note| serde_json::to_value(Rows { after, note }).unwrap();
    assert_eq!(rows(None, None), json!({}));
    assert_eq!(
        rows(Some(3), Some("n".into())),
        json!({"after": 3, "note": "n"})
    );
}

#[test]
fn an_option_in_a_list_a_tuple_or_a_variants_value_is_still_written_as_null() {
    let nested = Nested {
        notes: vec![None, Some("n".into())],
        pair: (None, 2),
        picked: Picked::Note { value: None },
    };
    let written = json!({
        "notes": [null, "n"],
        "pair": [null, 2],
        "picked": {"_tag": "note", "value": null},
    });
    assert_eq!(serde_json::to_value(&nested).unwrap(), written);
    assert_eq!(read(written), Ok(nested));
}

#[test]
fn a_non_finite_float_refuses_to_encode() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(serde_json::to_string(&F64(value)).is_err(), "{value}");
        assert!(
            serde_json::to_string(&F32(value as f32)).is_err(),
            "{value}"
        );
    }
    assert_eq!(serde_json::to_string(&F64(0.5)).unwrap(), "0.5");
}
