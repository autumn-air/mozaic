use std::collections::{HashMap, VecDeque};

use crate::words::redact;

pub const LINE_LIMIT: usize = 200;
const TERMINALS: usize = 32;
const PAIR_WITHIN_MS: u64 = 120_000;
const MIN_LINE: usize = 4;
const CLAUDE_WITHIN_MS: u64 = 300_000;
const CLAUDE_REMEMBERED: usize = 32;
const RUN_TOOL: &str = "terminal_run";
const PLAIN: [&str; 6] = ["cd", "ls", "clear", "exit", "pwd", "git status"];

pub struct Typed {
    pub line: String,
    pub after: Option<String>,
}

#[derive(Default)]
pub struct Typing {
    last: HashMap<String, (String, u64)>,
    order: VecDeque<String>,
    claude: VecDeque<(String, u64)>,
    awaiting: VecDeque<String>,
}

pub fn is_run_tool(title: &str) -> bool {
    crate::words::tool_element(title).0 == RUN_TOOL
}

pub fn claude_command(json: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(json).ok()?;
    let command = value["command"].as_str()?.trim();
    (!command.is_empty()).then(|| redact(command, LINE_LIMIT))
}

fn worth_counting(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    line.chars().count() >= MIN_LINE && !PLAIN.contains(&first) && !PLAIN.contains(&line)
}

impl Typing {
    fn remember(&mut self, terminal: &str, line: &str, ts: u64) {
        if !self.last.contains_key(terminal) {
            if self.order.len() == TERMINALS
                && let Some(oldest) = self.order.pop_front()
            {
                self.last.remove(&oldest);
            }
            self.order.push_back(terminal.to_owned());
        }
        self.last.insert(terminal.to_owned(), (line.to_owned(), ts));
    }

    pub fn await_run(&mut self, call: &str) {
        self.awaiting.push_back(call.to_owned());
        if self.awaiting.len() > CLAUDE_REMEMBERED {
            self.awaiting.pop_front();
        }
    }

    pub fn awaits_run(&self, call: &str) -> bool {
        self.awaiting.iter().any(|waiting| waiting == call)
    }

    pub fn claude_ran(&mut self, call: &str, ts: u64, command: String) {
        self.awaiting.retain(|waiting| waiting != call);
        self.claude.push_back((command, ts));
        if self.claude.len() > CLAUDE_REMEMBERED {
            self.claude.pop_front();
        }
    }

    fn claude_typed(&mut self, ts: u64, line: &str) -> bool {
        self.claude
            .retain(|(_, at)| ts.saturating_sub(*at) <= CLAUDE_WITHIN_MS);
        match self
            .claude
            .iter()
            .position(|(command, at)| command == line && *at <= ts)
        {
            Some(found) => {
                self.claude.remove(found);
                true
            }
            None => false,
        }
    }

    pub fn typed(&mut self, terminal: &str, ts: u64, command: &str) -> Option<Typed> {
        let line = redact(command.trim(), LINE_LIMIT);
        if !worth_counting(&line) || self.claude_typed(ts, &line) {
            return None;
        }
        let after = self
            .last
            .get(terminal)
            .filter(|(earlier, at)| *earlier != line && ts >= *at && ts - *at <= PAIR_WITHIN_MS)
            .map(|(earlier, _)| earlier.clone());
        self.remember(terminal, &line, ts);
        Some(Typed { line, after })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_commands_and_short_lines_are_not_counted() {
        let mut typing = Typing::default();
        for line in ["cd /work", "ls -la", "clear", "git status", "ab", "  "] {
            assert!(typing.typed("t", 1, line).is_none(), "{line}");
        }
        assert!(typing.typed("t", 1, "bun install").is_some());
    }

    #[test]
    fn a_command_within_two_minutes_of_the_last_in_that_terminal_is_a_pair() {
        let mut typing = Typing::default();
        assert!(
            typing
                .typed("a", 1_000, "acme restart")
                .unwrap()
                .after
                .is_none()
        );
        let next = typing.typed("a", 60_000, "acme logs api").unwrap();
        assert_eq!(next.after.as_deref(), Some("acme restart"));
        assert!(
            typing
                .typed("b", 61_000, "acme logs api")
                .unwrap()
                .after
                .is_none()
        );
        let late = typing
            .typed("a", 60_000 + 120_001, "acme status api")
            .unwrap();
        assert!(late.after.is_none());
        let again = typing
            .typed("a", 60_000 + 120_002, "acme status api")
            .unwrap();
        assert!(again.after.is_none());
    }

    #[test]
    fn a_command_claude_ran_in_a_terminal_is_not_counted_as_typed_and_the_same_one_you_type_later_is()
     {
        let mut typing = Typing::default();
        typing.claude_ran("k1", 1_000, "scripts/build-wasm".to_owned());
        assert!(typing.typed("a", 2_000, "scripts/build-wasm").is_none());
        assert!(typing.typed("a", 3_000, "scripts/build-wasm").is_some());
    }

    #[test]
    fn a_claude_command_only_covers_the_next_five_minutes_and_never_a_different_line() {
        let mut typing = Typing::default();
        typing.claude_ran("k1", 1_000, "acme restart".to_owned());
        assert!(typing.typed("a", 2_000, "acme logs api").is_some());
        assert!(
            typing
                .typed("a", 1_000 + CLAUDE_WITHIN_MS + 1, "acme restart")
                .is_some()
        );
    }

    #[test]
    fn a_claude_command_does_not_start_a_pair_with_the_next_one_you_type() {
        let mut typing = Typing::default();
        assert!(typing.typed("a", 1_000, "acme restart").is_some());
        typing.claude_ran("k1", 2_000, "acme logs api".to_owned());
        assert!(typing.typed("a", 3_000, "acme logs api").is_none());
        let next = typing.typed("a", 4_000, "acme status api").unwrap();
        assert_eq!(next.after.as_deref(), Some("acme restart"));
    }

    #[test]
    fn the_run_tool_is_found_by_name_and_its_command_is_read_and_redacted() {
        assert!(is_run_tool("mcp__mozaic-act__terminal_run"));
        assert!(!is_run_tool("mcp__mozaic__terminal_commands"));
        assert!(!is_run_tool("Bash"));
        assert_eq!(
            claude_command(br#"{"command":" make test\n","terminal":"t"}"#).as_deref(),
            Some("make test")
        );
        assert_eq!(claude_command(br#"{"terminal":"t"}"#), None);
        let mut typing = Typing::default();
        typing.await_run("k1");
        assert!(typing.awaits_run("k1"));
        typing.claude_ran("k1", 1, "make".to_owned());
        assert!(!typing.awaits_run("k1"));
    }

    #[test]
    fn secrets_are_taken_out_of_a_line_and_the_terminals_remembered_stay_bounded() {
        let mut typing = Typing::default();
        let typed = typing
            .typed("t", 1, "curl -H 'Authorization: Bearer sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789' x")
            .unwrap();
        assert!(!typed.line.contains("sk-ant-api03"));
        for n in 0..100 {
            typing.typed(&format!("t{n}"), 1, "acme restart");
        }
        assert!(typing.last.len() <= TERMINALS);
    }
}
