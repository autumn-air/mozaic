use std::collections::BTreeMap;

use anyhow::Context;
use wit_parser::{PackageId, Resolve, Type};

use crate::Validator;
use crate::events::{self, Call};

pub struct Catalog {
    version: String,
    entries: BTreeMap<String, Entry>,
    folds: Vec<String>,
    reacts: Vec<String>,
    requests: Vec<String>,
    logs: Vec<(String, String)>,
    settings: Option<Validator>,
    docs: BTreeMap<String, String>,
    description: Option<String>,
}

pub enum Entry {
    Fact(Validator),
    Live(Validator),
    Request {
        payload: Validator,
        reply: Validator,
    },
    Query {
        args: Validator,
        reply: Validator,
    },
}

impl Catalog {
    pub fn new(resolve: &Resolve, package: PackageId) -> anyhow::Result<Self> {
        let events = events::read(resolve, package)?;
        let version = events
            .version
            .clone()
            .with_context(|| format!("`{}` needs a version to have a catalog", events.package))?;
        let mut entries = BTreeMap::new();
        for (name, id) in &events.facts {
            entries.insert(
                events.type_name(name),
                Entry::Fact(Validator::new(resolve, Type::Id(*id))?),
            );
        }
        for (name, id) in &events.live {
            entries.insert(
                events.type_name(name),
                Entry::Live(Validator::new(resolve, Type::Id(*id))?),
            );
        }
        for logged in &events.logs {
            entries.insert(
                logged.type_name.clone(),
                Entry::Fact(Validator::new(resolve, Type::Id(logged.fact))?),
            );
        }
        for request in &events.requests {
            let (payload, reply) = validators(resolve, request)?;
            entries.insert(
                events.type_name(request.name),
                Entry::Request { payload, reply },
            );
        }
        for query in &events.queries {
            let (args, reply) = validators(resolve, query)?;
            entries.insert(events.type_name(query.name), Entry::Query { args, reply });
        }
        let folds = events
            .folds
            .iter()
            .map(|(name, _)| events.type_name(name))
            .collect();
        let reacts = events
            .reacts
            .iter()
            .map(|heard| heard.type_name.clone())
            .collect();
        let requests = events
            .requests
            .iter()
            .map(|request| events.type_name(request.name))
            .collect();
        let logs = events
            .logs
            .iter()
            .map(|logged| (logged.type_name.clone(), logged.version.clone()))
            .collect();
        let settings = events
            .settings
            .map(|id| Validator::settings(resolve, Type::Id(id)))
            .transpose()?;
        let record_docs = events
            .facts
            .iter()
            .chain(&events.live)
            .filter_map(|(name, id)| {
                let doc = resolve.types[*id].docs.contents.as_deref()?.trim();
                Some((events.type_name(name), doc.to_owned()))
            });
        let docs = events
            .requests
            .iter()
            .chain(&events.queries)
            .filter_map(|call| {
                let doc = call.docs?.trim();
                Some((events.type_name(call.name), doc.to_owned()))
            })
            .chain(record_docs)
            .collect();
        let description = resolve.packages[package]
            .docs
            .contents
            .as_deref()
            .map(|doc| doc.trim().to_owned());
        Ok(Catalog {
            version,
            entries,
            folds,
            reacts,
            requests,
            logs,
            settings,
            docs,
            description,
        })
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn doc(&self, type_name: &str) -> Option<&str> {
        self.docs.get(type_name).map(String::as_str)
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn get(&self, type_name: &str) -> Option<&Entry> {
        self.entries.get(type_name)
    }

    pub fn folds(&self) -> &[String] {
        &self.folds
    }

    pub fn reacts(&self) -> &[String] {
        &self.reacts
    }

    pub fn requests(&self) -> &[String] {
        &self.requests
    }

    pub fn logs(&self) -> &[(String, String)] {
        &self.logs
    }

    pub fn settings(&self) -> Option<&Validator> {
        self.settings.as_ref()
    }

    pub fn entries(&self) -> &BTreeMap<String, Entry> {
        &self.entries
    }
}

fn validators(resolve: &Resolve, call: &Call) -> anyhow::Result<(Validator, Validator)> {
    let params = call
        .params
        .iter()
        .map(|param| (param.name.as_str(), param.ty));
    Ok((
        Validator::record(resolve, params)?,
        Validator::new(resolve, call.reply)?,
    ))
}
