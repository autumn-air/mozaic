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

fn derives_of_type(rust: &str, name: &str) -> String {
    let at = rust
        .find(&format!("pub enum {name} {{"))
        .unwrap_or_else(|| panic!("no {name}"));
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
    for record in ["Plain", "Nested", "WithMarkedEnum", "WithMarkedVariant"] {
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
fn a_marked_case_is_what_its_enum_or_variant_defaults_to() {
    let rust = rust();
    for name in ["Mood", "Pick"] {
        assert!(derives_of_type(&rust, name).contains("Default"), "{name}");
    }
    assert!(rust.contains("Carried::Named { value: Default::default() }"));
}

#[test]
fn an_unmarked_enum_or_variant_has_no_default() {
    let rust = rust();
    for name in ["Tone", "Shape"] {
        assert!(
            !derives_of_type(&rust, name).contains("Default")
                && !rust.contains(&format!("impl Default for {name} ")),
            "{name}"
        );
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
    let marked = generated::WithMarkedVariant::default();
    assert_eq!(marked.pick, generated::Pick::None);
    assert_eq!(
        generated::WithMarkedEnum::default().mood,
        generated::Mood::Plain
    );
    assert_eq!(plain.count, mozaic_wit_json::U64(0));
    assert!(plain.tags.is_empty() && plain.note.is_none());
}
