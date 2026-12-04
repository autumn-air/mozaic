use std::collections::HashSet;
use std::path::PathBuf;

use anyhow::{bail, Context};
use wit_parser::{Resolve, Type, TypeDefKind, TypeId};

const TS_PRELUDE: &str = r#"import { Schema, SchemaTransformation } from "effect"

const wellFormed = (s: string) => s.isWellFormed()
const shortestF32 = (n: number) => {
  for (let precision = 1; precision <= 9; precision++) {
    const candidate = Number(n.toPrecision(precision))
    if (Object.is(Math.fround(candidate), n)) return candidate
  }
  return n
}
const int = (minimum: number, maximum: number) => Schema.Int.check(Schema.isBetween({ minimum, maximum }))
const bigint = (minimum: bigint, maximum: bigint) =>
  Schema.BigIntFromString.check(Schema.isBetweenBigInt({ minimum, maximum }))

export const WitBool = Schema.Boolean
export const U8 = int(0, 255)
export const U16 = int(0, 65535)
export const U32 = int(0, 4294967295)
export const S8 = int(-128, 127)
export const S16 = int(-32768, 32767)
export const S32 = int(-2147483648, 2147483647)
export const U64 = bigint(0n, 18446744073709551615n)
export const S64 = bigint(-9223372036854775808n, 9223372036854775807n)
export const F64 = Schema.Finite
const F32_MAX = 3.4028234663852886e38
const F32_ROUNDING_LIMIT = 3.4028235677973366e38
export const F32 = Schema.Finite.check(
  Schema.isBetween({ minimum: -F32_ROUNDING_LIMIT, maximum: F32_ROUNDING_LIMIT, exclusiveMinimum: true, exclusiveMaximum: true })
).pipe(
  Schema.decodeTo(
    Schema.Finite.check(Schema.isBetween({ minimum: -F32_MAX, maximum: F32_MAX })),
    SchemaTransformation.transform({ decode: Math.fround, encode: (n: number) => shortestF32(Math.fround(n)) })
  )
)
export const WitString = Schema.String.check(Schema.makeFilter(wellFormed, { expected: "well-formed UTF-16" }))
export const Char = Schema.String.check(
  Schema.makeFilter((s: string) => wellFormed(s) && [...s].length === 1, { expected: "a single Unicode scalar value" })
)
"#;

const RS_PRELUDE: &str = r#"use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! decimal_string_int {
    ($name:ident, $inner:ty) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name(pub $inner);

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map($name).map_err(serde::de::Error::custom)
            }
        }
    };
}

decimal_string_int!(U64, u64);
decimal_string_int!(S64, i64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct F32(pub f32);

impl Serialize for F32 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f32(self.0)
    }
}

impl<'de> Deserialize<'de> for F32 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let narrow = f64::deserialize(deserializer)? as f32;
        if narrow.is_finite() { Ok(F32(narrow)) } else { Err(serde::de::Error::custom("number is outside the f32 range")) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum WitResult<T, E> {
    Ok { value: T },
    Err { value: E },
}
"#;

struct Generator<'a> {
    resolve: &'a Resolve,
    emitted: HashSet<TypeId>,
    ts: String,
    rs: String,
}

fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split('-').filter(|w| !w.is_empty())
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn pascal(name: &str) -> String {
    words(name).map(capitalize).collect()
}

fn camel(name: &str) -> String {
    let mut parts = words(name);
    let first = parts.next().unwrap_or_default().to_owned();
    first + &parts.map(capitalize).collect::<String>()
}

fn snake(name: &str) -> String {
    let ident = words(name).collect::<Vec<_>>().join("_");
    const KEYWORDS: &[&str] = &["type", "match", "move", "ref", "self", "struct", "enum", "fn", "impl", "loop", "mod", "use", "where", "async", "await", "dyn", "box", "yield", "static", "const", "crate", "super", "trait", "unsafe", "in", "for", "if", "else", "let", "mut", "pub", "return", "while", "break", "continue", "as", "extern", "false", "true"];
    if KEYWORDS.contains(&ident.as_str()) { format!("r#{ident}") } else { ident }
}

