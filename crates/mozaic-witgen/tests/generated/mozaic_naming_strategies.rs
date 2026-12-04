use proptest::strategy::Strategy as _;

use super::*;

pub const VERSION: &str = "0.1.0";

pub fn any() -> impl proptest::strategy::Strategy<Value = Any> {
    (proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], proptest::arbitrary::any::<u32>(), proptest::arbitrary::any::<bool>(), proptest::option::of(proptest::arbitrary::any::<u32>()), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()],).prop_map(|(r#type, self_, r#gen, r#try, url_path, path_url,)| Any { r#type, self_, r#gen, r#try, url_path, path_url })
}

pub fn mode() -> impl proptest::strategy::Strategy<Value = Mode> {
    proptest::prop_oneof![
        proptest::strategy::Just(Mode::URLCase),
        proptest::strategy::Just(Mode::Self_),
        proptest::strategy::Just(Mode::Plain),
    ]
}

pub fn shape() -> impl proptest::strategy::Strategy<Value = Shape> {
    proptest::prop_oneof![
        proptest::arbitrary::any::<u32>().prop_map(|value| Shape::URLBox { value }),
        proptest::strategy::Just(Shape::Self_),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| Shape::Crate { value }),
    ]
}

pub fn marks() -> impl proptest::strategy::Strategy<Value = Marks> {
    (proptest::arbitrary::any::<bool>(), proptest::arbitrary::any::<bool>(),).prop_map(|(url_seen, super_,)| Marks { url_seen, super_ })
}

pub fn strategy() -> impl proptest::strategy::Strategy<Value = Strategy> {
    (proptest::arbitrary::any::<u32>(),).prop_map(|(just,)| Strategy { just })
}

pub fn noted() -> impl proptest::strategy::Strategy<Value = Noted> {
    (any(), mode(), shape(), marks(), strategy(),).prop_map(|(item, mode, shape, marks, strategy,)| Noted { item, mode, shape, marks, strategy })
}

pub fn lookup() -> impl proptest::strategy::Strategy<Value = Lookup> {
    (proptest::arbitrary::any::<u32>(), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], proptest::arbitrary::any::<u32>(),).prop_map(|(state, args, asked,)| Lookup { state, args, asked })
}

pub fn any_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        noted().prop_map(|value| ("mozaic:naming/noted", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}

pub fn any_folded() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        noted().prop_map(|value| ("mozaic:naming/noted", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}

pub fn any_query() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        lookup().prop_map(|value| ("mozaic:naming/lookup", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}
