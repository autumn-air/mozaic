use mozaic_fold_test::{
    Subject, each_stream_folds_alone_and_closes_alone, every_sequence_folds, fixture_fold,
    old_events_upcast_to_valid_current_ones, snapshot_plus_tail_equals_full_replay,
};
use mozaic_witgen::{Catalog, Entry, WitPackage};

#[allow(dead_code)]
mod blocks {
    include!("../../mozaic-witgen/tests/generated/mozaic_blocks.rs");

    pub mod strategies {
        include!("../../mozaic-witgen/tests/generated/mozaic_blocks_strategies.rs");
    }
}

use blocks::strategies;

fn catalog() -> Catalog {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mozaic-witgen/tests/fixtures/blocks/blocks.wit");
    let wit = WitPackage::load(&path).unwrap();
    Catalog::new(&wit.resolve, wit.package).unwrap()
}

fn subject() -> (Subject, Catalog) {
    let catalog = catalog();
    let subject = Subject::new(
        &fixture_fold("blocks"),
        "mozaic:blocks",
        strategies::VERSION,
        catalog.folds(),
    )
    .unwrap();
    (subject, catalog)
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_blocks_fold_replays_the_same_from_any_snapshot() {
    let (subject, _) = subject();
    snapshot_plus_tail_equals_full_replay(
        &subject,
        strategies::any_folded(),
        strategies::any_query(),
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_blocks_fold_folds_every_sequence() {
    let (subject, _) = subject();
    every_sequence_folds(&subject, strategies::any_folded(), strategies::any_query());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_blocks_fold_keeps_each_stream_to_itself() {
    let (subject, _) = subject();
    each_stream_folds_alone_and_closes_alone(
        &subject,
        strategies::any_folded(),
        strategies::any_query(),
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_blocks_fold_upcasts_every_old_event() {
    let (subject, catalog) = subject();
    old_events_upcast_to_valid_current_ones(
        &subject,
        strategies::any_old_fact(),
        |type_name, payload| match catalog.get(type_name) {
            Some(Entry::Fact(validator)) => validator
                .validate(payload)
                .map_err(|invalid| invalid.to_string()),
            _ => Err(format!("`{type_name}` isn't a current fact")),
        },
    );
}
