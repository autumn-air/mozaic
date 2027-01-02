use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use mozaic_agent::{AgentListed, Agents};
use mozaic_attention::{Action, Clear, Raise, Severity, Signal, Signals};
use mozaic_wit_json::WitResult;
use serde_json::json;

use crate::mozaic_catalog::{ExtensionUpdate, Stop};
use crate::newer;
use crate::problems::{self, Unloaded};

const ATTENTION: &str = mozaic_attention::PACKAGE;
const AGENT: &str = mozaic_agent::PACKAGE;
const CATALOG: &str = crate::mozaic_catalog::PACKAGE;
const DEVTOOLS: &str = "mozaic:devtools";
const SHOW: &str = "mozaic:catalog/show";
const FIX_LOAD: &str = "mozaic:devtools/fix-load";
const FIX_STOPPED: &str = "mozaic:devtools/fix-stopped";
const POLL_MS: u32 = 5_000;
const QUIET_MS: u32 = 30_000;
const WORKING: &str = "Working";
const WAITING_ON_YOU: &str = "Waiting on you";

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub key: String,
    pub said: String,
    pub title: String,
    pub actions: Vec<Action>,
}

pub type FixedIn = Option<String>;

#[derive(Default)]
struct Held {
    unloaded: Vec<Unloaded>,
    stopped: Vec<(Stop, FixedIn)>,
    updates: Vec<ExtensionUpdate>,
    raised: BTreeMap<String, String>,
    waiting: BTreeSet<String>,
    wanted: Vec<Issue>,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::new(Held::default());
}

pub struct Plan {
    pub gone: Vec<String>,
    pub wait: Vec<Issue>,
}

fn shows(signal: &Signal, issue: &Issue) -> bool {
    signal.key == issue.key && signal.title == issue.title && signal.actions == issue.actions
}

pub fn raised_before(signals: &[Signal], now: &[Issue]) -> BTreeMap<String, String> {
    signals
        .iter()
        .filter(|signal| signal.source == CATALOG)
        .map(|signal| {
            let said = now
                .iter()
                .find(|issue| shows(signal, issue))
                .map(|issue| issue.said.clone())
                .unwrap_or_default();
            (signal.key.clone(), said)
        })
        .collect()
}

pub fn still_installed(
    stops: Vec<Stop>,
    fixed_in: impl Fn(&str) -> Option<FixedIn>,
) -> Vec<(Stop, FixedIn)> {
    stops
        .into_iter()
        .filter_map(|stop| {
            let fixed_in = fixed_in(&stop.pkg)?;
            Some((stop, fixed_in))
        })
        .collect()
}

fn waiting_key(issue: &Issue) -> String {
    format!("{}\n{}", issue.key, issue.said)
}

pub fn plan(raised: &BTreeMap<String, String>, waiting: &BTreeSet<String>, now: &[Issue]) -> Plan {
    let gone = raised
        .keys()
        .filter(|key| !now.iter().any(|issue| &issue.key == *key))
        .cloned()
        .collect();
    let wait = now
        .iter()
        .filter(|issue| raised.get(&issue.key) != Some(&issue.said))
        .filter(|issue| !waiting.contains(&waiting_key(issue)))
        .cloned()
        .collect();
    Plan { gone, wait }
}

fn leave_dismissed(raised: &mut BTreeMap<String, String>, signals: &[Signal], now: &[Issue]) {
    let showing = |key: &str| {
        signals
            .iter()
            .any(|signal| signal.source == CATALOG && signal.key == key)
    };
    for issue in now.iter().filter(|issue| !showing(&issue.key)) {
        if let Some(said) = raised.get_mut(&issue.key)
            && said.starts_with(&format!("{}\n", issue.said))
        {
            said.clone_from(&issue.said);
        }
    }
}

pub fn busy(agents: &[AgentListed]) -> bool {
    agents
        .iter()
        .any(|agent| agent.state == WORKING || agent.state == WAITING_ON_YOU)
}

pub fn settle(busy: bool, quiet: u32) -> (u32, bool) {
    if busy {
        return (0, false);
    }
    let quiet = quiet + POLL_MS;
    (quiet, quiet >= QUIET_MS)
}

