use std::path::Path;

use mozaic_fold_test::{
    Subject, each_stream_folds_alone_and_closes_alone, every_sequence_folds, extension_folds,
    snapshot_plus_tail_equals_full_replay,
};
use mozaic_terminal::strategies;
use mozaic_witgen::{Catalog, WitPackage};

fn subject() -> Subject {
    let wit = {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dirs = mozaic_witgen::repo_wit_dirs(&dir.join("../..")).unwrap();
        let dirs: Vec<&Path> = dirs.iter().map(std::path::PathBuf::as_path).collect();
        WitPackage::load_beside(
            &dir.join("../../extensions/terminal/wit/terminal.wit"),
            &dirs,
        )
    }
    .unwrap();
    let catalog = Catalog::new(&wit.resolve, wit.package).unwrap();
    Subject::new(
        &extension_folds("terminal"),
        "mozaic:terminal",
        strategies::VERSION,
        catalog.folds(),
    )
    .unwrap()
}

#[test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
fn the_terminal_fold_replays_the_same_from_any_snapshot() {
    let subject = subject();
    snapshot_plus_tail_equals_full_replay(
        &subject,
        strategies::any_folded(),
        strategies::any_query(),
    );
}

#[test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
fn the_terminal_fold_folds_every_sequence() {
    let subject = subject();
    every_sequence_folds(&subject, strategies::any_folded(), strategies::any_query());
}

#[test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
fn the_terminal_fold_keeps_each_stream_to_itself() {
    let subject = subject();
    each_stream_folds_alone_and_closes_alone(
        &subject,
        strategies::any_folded(),
        strategies::any_query(),
    );
}
