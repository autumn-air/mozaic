use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::fixture_problem::{BrokenReply, Fold, Noted, Upcasters};

#[derive(Default, Serialize, Deserialize)]
pub struct Broken;

impl Fold for Broken {
    fn noted(&mut self, _event: Event<Noted>) -> Result<(), String> {
        Ok(())
    }

    fn broken(&self) -> BrokenReply {
        panic!("this page always crashes")
    }
}

impl Upcasters for Broken {}
