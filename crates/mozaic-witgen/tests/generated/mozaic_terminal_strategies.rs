use proptest::strategy::Strategy as _;

use super::*;

pub const VERSION: &str = "0.1.0";

pub fn session_id() -> impl proptest::strategy::Strategy<Value = SessionId> {
    proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]
}

pub fn block_id() -> impl proptest::strategy::Strategy<Value = BlockId> {
    proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]
}

pub fn stream_kind() -> impl proptest::strategy::Strategy<Value = StreamKind> {
    proptest::prop_oneof![
        proptest::strategy::Just(StreamKind::Stdout),
        proptest::strategy::Just(StreamKind::Stderr),
    ]
}

pub fn block_flags() -> impl proptest::strategy::Strategy<Value = BlockFlags> {
    (proptest::arbitrary::any::<bool>(), proptest::arbitrary::any::<bool>(), proptest::arbitrary::any::<bool>(),).prop_map(|(collapsed, pinned, has_error,)| BlockFlags { collapsed, pinned, has_error })
}

pub fn block_started() -> impl proptest::strategy::Strategy<Value = BlockStarted> {
    (session_id(), block_id(), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], proptest::prop_oneof![0u64..8, proptest::arbitrary::any::<u64>()].prop_map(mozaic_wit_json::U64),).prop_map(|(session, block, command, cwd, started_at_ms,)| BlockStarted { session, block, command, cwd, started_at_ms })
}

pub fn block_exited() -> impl proptest::strategy::Strategy<Value = BlockExited> {
    (session_id(), block_id(), proptest::option::of(proptest::arbitrary::any::<i32>()), proptest::prop_oneof![0u64..8, proptest::arbitrary::any::<u64>()].prop_map(mozaic_wit_json::U64), block_flags(),).prop_map(|(session, block, exit_code, duration_ms, flags,)| BlockExited { session, block, exit_code, duration_ms, flags })
}

pub fn output_chunk() -> impl proptest::strategy::Strategy<Value = OutputChunk> {
    (block_id(), stream_kind(), proptest::collection::vec(proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], 0..4),).prop_map(|(block, stream, lines,)| OutputChunk { block, stream, lines })
}

pub fn cursor() -> impl proptest::strategy::Strategy<Value = Cursor> {
    (proptest::arbitrary::any::<i64>().prop_map(mozaic_wit_json::S64), proptest::arbitrary::any::<u32>(),).prop_map(|(line, column,)| Cursor { line, column })
}

pub fn cwd_source() -> impl proptest::strategy::Strategy<Value = CwdSource> {
    proptest::prop_oneof![
        proptest::strategy::Just(CwdSource::Prompt),
        proptest::arbitrary::any::<u32>().prop_map(|value| CwdSource::Process { value }),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| CwdSource::Manual { value }),
    ]
}

pub fn cwd_changed() -> impl proptest::strategy::Strategy<Value = CwdChanged> {
    (session_id(), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], cwd_source(), proptest::option::of(cursor()),).prop_map(|(session, path, source, cursor,)| CwdChanged { session, path, source, cursor })
}

pub fn sample() -> impl proptest::strategy::Strategy<Value = Sample> {
    (proptest::collection::vec(proptest::arbitrary::any::<u8>(), 0..16).prop_map(mozaic_wit_json::Bytes), proptest::arbitrary::any::<u8>(), (proptest::num::f64::POSITIVE | proptest::num::f64::NEGATIVE | proptest::num::f64::NORMAL | proptest::num::f64::SUBNORMAL | proptest::num::f64::ZERO).prop_map(mozaic_wit_json::F64), (proptest::num::f32::POSITIVE | proptest::num::f32::NEGATIVE | proptest::num::f32::NORMAL | proptest::num::f32::SUBNORMAL | proptest::num::f32::ZERO).prop_map(mozaic_wit_json::F32), proptest::arbitrary::any::<i8>(), proptest::arbitrary::any::<u16>(), proptest::arbitrary::any::<char>(), (proptest::arbitrary::any::<u32>(), proptest::arbitrary::any::<i16>(),), proptest::arbitrary::any::<bool>(),).prop_map(|(data, byte, ratio, scale, small, medium, first, span, enabled,)| Sample { data, byte, ratio, scale, small, medium, first, span, enabled })
}

pub fn event() -> impl proptest::strategy::Strategy<Value = Event> {
    proptest::prop_oneof![
        block_started().prop_map(Event::BlockStarted),
        block_exited().prop_map(Event::BlockExited),
        output_chunk().prop_map(Event::Output),
        cwd_changed().prop_map(Event::CwdChanged),
        sample().prop_map(Event::Sample),
        proptest::strategy::Just(Event::Cleared),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| Event::Renamed { value }),
    ]
}

pub fn run_error() -> impl proptest::strategy::Strategy<Value = RunError> {
    proptest::prop_oneof![
        session_id().prop_map(|value| RunError::SessionNotFound { value }),
        proptest::strategy::Just(RunError::SessionBusy),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| RunError::Rejected { value }),
    ]
}

pub fn run_reply() -> impl proptest::strategy::Strategy<Value = RunReply> {
    (proptest::prop_oneof![block_id().prop_map(|value| mozaic_wit_json::WitResult::Ok { value }), run_error().prop_map(|value| mozaic_wit_json::WitResult::Err { value })], proptest::prop_oneof![proptest::strategy::Just(()).prop_map(|value| mozaic_wit_json::WitResult::Ok { value }), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| mozaic_wit_json::WitResult::Err { value })],).prop_map(|(outcome, ack,)| RunReply { outcome, ack })
}

pub fn fixture() -> impl proptest::strategy::Strategy<Value = Fixture> {
    (proptest::collection::vec(event(), 0..4), proptest::collection::vec(run_reply(), 0..4),).prop_map(|(events, replies,)| Fixture { events, replies })
}
