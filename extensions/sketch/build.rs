use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, bail};
use mozaic_witgen::WitPackage;
use serde_json::{Value, json};
use wit_parser::{Docs, Resolve, Type, TypeDefKind, TypeId};

const INTERFACE: &str = "section";
const ROOT: &str = "block";

struct Described<'a> {
    resolve: &'a Resolve,
    types: BTreeMap<String, Value>,
}

fn camel(name: &str) -> String {
    let mut parts = name.split('-');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |camel, part| {
        let mut letters = part.chars();
        match letters.next() {
            Some(initial) => format!("{camel}{}{}", initial.to_uppercase(), letters.as_str()),
            None => camel,
        }
    })
}

fn doc(docs: &Docs) -> Value {
    docs.contents
        .as_deref()
        .map_or(Value::Null, |text| json!(text.trim()))
}

impl Described<'_> {
    fn ty(&mut self, ty: Type) -> anyhow::Result<Value> {
        Ok(match ty {
            Type::Bool => json!("bool"),
            Type::U8 => json!("u8"),
            Type::U16 => json!("u16"),
            Type::U32 => json!("u32"),
            Type::U64 => json!("u64"),
            Type::S8 => json!("s8"),
            Type::S16 => json!("s16"),
            Type::S32 => json!("s32"),
            Type::S64 => json!("s64"),
            Type::F32 => json!("f32"),
            Type::F64 => json!("f64"),
            Type::Char => json!("char"),
            Type::String => json!("string"),
            Type::ErrorContext => bail!("a sketch can't hold an error-context"),
            Type::Id(id) => self.id(id)?,
        })
    }

    fn id(&mut self, id: TypeId) -> anyhow::Result<Value> {
        let def = &self.resolve.types[id];
        match &def.kind {
            TypeDefKind::Type(inner) => self.ty(*inner),
            TypeDefKind::Option(inner) => Ok(json!({ "option": self.ty(*inner)? })),
            TypeDefKind::List(inner) => Ok(json!({ "list": self.ty(*inner)? })),
            TypeDefKind::Tuple(tuple) => Ok(json!({
                "tuple": tuple.types.iter().map(|ty| self.ty(*ty)).collect::<anyhow::Result<Vec<_>>>()?
            })),
            TypeDefKind::Record(_) | TypeDefKind::Variant(_) | TypeDefKind::Enum(_) => {
                let name = def.name.clone().context("a block's types are all named")?;
                if !self.types.contains_key(&name) {
                    self.types.insert(name.clone(), Value::Null);
                    let named = self.named(id)?;
                    self.types.insert(name.clone(), named);
                }
                Ok(json!({ "named": name }))
            }
            other => bail!("a sketch can't hold a {other:?}"),
        }
    }

    fn named(&mut self, id: TypeId) -> anyhow::Result<Value> {
        let def = &self.resolve.types[id];
        let shape = match &def.kind {
            TypeDefKind::Record(record) => json!({ "record": record
                .fields
                .iter()
                .map(|field| Ok(json!({ "name": field.name, "key": camel(&field.name), "doc": doc(&field.docs), "ty": self.ty(field.ty)? })))
                .collect::<anyhow::Result<Vec<_>>>()? }),
            TypeDefKind::Variant(variant) => json!({ "variant": variant
                .cases
                .iter()
                .map(|case| {
                    let ty = case.ty.map(|ty| self.ty(ty)).transpose()?;
                    Ok(json!({ "name": case.name, "key": camel(&case.name), "doc": doc(&case.docs), "ty": ty }))
                })
                .collect::<anyhow::Result<Vec<_>>>()? }),
            TypeDefKind::Enum(cases) => json!({ "enum": cases
                .cases
                .iter()
                .map(|case| json!({ "name": case.name, "key": camel(&case.name), "doc": doc(&case.docs) }))
                .collect::<Vec<_>>() }),
            other => bail!("a sketch can't hold a {other:?}"),
        };
        Ok(json!({ "doc": doc(&def.docs), "def": shape }))
    }
}

fn main() -> anyhow::Result<()> {
    mozaic_witgen::repo_build_script("../..", "wit/sketch.wit")?;
    let dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").context("CARGO_MANIFEST_DIR isn't set")?,
    );
    let sdk = std::env::var_os("MOZAIC_SDK").map_or_else(|| dir.join("../.."), PathBuf::from);
    let ui = sdk.join("wit/ui.wit");
    println!("cargo::rerun-if-changed={}", ui.display());
    let wit = WitPackage::load(&ui)?;
    let interface = wit.resolve.packages[wit.package]
        .interfaces
        .get(INTERFACE)
        .context("ui.wit has no section interface")?;
    let root = *wit.resolve.interfaces[*interface]
        .types
        .get(ROOT)
        .context("ui.wit's section has no block")?;
    let mut described = Described {
        resolve: &wit.resolve,
        types: BTreeMap::new(),
    };
    described.id(root)?;
    let shapes = json!({ "root": ROOT, "types": described.types });
    let out = PathBuf::from(std::env::var("OUT_DIR").context("OUT_DIR isn't set")?);
    std::fs::write(out.join("shapes.json"), serde_json::to_string(&shapes)?)?;
    Ok(())
}
