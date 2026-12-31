use std::collections::HashSet;
use std::path::Path;

use crate::checks::DAY_MS;
use crate::modelcheck::repeats;
use crate::mozaic_tune::{
    Available, Change, FixKind, Known, Proposal, ProposalKind, Reading, Task, UsageKind, UsageRow,
    UsageStatus, UsageVerdict, UsageWord,
};
use crate::usage::{CHECKED_ROWS, RawUsage, is_script, kind_name};
use crate::words::{cap, element_name, has_secret, neutralize};

pub const EVERY_MS: u64 = 7 * DAY_MS;
pub const MOST_SUGGESTED: usize = 5;
const REASON_LIMIT: usize = 400;
const QUOTE_LIMIT: usize = 200;
const NOTES_LISTED: usize = 200;
const MEMORY_INDEX: &str = "MEMORY.md";
const OWN_UNIT: &str = "tune";

pub fn due(now: u64, checked: Option<u64>) -> bool {
    checked.is_none_or(|at| now.saturating_sub(at) >= EVERY_MS)
}

fn is_own(row: &UsageRow) -> bool {
    row.unit.as_deref() == Some(OWN_UNIT)
        || (row.kind == UsageKind::Extension && row.name == OWN_UNIT)
}

pub fn candidates(reading: &Reading) -> Vec<&UsageRow> {
    reading
        .usage
        .iter()
        .filter(|row| matches!(row.status, UsageStatus::Unused | UsageStatus::Rarely))
        .filter(|row| row.since.is_some() && row.kept.is_none() && !is_own(row))
        .filter(|row| !is_script(row) || row.status == UsageStatus::Unused)
        .take(CHECKED_ROWS)
        .collect()
}

fn row_kind(row: &UsageRow) -> &'static str {
    if is_script(row) {
        "saved script"
    } else {
        kind_name(row.kind)
    }
}

fn status_name(status: UsageStatus) -> &'static str {
    match status {
        UsageStatus::Used => "used",
        UsageStatus::Rarely => "rarely used",
        UsageStatus::New => "new",
        UsageStatus::Unused => "unused",
    }
}

fn ago(now: u64, then: u64) -> String {
    match now.saturating_sub(then) / DAY_MS {
        0 => "today".to_owned(),
        1 => "1 day ago".to_owned(),
        days => format!("{days} days ago"),
    }
}

pub fn row_line(row: &UsageRow, now: u64) -> String {
    let last = row.last.as_ref().map_or("never used".to_owned(), |last| {
        format!("last used {}", ago(now, last.0))
    });
    let offered = row.since.as_ref().map_or(String::new(), |since| {
        format!(" | offered since {}", ago(now, since.0))
    });
    format!(
        "{} | {} | {} | {} | {} | used on {} of 30 days | {} by you, {} by Claude | {last}{offered}",
        row.id,
        row_kind(row),
        neutralize(&row.name),
        row.unit
            .as_deref()
            .filter(|_| !is_script(row))
            .map_or("no extension".to_owned(), neutralize),
        status_name(row.status),
        row.days,
        row.you,
        row.claude
    )
}

pub fn section(reading: &Reading, now: u64) -> String {
    let rows: Vec<String> = candidates(reading)
        .into_iter()
        .map(|row| row_line(row, now))
        .collect();
    format!(
        "<usage>\nThings offered that were unused or rarely used in the last 30 days (id | kind | name | extension | status | days used | uses | last used | offered):\n{}\n</usage>",
        rows.join("\n")
    )
}

