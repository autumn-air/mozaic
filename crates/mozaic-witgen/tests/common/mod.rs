#![allow(dead_code)]

use std::path::{Path, PathBuf};

use mozaic_witgen::{Generated, Validator, WitPackage, generate_package};
use serde::Deserialize;
use serde_json::value::RawValue;
use wit_parser::{Resolve, Type};

pub fn path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

pub fn golden(relative: &str, actual: &str) {
    mozaic_testing::golden(&path(relative), actual);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvalidCase {
    pub case: String,
    #[serde(default)]
    pub serde_accepts: bool,
    pub event: Box<RawValue>,
}

pub fn invalid_cases() -> Vec<InvalidCase> {
    let text = std::fs::read_to_string(path("tests/fixtures/invalid.json")).unwrap();
    let cases: Vec<InvalidCase> = serde_json::from_str(&text).unwrap();
    assert_eq!(cases.len(), 30);
    cases
}

pub fn generate_wit(wits: &[&str]) -> anyhow::Result<Generated> {
    generate_package(&WitPackage::parse(wits)?, &[])
}

pub fn generate_versions(current: &str, history: &[&str]) -> anyhow::Result<Generated> {
    let history = history
        .iter()
        .map(|source| WitPackage::parse(&[source]))
        .collect::<anyhow::Result<Vec<_>>>()?;
    generate_package(&WitPackage::parse(&[current])?, &history)
}

pub fn type_validator(wit: &str, name: &str) -> Validator {
    let mut resolve = Resolve::default();
    resolve.push_file(path(wit)).unwrap();
    let ty = resolve
        .types
        .iter()
        .find_map(|(id, def)| (def.name.as_deref() == Some(name)).then_some(Type::Id(id)))
        .unwrap();
    Validator::new(&resolve, ty).unwrap()
}

pub fn property_runs() -> u32 {
    std::env::var("MOZAIC_PROPERTY_RUNS")
        .ok()
        .and_then(|runs| runs.parse().ok())
        .unwrap_or(100)
}