impl<'a> Generator<'a> {
    fn named(&self, id: TypeId) -> Option<String> {
        self.resolve.types[id].name.as_deref().map(pascal)
    }

    fn resolve_alias(&self, ty: Type) -> Type {
        match ty {
            Type::Id(id) => match &self.resolve.types[id].kind {
                TypeDefKind::Type(inner) => self.resolve_alias(*inner),
                _ => ty,
            },
            other => other,
        }
    }

    fn dependencies(&self, ty: Type, out: &mut Vec<TypeId>) {
        let Type::Id(id) = ty else { return };
        if self.resolve.types[id].name.is_some() {
            out.push(id);
            return;
        }
        self.kind_dependencies(id, out);
    }

    fn kind_dependencies(&self, id: TypeId, out: &mut Vec<TypeId>) {
        match &self.resolve.types[id].kind {
            TypeDefKind::Record(r) => r.fields.iter().for_each(|f| self.dependencies(f.ty, out)),
            TypeDefKind::Variant(v) => v.cases.iter().filter_map(|c| c.ty).for_each(|t| self.dependencies(t, out)),
            TypeDefKind::Tuple(t) => t.types.iter().for_each(|t| self.dependencies(*t, out)),
            TypeDefKind::Option(t) | TypeDefKind::List(t) | TypeDefKind::Type(t) => self.dependencies(*t, out),
            TypeDefKind::Result(r) => r.ok.iter().chain(r.err.iter()).for_each(|t| self.dependencies(*t, out)),
            _ => {}
        }
    }

    fn emit(&mut self, id: TypeId) -> anyhow::Result<()> {
        if !self.emitted.insert(id) {
            return Ok(());
        }
        let mut deps = Vec::new();
        self.kind_dependencies(id, &mut deps);
        for dep in deps {
            self.emit(dep)?;
        }
        let def = &self.resolve.types[id];
        let wit_name = def.name.clone().context("only named types are emitted")?;
        let name = pascal(&wit_name);
        let (ts, rs) = match &def.kind {
            TypeDefKind::Record(record) => {
                let ts_fields = record
                    .fields
                    .iter()
                    .map(|f| Ok(format!("  {}: {},", camel(&f.name), self.ts_type(f.ty)?)))
                    .collect::<anyhow::Result<Vec<_>>>()?;
                let rs_fields = record
                    .fields
                    .iter()
                    .map(|f| Ok(format!("    pub {}: {},", snake(&f.name), self.rs_type(f.ty)?)))
                    .collect::<anyhow::Result<Vec<_>>>()?;
                (
                    format!("Schema.Struct({{\n{}\n}})", ts_fields.join("\n")),
                    format!(
                        "#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]\n#[serde(rename_all = \"camelCase\", deny_unknown_fields)]\npub struct {name} {{\n{}\n}}",
                        rs_fields.join("\n")
                    ),
                )
            }
            TypeDefKind::Variant(variant) => {
                let mut ts_cases = Vec::new();
                let mut rs_cases = Vec::new();
                for case in &variant.cases {
                    let tag = camel(&case.name);
                    let case_name = pascal(&case.name);
                    match case.ty.map(|t| self.resolve_alias(t)) {
                        None => {
                            ts_cases.push(format!("  Schema.TaggedStruct(\"{tag}\", {{}}),"));
                            rs_cases.push(format!("    {case_name},"));
                        }
                        Some(Type::Id(payload)) if matches!(self.resolve.types[payload].kind, TypeDefKind::Record(_)) => {
                            let record = self.named(payload).context("record payloads must be named")?;
                            ts_cases.push(format!("  Schema.TaggedStruct(\"{tag}\", {record}.fields),"));
                            rs_cases.push(format!("    {case_name}({record}),"));
                        }
                        Some(_) => {
                            let ty = case.ty.unwrap();
                            ts_cases.push(format!("  Schema.TaggedStruct(\"{tag}\", {{ value: {} }}),", self.ts_type(ty)?));
                            rs_cases.push(format!("    {case_name} {{ value: {} }},", self.rs_type(ty)?));
                        }
                    }
                }
                (
                    format!("Schema.Union([\n{}\n])", ts_cases.join("\n")),
                    format!(
                        "#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]\n#[serde(tag = \"_tag\", rename_all = \"camelCase\")]\npub enum {name} {{\n{}\n}}",
                        rs_cases.join("\n")
                    ),
                )
            }
            TypeDefKind::Enum(e) => (
                format!("Schema.Literals([{}])", e.cases.iter().map(|c| format!("\"{}\"", camel(&c.name))).collect::<Vec<_>>().join(", ")),
                format!(
                    "#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(rename_all = \"camelCase\")]\npub enum {name} {{\n{}\n}}",
                    e.cases.iter().map(|c| format!("    {},", pascal(&c.name))).collect::<Vec<_>>().join("\n")
                ),
            ),
            TypeDefKind::Flags(flags) => (
                format!("Schema.Struct({{\n{}\n}})", flags.flags.iter().map(|f| format!("  {}: WitBool,", camel(&f.name))).collect::<Vec<_>>().join("\n")),
                format!(
                    "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(rename_all = \"camelCase\", deny_unknown_fields)]\npub struct {name} {{\n{}\n}}",
                    flags.flags.iter().map(|f| format!("    pub {}: bool,", snake(&f.name))).collect::<Vec<_>>().join("\n")
                ),
            ),
            TypeDefKind::Type(target) => {
                let ts = self.ts_type(*target)?;
                let ts = if matches!(target, Type::Id(_)) { ts } else { format!("{ts}.pipe(Schema.brand(\"{name}\"))") };
                (ts, format!("pub type {name} = {};", self.rs_type(*target)?))
            }
            TypeDefKind::Option(_) | TypeDefKind::List(_) | TypeDefKind::Tuple(_) | TypeDefKind::Result(_) => {
                (self.ts_inline(id)?, format!("pub type {name} = {};", self.rs_inline(id)?))
            }
            other => bail!("`{wit_name}`: {} has no JSON encoding yet", kind_name(other)),
        };
        self.ts.push_str(&format!("export const {name} = {ts}\nexport type {name} = typeof {name}.Type\n\n"));
        self.rs.push_str(&format!("{rs}\n\n"));
        Ok(())
    }

