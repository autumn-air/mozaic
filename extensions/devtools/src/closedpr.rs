use mozaic_attention::{Action, Clear, Emphasis, Raise, Severity};
use serde_json::json;

use crate::mozaic_devtools::{PullRequest, PullRequestState};

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const KEEP: &str = "mozaic:devtools/keep-copy";
const RESET: &str = "mozaic:devtools/reset";
pub const PR: &str = "PR";

pub fn key(name: &str) -> String {
    format!("pr-closed:{name}")
}

pub fn due(before: Option<&PullRequest>, seen: &PullRequest) -> bool {
    seen.state == PullRequestState::Closed
        && before.is_none_or(|before| before.state != PullRequestState::Closed)
}

fn button(label: &str, request: &str, name: &str, emphasis: Option<Emphasis>) -> Action {
    Action {
        label: label.to_owned(),
        strm: STREAM.to_owned(),
        request: request.to_owned(),
        payload: json!({ "name": name }).to_string(),
        emphasis,
    }
}

pub fn signal(name: &str) -> Raise {
    Raise {
        key: key(name),
        severity: Severity::Info,
        title: format!("Your {name} {PR} was closed"),
        detail: Some("Mozaic won't take it. Your copy still runs.".to_owned()),
        panel: None,
        workspace: None,
        actions: vec![
            button("Keep your copy", KEEP, name, Some(Emphasis::Primary)),
            button(
                &format!("Go back to the built-in {name}"),
                RESET,
                name,
                None,
            ),
        ],
    }
}

pub async fn ask(name: &str) {
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &signal(name)).await {
        eprintln!("telling you {name}'s pull request was closed: {reason}");
    }
}

pub async fn clear(name: &str) {
    let clear = Clear { key: key(name) };
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &clear).await {
        eprintln!("clearing the closed pull request line of {name}: {reason}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mozaic_devtools::Review;

    fn seen(state: PullRequestState) -> PullRequest {
        PullRequest {
            url: "https://github.com/autumn-air/mozaic/pull/7".to_owned(),
            title: "Show the stash count".to_owned(),
            state,
            review: Review::None,
        }
    }

    #[test]
    fn a_pull_request_that_turns_closed_asks_once() {
        let closed = seen(PullRequestState::Closed);
        assert!(due(None, &closed));
        assert!(due(Some(&seen(PullRequestState::Open)), &closed));
        assert!(!due(Some(&closed), &closed));
    }

    #[test]
    fn a_merged_open_or_draft_pull_request_asks_nothing() {
        for state in [
            PullRequestState::Merged,
            PullRequestState::Open,
            PullRequestState::Draft,
        ] {
            assert!(!due(None, &seen(state)));
        }
    }

    #[test]
    fn the_line_says_what_happened_with_keep_and_go_back_under_it() {
        let raised = signal("web");
        assert_eq!(raised.key, "pr-closed:web");
        assert_eq!(raised.title, "Your web PR was closed");
        assert_eq!(
            raised.detail.as_deref(),
            Some("Mozaic won't take it. Your copy still runs.")
        );
        let buttons: Vec<_> = raised
            .actions
            .iter()
            .map(|action| (action.label.as_str(), action.request.as_str()))
            .collect();
        assert_eq!(
            buttons,
            [
                ("Keep your copy", "mozaic:devtools/keep-copy"),
                ("Go back to the built-in web", "mozaic:devtools/reset"),
            ]
        );
        assert_eq!(raised.actions[1].payload, r#"{"name":"web"}"#);
    }

    #[test]
    fn keep_your_copy_asks_to_be_filled_and_go_back_leaves_its_look_alone() {
        let raised = signal("web");
        assert!(matches!(
            raised.actions[0].emphasis,
            Some(Emphasis::Primary)
        ));
        assert!(raised.actions[1].emphasis.is_none());
    }
}
