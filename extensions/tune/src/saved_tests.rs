use mozaic_fold::testing::Folded;
use serde_json::{Value, json};

use crate::folds::Tuning;
use crate::mozaic_tune::{Change, Fold, Proposal, Reading, UsageStatus, UsageVerdict, UsageWord};
use crate::{scriptfix, usagecheck};

fn folded() -> Folded<Tuning> {
    mozaic_fold::folded!(Tuning, crate::mozaic_tune)
}

fn rows(folded: &Folded<Tuning>) -> Vec<Value> {
    serde_json::to_value(folded.state.digest()).unwrap()["usage"]
        .as_array()
        .unwrap()
        .clone()
}

fn named<'a>(rows: &'a [Value], name: &str) -> Vec<&'a Value> {
    rows.iter().filter(|row| row["name"] == name).collect()
}

fn troubles(folded: &Folded<Tuning>) -> Vec<Value> {
    serde_json::to_value(folded.state.digest()).unwrap()["troubles"]
        .as_array()
        .unwrap()
        .clone()
}

fn noted(folded: &mut Folded<Tuning>, names: &[&str]) {
    folded.fold("scripts-noted", json!({ "names": names }));
}

fn counted(folded: &mut Folded<Tuning>, name: &str, unit: &str) {
    folded.fold(
        "usage-counted",
        json!({"by": [{"kind": "tool", "name": name, "unit": unit, "you": 0, "claude": 1}]}),
    );
}

fn offered(folded: &mut Folded<Tuning>, name: &str, unit: &str) {
    folded.fold(
        "availability-noted",
        json!({"kind": "tool", "names": [{"name": name, "unit": unit}]}),
    );
}

fn troubled(folded: &mut Folded<Tuning>, tool: &str, extension: &str, kind: &str) {
    for _ in 0..3 {
        folded.fold(
            "tool-trouble",
            json!({"tool": tool, "extension": extension, "kind": kind, "cause": null}),
        );
    }
}

const SCRIPT: &str = "cards_with_no_size";

#[test]
fn a_saved_script_never_used_is_a_row_of_its_own_kind() {
    let mut folded = folded();
    noted(&mut folded, &[SCRIPT]);
    let rows = rows(&folded);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], SCRIPT);
    assert_eq!(rows[0]["unit"], "Saved scripts");
    assert_eq!(rows[0]["status"], "new");
}

#[test]
fn uses_recorded_as_an_extension_of_its_first_word_move_to_the_script_before_and_after_it_is_noted()
{
    let mut folded = folded();
    counted(&mut folded, SCRIPT, "cards");
    assert_eq!(named(&rows(&folded), "cards").len(), 1);
    noted(&mut folded, &[SCRIPT]);
    counted(&mut folded, SCRIPT, "cards");
    let rows = rows(&folded);
    assert!(named(&rows, "cards").is_empty());
    let script = named(&rows, SCRIPT);
    assert_eq!(script.len(), 1);
    assert_eq!(script[0]["unit"], "Saved scripts");
    assert_eq!(
        (&script[0]["days"], &script[0]["claude"]),
        (&json!(1), &json!(2))
    );
}

#[test]
fn a_script_since_removed_has_no_row_and_is_still_never_an_extension() {
    let mut folded = folded();
    noted(&mut folded, &[SCRIPT]);
    counted(&mut folded, SCRIPT, "cards");
    troubled(&mut folded, SCRIPT, "cards", "failed");
    noted(&mut folded, &[]);
    counted(&mut folded, SCRIPT, "cards");
    assert!(rows(&folded).is_empty());
    assert!(troubles(&folded).is_empty());
}

#[test]
fn a_script_named_after_a_real_extension_does_not_count_as_that_extensions_use() {
    let mut folded = folded();
    folded.fold(
        "availability-noted",
        json!({"kind": "extension", "names": [{"name": "git", "unit": null}]}),
    );
    counted(&mut folded, "git_stale", "git");
    noted(&mut folded, &["git_stale"]);
    let rows = rows(&folded);
    assert_eq!(named(&rows, "git")[0]["days"], 0);
    assert_eq!(named(&rows, "git_stale")[0]["days"], 1);
}