    fn ts_type(&self, ty: Type) -> anyhow::Result<String> {
        Ok(match ty {
            Type::Bool => "WitBool".into(),
            Type::U8 => "U8".into(),
            Type::U16 => "U16".into(),
            Type::U32 => "U32".into(),
            Type::U64 => "U64".into(),
            Type::S8 => "S8".into(),
            Type::S16 => "S16".into(),
            Type::S32 => "S32".into(),
            Type::S64 => "S64".into(),
            Type::F32 => "F32".into(),
            Type::F64 => "F64".into(),
            Type::Char => "Char".into(),
            Type::String => "WitString".into(),
            Type::ErrorContext => bail!("error-context has no JSON encoding"),
            Type::Id(id) => match self.named(id) {
                Some(name) => name,
                None => self.ts_inline(id)?,
            },
        })
    }

    fn ts_inline(&self, id: TypeId) -> anyhow::Result<String> {
        Ok(match &self.resolve.types[id].kind {
            TypeDefKind::Option(inner) => {
                if let Type::Id(inner_id) = self.resolve_alias(*inner) {
                    if matches!(self.resolve.types[inner_id].kind, TypeDefKind::Option(_)) {
                        bail!("option<option<T>> can't be told apart from option<T> in JSON null encoding");
                    }
                }
                format!("Schema.NullOr({})", self.ts_type(*inner)?)
            }
            TypeDefKind::List(inner) => format!("Schema.Array({})", self.ts_type(*inner)?),
            TypeDefKind::Tuple(t) => format!(
                "Schema.Tuple([{}])",
                t.types.iter().map(|t| self.ts_type(*t)).collect::<anyhow::Result<Vec<_>>>()?.join(", ")
            ),
            TypeDefKind::Result(r) => {
                let arm = |t: Option<Type>| t.map(|t| self.ts_type(t)).unwrap_or_else(|| Ok("Schema.Null".into()));
                format!(
                    "Schema.Union([Schema.TaggedStruct(\"ok\", {{ value: {} }}), Schema.TaggedStruct(\"err\", {{ value: {} }})])",
                    arm(r.ok)?,
                    arm(r.err)?
                )
            }
            TypeDefKind::Type(t) => self.ts_type(*t)?,
            other => bail!("anonymous {} has no JSON encoding", kind_name(other)),
        })
    }

