use std::collections::HashMap;

use anyhow::{Context, bail};
use wit_parser::{Interface, PackageId, Param, Resolve, Type, TypeDefKind, TypeId, TypeOwner};

use crate::{interface_name, is_result, pascal, snake, stem, use_target};

pub(crate) struct Events<'a> {
    pub package: String,
    pub version: Option<String>,
    pub facts: Vec<(&'a str, TypeId)>,
    pub live: Vec<(&'a str, TypeId)>,
    pub requests: Vec<Call<'a>>,
    pub queries: Vec<Call<'a>>,
    pub folds: Vec<(&'a str, TypeId)>,
    pub reacts: Vec<Heard<'a>>,
    pub logs: Vec<Logged>,
    pub settings: Option<TypeId>,
}

pub(crate) struct Logged {
    pub type_name: String,
    pub version: String,
    pub fact: TypeId,
}

pub(crate) struct Heard<'a> {
    pub method: &'a str,
    pub type_name: String,
    pub rust: String,
}

pub(crate) struct Call<'a> {
    pub name: &'a str,
    pub params: &'a [Param],
    pub reply: Type,
    pub docs: Option<&'a str>,
}

impl Events<'_> {
    pub fn type_name(&self, name: &str) -> String {
        format!("{}/{name}", self.package)
    }
}

pub(crate) fn read(resolve: &Resolve, package: PackageId) -> anyhow::Result<Events<'_>> {
    let name = &resolve.packages[package].name;
    let interface = |name: &str| {
        resolve.packages[package]
            .interfaces
            .get(name)
            .map(|id| &resolve.interfaces[*id])
    };
    let facts = interface("facts").map_or(Ok(Vec::new()), |facts| {
        read_records(resolve, facts, "facts", "fact")
    })?;
    let live = interface("live").map_or(Ok(Vec::new()), |live| {
        read_records(resolve, live, "live", "live update")
    })?;
    let requests = interface("requests")
        .map_or(Ok(Vec::new()), |requests| read_requests(resolve, requests))?;
    let queries =
        interface("queries").map_or(Ok(Vec::new()), |queries| read_queries(resolve, queries))?;
    let folds =
        interface("folds").map_or(Ok(Vec::new()), |folds| read_folds(resolve, package, folds))?;
    let reacts = interface("reacts").map_or(Ok(Vec::new()), |reacts| {
        read_reacts(resolve, package, reacts)
    })?;
    let logs =
        interface("logs").map_or(Ok(Vec::new()), |logs| read_logs(resolve, package, logs))?;
    let settings = interface("settings")
        .map(|settings| read_settings(resolve, settings))
        .transpose()?;
    let mut handlers = HashMap::new();
    let methods = reacts
        .iter()
        .map(|heard| (snake(heard.method), "heard fact"))
        .chain(
            requests
                .iter()
                .map(|request| (snake(request.name), "request")),
        );
    for (method, kind) in methods {
        if let Some(other) = handlers.insert(method.clone(), kind) {
            bail!(
                "the reactor's handler `{method}` would be for both a {other} and a {kind}; rename one with `use … as`"
            );
        }
    }
    let mut kinds = HashMap::new();
    let names = facts
        .iter()
        .map(|(name, _)| (*name, "fact"))
        .chain(live.iter().map(|(name, _)| (*name, "live update")))
        .chain(requests.iter().map(|request| (request.name, "request")))
        .chain(queries.iter().map(|query| (query.name, "query")));
    for (name, kind) in names {
        if let Some(other) = kinds.insert(name, kind) {
            bail!("`{name}` is both a {other} and a {kind}");
        }
    }
    if folds.is_empty() && !queries.is_empty() {
        bail!("`queries` reads a fold's state, so list the facts it folds in `interface folds`");
    }
    let version = name.version.as_ref().map(ToString::to_string);
    if version.is_none() && !(facts.is_empty() && live.is_empty() && requests.is_empty()) {
        bail!(
            "`{}:{}` declares events, so it needs a version (`package {}:{}@0.1.0;`)",
            name.namespace,
            name.name,
            name.namespace,
            name.name
        );
    }
    Ok(Events {
        package: format!("{}:{}", name.namespace, name.name),
        version,
        facts,
        live,
        requests,
        queries,
        folds,
        reacts,
        logs,
        settings,
    })
}

fn read_settings(resolve: &Resolve, settings: &Interface) -> anyhow::Result<TypeId> {
    if let Some(function) = settings.functions.keys().next() {
        bail!("`settings` declares types, so the function `{function}` can't be declared there");
    }
    let id = *settings
        .types
        .get("settings")
        .context("`interface settings` needs a record named `settings`")?;
    match resolve.types[id].kind {
        TypeDefKind::Record(_) => Ok(id),
        _ => bail!("`settings` in `interface settings` must be a record"),
    }
}

fn read_records<'a>(
    resolve: &Resolve,
    interface: &'a Interface,
    label: &str,
    kind: &str,
) -> anyhow::Result<Vec<(&'a str, TypeId)>> {
    if let Some(function) = interface.functions.keys().next() {
        bail!("`{label}` holds records, so the function `{function}` belongs in `requests`");
    }
    let mut records = Vec::new();
    for (name, id) in &interface.types {
        if use_target(resolve, *id).is_some() {
            continue;
        }
        if !matches!(resolve.types[*id].kind, TypeDefKind::Record(_)) {
            bail!(
                "`{name}` in `{label}` isn't a record. Every type defined in `{label}` is a {kind}, so define helper types in another interface and `use` them"
            );
        }
        records.push((name.as_str(), *id));
    }
    Ok(records)
}

