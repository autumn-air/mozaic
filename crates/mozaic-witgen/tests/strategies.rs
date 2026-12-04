mod common;

use std::sync::LazyLock;

use mozaic_witgen::{Catalog, Entry, Validator, WitPackage};
use proptest::prelude::*;
use proptest::strategy::ValueTree;

#[allow(dead_code)]
mod terminal {
    include!("generated/mozaic_terminal.rs");

    pub mod strategies {
        include!("generated/mozaic_terminal_strategies.rs");
    }
}

#[allow(dead_code)]
mod blocks {
    include!("generated/mozaic_blocks.rs");

    pub mod strategies {
        include!("generated/mozaic_blocks_strategies.rs");
    }
}

const TERMINAL: &str = "tests/fixtures/terminal.wit";

static EVENT: LazyLock<Validator> = LazyLock::new(|| common::type_validator(TERMINAL, "event"));
static FIXTURE: LazyLock<Validator> = LazyLock::new(|| common::type_validator(TERMINAL, "fixture"));
static CURRENT: LazyLock<Catalog> = LazyLock::new(|| catalog("tests/fixtures/blocks/blocks.wit"));
static OLD: LazyLock<Catalog> =
    LazyLock::new(|| catalog("tests/fixtures/blocks/history/blocks@0.1.0.wit"));

fn catalog(wit: &str) -> Catalog {
    let wit = WitPackage::load(&common::path(wit)).unwrap();
    Catalog::new(&wit.resolve, wit.package).unwrap()
}

fn fact(catalog: &Catalog, type_name: &str, payload: &serde_json::Value) -> Result<(), String> {
    match catalog.get(type_name) {
        Some(Entry::Fact(validator)) => validator
            .validate(payload)
            .map_err(|invalid| invalid.to_string()),
        _ => Err(format!("`{type_name}` isn't a fact")),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(common::property_runs()))]

    #[test]
    fn every_generated_terminal_value_passes_its_validator(
        event in terminal::strategies::event(),
        fixture in terminal::strategies::fixture(),
    ) {
        prop_assert_eq!(EVENT.validate(&serde_json::to_value(&event).unwrap()), Ok(()));
        prop_assert_eq!(FIXTURE.validate(&serde_json::to_value(&fixture).unwrap()), Ok(()));
    }

    #[test]
    fn every_generated_fact_and_query_passes_the_catalog(
        (type_name, payload) in blocks::strategies::any_fact(),
        (query, args) in blocks::strategies::any_query(),
    ) {
        prop_assert_eq!(fact(&CURRENT, type_name, &payload), Ok(()));
        let Some(Entry::Query { args: validator, .. }) = CURRENT.get(query) else {
            panic!("`{query}` isn't a query");
        };
        prop_assert_eq!(validator.validate(&args), Ok(()));
    }

    #[test]
    fn every_generated_old_fact_passes_its_own_versions_catalog(
        (version, type_name, payload) in blocks::strategies::any_old_fact(),
    ) {
        prop_assert_eq!(version, OLD.version());
        prop_assert_eq!(fact(&OLD, type_name, &payload), Ok(()));
    }
}

#[test]
fn folded_facts_are_the_ones_the_fold_lists() {
    let mut runner = proptest::test_runner::TestRunner::default();
    for _ in 0..50 {
        let (type_name, _) = blocks::strategies::any_folded()
            .new_tree(&mut runner)
            .unwrap()
            .current();
        assert!(CURRENT.folds().iter().any(|folded| folded == type_name));
    }
}
