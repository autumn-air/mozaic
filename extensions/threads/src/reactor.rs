use std::collections::HashMap;
use std::time::Duration;

use mozaic_agent::{
    AskInThread, LinkTerminal as AgentLinkTerminal, Prompted, ThreadAnswered, ThreadQuestion,
    ThreadTarget as AgentThreadTarget,
};
use mozaic_attention::{Action, Clear, Raise, Severity};
use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event, WitResult};
use mozaic_workspace::Workspaces;

use crate::mozaic_threads::{
    AgentsOffered, AnchorThread, AnchorThreadReply, AskAgain, AskAgainReply, ClaudeTarget,
    ClaudeTargetReply, Comment, Delivery, LinkTerminal, LinkTerminalReply, Listing, PanelOf,
    Reactor, ReopenThread, ReopenThreadReply, ReplyThread, ReplyThreadReply, ResolveThread,
    ResolveThreadReply, SeeThread, SeeThreadReply, Settings, StartThread, StartThreadReply, Thread,
    ThreadAnchored, ThreadAsked, ThreadAskingAgain, ThreadDelivered, ThreadListed, ThreadPlaced,
    ThreadReopened, ThreadReplied, ThreadResolved, ThreadSeen, ThreadStarted, ThreadUnsent,
    Threads as AllThreads, Unsent, UnsentComment,
};
use crate::subjects::{STREAM, place_of, quote_of, stream_of, subject_of, subject_of_stream};

const NOTHING_TO_QUOTE: &str = "Select some words, or right-click a line, to start a thread on";
const EMPTY: &str = "A comment needs some words";
const STARTED: &str = "Thread started";
const AGENT_WITHIN: Duration = Duration::from_secs(10);
const ATTENTION: &str = mozaic_attention::PACKAGE;
const WINDOW: &str = "mozaic:window";
const SHOW_THREAD: &str = "mozaic:window/show-thread";

struct Asking {
    panel: String,
    place: String,
    anchor: Option<String>,
}

#[derive(Default)]
pub struct Threads {
    asking: HashMap<String, Asking>,
    anchors: HashMap<String, String>,
}

fn settings() -> Settings {
    mozaic_reactor::settings_or(Settings::defaults)
}

fn said(text: &str) -> Result<&str, String> {
    match text.trim() {
        "" => Err(EMPTY.to_owned()),
        said => Ok(said),
    }
}

fn anchor_key(panel: &str, quote: &str) -> String {
    format!("{panel}\n{quote}")
}

fn signal_key(thread: &str) -> String {
    format!("thread-{thread}")
}

fn delivery_of(went: Prompted) -> Delivery {
    match went {
        Prompted::Started => Delivery::Started,
        Prompted::Steered => Delivery::Steered,
        Prompted::Queued => Delivery::Queued,
    }
}

fn thread_on(stream: &str, id: &str) -> Option<Thread> {
    mozaic_reactor::query(stream, &AllThreads {})
        .ok()?
        .into_iter()
        .find(|thread| thread.id == id)
}

async fn put(question: ThreadQuestion, near: Option<String>, to: Option<String>) {
    let place = question.place.clone();
    let (thread, strm) = (question.thread.clone(), question.strm.clone());
    let unsent = ThreadUnsent {
        thread: thread.clone(),
        author: question.author.clone(),
        text: question.text.clone(),
        place: place.clone(),
        reply: question.reply,
        to: to.clone(),
        reason: String::new(),
    };
    let on = near.clone().or_else(|| to.clone()).unwrap_or_default();
    let asked = mozaic_reactor::request(&on, &AskInThread { question, near, to }).await;
    let agent = match asked {
        Ok(WitResult::Ok { value }) => value,
        Ok(WitResult::Err { value }) | Err(value) => {
            let fact = ThreadUnsent {
                reason: value,
                ..unsent
            };
            if let Err(reason) = mozaic_reactor::emit(&strm, &fact, None) {
                eprintln!("couldn't note that no agent got thread {thread}: {reason}");
            }
            return;
        }
    };
    let asked = ThreadAsked {
        thread: thread.clone(),
        terminal: agent.terminal,
        name: agent.name,
        place,
    };
    if let Err(reason) = mozaic_reactor::emit(&strm, &asked, None) {
        eprintln!("couldn't note who answers: {reason}");
    }
    let delivered = ThreadDelivered {
        thread,
        delivery: delivery_of(agent.went),
    };
    if let Err(reason) = mozaic_reactor::emit(&strm, &delivered, None) {
        eprintln!("couldn't note where the comment went: {reason}");
    }
}

