use std::time::Duration;

use mozaic_agent::ThreadAnswered;
use mozaic_attention::Signals;
use mozaic_test::{Rig, until_within};
use mozaic_threads::{
    AnchorThread, AskAgain, Listings, PACKAGE, ReplyThread, ResolveThread, StartThread,
    ThreadAnchored, ThreadListed, ThreadStarted, ThreadUnsent, Threads, Unsent,
};
use mozaic_ui::Selection;
use mozaic_wit_json::WitResult;
use mozaic_workspace::{AddPanel, CreateWorkspace};

fn selection(text: &str) -> Selection {
    Selection {
        panel: "file:1".to_owned(),
        path: Some("/a.rs".to_owned()),
        first_line: Some(4),
        last_line: Some(4),
        text: text.to_owned(),
        url: None,
        title: None,
        entry: None,
        about: Some("mozaic:file".to_owned()),
        key: Some("mozaic:file|/a.rs".to_owned()),
        picture: None,
    }
}

const STREAM: &str = "thread:mozaic:file|/a.rs";

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_thread_starts_on_what_the_panel_shows_and_collects_replies() {
    let rig = Rig::new(&["extensions/threads"]);
    let noted = rig.request(
        "file:1",
        &AnchorThread {
            panel: "file:1".to_owned(),
            quote: "resolve_path".to_owned(),
            anchor: "{\"at\":2}".to_owned(),
        },
    );
    assert!(matches!(noted, WitResult::Ok { .. }));
    let started = rig.request(
        "file:1",
        &StartThread {
            selection: selection("resolve_path"),
            text: "Why this order?".to_owned(),
        },
    );
    assert!(matches!(started, WitResult::Ok { .. }));
    let fact: ThreadStarted = rig.wait_for(STREAM, |_| true);
    assert_eq!(fact.quote, "resolve_path");
    assert_eq!(fact.line, Some(4));
    assert_eq!(fact.author, "You");
    let threads = rig.query(STREAM, &Threads {});
    assert_eq!(threads.len(), 1);
    let id = threads[0].id.clone();
    let anchored: ThreadAnchored = rig.wait_for(STREAM, |_| true);
    assert_eq!(anchored.thread, id);
    assert_eq!(
        rig.query(STREAM, &Threads {})[0].anchor.as_deref(),
        Some("{\"at\":2}")
    );
    let listed: ThreadListed = rig.wait_for(PACKAGE, |_| true);
    assert_eq!(listed.listing.thread, id);
    assert_eq!(listed.listing.subject, "mozaic:file|/a.rs");
    assert_eq!(listed.listing.quote, "resolve_path");
    assert_eq!(listed.listing.place, "/a.rs:4");
    assert_eq!(rig.query(PACKAGE, &Listings {}).len(), 1);
    let replied = rig.request(
        STREAM,
        &ReplyThread {
            thread: id.clone(),
            text: "Thanks".to_owned(),
        },
    );
    assert!(matches!(replied, WitResult::Ok { .. }));
    rig.request(STREAM, &ResolveThread { thread: id });
    let threads = rig.query(STREAM, &Threads {});
    assert_eq!(threads[0].comments.len(), 2);
    assert!(threads[0].resolved);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_comment_no_agent_takes_is_noted_and_asking_again_puts_it_once() {
    let rig = Rig::new(&["extensions/threads"]);
    rig.request(
        "file:1",
        &StartThread {
            selection: selection("resolve_path"),
            text: "Why this order?".to_owned(),
        },
    );
    let first: ThreadUnsent = rig.wait_for(STREAM, |_| true);
    assert_eq!(first.text, "Why this order?");
    assert!(!first.reason.is_empty());
    let thread = first.thread.clone();
    for _ in 0..2 {
        let asked = rig.request(
            STREAM,
            &AskAgain {
                thread: thread.clone(),
            },
        );
        assert!(matches!(asked, WitResult::Ok { .. }));
    }
    let noted = until_within(Duration::from_secs(10), "the second try to fail", || {
        rig.query(
            STREAM,
            &Unsent {
                thread: thread.clone(),
            },
        )
    });
    assert_eq!(noted.text, "Why this order?");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn nothing_to_quote_or_no_words_is_refused() {
    let rig = Rig::new(&["extensions/threads"]);
    let mut bare = selection("");
    bare.title = None;
    let refused = rig.request(
        "file:1",
        &StartThread {
            selection: bare,
            text: "Hello".to_owned(),
        },
    );
    assert!(matches!(refused, WitResult::Err { .. }));
    let empty = rig.request(
        "file:1",
        &StartThread {
            selection: selection("x"),
            text: "  ".to_owned(),
        },
    );
    assert!(matches!(empty, WitResult::Err { .. }));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn an_answered_thread_puts_a_line_in_the_inbox_unless_you_turn_that_off() {
    let rig = Rig::new(&[
        "extensions/terminal",
        "extensions/agent",
        "extensions/threads",
        "extensions/attention",
    ]);
    let started = rig.request(
        "file:1",
        &StartThread {
            selection: selection("resolve_path"),
            text: "Why this order?".to_owned(),
        },
    );
    assert!(matches!(started, WitResult::Ok { .. }));
    let thread = rig.query(STREAM, &Threads {})[0].id.clone();
    rig.log(
        "mozaic:agent",
        &ThreadAnswered {
            thread,
            strm: STREAM.to_owned(),
            name: "Claude".to_owned(),
            text: "So the root wins.".to_owned(),
        },
    );
    let titles = until_within(Duration::from_secs(10), "the answer's line", || {
        let titles: Vec<String> = rig
            .query("mozaic:attention", &Signals {})
            .into_iter()
            .map(|signal| signal.title)
            .collect();
        (!titles.is_empty()).then_some(titles)
    });
    assert!(titles[0].contains("Claude"), "{titles:?}");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn an_answers_line_is_in_the_threads_panels_workspace_and_still_opens_the_thread() {
    let rig = Rig::new(&[
        "extensions/terminal",
        "extensions/workspace",
        "extensions/agent",
        "extensions/threads",
        "extensions/attention",
    ]);
    let WitResult::Ok { value: workspace } = rig.request(
        "mozaic:workspace",
        &CreateWorkspace {
            name: "Acme".to_owned(),
            glyph: None,
            color: None,
        },
    ) else {
        panic!("a workspace is made");
    };
    rig.request(
        "mozaic:workspace",
        &AddPanel {
            workspace: workspace.clone(),
            panel: "file:1".to_owned(),
            kind: "mozaic:file".to_owned(),
        },
    );
    rig.request(
        "file:1",
        &StartThread {
            selection: selection("resolve_path"),
            text: "Why this order?".to_owned(),
        },
    );
    let thread = rig.query(STREAM, &Threads {})[0].id.clone();
    rig.log(
        "mozaic:agent",
        &ThreadAnswered {
            thread,
            strm: STREAM.to_owned(),
            name: "Claude".to_owned(),
            text: "So the root wins.".to_owned(),
        },
    );
    let signal = until_within(Duration::from_secs(10), "the answer's line", || {
        rig.query("mozaic:attention", &Signals {})
            .into_iter()
            .next()
    });
    assert_eq!(signal.workspace, Some(workspace));
    assert_eq!(signal.panel, None);
    assert_eq!(signal.actions[0].request, "mozaic:window/show-thread");
}
