use std::fmt;

use anyhow::bail;
use mozaic_wit_json::{Bytes, F32, S64, U64};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wit_parser::{Resolve, Type, TypeDefKind, TypeId};

use crate::{NESTED_OPTION, camel, is_byte, is_option, kind_name, record_payload};

pub struct Validator(Shape, Notes);

type Notes = Vec<(Vec<String>, &'static str, String)>;

const UNITS: [&str; 13] = [
    "seconds",
    "milliseconds",
    "minutes",
    "days",
    "count",
    "percent",
    "pixels",
    "file-path",
    "folder-path",
    "font",
    "color",
    "shortcut",
    "name-value",
];

impl Validator {
    pub fn new(resolve: &Resolve, ty: Type) -> anyhow::Result<Self> {
        compile(resolve, ty).map(|shape| Validator(shape, Vec::new()))
    }

    pub(crate) fn record<'n>(
        resolve: &Resolve,
        fields: impl IntoIterator<Item = (&'n str, Type)>,
    ) -> anyhow::Result<Self> {
        compile_fields(resolve, fields).map(|fields| Validator(Shape::Record(fields), Vec::new()))
    }

    pub(crate) fn settings(resolve: &Resolve, ty: Type) -> anyhow::Result<Self> {
        let shape = compile(resolve, ty)?;
        if let Some(kind) = shape.unsettable() {
            bail!("a setting can't hold a {kind}, which TOML has no plain way to write");
        }
        let mut notes = Vec::new();
        noted(resolve, ty, &mut Vec::new(), &mut notes);
        Ok(Validator(shape, notes))
    }

    pub fn validate(&self, value: &Value) -> Result<(), Invalid> {
        self.0.check(value).map_err(Invalid::from)
    }

    pub fn read_toml(&self, value: &Value) -> Result<Value, Invalid> {
        self.0.read_toml(value).map_err(Invalid::from)
    }

    pub fn read_toml_values(&self, value: &Value) -> Result<Vec<(Vec<String>, Value)>, Invalid> {
        let mut read = Vec::new();
        self.0
            .read_toml_values(value, &mut Vec::new(), &mut read)
            .map_err(Invalid::from)?;
        Ok(read)
    }

    pub fn write_toml(
        &self,
        key: &[String],
        value: &Value,
    ) -> Result<(Vec<String>, Value), Invalid> {
        let mut keys: Vec<String> = Vec::with_capacity(key.len());
        let within = |fail: Fail, keys: &[String]| {
            keys.iter()
                .rev()
                .fold(fail, |fail, key| fail.at(Step::Key(key.clone())))
        };
        let mut shape = &self.0;
        for name in key {
            let field = match shape {
                Shape::Record(fields) => fields.iter().find(|(field, _)| *field == camel(name)),
                _ => None,
            };
            let Some((_, inner)) = field else {
                let fail = Fail::new(format!("unknown setting `{}`", kebab(name)));
                return Err(within(fail, &keys).into());
            };
            keys.push(kebab(name));
            shape = inner;
        }
        if value.is_null() {
            return Ok((keys, Value::Null));
        }
        shape
            .check(value)
            .map_err(|fail| Invalid::from(within(fail, &keys)))?;
        Ok((keys, shape.write_toml(value)))
    }

    pub fn describe(&self) -> Value {
        self.0.describe(&self.1, &mut Vec::new())
    }

    pub fn same_encoding(&self, other: &Validator) -> bool {
        self.0.clone().normalized() == other.0.clone().normalized()
    }

    pub(crate) fn only_adds_to(&self, old: &Validator) -> bool {
        self.0.only_adds_to(&old.0)
    }

    pub(crate) fn keeps_fields_of(&self, old: &Validator) -> bool {
        match (&self.0, &old.0) {
            (Shape::Record(new), Shape::Record(old)) => keeps_fields(new, old),
            (new, old) => new.only_adds_to(old),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub path: String,
    pub reason: String,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.reason)
    }
}

impl std::error::Error for Invalid {}

type Fields = Vec<(String, Shape)>;

#[derive(Clone, PartialEq)]
enum Shape {
    Null,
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
    Bytes,
    Enum(Vec<String>),
    Record(Fields),
    Variant(Vec<(String, Fields)>),
    Option(Box<Shape>),
    List(Box<Shape>),
    Tuple(Vec<Shape>),
}

fn compile(resolve: &Resolve, ty: Type) -> anyhow::Result<Shape> {
    Ok(match ty {
        Type::Bool => Shape::Bool,
        Type::U8 => Shape::U8,
        Type::U16 => Shape::U16,
        Type::U32 => Shape::U32,
        Type::U64 => Shape::U64,
        Type::S8 => Shape::S8,
        Type::S16 => Shape::S16,
        Type::S32 => Shape::S32,
        Type::S64 => Shape::S64,
        Type::F32 => Shape::F32,
        Type::F64 => Shape::F64,
        Type::Char => Shape::Char,
        Type::String => Shape::String,
        Type::ErrorContext => bail!("error-context has no JSON encoding"),
        Type::Id(id) => compile_def(resolve, id)?,
    })
}

fn compile_fields<'n>(
    resolve: &Resolve,
    fields: impl IntoIterator<Item = (&'n str, Type)>,
) -> anyhow::Result<Fields> {
    fields
        .into_iter()
        .map(|(name, ty)| Ok((camel(name), compile(resolve, ty)?)))
        .collect()
}

fn compile_def(resolve: &Resolve, id: TypeId) -> anyhow::Result<Shape> {
    let fields = |record: &wit_parser::Record| {
        compile_fields(
            resolve,
            record.fields.iter().map(|f| (f.name.as_str(), f.ty)),
        )
    };
    let value = |shape: Shape| vec![("value".to_owned(), shape)];
    Ok(match &resolve.types[id].kind {
        TypeDefKind::Type(inner) => compile(resolve, *inner)?,
        TypeDefKind::Record(record) => Shape::Record(fields(record)?),
        TypeDefKind::Flags(flags) => Shape::Record(
            flags
                .flags
                .iter()
                .map(|f| (camel(&f.name), Shape::Bool))
                .collect(),
        ),
        TypeDefKind::Enum(e) => Shape::Enum(e.cases.iter().map(|c| camel(&c.name)).collect()),
        TypeDefKind::Variant(variant) => Shape::Variant(
            variant
                .cases
                .iter()
                .map(|case| {
                    let payload = match case.ty {
                        None => Vec::new(),
                        Some(ty) => match record_payload(resolve, ty) {
                            Some((_, record)) => fields(record)?,
                            None => value(compile(resolve, ty)?),
                        },
                    };
                    Ok((camel(&case.name), payload))
                })
                .collect::<anyhow::Result<_>>()?,
        ),
        TypeDefKind::Option(inner) if is_option(resolve, *inner) => bail!(NESTED_OPTION),
        TypeDefKind::Option(inner) => Shape::Option(Box::new(compile(resolve, *inner)?)),
        TypeDefKind::Result(result) => {
            let arm = |ty: Option<Type>| -> anyhow::Result<Fields> {
                Ok(value(match ty {
                    Some(ty) => compile(resolve, ty)?,
                    None => Shape::Null,
                }))
            };
            Shape::Variant(vec![
                ("ok".to_owned(), arm(result.ok)?),
                ("err".to_owned(), arm(result.err)?),
            ])
        }
        TypeDefKind::List(inner) if is_byte(resolve, *inner) => Shape::Bytes,
        TypeDefKind::List(inner) => Shape::List(Box::new(compile(resolve, *inner)?)),
        TypeDefKind::Tuple(tuple) => Shape::Tuple(
            tuple
                .types
                .iter()
                .map(|ty| compile(resolve, *ty))
                .collect::<anyhow::Result<_>>()?,
        ),
        other => bail!("{} has no JSON encoding", kind_name(other)),
    })
}

enum Step {
    Key(String),
    Index(usize),
}

struct Fail {
    reason: String,
    steps: Vec<Step>,
}

impl Fail {
    fn new(reason: impl Into<String>) -> Self {
        Fail {
            reason: reason.into(),
            steps: Vec::new(),
        }
    }

    fn at(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }
}

impl From<Fail> for Invalid {
    fn from(fail: Fail) -> Self {
        let path = if fail.steps.is_empty() {
            ".".to_owned()
        } else {
            fail.steps
                .iter()
                .rev()
                .map(|step| match step {
                    Step::Key(key) => format!(".{key}"),
                    Step::Index(index) => format!("[{index}]"),
                })
                .collect()
        };
        Invalid {
            path,
            reason: fail.reason,
        }
    }
}

fn noted(resolve: &Resolve, ty: Type, path: &mut Vec<String>, notes: &mut Notes) {
    let Type::Id(id) = ty else {
        return;
    };
    let def = &resolve.types[id];
    if let Some(doc) = &def.docs.contents {
        notes.push((path.clone(), "doc", doc.trim().to_owned()));
    }
    match &def.kind {
        TypeDefKind::Type(inner) => {
            if let Some(unit) = def.name.as_deref().filter(|name| UNITS.contains(name)) {
                notes.push((path.clone(), "unit", unit.to_owned()));
            }
            noted(resolve, *inner, path, notes);
        }
        TypeDefKind::Option(inner) | TypeDefKind::List(inner) => {
            noted(resolve, *inner, path, notes)
        }
        TypeDefKind::Record(record) => {
            for field in &record.fields {
                path.push(camel(&field.name));
                if let Some(doc) = &field.docs.contents {
                    notes.push((path.clone(), "doc", doc.trim().to_owned()));
                }
                noted(resolve, field.ty, path, notes);
                path.pop();
            }
        }
        _ => {}
    }
}

impl Shape {
    fn describe(&self, notes: &Notes, path: &mut Vec<String>) -> Value {
        let mut described = self.described(notes, path);
        if let Some(object) = described.as_object_mut() {
            for (_, key, value) in notes.iter().filter(|(at, _, _)| at == path) {
                object.entry(*key).or_insert_with(|| json!(value));
            }
        }
        described
    }

    fn described(&self, notes: &Notes, path: &mut Vec<String>) -> Value {
        let number =
            |whole: bool, wide: bool| json!({"kind": "number", "whole": whole, "wide": wide});
        let within = |min: i64, max: i64| json!({"kind": "number", "whole": true, "wide": false, "min": min, "max": max});
        match self {
            Shape::Bool => json!({"kind": "switch"}),
            Shape::U8 => within(0, u8::MAX.into()),
            Shape::U16 => within(0, u16::MAX.into()),
            Shape::U32 => within(0, u32::MAX.into()),
            Shape::S8 => within(i8::MIN.into(), i8::MAX.into()),
            Shape::S16 => within(i16::MIN.into(), i16::MAX.into()),
            Shape::S32 => within(i32::MIN.into(), i32::MAX.into()),
            Shape::U64 => json!({"kind": "number", "whole": true, "wide": true, "min": 0}),
            Shape::S64 => number(true, true),
            Shape::F32 | Shape::F64 => number(false, false),
            Shape::Char | Shape::String => json!({"kind": "text"}),
            Shape::Enum(cases) => json!({
                "kind": "choice",
                "options": cases
                    .iter()
                    .map(|case| json!({"value": case, "name": kebab(case)}))
                    .collect::<Vec<_>>(),
            }),
            Shape::Record(fields) => json!({
                "kind": "group",
                "fields": fields
                    .iter()
                    .map(|(key, shape)| {
                        path.push(key.clone());
                        let field = json!({"key": key, "name": kebab(key), "shape": shape.describe(notes, path)});
                        path.pop();
                        field
                    })
                    .collect::<Vec<_>>(),
            }),
            Shape::Option(inner) => json!({"kind": "optional", "of": inner.described(notes, path)}),
            Shape::List(inner) => json!({"kind": "list", "of": inner.described(notes, path)}),
            Shape::Null | Shape::Bytes | Shape::Variant(_) | Shape::Tuple(_) => {
                json!({"kind": "other"})
            }
        }
    }
}

fn normalized_fields(fields: Fields) -> Fields {
    let mut fields: Fields = fields
        .into_iter()
        .map(|(name, shape)| (name, shape.normalized()))
        .collect();
    fields.sort_by(|(a, _), (b, _)| a.cmp(b));
    fields
}

fn keeps_fields(new: &Fields, old: &Fields) -> bool {
    old.iter().all(|(name, old)| {
        new.iter()
            .any(|(field, new)| field == name && new.only_adds_to(old))
    })
}

fn fields_only_add(new: &Fields, old: &Fields) -> bool {
    let named = |fields: &Fields, name: &str| fields.iter().any(|(field, _)| field == name);
    keeps_fields(new, old)
        && new
            .iter()
            .all(|(name, shape)| named(old, name) || matches!(shape, Shape::Option(_)))
}

fn cases_only_add(new: &[(String, Fields)], old: &[(String, Fields)]) -> bool {
    new.len() == old.len()
        && old.iter().all(|(tag, old)| {
            new.iter().any(|(case, new)| {
                case == tag && old.is_empty() == new.is_empty() && fields_only_add(new, old)
            })
        })
}

impl Shape {
    fn only_adds_to(&self, old: &Shape) -> bool {
        match (self, old) {
            (Shape::Record(new), Shape::Record(old)) => fields_only_add(new, old),
            (Shape::Variant(new), Shape::Variant(old)) => cases_only_add(new, old),
            (Shape::Option(new), Shape::Option(old)) | (Shape::List(new), Shape::List(old)) => {
                new.only_adds_to(old)
            }
            (Shape::Tuple(new), Shape::Tuple(old)) => {
                new.len() == old.len()
                    && new.iter().zip(old).all(|(new, old)| new.only_adds_to(old))
            }
            (new, old) => new.clone().normalized() == old.clone().normalized(),
        }
    }

    fn normalized(self) -> Shape {
        match self {
            Shape::Enum(mut cases) => {
                cases.sort();
                Shape::Enum(cases)
            }
            Shape::Record(fields) => Shape::Record(normalized_fields(fields)),
            Shape::Variant(cases) => {
                let mut cases: Vec<(String, Fields)> = cases
                    .into_iter()
                    .map(|(tag, fields)| (tag, normalized_fields(fields)))
                    .collect();
                cases.sort_by(|(a, _), (b, _)| a.cmp(b));
                Shape::Variant(cases)
            }
            Shape::Option(inner) => Shape::Option(Box::new(inner.normalized())),
            Shape::List(item) => Shape::List(Box::new(item.normalized())),
            Shape::Tuple(items) => Shape::Tuple(items.into_iter().map(Shape::normalized).collect()),
            other => other,
        }
    }

    fn unsettable(&self) -> Option<&'static str> {
        match self {
            Shape::Variant(_) => Some("variant or result"),
            Shape::Tuple(_) => Some("tuple"),
            Shape::Bytes => Some("list<u8>"),
            Shape::Record(fields) => fields.iter().find_map(|(_, shape)| shape.unsettable()),
            Shape::Option(inner) | Shape::List(inner) => inner.unsettable(),
            _ => None,
        }
    }

    fn read_toml_values(
        &self,
        value: &Value,
        path: &mut Vec<String>,
        read: &mut Vec<(Vec<String>, Value)>,
    ) -> Result<(), Fail> {
        let Shape::Record(fields) = self else {
            return Err(Fail::new("only a record's fields can be named"));
        };
        for (key, item) in object(value)? {
            let name = camel(key);
            let (_, shape) = fields
                .iter()
                .find(|(field, _)| *field == name)
                .ok_or_else(|| Fail::new(format!("unknown setting `{key}`")))?;
            path.push(name);
            let result = match shape {
                Shape::Record(_) => shape.read_toml_values(item, path, read),
                leaf => leaf
                    .read_toml(item)
                    .map(|json| read.push((path.clone(), json))),
            };
            path.pop();
            result.map_err(|fail| fail.at(Step::Key(key.clone())))?;
        }
        Ok(())
    }

    fn read_toml(&self, value: &Value) -> Result<Value, Fail> {
        match self {
            Shape::Record(fields) => {
                let table = object(value)?;
                if let Some(key) = table
                    .keys()
                    .find(|key| !fields.iter().any(|(name, _)| *name == camel(key)))
                {
                    return Err(Fail::new(format!("unknown setting `{key}`")));
                }
                let mut converted = Map::new();
                for (name, shape) in fields {
                    let key = kebab(name);
                    let value = match table.get(&key) {
                        Some(value) => shape
                            .read_toml(value)
                            .map_err(|fail| fail.at(Step::Key(key)))?,
                        None if matches!(shape, Shape::Option(_)) => Value::Null,
                        None => return Err(Fail::new(format!("`{key}` has no value"))),
                    };
                    converted.insert(name.clone(), value);
                }
                Ok(Value::Object(converted))
            }
            Shape::Enum(cases) => {
                let case = text(value)?;
                let name = camel(case);
                if cases.contains(&name) {
                    Ok(Value::String(name))
                } else {
                    let choices: Vec<String> = cases.iter().map(|case| kebab(case)).collect();
                    Err(Fail::new(format!(
                        "unknown choice `{case}`, expected one of {}",
                        choices.join(", ")
                    )))
                }
            }
            Shape::Option(inner) => inner.read_toml(value),
            Shape::List(item) => array(value)?
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    item.read_toml(value)
                        .map_err(|fail| fail.at(Step::Index(index)))
                })
                .collect::<Result<_, _>>()
                .map(Value::Array),
            Shape::U64 | Shape::S64 => match value {
                Value::Number(number) => {
                    let value = Value::String(number.to_string());
                    self.check(&value)?;
                    Ok(value)
                }
                other => Err(Fail::new(format!(
                    "expected a whole number, found {}",
                    kind(other)
                ))),
            },
            leaf => {
                leaf.check(value)?;
                Ok(value.clone())
            }
        }
    }

    fn write_toml(&self, value: &Value) -> Value {
        match (self, value) {
            (Shape::Record(fields), Value::Object(object)) => Value::Object(
                fields
                    .iter()
                    .filter_map(|(name, shape)| {
                        let value = shape.write_toml(object.get(name)?);
                        (!value.is_null()).then(|| (kebab(name), value))
                    })
                    .collect(),
            ),
            (Shape::Enum(_), Value::String(case)) => Value::String(kebab(case)),
            (Shape::Option(inner), value) if !value.is_null() => inner.write_toml(value),
            (Shape::List(item), Value::Array(items)) => {
                Value::Array(items.iter().map(|value| item.write_toml(value)).collect())
            }
            (Shape::U64 | Shape::S64, Value::String(number)) => {
                serde_json::from_str(number).unwrap_or_else(|_| value.clone())
            }
            _ => value.clone(),
        }
    }

    fn check(&self, value: &Value) -> Result<(), Fail> {
        match self {
            Shape::Null if value.is_null() => Ok(()),
            Shape::Null => Err(Fail::new(format!("expected null, found {}", kind(value)))),
            Shape::Bool => decode::<bool>(value),
            Shape::U8 => decode::<u8>(value),
            Shape::U16 => decode::<u16>(value),
            Shape::U32 => decode::<u32>(value),
            Shape::U64 => decode::<U64>(value),
            Shape::S8 => decode::<i8>(value),
            Shape::S16 => decode::<i16>(value),
            Shape::S32 => decode::<i32>(value),
            Shape::S64 => decode::<S64>(value),
            Shape::F32 => decode::<F32>(value),
            Shape::F64 => decode::<f64>(value),
            Shape::Char => decode::<char>(value),
            Shape::String => text(value).map(drop),
            Shape::Bytes => decode::<Bytes>(value),
            Shape::Enum(cases) => {
                let name = text(value)?;
                if cases.iter().any(|case| case == name) {
                    Ok(())
                } else {
                    Err(Fail::new(format!(
                        "unknown case `{name}`, expected one of {}",
                        cases.join(", ")
                    )))
                }
            }
            Shape::Record(fields) => check_fields(object(value)?, fields, false),
            Shape::Variant(cases) => {
                let object = object(value)?;
                let tag = object
                    .get("_tag")
                    .ok_or_else(|| Fail::new("missing key `_tag`"))?;
                let at_tag = |fail: Fail| fail.at(Step::Key("_tag".to_owned()));
                let tag = text(tag).map_err(at_tag)?;
                let (_, fields) = cases
                    .iter()
                    .find(|(name, _)| name == tag)
                    .ok_or_else(|| at_tag(Fail::new(format!("unknown tag `{tag}`"))))?;
                check_fields(object, fields, true)
            }
            Shape::Option(_) if value.is_null() => Ok(()),
            Shape::Option(inner) => inner.check(value),
            Shape::List(item) => array(value)?
                .iter()
                .enumerate()
                .try_for_each(|(index, value)| {
                    item.check(value)
                        .map_err(|fail| fail.at(Step::Index(index)))
                }),
            Shape::Tuple(items) => {
                let values = array(value)?;
                if values.len() != items.len() {
                    return Err(Fail::new(format!(
                        "expected {} items, found {}",
                        items.len(),
                        values.len()
                    )));
                }
                items
                    .iter()
                    .zip(values)
                    .enumerate()
                    .try_for_each(|(index, (item, value))| {
                        item.check(value)
                            .map_err(|fail| fail.at(Step::Index(index)))
                    })
            }
        }
    }
}

