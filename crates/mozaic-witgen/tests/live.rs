mod common;

use common::{generate_versions, generate_wit};
use mozaic_witgen::{Catalog, Entry, WitPackage};
use serde_json::json;

const MURMURS: &str = "package t:x@0.1.0; interface facts { record said { text: string } } interface live { record murmured { text: string, offset: u32 } }";

fn refusal(wit: &str) -> String {
    generate_wit(&[wit]).err().unwrap().to_string()
}

#[test]
fn a_live_update_is_typed_and_checked_like_a_fact_but_listed_apart() {
    let package = WitPackage::parse(&[MURMURS]).unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    let Some(Entry::Live(validator)) = catalog.get("t:x/murmured") else {
        panic!("a live update should be in the catalog as one");
    };
    assert!(
        validator
            .validate(&json!({"text": "hi", "offset": 2}))
            .is_ok()
    );
    assert!(validator.validate(&json!({"text": "hi"})).is_err());
    let generated = generate_wit(&[MURMURS]).unwrap();
    assert!(
        generated
            .rust
            .contains("impl mozaic_wit_json::Live for Murmured {\n    const TYPE: &'static str = \"t:x/murmured\";")
    );
    assert!(
        generated
            .typescript
            .contains("export const live = {\n  \"t:x/murmured\": Murmured,\n} as const")
    );
}

#[test]
fn live_only_holds_records() {
    assert_eq!(
        refusal("package t:x@0.1.0; interface live { ping: func(); }"),
        "`live` holds records, so the function `ping` belongs in `requests`"
    );
    assert_eq!(
        refusal("package t:x@0.1.0; interface live { enum mood { calm } }"),
        "`mood` in `live` isn't a record. Every type defined in `live` is a live update, so define helper types in another interface and `use` them"
    );
    assert_eq!(
        refusal(
            "package t:x@0.1.0; interface facts { record said { text: string } } interface live { record said { text: string } }"
        ),
        "`said` is both a fact and a live update"
    );
}

#[test]
fn a_live_update_changed_or_dropped_between_versions_needs_no_upcaster() {
    let changed = "package t:x@0.2.0; interface facts { record said { text: string } } interface live { record murmured { text: string } }";
    let dropped = "package t:x@0.2.0; interface facts { record said { text: string } }";
    for current in [changed, dropped] {
        let generated = generate_versions(current, &[MURMURS]).unwrap();
        assert!(
            generated.rust.contains("pub trait Upcasters {}"),
            "{}",
            generated.rust
        );
    }
}