fn action(label: &str, strm: &str, request: &str, payload: String) -> Action {
    Action {
        label: label.to_owned(),
        strm: strm.to_owned(),
        request: request.to_owned(),
        payload,
        emphasis: None,
    }
}

pub fn unloaded_issue(problem: &Unloaded, update: Option<&ExtensionUpdate>) -> Issue {
    let ready = newer::ready(update);
    let take_in = ready.map(|update| {
        action(
            newer::UPDATE_LABEL,
            DEVTOOLS,
            newer::PREVIEW,
            json!({ "name": update.name }).to_string(),
        )
    });
    let fix = (!problem.downloaded()).then(|| {
        action(
            "Fix it with your agent",
            DEVTOOLS,
            FIX_LOAD,
            json!({ "name": problem.name, "said": problem.said }).to_string(),
        )
    });
    let open = action(
        "Open its page",
        CATALOG,
        SHOW,
        json!({ "pkg": problem.pkg }).to_string(),
    );
    let latest = ready.map(newer::newest);
    Issue {
        key: format!("didnt-load:{}", problem.key()),
        said: latest.map_or_else(
            || problem.said.clone(),
            |latest| format!("{}\n{latest}", problem.said),
        ),
        title: latest.map_or_else(
            || problem.title(),
            |latest| format!("{}: {latest} is out", problem.title()),
        ),
        actions: take_in.into_iter().chain(fix).chain([open]).collect(),
    }
}

pub fn stopped_issue(stop: &Stop, fixed_in: Option<&str>) -> Issue {
    let name = problems::stop_name(&stop.pkg);
    let said = problems::stop_said(&stop.pkg, &stop.reason);
    let fix = fixed_in.map(|folder| {
        action(
            "Fix it with your agent",
            DEVTOOLS,
            FIX_STOPPED,
            json!({ "name": folder, "said": said }).to_string(),
        )
    });
    Issue {
        key: format!("stopped:{}", stop.pkg),
        title: format!("{name} stopped"),
        actions: fix
            .into_iter()
            .chain([action(
                "Open its page",
                CATALOG,
                SHOW,
                json!({ "pkg": stop.pkg }).to_string(),
            )])
            .collect(),
        said,
    }
}

pub fn signal(issue: &Issue) -> Raise {
    Raise {
        key: issue.key.clone(),
        severity: Severity::Bad,
        title: issue.title.clone(),
        detail: None,
        panel: None,
        workspace: None,
        actions: issue.actions.clone(),
    }
}

fn held<T>(use_held: impl FnOnce(&mut Held) -> T) -> T {
    HELD.with(|held| use_held(&mut held.borrow_mut()))
}

fn wanted(held: &Held) -> Vec<Issue> {
    held.unloaded
        .iter()
        .map(|problem| unloaded_issue(problem, newer::of_unloaded(problem, &held.updates)))
        .chain(
            held.stopped
                .iter()
                .map(|(stop, fixed_in)| stopped_issue(stop, fixed_in.as_deref())),
        )
        .collect()
}

fn still_there(issue: &Issue) -> bool {
    held(|held| held.wanted.iter().any(|each| each == issue))
}

async fn agents_busy() -> bool {
    match mozaic_reactor::request(AGENT, &Agents {}).await {
        Ok(WitResult::Ok { value }) => busy(&value),
        Ok(WitResult::Err { value }) | Err(value) => {
            eprintln!("catalog: couldn't tell whether an agent is working: {value}");
            false
        }
    }
}

async fn raise_when_quiet(issue: Issue) {
    let mut quiet = 0;
    loop {
        mozaic_reactor::sleep(POLL_MS).await;
        if !still_there(&issue) {
            break;
        }
        let (next, ready) = settle(agents_busy().await, quiet);
        quiet = next;
        if !ready {
            continue;
        }
        match mozaic_reactor::request(ATTENTION, &signal(&issue)).await {
            Ok(WitResult::Ok { .. }) => held(|held| {
                held.raised.insert(issue.key.clone(), issue.said.clone());
            }),
            Ok(WitResult::Err { value }) | Err(value) => {
                eprintln!("catalog: couldn't raise {}: {value}", issue.title);
            }
        }
        break;
    }
    held(|held| held.waiting.remove(&waiting_key(&issue)));
}

