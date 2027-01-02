mod common;

#[allow(dead_code)]
mod blocks {
    include!("generated/mozaic_blocks.rs");
}

use blocks::{BlockExited, Upcasters, upcast, v0_1_0};
use common::generate_versions;
use mozaic_wit_json::{Fact, U64};

struct Guest;

impl Upcasters for Guest {
    fn block_exited_0_1_0(old: v0_1_0::BlockExited) -> BlockExited {
        BlockExited {
            block: old.block,
            exit_code: Some(old.exit_code),
            duration_ms: U64(0),
        }
    }
}

fn upcast_json(type_name: &str, version: &str, payload: &str) -> serde_json::Value {
    let upcast = upcast::<Guest>(type_name, version, payload.to_owned()).unwrap();
    serde_json::from_str(&upcast).unwrap()
}

const V1: &str = "package t:x@0.1.0; interface facts { record started { at: u64 } }";

fn refusal(current: &str, history: &[&str]) -> String {
    generate_versions(current, history)
        .err()
        .unwrap()
        .to_string()
}

#[test]
fn a_changed_event_is_upcast_by_the_guest() {
    assert_eq!(
        upcast_json(
            BlockExited::TYPE,
            "0.1.0",
            r#"{"block": "b-1", "exitCode": 2}"#
        ),
        serde_json::json!({"block": "b-1", "exitCode": 2, "durationMs": "0"})
    );
}

#[test]
fn an_unchanged_event_passes_through() {
    let started = r#"{"command": "ls", "block": "b-1"}"#;
    assert_eq!(
        upcast_json("mozaic:blocks/block-started", "0.1.0", started),
        serde_json::from_str::<serde_json::Value>(started).unwrap()
    );
    let exited = r#"{"block": "b-1", "exitCode": null, "durationMs": "5"}"#;
    assert_eq!(
        upcast_json(BlockExited::TYPE, "0.2.0", exited),
        serde_json::from_str::<serde_json::Value>(exited).unwrap()
    );
}

#[test]
fn an_unknown_version_is_an_error() {
    let error = upcast::<Guest>(BlockExited::TYPE, "0.9.0", "{}".into()).unwrap_err();
    assert_eq!(error.to_string(), "unknown version 0.9.0");
}

