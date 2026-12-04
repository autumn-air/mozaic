#[allow(dead_code)]
mod events {
    include!("../../generated/blocks_events.rs");
}

use events::{Event, StreamItem, StreamState};

wit_bindgen::generate!({ world: "fold", path: "../wit/blocks.wit" });

struct Component;

impl Guest for Component {
    fn fold(state: Option<String>, event: String) -> Result<String, String> {
        let mut state: StreamState = match state {
            Some(json) => serde_json::from_str(&json).map_err(|e| e.to_string())?,
            None => StreamState { items: Vec::new(), cwd: String::new(), doc: None },
        };
        match serde_json::from_str::<Event>(&event).map_err(|e| e.to_string())? {
            Event::SessionStarted(started) => state.items.push(StreamItem::Restarted(started)),
            Event::CwdChanged { value } => state.cwd = value,
            Event::BlockFinished(block) => state.items.push(StreamItem::Block(block)),
            Event::AgentTurnFinished(turn) => state.items.push(StreamItem::AgentTurn(turn)),
            Event::DocOpened { value } => state.doc = Some(value),
            Event::DocClosed => state.doc = None,
            Event::StreamCleared { value } => state.items = vec![StreamItem::NewSession { value }],
            Event::BlockStarted(_) | Event::AgentTurnStarted(_) => {}
        }
        serde_json::to_string(&state).map_err(|e| e.to_string())
    }
}

export!(Component);
