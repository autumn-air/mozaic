mod common;

fn generates_the_checked_in_output(wit: &str, stem: &str) {
    let file = mozaic_witgen::generate(&common::path(wit)).unwrap();
    assert_eq!(file.stem, stem);
    common::golden(&format!("tests/generated/{stem}.rs"), &file.rust);
    common::golden(
        &format!("tests/generated/{stem}_strategies.rs"),
        &file.strategies,
    );
    common::golden(
        &format!("../../packages/wit-json/test/generated/{stem}.ts"),
        &file.typescript,
    );
}

#[test]
fn the_encoding_fixture_generates_the_checked_in_output() {
    generates_the_checked_in_output("tests/fixtures/terminal.wit", "mozaic_terminal");
}

#[test]
fn the_events_fixture_generates_the_checked_in_output() {
    generates_the_checked_in_output("tests/fixtures/blocks/blocks.wit", "mozaic_blocks");
}

#[test]
fn the_naming_fixture_generates_the_checked_in_output() {
    generates_the_checked_in_output("tests/fixtures/naming/naming.wit", "mozaic_naming");
}

#[test]
fn a_package_that_reacts_generates_the_checked_in_output() {
    generates_the_checked_in_output("tests/fixtures/reacts/shell.wit", "fixture_shell");
    generates_the_checked_in_output("tests/fixtures/reacts/watcher.wit", "fixture_watcher");
}

#[test]
fn the_defaults_fixture_generates_the_checked_in_output() {
    generates_the_checked_in_output("tests/fixtures/defaults/defaults.wit", "mozaic_defaults");
}

#[test]
fn the_options_fixture_generates_the_checked_in_output() {
    generates_the_checked_in_output("tests/fixtures/options/options.wit", "mozaic_options");
}
