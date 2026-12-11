mod common;

fn rust() -> String {
    mozaic_witgen::generate(&common::path("tests/fixtures/defaults/defaults.wit"))
        .unwrap()
        .rust
}

fn derives_of(rust: &str, record: &str) -> String {
    let header = format!("pub struct {record} {{");
    let at = rust.find(&header).unwrap_or_else(|| panic!("no {record}"));
    rust[..at]
        .lines()
        .rev()
        .find(|line| line.starts_with("#[derive("))
        .unwrap()
        .to_owned()
}

#[test]
fn a_record_whose_fields_all_default_derives_default() {
    let rust = rust();
    for record in ["Plain", "Nested"] {
        assert!(derives_of(&rust, record).contains("Default"), "{record}");
    }
}

#[test]
fn a_record_holding_a_field_that_cannot_default_does_not() {
    let rust = rust();
    for record in [
        "WithEnum",
        "WithVariant",
        "WithNestedEnum",
        "WithChar",
        "WithResult",
    ] {
        assert!(!derives_of(&rust, record).contains("Default"), "{record}");
    }
}

#[test]
fn a_generated_record_can_be_built_from_its_default() {
    mod generated {
        #![allow(dead_code)]
        include!("generated/mozaic_defaults.rs");
    }
    let plain = generated::Plain {
        name: "x".into(),
        ..Default::default()
    };
    assert_eq!(plain.count, mozaic_wit_json::U64(0));
    assert!(plain.tags.is_empty() && plain.note.is_none());
}
