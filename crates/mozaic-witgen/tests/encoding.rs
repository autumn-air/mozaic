mod common;

#[allow(dead_code)]
mod events {
    include!("generated/mozaic_terminal.rs");
}

use events::*;
use mozaic_wit_json::{Bytes, F32, F64, S64, U64, WitResult};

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
