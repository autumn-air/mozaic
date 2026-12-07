use mozaic_ui::{Action, Block, Card, Form, FormField, FormInput};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::mozaic_threads::{
    Comment, Fold, PACKAGE, Thread, ThreadCardReply, ThreadReopened, ThreadReplied, ThreadResolved,
    ThreadStarted, ThreadsReply, Upcasters, v0_1_0,
};

const REPLY: &str = "Reply";
const REPLY_HINT: &str = "Say more";
const RESOLVE: &str = "Resolve";
const REOPEN: &str = "Reopen";
const AGENT_COLOR: &str = "purple";
const GONE: &str = "This thread is gone";

fn button(label: &str, request: &str, thread: &str) -> Action {
    Action {
        label: label.to_owned(),
        request: format!("{PACKAGE}/{request}"),
        payload: json!({ "thread": thread }).to_string(),
        strm: None,
        confirm: None,
    }
}

fn comment_blocks(thread: &Thread, index: usize, comment: &Comment) -> [Block; 2] {
    let said = (index == 0).then(|| format!("on “{}”", thread.quote));
    [
        Block::Card(Card {
            holds: 1,
            person: Some(comment.author.clone()),
            title: None,
            path: None,
            said: said.or_else(|| Some("replied".to_owned())),
            badges: Vec::new(),
            label: None,
            color: comment.agent.then(|| AGENT_COLOR.to_owned()),
            actions: Vec::new(),
            rail: true,
        }),
        Block::Markdown {
            value: comment.text.clone(),
        },
    ]
}

fn reply_form(thread: &Thread) -> Block {
    Block::Form(Form {
        fields: vec![FormField {
            name: "text".to_owned(),
            label: REPLY.to_owned(),
            input: FormInput::Lines {
                value: REPLY_HINT.to_owned(),
            },
            value: String::new(),
            segmented: None,
        }],
        buttons: vec![button(REPLY, "reply-thread", &thread.id)],
        off: None,
        preview: None,
    })
}

fn card(thread: &Thread) -> Vec<Block> {
    let mut blocks: Vec<Block> = thread
        .comments
        .iter()
        .enumerate()
        .flat_map(|(index, comment)| comment_blocks(thread, index, comment))
        .collect();
    if thread.resolved {
        blocks.push(Block::Action(button(REOPEN, "reopen-thread", &thread.id)));
    } else {
        blocks.push(reply_form(thread));
        blocks.push(Block::Action(button(RESOLVE, "resolve-thread", &thread.id)));
    }
    blocks
}

#[derive(Default, Serialize, Deserialize)]
pub struct Threads {
    threads: Vec<Thread>,
}

impl Threads {
    fn thread(&mut self, id: &str) -> Result<&mut Thread, String> {
        self.threads
            .iter_mut()
            .find(|thread| thread.id == id)
            .ok_or_else(|| format!("no thread {id}"))
    }
}

impl Fold for Threads {
    fn thread_started(&mut self, event: Event<ThreadStarted>) -> Result<(), String> {
        let ThreadStarted {
            quote,
            line,
            author,
            text,
        } = event.payload;
        self.threads.push(Thread {
            id: event.id,
            quote,
            line,
            resolved: false,
            comments: vec![Comment {
                author,
                agent: false,
                text,
            }],
        });
        Ok(())
    }

    fn thread_replied(&mut self, event: Event<ThreadReplied>) -> Result<(), String> {
        let ThreadReplied { thread, comment } = event.payload;
        self.thread(&thread)?.comments.push(comment);
        Ok(())
    }

    fn thread_resolved(&mut self, event: Event<ThreadResolved>) -> Result<(), String> {
        self.thread(&event.payload.thread)?.resolved = true;
        Ok(())
    }

    fn thread_reopened(&mut self, event: Event<ThreadReopened>) -> Result<(), String> {
        self.thread(&event.payload.thread)?.resolved = false;
        Ok(())
    }

    fn threads(&self) -> ThreadsReply {
        self.threads.clone()
    }

    fn thread_card(&self, thread: String) -> ThreadCardReply {
        match self.threads.iter().find(|each| each.id == thread) {
            Some(thread) => card(thread),
            None => vec![Block::Text {
                value: GONE.to_owned(),
            }],
        }
    }
}

