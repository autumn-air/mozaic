use mozaic_ui::{
    Action, Block, Bulk, Does, Emphasis, EmptyState, Entry, Grouping, Here, Item, ListEntry,
    Listing, Row, SectionHeading, Sent, Tone,
};
use mozaic_wit_json::{Event, U64};
use serde::{Deserialize, Serialize};

use crate::kept::{collected, row_of};
use crate::mozaic_attention::{
    Action as Answered, Fold, InboxReply, PACKAGE, Raise, Severity, Signal, SignalCleared,
    SignalRaised, SignalRestored, SignalsReply, Upcasters, WaitingInReply, WaitingReply, v0_1_0,
    v0_2_0,
};

const NOTHING_NEEDS_YOU: &str = "Nothing needs you";
const INBOX_DETAIL: &str =
    "A question from Claude, or a build or test that failed, waits here until you answer it.";
const INBOX_ICON: &str = "bell";
const INBOX_TITLE: &str = "Inbox";

fn clear_label(notices: usize) -> String {
    match notices {
        1 => "Clear 1 notice".to_owned(),
        many => format!("Clear {many} notices"),
    }
}
const OPEN: &str = "Open";
const DISMISS: &str = "Dismiss";
const ROWS: &str = "rows";
const DECLINES: [&str; 3] = ["Reject", "Deny", "Keep"];
const SHOW_PANEL: &str = "mozaic:window/show-panel";
const WINDOW: &str = "mozaic:window";
const WINDOW_PREFIX: &str = "mozaic:window/";
const SHOW_APP: &str = "mozaic:window/show-app";
const INBOX_APP: &str = "mozaic:attention/inbox";
const OPEN_THE_INBOX: &str = "Open the Inbox";

fn source_name(source: &str) -> String {
    let package = source.rsplit([':', '/']).next().unwrap_or(source);
    match package {
        "agent" => "Claude".to_owned(),
        "tune" => "Tune-ups".to_owned(),
        "threads" => "Thread".to_owned(),
        _ => {
            let words = package.replace('-', " ");
            let mut letters = words.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect())
                .unwrap_or(words)
        }
    }
}

fn rank(signal: &&Signal) -> u8 {
    match signal.severity {
        Severity::Bad => 0,
        Severity::Warn => 1,
        Severity::Info => 2,
        Severity::Ok => 3,
    }
}

const WAITING_ON_YOU: &str = "Waiting on you";
const FAILED: &str = "Failed";
const FOR_YOU_TO_KNOW: &str = "For you to know";

fn group_of(severity: &Severity) -> &'static str {
    match severity {
        Severity::Warn => WAITING_ON_YOU,
        Severity::Bad => FAILED,
        Severity::Info | Severity::Ok => FOR_YOU_TO_KNOW,
    }
}

fn group_rank(signal: &&Signal) -> u8 {
    match signal.severity {
        Severity::Warn => 0,
        Severity::Bad => 1,
        Severity::Info | Severity::Ok => 2,
    }
}

fn tone(severity: &Severity) -> Tone {
    match severity {
        Severity::Bad => Tone::Bad,
        Severity::Warn => Tone::Warn,
        Severity::Info => Tone::Info,
        Severity::Ok => Tone::Ok,
    }
}

