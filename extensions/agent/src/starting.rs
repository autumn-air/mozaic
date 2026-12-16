use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::agents::NO_SESSION;
use crate::mozaic_agent::{AgentListed, Attachment, Excerpt};

const WAITS_FOR_A_WINDOW: Duration = Duration::from_secs(60);

#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub struct Waiting {
    pub origin: String,
    pub text: String,
    pub cwd: String,
    pub attachment: Option<Attachment>,
    pub excerpts: Vec<Excerpt>,
    since: Instant,
}

#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
impl Waiting {
    pub fn new(
        origin: &str,
        text: String,
        cwd: String,
        attachment: Option<Attachment>,
        excerpts: Vec<Excerpt>,
    ) -> Self {
        Self {
            origin: origin.to_owned(),
            text,
            cwd,
            attachment,
            excerpts,
            since: Instant::now(),
        }
    }
}

#[derive(Default)]
#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub struct Starting {
    issued: u32,
    waiting: HashMap<String, Waiting>,
}

#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
impl Starting {
    pub fn wait(&mut self, waiting: Waiting) -> Result<String, String> {
        self.waiting
            .retain(|_, each| each.since.elapsed() < WAITS_FOR_A_WINDOW);
        if self
            .waiting
            .values()
            .any(|each| each.origin == waiting.origin)
        {
            return Err("A Claude is already starting beside this panel".to_owned());
        }
        self.issued += 1;
        let ticket = format!("claude-start:{}:{}", self.issued, waiting.origin);
        self.waiting.insert(ticket.clone(), waiting);
        Ok(ticket)
    }

    pub fn take(&mut self, ticket: &str) -> Option<Waiting> {
        self.waiting.remove(ticket)
    }
}

#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub fn idle_terminal<'a>(
    agents: &'a [AgentListed],
    origin: &str,
    busy: impl Fn(&str) -> bool,
) -> Option<&'a AgentListed> {
    agents.iter().find(|agent| {
        agent.here
            && agent.terminal != origin
            && agent.state == NO_SESSION
            && !busy(&agent.terminal)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(terminal: &str, here: bool, state: &str) -> AgentListed {
        AgentListed {
            terminal: terminal.to_owned(),
            name: terminal.to_owned(),
            folder: "/work".to_owned(),
            workspace: "w:main".to_owned(),
            workspace_name: "Main".to_owned(),
            here,
            state: state.to_owned(),
        }
    }

    fn waiting(origin: &str) -> Waiting {
        Waiting::new(
            origin,
            "hello".to_owned(),
            "/work".to_owned(),
            None,
            Vec::new(),
        )
    }

    #[test]
    fn each_start_gets_its_own_ticket_and_hands_back_what_waited() {
        let mut starting = Starting::default();
        let first = starting.wait(waiting("panel:file")).unwrap();
        let second = starting.wait(waiting("panel:sketch")).unwrap();
        assert_ne!(first, second);
        let taken = starting.take(&first).unwrap();
        assert_eq!(
            (taken.origin.as_str(), taken.text.as_str()),
            ("panel:file", "hello")
        );
        assert!(starting.take(&first).is_none());
        assert!(starting.take("claude-start:nope").is_none());
    }

    #[test]
    fn a_panel_with_a_claude_already_starting_beside_it_does_not_start_a_second() {
        let mut starting = Starting::default();
        starting.wait(waiting("panel:file")).unwrap();
        assert_eq!(
            starting.wait(waiting("panel:file")),
            Err("A Claude is already starting beside this panel".to_owned())
        );
    }

    #[test]
    fn a_panel_can_start_another_once_the_first_has_been_taken() {
        let mut starting = Starting::default();
        let ticket = starting.wait(waiting("panel:file")).unwrap();
        starting.take(&ticket);
        assert!(starting.wait(waiting("panel:file")).is_ok());
    }

    #[test]
    fn an_idle_terminal_is_one_here_with_no_session_that_is_not_busy_or_where_it_came_from() {
        let agents = vec![
            agent("t:origin", true, NO_SESSION),
            agent("t:far", false, NO_SESSION),
            agent("t:claude", true, "Idle"),
            agent("t:busy", true, NO_SESSION),
            agent("t:free", true, NO_SESSION),
        ];
        let found = idle_terminal(&agents, "t:origin", |terminal| terminal == "t:busy");
        assert_eq!(found.map(|found| found.terminal.as_str()), Some("t:free"));
        assert!(idle_terminal(&agents[..4], "t:origin", |terminal| terminal == "t:busy").is_none());
    }
}