fn put_again(thread: String, strm: String, unsent: UnsentComment) {
    let near = mozaic_reactor::query(
        &strm,
        &PanelOf {
            thread: thread.clone(),
        },
    )
    .ok()
    .flatten()
    .filter(|_| unsent.to.is_none());
    let Some(held) = thread_on(&strm, &thread) else {
        return;
    };
    let question = ThreadQuestion {
        thread,
        strm,
        author: unsent.author,
        place: unsent.place,
        quote: held.quote,
        text: unsent.text,
        reply: unsent.reply,
    };
    mozaic_reactor::spawn(put(question, near, unsent.to));
}

fn listed(thread: &str, stream: &str, quote: &str, place: &str) {
    let fact = ThreadListed {
        listing: Listing {
            subject: subject_of_stream(stream).to_owned(),
            thread: thread.to_owned(),
            quote: quote.to_owned(),
            place: place.to_owned(),
        },
    };
    if let Err(reason) = mozaic_reactor::emit(crate::mozaic_threads::PACKAGE, &fact, Some(thread)) {
        eprintln!("couldn't list thread {thread}: {reason}");
    }
}

fn workspace_of(thread: &str, strm: &str) -> Option<String> {
    let asked = PanelOf {
        thread: thread.to_owned(),
    };
    let panel = mozaic_reactor::query(strm, &asked).ok().flatten()?;
    mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {})
        .ok()?
        .into_iter()
        .find(|workspace| workspace.panels.iter().any(|each| each.panel == panel))
        .map(|workspace| workspace.workspace)
}

fn answer_signal(
    thread: &str,
    strm: &str,
    name: &str,
    quote: &str,
    workspace: Option<String>,
) -> Raise {
    Raise {
        key: signal_key(thread),
        severity: Severity::Info,
        title: format!("{name} answered your thread on “{quote}”"),
        detail: None,
        panel: None,
        workspace,
        actions: vec![Action {
            label: "Open".to_owned(),
            strm: WINDOW.to_owned(),
            request: SHOW_THREAD.to_owned(),
            payload: serde_json::json!({ "thread": thread, "strm": strm }).to_string(),
            emphasis: None,
        }],
    }
}

async fn announce(thread: String, strm: String, name: String, quote: String) {
    let workspace = workspace_of(&thread, &strm);
    let raise = answer_signal(&thread, &strm, &name, &quote, workspace);
    drop(mozaic_reactor::request(ATTENTION, &raise).await);
}

async fn forget(thread: String) {
    let clear = Clear {
        key: signal_key(&thread),
    };
    drop(mozaic_reactor::request(ATTENTION, &clear).await);
}

impl Restarted for Threads {}

impl Reactor for Threads {
    fn start_thread(
        &mut self,
        event: Event<StartThread>,
    ) -> Result<Answer<StartThreadReply>, String> {
        let StartThread { selection, text } = &event.payload;
        let started = quote_of(selection)
            .ok_or_else(|| NOTHING_TO_QUOTE.to_owned())
            .and_then(|quote| {
                let text = said(text)?.to_owned();
                let anchor = self
                    .anchors
                    .remove(&anchor_key(&selection.panel, quote.trim()));
                let fact = ThreadStarted {
                    quote,
                    line: selection.first_line,
                    author: settings().your_name,
                    text,
                };
                self.asking.insert(
                    event.id.clone(),
                    Asking {
                        panel: selection.panel.clone(),
                        place: place_of(selection),
                        anchor,
                    },
                );
                mozaic_reactor::emit(&stream_of(&subject_of(selection)), &fact, Some(&event.id))
            })
            .map(|()| STARTED.to_owned());
        Ok(Answer::Now(WitResult::from(started)))
    }

