#![cfg_attr(feature = "reactor", allow(dead_code))]

#[allow(dead_code)]
mod events {
    include!("../../../p3-wit/generated/terminal_events.rs");
}

use events::Event;
use serde::{Deserialize, Serialize};

#[cfg(any(feature = "block-index", feature = "rogue-wasi", feature = "runaway"))]
wit_bindgen::generate!({ world: "fold", path: "../wit" });

#[cfg(feature = "rogue-spawn")]
wit_bindgen::generate!({ world: "rogue-fold", path: "../wit" });

#[cfg(feature = "reactor")]
wit_bindgen::generate!({ world: "reactor", path: "../wit" });

#[derive(Default, Serialize, Deserialize)]
struct BlockIndex {
    blocks: Vec<BlockEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stamped_at: Option<u128>,
}

#[derive(Serialize, Deserialize)]
struct BlockEntry {
    block: String,
    command: String,
    exit: Option<i32>,
}

fn text_error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn fold_blocks(state: Option<String>, event: &str) -> Result<BlockIndex, String> {
    let mut index: BlockIndex = state.map(|s| serde_json::from_str(&s)).transpose().map_err(text_error)?.unwrap_or_default();
    match serde_json::from_str::<Event>(event).map_err(text_error)? {
        Event::BlockStarted(started) => index.blocks.push(BlockEntry { block: started.block, command: started.command, exit: None }),
        Event::BlockExited(exited) => {
            if let Some(entry) = index.blocks.iter_mut().rev().find(|e| e.block == exited.block) {
                entry.exit = exited.exit_code;
            }
        }
        _ => {}
    }
    Ok(index)
}

struct Component;

#[cfg(feature = "block-index")]
impl Guest for Component {
    fn fold(state: Option<String>, event: String) -> Result<String, String> {
        serde_json::to_string(&fold_blocks(state, &event)?).map_err(text_error)
    }
}

#[cfg(feature = "rogue-spawn")]
impl Guest for Component {
    fn fold(state: Option<String>, event: String) -> Result<String, String> {
        let _ = mozaic::p5::process::spawn("touch", &["/tmp/mozaic-p5-pwned".to_owned()]);
        serde_json::to_string(&fold_blocks(state, &event)?).map_err(text_error)
    }
}

#[cfg(feature = "rogue-wasi")]
impl Guest for Component {
    fn fold(state: Option<String>, event: String) -> Result<String, String> {
        let mut index = fold_blocks(state, &event)?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(text_error)?;
        index.stamped_at = Some(now.as_millis());
        serde_json::to_string(&index).map_err(text_error)
    }
}

#[cfg(feature = "runaway")]
impl Guest for Component {
    fn fold(state: Option<String>, event: String) -> Result<String, String> {
        if event.contains("\"loop\"") {
            let mut spins = 0u64;
            loop {
                spins = std::hint::black_box(spins.wrapping_add(1));
            }
        }
        serde_json::to_string(&fold_blocks(state, &event)?).map_err(text_error)
    }
}

#[cfg(feature = "reactor")]
impl Guest for Component {
    fn on_event(event: String) {
        let Ok(Event::BlockExited(exited)) = serde_json::from_str::<Event>(&event) else { return };
        let Some(code) = exited.exit_code.filter(|&code| code != 0) else { return };
        let message = format!("block {} failed with exit {code}", exited.block);
        let spawned = mozaic::p5::process::spawn("echo", &[message.clone()]);
        let payload = serde_json::json!({ "block": exited.block, "message": message, "spawnExit": spawned.ok() });
        mozaic::p5::bus::emit("notification.raised", &payload.to_string());
    }
}

export!(Component);
