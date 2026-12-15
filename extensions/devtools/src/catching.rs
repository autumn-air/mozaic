use crate::mozaic_devtools::{PullRequestState, YourExtension};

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

#[cfg(test)]
mod tests {
    use mozaic_common::ContentRef;
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_devtools::{CatchUpResult, CatchUpState, ChangedFile, PullRequest, Review};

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
}