    fn anchor_thread(
        &mut self,
        event: Event<AnchorThread>,
    ) -> Result<Answer<AnchorThreadReply>, String> {
        let AnchorThread {
            panel,
            quote,
            anchor,
        } = event.payload;
        self.anchors
            .insert(anchor_key(&panel, quote.trim()), anchor);
        Ok(Answer::Now(WitResult::Ok { value: () }))
    }

    fn thread_started(&mut self, event: Event<ThreadStarted>) -> Result<(), String> {
        let asking = event
            .caused_by
            .as_deref()
            .and_then(|request| self.asking.remove(request));
        let place = asking.as_ref().map_or("", |asking| asking.place.as_str());
        listed(&event.id, &event.stream, &event.payload.quote, place);
        let Some(asking) = asking else {
            return Ok(());
        };
        let placed = ThreadPlaced {
            thread: event.id.clone(),
            panel: asking.panel.clone(),
        };
        if let Err(reason) = mozaic_reactor::emit(&event.stream, &placed, Some(&event.id)) {
            eprintln!("couldn't note where thread {} is: {reason}", event.id);
        }
        if let Some(anchor) = asking.anchor.clone() {
            let fact = ThreadAnchored {
                thread: event.id.clone(),
                anchor,
            };
            if let Err(reason) = mozaic_reactor::emit(&event.stream, &fact, Some(&event.id)) {
                eprintln!("couldn't tie thread {} to its block: {reason}", event.id);
            }
        }
        let ThreadStarted {
            quote,
            author,
            text,
            ..
        } = event.payload;
        let question = ThreadQuestion {
            thread: event.id,
            strm: event.stream,
            author,
            place: asking.place,
            quote,
            text,
            reply: false,
        };
        mozaic_reactor::spawn(put(question, Some(asking.panel), None));
        Ok(())
    }

    fn reply_thread(
        &mut self,
        event: Event<ReplyThread>,
    ) -> Result<Answer<ReplyThreadReply>, String> {
        let ReplyThread { thread, text } = &event.payload;
        let replied = said(text).and_then(|text| {
            let author = settings().your_name;
            let fact = ThreadReplied {
                thread: thread.clone(),
                comment: Comment {
                    author: author.clone(),
                    agent: false,
                    text: text.to_owned(),
                },
            };
            mozaic_reactor::emit(&event.stream, &fact, Some(&event.id))?;
            if let Some(held) = thread_on(&event.stream, thread)
                && let Some(terminal) = held.agent
            {
                let question = ThreadQuestion {
                    thread: held.id,
                    strm: event.stream.clone(),
                    author,
                    place: held.place.unwrap_or_default(),
                    quote: held.quote,
                    text: text.to_owned(),
                    reply: true,
                };
                mozaic_reactor::spawn(put(question, None, Some(terminal)));
            }
            Ok(())
        });
        Ok(Answer::Now(WitResult::from(replied)))
    }

    fn ask_again(&mut self, event: Event<AskAgain>) -> Result<Answer<AskAgainReply>, String> {
        let AskAgain { thread } = event.payload;
        let asked = Unsent {
            thread: thread.clone(),
        };
        if let Some(unsent) = mozaic_reactor::query(&event.stream, &asked)? {
            let fact = ThreadAskingAgain {
                thread: thread.clone(),
            };
            mozaic_reactor::emit(&event.stream, &fact, Some(&event.id))?;
            put_again(thread, event.stream, unsent);
        }
        Ok(Answer::Now(WitResult::Ok { value: () }))
    }

    fn thread_answered(&mut self, event: Event<ThreadAnswered>) -> Result<(), String> {
        let ThreadAnswered {
            thread,
            strm,
            name,
            text,
        } = event.payload;
        if !strm.starts_with(STREAM) {
            return Ok(());
        }
        let quote = thread_on(&strm, &thread).map(|held| held.quote);
        let replied = ThreadReplied {
            thread: thread.clone(),
            comment: Comment {
                author: name.clone(),
                agent: true,
                text,
            },
        };
        mozaic_reactor::emit(&strm, &replied, Some(&event.id))?;
        if settings().inbox {
            mozaic_reactor::spawn(announce(thread, strm, name, quote.unwrap_or_default()));
        }
        Ok(())
    }

