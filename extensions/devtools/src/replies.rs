use mozaic_catalog::{NoteComments, ReviewComment};
use mozaic_reactor::Process;

use crate::asked::comments_of;
use crate::customizing::{Tools, yours_at};
use crate::mozaic_devtools::{
    Replies, Reply, ReplyDrafted, ReplyPosted, ReplySkipped, YourExtension,
};

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;

pub fn merged(comments: Vec<ReviewComment>, replies: &[Reply]) -> Vec<ReviewComment> {
    comments
        .into_iter()
        .map(
            |comment| match replies.iter().find(|reply| reply.comment == comment.id) {
                Some(reply) => ReviewComment {
                    draft: reply.draft.clone(),
                    posted: reply.posted,
                    skipped: reply.skipped,
                    ..comment
                },
                None => comment,
            },
        )
        .collect()
}

pub async fn sent_to_catalog(folder: &str, comments: Vec<ReviewComment>) {
    let replies = mozaic_reactor::query(
        STREAM,
        &Replies {
            folder: folder.to_owned(),
        },
    )
    .unwrap_or_default();
    let note = NoteComments {
        folder: folder.to_owned(),
        comments: merged(comments, &replies),
    };
    if let Err(reason) = mozaic_reactor::request(CATALOG, &note).await {
        eprintln!("telling Extensions about the comments on {folder}'s pull request: {reason}");
    }
}

async fn refreshed(tools: &Tools, yours: &YourExtension) {
    match comments_of(tools, &yours.name).await {
        Ok(read) => sent_to_catalog(&yours.folder, read.comments).await,
        Err(reason) => eprintln!(
            "reading the comments on {}'s pull request: {reason}",
            yours.name
        ),
    }
}

fn reply_of(folder: &str, comment: &str) -> Result<Option<Reply>, String> {
    let replies = mozaic_reactor::query(
        STREAM,
        &Replies {
            folder: folder.to_owned(),
        },
    )?;
    Ok(replies.into_iter().find(|reply| reply.comment == comment))
}

fn offered_copy(tools: &Tools, name: &str) -> Result<YourExtension, String> {
    let yours = yours_at(&tools.folder(name))?
        .ok_or_else(|| format!("{name} isn't one of your extensions"))?;
    if yours.offered.is_none() {
        return Err(format!("your copy of {name} hasn't been offered upstream"));
    }
    Ok(yours)
}

fn not_posted(reply: Option<&Reply>, comment: &str) -> Result<(), String> {
    if reply.is_some_and(|reply| reply.posted) {
        Err(format!("the reply to comment {comment} was already posted"))
    } else {
        Ok(())
    }
}

pub fn text_to_post(reply: Option<&Reply>, edited: Option<String>) -> Result<String, String> {
    let text = edited
        .or_else(|| reply.and_then(|reply| reply.draft.clone()))
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    text.ok_or_else(|| "there's no reply to post: draft one first".to_owned())
}

fn file_name(name: &str, comment: &str) -> String {
    let safe: String = comment
        .chars()
        .map(|each| {
            if each.is_ascii_alphanumeric() {
                each
            } else {
                '-'
            }
        })
        .collect();
    format!("{name}-{safe}.md")
}

pub fn reply_arguments<'a>(name: &'a str, comment: &'a str, file: &'a str) -> [&'a str; 7] {
    ["ext", "reply", name, "--to", comment, "--body-file", file]
}

pub async fn drafted(
    tools: &Tools,
    name: &str,
    comment: &str,
    text: &str,
    id: &str,
) -> Result<String, String> {
    let yours = offered_copy(tools, name)?;
    let text = text.trim();
    if text.is_empty() {
        return Err("a reply needs some words".to_owned());
    }
    not_posted(reply_of(&yours.folder, comment)?.as_ref(), comment)?;
    let read = comments_of(tools, name).await?;
    if !read.comments.iter().any(|each| each.id == comment) {
        return Err(format!(
            "{name}'s pull request has no comment {comment}: use an id from `mozaic ext offered {name} --comments`"
        ));
    }
    let drafted = ReplyDrafted {
        folder: yours.folder.clone(),
        comment: comment.to_owned(),
        text: text.to_owned(),
    };
    mozaic_reactor::emit(STREAM, &drafted, Some(id))?;
    sent_to_catalog(&yours.folder, read.comments).await;
    Ok(format!(
        "Kept your reply to comment {comment}, for the person to post or skip in Your change. Nothing was posted"
    ))
}

