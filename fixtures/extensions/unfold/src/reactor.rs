use mozaic_reactor::Restarted;
use mozaic_ui::Block;
use mozaic_wit_json::Answer;

use crate::fixture_unfold::{Detail, DetailReply, Reactor};
use mozaic_wit_json::Event;

#[derive(Default)]
pub struct Unfold;

impl Reactor for Unfold {
    fn detail(&mut self, event: Event<Detail>) -> Result<Answer<DetailReply>, String> {
        let reply = if event.payload.id == "missing" {
            DetailReply::Err {
                value: "no detail for this row yet".to_owned(),
            }
        } else {
            DetailReply::Ok {
                value: vec![Block::Text {
                    value: "All 12 checks pass".to_owned(),
                }],
            }
        };
        Ok(Answer::Now(reply))
    }
}

impl Restarted for Unfold {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        Ok(())
    }
}
