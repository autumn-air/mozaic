use proptest::strategy::Strategy as _;

use super::*;

pub const VERSION: &str = "0.2.0";

pub fn block_id() -> impl proptest::strategy::Strategy<Value = BlockId> {
    proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]
}

pub fn block() -> impl proptest::strategy::Strategy<Value = Block> {
    (block_id(), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], proptest::option::of(proptest::arbitrary::any::<i32>()),).prop_map(|(block, command, exit_code,)| Block { block, command, exit_code })
}

pub fn run_error() -> impl proptest::strategy::Strategy<Value = RunError> {
    proptest::prop_oneof![
        proptest::strategy::Just(RunError::SessionBusy),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| RunError::Rejected { value }),
    ]
}

pub fn block_started() -> impl proptest::strategy::Strategy<Value = BlockStarted> {
    (block_id(), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()],).prop_map(|(block, command,)| BlockStarted { block, command })
}

pub fn block_exited() -> impl proptest::strategy::Strategy<Value = BlockExited> {
    (block_id(), proptest::option::of(proptest::arbitrary::any::<i32>()), proptest::prop_oneof![0u64..8, proptest::arbitrary::any::<u64>()].prop_map(mozaic_wit_json::U64),).prop_map(|(block, exit_code, duration_ms,)| BlockExited { block, exit_code, duration_ms })
}

pub fn session_busy() -> impl proptest::strategy::Strategy<Value = SessionBusy> {
    proptest::strategy::Just(SessionBusy {})
}

pub fn last_blocks() -> impl proptest::strategy::Strategy<Value = LastBlocks> {
    (proptest::arbitrary::any::<u32>(),).prop_map(|(count,)| LastBlocks { count })
}

pub fn any_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        block_started().prop_map(|value| ("mozaic:blocks/block-started", serde_json::to_value(value).expect("a generated value encodes"))),
        block_exited().prop_map(|value| ("mozaic:blocks/block-exited", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}

pub fn any_folded() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        block_started().prop_map(|value| ("mozaic:blocks/block-started", serde_json::to_value(value).expect("a generated value encodes"))),
        block_exited().prop_map(|value| ("mozaic:blocks/block-exited", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}

pub fn any_query() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        session_busy().prop_map(|value| ("mozaic:blocks/session-busy", serde_json::to_value(value).expect("a generated value encodes"))),
        last_blocks().prop_map(|value| ("mozaic:blocks/last-blocks", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}

pub mod v0_1_0 {
    use proptest::strategy::Strategy as _;

    use super::super::v0_1_0::*;

    pub const VERSION: &str = "0.1.0";

    pub fn block_id() -> impl proptest::strategy::Strategy<Value = BlockId> {
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]
    }

    pub fn run_error() -> impl proptest::strategy::Strategy<Value = RunError> {
        proptest::prop_oneof![
            proptest::strategy::Just(RunError::SessionBusy),
            proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| RunError::Rejected { value }),
        ]
    }

    pub fn block_started() -> impl proptest::strategy::Strategy<Value = BlockStarted> {
        (proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], block_id(),).prop_map(|(command, block,)| BlockStarted { command, block })
    }

    pub fn block_exited() -> impl proptest::strategy::Strategy<Value = BlockExited> {
        (block_id(), proptest::arbitrary::any::<i32>(),).prop_map(|(block, exit_code,)| BlockExited { block, exit_code })
    }

    pub fn any_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
        proptest::prop_oneof![
            block_started().prop_map(|value| ("mozaic:blocks/block-started", serde_json::to_value(value).expect("a generated value encodes"))),
            block_exited().prop_map(|value| ("mozaic:blocks/block-exited", serde_json::to_value(value).expect("a generated value encodes"))),
        ]
    }
}

pub fn any_old_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, &'static str, serde_json::Value)> {
    proptest::prop_oneof![
        v0_1_0::any_fact().prop_map(|(type_name, payload)| (v0_1_0::VERSION, type_name, payload)),
    ]
}