pub async fn posted(
    tools: &Tools,
    name: &str,
    comment: &str,
    edited: Option<String>,
    id: &str,
) -> Result<String, String> {
    let yours = offered_copy(tools, name)?;
    let reply = reply_of(&yours.folder, comment)?;
    not_posted(reply.as_ref(), comment)?;
    let text = text_to_post(reply.as_ref(), edited)?;
    let folder = format!("{}/replies", tools.cache());
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("couldn't make a place for the reply: {error}"))?;
    let file = format!("{folder}/{}", file_name(name, comment));
    std::fs::write(&file, &text).map_err(|error| format!("couldn't write the reply: {error}"))?;
    let output = Process::run(&tools.cli(&reply_arguments(name, comment, &file))).await;
    drop(std::fs::remove_file(&file));
    if !output.succeeded() {
        return Err(format!("GitHub didn't take the reply: {}", output.tail(2)));
    }
    let posted = ReplyPosted {
        folder: yours.folder.clone(),
        comment: comment.to_owned(),
        text,
    };
    mozaic_reactor::emit(STREAM, &posted, Some(id))?;
    refreshed(tools, &yours).await;
    Ok(format!("Posted your reply to comment {comment}"))
}

pub async fn skipped(tools: &Tools, name: &str, comment: &str, id: &str) -> Result<String, String> {
    let yours = offered_copy(tools, name)?;
    not_posted(reply_of(&yours.folder, comment)?.as_ref(), comment)?;
    let skipped = ReplySkipped {
        folder: yours.folder.clone(),
        comment: comment.to_owned(),
    };
    mozaic_reactor::emit(STREAM, &skipped, Some(id))?;
    refreshed(tools, &yours).await;
    Ok(format!("Left comment {comment} without a reply"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(id: &str) -> ReviewComment {
        ReviewComment {
            id: id.to_owned(),
            author: "maintainer".to_owned(),
            body: "Why?".to_owned(),
            path: Some("mozaic.toml".to_owned()),
            line: Some(72),
            url: "u".to_owned(),
            draft: None,
            posted: false,
            skipped: false,
        }
    }

    fn reply(id: &str, draft: Option<&str>, posted: bool, skipped: bool) -> Reply {
        Reply {
            comment: id.to_owned(),
            draft: draft.map(str::to_owned),
            posted,
            skipped,
        }
    }

    #[test]
    fn a_resend_keeps_each_comments_draft_posted_and_skipped_by_id() {
        let fresh = vec![comment("1"), comment("2"), comment("3"), comment("4")];
        let kept = [
            reply("2", Some("Fixed."), false, false),
            reply("3", Some("Done."), true, false),
            reply("4", None, false, true),
            reply("gone", Some("Old."), false, false),
        ];
        let sent = merged(fresh, &kept);
        assert_eq!(sent.len(), 4);
        assert_eq!(sent[0].draft, None);
        assert_eq!(sent[1].draft.as_deref(), Some("Fixed."));
        assert!(!sent[1].posted && !sent[1].skipped);
        assert!(sent[2].posted);
        assert_eq!(sent[2].draft.as_deref(), Some("Done."));
        assert!(sent[3].skipped);
        assert_eq!(sent[1].body, "Why?");
        assert_eq!(sent[1].line, Some(72));
    }

    #[test]
    fn a_draft_posts_with_its_own_words_or_the_ones_you_edited() {
        let drafted = reply("2", Some("  Fixed in abc.  "), false, false);
        assert_eq!(text_to_post(Some(&drafted), None).unwrap(), "Fixed in abc.");
        assert_eq!(
            text_to_post(Some(&drafted), Some("Fixed.\n".to_owned())).unwrap(),
            "Fixed."
        );
    }

    #[test]
    fn there_is_nothing_to_post_without_a_draft_or_with_only_blank_words() {
        assert!(text_to_post(None, None).is_err());
        let blank = reply("2", Some("   "), false, false);
        assert!(text_to_post(Some(&blank), None).is_err());
        assert!(text_to_post(Some(&blank), Some("  ".to_owned())).is_err());
        assert_eq!(text_to_post(None, Some("Yes.".to_owned())).unwrap(), "Yes.");
    }

    #[test]
    fn a_reply_already_posted_is_never_posted_or_skipped_again() {
        let done = reply("2", Some("Done."), true, false);
        assert!(not_posted(Some(&done), "2").is_err());
        assert!(not_posted(Some(&reply("2", None, false, true)), "2").is_ok());
        assert!(not_posted(None, "2").is_ok());
    }

    #[test]
    fn posting_goes_through_mozaic_ext_reply_to_that_comment_with_the_words_in_a_file() {
        assert_eq!(
            reply_arguments("web", "IC_kwDO", "/c/replies/web-IC-kwDO.md"),
            [
                "ext",
                "reply",
                "web",
                "--to",
                "IC_kwDO",
                "--body-file",
                "/c/replies/web-IC-kwDO.md"
            ]
        );
        assert_eq!(file_name("web", "IC_kw/DO.."), "web-IC-kw-DO--.md");
    }
}
