use mozaic_ui::{Does, Entry, FieldInput, Sheet, SheetInput};

use crate::mozaic_ask_and_run::Scratch;

pub const ASKED: &str = "mozaic:agent/ask";
pub const RAN: &str = "mozaic:terminal/shell";
pub const KEPT_MS: u64 = 10 * 60 * 1000;
pub const LONGEST_MS: u64 = 60 * 60 * 1000;
pub const CHECK_MS: u64 = 30 * 1000;
pub const REPLACED: u64 = 0;

const TERMINAL: &str = mozaic_terminal::PACKAGE;
const FIELD: &str = "@";
const MINUTE_MS: u64 = 60 * 1000;

pub fn expired(at: u64, now: u64) -> bool {
    now.saturating_sub(at) >= KEPT_MS
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Wait,
    StillWorking,
    End,
}

pub fn after_checking(at: u64, since: u64, now: u64, working: bool) -> Next {
    let may_go_on = working && now.saturating_sub(since) < LONGEST_MS;
    if at == REPLACED {
        if may_go_on { Next::Wait } else { Next::End }
    } else if may_go_on {
        Next::StillWorking
    } else if expired(at, now) {
        Next::End
    } else {
        Next::Wait
    }
}

fn ago(at: u64, now: u64) -> String {
    match now.saturating_sub(at) / MINUTE_MS {
        0 => "just now".to_owned(),
        minutes => format!("{minutes} min ago"),
    }
}

pub fn latest(open: &[Scratch], now: u64) -> Option<&Scratch> {
    open.iter()
        .filter(|scratch| scratch.dismissed.is_some_and(|at| !expired(at.0, now)))
        .max_by_key(|scratch| scratch.dismissed.map(|at| at.0))
}

fn title(kind: &str) -> &'static str {
    if kind == ASKED { "Your agent" } else { "Shell" }
}

fn bringing_back(scratch: &Scratch) -> Does {
    let asked = scratch.kind == ASKED;
    Does::Sheet(Sheet {
        title: title(&scratch.kind).to_owned(),
        request: "bring-back".to_owned(),
        payload: serde_json::json!({ "panel": scratch.panel }).to_string(),
        panel: TERMINAL.to_owned(),
        keep: Some("keep-scratch".to_owned()),
        dismiss: Some("dismiss-scratch".to_owned()),
        input: asked.then(|| {
            SheetInput::Field(FieldInput {
                prefix: FIELD.to_owned(),
                text: String::new(),
            })
        }),
    })
}

pub fn just_dismissed(open: &[Scratch], now: u64) -> Vec<Entry> {
    latest(open, now)
        .map(|scratch| Entry {
            label: scratch.text.clone(),
            description: Some(format!(
                "{} · {}",
                title(&scratch.kind),
                ago(scratch.dismissed.map_or(now, |at| at.0), now)
            )),
            current: false,
            does: bringing_back(scratch),
            fold: None,
            shortcut: None,
        })
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;

    const NOW: u64 = 100 * MINUTE_MS;

    fn scratch(panel: &str, kind: &str, text: &str, dismissed: Option<u64>) -> Scratch {
        Scratch {
            panel: panel.to_owned(),
            kind: kind.to_owned(),
            cwd: "/tmp".to_owned(),
            used: true,
            text: text.to_owned(),
            dismissed: dismissed.map(U64),
        }
    }

    #[test]
    fn the_last_answer_dismissed_within_ten_minutes_is_the_one_row_that_brings_it_back() {
        let open = [
            scratch("terminal:1", RAN, "ls", Some(NOW - 5 * MINUTE_MS)),
            scratch("terminal:2", ASKED, "why?", Some(NOW - 2 * MINUTE_MS - 5)),
            scratch("terminal:3", ASKED, "still here", None),
        ];
        let entries = just_dismissed(&open, NOW);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].label, "why?");
        assert_eq!(
            entries[0].description.as_deref(),
            Some("Your agent · 2 min ago")
        );
        let Does::Sheet(sheet) = &entries[0].does else {
            panic!("bringing it back opens a sheet")
        };
        assert_eq!(
            (
                sheet.request.as_str(),
                sheet.payload.as_str(),
                sheet.keep.as_deref(),
                sheet.dismiss.as_deref()
            ),
            (
                "bring-back",
                r#"{"panel":"terminal:2"}"#,
                Some("keep-scratch"),
                Some("dismiss-scratch")
            )
        );
        assert!(
            matches!(&sheet.input, Some(SheetInput::Field(field)) if field.prefix == "@" && field.text.is_empty())
        );
    }

    #[test]
    fn an_answer_still_being_worked_on_starts_its_ten_minutes_once_its_done() {
        let dismissed = NOW;
        let an_hour = dismissed + LONGEST_MS;
        let after = |at, now, working| after_checking(at, dismissed, now, working);
        assert_eq!(
            after(dismissed, dismissed + KEPT_MS, true),
            Next::StillWorking
        );
        assert_eq!(after(dismissed, dismissed + MINUTE_MS, false), Next::Wait);
        assert_eq!(after(dismissed, dismissed + KEPT_MS, false), Next::End);
        let done = dismissed + 30 * MINUTE_MS;
        assert_eq!(after(done, done + KEPT_MS - 1, false), Next::Wait);
        assert_eq!(after(done, done + KEPT_MS, false), Next::End);
        assert_eq!(after(an_hour - 1, an_hour, true), Next::Wait);
        assert_eq!(after(an_hour - 1, an_hour - 1 + KEPT_MS, true), Next::End);
    }

    #[test]
    fn an_answer_replaced_by_a_later_one_is_let_finish_and_then_let_go() {
        let after = |now, working| after_checking(REPLACED, NOW, now, working);
        assert_eq!(after(NOW + MINUTE_MS, true), Next::Wait);
        assert_eq!(after(NOW + MINUTE_MS, false), Next::End);
        assert_eq!(after(NOW + LONGEST_MS, true), Next::End);
        assert!(
            just_dismissed(&[scratch("terminal:1", ASKED, "why?", Some(REPLACED))], NOW).is_empty()
        );
    }

    #[test]
    fn a_shell_comes_back_with_no_field_and_nothing_older_than_ten_minutes_is_offered() {
        let open = [scratch("terminal:1", RAN, "ls", Some(NOW - 30 * 1000))];
        let entries = just_dismissed(&open, NOW);
        assert_eq!(entries[0].description.as_deref(), Some("Shell · just now"));
        let Does::Sheet(sheet) = &entries[0].does else {
            panic!("bringing it back opens a sheet")
        };
        assert!(sheet.input.is_none());
        let old = [scratch("terminal:1", RAN, "ls", Some(NOW - KEPT_MS))];
        assert!(just_dismissed(&old, NOW).is_empty());
    }
}
