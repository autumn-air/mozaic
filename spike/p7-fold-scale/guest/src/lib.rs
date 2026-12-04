use std::cell::RefCell;
use std::collections::HashMap;

wit_bindgen::generate!({ world: "fold", path: "../wit" });

#[cfg(feature = "blocks")]
mod state {
    use serde::{Deserialize, Serialize};

    #[derive(Default, Serialize, Deserialize)]
    pub struct State {
        blocks: Vec<Block>,
    }

    #[derive(Serialize, Deserialize)]
    struct Block {
        block: String,
        command: String,
        exit: Option<i32>,
    }

    #[derive(Deserialize)]
    #[serde(tag = "type", rename_all = "kebab-case")]
    enum Event {
        BlockStarted { block: String, command: String },
        BlockExited { block: String, exit: i32 },
    }

    impl State {
        pub fn apply(&mut self, event: &str) -> Result<(), String> {
            match serde_json::from_str(event).map_err(|error| error.to_string())? {
                Event::BlockStarted { block, command } => self.blocks.push(Block {
                    block,
                    command,
                    exit: None,
                }),
                Event::BlockExited { block, exit } => {
                    if let Some(entry) = self.blocks.iter_mut().rev().find(|entry| entry.block == block) {
                        entry.exit = Some(exit);
                    }
                }
            }
            Ok(())
        }

        pub fn encode(&self) -> Vec<u8> {
            serde_json::to_vec(self).unwrap_or_default()
        }

        pub fn decode(bytes: &[u8]) -> Result<Self, String> {
            serde_json::from_slice(bytes).map_err(|error| error.to_string())
        }
    }
}

#[cfg(feature = "tiny")]
mod state {
    #[derive(Default)]
    pub struct State {
        events: u64,
    }

    impl State {
        pub fn apply(&mut self, _event: &str) -> Result<(), String> {
            self.events += 1;
            Ok(())
        }

        pub fn encode(&self) -> Vec<u8> {
            self.events.to_le_bytes().to_vec()
        }

        pub fn decode(bytes: &[u8]) -> Result<Self, String> {
            let events = bytes.try_into().map_err(|_| "a snapshot is 8 bytes".to_owned())?;
            Ok(State { events: u64::from_le_bytes(events) })
        }
    }
}

use state::State;

thread_local! {
    static STREAMS: RefCell<HashMap<String, State>> = RefCell::default();
}

struct Fold;

impl Guest for Fold {
    fn apply(stream: String, event: String) -> Result<(), String> {
        STREAMS.with_borrow_mut(|streams| streams.entry(stream).or_default().apply(&event))
    }

    fn snapshot(stream: String) -> Vec<u8> {
        STREAMS.with_borrow(|streams| streams.get(&stream).map(State::encode).unwrap_or_default())
    }

    fn restore(stream: String, state: Vec<u8>) -> Result<(), String> {
        let state = State::decode(&state)?;
        STREAMS.with_borrow_mut(|streams| streams.insert(stream, state));
        Ok(())
    }

    fn close(stream: String) {
        STREAMS.with_borrow_mut(|streams| streams.remove(&stream));
    }

    fn fold(state: Option<Vec<u8>>, event: String) -> Result<Vec<u8>, String> {
        Self::fold_all(state, vec![event])
    }

    fn fold_all(state: Option<Vec<u8>>, events: Vec<String>) -> Result<Vec<u8>, String> {
        let mut state = state.map(|bytes| State::decode(&bytes)).transpose()?.unwrap_or_default();
        for event in &events {
            state.apply(event)?;
        }
        Ok(state.encode())
    }
}

export!(Fold);
