use mozaic_ui::{Block, ListEntry, Listing, Row, Sent};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::fixture_unfold::{Fold, Noted, TodayReply, Upcasters};

#[derive(Default, Serialize, Deserialize)]
pub struct Today;

fn entry(key: &str, label: &str) -> ListEntry {
    ListEntry {
        row: Row {
            label: label.to_owned(),
            ..Default::default()
        },
        key: Some(key.to_owned()),
        unfold: Some(Sent {
            request: "detail".to_owned(),
            payload: format!("{{\"id\":\"{key}\"}}"),
        }),
        ..Default::default()
    }
}

impl Fold for Today {
    fn noted(&mut self, _event: Event<Noted>) -> Result<(), String> {
        Ok(())
    }

    fn today(&self) -> TodayReply {
        vec![Block::Listing(Listing {
            entries: vec![
                entry("build", "Fix the build"),
                entry("missing", "Review the notes"),
            ],
            ..Default::default()
        })]
    }
}

impl Upcasters for Today {}
