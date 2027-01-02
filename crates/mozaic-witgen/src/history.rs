use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, bail};
use semver::Version;

use wit_parser::{Type, TypeDefKind};

use crate::{Catalog, Entry, Validator, WitPackage, is_option, pascal, snake, words};

pub(crate) struct Chain<'a> {
    pub versions: Vec<Version>,
    pub modules: Vec<(String, &'a WitPackage)>,
    pub upcasts: Vec<Upcast>,
}

pub(crate) struct Upcast {
    pub type_name: String,
    pub from: Version,
    pub method: String,
    pub old: String,
    pub new: String,
    pub stub: String,
}

struct Step<'a> {
    version: Version,
    wit: &'a WitPackage,
    catalog: Catalog,
}

pub(crate) fn load(dir: &Path, package: &str, beside: &[&Path]) -> anyhow::Result<Vec<WitPackage>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let prefix = format!("{package}@");
    let mut paths = std::fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.retain(|path| {
        path.extension().is_some_and(|extension| extension == "wit")
            && path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(&prefix))
    });
    paths.sort();
    let beside: Vec<&Path> = beside.iter().copied().chain([dir]).collect();
    paths
        .iter()
        .map(|path| {
            WitPackage::load_beside(path, &beside)
                .with_context(|| format!("reading {}", path.display()))
        })
        .collect()
}

pub(crate) fn module_name(version: &Version) -> String {
    format!("v{}", version.to_string().replace(['.', '-', '+'], "_"))
}

pub(crate) fn chain<'a>(
    current: &'a WitPackage,
    history: &'a [WitPackage],
) -> anyhow::Result<Option<Chain<'a>>> {
    let name = current.name();
    if history.is_empty() {
        let Some(version) = name.version.clone() else {
            return Ok(None);
        };
        let has_events = !Catalog::new(&current.resolve, current.package)?
            .entries()
            .is_empty();
        return Ok(has_events.then(|| Chain {
            versions: vec![version],
            modules: Vec::new(),
            upcasts: Vec::new(),
        }));
    }
    let id = format!("{}:{}", name.namespace, name.name);
    let current_version = name
        .version
        .clone()
        .with_context(|| format!("`{id}` has a history/, so it needs a version"))?;
    let mut steps = Vec::new();
    for past in history {
        let past_name = past.name();
        if past_name.namespace != name.namespace || past_name.name != name.name {
            bail!("history/ holds `{past_name}`, which isn't a version of `{id}`");
        }
        let version = past_name
            .version
            .clone()
            .with_context(|| format!("history/ holds `{past_name}` without a version"))?;
        if steps.iter().any(|step: &Step| step.version == version) {
            bail!("history/ holds `{id}@{version}` twice");
        }
        let catalog = Catalog::new(&past.resolve, past.package)?;
        steps.push(Step {
            version,
            wit: past,
            catalog,
        });
    }
    steps.sort_by(|a, b| a.version.cmp(&b.version));
    let current_catalog = Catalog::new(&current.resolve, current.package)?;
    let latest = steps.last().expect("history isn't empty");
    if latest.version > current_version {
        bail!(
            "history/ holds `{id}@{}`, which is newer than the current {current_version}",
            latest.version
        );
    }
    if latest.version == current_version {
        if let Some(type_name) = first_difference(&latest.catalog, &current_catalog) {
            bail!(
                "`{id}@{current_version}` is already in history/, and `{type_name}` changed since. Bump the package version"
            );
        }
        steps.pop();
    }
    steps.push(Step {
        version: current_version,
        wit: current,
        catalog: current_catalog,
    });
    upcasts(steps)
}

