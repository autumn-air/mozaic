use proptest::strategy::Strategy as _;

use super::*;

pub const VERSION: &str = "0.2.0";

pub fn maybe_note() -> impl proptest::strategy::Strategy<Value = MaybeNote> {
    proptest::option::of(proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()])
}

pub fn marks() -> impl proptest::strategy::Strategy<Value = Marks> {
    (proptest::arbitrary::any::<bool>(),).prop_map(|(bold,)| Marks { bold })
}

pub fn row() -> impl proptest::strategy::Strategy<Value = Row> {
    (proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], proptest::option::of(proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]), maybe_note(), marks(),).prop_map(|(label, note, aliased, marks,)| Row { label, note, aliased, marks })
}

pub fn picked() -> impl proptest::strategy::Strategy<Value = Picked> {
    proptest::prop_oneof![
        row().prop_map(Picked::Row),
        proptest::option::of(proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]).prop_map(|value| Picked::Note { value }),
    ]
}

pub fn nested() -> impl proptest::strategy::Strategy<Value = Nested> {
    (proptest::collection::vec(proptest::option::of(proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]), 0..4), (proptest::option::of(proptest::arbitrary::any::<u32>()), proptest::arbitrary::any::<u32>(),), picked(),).prop_map(|(notes, pair, picked,)| Nested { notes, pair, picked })
}

pub fn row_added() -> impl proptest::strategy::Strategy<Value = RowAdded> {
    (row(),).prop_map(|(row,)| RowAdded { row })
}

pub fn rows() -> impl proptest::strategy::Strategy<Value = Rows> {
    (proptest::option::of(proptest::arbitrary::any::<u32>()), maybe_note(),).prop_map(|(after, note,)| Rows { after, note })
}

pub fn nested_rows() -> impl proptest::strategy::Strategy<Value = NestedRows> {
    proptest::strategy::Just(NestedRows {})
}

pub fn any_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        row_added().prop_map(|value| ("mozaic:options/row-added", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}

pub fn any_folded() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        row_added().prop_map(|value| ("mozaic:options/row-added", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}

pub fn any_query() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {
    proptest::prop_oneof![
        rows().prop_map(|value| ("mozaic:options/rows", serde_json::to_value(value).expect("a generated value encodes"))),
        nested_rows().prop_map(|value| ("mozaic:options/nested-rows", serde_json::to_value(value).expect("a generated value encodes"))),
    ]
}
