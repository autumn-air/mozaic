mod common;

use std::sync::LazyLock;

use mozaic_wit_json::Event;
use mozaic_witgen::{Catalog, Entry, WitPackage};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[allow(dead_code)]
mod naming {
    include!("generated/mozaic_naming.rs");

    pub mod strategies {
        include!("generated/mozaic_naming_strategies.rs");
    }
}

use naming::*;

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let wit = WitPackage::load(&common::path("tests/fixtures/naming/naming.wit")).unwrap();
    Catalog::new(&wit.resolve, wit.package).unwrap()
});

fn valid_fact(payload: &serde_json::Value) -> Result<(), String> {
    match CATALOG.get("mozaic:naming/noted") {
        Some(Entry::Fact(validator)) => validator
            .validate(payload)
            .map_err(|invalid| invalid.to_string()),
        _ => Err("`noted` isn't a fact".into()),
    }
}

fn noted() -> Noted {
    Noted {
        item: Any {
            r#type: "t".into(),
            self_: 1,
            r#gen: true,
            r#try: Some(2),
            url_path: "/a".into(),
            path_url: "/b".into(),
        },
        mode: Mode::URLCase,
        shape: Shape::URLBox { value: 3 },
        marks: Marks {
            url_seen: true,
            super_: false,
        },
        strategy: naming::Strategy { just: 4 },
    }
}

#[test]
fn rust_writes_the_keys_typescript_and_the_validator_use() {
    let json = serde_json::to_value(noted()).unwrap();
    assert_eq!(
        json,
        json!({
            "item": {"type": "t", "self": 1, "gen": true, "try": 2, "URLPath": "/a", "pathURL": "/b"},
            "mode": "URLCase",
            "shape": {"_tag": "URLBox", "value": 3},
            "marks": {"URLSeen": true, "super": false},
            "strategy": {"just": 4},
        })
    );
    assert_eq!(valid_fact(&json), Ok(()));
    assert_eq!(serde_json::from_value::<Noted>(json).unwrap(), noted());
}

#[test]
fn cases_named_after_rust_keywords_keep_their_wit_names() {
    assert_eq!(serde_json::to_value(Mode::Self_).unwrap(), json!("self"));
    assert_eq!(
        serde_json::to_value(Shape::Self_).unwrap(),
        json!({"_tag": "self"})
    );
    assert_eq!(
        serde_json::to_value(Shape::Crate { value: "c".into() }).unwrap(),
        json!({"_tag": "crate", "value": "c"})
    );
}

#[derive(Default, Serialize, Deserialize)]
struct Notes {
    count: u32,
}

impl Fold for Notes {
    fn noted(&mut self, _event: Event<Noted>) -> Result<(), String> {
        self.count += 1;
        Ok(())
    }

    fn lookup(&self, state: u32, args: String, asked: u32) -> LookupReply {
        self.count + state + asked + u32::try_from(args.len()).unwrap()
    }
}

#[test]
fn query_parameters_named_like_the_generated_locals_still_route() {
    let answer = query(
        &Notes { count: 1 },
        "mozaic:naming/lookup",
        r#"{"state": 2, "args": "abc", "asked": 4}"#,
    );
    assert_eq!(answer, Ok("10".into()));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(common::property_runs()))]

    #[test]
    fn every_generated_fact_passes_its_validator((type_name, payload) in naming::strategies::any_fact()) {
        prop_assert_eq!(type_name, "mozaic:naming/noted");
        prop_assert_eq!(valid_fact(&payload), Ok(()));
    }
}