async fn clear(key: String) {
    let cleared = mozaic_reactor::request(ATTENTION, &Clear { key: key.clone() }).await;
    if let Ok(WitResult::Err { value }) | Err(value) = cleared {
        eprintln!("catalog: couldn't clear {key}'s Inbox item: {value}");
    }
}

fn reconsider(change: impl FnOnce(&mut Held)) {
    let planned = held(|held| {
        change(held);
        let now = wanted(held);
        let planned = plan(&held.raised, &held.waiting, &now);
        for key in &planned.gone {
            held.raised.remove(key);
        }
        for issue in &planned.wait {
            held.waiting.insert(waiting_key(issue));
        }
        held.wanted = now;
        planned
    });
    for key in planned.gone {
        mozaic_reactor::spawn(clear(key));
    }
    for issue in planned.wait {
        mozaic_reactor::spawn(raise_when_quiet(issue));
    }
}

fn signals() -> Option<Vec<Signal>> {
    mozaic_reactor::query(ATTENTION, &Signals {})
        .inspect_err(|reason| eprintln!("catalog: couldn't read what it raised before: {reason}"))
        .ok()
}

pub fn take_up(
    unloaded: Vec<Unloaded>,
    stopped: Vec<(Stop, FixedIn)>,
    updates: Vec<ExtensionUpdate>,
) {
    let signals = signals().unwrap_or_default();
    reconsider(|held| {
        held.unloaded = unloaded;
        held.stopped = stopped;
        held.updates = updates;
        held.raised = raised_before(&signals, &wanted(held));
    });
}

pub fn follow(now: Vec<Unloaded>) {
    reconsider(|held| held.unloaded = now);
}

pub fn updated(updates: Vec<ExtensionUpdate>) {
    let signals = signals();
    reconsider(|held| {
        held.updates = updates;
        let now = wanted(held);
        if let Some(signals) = signals {
            leave_dismissed(&mut held.raised, &signals, &now);
        }
    });
}

pub fn stopped(stop: Stop, fixed_in: FixedIn) {
    reconsider(|held| {
        held.stopped.retain(|(each, _)| each.pkg != stop.pkg);
        held.stopped.push((stop, fixed_in));
    });
}

