use mozaic_ui::{
    Action, Badge, Block, Card, Emphasis, Form, FormField, FormInput, SectionHeading, Tone,
};
use serde_json::json;

use crate::mozaic_catalog::ReviewComment;

const POST: &str = "mozaic:devtools/post-reply";
const SKIP: &str = "mozaic:devtools/skip-reply";
const EDIT: &str = "Edit";
const POST_LABEL: &str = "Post";
const SKIP_LABEL: &str = "Skip";
const POST_EDITED_LABEL: &str = "Post this reply";
const REPLY_FIELD: &str = "text";
const YOUR_AGENTS_DRAFT: &str = "Your agent's draft";

fn place(comment: &ReviewComment) -> String {
    match (comment.path.as_deref(), comment.line) {
        (Some(path), Some(line)) => format!("on {path}, line {line}"),
        (Some(path), None) => format!("on {path}"),
        (None, _) => "on the pull request".to_owned(),
    }
}

fn button(label: &str, request: &str, name: &str, comment: &str, emphasis: Emphasis) -> Action {
    Action {
        label: label.to_owned(),
        request: request.to_owned(),
        payload: json!({ "name": name, "comment": comment }).to_string(),
        strm: None,
        confirm: None,
        emphasis: Some(emphasis),
        icon: None,
        hint: None,
    }
}

fn card(
    person: Option<&str>,
    title: Option<&str>,
    said: Option<String>,
    holds: usize,
    badges: Vec<Badge>,
    actions: Vec<Action>,
) -> Block {
    Block::Card(Card {
        holds: u32::try_from(holds).unwrap_or(u32::MAX),
        person: person.map(str::to_owned),
        title: title.map(str::to_owned),
        path: None,
        said,
        badges,
        label: None,
        color: None,
        actions,
        rail: false,
        priority: None,
    })
}

fn badge(text: &str, tone: Tone) -> Badge {
    Badge {
        text: text.to_owned(),
        tone: Some(tone),
        color: None,
    }
}

fn edit_form(name: &str, comment: &ReviewComment, draft: &str) -> Vec<Block> {
    let heading = Block::Section(SectionHeading {
        title: EDIT.to_owned(),
        count: None,
        folds: Some(1),
        closed: Some(true),
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
    });
    let form = Block::Form(Form {
        fields: vec![FormField {
            name: REPLY_FIELD.to_owned(),
            label: "Your reply".to_owned(),
            input: FormInput::Lines {
                value: "What you'd say back".to_owned(),
            },
            value: draft.to_owned(),
            segmented: None,
        }],
        buttons: vec![button(
            POST_EDITED_LABEL,
            POST,
            name,
            &comment.id,
            Emphasis::Primary,
        )],
        off: None,
        preview: None,
    });
    vec![heading, form]
}

fn waiting(name: &str, comment: &ReviewComment, draft: &str) -> Vec<Block> {
    let actions = vec![
        button(POST_LABEL, POST, name, &comment.id, Emphasis::Primary),
        button(SKIP_LABEL, SKIP, name, &comment.id, Emphasis::Quiet),
    ];
    let edit = edit_form(name, comment, draft);
    let header = card(
        None,
        Some(YOUR_AGENTS_DRAFT),
        None,
        1 + edit.len(),
        Vec::new(),
        actions,
    );
    let said = Block::Markdown {
        value: draft.to_owned(),
    };
    [header, said].into_iter().chain(edit).collect()
}

fn settled(comment: &ReviewComment, draft: Option<&str>) -> Vec<Block> {
    let (words, tone) = if comment.posted {
        ("Posted", Tone::Ok)
    } else {
        ("Skipped", Tone::Idle)
    };
    let header = card(
        None,
        draft.map(|_| YOUR_AGENTS_DRAFT),
        None,
        usize::from(draft.is_some()),
        vec![badge(words, tone)],
        Vec::new(),
    );
    let said = draft.map(|draft| Block::Markdown {
        value: draft.to_owned(),
    });
    std::iter::once(header).chain(said).collect()
}

fn reply(name: &str, comment: &ReviewComment) -> Vec<Block> {
    let draft = comment.draft.as_deref();
    match draft {
        Some(draft) if !comment.posted && !comment.skipped => waiting(name, comment, draft),
        _ if comment.posted || comment.skipped => settled(comment, draft),
        _ => Vec::new(),
    }
}

fn one(name: &str, comment: &ReviewComment) -> Vec<Block> {
    let under = reply(name, comment);
    let header = card(
        Some(&comment.author),
        None,
        Some(place(comment)),
        1 + under.len(),
        Vec::new(),
        Vec::new(),
    );
    let said = Block::Markdown {
        value: comment.body.clone(),
    };
    [header, said].into_iter().chain(under).collect()
}

