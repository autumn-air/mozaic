use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::fixture_echo::{Echoed, EchoesReply, Fold, Upcasters};

#[derive(Default, Serialize, Deserialize)]
pub struct Echoes {
    texts: Vec<String>,
}

impl Fold for Echoes {
    fn echoed(&mut self, event: Event<Echoed>) -> Result<(), String> {
        self.texts.push(event.payload.text);
        Ok(())
    }

    fn echoes(&self, count: u32) -> EchoesReply {
        let skip = self.texts.len().saturating_sub(count as usize);
        self.texts[skip..].to_vec()
    }
}

impl Upcasters for Echoes {}
