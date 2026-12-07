use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event, WitResult};

use crate::mozaic_threads::{
    Comment, Reactor, ReopenThread, ReopenThreadReply, ReplyThread, ReplyThreadReply,
    ResolveThread, ResolveThreadReply, Settings, StartThread, StartThreadReply, ThreadReopened,
    ThreadReplied, ThreadResolved, ThreadStarted,
};
use crate::subjects::{quote_of, stream_of, subject_of};

const NOTHING_TO_QUOTE: &str = "Select some words, or right-click a line, to start a thread on";
const EMPTY: &str = "A comment needs some words";
const STARTED: &str = "Thread started";

#[derive(Default)]
pub struct Threads;

fn author() -> String {
    mozaic_reactor::settings_or(Settings::defaults).your_name
}

fn said(text: &str) -> Result<&str, String> {
    match text.trim() {
        "" => Err(EMPTY.to_owned()),
        said => Ok(said),
    }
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
                let fact = ThreadStarted {
                    quote,
                    line: selection.first_line,
                    author: author(),
                    text,
                };
                mozaic_reactor::emit(&stream_of(&subject_of(selection)), &fact, Some(&event.id))
            })
            .map(|()| STARTED.to_owned());
        Ok(Answer::Now(WitResult::from(started)))
    }

    fn reply_thread(
        &mut self,
        event: Event<ReplyThread>,
    ) -> Result<Answer<ReplyThreadReply>, String> {
        let ReplyThread { thread, text } = &event.payload;
        let replied = said(text).and_then(|text| {
            let fact = ThreadReplied {
                thread: thread.clone(),
                comment: Comment {
                    author: author(),
                    agent: false,
                    text: text.to_owned(),
                },
            };
            mozaic_reactor::emit(&event.stream, &fact, Some(&event.id))
        });
        Ok(Answer::Now(WitResult::from(replied)))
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
