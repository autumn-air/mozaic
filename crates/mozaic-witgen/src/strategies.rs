use anyhow::{Context, bail};
use wit_parser::{PackageId, Resolve, Type, TypeDefKind, TypeId, TypeOwner};

use crate::events::{Call, Events};
use crate::{is_byte, pascal, record_payload, snake, use_target};

const RS_RUNTIME: &str = "mozaic_wit_json";
const TUPLE_LIMIT: usize = 10;

pub(crate) struct Strategies<'a> {
    resolve: &'a Resolve,
    package: PackageId,
    out: String,
}

fn finite(kind: &str) -> String {
    let flags = ["POSITIVE", "NEGATIVE", "NORMAL", "SUBNORMAL", "ZERO"]
        .map(|flag| format!("proptest::num::{kind}::{flag}"))
        .join(" | ");
    format!("({flags})")
}

fn fact_list(events: &Events, facts: &[(&str, TypeId)]) -> Vec<(String, String)> {
    facts
        .iter()
        .map(|(name, _)| (events.type_name(name), snake(name)))
        .collect()
}

impl<'a> Strategies<'a> {
    pub(crate) fn new(resolve: &'a Resolve, package: PackageId) -> Self {
        Strategies {
            resolve,
            package,
            out: String::new(),
        }
    }

    pub(crate) fn generate(
        mut self,
        events: &Events,
        with_queries: bool,
    ) -> anyhow::Result<String> {
        let version = events.version.as_deref().unwrap_or("0.0.0");
        self.out
            .push_str(&format!("pub const VERSION: &str = \"{version}\";\n\n"));
        for id in crate::own_types(self.resolve, self.package) {
            self.named(id)?;
        }
        if with_queries {
            for query in &events.queries {
                self.call(query)?;
            }
        }
        self.any("any_fact", &fact_list(events, &events.facts));
        if with_queries {
            self.any("any_folded", &fact_list(events, &events.folds));
            let queries: Vec<(String, String)> = events
                .queries
                .iter()
                .map(|query| (events.type_name(query.name), snake(query.name)))
                .collect();
            self.any("any_query", &queries);
        }
        Ok(self.out)
    }

    fn any(&mut self, name: &str, entries: &[(String, String)]) {
        if entries.is_empty() {
            return;
        }
        let arms: String = entries
            .iter()
            .map(|(type_name, function)| {
                format!(
                    "\n        {function}().prop_map(|value| (\"{type_name}\", serde_json::to_value(value).expect(\"a generated value encodes\"))),"
                )
            })
            .collect();
        self.out.push_str(&format!(
            "pub fn {name}() -> impl proptest::strategy::Strategy<Value = (&'static str, serde_json::Value)> {{\n    proptest::prop_oneof![{arms}\n    ]\n}}\n\n"
        ));
    }

    fn function(&mut self, name: &str, value: &str, body: String) {
        self.out.push_str(&format!(
            "pub fn {}() -> impl proptest::strategy::Strategy<Value = {value}> {{\n    {body}\n}}\n\n",
            snake(name)
        ));
    }

    fn call(&mut self, call: &Call) -> anyhow::Result<()> {
        let fields: Vec<(&str, Type)> = call
            .params
            .iter()
            .map(|param| (param.name.as_str(), param.ty))
            .collect();
        let name = pascal(call.name);
        let body = self.record(&name, &fields)?;
        self.function(call.name, &name, body);
        Ok(())
    }