fn upcasts(steps: Vec<Step<'_>>) -> anyhow::Result<Option<Chain<'_>>> {
    let last = steps.len() - 1;
    let mut upcasts = Vec::new();
    let mut modules = BTreeSet::new();
    for (index, pair) in steps.windows(2).enumerate() {
        let [old, new] = pair else { continue };
        for (type_name, old_entry) in old.catalog.entries() {
            let Some(new_entry) = new.catalog.get(type_name) else {
                if let Entry::Live(_) | Entry::Query { .. } = old_entry {
                    continue;
                }
                bail!(
                    "`{type_name}` was removed in {}, and removing an event isn't supported yet",
                    new.version
                );
            };
            if !same_kind(old_entry, new_entry) {
                bail!(
                    "`{type_name}` changed between a {} and a {} in {}",
                    kind(old_entry),
                    kind(new_entry),
                    new.version
                );
            }
            if let Entry::Query { .. } | Entry::Live(_) = old_entry {
                continue;
            }
            if !reply_only_adds(old_entry, new_entry) {
                bail!(
                    "the reply to `{type_name}` changed in {}, and replies can't be upcast until a reply's envelope `type` is settled (ADR 0018)",
                    new.version
                );
            }
            if same_payload(old_entry, new_entry) {
                continue;
            }
            let local = type_name.rsplit('/').next().unwrap_or(type_name);
            let name = pascal(local);
            let current = steps[last].catalog.get(type_name);
            let new_type = if current.is_some_and(|current| same_payload(new_entry, current)) {
                name.clone()
            } else {
                modules.insert(index + 1);
                format!("{}::{name}", module_name(&new.version))
            };
            modules.insert(index);
            let method = format!(
                "{}_{}",
                words(local).collect::<Vec<_>>().join("_"),
                &module_name(&old.version)[1..]
            );
            let old_type = format!("{}::{name}", module_name(&old.version));
            let stub = stub(
                &method,
                &old_type,
                &new_type,
                fields_of(old.wit, local),
                fields_of(new.wit, local),
            );
            upcasts.push(Upcast {
                type_name: type_name.clone(),
                from: old.version.clone(),
                method,
                old: old_type,
                new: new_type,
                stub,
            });
        }
    }
    Ok(Some(Chain {
        versions: steps.iter().map(|step| step.version.clone()).collect(),
        modules: modules
            .into_iter()
            .map(|index| (module_name(&steps[index].version), steps[index].wit))
            .collect(),
        upcasts,
    }))
}

struct Field {
    name: String,
    optional: bool,
}

fn fields_of(wit: &WitPackage, local: &str) -> Option<Vec<Field>> {
    let resolve = &wit.resolve;
    let field = |name: &str, ty: Type| Field {
        name: name.to_owned(),
        optional: is_option(resolve, ty),
    };
    resolve.packages[wit.package]
        .interfaces
        .values()
        .find_map(|interface| {
            let interface = &resolve.interfaces[*interface];
            let record = interface
                .types
                .get(local)
                .and_then(|id| match &resolve.types[*id].kind {
                    TypeDefKind::Record(record) => Some(
                        record
                            .fields
                            .iter()
                            .map(|declared| field(&declared.name, declared.ty))
                            .collect(),
                    ),
                    _ => None,
                });
            record.or_else(|| {
                interface.functions.get(local).map(|call| {
                    call.params
                        .iter()
                        .map(|param| field(&param.name, param.ty))
                        .collect()
                })
            })
        })
}

fn stub(
    method: &str,
    old_type: &str,
    new_type: &str,
    old_fields: Option<Vec<Field>>,
    new_fields: Option<Vec<Field>>,
) -> String {
    let body = match (old_fields, new_fields) {
        (Some(old), Some(new)) => {
            let filled: String = new
                .iter()
                .filter_map(|field| {
                    let name = snake(&field.name);
                    if old.iter().any(|old| old.name == field.name) {
                        Some(format!("            {name}: old.{name},\n"))
                    } else {
                        field
                            .optional
                            .then(|| format!("            {name}: None,\n"))
                    }
                })
                .collect();
            format!("        {new_type} {{\n{filled}        }}\n")
        }
        _ => "        todo!(\"turn the old payload into this version's\")\n".to_owned(),
    };
    format!("    fn {method}(old: {old_type}) -> {new_type} {{\n{body}    }}\n")
}

fn kind(entry: &Entry) -> &'static str {
    match entry {
        Entry::Fact(_) => "fact",
        Entry::Live(_) => "live update",
        Entry::Request { .. } => "request",
        Entry::Query { .. } => "query",
    }
}

fn same_kind(a: &Entry, b: &Entry) -> bool {
    kind(a) == kind(b)
}

fn payloads<'e>(a: &'e Entry, b: &'e Entry) -> Option<(&'e Validator, &'e Validator)> {
    match (a, b) {
        (Entry::Fact(a), Entry::Fact(b))
        | (Entry::Live(a), Entry::Live(b))
        | (Entry::Request { payload: a, .. }, Entry::Request { payload: b, .. })
        | (Entry::Query { args: a, .. }, Entry::Query { args: b, .. }) => Some((a, b)),
        _ => None,
    }
}

fn replies<'e>(a: &'e Entry, b: &'e Entry) -> Option<(&'e Validator, &'e Validator)> {
    match (a, b) {
        (Entry::Request { reply: a, .. }, Entry::Request { reply: b, .. })
        | (Entry::Query { reply: a, .. }, Entry::Query { reply: b, .. }) => Some((a, b)),
        _ => None,
    }
}

fn same_payload(a: &Entry, b: &Entry) -> bool {
    payloads(a, b).is_some_and(|(a, b)| a.same_encoding(b))
}

fn same_reply(a: &Entry, b: &Entry) -> bool {
    replies(a, b).is_none_or(|(a, b)| a.same_encoding(b))
}

fn reply_only_adds(old: &Entry, new: &Entry) -> bool {
    replies(old, new).is_none_or(|(old, new)| new.only_adds_to(old))
}

pub(crate) fn only_adds(old: &Entry, new: &Entry) -> bool {
    payloads(old, new).is_some_and(|(old, new)| new.only_adds_to(old)) && reply_only_adds(old, new)
}

pub(crate) fn same_entry(a: &Entry, b: &Entry) -> bool {
    same_kind(a, b) && same_payload(a, b) && same_reply(a, b)
}

fn first_difference(a: &Catalog, b: &Catalog) -> Option<String> {
    a.entries()
        .keys()
        .chain(b.entries().keys())
        .find(|type_name| match (a.get(type_name), b.get(type_name)) {
            (Some(x), Some(y)) => !same_entry(x, y),
            _ => true,
        })
        .cloned()
}
