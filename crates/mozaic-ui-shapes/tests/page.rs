use std::path::PathBuf;

use mozaic_ui_shapes::{blocks_page, shapes};

fn page_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/extensions/blocks.md")
}

#[test]
fn the_blocks_page_is_current() {
    let path = page_path();
    let generated = blocks_page(shapes());
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &generated).expect("the page can be written");
        return;
    }
    let written = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        written == generated,
        "docs/extensions/blocks.md is out of date: run `UPDATE_GOLDEN=1 cargo test -p mozaic-ui-shapes`"
    );
}

#[test]
fn the_blocks_page_links_every_block_and_shows_no_markers() {
    let page = blocks_page(shapes());
    for case in shapes().blocks() {
        let link = format!("[`{0}`](#{0})", case.name);
        assert!(page.contains(&link), "{} isn't linked", case.name);
    }
    assert!(!page.contains("@default"));
}
