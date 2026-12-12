use proptest::strategy::Strategy as _;

use super::*;

pub const VERSION: &str = "0.1.0";

pub fn label() -> impl proptest::strategy::Strategy<Value = Label> {
    proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()]
}

pub fn marks() -> impl proptest::strategy::Strategy<Value = Marks> {
    (proptest::arbitrary::any::<bool>(), proptest::arbitrary::any::<bool>(),).prop_map(|(bold, faint,)| Marks { bold, faint })
}

pub fn tone() -> impl proptest::strategy::Strategy<Value = Tone> {
    proptest::prop_oneof![
        proptest::strategy::Just(Tone::Calm),
        proptest::strategy::Just(Tone::Loud),
    ]
}

pub fn shape() -> impl proptest::strategy::Strategy<Value = Shape> {
    proptest::prop_oneof![
        proptest::strategy::Just(Shape::Dot),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| Shape::Line { value }),
    ]
}

pub fn plain() -> impl proptest::strategy::Strategy<Value = Plain> {
    (label(), proptest::prop_oneof![0u64..8, proptest::arbitrary::any::<u64>()].prop_map(mozaic_wit_json::U64), (proptest::num::f32::POSITIVE | proptest::num::f32::NEGATIVE | proptest::num::f32::NORMAL | proptest::num::f32::SUBNORMAL | proptest::num::f32::ZERO).prop_map(mozaic_wit_json::F32), proptest::collection::vec(proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()], 0..4), proptest::option::of(tone()), marks(),).prop_map(|(name, count, ratio, tags, note, marks,)| Plain { name, count, ratio, tags, note, marks })
}

pub fn nested() -> impl proptest::strategy::Strategy<Value = Nested> {
    (plain(), proptest::option::of(shape()),).prop_map(|(inner, extra,)| Nested { inner, extra })
}

pub fn mood() -> impl proptest::strategy::Strategy<Value = Mood> {
    proptest::prop_oneof![
        proptest::strategy::Just(Mood::Plain),
        proptest::strategy::Just(Mood::Odd),
    ]
}

pub fn pick() -> impl proptest::strategy::Strategy<Value = Pick> {
    proptest::prop_oneof![
        proptest::strategy::Just(Pick::None),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| Pick::One { value }),
    ]
}

pub fn carried() -> impl proptest::strategy::Strategy<Value = Carried> {
    proptest::prop_oneof![
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| Carried::One { value }),
        proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| Carried::Named { value }),
    ]
}

pub fn with_marked_enum() -> impl proptest::strategy::Strategy<Value = WithMarkedEnum> {
    (mood(),).prop_map(|(mood,)| WithMarkedEnum { mood })
}

pub fn with_marked_variant() -> impl proptest::strategy::Strategy<Value = WithMarkedVariant> {
    (pick(), carried(),).prop_map(|(pick, carried,)| WithMarkedVariant { pick, carried })
}

pub fn with_enum() -> impl proptest::strategy::Strategy<Value = WithEnum> {
    (tone(),).prop_map(|(tone,)| WithEnum { tone })
}

pub fn with_variant() -> impl proptest::strategy::Strategy<Value = WithVariant> {
    (shape(),).prop_map(|(shape,)| WithVariant { shape })
}

pub fn with_nested_enum() -> impl proptest::strategy::Strategy<Value = WithNestedEnum> {
    (with_enum(),).prop_map(|(inner,)| WithNestedEnum { inner })
}

pub fn with_char() -> impl proptest::strategy::Strategy<Value = WithChar> {
    (proptest::arbitrary::any::<char>(),).prop_map(|(letter,)| WithChar { letter })
}

pub fn with_result() -> impl proptest::strategy::Strategy<Value = WithResult> {
    (proptest::prop_oneof![proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| mozaic_wit_json::WitResult::Ok { value }), proptest::prop_oneof!["[ab]?", proptest::arbitrary::any::<String>()].prop_map(|value| mozaic_wit_json::WitResult::Err { value })],).prop_map(|(outcome,)| WithResult { outcome })
}