fn vetted(raw: &RawUsage, row: &UsageRow, line: &str) -> Result<UsageVerdict, String> {
    let reason = cap(raw.reason.trim(), REASON_LIMIT);
    let drop = match raw.verdict.as_str() {
        "keep" => false,
        "drop" => true,
        other => return Err(format!("row {}: “{other}” is not keep or drop", raw.row)),
    };
    if has_secret(&raw.reason) || has_secret(&raw.quote) {
        return Err(format!(
            "row {}: the verdict looked like it held a secret",
            raw.row
        ));
    }
    let quote = cap(raw.quote.trim(), QUOTE_LIMIT);
    if quote.chars().count() < 3 || !line.to_lowercase().contains(&quote.to_lowercase()) {
        return Err(format!("row {}: its quote isn't in the row", raw.row));
    }
    if drop && reason.is_empty() {
        return Err(format!("row {}: a drop needs a reason", raw.row));
    }
    Ok(UsageVerdict {
        row: row.id.clone(),
        verdict: if drop {
            UsageWord::Drop
        } else {
            UsageWord::Keep
        },
        reason,
    })
}

pub fn checked(raws: &[RawUsage], reading: &Reading, now: u64) -> (Vec<UsageVerdict>, Vec<String>) {
    let mut dropped = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut verdicts = Vec::new();
    for row in candidates(reading) {
        let line = row_line(row, now);
        let verdict = raws
            .iter()
            .filter(|raw| raw.row == row.id)
            .find_map(|raw| match vetted(raw, row, &line) {
                Ok(verdict) => Some(verdict),
                Err(reason) => {
                    dropped.push(reason);
                    None
                }
            })
            .unwrap_or_else(|| UsageVerdict {
                row: row.id.clone(),
                verdict: UsageWord::NotReviewed,
                reason: String::new(),
            });
        seen.insert(row.id.as_str());
        verdicts.push(verdict);
    }
    for raw in raws {
        if !seen.contains(raw.row.as_str()) {
            dropped.push(format!(
                "a verdict for row {}, which isn't unused or rarely used",
                cap(&raw.row, 40)
            ));
        }
    }
    (verdicts, dropped)
}

pub fn kind_word(kind: UsageKind) -> &'static str {
    match kind {
        UsageKind::Extension => "extension",
        UsageKind::Tool => "tool",
        UsageKind::Skill => "skill",
        UsageKind::Panel => "panel",
        UsageKind::Command => "command",
        UsageKind::Memory => "memory note",
    }
}

pub fn drop_title(row: &UsageRow) -> String {
    let why = if row.status == UsageStatus::Unused {
        "unused for 30 days"
    } else {
        "rarely used"
    };
    let word = if is_script(row) {
        "saved script"
    } else {
        kind_word(row.kind)
    };
    format!("Drop the {} {word}, {why}", row.name)
}

fn task_prompt(title: &str, row: &UsageRow, reason: &str, now: u64) -> String {
    if is_script(row) {
        return format!(
            "Tune-ups' weekly usage check suggests: {title}.\nWhy: {reason}\nWhat it read: {}\nYou can't remove a saved script, so tell me to: it's Remove… on its page in Extensions. Change nothing.",
            row_line(row, now)
        );
    }
    format!(
        "Tune-ups' weekly usage check suggests: {title}.\nWhy: {reason}\nWhat it read: {}\nRemove it where it is installed or set up, such as the extension's folder or your copy of it, the skill's folder, the setting that adds it, or the memory note and its line in MEMORY.md, whichever applies, and tell me what you removed. Tune-ups deletes nothing itself. Change nothing else.",
        row_line(row, now)
    )
}

pub fn suggestions(
    verdicts: &[UsageVerdict],
    reading: &Reading,
    review: u32,
    known: &[Known],
    now: u64,
) -> Vec<Proposal> {
    let mut proposals: Vec<Proposal> = Vec::new();
    for row in candidates(reading) {
        let Some(verdict) = verdicts
            .iter()
            .find(|verdict| verdict.row == row.id && verdict.verdict == UsageWord::Drop)
        else {
            continue;
        };
        let title = drop_title(row);
        if proposals.len() == MOST_SUGGESTED || repeats(&title, known) {
            continue;
        }
        proposals.push(Proposal {
            id: format!("r{review}-u{}", proposals.len() + 1),
            review,
            title: title.clone(),
            why: cap(verdict.reason.trim(), REASON_LIMIT),
            kind: ProposalKind::Task,
            scope: "Your agent".to_owned(),
            quotes: Vec::new(),
            days: row.days,
            change: Change::Task(Task {
                fix: FixKind::Setting,
                prompt: task_prompt(&title, row, &verdict.reason, now),
            }),
            target_hash: String::new(),
            size: None,
            budget: None,
            evidence: None,
            observations: None,
            row: None,
            usage: Some(row.clone()),
            research: None,
            idea: None,
            tidy: None,
            revises: None,
            impact: None,
        });
    }
    proposals
}

