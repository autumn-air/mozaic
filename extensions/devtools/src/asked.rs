use mozaic_attention::{Action, Clear, Emphasis, Raise, Severity};
use mozaic_catalog::{NoteComments, ReviewComment};
use mozaic_reactor::Process;
use serde_json::{Value, json};

use crate::closedpr::PR;
use crate::customizing::{Tools, config_url};
use crate::mozaic_devtools::{
    AskedComments, CommentsAsked, CommentsSeen, PullRequest, PullRequestState, Review,
    YourExtension,
};

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;
const SHOW: &str = "mozaic:catalog/show";
const UPDATED: &str = "mozaic.updated";

#[derive(Debug, PartialEq)]
pub enum Step {
    Nothing,
    Raise(CommentsAsked),
    Clear(CommentsAsked),
}

pub fn key(name: &str) -> String {
    format!("changes-asked:{name}")
}

pub fn asks(seen: &PullRequest) -> bool {
    seen.state == PullRequestState::Open && seen.review == Review::ChangesRequested
}

pub fn decide(
    before: Option<&CommentsAsked>,
    asked: bool,
    comments: u32,
    updated: Option<&str>,
) -> Step {
    let now = |asking: bool, comments: u32| CommentsAsked {
        comments,
        updated: updated.map(str::to_owned),
        asking,
    };
    let Some(before) = before else {
        return if asked {
            Step::Raise(now(true, comments))
        } else {
            Step::Nothing
        };
    };
    if !asked {
        return clearing(before, now(false, before.comments));
    }
    let up = before.asking && before.updated.as_deref() == updated;
    match (before.comments == comments, up) {
        (false, _) => Step::Raise(now(true, comments)),
        (true, true) => Step::Nothing,
        (true, false) => clearing(before, now(false, before.comments)),
    }
}

fn clearing(before: &CommentsAsked, cleared: CommentsAsked) -> Step {
    if before.asking {
        Step::Clear(cleared)
    } else {
        Step::Nothing
    }
}

fn who(reviewers: &[String]) -> Option<String> {
    match reviewers {
        [] => None,
        [one] => Some(one.clone()),
        [first, rest @ ..] => Some(format!("{first} and {} more", rest.len())),
    }
}

fn what(comments: u32, reviewers: &[String]) -> String {
    let named = who(reviewers);
    match (comments, named) {
        (0, Some(who)) => format!("{who} asked for changes"),
        (0, None) => "Changes were asked for".to_owned(),
        (count, named) => {
            let noun = if count == 1 { "comment" } else { "comments" };
            match named {
                Some(who) => format!("{count} {noun} from {who}"),
                None => format!("{count} {noun}"),
            }
        }
    }
}

pub fn signal(name: &str, comments: u32, reviewers: &[String]) -> Raise {
    Raise {
        key: key(name),
        severity: Severity::Warn,
        title: format!("Changes asked on your {name} {PR}"),
        detail: Some(what(comments, reviewers)),
        panel: None,
        workspace: None,
        actions: vec![Action {
            label: "Open Your change".to_owned(),
            strm: CATALOG.to_owned(),
            request: SHOW.to_owned(),
            payload: json!({ "pkg": format!("mozaic:{name}") }).to_string(),
            emphasis: Some(Emphasis::Primary),
        }],
    }
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn comment(value: &Value) -> Option<ReviewComment> {
    let id = match &value["id"] {
        Value::String(id) => id.clone(),
        Value::Number(id) => id.to_string(),
        _ => return None,
    };
    Some(ReviewComment {
        id,
        author: text(&value["author"]).unwrap_or_default(),
        body: text(&value["body"]).unwrap_or_default(),
        path: text(&value["path"]),
        line: value["line"]
            .as_u64()
            .and_then(|line| u32::try_from(line).ok()),
        url: text(&value["url"]).unwrap_or_default(),
        draft: None,
        posted: false,
        skipped: false,
    })
}

pub struct Read {
    pub comments: Vec<ReviewComment>,
    pub reviewers: Vec<String>,
}

fn reviewers(reviews: &[Value]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for review in reviews {
        let Some(author) = review["author"].as_str() else {
            continue;
        };
        if review["state"] == "CHANGES_REQUESTED" && !names.iter().any(|each| each == author) {
            names.push(author.to_owned());
        }
    }
    names
}

pub fn read(said: &str) -> Result<Read, String> {
    let read: Value = serde_json::from_str(said).map_err(|error| format!("{error}"))?;
    let each = |key: &str| read[key].as_array().cloned().unwrap_or_default();
    Ok(Read {
        comments: each("comments")
            .iter()
            .chain(each("inline").iter())
            .filter_map(comment)
            .collect(),
        reviewers: reviewers(&each("reviews")),
    })
}

fn recorded(yours: &YourExtension, asked: CommentsAsked) -> Result<(), String> {
    let seen = CommentsSeen {
        folder: yours.folder.clone(),
        asked,
    };
    mozaic_reactor::emit(STREAM, &seen, None)
}

async fn sent_to_catalog(folder: &str, comments: Vec<ReviewComment>) {
    let note = NoteComments {
        folder: folder.to_owned(),
        comments,
    };
    if let Err(reason) = mozaic_reactor::request(CATALOG, &note).await {
        eprintln!("telling Extensions about the comments on {folder}'s pull request: {reason}");
    }
}

async fn raised(name: &str, comments: u32, reviewers: &[String]) {
    let line = signal(name, comments, reviewers);
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &line).await {
        eprintln!("telling you changes were asked on {name}'s pull request: {reason}");
    }
}