fn holds_functions(resolve: &Resolve, interface: &Interface, role: &str) -> anyhow::Result<()> {
    if let Some((name, _)) = interface
        .types
        .iter()
        .find(|(_, id)| use_target(resolve, **id).is_none())
    {
        bail!("`{role}` holds functions, so define `{name}` in another interface and `use` it");
    }
    Ok(())
}

fn read_requests<'a>(resolve: &Resolve, requests: &'a Interface) -> anyhow::Result<Vec<Call<'a>>> {
    holds_functions(resolve, requests, "requests")?;
    requests
        .functions
        .iter()
        .map(|(name, function)| {
            let reply = function
                .result
                .filter(|ty| is_result(resolve, *ty))
                .with_context(|| {
                    format!("request `{name}` has to return a `result<reply, error>`")
                })?;
            Ok(Call {
                name,
                params: &function.params,
                reply,
                docs: function.docs.contents.as_deref(),
            })
        })
        .collect()
}

fn read_queries<'a>(resolve: &Resolve, queries: &'a Interface) -> anyhow::Result<Vec<Call<'a>>> {
    holds_functions(resolve, queries, "queries")?;
    queries
        .functions
        .iter()
        .map(|(name, function)| {
            let reply = function
                .result
                .with_context(|| format!("query `{name}` has to return a value"))?;
            Ok(Call {
                name,
                params: &function.params,
                reply,
                docs: function.docs.contents.as_deref(),
            })
        })
        .collect()
}

fn read_folds<'a>(
    resolve: &'a Resolve,
    package: PackageId,
    folds: &'a Interface,
) -> anyhow::Result<Vec<(&'a str, TypeId)>> {
    if let Some(function) = folds.functions.keys().next() {
        bail!("`folds` lists facts with `use`, so the function `{function}` belongs in `queries`");
    }
    folds
        .types
        .iter()
        .map(|(name, id)| {
            let fact = use_target(resolve, *id).with_context(|| {
                format!("`folds` lists facts with `use`, so `{name}` can't be defined there")
            })?;
            let def = &resolve.types[fact];
            let here = matches!(def.owner,
                TypeOwner::Interface(interface) if resolve.interfaces[interface].package == Some(package));
            if !here {
                bail!(
                    "`{name}` comes from another package, and folding another package's facts isn't supported yet"
                );
            }
            if interface_name(resolve, fact) != "facts" || !matches!(def.kind, TypeDefKind::Record(_)) {
                bail!("`{name}` in `folds` isn't a fact. `folds` lists records from `interface facts`");
            }
            Ok((def.name.as_deref().unwrap_or(name), fact))
        })
        .collect()
}

fn read_reacts<'a>(
    resolve: &'a Resolve,
    package: PackageId,
    reacts: &'a Interface,
) -> anyhow::Result<Vec<Heard<'a>>> {
    holds_only_uses(reacts, "reacts")?;
    reacts
        .types
        .iter()
        .map(|(name, id)| {
            let (owner, fact_name) = used_fact(resolve, "reacts", name, *id)?;
            let owner_name = &resolve.packages[owner].name;
            let rust = if owner == package {
                pascal(fact_name)
            } else {
                format!("{}::{}", stem(owner_name), pascal(fact_name))
            };
            Ok(Heard {
                method: name,
                type_name: format!("{}:{}/{fact_name}", owner_name.namespace, owner_name.name),
                rust,
            })
        })
        .collect()
}

fn read_logs(
    resolve: &Resolve,
    package: PackageId,
    logs: &Interface,
) -> anyhow::Result<Vec<Logged>> {
    holds_only_uses(logs, "logs")?;
    logs.types
        .iter()
        .map(|(name, id)| {
            let (owner, fact_name) = used_fact(resolve, "logs", name, *id)?;
            if owner == package {
                bail!("`{name}` is this package's own fact, which it logs without listing it in `logs`");
            }
            let owner_name = &resolve.packages[owner].name;
            let package_name = format!("{}:{}", owner_name.namespace, owner_name.name);
            let version = owner_name
                .version
                .as_ref()
                .with_context(|| format!("`{package_name}` has no version, so its facts can't be logged"))?;
            Ok(Logged {
                type_name: format!("{package_name}/{fact_name}"),
                version: version.to_string(),
                fact: use_target(resolve, *id).context("a listed fact has no target")?,
            })
        })
        .collect()
}

fn holds_only_uses(interface: &Interface, label: &str) -> anyhow::Result<()> {
    match interface.functions.keys().next() {
        Some(function) => bail!(
            "`{label}` lists facts with `use`, so the function `{function}` can't be declared there"
        ),
        None => Ok(()),
    }
}

fn used_fact<'a>(
    resolve: &'a Resolve,
    label: &str,
    name: &'a str,
    id: TypeId,
) -> anyhow::Result<(PackageId, &'a str)> {
    let fact = use_target(resolve, id).with_context(|| {
        format!("`{label}` lists facts with `use`, so `{name}` can't be defined there")
    })?;
    let def = &resolve.types[fact];
    let owner = match def.owner {
        TypeOwner::Interface(interface) => resolve.interfaces[interface].package,
        _ => None,
    };
    let owner = owner.filter(|_| {
        interface_name(resolve, fact) == "facts" && matches!(def.kind, TypeDefKind::Record(_))
    });
    let Some(owner) = owner else {
        bail!(
            "`{name}` in `{label}` isn't a fact. `{label}` lists records from a package's `interface facts`"
        );
    };
    Ok((owner, def.name.as_deref().unwrap_or(name)))
}
