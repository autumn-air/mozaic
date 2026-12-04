use proptest::strategy::Strategy as _;

use super::*;

pub const VERSION: &str = "0.1.0";

pub fn started() -> impl proptest::strategy::Strategy<Value = Started> {
    (proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()],).prop_map(|(command,)| Started { command })
}

pub fn finished() -> impl proptest::strategy::Strategy<Value = Finished> {
    (proptest::arbitrary::any::<i32>(),).prop_map(|(exit_code,)| Finished { exit_code })
}

pub fn any_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        started().prop_map(|value| ("fixture:shell/started", serde_json::to_value(value).expect("a generated value encodes"))),
        finished().prop_map(|value| ("fixture:shell/finished", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}
