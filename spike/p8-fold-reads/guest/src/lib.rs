use std::cell::RefCell;
use std::collections::HashMap;

#[cfg(feature = "whole")]
wit_bindgen::generate!({ world: "whole", path: "../wit" });
#[cfg(feature = "queries")]
wit_bindgen::generate!({ world: "queries", path: "../wit" });
#[cfg(feature = "view")]
wit_bindgen::generate!({ world: "view", path: "../wit" });

#[cfg(feature = "blocks")]
mod model {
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

    #[cfg(feature = "queries")]
    #[derive(Deserialize)]
    struct LastBlocks {
        count: usize,
    }

    #[cfg(feature = "view")]
    #[derive(Serialize)]
    struct View<'a> {
        running: Option<&'a str>,
        blocks: usize,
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

        #[cfg(any(feature = "queries", feature = "view"))]
        fn running(&self) -> Option<&Block> {
            self.blocks.last().filter(|block| block.exit.is_none())
        }

        #[cfg(feature = "queries")]
        pub fn query(&self, name: &str, args: &str) -> Result<String, String> {
            let answer = match name {
                "session-busy" => serde_json::to_string(&self.running().is_some()),
                "last-blocks" => {
                    let LastBlocks { count } = serde_json::from_str(args).map_err(|error| error.to_string())?;
                    serde_json::to_string(&self.blocks[self.blocks.len().saturating_sub(count)..])
                }
                other => return Err(format!("no query `{other}`")),
            };
            answer.map_err(|error| error.to_string())
        }

        #[cfg(feature = "view")]
        pub fn view(&self) -> String {
            let view = View {
                running: self.running().map(|block| block.block.as_str()),
                blocks: self.blocks.len(),
            };
            serde_json::to_string(&view).unwrap_or_default()
        }
    }
}

#[cfg(feature = "tiny")]
mod model {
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

        #[cfg(feature = "queries")]
        pub fn query(&self, name: &str, _args: &str) -> Result<String, String> {
            match name {
                "count" => Ok(self.events.to_string()),
                other => Err(format!("no query `{other}`")),
            }
        }

        #[cfg(feature = "view")]
        pub fn view(&self) -> String {
            format!(r#"{{"events":{}}}"#, self.events)
        }
    }
}

use model::State;

thread_local! {
    static STREAMS: RefCell<HashMap<String, State>> = RefCell::default();
}

fn applied(stream: String, event: &str) -> Result<(), String> {
    STREAMS.with_borrow_mut(|streams| streams.entry(stream).or_default().apply(event))
}

struct Fold;

impl exports::mozaic::p8::state::Guest for Fold {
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
}

#[cfg(not(feature = "view"))]
impl Guest for Fold {
    fn apply(stream: String, event: String) -> Result<(), String> {
        applied(stream, &event)
    }

    #[cfg(feature = "queries")]
    fn query(stream: String, name: String, args: String) -> Result<String, String> {
        STREAMS.with_borrow(|streams| {
            streams
                .get(&stream)
                .ok_or_else(|| format!("no stream `{stream}`"))?
                .query(&name, &args)
        })
    }
}

#[cfg(feature = "view")]
impl Guest for Fold {
    fn apply(stream: String, event: String) -> Result<Option<String>, String> {
        applied(stream.clone(), &event)?;
        Ok(STREAMS.with_borrow(|streams| streams.get(&stream).map(State::view)))
    }
}

export!(Fold);