pub fn memory_listing(folder: &Path) -> Vec<Available> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(".md") && name != MEMORY_INDEX)
        .filter_map(|name| element_name(&name))
        .collect();
    names.sort();
    names.truncate(NOTES_LISTED);
    names
        .into_iter()
        .map(|name| Available { name, unit: None })
        .collect()
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::usage::row_id;

    const NOW: u64 = 100 * DAY_MS;

    fn row(name: &str, kind: UsageKind, status: UsageStatus, unit: Option<&str>) -> UsageRow {
        UsageRow {
            id: row_id(kind, unit, name),
            kind,
            name: name.to_owned(),
            unit: unit.map(str::to_owned),
            status,
            days: if status == UsageStatus::Rarely { 1 } else { 0 },
            you: 0,
            claude: u32::from(status == UsageStatus::Rarely),
            last: (status == UsageStatus::Rarely).then_some(U64(NOW - 3 * DAY_MS)),
            since: Some(U64(NOW - 60 * DAY_MS)),
            kept: None,
        }
    }

    fn reading(rows: Vec<UsageRow>) -> Reading {
        Reading {
            moments: Vec::new(),
            known: Vec::new(),
            counters: Vec::new(),
            troubles: Vec::new(),
            observations: Vec::new(),
            models: Vec::new(),
            recent_runs: Vec::new(),
            model_verdicts: Vec::new(),
            models_checked: None,
            usage: rows,
            usage_verdicts: Vec::new(),
            usage_checked: None,
            rules: Vec::new(),
            setup: Vec::new(),
            ideas_checked: None,
            findings: Vec::new(),
            research_checked: None,
            judging: Vec::new(),
            rule_lines: Vec::new(),
            tracking_since: None,
            tracking_last: None,
            tidied: None,
            next_review: 1,
        }
    }

    fn raw(row: &UsageRow, verdict: &str, quote: &str) -> RawUsage {
        RawUsage {
            row: row.id.clone(),
            verdict: verdict.to_owned(),
            reason: "Nothing has used it in a month.".to_owned(),
            quote: quote.to_owned(),
        }
    }

    fn skill(name: &str) -> UsageRow {
        row(name, UsageKind::Skill, UsageStatus::Unused, None)
    }

    #[test]
    fn a_usage_check_is_due_when_none_was_made_or_a_week_has_passed() {
        assert!(due(NOW, None));
        assert!(!due(NOW, Some(NOW - 6 * DAY_MS)));
        assert!(due(NOW, Some(NOW - 7 * DAY_MS)));
    }

    #[test]
    fn only_unused_and_rarely_used_things_that_were_offered_and_are_not_kept_or_tune_ups_own_are_checked()
     {
        let mut kept = skill("kept-skill");
        kept.kept = Some("for releases".to_owned());
        let mut unseen = skill("never-offered");
        unseen.since = None;
        let rows = vec![
            skill("old-skill"),
            row("rare", UsageKind::Tool, UsageStatus::Rarely, Some("git")),
            row("daily", UsageKind::Tool, UsageStatus::Used, Some("git")),
            row("fresh", UsageKind::Skill, UsageStatus::New, None),
            kept,
            unseen,
            row("tune", UsageKind::Extension, UsageStatus::Unused, None),
            row(
                "tune_review_now",
                UsageKind::Tool,
                UsageStatus::Unused,
                Some("tune"),
            ),
        ];
        let reading = reading(rows);
        let names: Vec<&str> = candidates(&reading)
            .iter()
            .map(|row| row.name.as_str())
            .collect();
        assert_eq!(names, ["old-skill", "rare"]);
    }

    #[test]
    fn a_row_says_names_and_counts_and_never_more() {
        let rare = row("rare", UsageKind::Tool, UsageStatus::Rarely, Some("git"));
        let line = row_line(&rare, NOW);
        assert!(line.contains("| tool | rare | git | rarely used | used on 1 of 30 days | 0 by you, 1 by Claude | last used 3 days ago | offered since 60 days ago"));
        assert!(row_line(&skill("a"), NOW).contains("never used"));
        let section = section(&reading(vec![skill("a")]), NOW);
        assert!(section.starts_with("<usage>") && section.ends_with("</usage>"));
    }

    #[test]
    fn a_verdict_is_checked_against_its_row_and_a_row_with_no_good_one_is_not_reviewed() {
        let a = skill("alpha");
        let b = skill("beta");
        let c = skill("gamma");
        let d = skill("delta");
        let used = row("daily", UsageKind::Tool, UsageStatus::Used, Some("git"));
        let reading = reading(vec![
            a.clone(),
            b.clone(),
            c.clone(),
            d.clone(),
            used.clone(),
        ]);
        let line_a = row_line(&a, NOW);
        assert!(line_a.contains("never used"));
        let mut secret = raw(&c, "drop", "never used");
        secret.reason = "token=abc123 is leaked here".to_owned();
        let mut reasonless = raw(&d, "drop", "never used");
        reasonless.reason = String::new();
        let raws = vec![
            raw(&a, "drop", "never used"),
            raw(&b, "drop", "a quote that is nowhere"),
            secret,
            reasonless,
            raw(&used, "drop", "daily"),
            RawUsage {
                row: "unope".to_owned(),
                ..raw(&a, "keep", "never")
            },
        ];
        let (verdicts, dropped) = checked(&raws, &reading, NOW);
        assert_eq!(verdicts.len(), 4);
        assert_eq!(verdicts[0].verdict, UsageWord::Drop);
        assert!(!verdicts[0].reason.is_empty());
        assert_eq!(verdicts[1].verdict, UsageWord::NotReviewed);
        assert_eq!(verdicts[2].verdict, UsageWord::NotReviewed);
        assert_eq!(verdicts[3].verdict, UsageWord::NotReviewed);
        assert!(
            dropped
                .iter()
                .any(|reason| reason.contains("quote isn't in the row"))
        );
        assert!(dropped.iter().any(|reason| reason.contains("secret")));
        assert!(
            dropped
                .iter()
                .any(|reason| reason.contains("needs a reason"))
        );
        assert_eq!(
            dropped
                .iter()
                .filter(|reason| reason.contains("isn't unused or rarely used"))
                .count(),
            2
        );
    }

    #[test]
    fn a_keep_needs_no_reason_and_an_unknown_word_is_refused() {
        let a = skill("alpha");
        let reading = reading(vec![a.clone()]);
        let mut keep = raw(&a, "keep", "never used");
        keep.reason = String::new();
        assert_eq!(
            checked(&[keep], &reading, NOW).0[0].verdict,
            UsageWord::Keep
        );
        let (verdicts, dropped) = checked(&[raw(&a, "change", "never used")], &reading, NOW);
        assert_eq!(verdicts[0].verdict, UsageWord::NotReviewed);
        assert!(dropped[0].contains("not keep or drop"));
    }

    fn known(title: &str, state: crate::mozaic_tune::TuneUpState) -> Known {
        Known {
            id: "r0-u1".to_owned(),
            title: title.to_owned(),
            text: String::new(),
            state,
        }
    }

    #[test]
    fn a_drop_becomes_a_task_for_your_agent_citing_its_row_and_a_keep_or_unreviewed_row_does_not() {
        let a = skill("alpha");
        let b = skill("beta");
        let c = skill("gamma");
        let reading = reading(vec![a.clone(), b.clone(), c.clone()]);
        let verdicts = vec![
            UsageVerdict {
                row: a.id.clone(),
                verdict: UsageWord::Drop,
                reason: "Nothing used it.".to_owned(),
            },
            UsageVerdict {
                row: b.id.clone(),
                verdict: UsageWord::Keep,
                reason: String::new(),
            },
            UsageVerdict {
                row: c.id.clone(),
                verdict: UsageWord::NotReviewed,
                reason: String::new(),
            },
        ];
        let made = suggestions(&verdicts, &reading, 4, &[], NOW);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].id, "r4-u1");
        assert_eq!(made[0].title, "Drop the alpha skill, unused for 30 days");
        assert_eq!(made[0].usage.as_ref().map(|row| row.id.clone()), Some(a.id));
        assert!(made[0].quotes.is_empty() && made[0].row.is_none());
        let Change::Task(task) = &made[0].change else {
            panic!("a task")
        };
        assert!(task.prompt.contains("Tune-ups deletes nothing itself"));
        assert!(task.prompt.contains("alpha"));
    }

    #[test]
    fn at_most_five_are_suggested_and_one_already_open_denied_watched_or_applied_is_skipped() {
        let rows: Vec<UsageRow> = (0..9).map(|n| skill(&format!("s{n}"))).collect();
        let verdicts: Vec<UsageVerdict> = rows
            .iter()
            .map(|row| UsageVerdict {
                row: row.id.clone(),
                verdict: UsageWord::Drop,
                reason: "Unused.".to_owned(),
            })
            .collect();
        let reading = reading(rows);
        assert_eq!(
            suggestions(&verdicts, &reading, 1, &[], NOW).len(),
            MOST_SUGGESTED
        );
        let denied = known(
            "Drop the s0 skill, unused for 30 days",
            crate::mozaic_tune::TuneUpState::Denied { value: None },
        );
        let watching = known(
            "Drop the s1 skill, unused for 30 days",
            crate::mozaic_tune::TuneUpState::Watching,
        );
        let undone = known(
            "Drop the s2 skill, unused for 30 days",
            crate::mozaic_tune::TuneUpState::Undone,
        );
        let made = suggestions(&verdicts, &reading, 1, &[denied, watching, undone], NOW);
        let titles: Vec<&str> = made.iter().map(|made| made.title.as_str()).collect();
        assert!(
            !titles
                .iter()
                .any(|title| title.contains("s0 ") || title.contains("s1 "))
        );
        assert!(titles.iter().any(|title| title.contains("s2 ")));
        assert_eq!(made[0].id, "r1-u1");
    }

    #[test]
    fn a_rarely_used_thing_is_titled_by_that_and_not_by_a_count_that_changes_each_week() {
        let rare = row("rare", UsageKind::Tool, UsageStatus::Rarely, Some("git"));
        assert_eq!(drop_title(&rare), "Drop the rare tool, rarely used");
        assert_eq!(
            drop_title(&row("n", UsageKind::Memory, UsageStatus::Unused, None)),
            "Drop the n memory note, unused for 30 days"
        );
    }

    #[test]
    fn a_memory_folder_is_listed_by_note_file_name_only_without_the_index() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a-note.md", "MEMORY.md", "b note.md", "c.txt"] {
            std::fs::write(dir.path().join(name), "secret words").unwrap();
        }
        std::fs::create_dir(dir.path().join("sub.md")).unwrap();
        let listed = memory_listing(dir.path());
        let names: Vec<&str> = listed.iter().map(|each| each.name.as_str()).collect();
        assert_eq!(names, ["a-note.md"]);
        assert!(memory_listing(&dir.path().join("nope")).is_empty());
    }
}
