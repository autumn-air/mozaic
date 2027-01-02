use std::collections::BTreeMap;
use std::path::Path;

use semver::Version;
use wit_parser::{PackageName, Type, TypeDefKind, TypeId, TypeOwner};

use crate::depends::{self, package_of};
use crate::uses::{self, OutOfRange, Uses};
use crate::{Catalog, Validator, WitPackage, events, history, parse_text, wit_files};

const SMALLEST_RECORD: usize = 2;
const ITS_OWN: [&str; 3] = ["reacts", "logs", "folds"];
const SETTINGS: &str = "settings";

#[derive(Debug, PartialEq, Eq)]
pub struct Repeated {
    pub fact: String,
    pub record: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct StalePin {
    pub wanted: String,
    pub installed: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Unmet {
    pub out: OutOfRange,
    pub optional: bool,
}

pub fn undocumented(wit: &WitPackage) -> anyhow::Result<Vec<String>> {
    let catalog = Catalog::new(&wit.resolve, wit.package)?;
    let own = format!("{}/", package_of(wit.name()));
    let package = catalog
        .description()
        .is_none()
        .then(|| package_of(wit.name()));
    let items = catalog
        .entries()
        .keys()
        .filter(|type_name| type_name.starts_with(&own) && catalog.doc(type_name).is_none())
        .cloned();
    Ok(package.into_iter().chain(items).collect())
}

pub fn repeated_records(wit: &WitPackage) -> anyhow::Result<Vec<Repeated>> {
    let resolve = &wit.resolve;
    let events = events::read(resolve, wit.package)?;
    let facts: Vec<TypeId> = events.facts.iter().map(|(_, id)| *id).collect();
    let records: Vec<TypeId> = resolve
        .types
        .iter()
        .filter(|(id, def)| {
            matches!(def.owner, TypeOwner::Interface(owner) if resolve.interfaces[owner].package == Some(wit.package))
                && matches!(&def.kind, TypeDefKind::Record(record) if record.fields.len() >= SMALLEST_RECORD)
                && !facts.contains(id)
                && events.settings != Some(*id)
        })
        .map(|(id, _)| id)
        .collect();
    let mut found = Vec::new();
    for (name, fact) in &events.facts {
        for record in &records {
            if repeats(wit, *fact, *record)? {
                found.push(Repeated {
                    fact: events.type_name(name),
                    record: resolve.types[*record].name.clone().unwrap_or_default(),
                });
            }
        }
    }
    Ok(found)
}

fn repeats(wit: &WitPackage, fact: TypeId, record: TypeId) -> anyhow::Result<bool> {
    let resolve = &wit.resolve;
    let (TypeDefKind::Record(fact), TypeDefKind::Record(record)) =
        (&resolve.types[fact].kind, &resolve.types[record].kind)
    else {
        return Ok(false);
    };
    for wanted in &record.fields {
        let Some(field) = fact.fields.iter().find(|field| field.name == wanted.name) else {
            return Ok(false);
        };
        let same =
            Validator::new(resolve, field.ty)?.same_encoding(&Validator::new(resolve, wanted.ty)?);
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn changed(old: &WitPackage, new: &WitPackage) -> anyhow::Result<Option<String>> {
    let old = Catalog::new(&old.resolve, old.package)?;
    let new = Catalog::new(&new.resolve, new.package)?;
    Ok(old
        .entries()
        .iter()
        .find(|(type_name, entry)| {
            new.get(type_name)
                .is_none_or(|now| !history::same_entry(entry, now))
        })
        .map(|(type_name, _)| type_name.clone()))
}

pub fn breaking(old: &WitPackage, new: &WitPackage) -> anyhow::Result<Option<String>> {
    let now = Catalog::new(&new.resolve, new.package)?;
    let was = Catalog::new(&old.resolve, old.package)?;
    let entry = was.entries().iter().find(|(type_name, entry)| {
        now.get(type_name)
            .is_none_or(|now| !history::only_adds(entry, now))
    });
    if let Some((type_name, _)) = entry {
        return Ok(Some(type_name.clone()));
    }
    let now = named_types(new)?;
    Ok(named_types(old)?
        .iter()
        .find(|(at, shape)| {
            now.get(*at).is_none_or(|now| {
                if is_settings(at) {
                    !now.keeps_fields_of(shape)
                } else {
                    !now.only_adds_to(shape)
                }
            })
        })
        .map(|((_, type_name), _)| type_name.clone()))
}

fn is_settings((interface, type_name): &(String, String)) -> bool {
    interface == SETTINGS && type_name.ends_with("/settings")
}

fn named_types(wit: &WitPackage) -> anyhow::Result<BTreeMap<(String, String), Validator>> {
    let resolve = &wit.resolve;
    let package = package_of(wit.name());
    resolve.packages[wit.package]
        .interfaces
        .iter()
        .filter(|(interface, _)| !ITS_OWN.contains(&interface.as_str()))
        .flat_map(|(interface, id)| {
            let types = resolve.interfaces[*id].types.iter();
            types.map(move |(name, id)| (interface, name, *id))
        })
        .map(|(interface, name, id)| {
            Ok((
                (interface.clone(), format!("{package}/{name}")),
                Validator::new(resolve, Type::Id(id))?,
            ))
        })
        .collect()
}

pub fn installed_packages(dirs: &[&Path]) -> anyhow::Result<Vec<String>> {
    Ok(installed(dirs)?.iter().map(package_of).collect())
}

fn installed(dirs: &[&Path]) -> anyhow::Result<Vec<PackageName>> {
    let mut have = Vec::new();
    for dir in dirs {
        for file in wit_files(dir)? {
            let Ok(contents) = std::fs::read_to_string(&file) else {
                continue;
            };
            if let Ok(group) = parse_text(&file, &contents) {
                have.push(group.main.name);
            }
        }
    }
    Ok(have)
}

fn versions<'a>(have: &'a [PackageName], package: &str) -> Vec<&'a Version> {
    have.iter()
        .filter(|installed| package_of(installed) == package)
        .filter_map(|installed| installed.version.as_ref())
        .collect()
}

pub fn unmet_ranges(path: &Path, text: &str, installed_in: &[&Path]) -> anyhow::Result<Vec<Unmet>> {
    let declared = Uses::beside(path)?;
    let optional = uses::optional_in(path, text)?;
    let have = installed(installed_in)?;
    let unmet = declared.packages().filter_map(|package| {
        let range = declared.range(package)?;
        let optional = optional.iter().any(|each| each == package);
        let versions = versions(&have, package);
        if versions.iter().any(|version| range.holds(version)) || optional && versions.is_empty() {
            return None;
        }
        Some(Unmet {
            out: OutOfRange::new(package, range, versions.into_iter().max()),
            optional,
        })
    });
    Ok(unmet.collect())
}

pub fn stale_pins(path: &Path, installed_in: &[&Path]) -> anyhow::Result<Vec<StalePin>> {
    let text = std::fs::read_to_string(path)?;
    let main = parse_text(path, &text)?;
    let have = installed(installed_in)?;
    let ranges = Uses::beside(path)?;
    let mut stale = Vec::new();
    for wanted in main.main.foreign_deps.keys() {
        let Some(version) = &wanted.version else {
            continue;
        };
        let package = package_of(wanted);
        if ranges.range(&package).is_some() {
            continue;
        }
        let same = versions(&have, &package);
        let fits = same
            .iter()
            .any(|installed| depends::caret(version, installed));
        if let (false, Some(newest)) = (fits, same.iter().max()) {
            stale.push(StalePin {
                wanted: format!("{package}@{version}"),
                installed: newest.to_string(),
            });
        }
    }
    Ok(stale)
}