fn button(label: &str, request: &str, payload: String, strm: Option<String>) -> Action {
    Action {
        label: label.to_owned(),
        request: request.to_owned(),
        payload,
        strm,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn dismissing(label: &str, rows: Vec<String>) -> Action {
    Action {
        emphasis: Some(Emphasis::Quiet),
        ..button(
            label,
            &format!("{PACKAGE}/dismiss-rows"),
            serde_json::json!({ ROWS: rows }).to_string(),
            None,
        )
    }
}

fn declines(label: &str) -> bool {
    DECLINES.iter().any(|word| label.starts_with(word))
}

fn emphasis(
    own: Option<Emphasis>,
    label: &str,
    first: bool,
    asks_approval: bool,
) -> Option<Emphasis> {
    if own.is_some() {
        own
    } else if declines(label) {
        Some(Emphasis::Quiet)
    } else if first && asks_approval {
        Some(Emphasis::Primary)
    } else {
        None
    }
}

fn opens(signal: &Signal) -> Option<Action> {
    let own = signal
        .actions
        .iter()
        .find(|action| action.label == OPEN)
        .map(|action| {
            button(
                &signal.title,
                &action.request,
                action.payload.clone(),
                Some(action.strm.clone()),
            )
        });
    own.or_else(|| {
        signal.panel.as_ref().map(|panel| {
            button(
                &signal.title,
                SHOW_PANEL,
                serde_json::json!({ "panel": panel }).to_string(),
                Some(WINDOW.to_owned()),
            )
        })
    })
}

fn entry(signal: &Signal) -> ListEntry {
    let row = Row {
        tone: Some(tone(&signal.severity)),
        label: signal.title.clone(),
        detail: Some(
            signal
                .detail
                .clone()
                .unwrap_or_else(|| source_name(&signal.source)),
        ),
        panel: signal.panel.clone(),
        at: Some(signal.raised_at),
    };
    let answers: Vec<&Answered> = signal
        .actions
        .iter()
        .filter(|action| action.label != OPEN)
        .collect();
    let asks_approval = answers.iter().any(|action| declines(&action.label));
    let actions = answers.iter().enumerate().map(|(at, action)| Action {
        emphasis: emphasis(action.emphasis, &action.label, at == 0, asks_approval),
        ..button(
            &action.label,
            &action.request,
            action.payload.clone(),
            Some(action.strm.clone()),
        )
    });
    let row_id = row_of(&signal.source, &signal.key);
    let dismiss = dismissing(DISMISS, vec![row_id.clone()]);
    ListEntry {
        row,
        actions: actions.chain([dismiss]).collect(),
        key: Some(row_id),
        glyph: None,
        color: None,
        current: false,
        open: opens(signal),
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: None,
        controls: Vec::new(),
        badges: Vec::new(),
        edge: Some(tone(&signal.severity)),
        tags: Vec::new(),
        group: Some(group_of(&signal.severity).to_owned()),
        mark: None,
        hint: None,
        detail_lines: None,
        unfold: None,
    }
}

fn window_request(request: &str, payload: String) -> Does {
    Does::Request(Sent {
        request: request.to_owned(),
        payload,
    })
}

fn opening(signal: &Signal) -> Entry {
    let own = signal
        .actions
        .iter()
        .find(|action| action.label == OPEN && action.request.starts_with(WINDOW_PREFIX));
    let does = match (own, &signal.panel) {
        (Some(action), _) => window_request(&action.request, action.payload.clone()),
        (None, Some(panel)) => Does::Panel {
            value: panel.clone(),
        },
        (None, None) => open_the_inbox(),
    };
    Entry {
        label: signal.title.clone(),
        description: None,
        current: false,
        does,
        fold: None,
        shortcut: None,
    }
}

fn open_the_inbox() -> Does {
    window_request(
        SHOW_APP,
        serde_json::json!({ "app": INBOX_APP }).to_string(),
    )
}

fn to_the_inbox() -> Entry {
    Entry {
        label: OPEN_THE_INBOX.to_owned(),
        description: None,
        current: false,
        does: open_the_inbox(),
        fold: None,
        shortcut: None,
    }
}

const PUT_BACK_AT_MOST: usize = 200;

#[derive(Default, Serialize, Deserialize)]
pub struct Signals {
    signals: Vec<Signal>,
    #[serde(default)]
    gone: Vec<Signal>,
}

fn taken(held: &mut Vec<Signal>, source: &str, key: &str) -> Option<Signal> {
    let at = held
        .iter()
        .position(|signal| signal.source == source && signal.key == key)?;
    Some(held.remove(at))
}

impl Signals {
    fn forget(&mut self, source: &str, key: &str) {
        taken(&mut self.signals, source, key);
        taken(&mut self.gone, source, key);
    }

    fn keep_for_undo(&mut self, signal: Signal) {
        self.gone.push(signal);
        let over = self.gone.len().saturating_sub(PUT_BACK_AT_MOST);
        self.gone.drain(..over);
    }
}

impl Fold for Signals {
    fn signal_raised(&mut self, event: Event<SignalRaised>) -> Result<(), String> {
        let raised = event.payload;
        self.forget(&raised.source, &raised.key);
        if !collected(&raised.severity) {
            return Ok(());
        }
        self.signals.push(Signal {
            source: raised.source,
            key: raised.key,
            severity: raised.severity,
            title: raised.title,
            detail: raised.detail,
            panel: raised.panel,
            workspace: raised.workspace,
            actions: raised.actions,
            raised_at: U64(event.ts),
        });
        Ok(())
    }

    fn signal_cleared(&mut self, event: Event<SignalCleared>) -> Result<(), String> {
        let SignalCleared { source, key } = event.payload;
        match taken(&mut self.signals, &source, &key) {
            Some(signal) => self.keep_for_undo(signal),
            None => self.forget(&source, &key),
        }
        Ok(())
    }

    fn signal_restored(&mut self, event: Event<SignalRestored>) -> Result<(), String> {
        let SignalRestored { source, key } = event.payload;
        if let Some(signal) = taken(&mut self.gone, &source, &key) {
            let at = self
                .signals
                .partition_point(|held| held.raised_at.0 <= signal.raised_at.0);
            self.signals.insert(at, signal);
        }
        Ok(())
    }

    fn signals(&self) -> SignalsReply {
        self.signals.clone()
    }

    fn inbox(&self) -> InboxReply {
        let mut waiting: Vec<&Signal> = self.signals.iter().collect();
        waiting.sort_by_key(group_rank);
        if waiting.is_empty() {
            return vec![Block::Empty(EmptyState {
                icon: Some(INBOX_ICON.to_owned()),
                title: NOTHING_NEEDS_YOU.to_owned(),
                detail: Some(INBOX_DETAIL.to_owned()),
                action: None,
            })];
        }
        let notices = waiting
            .iter()
            .filter(|signal| signal.severity == Severity::Info)
            .count();
        let clearing = (notices > 0).then(|| {
            let rows = waiting
                .iter()
                .filter(|signal| signal.severity == Severity::Info)
                .map(|signal| row_of(&signal.source, &signal.key))
                .collect();
            dismissing(&clear_label(notices), rows)
        });
        let heading = Block::Section(SectionHeading {
            rename: None,
            title: INBOX_TITLE.to_owned(),
            count: Some(waiting.len().to_string()),
            folds: None,
            closed: None,
            sort: None,
            actions: clearing.into_iter().collect(),
            priority: None,
            remember: None,
            check: None,
        });
        let tickable = (waiting.len() > 1).then(|| Bulk {
            actions: vec![button(
                DISMISS,
                &format!("{PACKAGE}/dismiss-rows"),
                "{}".to_owned(),
                None,
            )],
            field: ROWS.to_owned(),
            on_request: Some(true),
        });
        vec![
            heading,
            Block::Listing(Listing {
                selectable: tickable,
                entries: waiting.into_iter().map(entry).collect(),
                grouping: Grouping::ByGroup,
                fold_in_front: false,
                empty: Some(NOTHING_NEEDS_YOU.to_owned()),
                reorder: None,
                stacked: None,
                fold_groups: None,
            }),
        ]
    }

    fn waiting(&self) -> WaitingReply {
        let waiting = self.signals.len();
        u32::try_from(waiting).unwrap_or(u32::MAX)
    }

    fn waiting_in(&self, here: Here) -> WaitingInReply {
        let inside = |signal: &&Signal| {
            signal
                .panel
                .as_ref()
                .is_some_and(|panel| here.panels.iter().any(|held| &held.panel == panel))
                || (signal.workspace.is_some() && signal.workspace == here.workspace)
        };
        let mut waiting: Vec<&Signal> = self.signals.iter().filter(inside).collect();
        waiting.sort_by_key(rank);
        let worst = waiting.first()?;
        Some(Item {
            text: waiting.len().to_string(),
            detail: Some(format!("{} waiting", waiting.len())),
            tone: Some(tone(&worst.severity)),
            menu: waiting
                .iter()
                .map(|signal| opening(signal))
                .chain([to_the_inbox()])
                .collect(),
            more: None,
            popover: None,
            placing: None,
        })
    }
}

fn answered(old: v0_1_0::Action) -> v0_2_0::Action {
    v0_2_0::Action {
        label: old.label,
        strm: old.strm,
        request: old.request,
        payload: old.payload,
    }
}

fn answered_0_2_0(old: v0_2_0::Action) -> Answered {
    Answered {
        label: old.label,
        strm: old.strm,
        request: old.request,
        payload: old.payload,
        emphasis: None,
    }
}

fn severity_of_0_2_0(old: v0_2_0::Severity) -> Severity {
    match old {
        v0_2_0::Severity::Bad => Severity::Bad,
        v0_2_0::Severity::Warn => Severity::Warn,
        v0_2_0::Severity::Info => Severity::Info,
        v0_2_0::Severity::Ok => Severity::Ok,
    }
}

fn severity_of(old: v0_1_0::Severity) -> v0_2_0::Severity {
    match old {
        v0_1_0::Severity::Bad => v0_2_0::Severity::Bad,
        v0_1_0::Severity::Warn => v0_2_0::Severity::Warn,
        v0_1_0::Severity::Info => v0_2_0::Severity::Info,
        v0_1_0::Severity::Ok => v0_2_0::Severity::Ok,
    }
}

impl Upcasters for Signals {
    fn raise_0_1_0(old: v0_1_0::Raise) -> v0_2_0::Raise {
        v0_2_0::Raise {
            key: old.key,
            severity: severity_of(old.severity),
            title: old.title,
            detail: None,
            panel: old.panel,
            workspace: old.workspace,
            actions: old.actions.into_iter().map(answered).collect(),
        }
    }

    fn signal_raised_0_1_0(old: v0_1_0::SignalRaised) -> v0_2_0::SignalRaised {
        v0_2_0::SignalRaised {
            source: old.source,
            key: old.key,
            severity: severity_of(old.severity),
            title: old.title,
            detail: None,
            panel: old.panel,
            workspace: old.workspace,
            actions: old.actions.into_iter().map(answered).collect(),
        }
    }

    fn raise_0_2_0(old: v0_2_0::Raise) -> Raise {
        Raise {
            key: old.key,
            severity: severity_of_0_2_0(old.severity),
            title: old.title,
            detail: old.detail,
            panel: old.panel,
            workspace: old.workspace,
            actions: old.actions.into_iter().map(answered_0_2_0).collect(),
        }
    }

    fn signal_raised_0_2_0(old: v0_2_0::SignalRaised) -> SignalRaised {
        SignalRaised {
            source: old.source,
            key: old.key,
            severity: severity_of_0_2_0(old.severity),
            title: old.title,
            detail: old.detail,
            panel: old.panel,
            workspace: old.workspace,
            actions: old.actions.into_iter().map(answered_0_2_0).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    use mozaic_fold::testing::Folded;

    fn folded() -> Folded<Signals> {
        mozaic_fold::folded!(Signals, crate::mozaic_attention)
    }

    trait Raised {
        fn raise(&mut self, source: &str, key: &str, title: &str);
        fn titles(&self) -> Vec<String>;
    }

    impl Raised for Folded<Signals> {
        fn raise(&mut self, source: &str, key: &str, title: &str) {
            self.fold(
                "signal-raised",
                json!({
                    "source": source,
                    "key": key,
                    "severity": "warn",
                    "title": title,
                    "panel": "terminal:1",
                    "workspace": null,
                    "actions": [],
                }),
            );
        }

        fn titles(&self) -> Vec<String> {
            self.ask("signals", json!({}))
                .as_array()
                .unwrap()
                .iter()
                .map(|signal| signal["title"].as_str().unwrap().to_owned())
                .collect()
        }
    }

    #[test]
    fn the_inbox_lists_what_waits_on_you_then_what_failed_then_what_to_know_and_counts_it() {
        let mut folded = folded();
        let nothing = &folded.ask("inbox", json!({}));
        assert_eq!(nothing.as_array().unwrap().len(), 1);
        assert_eq!(
            (
                &nothing[0]["_tag"],
                &nothing[0]["icon"],
                &nothing[0]["title"],
                &nothing[0]["detail"],
                &nothing[0]["action"]
            ),
            (
                &json!("empty"),
                &json!("bell"),
                &json!(NOTHING_NEEDS_YOU),
                &json!(INBOX_DETAIL),
                &Value::Null
            )
        );
        assert_eq!(folded.ask("waiting", json!({})), 0);
        for (key, severity) in [("info", "info"), ("passed", "ok"), ("failed", "bad")] {
            folded.fold(
                "signal-raised",
                json!({
                    "source": "mozaic:terminal",
                    "key": key,
                    "severity": severity,
                    "title": key,
                    "panel": "terminal:1",
                    "workspace": null,
                    "actions": [],
                }),
            );
        }
        folded.raise("mozaic:agent", "ask", "ask");
        let inbox = &folded.ask("inbox", json!({}))[1];
        assert_eq!(inbox["grouping"], "byGroup");
        assert_eq!(inbox["foldInFront"], false);
        let titles: Vec<&str> = inbox["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["row"]["label"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["ask", "failed", "info"]);
        let groups: Vec<&str> = inbox["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["group"].as_str().unwrap())
            .collect();
        assert_eq!(groups, ["Waiting on you", "Failed", "For you to know"]);
        assert_eq!(folded.ask("waiting", json!({})), 3);
    }

    fn raised_with(folded: &mut Folded<Signals>, source: &str, panel: Value, actions: Value) {
        folded.fold(
            "signal-raised",
            json!({
                "source": source,
                "key": "k",
                "severity": "info",
                "title": "T",
                "panel": panel,
                "workspace": null,
                "actions": actions,
            }),
        );
    }

    #[test]
    fn a_row_opens_its_panel_and_says_who_raised_it() {
        let mut folded = folded();
        raised_with(&mut folded, "mozaic:agent", json!("terminal:1"), json!([]));
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        assert_eq!(entry["row"]["detail"], "Claude");
        assert_eq!(entry["edge"], "info");
        assert_eq!(entry["row"]["panel"], "terminal:1");
        assert_ne!(entry["row"]["at"], Value::Null);
        assert_eq!(entry["open"]["label"], "T");
        assert_eq!(entry["open"]["request"], "mozaic:window/show-panel");
        assert_eq!(entry["open"]["strm"], "mozaic:window");
        assert_eq!(entry["open"]["payload"], "{\"panel\":\"terminal:1\"}");
    }

    #[test]
    fn a_signals_own_open_is_what_its_row_opens_and_is_not_a_button() {
        let mut folded = folded();
        let open = json!({"label": "Open", "strm": "terminal:1", "request": "mozaic:sketch/show-unanswered", "payload": "{}"});
        let allow = json!({"label": "Allow once", "strm": "terminal:1", "request": "mozaic:agent/answer-ask", "payload": "{}"});
        raised_with(
            &mut folded,
            "mozaic:sketch",
            json!("terminal:1"),
            json!([allow, open]),
        );
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        assert_eq!(entry["row"]["detail"], "Sketch");
        assert_eq!(entry["open"]["request"], "mozaic:sketch/show-unanswered");
        assert_eq!(entry["open"]["strm"], "terminal:1");
        let labels: Vec<&str> = entry["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| action["label"].as_str().unwrap())
            .collect();
        assert_eq!(labels, ["Allow once", "Dismiss"]);
    }

    #[test]
    fn an_approvals_first_answer_is_filled_and_reject_and_dismiss_are_quiet() {
        let mut folded = folded();
        let answer = |label: &str| json!({"label": label, "strm": "terminal:1", "request": "mozaic:agent/answer-ask", "payload": "{}"});
        raised_with(
            &mut folded,
            "mozaic:agent",
            json!("terminal:1"),
            json!([
                answer("Allow once"),
                answer("Allow always"),
                answer("Reject")
            ]),
        );
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        let looks: Vec<(&str, &Value)> = entry["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| (action["label"].as_str().unwrap(), &action["emphasis"]))
            .collect();
        assert_eq!(
            looks,
            [
                ("Allow once", &json!("primary")),
                ("Allow always", &Value::Null),
                ("Reject", &json!("quiet")),
                ("Dismiss", &json!("quiet")),
            ]
        );
        assert_eq!(folded.ask("inbox", json!({}))[1]["stacked"], Value::Null);
    }

    #[test]
    fn a_proposals_first_answer_is_filled_and_keeping_yours_is_quiet() {
        let mut folded = folded();
        let answer = |label: &str| json!({"label": label, "strm": "mozaic:devtools", "request": "mozaic:devtools/catch-up-land", "payload": "{}"});
        raised_with(
            &mut folded,
            "mozaic:devtools",
            json!(null),
            json!([
                answer("Use the fix"),
                answer("Show the changes"),
                answer("Keep mine for now")
            ]),
        );
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        let looks: Vec<(&str, &Value)> = entry["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| (action["label"].as_str().unwrap(), &action["emphasis"]))
            .collect();
        assert_eq!(
            looks,
            [
                ("Use the fix", &json!("primary")),
                ("Show the changes", &Value::Null),
                ("Keep mine for now", &json!("quiet")),
                ("Dismiss", &json!("quiet")),
            ]
        );
    }

    #[test]
    fn an_actions_own_emphasis_wins_over_its_labels_wording() {
        let mut folded = folded();
        let answer = |label: &str, emphasis: Value| json!({"label": label, "strm": "mozaic:devtools", "request": "mozaic:devtools/keep-copy", "payload": "{}", "emphasis": emphasis});
        raised_with(
            &mut folded,
            "mozaic:devtools",
            json!(null),
            json!([
                answer("Keep your copy", json!("primary")),
                answer("Go back to the built-in web", Value::Null),
            ]),
        );
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        let looks: Vec<&Value> = entry["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| &action["emphasis"])
            .collect();
        assert_eq!(looks, [&json!("primary"), &Value::Null, &json!("quiet")]);
    }

    #[test]
    fn an_action_raised_before_emphasis_existed_still_reads_by_its_label() {
        let mut folded = folded();
        folded.fold_at(
            "signal-raised",
            "0.2.0",
            json!({
                "source": "mozaic:devtools",
                "key": "old",
                "severity": "info",
                "title": "Old",
                "detail": null,
                "panel": null,
                "workspace": null,
                "actions": [{"label": "Keep mine for now", "strm": "mozaic:devtools", "request": "r", "payload": "{}"}],
            }),
        );
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        assert_eq!(entry["actions"][0]["emphasis"], "quiet");
    }

    #[test]
    fn a_questions_choices_are_all_alike_with_dismiss_quiet() {
        let mut folded = folded();
        let answer = |label: &str| json!({"label": label, "strm": "terminal:1", "request": "mozaic:agent/answer-question", "payload": "{}"});
        raised_with(
            &mut folded,
            "mozaic:agent",
            json!("terminal:1"),
            json!([answer("CheckTotalPipe"), answer("Both")]),
        );
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        let emphases: Vec<&Value> = entry["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| &action["emphasis"])
            .collect();
        assert_eq!(emphases, [&Value::Null, &Value::Null, &json!("quiet")]);
    }

    #[test]
    fn the_inbox_counts_its_rows_and_offers_to_clear_only_the_notices() {
        let mut folded = folded();
        raised_with(&mut folded, "mozaic:agent", json!("terminal:1"), json!([]));
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:terminal",
                "key": "failed",
                "severity": "bad",
                "title": "failed",
                "panel": "terminal:1",
                "workspace": null,
                "actions": [],
            }),
        );
        let blocks = folded.ask("inbox", json!({}));
        assert_eq!(blocks[0]["_tag"], "section");
        assert_eq!(blocks[0]["title"], "Inbox");
        assert_eq!(blocks[0]["count"], "2");
        let [clear] = blocks[0]["actions"].as_array().unwrap().as_slice() else {
            panic!("one button clears the notices");
        };
        assert_eq!(clear["label"], "Clear 1 notice");
        assert_eq!(clear["request"], "mozaic:attention/dismiss-rows");
        let rows = json!({ "rows": [json!(["mozaic:agent", "k"]).to_string()] });
        assert_eq!(
            serde_json::from_str::<Value>(clear["payload"].as_str().unwrap()).unwrap(),
            rows
        );
        assert_eq!(clear["emphasis"], "quiet");
    }

    #[test]
    fn with_no_notices_there_is_nothing_to_clear() {
        let mut folded = folded();
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:terminal",
                "key": "failed",
                "severity": "bad",
                "title": "failed",
                "panel": "terminal:1",
                "workspace": null,
                "actions": [],
            }),
        );
        let blocks = folded.ask("inbox", json!({}));
        assert_eq!(blocks[0]["actions"], json!([]));
    }

    fn raised_detail(folded: &mut Folded<Signals>, detail: Value) {
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:devtools",
                "key": "k",
                "severity": "warn",
                "title": "T",
                "detail": detail,
                "panel": null,
                "workspace": null,
                "actions": [],
            }),
        );
    }

    #[test]
    fn a_detail_takes_the_place_of_who_raised_it_under_the_title() {
        let mut folded = folded();
        raised_detail(&mut folded, json!("Your agent fixed 2 files. Tests pass."));
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        assert_eq!(
            entry["row"]["detail"],
            "Your agent fixed 2 files. Tests pass."
        );
        assert_eq!(
            folded.ask("signals", json!({}))[0]["detail"],
            "Your agent fixed 2 files. Tests pass."
        );
    }

    #[test]
    fn without_a_detail_the_row_still_says_who_raised_it() {
        let mut folded = folded();
        raised_detail(&mut folded, Value::Null);
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        assert_eq!(entry["row"]["detail"], "Devtools");
    }

    #[test]
    fn a_signal_raised_before_details_existed_still_reads_with_none() {
        let mut folded = folded();
        folded.fold_at(
            "signal-raised",
            "0.1.0",
            json!({
                "source": "mozaic:terminal",
                "key": "old",
                "severity": "bad",
                "title": "An old failure",
                "panel": "terminal:1",
                "workspace": null,
                "actions": [],
            }),
        );
        let signal = &folded.ask("signals", json!({}))[0];
        assert_eq!(signal["title"], "An old failure");
        assert_eq!(signal["detail"], Value::Null);
    }

    #[test]
    fn a_signal_with_no_panel_and_no_open_has_nothing_to_open() {
        let mut folded = folded();
        raised_with(&mut folded, "mozaic:devtools", Value::Null, json!([]));
        let entry = &folded.ask("inbox", json!({}))[1]["entries"][0];
        assert_eq!(entry["row"]["detail"], "Devtools");
        assert_eq!(entry["open"], Value::Null);
    }

    #[test]
    fn a_workspace_row_counts_what_needs_you_there_and_each_opens_its_panel() {
        let mut folded = folded();
        let here = |panels: &[&str]| {
            let panels: Vec<_> = panels
                .iter()
                .map(|panel| json!({"panel": panel, "kind": "mozaic:terminal", "title": panel, "folder": null, "front": false}))
                .collect();
            json!({"here": {"workspace": "main", "panels": panels, "chosen": null, "home": "/Users/me"}})
        };
        assert_eq!(folded.ask("waiting-in", here(&["terminal:1"])), Value::Null);
        folded.raise("mozaic:agent", "ask", "Claude needs your approval");
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:terminal",
                "key": "build",
                "severity": "bad",
                "title": "make failed",
                "panel": "terminal:1",
                "workspace": null,
                "actions": [],
            }),
        );
        let row = folded.ask("waiting-in", here(&["terminal:1"]));
        assert_eq!(row["text"], "2");
        assert_eq!(row["detail"], "2 waiting");
        assert_eq!(row["tone"], "bad");
        assert_eq!(row["menu"][0]["label"], "make failed");
        assert_eq!(
            row["menu"][0]["does"],
            json!({"_tag": "panel", "value": "terminal:1"})
        );
        assert_eq!(row["menu"][2]["label"], "Open the Inbox");
        assert_eq!(
            row["menu"][2]["does"],
            json!({"_tag": "request", "request": "mozaic:window/show-app", "payload": "{\"app\":\"mozaic:attention/inbox\"}"})
        );
        assert_eq!(folded.ask("waiting-in", here(&["terminal:2"])), Value::Null);
    }

    #[test]
    fn a_line_with_no_panel_opens_what_it_is_about_and_never_dismisses_on_click() {
        let mut folded = folded();
        let here = json!({"here": {"workspace": "main", "panels": [], "chosen": null, "home": "/Users/me"}});
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:tune",
                "key": "review-1",
                "severity": "info",
                "title": "3 tune-ups from today's review",
                "panel": null,
                "workspace": "main",
                "actions": [{"label": "Open", "strm": "mozaic:window", "request": "mozaic:window/show-app", "payload": "{\"app\":\"mozaic:tune/tune-ups\"}"}],
            }),
        );
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:devtools",
                "key": "idea",
                "severity": "info",
                "title": "A suggestion",
                "panel": null,
                "workspace": "main",
                "actions": [],
            }),
        );
        let row = folded.ask("waiting-in", here);
        let menu = row["menu"].as_array().unwrap();
        assert_eq!(menu.len(), 3);
        assert_eq!(menu[0]["label"], "3 tune-ups from today's review");
        assert_eq!(menu[0]["does"]["request"], "mozaic:window/show-app");
        assert_eq!(
            menu[0]["does"]["payload"],
            "{\"app\":\"mozaic:tune/tune-ups\"}"
        );
        assert_eq!(menu[1]["label"], "A suggestion");
        assert_eq!(
            menu[1]["does"]["payload"],
            "{\"app\":\"mozaic:attention/inbox\"}"
        );
        assert!(
            menu.iter()
                .all(|line| !line["label"].as_str().unwrap().starts_with("Dismiss"))
        );
    }

    #[test]
    fn a_plain_success_is_not_kept_and_takes_its_keys_earlier_signal_with_it() {
        let mut folded = folded();
        folded.raise("mozaic:terminal", "build", "make is running");
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:terminal",
                "key": "build",
                "severity": "ok",
                "title": "make finished in 48s",
                "panel": "terminal:1",
                "workspace": null,
                "actions": [],
            }),
        );
        folded.fold(
            "signal-raised",
            json!({
                "source": "mozaic:terminal",
                "key": "tests",
                "severity": "ok",
                "title": "npm test finished in 1m 02s",
                "panel": "terminal:1",
                "workspace": null,
                "actions": [],
            }),
        );
        assert_eq!(folded.titles(), Vec::<String>::new());
        assert_eq!(folded.ask("waiting", json!({})), 0);
    }

    #[test]
    fn a_signal_is_keyed_by_its_source_and_key_so_raising_it_again_replaces_it() {
        let mut folded = folded();
        folded.raise("mozaic:agent", "ask-1", "Claude needs your approval");
        folded.raise("mozaic:terminal", "ask-1", "A different source, same key");
        folded.raise("mozaic:agent", "ask-1", "Claude needs your approval again");
        assert_eq!(
            folded.titles(),
            [
                "A different source, same key",
                "Claude needs your approval again"
            ]
        );
        folded.fold(
            "signal-cleared",
            json!({"source": "mozaic:agent", "key": "ask-1"}),
        );
        assert_eq!(folded.titles(), ["A different source, same key"]);
    }

    fn cleared(folded: &mut Folded<Signals>, key: &str) {
        folded.fold(
            "signal-cleared",
            json!({ "source": "mozaic:agent", "key": key }),
        );
    }

    fn restored(folded: &mut Folded<Signals>, key: &str) {
        folded.fold(
            "signal-restored",
            json!({ "source": "mozaic:agent", "key": key }),
        );
    }

    #[test]
    fn a_dismissed_signal_is_put_back_where_it_was_unless_its_source_has_since_cleared_it() {
        let mut folded = folded();
        for key in ["first", "second", "third"] {
            folded.raise("mozaic:agent", key, key);
        }
        cleared(&mut folded, "first");
        cleared(&mut folded, "second");
        cleared(&mut folded, "second");
        restored(&mut folded, "first");
        restored(&mut folded, "second");
        assert_eq!(folded.titles(), ["first", "third"]);
    }

    #[test]
    fn a_signal_raised_again_after_a_dismiss_is_not_doubled_by_undo() {
        let mut folded = folded();
        folded.raise("mozaic:agent", "k", "old");
        cleared(&mut folded, "k");
        folded.raise("mozaic:agent", "k", "new");
        restored(&mut folded, "k");
        assert_eq!(folded.titles(), ["new"]);
    }

    #[test]
    fn rows_can_be_ticked_only_when_there_is_more_than_one() {
        let mut folded = folded();
        folded.raise("mozaic:agent", "a", "a");
        let one = folded.ask("inbox", json!({}));
        assert_eq!(one[1]["selectable"], Value::Null);
        folded.raise("mozaic:agent", "b", "b");
        let two = folded.ask("inbox", json!({}));
        assert_eq!(two[1]["selectable"]["field"], "rows");
        assert_eq!(two[1]["selectable"]["onRequest"], true);
        assert_eq!(
            two[1]["selectable"]["actions"][0]["request"],
            "mozaic:attention/dismiss-rows"
        );
        assert_eq!(
            two[1]["entries"][0]["key"],
            json!(json!(["mozaic:agent", "a"]).to_string())
        );
    }
}