    fn see_thread(&mut self, event: Event<SeeThread>) -> Result<Answer<SeeThreadReply>, String> {
        let SeeThread { thread } = event.payload;
        let seen = ThreadSeen {
            thread: thread.clone(),
        };
        let noted = mozaic_reactor::emit(&event.stream, &seen, Some(&event.id));
        mozaic_reactor::spawn(forget(thread));
        Ok(Answer::Now(WitResult::from(noted)))
    }

    fn claude_target(
        &mut self,
        event: Event<ClaudeTarget>,
    ) -> Result<Answer<ClaudeTargetReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let everyone = matches!(settings().agents, AgentsOffered::EveryAgent);
        mozaic_reactor::spawn(async move {
            let asked = AgentThreadTarget {
                panel: payload.panel,
                everyone,
            };
            let answer = match mozaic_reactor::request(&stream, &asked).await {
                Ok(answer) => answer,
                Err(value) => WitResult::Err { value },
            };
            if let Err(reason) = mozaic_reactor::reply::<ClaudeTarget>(&id, &answer) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(AGENT_WITHIN))
    }

    fn link_terminal(
        &mut self,
        event: Event<LinkTerminal>,
    ) -> Result<Answer<LinkTerminalReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        mozaic_reactor::spawn(async move {
            let linked = AgentLinkTerminal {
                panel: payload.panel,
                terminal: payload.terminal,
            };
            let answer = match mozaic_reactor::request(&stream, &linked).await {
                Ok(answer) => answer,
                Err(value) => WitResult::Err { value },
            };
            if let Err(reason) = mozaic_reactor::reply::<LinkTerminal>(&id, &answer) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(AGENT_WITHIN))
    }

    fn resolve_thread(
        &mut self,
        event: Event<ResolveThread>,
    ) -> Result<Answer<ResolveThreadReply>, String> {
        let ResolveThread { thread } = &event.payload;
        let fact = ThreadResolved {
            thread: thread.clone(),
        };
        let resolved = mozaic_reactor::emit(&event.stream, &fact, Some(&event.id));
        Ok(Answer::Now(WitResult::from(resolved)))
    }

    fn reopen_thread(
        &mut self,
        event: Event<ReopenThread>,
    ) -> Result<Answer<ReopenThreadReply>, String> {
        let ReopenThread { thread } = &event.payload;
        let fact = ThreadReopened {
            thread: thread.clone(),
        };
        let reopened = mozaic_reactor::emit(&event.stream, &fact, Some(&event.id));
        Ok(Answer::Now(WitResult::from(reopened)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_comment_went_is_what_the_agent_did_with_it() {
        assert_eq!(delivery_of(Prompted::Started), Delivery::Started);
        assert_eq!(delivery_of(Prompted::Steered), Delivery::Steered);
        assert_eq!(delivery_of(Prompted::Queued), Delivery::Queued);
    }

    #[test]
    fn an_answered_threads_inbox_line_opens_that_thread() {
        let signal = answer_signal(
            "t1",
            "thread:mozaic:file|/a.ts",
            "Claude",
            "skip voided lines",
            Some("w1".to_owned()),
        );
        assert_eq!(signal.workspace.as_deref(), Some("w1"));
        assert_eq!(signal.key, "thread-t1");
        assert_eq!(
            signal.title,
            "Claude answered your thread on “skip voided lines”"
        );
        let [open] = signal.actions.as_slice() else {
            panic!("one action opens the thread");
        };
        assert_eq!(open.label, "Open");
        assert_eq!(open.request, "mozaic:window/show-thread");
        assert_eq!(
            open.payload,
            r#"{"strm":"thread:mozaic:file|/a.ts","thread":"t1"}"#
        );
    }
}