#[test]
fn an_extensions_tool_or_another_servers_of_the_same_name_keeps_its_own_uses() {
    let mut folded = folded();
    offered(&mut folded, "git_log", "git");
    counted(&mut folded, "create_issue", "github");
    noted(&mut folded, &["git_log", "create_issue"]);
    counted(&mut folded, "git_log", "git");
    troubled(&mut folded, "git_log", "git", "failed");
    troubled(&mut folded, "create_issue", "github", "failed");
    let rows = rows(&folded);
    let log = named(&rows, "git_log");
    assert_eq!(log.len(), 1);
    assert_eq!(
        (&log[0]["unit"], &log[0]["days"]),
        (&json!("git"), &json!(1))
    );
    let issues = named(&rows, "create_issue");
    assert!(
        issues
            .iter()
            .any(|row| row["unit"] == "github" && row["days"] == 1)
    );
    assert!(
        troubles(&folded)
            .iter()
            .all(|each| each["extension"] != "Saved scripts")
    );
}

#[test]
fn a_failing_script_is_counted_as_a_saved_script_and_not_as_an_extensions_tool() {
    let mut folded = folded();
    troubled(&mut folded, SCRIPT, "cards", "failed");
    noted(&mut folded, &[SCRIPT]);
    troubled(&mut folded, SCRIPT, "cards", "declined");
    let troubles = troubles(&folded);
    assert_eq!(troubles.len(), 1);
    assert_eq!(troubles[0]["extension"], "Saved scripts");
    assert_eq!(
        (&troubles[0]["failed"], &troubles[0]["declined"]),
        (&json!(3), &json!(3))
    );
}

#[test]
fn saved_scripts_keep_their_rows_when_more_things_sit_unused_than_the_page_shows() {
    let mut folded = folded();
    let skills: Vec<Value> = (0..200)
        .map(|n| json!({"name": format!("s{n}"), "unit": null}))
        .collect();
    folded.fold(
        "availability-noted",
        json!({"kind": "skill", "names": skills}),
    );
    noted(&mut folded, &[SCRIPT]);
    let rows = rows(&folded);
    assert_eq!(rows.len(), crate::usage::SHOWN_ROWS);
    assert_eq!(named(&rows, SCRIPT).len(), 1);
}

#[test]
fn a_kept_script_leaves_the_list_and_an_open_card_leaves_with_its_script() {
    let mut folded = folded();
    noted(&mut folded, &[SCRIPT, "other_one"]);
    let id = named(&rows(&folded), SCRIPT)[0]["id"].clone();
    folded.fold("usage-kept", json!({"row": id, "reason": "for releases"}));
    assert!(named(&rows(&folded), SCRIPT).is_empty());
    let content = json!({"hash": "h", "bytes": "1"});
    let fix = |id: &str, script: &str| {
        json!({"id": id, "review": 1, "title": id, "why": "w", "kind": "task", "scope": "Your agent",
            "quotes": [], "days": 1, "change": {"_tag": "task", "fix": "setting", "prompt": "p"},
            "targetHash": "", "size": null, "budget": null,
            "usage": {"id": "u00000000", "kind": "tool", "name": script, "unit": "Saved scripts",
                "status": "used", "days": 1, "you": 0, "claude": 1, "last": null, "since": null, "kept": null}})
    };
    folded.fold(
        "review-finished",
        json!({"review": 1, "read": 1, "proposals": [fix("r1-s1", SCRIPT), fix("r1-s2", "other_one")],
            "note": "", "dropped": [], "prompt": content, "answer": content}),
    );
    assert_eq!(folded.state.open(), 2);
    noted(&mut folded, &["other_one"]);
    assert_eq!(folded.state.open(), 1);
}