#[test]
fn an_upcaster_targets_the_next_version_until_the_shape_settles() {
    let v2 = "package t:x@0.2.0; interface facts { record started { at: u64, by: string } }";
    let v3 =
        "package t:x@0.3.0; interface facts { record started { at: u64, by: string, pid: u32 } }";
    let file = generate_versions(v3, &[V1, v2]).unwrap();
    assert!(
        file.rust
            .contains("fn started_0_1_0(old: v0_1_0::Started) -> v0_2_0::Started;")
    );
    assert!(
        file.rust
            .contains("fn started_0_2_0(old: v0_2_0::Started) -> Started;")
    );

    let v3_same = "package t:x@0.3.0; interface facts { record started { by: string, at: u64 } }";
    let file = generate_versions(v3_same, &[V1, v2]).unwrap();
    assert!(
        file.rust
            .contains("fn started_0_1_0(old: v0_1_0::Started) -> Started;")
    );
    assert!(!file.rust.contains("pub mod v0_2_0"));
    assert!(
        file.rust
            .contains(r#"pub const VERSIONS: &[&str] = &["0.1.0", "0.2.0", "0.3.0"];"#)
    );
}

#[test]
fn a_published_version_that_still_matches_needs_no_upcasters() {
    let file = generate_versions(V1, &[V1]).unwrap();
    assert!(file.rust.contains("pub trait Upcasters {}"));
    assert!(
        file.rust
            .contains(r#"pub const VERSIONS: &[&str] = &["0.1.0"];"#)
    );
}

#[test]
fn editing_a_published_version_is_refused() {
    let edited = "package t:x@0.1.0; interface facts { record started { at: u64, by: string } }";
    assert_eq!(
        refusal(edited, &[V1]),
        "`t:x@0.1.0` is already in history/, and `t:x/started` changed since. Bump the package version"
    );
}

#[test]
fn removing_an_event_is_refused() {
    let v2 = "package t:x@0.2.0; interface facts { record finished { at: u64 } }";
    assert_eq!(
        refusal(v2, &[V1]),
        "`t:x/started` was removed in 0.2.0, and removing an event isn't supported yet"
    );
}

#[test]
fn turning_a_fact_into_a_request_is_refused() {
    let v2 = "package t:x@0.2.0; interface requests { started: func(at: u64) -> result; }";
    assert_eq!(
        refusal(v2, &[V1]),
        "`t:x/started` changed between a fact and a request in 0.2.0"
    );
}

#[test]
fn changing_a_reply_is_refused() {
    let v1 = "package t:x@0.1.0; interface requests { run: func() -> result<u32>; }";
    let v2 = "package t:x@0.2.0; interface requests { run: func() -> result<string>; }";
    assert!(
        refusal(v2, &[v1]).starts_with("the reply to `t:x/run` changed in 0.2.0"),
        "{}",
        refusal(v2, &[v1])
    );
}

#[test]
fn a_reply_that_only_gained_optional_fields_is_allowed() {
    let wit = |version: &str, more: &str| {
        format!(
            "package t:x@{version}; interface types {{ record answer {{ text: string{more} }} }} interface requests {{ use types.{{answer}}; run: func() -> result<list<answer>, string>; }}"
        )
    };
    let v1 = wit("0.1.0", "");
    let grown = generate_versions(&wit("0.1.1", ", at: option<u64>"), &[&v1]).unwrap();
    assert!(grown.rust.contains("pub trait Upcasters {}"));
    for reply in [
        wit("0.2.0", ", at: u64"),
        wit("0.2.0", ", at: option<u64>").replace("text: string, ", ""),
    ] {
        assert!(
            refusal(&reply, &[&v1]).starts_with("the reply to `t:x/run` changed in 0.2.0"),
            "{}",
            refusal(&reply, &[&v1])
        );
    }
    let shrunk = refusal(&wit("0.2.0", ""), &[&wit("0.1.0", ", at: option<u64>")]);
    assert!(
        shrunk.starts_with("the reply to `t:x/run` changed in 0.2.0"),
        "{shrunk}"
    );
}

#[test]
fn history_newer_than_the_current_version_is_refused() {
    let v2 = "package t:x@0.2.0; interface facts { record started { at: u64 } }";
    assert_eq!(
        refusal(V1, &[v2]),
        "history/ holds `t:x@0.2.0`, which is newer than the current 0.1.0"
    );
}

#[test]
fn history_of_another_package_is_refused() {
    let other = "package t:y@0.1.0; interface facts { record started { at: u64 } }";
    assert_eq!(
        refusal(V1, &[other]),
        "history/ holds `t:y@0.1.0`, which isn't a version of `t:x`"
    );
}

#[test]
fn a_version_recorded_twice_is_refused() {
    assert_eq!(refusal(V1, &[V1, V1]), "history/ holds `t:x@0.1.0` twice");
}

const COUNTED_V1: &str = "package t:x@0.1.0;
    interface facts { record started { at: u64 } }
    interface folds { use facts.{started}; }
    interface queries { count: func() -> u32; }";

#[test]
fn a_changed_query_needs_no_upcaster() {
    let v2 = "package t:x@0.2.0;
        interface facts { record started { at: u64 } }
        interface folds { use facts.{started}; }
        interface queries { count: func(since: u64) -> u64; }";
    assert!(generate_versions(v2, &[COUNTED_V1]).is_ok());
}

#[test]
fn a_removed_query_needs_no_upcaster() {
    let v2 = "package t:x@0.2.0;
        interface facts { record started { at: u64 } }
        interface folds { use facts.{started}; }";
    assert!(generate_versions(v2, &[COUNTED_V1]).is_ok());
}

#[test]
fn an_unchanged_query_passes() {
    let v2 = "package t:x@0.2.0;
        interface facts { record started { at: u64, by: string } }
        interface folds { use facts.{started}; }
        interface queries { count: func() -> u32; }";
    assert!(generate_versions(v2, &[COUNTED_V1]).is_ok());
}

#[test]
fn each_upcaster_comes_with_a_stub_that_keeps_the_fields_both_versions_share() {
    let dir = tempfile::tempdir().unwrap();
    let wit = dir.path().join("x.wit");
    std::fs::create_dir_all(dir.path().join("history")).unwrap();
    std::fs::write(dir.path().join("history/x@0.1.0.wit"), V1).unwrap();
    std::fs::write(
        &wit,
        "package t:x@0.2.0; interface facts { record started { at: u64, by: string } } interface requests { stop: func(at: u64) -> result; }",
    )
    .unwrap();
    let upcasters = mozaic_witgen::upcasters(&wit, &[]).unwrap();
    let stubs: Vec<(&str, &str, &str)> = upcasters
        .iter()
        .map(|upcaster| {
            (
                upcaster.type_name.as_str(),
                upcaster.from.as_str(),
                upcaster.method.as_str(),
            )
        })
        .collect();
    assert_eq!(stubs, [("t:x/started", "0.1.0", "started_0_1_0")]);
    assert_eq!(
        upcasters[0].stub,
        "    fn started_0_1_0(old: v0_1_0::Started) -> Started {\n        Started {\n            at: old.at,\n        }\n    }\n"
    );
    std::fs::write(&wit, V1).unwrap();
    assert!(mozaic_witgen::upcasters(&wit, &[]).unwrap().is_empty());
}

#[test]
fn a_stub_leaves_each_added_optional_field_unset() {
    let dir = tempfile::tempdir().unwrap();
    let wit = dir.path().join("x.wit");
    std::fs::create_dir_all(dir.path().join("history")).unwrap();
    std::fs::write(
        dir.path().join("history/x@0.1.0.wit"),
        "package t:x@0.1.0; interface facts { record started { at: u64, by: option<string> } } interface requests { stop: func(at: u64) -> result; }",
    )
    .unwrap();
    std::fs::write(
        &wit,
        "package t:x@0.1.1; interface types { type maybe = option<u32>; } interface facts { use types.{maybe}; record started { %type: option<string>, at: u64, by: option<string>, pid: maybe, size: u8 } } interface requests { stop: func(at: u64, why: option<string>) -> result; }",
    )
    .unwrap();
    let stubs: Vec<String> = mozaic_witgen::upcasters(&wit, &[])
        .unwrap()
        .into_iter()
        .map(|upcaster| upcaster.stub)
        .collect();
    assert_eq!(
        stubs,
        [
            "    fn started_0_1_0(old: v0_1_0::Started) -> Started {\n        Started {\n            r#type: None,\n            at: old.at,\n            by: old.by,\n            pid: None,\n        }\n    }\n",
            "    fn stop_0_1_0(old: v0_1_0::Stop) -> Stop {\n        Stop {\n            at: old.at,\n            why: None,\n        }\n    }\n",
        ]
    );
}

#[test]
fn a_published_version_with_a_live_record_still_matches_itself() {
    let with_live = "package t:x@0.1.0; interface facts { record started { at: u64 } } interface live { record ticked { at: u64 } }";
    assert!(generate_versions(with_live, &[with_live]).is_ok());
}