fn check_fields(object: &Map<String, Value>, fields: &Fields, tagged: bool) -> Result<(), Fail> {
    for (key, shape) in fields {
        let Some(value) = object.get(key) else {
            if matches!(shape, Shape::Option(_)) {
                continue;
            }
            return Err(Fail::new(format!("missing key `{key}`")));
        };
        shape
            .check(value)
            .map_err(|fail| fail.at(Step::Key(key.clone())))?;
    }
    let known = |key: &str| (tagged && key == "_tag") || fields.iter().any(|(name, _)| name == key);
    match object.keys().find(|key| !known(key)) {
        Some(key) => Err(Fail::new(format!("unknown key `{key}`"))),
        None => Ok(()),
    }
}

fn kebab(name: &str) -> String {
    let mut kebab = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            kebab.push('-');
            kebab.push(c.to_ascii_lowercase());
        } else {
            kebab.push(c);
        }
    }
    kebab
}

fn decode<'de, T: Deserialize<'de>>(value: &'de Value) -> Result<(), Fail> {
    T::deserialize(value)
        .map(drop)
        .map_err(|error| Fail::new(error.to_string()))
}

fn text(value: &Value) -> Result<&str, Fail> {
    value
        .as_str()
        .ok_or_else(|| Fail::new(format!("expected a string, found {}", kind(value))))
}

fn object(value: &Value) -> Result<&Map<String, Value>, Fail> {
    value
        .as_object()
        .ok_or_else(|| Fail::new(format!("expected an object, found {}", kind(value))))
}

fn array(value: &Value) -> Result<&Vec<Value>, Fail> {
    value
        .as_array()
        .ok_or_else(|| Fail::new(format!("expected an array, found {}", kind(value))))
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}