fn reading(folded: &Folded<Tuning>) -> Reading {
    folded.state.digest()
}

fn drawn(folded: &Folded<Tuning>) -> Value {
    serde_json::to_value(folded.state.app()).unwrap()
}

fn labelled(value: &Value, label: &str) -> Option<Value> {
    match value {
        Value::Object(map) if map.get("label") == Some(&json!(label)) => Some(value.clone()),
        Value::Object(map) => map.values().find_map(|each| labelled(each, label)),
        Value::Array(list) => list.iter().find_map(|each| labelled(each, label)),
        _ => None,
    }
}

fn held(folded: &mut Folded<Tuning>, proposals: Vec<Proposal>) {
    let content = json!({"hash": "h", "bytes": "1"});
    folded.fold(
        "review-finished",
        json!({"review": 1, "read": 1, "proposals": proposals, "note": "", "dropped": [],
            "prompt": content, "answer": content}),
    );
}

#[test]
fn a_usage_check_reads_an_unused_script_and_never_a_used_or_new_one() {
    let mut folded = folded();
    noted(&mut folded, &[SCRIPT, "used_once"]);
    counted(&mut folded, "used_once", "used");
    assert!(usagecheck::candidates(&reading(&folded)).is_empty());
    let mut old = reading(&folded);
    for row in &mut old.usage {
        if row.name == SCRIPT {
            row.status = UsageStatus::Unused;
        } else {
            row.status = UsageStatus::Rarely;
        }
    }
    let candidates = usagecheck::candidates(&old);
    assert_eq!(candidates.len(), 1);
    let line = usagecheck::row_line(candidates[0], 0);
    assert!(line.contains("| saved script | cards_with_no_size | no extension | unused |"));
    assert_eq!(
        usagecheck::drop_title(candidates[0]),
        "Drop the cards_with_no_size saved script, unused for 30 days"
    );
}

#[test]
fn a_scripts_rows_sit_in_their_own_group_and_say_when_it_was_saved() {
    let mut folded = folded();
    noted(&mut folded, &[SCRIPT]);
    let page = drawn(&folded);
    assert!(page.to_string().contains(r#""title":"Saved scripts""#));
    assert_eq!(labelled(&page, SCRIPT).unwrap()["detail"], "Saved today");
}

#[test]
fn an_unused_scripts_card_opens_its_page_and_a_failing_ones_asks_your_agent() {
    let mut folded = folded();
    noted(&mut folded, &[SCRIPT, "stale_prs"]);
    troubled(&mut folded, "stale_prs", "stale", "failed");
    let mut old = reading(&folded);
    old.usage.retain(|row| row.name == SCRIPT);
    old.usage[0].status = UsageStatus::Unused;
    let verdicts = [UsageVerdict {
        row: old.usage[0].id.clone(),
        verdict: UsageWord::Drop,
        reason: "Nothing used it.".to_owned(),
    }];
    let mut proposals = usagecheck::suggestions(&verdicts, &old, 1, &[], 0);
    let Change::Task(task) = &proposals[0].change else {
        panic!("a task")
    };
    assert!(task.prompt.contains("You can't remove a saved script"));
    proposals.extend(scriptfix::suggestions(&reading(&folded).troubles, 1, &[]));
    held(&mut folded, proposals);
    let open = labelled(&drawn(&folded), "Open it in Extensions").unwrap();
    assert_eq!(open["request"], "mozaic:window/show-extension");
    assert_eq!(open["payload"], r#"{"pkg":":script:cards_with_no_size"}"#);
    let page = drawn(&folded).to_string();
    assert!(page.contains("Ask your agent to fix it"));
    assert!(page.contains("Not working · 1 day"));
    assert!(!page.contains("Ask your agent to remove it"));
    noted(&mut folded, &[]);
    assert_eq!(folded.state.open(), 0);
}
