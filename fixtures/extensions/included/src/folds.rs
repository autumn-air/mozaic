use mozaic_ui::{Block, Here, Included, IncludedOn};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::fixture_included::{Fold, Noted, PageReply, Upcasters};

#[derive(Default, Serialize, Deserialize)]
pub struct Page;

fn include(query: &str, on: Option<IncludedOn>) -> Block {
    Block::Include(Included {
        query: query.to_owned(),
        on,
        args: None,
    })
}

impl Fold for Page {
    fn noted(&mut self, _event: Event<Noted>) -> Result<(), String> {
        Ok(())
    }

    fn page(&self, here: Here) -> PageReply {
        let mut blocks = vec![Block::Heading {
            value: "Included".to_owned(),
        }];
        if let Some(terminal) = here
            .panels
            .iter()
            .find(|panel| panel.kind == "mozaic:terminal")
        {
            blocks.push(include(
                "mozaic:git/current-repo",
                Some(IncludedOn::Named {
                    value: terminal.panel.clone(),
                }),
            ));
        }
        blocks.push(include("mozaic:nothing/there", None));
        blocks
    }
}

impl Upcasters for Page {}
