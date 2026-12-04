use mozaic_reactor::Restarted;
use mozaic_terminal::{BlockFinished, LastBlocks};
use mozaic_wit_json::Event;

use crate::me_command_log::{CommandNoted, PACKAGE, Reactor, Settings};

const STREAM: &str = PACKAGE;

#[derive(Default)]
pub struct Logger;

fn logged(settings: &Settings, command: &str, exit_code: Option<i32>) -> bool {
    let first = command.split_whitespace().next().unwrap_or_default();
    let failed = exit_code.is_some_and(|code| code != 0);
    (failed || !settings.failures_only) && !settings.skipped.iter().any(|skipped| skipped == first)
}

impl Restarted for Logger {}

impl Reactor for Logger {
    fn block_finished(&mut self, event: Event<BlockFinished>) -> Result<(), String> {
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        let Some(block) = mozaic_reactor::query(&event.stream, &LastBlocks { count: 1 })?.pop()
        else {
            return Ok(());
        };
        if !logged(&settings, &block.command, block.exit_code) {
            return Ok(());
        }
        let entry = CommandNoted {
            command: block.command,
            folder: block.cwd,
            exit_code: block.exit_code,
        };
        mozaic_reactor::emit(STREAM, &entry, Some(&event.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_choose_which_commands_are_logged() {
        let defaults = Settings::defaults();
        assert!(logged(&defaults, "cargo test", Some(0)));
        assert!(!logged(&defaults, "ls -la", Some(0)));
        let failures = Settings {
            failures_only: true,
            skipped: Vec::new(),
        };
        assert!(logged(&failures, "cargo test", Some(101)));
        assert!(!logged(&failures, "cargo test", Some(0)));
    }
}
