use mozaic_fold_test::{
    Subject, each_stream_folds_alone_and_closes_alone, every_sequence_folds, fixture_fold,
    old_events_upcast_to_valid_current_ones, snapshot_plus_tail_equals_full_replay,
};

#[allow(dead_code)]
mod blocks {
    include!("../../mozaic-witgen/tests/generated/mozaic_blocks.rs");

    pub mod strategies {
        include!("../../mozaic-witgen/tests/generated/mozaic_blocks_strategies.rs");
    }
}

use blocks::strategies;

fn broken(feature: &str) -> Subject {
    Subject::new(
        &fixture_fold(&format!("blocks-{feature}")),
        "mozaic:blocks",
        strategies::VERSION,
        &[
            "mozaic:blocks/block-started".to_owned(),
            "mozaic:blocks/block-exited".to_owned(),
        ],
    )
    .unwrap()
}

#[test]
#[ignore = "loads target/folds/blocks-*.wasm, which the real tier builds"]
#[should_panic(expected = "plus the rest should match a full replay")]
fn the_replay_property_catches_a_snapshot_that_forgets_exit_codes() {
    snapshot_plus_tail_equals_full_replay(
        &broken("forgets-exit-codes"),
        strategies::any_folded(),
        strategies::any_query(),
    );
}

#[test]
#[ignore = "loads target/folds/blocks-*.wasm, which the real tier builds"]
#[should_panic(expected = "Trapped")]
fn the_folding_property_catches_a_trap_on_an_empty_command() {
    every_sequence_folds(
        &broken("traps-on-empty-commands"),
        strategies::any_folded(),
        strategies::any_query(),
    );
}

#[test]
#[ignore = "loads target/folds/blocks-*.wasm, which the real tier builds"]
#[should_panic(expected = "folded beside other streams should match it folded alone")]
fn the_stream_property_catches_state_shared_across_streams() {
    each_stream_folds_alone_and_closes_alone(
        &broken("shares-state-across-streams"),
        strategies::any_folded(),
        strategies::any_query(),
    );
}

#[test]
#[ignore = "loads target/folds/blocks-*.wasm, which the real tier builds"]
#[should_panic(expected = "should give the same event twice")]
fn the_upcast_property_catches_an_upcaster_that_changes_its_answer() {
    old_events_upcast_to_valid_current_ones(
        &broken("upcasts-differently-twice"),
        strategies::any_old_fact(),
        |_, _| Ok(()),
    );
}