    fn rs_type(&self, ty: Type) -> anyhow::Result<String> {
        Ok(match ty {
            Type::Bool => "bool".into(),
            Type::U8 => "u8".into(),
            Type::U16 => "u16".into(),
            Type::U32 => "u32".into(),
            Type::U64 => "U64".into(),
            Type::S8 => "i8".into(),
            Type::S16 => "i16".into(),
            Type::S32 => "i32".into(),
            Type::S64 => "S64".into(),
            Type::F32 => "F32".into(),
            Type::F64 => "f64".into(),
            Type::Char => "char".into(),
            Type::String => "String".into(),
            Type::ErrorContext => bail!("error-context has no JSON encoding"),
            Type::Id(id) => match self.named(id) {
                Some(name) => name,
                None => self.rs_inline(id)?,
            },
        })
    }

    fn rs_inline(&self, id: TypeId) -> anyhow::Result<String> {
        Ok(match &self.resolve.types[id].kind {
            TypeDefKind::Option(inner) => format!("Option<{}>", self.rs_type(*inner)?),
            TypeDefKind::List(inner) => format!("Vec<{}>", self.rs_type(*inner)?),
            TypeDefKind::Tuple(t) => format!(
                "({},)",
                t.types.iter().map(|t| self.rs_type(*t)).collect::<anyhow::Result<Vec<_>>>()?.join(", ")
            ),
            TypeDefKind::Result(r) => {
                let arm = |t: Option<Type>| t.map(|t| self.rs_type(t)).unwrap_or_else(|| Ok("()".into()));
                format!("WitResult<{}, {}>", arm(r.ok)?, arm(r.err)?)
            }
            TypeDefKind::Type(t) => self.rs_type(*t)?,
            other => bail!("anonymous {} has no JSON encoding", kind_name(other)),
        })
    }
}

fn kind_name(kind: &TypeDefKind) -> &'static str {
    match kind {
        TypeDefKind::Resource | TypeDefKind::Handle(_) => "resource",
        TypeDefKind::Future(_) => "future",
        TypeDefKind::Stream(_) => "stream",
        TypeDefKind::Map(..) => "map",
        TypeDefKind::FixedLengthList(..) => "fixed-length list",
        _ => "this type",
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, wit, out_dir] = args.as_slice() else {
        bail!("usage: gen <file.wit> <out-dir>");
    };
    let mut resolve = Resolve::default();
    let package_id = resolve.push_file(wit)?;
    let package = &resolve.packages[package_id];
    let out_dir = PathBuf::from(out_dir);
    for (interface_name, interface_id) in &package.interfaces {
        let interface = &resolve.interfaces[*interface_id];
        let mut generator = Generator { resolve: &resolve, emitted: HashSet::new(), ts: TS_PRELUDE.to_owned() + "\n", rs: RS_PRELUDE.to_owned() + "\n" };
        for id in interface.types.values() {
            generator.emit(*id)?;
        }
        let stem = format!("{}_{}", package.name.name, interface_name).replace('-', "_");
        std::fs::write(out_dir.join(format!("{stem}.ts")), generator.ts.trim_end().to_owned() + "\n")?;
        std::fs::write(out_dir.join(format!("{stem}.rs")), generator.rs.trim_end().to_owned() + "\n")?;
        println!("generated {stem}.ts and {stem}.rs ({} types)", generator.emitted.len());
    }
    Ok(())
}
