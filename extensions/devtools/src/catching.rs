use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::mozaic_devtools::{CatchUpResult, PullRequestState, YourExtension};

pub struct Check<'a> {
    pub on: bool,
    pub tip: &'a str,
    pub another_running: bool,
}

fn offered_for_review(yours: &YourExtension) -> bool {
    yours
        .pull_request
        .as_ref()
        .is_some_and(|seen| matches!(seen.state, PullRequestState::Open | PullRequestState::Draft))
}

fn has_newer(yours: &YourExtension) -> bool {
    yours.newer.as_ref().is_some_and(|files| !files.is_empty())
}

fn tried(yours: &YourExtension, tip: &str) -> bool {
    yours
        .catch_up
        .as_ref()
        .is_some_and(|state| state.running || state.tip == tip)
}

pub fn due(yours: &YourExtension, check: &Check<'_>) -> bool {
    check.on
        && !check.another_running
        && has_newer(yours)
        && !offered_for_review(yours)
        && !tried(yours, check.tip)
}

pub struct RepairCheck<'a> {
    pub on: bool,
    pub key: &'a str,
    pub another_running: bool,
    pub in_window: bool,
    pub built_before: bool,
}

pub fn failure_key(checkout_tip: &str, first_problem: &str) -> String {
    let mut hasher = DefaultHasher::new();
    checkout_tip.hash(&mut hasher);
    first_problem.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn broken(yours: &YourExtension) -> Option<&str> {
    let last = yours.last.as_ref().filter(|build| !build.succeeded)?;
    last.problems
        .first()
        .map(|problem| problem.message.as_str())
}

fn repair_tried(yours: &YourExtension, key: &str) -> bool {
    yours
        .repair
        .as_ref()
        .is_some_and(|state| state.running || state.tip == key)
}

fn proposal_waiting(yours: &YourExtension) -> bool {
    yours.catch_up.as_ref().is_some_and(|state| {
        state.outcome == Some(CatchUpResult::Proposed) && !state.kept && state.branch.is_some()
    })
}

pub fn first_problem(yours: &YourExtension) -> Option<&str> {
    broken(yours)
}

pub fn repair_due(yours: &YourExtension, check: &RepairCheck<'_>) -> bool {
    check.on
        && check.in_window
        && check.built_before
        && !check.another_running
        && broken(yours).is_some()
        && !repair_tried(yours, check.key)
        && !proposal_waiting(yours)
}

#[cfg(test)]
mod tests {
    use mozaic_common::ContentRef;
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_devtools::{
        CatchUpResult, CatchUpState, ChangedFile, FinishedBuild, Problem, PullRequest, Review,
    };

    fn file() -> ChangedFile {
        ChangedFile {
            path: "src/lib.rs".to_owned(),
            patch: ContentRef {
                hash: "aa".to_owned(),
                bytes: U64(10),
            },
            added: 1,
            removed: 0,
        }
    }

    fn copy() -> YourExtension {
        YourExtension {
            name: "git".to_owned(),
            folder: "/yours/git".to_owned(),
            building: false,
            last: None,
            tested: None,
            offered: None,
            pull_request: None,
            changes: Some(vec![file()]),
            newer: Some(vec![file()]),
            kept_since: None,
            suggested: None,
            made: None,
            reviewed: None,
            store_suggested: None,
            ready: None,
            listed: None,
            store_pull_request: None,
            unpushed: None,
            catch_up: None,
            repair: None,
        }
    }

    fn check(tip: &str) -> Check<'_> {
        Check {
            on: true,
            tip,
            another_running: false,
        }
    }

    fn pull_request(state: PullRequestState) -> PullRequest {
        PullRequest {
            url: "https://github.com/autumn-air/mozaic/pull/1".to_owned(),
            title: "Change git".to_owned(),
            state,
            review: Review::None,
        }
    }

    fn tried_for(tip: &str, running: bool) -> CatchUpState {
        CatchUpState {
            tip: tip.to_owned(),
            running,
            outcome: (!running).then_some(CatchUpResult::Proposed),
            summary: None,
            branch: None,
            kept: false,
        }
    }

    #[test]
    fn a_copy_with_a_newer_shipped_version_is_due_once() {
        assert!(due(&copy(), &check("abc")));
        let tried = YourExtension {
            catch_up: Some(tried_for("abc", false)),
            ..copy()
        };
        assert!(!due(&tried, &check("abc")));
        assert!(due(&tried, &check("def")));
    }

    #[test]
    fn a_copy_with_nothing_newer_is_not_due() {
        let none = YourExtension {
            newer: None,
            ..copy()
        };
        let empty = YourExtension {
            newer: Some(Vec::new()),
            ..copy()
        };
        assert!(!due(&none, &check("abc")));
        assert!(!due(&empty, &check("abc")));
    }

    #[test]
    fn the_setting_turns_it_off() {
        let off = Check {
            on: false,
            ..check("abc")
        };
        assert!(!due(&copy(), &off));
    }

    #[test]
    fn an_open_or_draft_pull_request_keeps_the_copy_as_it_is() {
        for state in [PullRequestState::Open, PullRequestState::Draft] {
            let offered = YourExtension {
                pull_request: Some(pull_request(state)),
                ..copy()
            };
            assert!(!due(&offered, &check("abc")));
        }
        let merged = YourExtension {
            pull_request: Some(pull_request(PullRequestState::Closed)),
            ..copy()
        };
        assert!(due(&merged, &check("abc")));
    }

    #[test]
    fn one_catch_up_runs_at_a_time() {
        let busy = Check {
            another_running: true,
            ..check("abc")
        };
        assert!(!due(&copy(), &busy));
        let running = YourExtension {
            catch_up: Some(tried_for("old", true)),
            ..copy()
        };
        assert!(!due(&running, &check("abc")));
    }

    fn broke(message: &str) -> YourExtension {
        YourExtension {
            last: Some(FinishedBuild {
                succeeded: false,
                problems: vec![Problem {
                    message: message.to_owned(),
                    at: None,
                }],
                ms: U64(5),
            }),
            ..copy()
        }
    }

    fn repair_check(key: &str) -> RepairCheck<'_> {
        RepairCheck {
            on: true,
            key,
            another_running: false,
            in_window: true,
            built_before: true,
        }
    }

    #[test]
    fn a_failed_build_after_an_update_is_due_for_a_repair_once_for_each_failure() {
        let failed = broke("no field `x` on type `Y`");
        assert!(repair_due(&failed, &repair_check("k1")));
        let tried = YourExtension {
            repair: Some(tried_for("k1", false)),
            ..failed.clone()
        };
        assert!(!repair_due(&tried, &repair_check("k1")));
        assert!(repair_due(&tried, &repair_check("k2")));
    }

    #[test]
    fn a_repair_waits_for_the_window_a_good_build_before_and_the_setting() {
        let failed = broke("no field `x` on type `Y`");
        let without = |change: fn(&mut RepairCheck<'static>)| {
            let mut check = repair_check("k1");
            change(&mut check);
            repair_due(&failed, &check)
        };
        assert!(!without(|check| check.on = false));
        assert!(!without(|check| check.in_window = false));
        assert!(!without(|check| check.built_before = false));
        assert!(!without(|check| check.another_running = true));
        assert!(!repair_due(&copy(), &repair_check("k1")));
        let no_problem = YourExtension {
            last: Some(FinishedBuild {
                succeeded: false,
                problems: Vec::new(),
                ms: U64(5),
            }),
            ..copy()
        };
        assert!(!repair_due(&no_problem, &repair_check("k1")));
    }

    #[test]
    fn a_repair_leaves_a_catch_up_proposal_that_is_still_waiting_alone() {
        let waiting = YourExtension {
            catch_up: Some(CatchUpState {
                branch: Some("catch-up/abc".to_owned()),
                ..tried_for("abc", false)
            }),
            ..broke("x")
        };
        assert!(!repair_due(&waiting, &repair_check("k1")));
        let kept = YourExtension {
            catch_up: Some(CatchUpState {
                kept: true,
                branch: None,
                ..tried_for("abc", false)
            }),
            ..broke("x")
        };
        assert!(repair_due(&kept, &repair_check("k1")));
    }

    #[test]
    fn the_failure_key_changes_with_the_checkout_and_with_the_first_problem() {
        let one = failure_key("abc", "expected `;`");
        assert_eq!(one, failure_key("abc", "expected `;`"));
        assert_ne!(one, failure_key("abd", "expected `;`"));
        assert_ne!(one, failure_key("abc", "expected `,`"));
    }
}
