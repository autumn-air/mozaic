use std::collections::HashMap;

use mozaic_ui::{
    Action, Badge, Block, Card, Emphasis, Form, FormField, FormInput, Group, GroupArrangement,
    Progress, RunState,
};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::mozaic_threads::{
    Comment, Delivery, Fold, Listing, ListingsReply, PACKAGE, PanelOfReply, Thread, ThreadAnchored,
    ThreadAsked, ThreadCardReply, ThreadDelivered, ThreadListed, ThreadPlaced, ThreadReopened,
    ThreadReplied, ThreadResolved, ThreadSeen, ThreadStarted, ThreadsReply, Upcasters, v0_1_0,
};

const REPLY: &str = "Reply";
const REPLY_HINT: &str = "Reply…";
const RESOLVE: &str = "Resolve";
const RESOLVE_ICON: &str = "check";
const SEND_ICON: &str = "send";
const REOPEN: &str = "Reopen";
const AGENT_COLOR: &str = "purple";
const ADDED: (&str, &str) = ("↳ in Claude's turn", "Added to Claude's turn");
const WAITING: (&str, &str) = ("↳ waits for its turn", "Claude reads it when its turn ends");
const GONE: &str = "This thread is gone";

fn styled_button(
    label: &str,
    request: &str,
    thread: &str,
    emphasis: Option<Emphasis>,
    icon: Option<&str>,
) -> Action {
    Action {
        label: label.to_owned(),
        request: format!("{PACKAGE}/{request}"),
        payload: json!({ "thread": thread }).to_string(),
        strm: None,
        confirm: None,
        emphasis,
        icon: icon.map(str::to_owned),
        hint: None,
    }
}

fn button(label: &str, request: &str, thread: &str) -> Action {
    styled_button(label, request, thread, None, None)
}

fn answering_line(name: &str) -> Block {
    Block::Progress(Progress {
        state: RunState::Working,
        label: format!("{name} is answering"),
        reason: None,
        since: None,
        doing: None,
        heard: None,
        quiet_after: None,
        step: None,
        plan: None,
        counts_to: None,
    })
}

fn comment_blocks(comment: &Comment, delivery: Option<Delivery>) -> [Block; 2] {
    [
        Block::Card(Card {
            holds: 1,
            person: Some(comment.author.clone()),
            title: None,
            path: None,
            said: None,
            badges: delivery.and_then(sent_mark).into_iter().collect(),
            label: None,
            color: comment.agent.then(|| AGENT_COLOR.to_owned()),
            actions: Vec::new(),
            rail: true,
            priority: None,
        }),
        Block::Markdown {
            value: comment.text.clone(),
        },
    ]
}

fn sent_mark(delivery: Delivery) -> Option<Badge> {
    let (mark, words) = match delivery {
        Delivery::Started => return None,
        Delivery::Steered => ADDED,
        Delivery::Queued => WAITING,
    };
    Some(Badge {
        text: format!("{mark}\n{words}"),
        tone: None,
        color: None,
    })
}

fn reply_form(thread: &Thread) -> [Block; 3] {
    [
        Block::Group(Group {
            holds: 2,
            arrangement: GroupArrangement::Row,
        }),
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
            buttons: vec![styled_button(
                REPLY,
                "reply-thread",
                &thread.id,
                Some(Emphasis::Primary),
                Some(SEND_ICON),
            )],
            off: None,
            preview: None,
            anchor: None,
        }),
        Block::Action(styled_button(
            RESOLVE,
            "resolve-thread",
            &thread.id,
            Some(Emphasis::Quiet),
            Some(RESOLVE_ICON),
        )),
    ]
}

fn card(thread: &Thread, delivered: &[(usize, Delivery)]) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for (index, comment) in thread.comments.iter().enumerate() {
        let went = delivered.iter().find(|(at, _)| *at == index);
        blocks.extend(comment_blocks(comment, went.map(|(_, delivery)| *delivery)));
    }
    if let (true, Some(name)) = (thread.answering, &thread.agent_name) {
        blocks.push(answering_line(name));
    }
    if thread.resolved {
        blocks.push(Block::Action(button(REOPEN, "reopen-thread", &thread.id)));
    } else {
        blocks.extend(reply_form(thread));
    }
    blocks
}