pub async fn clear(name: &str) {
    let clear = Clear { key: key(name) };
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &clear).await {
        eprintln!("clearing the changes asked line of {name}: {reason}");
    }
}

async fn comments_of(tools: &Tools, name: &str) -> Result<Read, String> {
    let output = Process::run(&tools.cli(&["ext", "offered", name, "--comments"])).await;
    if !output.succeeded() {
        return Err(output.tail(1));
    }
    read(&output.text())
}

pub async fn follow(
    tools: &Tools,
    yours: &YourExtension,
    seen: &PullRequest,
) -> Result<(), String> {
    let asked = asks(seen);
    let before = mozaic_reactor::query(
        STREAM,
        &AskedComments {
            folder: yours.folder.clone(),
        },
    )?;
    if !asked && !before.as_ref().is_some_and(|before| before.asking) {
        return Ok(());
    }
    let updated = config_url(tools, &yours.name, UPDATED).await;
    let Read {
        comments,
        reviewers,
    } = if asked {
        comments_of(tools, &yours.name).await?
    } else {
        Read {
            comments: Vec::new(),
            reviewers: Vec::new(),
        }
    };
    let count = u32::try_from(comments.len()).unwrap_or(u32::MAX);
    match decide(before.as_ref(), asked, count, updated.as_deref()) {
        Step::Nothing => {}
        Step::Raise(now) => {
            sent_to_catalog(&yours.folder, comments).await;
            raised(&yours.name, now.comments, &reviewers).await;
            recorded(yours, now)?;
        }
        Step::Clear(now) => {
            clear(&yours.name).await;
            recorded(yours, now)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(comments: u32, updated: Option<&str>, asking: bool) -> CommentsAsked {
        CommentsAsked {
            comments,
            updated: updated.map(str::to_owned),
            asking,
        }
    }

    fn reviewed(review: Review) -> PullRequest {
        PullRequest {
            url: "https://github.com/autumn-air/mozaic/pull/7".to_owned(),
            title: "Show the stash count".to_owned(),
            state: PullRequestState::Open,
            review,
        }
    }

    #[test]
    fn only_a_review_that_asks_for_changes_asks() {
        assert!(asks(&reviewed(Review::ChangesRequested)));
        for other in [Review::None, Review::Waiting, Review::Approved] {
            assert!(!asks(&reviewed(other)));
        }
    }

    #[test]
    fn a_closed_or_merged_pull_request_asks_nothing_whatever_its_review_said() {
        for state in [PullRequestState::Closed, PullRequestState::Merged] {
            let seen = PullRequest {
                state,
                ..reviewed(Review::ChangesRequested)
            };
            assert!(!asks(&seen));
        }
    }

    #[test]
    fn changes_asked_for_the_first_time_raise_the_line_with_the_count() {
        assert_eq!(
            decide(None, true, 2, None),
            Step::Raise(asked(2, None, true))
        );
        assert_eq!(decide(None, false, 0, None), Step::Nothing);
    }

    #[test]
    fn the_same_comments_raise_nothing_a_second_time() {
        let up = asked(2, None, true);
        assert_eq!(decide(Some(&up), true, 2, None), Step::Nothing);
    }

    #[test]
    fn more_comments_raise_the_line_again_with_the_new_count() {
        let up = asked(2, None, true);
        assert_eq!(
            decide(Some(&up), true, 3, None),
            Step::Raise(asked(3, None, true))
        );
    }

    #[test]
    fn pushing_an_update_clears_the_line_and_a_new_round_raises_it_again() {
        let up = asked(2, None, true);
        let cleared = asked(2, Some("abc"), false);
        assert_eq!(
            decide(Some(&up), true, 2, Some("abc")),
            Step::Clear(cleared.clone())
        );
        assert_eq!(decide(Some(&cleared), true, 2, Some("abc")), Step::Nothing);
        assert_eq!(
            decide(Some(&cleared), true, 4, Some("abc")),
            Step::Raise(asked(4, Some("abc"), true))
        );
    }

    #[test]
    fn a_review_that_no_longer_asks_clears_a_line_still_up_and_nothing_else() {
        let up = asked(2, None, true);
        assert_eq!(
            decide(Some(&up), false, 0, None),
            Step::Clear(asked(2, None, false))
        );
        let down = asked(2, None, false);
        assert_eq!(decide(Some(&down), false, 0, None), Step::Nothing);
    }

    #[test]
    fn the_line_says_what_was_asked_with_open_your_change_under_it() {
        let octocat = ["octocat".to_owned()];
        let raised = signal("web", 2, &octocat);
        assert_eq!(raised.key, "changes-asked:web");
        assert!(matches!(raised.severity, Severity::Warn));
        assert_eq!(raised.title, "Changes asked on your web PR");
        assert_eq!(raised.detail.as_deref(), Some("2 comments from octocat"));
        assert_eq!(raised.actions.len(), 1);
        assert_eq!(raised.actions[0].label, "Open Your change");
        assert_eq!(raised.actions[0].request, "mozaic:catalog/show");
        assert_eq!(raised.actions[0].payload, r#"{"pkg":"mozaic:web"}"#);
        let detail = |comments, reviewers: &[&str]| {
            let names: Vec<String> = reviewers.iter().map(|each| (*each).to_owned()).collect();
            signal("web", comments, &names).detail.unwrap()
        };
        assert_eq!(detail(1, &["octocat"]), "1 comment from octocat");
        assert_eq!(
            detail(3, &["octocat", "hubot", "mona"]),
            "3 comments from octocat and 2 more"
        );
        assert_eq!(detail(0, &["octocat"]), "octocat asked for changes");
        assert_eq!(detail(0, &[]), "Changes were asked for");
        assert_eq!(detail(2, &[]), "2 comments");
    }

    #[test]
    fn the_reviewers_are_those_whose_review_asked_for_changes_once_each() {
        let said = r#"{"reviews":[{"author":"octocat","state":"CHANGES_REQUESTED","body":""},{"author":"hubot","state":"APPROVED","body":""},{"author":"octocat","state":"CHANGES_REQUESTED","body":""},{"author":"mona","state":"CHANGES_REQUESTED","body":""}],"comments":[],"inline":[]}"#;
        assert_eq!(read(said).unwrap().reviewers, ["octocat", "mona"]);
    }

    #[test]
    fn the_cli_s_comments_read_as_review_comments_with_inline_ones_placed() {
        let said = r#"{"url":"u","reviews":[],"comments":[{"id":"IC_1","author":"maintainer","body":"Thanks","url":"https://github.com/x#c1"}],"inline":[{"id":7,"author":"maintainer","path":"mozaic.toml","line":72,"body":"Why?","url":"https://github.com/x#r7"}]}"#;
        let read = read(said).unwrap();
        assert!(read.reviewers.is_empty());
        let read = read.comments;
        assert_eq!(read.len(), 2);
        assert_eq!(
            (read[0].id.as_str(), read[0].path.as_deref()),
            ("IC_1", None)
        );
        assert_eq!(
            (read[1].id.as_str(), read[1].path.as_deref(), read[1].line),
            ("7", Some("mozaic.toml"), Some(72))
        );
        assert!(!read[1].posted && read[1].draft.is_none());
    }
}