    fn named(&mut self, id: TypeId) -> anyhow::Result<()> {
        let def = &self.resolve.types[id];
        let wit_name = def
            .name
            .clone()
            .context("only named types get strategies")?;
        if use_target(self.resolve, id)
            .is_some_and(|target| self.resolve.types[target].name == def.name)
        {
            return Ok(());
        }
        let name = pascal(&wit_name);
        let body = match &def.kind {
            TypeDefKind::Record(record) => {
                let fields: Vec<(&str, Type)> = record
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), field.ty))
                    .collect();
                self.record(&name, &fields)?
            }
            TypeDefKind::Variant(variant) => {
                let arms = variant
                    .cases
                    .iter()
                    .map(|case| {
                        let case_name = pascal(&case.name);
                        Ok(match case.ty {
                            None => format!("proptest::strategy::Just({name}::{case_name})"),
                            Some(ty) => match record_payload(self.resolve, ty) {
                                Some((payload, _)) => {
                                    let record = self.resolve.types[payload]
                                        .name
                                        .as_deref()
                                        .context("record payloads must be named")?;
                                    format!("{}().prop_map({name}::{case_name})", snake(record))
                                }
                                None => format!(
                                    "{}.prop_map(|value| {name}::{case_name} {{ value }})",
                                    self.strategy(ty)?
                                ),
                            },
                        })
                    })
                    .collect::<anyhow::Result<Vec<_>>>()?;
                one_of(&arms)
            }
            TypeDefKind::Enum(e) => one_of(
                &e.cases
                    .iter()
                    .map(|case| format!("proptest::strategy::Just({name}::{})", pascal(&case.name)))
                    .collect::<Vec<_>>(),
            ),
            TypeDefKind::Flags(flags) => {
                let fields: Vec<String> =
                    flags.flags.iter().map(|flag| snake(&flag.name)).collect();
                let strategies =
                    vec!["proptest::arbitrary::any::<bool>()".to_owned(); fields.len()];
                construct(&name, &fields, &strategies)
            }
            TypeDefKind::Type(target) => self.strategy(*target)?,
            TypeDefKind::Option(_)
            | TypeDefKind::List(_)
            | TypeDefKind::Tuple(_)
            | TypeDefKind::Result(_) => self.inline(id)?,
            _ => bail!("`{wit_name}` has no strategy"),
        };
        self.function(&wit_name, &name, body);
        Ok(())
    }

    fn record(&self, name: &str, fields: &[(&str, Type)]) -> anyhow::Result<String> {
        let names: Vec<String> = fields.iter().map(|(field, _)| snake(field)).collect();
        let strategies = fields
            .iter()
            .map(|(_, ty)| self.strategy(*ty))
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(construct(name, &names, &strategies))
    }

    fn strategy(&self, ty: Type) -> anyhow::Result<String> {
        Ok(match ty {
            Type::Bool => "proptest::arbitrary::any::<bool>()".into(),
            Type::U8 => "proptest::arbitrary::any::<u8>()".into(),
            Type::U16 => "proptest::arbitrary::any::<u16>()".into(),
            Type::U32 => "proptest::arbitrary::any::<u32>()".into(),
            Type::U64 => format!(
                "proptest::prop_oneof![0u64..8, proptest::arbitrary::any::<u64>()].prop_map({RS_RUNTIME}::U64)"
            ),
            Type::S8 => "proptest::arbitrary::any::<i8>()".into(),
            Type::S16 => "proptest::arbitrary::any::<i16>()".into(),
            Type::S32 => "proptest::arbitrary::any::<i32>()".into(),
            Type::S64 => format!("proptest::arbitrary::any::<i64>().prop_map({RS_RUNTIME}::S64)"),
            Type::F32 => format!("{}.prop_map({RS_RUNTIME}::F32)", finite("f32")),
            Type::F64 => format!("{}.prop_map({RS_RUNTIME}::F64)", finite("f64")),
            Type::Char => "proptest::arbitrary::any::<char>()".into(),
            Type::String => {
                "proptest::prop_oneof![\"[ab]?\", proptest::arbitrary::any::<String>()]".into()
            }
            Type::ErrorContext => bail!("error-context has no strategy"),
            Type::Id(id) => match self.resolve.types[id].name.as_deref() {
                Some(name) => match self.owning_crate(id) {
                    Some(other) => format!("{other}::strategies::{}()", snake(name)),
                    None => format!("{}()", snake(name)),
                },
                None => self.inline(id)?,
            },
        })
    }

    fn owning_crate(&self, id: TypeId) -> Option<String> {
        let mut id = id;
        while let Some(target) = use_target(self.resolve, id)
            .filter(|target| self.resolve.types[*target].name == self.resolve.types[id].name)
        {
            id = target;
        }
        let TypeOwner::Interface(interface) = self.resolve.types[id].owner else {
            return None;
        };
        let owner = self.resolve.interfaces[interface].package?;
        (owner != self.package).then(|| crate::stem(&self.resolve.packages[owner].name))
    }

    fn inline(&self, id: TypeId) -> anyhow::Result<String> {
        Ok(match &self.resolve.types[id].kind {
            TypeDefKind::Option(inner) => {
                format!("proptest::option::of({})", self.strategy(*inner)?)
            }
            TypeDefKind::List(inner) if is_byte(self.resolve, *inner) => format!(
                "proptest::collection::vec(proptest::arbitrary::any::<u8>(), 0..16).prop_map({RS_RUNTIME}::Bytes)"
            ),
            TypeDefKind::List(inner) => {
                format!(
                    "proptest::collection::vec({}, 0..4)",
                    self.strategy(*inner)?
                )
            }
            TypeDefKind::Tuple(tuple) => {
                let parts = tuple
                    .types
                    .iter()
                    .map(|ty| self.strategy(*ty))
                    .collect::<anyhow::Result<Vec<_>>>()?;
                format!("({},)", parts.join(", "))
            }
            TypeDefKind::Result(result) => {
                let arm = |ty: Option<Type>| {
                    ty.map_or(Ok("proptest::strategy::Just(())".into()), |ty| {
                        self.strategy(ty)
                    })
                };
                format!(
                    "proptest::prop_oneof![{}.prop_map(|value| {RS_RUNTIME}::WitResult::Ok {{ value }}), {}.prop_map(|value| {RS_RUNTIME}::WitResult::Err {{ value }})]",
                    arm(result.ok)?,
                    arm(result.err)?
                )
            }
            TypeDefKind::Type(ty) => self.strategy(*ty)?,
            _ => bail!("this anonymous type has no strategy"),
        })
    }
}

fn one_of(arms: &[String]) -> String {
    let arms: String = arms.iter().map(|arm| format!("\n        {arm},")).collect();
    format!("proptest::prop_oneof![{arms}\n    ]")
}

fn construct(name: &str, fields: &[String], strategies: &[String]) -> String {
    if fields.is_empty() {
        return format!("proptest::strategy::Just({name} {{}})");
    }
    let (pattern, strategy) = nest(fields, strategies);
    format!(
        "{strategy}.prop_map(|{pattern}| {name} {{ {} }})",
        fields.join(", ")
    )
}

fn nest(fields: &[String], strategies: &[String]) -> (String, String) {
    if fields.len() <= TUPLE_LIMIT {
        return (
            format!("({},)", fields.join(", ")),
            format!("({},)", strategies.join(", ")),
        );
    }
    let (patterns, nested): (Vec<String>, Vec<String>) = fields
        .chunks(TUPLE_LIMIT)
        .zip(strategies.chunks(TUPLE_LIMIT))
        .map(|(fields, strategies)| nest(fields, strategies))
        .unzip();
    (
        format!("({},)", patterns.join(", ")),
        format!("({},)", nested.join(", ")),
    )
}
