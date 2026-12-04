use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::fixture_provider::{Fold, Provided, ProvisionsReply, Upcasters};

#[derive(Default, Serialize, Deserialize)]
pub struct Provisions {
    provided: Vec<String>,
}

impl Fold for Provisions {
    fn provided(&mut self, event: Event<Provided>) -> Result<(), String> {
        let Provided { provider, fallback } = event.payload;
        let kind = if fallback { "fallback" } else { "first" };
        self.provided.push(format!("{kind} {provider}"));
        Ok(())
    }

    fn provisions(&self) -> ProvisionsReply {
        self.provided.clone()
    }
}

impl Upcasters for Provisions {}
