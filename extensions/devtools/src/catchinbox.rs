use mozaic_attention::{Action, Clear, Raise, Severity};
use serde_json::json;

use crate::catchingup::Ended;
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

fn button(label: &str, request: &str, name: &str) -> Action {
    Action {
        label: label.to_owned(),
        strm: STREAM.to_owned(),
        request: request.to_owned(),
        payload: json!({ "name": name }).to_string(),
    }
}

fn signal(name: &str, severity: Severity, title: String, actions: Vec<Action>) -> Raise {
    Raise {
        key: key(name),
        severity,
        title,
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
            Vec::new(),
        )),
        CatchUpResult::Proposed if ended.conflicted => Some(signal(
            name,
            Severity::Warn,
            format!("Mozaic's update to {name} conflicts with your change"),
            proposal(name),
        )),
        CatchUpResult::Proposed => Some(signal(
            name,
            Severity::Info,
            format!("Mozaic's update to {name} merges cleanly and waits for you"),
            proposal(name),
        )),
        CatchUpResult::Failed => Some(signal(
            name,
            Severity::Warn,
            format!(
                "Catching up with Mozaic's update to {name} didn't finish: {}",
                ended.summary
            ),
            vec![
                button("Fix it with your agent…", MERGE, name),
                button("Keep mine for now", KEEP, name),
            ],
        )),
        CatchUpResult::Skipped => None,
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
    let clear = Clear { key: key(name) };
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &clear).await {
        eprintln!("clearing the catch-up of {name} from the Inbox: {reason}");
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

    #[test]
    fn a_try_that_failed_says_why_and_offers_your_agent_or_keeping_yours() {
        let failed = Ended {
            summary: "Your agent took more than 15 minutes".to_owned(),
            ..ended(CatchUpResult::Failed, true)
        };
        let raise = raised("git", &failed).unwrap();
        assert!(matches!(raise.severity, Severity::Warn));
        assert_eq!(
            raise.title,
            "Catching up with Mozaic's update to git didn't finish: Your agent took more than 15 minutes"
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
}
