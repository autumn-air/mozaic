use mozaic_wit_json::{Event, U64};
use serde::{Deserialize, Serialize};

#[allow(dead_code)]
mod blocks {
    include!("../../../../crates/mozaic-witgen/tests/generated/mozaic_blocks.rs");
}

use blocks::{Block, BlockExited, BlockStarted, LastBlocksReply, SessionBusyReply, v0_1_0};

#[derive(Default, Serialize, Deserialize)]
struct Blocks {
    #[cfg_attr(
        feature = "forgets-exit-codes",
        serde(serialize_with = "broken::forget_exit_codes")
    )]
    blocks: Vec<Block>,
    #[serde(default, with = "held")]
    held: Vec<u8>,
}

mod held {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(held: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(held.len() as u64)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        Ok(vec![1; usize::deserialize(deserializer)?])
    }
}

impl blocks::Fold for Blocks {
    fn block_started(&mut self, event: Event<BlockStarted>) -> Result<(), String> {
        match event.payload.command.as_str() {
            "trap" => panic!("the host test asked this fold to trap"),
            "refuse" => return Err("the host test asked this fold to refuse".into()),
            command => {
                if let Some(bytes) = command
                    .strip_prefix("hold ")
                    .and_then(|bytes| bytes.parse().ok())
                {
                    self.held = vec![1; bytes];
                    return Ok(());
                }
            }
        }
        self.blocks.push(Block {
            block: event.payload.block,
            command: broken::command(event.payload.command),
            exit_code: None,
        });
        Ok(())
    }

    fn block_exited(&mut self, event: Event<BlockExited>) -> Result<(), String> {
        if let Some(block) = self
            .blocks
            .iter_mut()
            .rev()
            .find(|block| block.block == event.payload.block)
        {
            block.exit_code = event.payload.exit_code;
        }
        Ok(())
    }

    fn session_busy(&self) -> SessionBusyReply {
        self.blocks
            .last()
            .is_some_and(|block| block.exit_code.is_none())
    }

    fn last_blocks(&self, count: u32) -> LastBlocksReply {
        let start = self.blocks.len().saturating_sub(count as usize);
        self.blocks[start..].to_vec()
    }
}

impl blocks::Upcasters for Blocks {
    fn block_exited_0_1_0(old: v0_1_0::BlockExited) -> BlockExited {
        BlockExited {
            block: old.block,
            exit_code: Some(old.exit_code),
            duration_ms: U64(broken::upcast_duration()),
        }
    }
}

mod broken {
    #[cfg(feature = "forgets-exit-codes")]
    pub fn forget_exit_codes<S: serde::Serializer>(
        blocks: &[super::Block],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        use serde::Serialize;
        let forgotten: Vec<super::Block> = blocks
            .iter()
            .map(|block| super::Block {
                exit_code: None,
                ..block.clone()
            })
            .collect();
        forgotten.serialize(serializer)
    }

    #[cfg(feature = "traps-on-empty-commands")]
    pub fn command(command: String) -> String {
        assert!(
            !command.is_empty(),
            "the broken fold traps on an empty command"
        );
        command
    }

    #[cfg(feature = "shares-state-across-streams")]
    pub fn command(command: String) -> String {
        thread_local! {
            static STARTED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        }
        let started = STARTED.get() + 1;
        STARTED.set(started);
        format!("{command}#{started}")
    }

    #[cfg(not(any(
        feature = "traps-on-empty-commands",
        feature = "shares-state-across-streams"
    )))]
    pub fn command(command: String) -> String {
        command
    }

    #[cfg(feature = "upcasts-differently-twice")]
    pub fn upcast_duration() -> u64 {
        thread_local! {
            static UPCASTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        }
        let upcasts = UPCASTS.get() + 1;
        UPCASTS.set(upcasts);
        upcasts
    }

    #[cfg(not(feature = "upcasts-differently-twice"))]
    pub fn upcast_duration() -> u64 {
        0
    }
}

mozaic_fold::fold!(Blocks, blocks);