pub fn cards(name: &str, comments: &[ReviewComment]) -> Vec<Block> {
    if comments.is_empty() {
        return Vec::new();
    }
    std::iter::once(Block::Heading {
        value: "Comments".to_owned(),
    })
    .chain(comments.iter().flat_map(|comment| one(name, comment)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(id: &str, path: Option<&str>, line: Option<u32>) -> ReviewComment {
        ReviewComment {
            id: id.to_owned(),
            author: "maintainer".to_owned(),
            body: "Why this?".to_owned(),
            path: path.map(str::to_owned),
            line,
            url: "https://github.com/a/b/pull/7#r1".to_owned(),
            draft: None,
            posted: false,
            skipped: false,
        }
    }

    fn drafted(id: &str) -> ReviewComment {
        ReviewComment {
            draft: Some("Fixed in abc.".to_owned()),
            ..comment(id, Some("mozaic.toml"), Some(72))
        }
    }

    fn card_of(block: &Block) -> &Card {
        let Block::Card(card) = block else {
            panic!("a card, got {block:?}")
        };
        card
    }

    fn actions_of(card: &Card) -> Vec<(&str, &str, serde_json::Value)> {
        card.actions
            .iter()
            .map(|action| {
                (
                    action.label.as_str(),
                    action.request.as_str(),
                    serde_json::from_str(&action.payload).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn no_comments_draw_nothing() {
        assert!(cards("web", &[]).is_empty());
    }

    #[test]
    fn a_comment_is_a_card_with_its_author_its_place_and_its_words() {
        let blocks = cards("web", &[comment("7", Some("mozaic.toml"), Some(72))]);
        assert!(matches!(&blocks[0], Block::Heading { value } if value == "Comments"));
        let card = card_of(&blocks[1]);
        assert_eq!(card.person.as_deref(), Some("maintainer"));
        assert_eq!(card.said.as_deref(), Some("on mozaic.toml, line 72"));
        assert_eq!(card.holds, 1);
        assert!(card.actions.is_empty());
        assert!(matches!(&blocks[2], Block::Markdown { value } if value == "Why this?"));
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn a_comment_says_where_it_is_with_or_without_a_line() {
        assert_eq!(
            place(&comment("1", Some("mozaic.toml"), None)),
            "on mozaic.toml"
        );
        assert_eq!(place(&comment("1", None, None)), "on the pull request");
    }

    #[test]
    fn a_draft_is_a_card_under_its_comment_with_post_and_skip_for_that_comment() {
        let blocks = cards("web", &[drafted("7")]);
        let comment_card = card_of(&blocks[1]);
        assert_eq!(comment_card.holds as usize, blocks.len() - 2);
        let draft = card_of(&blocks[3]);
        assert_eq!(draft.title.as_deref(), Some("Your agent's draft"));
        let payload = json!({"name": "web", "comment": "7"});
        assert_eq!(
            actions_of(draft),
            [
                ("Post", "mozaic:devtools/post-reply", payload.clone()),
                ("Skip", "mozaic:devtools/skip-reply", payload)
            ]
        );
        assert!(matches!(&blocks[4], Block::Markdown { value } if value == "Fixed in abc."));
    }

    #[test]
    fn edit_opens_a_form_holding_the_draft_whose_only_way_to_post_is_its_button() {
        let blocks = cards("web", &[drafted("7")]);
        let Block::Section(edit) = &blocks[5] else {
            panic!("the Edit heading")
        };
        assert_eq!(edit.title, "Edit");
        assert_eq!(edit.closed, Some(true));
        assert_eq!(edit.folds, Some(1));
        let Block::Form(form) = &blocks[6] else {
            panic!("a form")
        };
        assert_eq!(form.fields.len(), 1);
        assert_eq!(form.fields[0].name, "text");
        assert_eq!(form.fields[0].value, "Fixed in abc.");
        assert!(matches!(form.fields[0].input, FormInput::Lines { .. }));
        assert_eq!(form.buttons.len(), 1);
        assert_eq!(form.buttons[0].label, "Post this reply");
        assert_eq!(form.buttons[0].request, "mozaic:devtools/post-reply");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&form.buttons[0].payload).unwrap(),
            json!({"name": "web", "comment": "7"})
        );
        assert_eq!(card_of(&blocks[3]).holds, 3);
    }

    #[test]
    fn a_comment_with_no_draft_has_no_buttons() {
        let blocks = cards("web", &[comment("7", None, None)]);
        assert!(
            blocks
                .iter()
                .all(|block| !matches!(block, Block::Form(_) | Block::Action(_)))
        );
        assert!(
            blocks
                .iter()
                .filter_map(|block| match block {
                    Block::Card(card) => Some(card),
                    _ => None,
                })
                .all(|card| card.actions.is_empty())
        );
    }

    #[test]
    fn a_posted_reply_says_posted_and_a_skipped_comment_says_skipped_with_no_buttons() {
        let posted = ReviewComment {
            posted: true,
            ..drafted("7")
        };
        let skipped = ReviewComment {
            skipped: true,
            ..drafted("8")
        };
        let blocks = cards("web", &[posted, skipped]);
        let badges: Vec<(&str, Option<Tone>)> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Card(card) => card.badges.first(),
                _ => None,
            })
            .map(|badge| (badge.text.as_str(), badge.tone))
            .collect();
        assert_eq!(
            badges,
            [("Posted", Some(Tone::Ok)), ("Skipped", Some(Tone::Idle))]
        );
        assert!(
            blocks
                .iter()
                .all(|block| !matches!(block, Block::Form(_) | Block::Section(_)))
        );
        assert!(
            blocks
                .iter()
                .filter_map(|block| match block {
                    Block::Card(card) => Some(card),
                    _ => None,
                })
                .all(|card| card.actions.is_empty())
        );
    }

    #[test]
    fn a_skipped_comment_with_no_draft_says_skipped_alone() {
        let skipped = ReviewComment {
            skipped: true,
            ..comment("9", None, None)
        };
        let blocks = cards("web", &[skipped]);
        assert_eq!(card_of(&blocks[1]).holds, 2);
        let under = card_of(&blocks[3]);
        assert_eq!(under.holds, 0);
        assert_eq!(under.badges[0].text, "Skipped");
    }
}
