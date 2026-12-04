use proptest::strategy::Strategy as _;

use super::*;

pub const VERSION: &str = "0.1.0";

pub fn noted() -> impl proptest::strategy::Strategy<Value = Noted> {
    (proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()],).prop_map(|(text,)| Noted { text })
}

pub fn any_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        noted().prop_map(|value| ("fixture:watcher/noted", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}
