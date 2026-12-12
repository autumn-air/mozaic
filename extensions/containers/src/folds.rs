use mozaic_ui::{Does, Entry, Item, Placing, Quiet, Sent};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_containers::{
    ChipReply, Container, Fold, PlacementReply, Runtime, RuntimePlaced, ShellPlaced, Upcasters,
    WhichRuntimeReply,
};

#[derive(Default, Serialize, Deserialize)]
pub struct Placed {
    container: Option<Container>,
    #[serde(default)]
    runtime: Option<Runtime>,
}

fn entry(label: &str, description: String, current: bool, request: &str) -> Entry {
    Entry {
        label: label.to_owned(),
        description: Some(description),
        current,
        does: Does::Request(Sent {
            request: request.to_owned(),
            payload: "{}".to_owned(),
        }),
        fold: None,
        shortcut: None,
    }
}

impl Fold for Placed {
    fn shell_placed(&mut self, event: Event<ShellPlaced>) -> Result<(), String> {
        self.container = event.payload.container;
        Ok(())
    }

    fn runtime_placed(&mut self, event: Event<RuntimePlaced>) -> Result<(), String> {
        self.runtime = event.payload.runtime;
        Ok(())
    }

    fn placement(&self) -> PlacementReply {
        self.container.clone()
    }

    fn which_runtime(&self) -> WhichRuntimeReply {
        self.runtime
    }

    fn chip(&self) -> ChipReply {
        let text = match (&self.container, self.runtime) {
            (Some(_), Some(Runtime::Apple)) => "Apple container",
            (Some(_), _) => "Docker",
            (None, _) => "This Mac",
        };
        let placed = self.container.is_some();
        Some(Item {
            text: text.to_owned(),
            detail: None,
            tone: None,
            menu: vec![entry(
                "This Mac",
                "A shell on your Mac".to_owned(),
                !placed,
                "use-mac",
            )],
            more: Some("more".to_owned()),
            placing: Some(Placing {
                quiet: (!placed).then_some(Quiet::MenuOnly),
                section: Some("Runs on".to_owned()),
                inline: true,
                hover: None,
            }),
        })
    }
}

impl Upcasters for Placed {}
