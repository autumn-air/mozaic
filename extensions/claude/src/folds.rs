use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_claude::{
    AdapterInstalled, ClaudeUnavailable, CurrentStatusReply, Fold, Status, Upcasters,
};

#[derive(Serialize, Deserialize)]
pub struct Claude {
    status: Status,
}

impl Default for Claude {
    fn default() -> Self {
        Claude {
            status: Status {
                claude: None,
                adapter: None,
            },
        }
    }
}

impl Fold for Claude {
    fn adapter_installed(&mut self, event: Event<AdapterInstalled>) -> Result<(), String> {
        let installed = event.payload;
        self.status = Status {
            claude: Some(installed.claude),
            adapter: Some(installed.adapter),
        };
        Ok(())
    }

    fn claude_unavailable(&mut self, _event: Event<ClaudeUnavailable>) -> Result<(), String> {
        Ok(())
    }

    fn current_status(&self) -> CurrentStatusReply {
        self.status.clone()
    }
}

impl Upcasters for Claude {}
