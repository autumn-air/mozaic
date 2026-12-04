mod common;

use mozaic_witgen::{Catalog, Entry, WitPackage};
use serde_json::json;

const SHELL: &str = "package t:shell@0.2.0; interface types { record when { at: u64 } } interface facts { record started { at: u32 } }";

fn catalog(wit: &str) -> Catalog {
    let package = WitPackage::parse(&[SHELL, wit]).unwrap();
    Catalog::new(&package.resolve, package.package).unwrap()
}

fn refusal(wit: &str) -> String {
    common::generate_wit(&[SHELL, wit])
        .err()
        .unwrap()
        .to_string()
}

#[test]
fn the_catalog_lists_another_packages_facts_it_logs_with_that_packages_version() {
    let catalog =
        catalog("package t:x@0.1.0; interface logs { use t:shell/facts@0.2.0.{started}; }");
    assert_eq!(
        catalog.logs(),
        [("t:shell/started".to_owned(), "0.2.0".to_owned())]
    );
    let Some(Entry::Fact(validator)) = catalog.get("t:shell/started") else {
        panic!("a logged fact should be in the catalog as a fact");
    };
    assert!(validator.validate(&json!({"at": 7})).is_ok());
    assert!(validator.validate(&json!({"at": "soon"})).is_err());
}

#[test]
fn logs_only_lists_another_packages_facts() {
    assert_eq!(
        refusal("package t:x@0.1.0; interface logs { use t:shell/types@0.2.0.{when}; }"),
        "`when` in `logs` isn't a fact. `logs` lists records from a package's `interface facts`"
    );
    assert_eq!(
        refusal(
            "package t:x@0.1.0; interface facts { record mine { at: u64 } } interface logs { use facts.{mine}; }"
        ),
        "`mine` is this package's own fact, which it logs without listing it in `logs`"
    );
    assert_eq!(
        refusal("package t:x@0.1.0; interface logs { record mine { at: u64 } }"),
        "`logs` lists facts with `use`, so `mine` can't be defined there"
    );
    assert_eq!(
        refusal("package t:x@0.1.0; interface logs { ping: func(); }"),
        "`logs` lists facts with `use`, so the function `ping` can't be declared there"
    );
}
