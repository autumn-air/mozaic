use std::path::Path;
use std::sync::LazyLock;

use mozaic_terminal::strategies;
use mozaic_wit_json::Fact;
use mozaic_witgen::{Catalog, Entry, WitPackage};
use proptest::prelude::*;

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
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
    Catalog::new(&wit.resolve, wit.package).unwrap()
});

#[test]
fn facts_carry_their_package_and_name() {
    assert_eq!(
        mozaic_terminal::BlockFinished::TYPE,
        "mozaic:terminal/block-finished"
    );
    assert_eq!(strategies::VERSION, "0.6.0");
}

proptest! {
    #[test]
    fn every_generated_fact_passes_the_catalog((type_name, payload) in strategies::any_fact()) {
        let Some(Entry::Fact(validator)) = CATALOG.get(type_name) else {
            panic!("`{type_name}` isn't a fact");
        };
        prop_assert_eq!(validator.validate(&payload).map_err(|invalid| invalid.to_string()), Ok(()));
    }

    #[test]
    fn every_generated_query_passes_the_catalog((query, args) in strategies::any_query()) {
        let Some(Entry::Query { args: validator, .. }) = CATALOG.get(query) else {
            panic!("`{query}` isn't a query");
        };
        prop_assert_eq!(validator.validate(&args).map_err(|invalid| invalid.to_string()), Ok(()));
    }
}
