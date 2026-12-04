use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ty {
    Bool,
    U8,
    U16,
    U32,
    U64,
    S8,
    S16,
    S32,
    S64,
    F32,
    F64,
    Char,
    String,
    Named(String),
    Option(Box<Ty>),
    List(Box<Ty>),
    Tuple(Vec<Ty>),
}

#[derive(Debug, Deserialize)]
pub struct Field {
    pub name: String,
    #[cfg_attr(
        not(feature = "reactor"),
        expect(dead_code, reason = "only the reader writes keys")
    )]
    pub key: String,
    #[cfg_attr(
        not(feature = "folds"),
        expect(dead_code, reason = "only the format reads docs")
    )]
    pub doc: Option<String>,
    pub ty: Ty,
}

#[derive(Debug, Deserialize)]
pub struct Case {
    pub name: String,
    #[cfg_attr(
        not(feature = "reactor"),
        expect(dead_code, reason = "only the reader writes keys")
    )]
    pub key: String,
    #[cfg_attr(
        not(feature = "folds"),
        expect(dead_code, reason = "only the format reads docs")
    )]
    pub doc: Option<String>,
    #[serde(default)]
    pub ty: Option<Ty>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Def {
    Record(Vec<Field>),
    Variant(Vec<Case>),
    Enum(Vec<Case>),
}

#[derive(Debug, Deserialize)]
pub struct Named {
    #[cfg_attr(
        not(feature = "folds"),
        expect(dead_code, reason = "only the format reads docs")
    )]
    pub doc: Option<String>,
    pub def: Def,
}

#[derive(Debug, Deserialize)]
pub struct Shapes {
    pub root: String,
    pub types: BTreeMap<String, Named>,
}

static SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/shapes.json")))
        .expect("the build wrote shapes.json from ui.wit")
});

pub fn shapes() -> &'static Shapes {
    &SHAPES
}

impl Shapes {
    pub fn named(&self, name: &str) -> Option<&Named> {
        self.types.get(name)
    }

    pub fn blocks(&self) -> &[Case] {
        match self.named(&self.root).map(|named| &named.def) {
            Some(Def::Variant(cases)) => cases,
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_is_described() {
        let shapes = shapes();
        let names: Vec<&str> = shapes
            .blocks()
            .iter()
            .map(|case| case.name.as_str())
            .collect();
        assert!(names.contains(&"markdown"));
        assert!(names.contains(&"file-tree"));
        assert!(names.contains(&"stored"));
        for case in shapes.blocks() {
            if let Some(Ty::Named(name)) = &case.ty {
                assert!(shapes.named(name).is_some(), "{name} isn't described");
            }
        }
    }
}
