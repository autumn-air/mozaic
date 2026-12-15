use mozaic_attention::{Action, Clear, Raise, Severity};
use serde_json::json;

use crate::catchingup::{Ended, tests_said};
use crate::mozaic_devtools::CatchUpResult;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const LAND: &str = "mozaic:devtools/catch-up-land";
const SHOW: &str = "mozaic:devtools/catch-up-show";
const KEEP: &str = "mozaic:devtools/catch-up-keep";
const MERGE: &str = "mozaic:devtools/merge";

pub fn key(name: &str) -> String {
    format!("catch-up:{name}")
}

pub fn repair_key(name: &str) -> String {
    format!("repair:{name}")
}

const FIX: &str = "mozaic:devtools/fix";

fn button(label: &str, request: &str, name: &str) -> Action {
    Action {
        label: label.to_owned(),
        strm: STREAM.to_owned(),
        request: request.to_owned(),
        payload: json!({ "name": name }).to_string(),
        emphasis: None,
    }
}

const DETAIL_LIMIT: usize = 200;

fn cut_at_a_word(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let head: String = text.chars().take(limit).collect();
    let whole = text
        .chars()
        .nth(limit)
        .is_none_or(|next| next.is_whitespace());
    let kept = if whole {
        head.as_str()
    } else {
        head.rsplit_once(char::is_whitespace)
            .map_or(head.as_str(), |(words, _)| words)
    };
    format!("{}…", kept.trim_end())
}

fn detail_of(summary: &str) -> Option<String> {
    let words = summary.split_whitespace().collect::<Vec<_>>().join(" ");
    let tests = [true, false]
        .map(tests_said)
        .into_iter()
        .find(|said| words.ends_with(said));
    let (said, tests) = match tests {
        Some(tests) => (
            words.trim_end_matches(tests).trim_end(),
            format!(" {tests}"),
        ),
        None => (words.as_str(), String::new()),
    };
    if said.is_empty() {
        return None;
    }
    let room = DETAIL_LIMIT.saturating_sub(tests.chars().count());
    Some(format!("{}{tests}", cut_at_a_word(said, room)))
}

fn sentence(text: &str) -> Option<String> {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.strip_prefix("error: ").unwrap_or(&words);
    let mut letters = words.chars();
    let first = letters.next()?;
    let said = format!("{}{}", first.to_uppercase(), letters.as_str());
    let said = cut_at_a_word(&said, DETAIL_LIMIT - 1);
    Some(if said.ends_with(['.', '…']) {
        said
    } else {
        format!("{said}.")
    })
}

fn why_it_waits(name: &str, refusal: &str) -> Option<String> {
    if refusal.contains("changes that aren't committed") {
        Some(format!("You have unsaved edits in {name}."))
    } else if refusal.contains("moved since the catch-up began") {
        Some("Your branch moved since the catch-up began.".to_owned())
    } else {
        sentence(refusal)
    }
}

fn signal(
    name: &str,
    severity: Severity,
    title: String,
    detail: Option<String>,
    actions: Vec<Action>,
) -> Raise {
    Raise {
        key: key(name),
        severity,
        title,
        detail,
        panel: None,
        workspace: None,
        actions,
    }
}

fn proposal(name: &str) -> Vec<Action> {
    vec![
        button("Use the fix", LAND, name),
        button("Show the changes", SHOW, name),
        button("Keep mine for now", KEEP, name),
    ]
}

pub fn raised(name: &str, ended: &Ended) -> Option<Raise> {
    match ended.outcome {
        CatchUpResult::Landed => Some(signal(
            name,
            Severity::Info,
            format!("Caught up with Mozaic's update to {name}: tests pass."),
            None,
            Vec::new(),
        )),
        CatchUpResult::Proposed if ended.conflicted => Some(signal(
            name,
            Severity::Warn,
            format!("Mozaic's update to {name} conflicts with your change"),
            detail_of(&ended.summary),
            proposal(name),
        )),
        CatchUpResult::Proposed => Some(signal(
            name,
            Severity::Info,
            format!("Mozaic's update to {name} merges cleanly and waits for you"),
            ended
                .held
                .as_deref()
                .and_then(|refusal| why_it_waits(name, refusal)),
            proposal(name),
        )),
        CatchUpResult::Failed => Some(signal(
            name,
            Severity::Warn,
            format!("Catching up with Mozaic's update to {name} didn't finish"),
            sentence(&ended.summary),
            vec![
                button("Fix it with your agent…", MERGE, name),
                button("Keep mine for now", KEEP, name),
            ],
        )),
        CatchUpResult::Skipped => None,
    }
}

