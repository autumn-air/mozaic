use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use mozaic_agent::{AgentListed, Agents};
use mozaic_attention::{Action, Clear, Raise, Severity};
use mozaic_wit_json::WitResult;
use serde_json::json;

use crate::problems::Unloaded;

const ATTENTION: &str = mozaic_attention::PACKAGE;
const AGENT: &str = mozaic_agent::PACKAGE;
const CATALOG: &str = crate::mozaic_catalog::PACKAGE;
const DEVTOOLS: &str = "mozaic:devtools";
const SHOW: &str = "mozaic:catalog/show";
const FIX_LOAD: &str = "mozaic:devtools/fix-load";
const POLL_MS: u32 = 5_000;
const QUIET_MS: u32 = 30_000;
const WORKING: &str = "Working";
const WAITING_ON_YOU: &str = "Waiting on you";

#[derive(Default)]
struct Held {
    noted: Vec<Unloaded>,
    raised: BTreeMap<String, String>,
    waiting: BTreeSet<String>,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::new(Held::default());
}

pub struct Plan {
    pub gone: Vec<String>,
    pub wait: Vec<Unloaded>,
}

pub fn plan(
    raised: &BTreeMap<String, String>,
    waiting: &BTreeSet<String>,
    now: &[Unloaded],
) -> Plan {
    let gone = raised
        .keys()
        .filter(|name| !now.iter().any(|problem| &problem.name == *name))
        .cloned()
        .collect();
    let wait = now
        .iter()
        .filter(|problem| raised.get(&problem.name) != Some(&problem.said))
        .filter(|problem| !waiting.contains(&waiting_key(problem)))
        .cloned()
        .collect();
    Plan { gone, wait }
}

fn waiting_key(problem: &Unloaded) -> String {
    format!("{}\n{}", problem.name, problem.said)
}

fn key(name: &str) -> String {
    format!("didnt-load:{name}")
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

pub fn signal(problem: &Unloaded) -> Raise {
    Raise {
        key: key(&problem.name),
        severity: Severity::Bad,
        title: problem.title(),
        panel: None,
        workspace: None,
        actions: vec![
            Action {
                label: "Fix it with your agent".to_owned(),
                strm: DEVTOOLS.to_owned(),
                request: FIX_LOAD.to_owned(),
                payload: json!({ "name": problem.name, "said": problem.said }).to_string(),
            },
            Action {
                label: "Open its page".to_owned(),
                strm: CATALOG.to_owned(),
                request: SHOW.to_owned(),
                payload: json!({ "pkg": problem.pkg }).to_string(),
            },
        ],
    }
}

fn held<T>(use_held: impl FnOnce(&mut Held) -> T) -> T {
    HELD.with(|held| use_held(&mut held.borrow_mut()))
}

fn still_there(problem: &Unloaded) -> bool {
    held(|held| held.noted.iter().any(|each| each == problem))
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

async fn raise_when_quiet(problem: Unloaded) {
    let mut quiet = 0;
    loop {
        mozaic_reactor::sleep(POLL_MS).await;
        if !still_there(&problem) {
            break;
        }
        let (next, ready) = settle(agents_busy().await, quiet);
        quiet = next;
        if !ready {
            continue;
        }
        match mozaic_reactor::request(ATTENTION, &signal(&problem)).await {
            Ok(WitResult::Ok { .. }) => held(|held| {
                held.raised
                    .insert(problem.name.clone(), problem.said.clone());
            }),
            Ok(WitResult::Err { value }) | Err(value) => {
                eprintln!("catalog: couldn't raise {}: {value}", problem.title());
            }
        }
        break;
    }
    held(|held| held.waiting.remove(&waiting_key(&problem)));
}

async fn clear(name: String) {
    let cleared = mozaic_reactor::request(ATTENTION, &Clear { key: key(&name) }).await;
    if let Ok(WitResult::Err { value }) | Err(value) = cleared {
        eprintln!("catalog: couldn't clear {name}'s Inbox item: {value}");
    }
}

pub fn follow(now: Vec<Unloaded>) {
    let planned = held(|held| {
        let planned = plan(&held.raised, &held.waiting, &now);
        for name in &planned.gone {
            held.raised.remove(name);
        }
        for problem in &planned.wait {
            held.waiting.insert(waiting_key(problem));
        }
        held.noted = now;
        planned
    });
    for name in planned.gone {
        mozaic_reactor::spawn(clear(name));
    }
    for problem in planned.wait {
        mozaic_reactor::spawn(raise_when_quiet(problem));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unloaded(name: &str, why: &str) -> Unloaded {
        Unloaded {
            name: name.to_owned(),
            folder: format!("/me/extensions/{name}"),
            pkg: format!(":broken:{name}"),
            reason: why.to_owned(),
            said: format!("your extension in /me/extensions/{name} didn't load: {why}"),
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
    fn the_item_offers_your_agent_and_its_page_and_is_bad_news() {
        let raised = signal(&unloaded("queue", "no wit"));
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
    fn a_problem_is_waited_on_once_raised_once_and_cleared_once_it_loads() {
        let queue = unloaded("queue", "no wit");
        let mut raised = BTreeMap::new();
        let mut waiting = BTreeSet::new();
        let first = plan(&raised, &waiting, std::slice::from_ref(&queue));
        assert_eq!(first.wait, std::slice::from_ref(&queue));
        assert!(first.gone.is_empty());

        waiting.insert(waiting_key(&queue));
        let again = plan(&raised, &waiting, std::slice::from_ref(&queue));
        assert!(again.wait.is_empty());

        waiting.clear();
        raised.insert(queue.name.clone(), queue.said.clone());
        let after = plan(&raised, &waiting, std::slice::from_ref(&queue));
        assert!(after.wait.is_empty() && after.gone.is_empty());

        let changed = unloaded("queue", "still no wit");
        let new_words = plan(&raised, &waiting, std::slice::from_ref(&changed));
        assert_eq!(new_words.wait, [changed]);

        let loaded = plan(&raised, &waiting, &[]);
        assert_eq!(loaded.gone, ["queue"]);
    }
}