impl Upcasters for Threads {
    fn thread_replied_0_1_0(old: v0_1_0::ThreadReplied) -> ThreadReplied {
        ThreadReplied {
            thread: old.thread,
            comment: Comment {
                author: old.author,
                agent: old.agent,
                text: old.text,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use mozaic_fold::testing::Folded;
    use serde_json::json;

    use super::*;

    fn folded() -> Folded<Threads> {
        mozaic_fold::folded!(Threads, crate::mozaic_threads).on("thread:mozaic:file|/a.rs")
    }

    fn started(folded: &mut Folded<Threads>, quote: &str) -> String {
        folded.fold(
            "thread-started",
            json!({"quote": quote, "line": 4, "author": "Autumn", "text": "Why?"}),
        );
        folded
            .ask("threads", json!({}))
            .as_array()
            .and_then(|all| all.last())
            .map(|last| last["id"].as_str().unwrap().to_owned())
            .unwrap()
    }

    #[test]
    fn a_thread_starts_with_the_words_and_the_first_comment() {
        let mut folded = folded();
        let id = started(&mut folded, "resolve_path");
        assert_eq!(
            folded.ask("threads", json!({})),
            json!([{
                "id": id,
                "quote": "resolve_path",
                "line": 4,
                "resolved": false,
                "comments": [{"author": "Autumn", "agent": false, "text": "Why?"}],
            }])
        );
    }

    #[test]
    fn a_reply_joins_its_thread_and_resolving_folds_it_until_reopened() {
        let mut folded = folded();
        let first = started(&mut folded, "a");
        let second = started(&mut folded, "b");
        folded.fold(
            "thread-replied",
            json!({"thread": first, "comment": {"author": "Claude in mozaic", "agent": true, "text": "Because."}}),
        );
        folded.fold("thread-resolved", json!({"thread": first}));
        let all = folded.ask("threads", json!({}));
        assert_eq!(all[0]["comments"].as_array().unwrap().len(), 2);
        assert_eq!(all[0]["comments"][1]["agent"], true);
        assert_eq!(all[0]["resolved"], true);
        assert_eq!(all[1]["resolved"], false);
        folded.fold("thread-reopened", json!({"thread": first}));
        assert_eq!(folded.ask("threads", json!({}))[0]["resolved"], false);
        assert_eq!(second, folded.ask("threads", json!({}))[1]["id"]);
    }

    #[test]
    fn an_open_thread_draws_each_comment_as_a_card_then_a_reply_and_resolve() {
        let mut folded = folded();
        let id = started(&mut folded, "resolve_path");
        folded.fold(
            "thread-replied",
            json!({"thread": id, "comment": {"author": "Claude in mozaic", "agent": true, "text": "Because."}}),
        );
        let blocks = folded.ask("thread-card", json!({"thread": id}));
        let tags: Vec<&str> = blocks
            .as_array()
            .unwrap()
            .iter()
            .map(|block| block["_tag"].as_str().unwrap())
            .collect();
        assert_eq!(
            tags,
            ["card", "markdown", "card", "markdown", "form", "action"]
        );
        assert_eq!(blocks[0]["said"], "on “resolve_path”");
        assert_eq!(blocks[2]["color"], "purple");
        assert_eq!(blocks[5]["label"], "Resolve");
        folded.fold("thread-resolved", json!({"thread": id}));
        let blocks = folded.ask("thread-card", json!({"thread": id}));
        assert_eq!(blocks[4]["label"], "Reopen");
        assert_eq!(
            folded.ask("thread-card", json!({"thread": "x"}))[0]["_tag"],
            "text"
        );
    }

    #[test]
    fn a_reply_logged_before_0_2_0_still_reads() {
        let mut folded = folded();
        let id = started(&mut folded, "a");
        folded.fold_at(
            "thread-replied",
            "0.1.0",
            json!({"thread": id, "author": "Claude in mozaic", "agent": true, "text": "Because."}),
        );
        assert_eq!(
            folded.ask("threads", json!({}))[0]["comments"][1],
            json!({"author": "Claude in mozaic", "agent": true, "text": "Because."})
        );
    }

    #[test]
    fn a_reply_to_no_thread_is_refused() {
        let mut folded = folded();
        assert!(
            folded
                .try_fold("thread-resolved", json!({"thread": "missing"}),)
                .is_err()
        );
    }
}