pub fn repair_raised(name: &str, ended: &Ended) -> Option<Raise> {
    let title = format!("Mozaic's update broke {name}'s build");
    let detail = match ended.outcome {
        CatchUpResult::Proposed => detail_of(&ended.summary),
        _ => None,
    };
    let actions = match ended.outcome {
        CatchUpResult::Proposed => vec![
            button("Use the fix", LAND, name),
            button("Show the changes", SHOW, name),
        ],
        CatchUpResult::Landed => return None,
        _ => vec![button("Fix it with your agent…", FIX, name)],
    };
    Some(Raise {
        key: repair_key(name),
        severity: Severity::Warn,
        title,
        detail,
        panel: None,
        workspace: None,
        actions,
    })
}

pub async fn tell_repair(name: &str, ended: &Ended) {
    let Some(raise) = repair_raised(name, ended) else {
        return;
    };
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &raise).await {
        eprintln!("telling you about the repair of {name}: {reason}");
    }
}

pub async fn tell(name: &str, ended: &Ended) {
    let Some(raise) = raised(name, ended) else {
        return;
    };
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &raise).await {
        eprintln!("telling you about the catch-up of {name}: {reason}");
    }
}

pub async fn clear(name: &str) {
    for each in [key(name), repair_key(name)] {
        if let Err(reason) = mozaic_reactor::request(ATTENTION, &Clear { key: each }).await {
            eprintln!("clearing {name}'s catch-up from the Inbox: {reason}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended(outcome: CatchUpResult, conflicted: bool) -> Ended {
        Ended {
            outcome,
            summary: "Fixed 2 files. Tests pass.".to_owned(),
            branch: Some("catch-up/abc".to_owned()),
            conflicted,
            held: None,
        }
    }

    fn proposed_saying(summary: &str, conflicted: bool) -> Ended {
        Ended {
            summary: summary.to_owned(),
            ..ended(CatchUpResult::Proposed, conflicted)
        }
    }

    fn labels(raise: &Raise) -> Vec<&str> {
        raise
            .actions
            .iter()
            .map(|action| action.label.as_str())
            .collect()
    }

    #[test]
    fn a_catch_up_that_landed_is_a_quiet_note_with_nothing_to_press() {
        let raise = raised("git", &ended(CatchUpResult::Landed, false)).unwrap();
        assert_eq!(raise.key, "catch-up:git");
        assert!(matches!(raise.severity, Severity::Info));
        assert_eq!(
            raise.title,
            "Caught up with Mozaic's update to git: tests pass."
        );
        assert!(raise.actions.is_empty());
    }

    #[test]
    fn a_conflict_is_a_warning_with_the_three_buttons_each_for_that_extension() {
        let raise = raised("git", &ended(CatchUpResult::Proposed, true)).unwrap();
        assert!(matches!(raise.severity, Severity::Warn));
        assert_eq!(
            raise.title,
            "Mozaic's update to git conflicts with your change"
        );
        assert_eq!(
            labels(&raise),
            ["Use the fix", "Show the changes", "Keep mine for now"]
        );
        let requests: Vec<&str> = raise
            .actions
            .iter()
            .map(|action| action.request.as_str())
            .collect();
        assert_eq!(
            requests,
            [
                "mozaic:devtools/catch-up-land",
                "mozaic:devtools/catch-up-show",
                "mozaic:devtools/catch-up-keep"
            ]
        );
        assert!(raise.actions.iter().all(
            |action| action.strm == "mozaic:devtools" && action.payload == r#"{"name":"git"}"#
        ));
    }

    #[test]
    fn a_clean_merge_that_could_not_land_waits_with_the_same_buttons_and_no_warning() {
        let raise = raised("git", &ended(CatchUpResult::Proposed, false)).unwrap();
        assert!(matches!(raise.severity, Severity::Info));
        assert_eq!(
            raise.title,
            "Mozaic's update to git merges cleanly and waits for you"
        );
        assert_eq!(labels(&raise).len(), 3);
    }

    fn held_by(refusal: &str) -> Ended {
        Ended {
            held: Some(refusal.to_owned()),
            ..ended(CatchUpResult::Proposed, false)
        }
    }

    #[test]
    fn a_clean_merge_that_waits_says_why_as_its_detail() {
        let detail = |refusal: &str| raised("git", &held_by(refusal)).unwrap().detail;
        assert_eq!(
            detail("error: your folder has changes that aren't committed").as_deref(),
            Some("You have unsaved edits in git.")
        );
        assert_eq!(
            detail("error: your branch main moved since the catch-up began").as_deref(),
            Some("Your branch moved since the catch-up began.")
        );
        assert_eq!(
            detail("error: catch-up/abc doesn't hold your branch and Mozaic's update together yet")
                .as_deref(),
            Some("Catch-up/abc doesn't hold your branch and Mozaic's update together yet.")
        );
        assert_eq!(detail("  ").as_deref(), None);
    }

    #[test]
    fn a_try_that_failed_says_why_as_its_detail_and_offers_your_agent_or_keeping_yours() {
        let failed = Ended {
            summary: "Your agent took more than 15 minutes".to_owned(),
            ..ended(CatchUpResult::Failed, true)
        };
        let raise = raised("git", &failed).unwrap();
        assert!(matches!(raise.severity, Severity::Warn));
        assert_eq!(
            raise.title,
            "Catching up with Mozaic's update to git didn't finish"
        );
        assert_eq!(
            raise.detail.as_deref(),
            Some("Your agent took more than 15 minutes.")
        );
        assert_eq!(
            labels(&raise),
            ["Fix it with your agent…", "Keep mine for now"]
        );
        assert_eq!(raise.actions[0].request, "mozaic:devtools/merge");
    }

    #[test]
    fn a_copy_that_was_already_current_raises_nothing() {
        assert!(raised("git", &ended(CatchUpResult::Skipped, false)).is_none());
    }

    #[test]
    fn a_broken_build_after_an_update_is_a_warning_with_the_fix_and_what_it_changes() {
        let raise = repair_raised("queue", &ended(CatchUpResult::Proposed, false)).unwrap();
        assert_eq!(raise.key, "repair:queue");
        assert!(matches!(raise.severity, Severity::Warn));
        assert_eq!(raise.title, "Mozaic's update broke queue's build");
        assert_eq!(labels(&raise), ["Use the fix", "Show the changes"]);
        assert_eq!(raise.actions[0].request, "mozaic:devtools/catch-up-land");
        assert_eq!(raise.actions[0].payload, r#"{"name":"queue"}"#);
    }

    #[test]
    fn a_repair_left_alone_or_failed_offers_only_the_existing_fix_it_with_your_agent() {
        for outcome in [CatchUpResult::Skipped, CatchUpResult::Failed] {
            let raise = repair_raised("queue", &ended(outcome, false)).unwrap();
            assert_eq!(raise.title, "Mozaic's update broke queue's build");
            assert_eq!(labels(&raise), ["Fix it with your agent…"]);
            assert_eq!(raise.actions[0].request, "mozaic:devtools/fix");
        }
    }

    #[test]
    fn a_conflict_carries_the_agents_summary_and_how_the_tests_ended_as_its_detail() {
        let raise = raised("git", &ended(CatchUpResult::Proposed, true)).unwrap();
        assert_eq!(raise.detail.as_deref(), Some("Fixed 2 files. Tests pass."));
        let failing = proposed_saying("Kept your labels. Tests don't pass yet.", true);
        assert_eq!(
            raised("git", &failing).unwrap().detail.as_deref(),
            Some("Kept your labels. Tests don't pass yet.")
        );
    }

    #[test]
    fn a_repair_carries_the_agents_summary_as_its_detail() {
        let raise = repair_raised("queue", &ended(CatchUpResult::Proposed, false)).unwrap();
        assert_eq!(raise.detail.as_deref(), Some("Fixed 2 files. Tests pass."));
    }

    #[test]
    fn a_long_summary_is_cut_at_a_word_with_an_ellipsis_and_keeps_how_the_tests_ended() {
        let long = format!("{} Tests pass.", "keeps the labels ".repeat(40));
        let raise = raised("git", &proposed_saying(&long, true)).unwrap();
        let detail = raise.detail.unwrap();
        assert!(detail.chars().count() <= 200, "{}", detail.chars().count());
        assert!(detail.ends_with("labels… Tests pass."), "{detail}");
    }

    #[test]
    fn an_empty_summary_leaves_the_detail_out() {
        for summary in ["", "   ", "Tests pass."] {
            let ended = proposed_saying(summary, true);
            assert_eq!(raised("git", &ended).unwrap().detail, None);
            assert_eq!(repair_raised("queue", &ended).unwrap().detail, None);
        }
    }

    #[test]
    fn the_landed_note_a_failed_repair_and_a_wait_with_no_reason_have_no_detail() {
        let failed = Ended {
            summary: "Your agent took more than 15 minutes".to_owned(),
            ..ended(CatchUpResult::Failed, true)
        };
        assert_eq!(repair_raised("queue", &failed).unwrap().detail, None);
        let held = ended(CatchUpResult::Proposed, false);
        assert_eq!(raised("git", &held).unwrap().detail, None);
        let failed_quietly = Ended {
            summary: String::new(),
            ..ended(CatchUpResult::Failed, true)
        };
        assert_eq!(raised("git", &failed_quietly).unwrap().detail, None);
        assert_eq!(
            raised("git", &ended(CatchUpResult::Landed, false))
                .unwrap()
                .detail,
            None
        );
    }
}