#[derive(Default, Serialize, Deserialize)]
pub struct Threads {
    threads: Vec<Thread>,
    #[serde(default)]
    delivered: HashMap<String, Vec<(usize, Delivery)>>,
    #[serde(default)]
    listed: Vec<Listing>,
    #[serde(default)]
    placed: HashMap<String, String>,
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
    fn thread_listed(&mut self, event: Event<ThreadListed>) -> Result<(), String> {
        let ThreadListed { listing } = event.payload;
        if !self.listed.iter().any(|each| each.thread == listing.thread) {
            self.listed.push(listing);
        }
        Ok(())
    }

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
            agent: None,
            agent_name: None,
            place: None,
            answering: false,
            unread: false,
            anchor: None,
        });
        Ok(())
    }

    fn thread_placed(&mut self, event: Event<ThreadPlaced>) -> Result<(), String> {
        let ThreadPlaced { thread, panel } = event.payload;
        self.placed.insert(thread, panel);
        Ok(())
    }

    fn thread_anchored(&mut self, event: Event<ThreadAnchored>) -> Result<(), String> {
        let ThreadAnchored { thread, anchor } = event.payload;
        self.thread(&thread)?.anchor = Some(anchor);
        Ok(())
    }

    fn thread_replied(&mut self, event: Event<ThreadReplied>) -> Result<(), String> {
        let ThreadReplied { thread, comment } = event.payload;
        let thread = self.thread(&thread)?;
        if comment.agent {
            thread.answering = false;
            thread.unread = true;
        }
        thread.comments.push(comment);
        Ok(())
    }

    fn thread_asked(&mut self, event: Event<ThreadAsked>) -> Result<(), String> {
        let ThreadAsked {
            thread,
            terminal,
            name,
            place,
        } = event.payload;
        let thread = self.thread(&thread)?;
        thread.agent = Some(terminal);
        thread.agent_name = Some(name);
        thread.place = Some(place);
        thread.answering = true;
        Ok(())
    }

    fn thread_delivered(&mut self, event: Event<ThreadDelivered>) -> Result<(), String> {
        let ThreadDelivered { thread, delivery } = event.payload;
        let at = self
            .thread(&thread)?
            .comments
            .iter()
            .rposition(|comment| !comment.agent)
            .ok_or_else(|| format!("no comment of yours on {thread}"))?;
        let went = self.delivered.entry(thread).or_default();
        went.retain(|(each, _)| *each != at);
        went.push((at, delivery));
        Ok(())
    }

    fn thread_seen(&mut self, event: Event<ThreadSeen>) -> Result<(), String> {
        self.thread(&event.payload.thread)?.unread = false;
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

    fn listings(&self) -> ListingsReply {
        self.listed.clone()
    }

    fn threads(&self) -> ThreadsReply {
        self.threads.clone()
    }

    fn panel_of(&self, thread: String) -> PanelOfReply {
        self.placed.get(&thread).cloned()
    }

    fn thread_card(&self, thread: String) -> ThreadCardReply {
        match self.threads.iter().find(|each| each.id == thread) {
            Some(thread) => card(
                thread,
                self.delivered.get(&thread.id).map_or(&[], Vec::as_slice),
            ),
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
                "agent": null,
                "agentName": null,
                "place": null,
                "answering": false,
                "unread": false,
                "anchor": null,
            }])
        );
    }

    #[test]
    fn a_thread_keeps_the_block_it_was_tied_to() {
        let mut folded = folded();
        let id = started(&mut folded, "a");
        folded.fold(
            "thread-anchored",
            json!({"thread": id, "anchor": "{\"at\":3}"}),
        );
        assert_eq!(folded.ask("threads", json!({}))[0]["anchor"], "{\"at\":3}");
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
            [
                "card", "markdown", "card", "markdown", "group", "form", "action"
            ]
        );
        assert_eq!(blocks[0]["said"], json!(null));
        assert_eq!(blocks[0]["color"], json!(null));
        assert_eq!(blocks[2]["said"], json!(null));
        assert_eq!(blocks[2]["color"], "purple");
        assert_eq!(blocks[4]["holds"], 2);
        assert_eq!(blocks[4]["arrangement"], "row");
        assert_eq!(blocks[5]["fields"][0]["input"]["value"], "Reply…");
        let buttons = &blocks[5]["buttons"];
        assert_eq!(buttons.as_array().unwrap().len(), 1);
        assert_eq!(buttons[0]["label"], "Reply");
        assert_eq!(buttons[0]["emphasis"], "primary");
        assert_eq!(buttons[0]["icon"], "send");
        assert_eq!(blocks[6]["label"], "Resolve");
        assert_eq!(blocks[6]["emphasis"], "quiet");
        assert_eq!(blocks[6]["icon"], "check");
        assert_eq!(blocks[6]["payload"], json!({ "thread": id }).to_string());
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
    fn a_thread_put_to_an_agent_is_answering_until_it_answers_and_unread_until_opened() {
        let mut folded = folded();
        let id = started(&mut folded, "a");
        folded.fold(
            "thread-asked",
            json!({"thread": id, "terminal": "terminal:1", "name": "Claude in mozaic", "place": "/a.rs:4"}),
        );
        let thread = &folded.ask("threads", json!({}))[0];
        assert_eq!(thread["agent"], "terminal:1");
        assert_eq!(thread["agentName"], "Claude in mozaic");
        assert_eq!(thread["answering"], true);
        assert_eq!(thread["unread"], false);
        let blocks = folded.ask("thread-card", json!({"thread": id}));
        assert_eq!(blocks[2]["_tag"], "progress");
        assert_eq!(blocks[2]["state"], "working");
        assert_eq!(blocks[2]["label"], "Claude in mozaic is answering");
        folded.fold(
            "thread-replied",
            json!({"thread": id, "comment": {"author": "Claude in mozaic", "agent": true, "text": "Because."}}),
        );
        let thread = &folded.ask("threads", json!({}))[0];
        assert_eq!(thread["answering"], false);
        assert_eq!(thread["unread"], true);
        folded.fold("thread-seen", json!({"thread": id}));
        assert_eq!(folded.ask("threads", json!({}))[0]["unread"], false);
    }

    #[test]
    fn a_comment_carries_a_mark_of_where_it_went_unless_it_started_a_turn() {
        for (delivery, line) in [
            (
                "steered",
                Some("↳ in Claude's turn\nAdded to Claude's turn"),
            ),
            (
                "queued",
                Some("↳ waits for its turn\nClaude reads it when its turn ends"),
            ),
            ("started", None),
        ] {
            let mut folded = folded();
            let id = started(&mut folded, "a");
            folded.fold(
                "thread-delivered",
                json!({"thread": id, "delivery": delivery}),
            );
            let blocks = folded.ask("thread-card", json!({"thread": id}));
            let tags: Vec<&str> = blocks
                .as_array()
                .unwrap()
                .iter()
                .map(|block| block["_tag"].as_str().unwrap())
                .collect();
            assert_eq!(tags, ["card", "markdown", "group", "form", "action"]);
            match line {
                Some(line) => assert_eq!(blocks[0]["badges"][0]["text"], line),
                None => assert_eq!(blocks[0]["badges"], json!([])),
            }
        }
    }

    #[test]
    fn each_comment_keeps_its_own_line_and_an_answer_leaves_them() {
        let mut folded = folded();
        let id = started(&mut folded, "a");
        folded.fold(
            "thread-delivered",
            json!({"thread": id, "delivery": "steered"}),
        );
        folded.fold(
            "thread-replied",
            json!({"thread": id, "comment": {"author": "Claude in mozaic", "agent": true, "text": "Because."}}),
        );
        folded.fold(
            "thread-replied",
            json!({"thread": id, "comment": {"author": "Autumn", "agent": false, "text": "And?"}}),
        );
        folded.fold(
            "thread-delivered",
            json!({"thread": id, "delivery": "queued"}),
        );
        let blocks = folded.ask("thread-card", json!({"thread": id}));
        let marks: Vec<Option<&str>> = blocks
            .as_array()
            .unwrap()
            .iter()
            .filter(|block| block["_tag"] == "card")
            .map(|block| block["badges"][0]["text"].as_str())
            .collect();
        assert_eq!(
            marks,
            [
                Some("↳ in Claude's turn\nAdded to Claude's turn"),
                None,
                Some("↳ waits for its turn\nClaude reads it when its turn ends")
            ]
        );
    }

    #[test]
    fn your_own_reply_does_not_make_a_thread_unread() {
        let mut folded = folded();
        let id = started(&mut folded, "a");
        folded.fold(
            "thread-replied",
            json!({"thread": id, "comment": {"author": "Autumn", "agent": false, "text": "Thanks"}}),
        );
        assert_eq!(folded.ask("threads", json!({}))[0]["unread"], false);
    }

    #[test]
    fn every_thread_is_listed_once_in_the_order_it_started() {
        let mut folded = mozaic_fold::folded!(Threads, crate::mozaic_threads).on(PACKAGE);
        for (subject, thread) in [
            ("mozaic:file|/a.rs", "t1"),
            ("a|file:1|e1", "t2"),
            ("mozaic:file|/a.rs", "t1"),
        ] {
            folded.fold(
                "thread-listed",
                json!({"listing": {"subject": subject, "thread": thread, "quote": "words", "place": "/a.rs:4"}}),
            );
        }
        let listed = folded.ask("listings", json!({}));
        assert_eq!(listed.as_array().unwrap().len(), 2);
        assert_eq!(listed[0]["subject"], "mozaic:file|/a.rs");
        assert_eq!(listed[0]["thread"], "t1");
        assert_eq!(listed[1]["subject"], "a|file:1|e1");
        assert_eq!(listed[1]["place"], "/a.rs:4");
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
