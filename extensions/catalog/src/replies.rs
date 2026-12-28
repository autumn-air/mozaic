use mozaic_ui::{
    Action, Badge, Block, Card, Emphasis, Form, FormField, FormInput, SectionHeading, Tone,
};
use serde_json::json;

use crate::mozaic_catalog::ReviewComment;

const POST: &str = "mozaic:devtools/post-reply";
const SKIP: &str = "mozaic:devtools/skip-reply";
const WRITE: &str = "Write a reply…";
const NO_DRAFT: &str = "No draft yet";
const POST_LABEL: &str = "Post";
const SKIP_LABEL: &str = "Skip";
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

fn reply_form(name: &str, comment: &ReviewComment, draft: &str) -> Block {
    Block::Form(Form {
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
            POST_LABEL,
            POST,
            name,
            &comment.id,
            Emphasis::Primary,
        )],
        off: None,
        preview: None,
        anchor: None,
    })
}

fn skip_button(name: &str, comment: &ReviewComment) -> Block {
    Block::Action(button(SKIP_LABEL, SKIP, name, &comment.id, Emphasis::Quiet))
}

fn drafted_box(name: &str, comment: &ReviewComment, draft: &str) -> Vec<Block> {
    vec![
        card(
            None,
            Some(YOUR_AGENTS_DRAFT),
            None,
            2,
            Vec::new(),
            Vec::new(),
        ),
        reply_form(name, comment, draft),
        skip_button(name, comment),
    ]
}

fn write_box(name: &str, comment: &ReviewComment) -> Vec<Block> {
    let heading = Block::Section(SectionHeading {
        rename: None,
        title: WRITE.to_owned(),
        count: None,
        folds: Some(2),
        closed: Some(true),
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    });
    vec![
        Block::Text {
            value: NO_DRAFT.to_owned(),
        },
        heading,
        reply_form(name, comment, ""),
        skip_button(name, comment),
    ]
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
        _ if comment.posted || comment.skipped => settled(comment, draft),
        Some(draft) => drafted_box(name, comment, draft),
        None => write_box(name, comment),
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
        assert_eq!(card.holds as usize, blocks.len() - 2);
        assert!(card.actions.is_empty());
        assert!(matches!(&blocks[2], Block::Markdown { value } if value == "Why this?"));
    }

    #[test]
    fn a_comment_says_where_it_is_with_or_without_a_line() {
        assert_eq!(
            place(&comment("1", Some("mozaic.toml"), None)),
            "on mozaic.toml"
        );
        assert_eq!(place(&comment("1", None, None)), "on the pull request");
    }

    fn form_of(block: &Block) -> &Form {
        let Block::Form(form) = block else {
            panic!("a form, got {block:?}")
        };
        form
    }

    #[test]
    fn a_draft_is_always_an_editable_box_holding_it_with_post_and_skip_under_it() {
        let blocks = cards("web", &[drafted("7")]);
        assert_eq!(card_of(&blocks[1]).holds as usize, blocks.len() - 2);
        let draft = card_of(&blocks[3]);
        assert_eq!(draft.title.as_deref(), Some("Your agent's draft"));
        assert!(draft.actions.is_empty());
        assert_eq!(draft.holds, 2);
        let form = form_of(&blocks[4]);
        assert_eq!(form.fields.len(), 1);
        assert_eq!(form.fields[0].name, "text");
        assert_eq!(form.fields[0].value, "Fixed in abc.");
        assert!(matches!(form.fields[0].input, FormInput::Lines { .. }));
        let payload = json!({"name": "web", "comment": "7"}).to_string();
        assert_eq!(form.buttons.len(), 1);
        assert_eq!(form.buttons[0].label, "Post");
        assert_eq!(form.buttons[0].request, "mozaic:devtools/post-reply");
        assert_eq!(form.buttons[0].emphasis, Some(Emphasis::Primary));
        assert_eq!(form.buttons[0].payload, payload);
        let Block::Action(skip) = &blocks[5] else {
            panic!("Skip under the box")
        };
        assert_eq!(skip.label, "Skip");
        assert_eq!(skip.request, "mozaic:devtools/skip-reply");
        assert_eq!(skip.emphasis, Some(Emphasis::Quiet));
        assert_eq!(skip.payload, payload);
        assert!(
            blocks
                .iter()
                .all(|block| !matches!(block, Block::Section(_)))
        );
    }

    #[test]
    fn a_comment_with_no_draft_says_so_quietly_and_offers_write_a_reply_that_opens_the_same_box_empty()
     {
        let blocks = cards("web", &[comment("7", None, None)]);
        assert_eq!(card_of(&blocks[1]).holds as usize, blocks.len() - 2);
        assert!(matches!(&blocks[3], Block::Text { value } if value == "No draft yet"));
        let Block::Section(write) = &blocks[4] else {
            panic!("the Write a reply… heading")
        };
        assert_eq!(write.title, "Write a reply…");
        assert_eq!(write.closed, Some(true));
        assert_eq!(write.folds, Some(2));
        let form = form_of(&blocks[5]);
        assert_eq!(form.fields[0].value, "");
        let labels: Vec<_> = form
            .buttons
            .iter()
            .map(|each| each.label.as_str())
            .collect();
        assert_eq!(labels, ["Post"]);
        assert!(matches!(&blocks[6], Block::Action(skip) if skip.label == "Skip"));
        assert_eq!(
            form.buttons[0].payload,
            json!({"name": "web", "comment": "7"}).to_string()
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