pub fn running(pkg: &str) {
    reconsider(|held| held.stopped.retain(|(each, _)| each.pkg != pkg));
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_catalog::UpdateState;
    use crate::updates::tests::update;

    const OFF: &str = "it works with t:agent <0.15, and 0.15.0 is running";

    fn unloaded(name: &str, why: &str) -> Unloaded {
        problems::read(&[format!(
            "your extension in /me/extensions/{name} didn't load: {why}"
        )])
        .remove(0)
    }

    fn turning_off(name: &str) -> Unloaded {
        unloaded(
            name,
            &format!("{OFF}; it keeps running as it was until Mozaic restarts"),
        )
    }

    fn git_stop() -> Stop {
        Stop {
            pkg: "mozaic:git".to_owned(),
            reason: "ran out of fuel".to_owned(),
        }
    }

    fn agent(state: &str) -> AgentListed {
        AgentListed {
            terminal: "t".to_owned(),
            name: "x".to_owned(),
            folder: "/x".to_owned(),
            workspace: "w".to_owned(),
            workspace_name: "w".to_owned(),
            here: false,
            state: state.to_owned(),
        }
    }

    #[test]
    fn an_agent_that_is_working_or_waiting_on_you_is_mid_turn_and_the_others_are_not() {
        assert!(busy(&[agent("Idle"), agent("Working")]));
        assert!(busy(&[agent("Waiting on you")]));
        assert!(!busy(&[
            agent("Idle"),
            agent("Stopped"),
            agent("No session")
        ]));
        assert!(!busy(&[]));
    }

    #[test]
    fn the_item_waits_for_a_quiet_stretch_that_starts_over_whenever_an_agent_works() {
        let mut quiet = 0;
        let mut ready = false;
        let mut polls = 0;
        while !ready {
            (quiet, ready) = settle(false, quiet);
            polls += 1;
        }
        assert_eq!(polls, QUIET_MS / POLL_MS);
        assert_eq!(settle(true, QUIET_MS - POLL_MS), (0, false));
        assert_eq!(settle(false, 0), (POLL_MS, false));
    }

    #[test]
    fn the_item_for_a_load_problem_offers_your_agent_and_its_page_and_is_bad_news() {
        let raised = signal(&unloaded_issue(&unloaded("queue", "no wit"), None));
        assert_eq!(raised.key, "didnt-load:queue");
        assert_eq!(raised.severity, Severity::Bad);
        assert_eq!(raised.title, "queue didn't load");
        let labels: Vec<&str> = raised
            .actions
            .iter()
            .map(|action| action.label.as_str())
            .collect();
        assert_eq!(labels, ["Fix it with your agent", "Open its page"]);
        assert_eq!(raised.actions[0].request, "mozaic:devtools/fix-load");
        assert_eq!(raised.actions[1].payload, r#"{"pkg":":broken:queue"}"#);
    }

    #[test]
    fn the_item_for_a_download_that_didnt_load_only_opens_its_page_since_a_fork_is_asked_first() {
        let problem = problems::read(&[
            "your extension in /data/installed/kim-queue didn't load: no wit".to_owned(),
        ])
        .remove(0);
        let raised = signal(&unloaded_issue(&problem, None));
        assert_eq!(raised.key, "didnt-load:installed/kim-queue");
        assert_eq!(raised.title, "kim-queue didn't load");
        assert_eq!(raised.actions.len(), 1);
        assert_eq!(
            raised.actions[0].payload,
            r#"{"pkg":":broken:installed/kim-queue"}"#
        );
    }

    #[test]
    fn the_item_for_one_that_is_turned_off_says_so_and_what_runs_now() {
        let titled = |problem: &Unloaded| {
            let raised = signal(&unloaded_issue(problem, None));
            assert_eq!(raised.key, format!("didnt-load:{}", problem.name));
            assert_eq!(raised.actions[0].label, "Fix it with your agent");
            raised.title
        };
        assert_eq!(titled(&unloaded("queue", OFF)), "queue is turned off");
        assert_eq!(
            titled(&unloaded(
                "agent",
                &format!("{OFF}; the one that came with Mozaic runs instead")
            )),
            "Your copy of agent is turned off"
        );
        assert_eq!(
            titled(&turning_off("queue")),
            "queue turns off when Mozaic restarts"
        );
    }

    #[test]
    fn the_item_is_raised_again_when_an_extension_goes_from_turning_off_to_off() {
        let turning = unloaded_issue(&turning_off("queue"), None);
        let off = unloaded_issue(&unloaded("queue", OFF), None);
        let now = std::slice::from_ref(&off);
        let while_running = BTreeMap::from([(turning.key.clone(), turning.said.clone())]);
        for raised in [while_running, raised_before(&[showing(&turning)], now)] {
            let planned = plan(&raised, &BTreeSet::new(), now);
            assert!(planned.gone.is_empty(), "{:?}", planned.gone);
            assert_eq!(planned.wait, now);
        }
    }

    #[test]
    fn the_item_for_a_stop_offers_your_agent_only_for_an_extension_of_yours() {
        let yours = signal(&stopped_issue(&git_stop(), Some("my-git")));
        assert_eq!(yours.key, "stopped:mozaic:git");
        assert_eq!(yours.title, "git stopped");
        assert_eq!(yours.actions[0].label, "Fix it with your agent");
        assert_eq!(yours.actions[0].request, "mozaic:devtools/fix-stopped");
        assert!(yours.actions[0].payload.starts_with(r#"{"name":"my-git","#));
        assert_eq!(yours.actions[1].payload, r#"{"pkg":"mozaic:git"}"#);
        let shipped = signal(&stopped_issue(&git_stop(), None));
        let labels: Vec<&str> = shipped
            .actions
            .iter()
            .map(|action| action.label.as_str())
            .collect();
        assert_eq!(labels, ["Open its page"]);
    }

    #[test]
    fn a_problem_is_waited_on_once_raised_once_and_cleared_once_it_loads_or_runs_again() {
        let queue = unloaded_issue(&unloaded("queue", "no wit"), None);
        let mut raised = BTreeMap::new();
        let mut waiting = BTreeSet::new();
        let first = plan(&raised, &waiting, std::slice::from_ref(&queue));
        assert_eq!(first.wait, std::slice::from_ref(&queue));
        assert!(first.gone.is_empty());

        waiting.insert(waiting_key(&queue));
        let again = plan(&raised, &waiting, std::slice::from_ref(&queue));
        assert!(again.wait.is_empty());

        waiting.clear();
        raised.insert(queue.key.clone(), queue.said.clone());
        let after = plan(&raised, &waiting, std::slice::from_ref(&queue));
        assert!(after.wait.is_empty() && after.gone.is_empty());

        let changed = unloaded_issue(&unloaded("queue", "still no wit"), None);
        let new_words = plan(&raised, &waiting, std::slice::from_ref(&changed));
        assert_eq!(new_words.wait, std::slice::from_ref(&changed));

        let loaded = plan(&raised, &waiting, &[]);
        assert_eq!(loaded.gone, ["didnt-load:queue"]);

        let stop = stopped_issue(&git_stop(), Some("git"));
        let both = plan(&raised, &waiting, &[queue, stop.clone()]);
        assert_eq!(both.wait, [stop]);
    }

    fn showing(issue: &Issue) -> Signal {
        let Raise {
            key,
            severity,
            title,
            detail,
            panel,
            workspace,
            actions,
        } = signal(issue);
        Signal {
            source: CATALOG.to_owned(),
            key,
            severity,
            title,
            detail,
            panel,
            workspace,
            actions,
            raised_at: U64(1),
        }
    }

    #[test]
    fn after_a_restart_an_item_that_still_applies_stays_and_one_that_doesnt_is_cleared() {
        let queue = unloaded_issue(&unloaded("queue", "no wit"), None);
        let fixed = unloaded_issue(&unloaded("fixed", "no wit"), None);
        let stop = stopped_issue(&git_stop(), Some("git"));
        let others = Signal {
            source: "mozaic:agent".to_owned(),
            ..showing(&unloaded_issue(&unloaded("others", "no wit"), None))
        };
        let now = [queue.clone(), stop.clone()];
        let raised = raised_before(
            &[showing(&queue), showing(&fixed), showing(&stop), others],
            &now,
        );
        let planned = plan(&raised, &BTreeSet::new(), &now);
        assert_eq!(planned.gone, ["didnt-load:fixed"]);
        assert!(planned.wait.is_empty(), "{:?}", planned.wait);
    }

    #[test]
    fn after_a_restart_an_item_that_changed_is_raised_again_and_a_new_one_is_raised() {
        let queue = unloaded_issue(&unloaded("queue", "no wit"), None);
        let changed = unloaded_issue(&unloaded("queue", "still no wit"), None);
        let stop = stopped_issue(&git_stop(), None);
        let now = [changed, stop];
        let planned = plan(
            &raised_before(&[showing(&queue)], &now),
            &BTreeSet::new(),
            &now,
        );
        assert!(planned.gone.is_empty(), "{:?}", planned.gone);
        assert_eq!(planned.wait, now);
    }

    #[test]
    fn a_stop_kept_from_before_is_taken_up_only_for_an_extension_still_installed() {
        let web = Stop {
            pkg: "mozaic:web".to_owned(),
            reason: "crashed".to_owned(),
        };
        let fixed_in = |pkg: &str| (pkg == "mozaic:git").then(|| Some("git".to_owned()));
        assert_eq!(
            still_installed(vec![git_stop(), web], fixed_in),
            [(git_stop(), Some("git".to_owned()))]
        );
    }

    fn queues(latest: &str, state: UpdateState) -> ExtensionUpdate {
        ExtensionUpdate {
            latest: Some(latest.to_owned()),
            ..update("queue", "/me/extensions/queue", state)
        }
    }

    fn off_with(latest: &str) -> Issue {
        unloaded_issue(
            &unloaded("queue", OFF),
            Some(&queues(latest, UpdateState::Ready)),
        )
    }

    fn labels(issue: &Issue) -> Vec<&str> {
        issue
            .actions
            .iter()
            .map(|action| action.label.as_str())
            .collect()
    }

    #[test]
    fn the_item_for_one_that_is_off_says_an_update_is_out_and_offers_it_first() {
        let off = unloaded("queue", OFF);
        let issue = off_with("0.4.0");
        assert_eq!(issue.key, "didnt-load:queue");
        assert_eq!(issue.title, "queue is turned off: 0.4.0 is out");
        assert_eq!(
            labels(&issue),
            ["Update…", "Fix it with your agent", "Open its page"]
        );
        let first = &issue.actions[0];
        assert_eq!(first.strm, "mozaic:devtools");
        assert_eq!(first.request, "mozaic:devtools/preview-extension-update");
        assert_eq!(first.payload, r#"{"name":"queue"}"#);
        let fix: serde_json::Value = serde_json::from_str(&issue.actions[1].payload).unwrap();
        assert_eq!(fix, json!({ "name": "queue", "said": off.said }));

        let broken = unloaded_issue(
            &unloaded("queue", "no wit"),
            Some(&queues("0.4.0", UpdateState::Ready)),
        );
        assert_eq!(broken.title, "queue didn't load: 0.4.0 is out");

        let download = problems::read(&[format!(
            "your extension in /data/installed/kim-queue didn't load: {OFF}"
        )])
        .remove(0);
        let theirs = update("kim:queue", "/data/installed/kim-queue", UpdateState::Ready);
        let issue = unloaded_issue(&download, Some(&theirs));
        assert_eq!(labels(&issue), ["Update…", "Open its page"]);
        assert_eq!(issue.actions[0].payload, r#"{"name":"kim:queue"}"#);
    }

    #[test]
    fn only_an_update_that_can_be_taken_in_changes_the_item_for_one_that_is_off() {
        let off = unloaded("queue", OFF);
        let plain = unloaded_issue(&off, None);
        for state in [
            UpdateState::Unchecked,
            UpdateState::Current,
            UpdateState::Waits,
            UpdateState::Held,
            UpdateState::Failed,
        ] {
            let update = queues("0.4.0", state);
            assert_eq!(unloaded_issue(&off, Some(&update)), plain, "{state:?}");
        }
    }

    #[test]
    fn an_update_for_one_that_is_off_raises_its_item_again_once_even_after_you_dismissed_it() {
        let before = unloaded_issue(&unloaded("queue", OFF), None);
        let mut raised = BTreeMap::from([(before.key.clone(), before.said.clone())]);
        for latest in ["0.4.0", "0.5.0"] {
            let now = [off_with(latest)];
            let planned = plan(&raised, &BTreeSet::new(), &now);
            assert!(planned.gone.is_empty(), "{:?}", planned.gone);
            assert_eq!(planned.wait, now);
            raised.insert(now[0].key.clone(), now[0].said.clone());
            assert!(plan(&raised, &BTreeSet::new(), &now).wait.is_empty());
        }
    }

    #[test]
    fn after_a_restart_the_item_with_an_update_isnt_raised_twice() {
        let now = [off_with("0.4.0")];
        let same = raised_before(&[showing(&now[0])], &now);
        let planned = plan(&same, &BTreeSet::new(), &now);
        assert!(planned.wait.is_empty() && planned.gone.is_empty());
        let newer = [off_with("0.5.0")];
        let older = raised_before(&[showing(&now[0])], &newer);
        assert_eq!(plan(&older, &BTreeSet::new(), &newer).wait, newer);
    }

    #[test]
    fn an_update_that_is_gone_again_changes_the_item_only_while_it_shows() {
        let with = off_with("0.4.0");
        let without = [unloaded_issue(&unloaded("queue", OFF), None)];
        let raised = BTreeMap::from([(with.key.clone(), with.said.clone())]);
        let again = |signals: &[Signal], now: &[Issue]| {
            let mut raised = raised.clone();
            leave_dismissed(&mut raised, signals, now);
            plan(&raised, &BTreeSet::new(), now).wait
        };
        assert_eq!(again(&[showing(&with)], &without), without);
        assert_eq!(again(&[], &without), []);
        let newer = [off_with("0.5.0")];
        assert_eq!(again(&[], &newer), newer);
        let other = [unloaded_issue(&unloaded("queue", "no wit"), None)];
        assert_eq!(again(&[], &other), other);
    }
}
