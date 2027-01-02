use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use anyhow::{Context, bail};
use mozaic_catalog::{Offered, Source};
use mozaic_host::{Cache, Installed, Misfit, Role};
use mozaic_window::DescribedSettings;
use mozaic_witgen::uses::{self, OutOfRange};
use mozaic_witgen::{
    Catalog, Entry, Used, Validator, WitPackage, WitSource, package_line, wit_sources,
};
use semver::Version;
use serde_json::{Value, json};

use crate::Paths;
use crate::kit::{BOOL_SETTING, Kit, QUERY, REQUEST, SETTING, UI_WIT};
use crate::paths::folder_of;
use crate::settings::{Manifest, layered_settings};

pub const BUILDING: &str = ".building";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whose {
    Downloaded,
    Shipped,
    Yours,
}

#[derive(Clone)]
pub struct Extension {
    pub root: PathBuf,
    pub whose: Whose,
    pub replaces_shipped: bool,
    pub contributions: Vec<(String, String)>,
    pub manifest: Manifest,
    pub package: String,
    pub catalog: Arc<Catalog>,
    pub folds: Option<Installed>,
    pub reactor: Option<Installed>,
    pub uses: Vec<Used>,
    pub wit: WitSource,
    resolved: BTreeMap<String, BTreeSet<Version>>,
    declared: Vec<(String, String)>,
}

pub type Fingerprint = Vec<(PathBuf, u64, Option<SystemTime>)>;

pub struct Loaded<'a> {
    pub extensions: Vec<Extension>,
    pub problems: Vec<String>,
    unplaced: Vec<String>,
    shadowed: Vec<Extension>,
    not_loaded: Vec<NotLoaded>,
    from_before: HashSet<String>,
    loader: Loader<'a>,
}

struct NotLoaded {
    root: PathBuf,
    whose: Whose,
    package: Option<String>,
    reason: String,
    turned_off: bool,
    had_loaded: bool,
}

struct Loader<'a> {
    cache: &'a Cache,
    kit: Kit,
    release: Option<&'a str>,
    shared: Vec<WitSource>,
    folders: Vec<WitSource>,
}

const MOZAIC_COMMANDS: [&str; 7] = ["build", "ext", "test", "stop", "health", "open", "mcp"];
const SCRATCH: &str = "scratch";
const CARGO: &str = "Cargo.toml";
const MANIFEST: &str = "mozaic.toml";

fn contributions(
    package: &str,
    manifest: &Manifest,
    kit: &Kit,
) -> anyhow::Result<Vec<(String, String)>> {
    let mut checked = Vec::new();
    for (kind, tables) in &manifest.tables {
        let shape = kit.table(kind).with_context(|| {
            format!(
                "{package}'s mozaic.toml has `[[{kind}]]`, which isn't a table in Mozaic's `ui.wit`"
            )
        })?;
        for (index, table) in tables.iter().enumerate() {
            let read = shape
                .read_toml(&serde_json::to_value(table)?)
                .map_err(|invalid| {
                    anyhow::anyhow!("{package}'s [[{kind}]] #{}: {invalid}", index + 1)
                })?;
            checked.push((kind.clone(), read.to_string()));
        }
    }
    Ok(checked)
}

impl Extension {
    pub fn version(&self) -> &str {
        self.catalog.version()
    }

    pub fn yours(&self) -> bool {
        self.whose != Whose::Shipped
    }

    pub fn same_as(&self, other: &Extension) -> bool {
        self.package == other.package
            && self.root == other.root
            && self.version() == other.version()
            && self.manifest == other.manifest
            && self.folds == other.folds
            && self.reactor == other.reactor
            && self.catalog.logs() == other.catalog.logs()
            && self.catalog.reacts() == other.catalog.reacts()
    }

    pub fn listed(&self) -> mozaic_catalog::Extension {
        let source = if !self.yours() {
            Source::Shipped
        } else if std::fs::symlink_metadata(&self.root).is_ok_and(|meta| meta.is_symlink()) {
            Source::Linked
        } else {
            Source::Yours
        };
        mozaic_catalog::Extension {
            icon: self.manifest.icon.clone(),
            color: self.manifest.color.clone(),
            pkg: self.package.clone(),
            version: self.version().to_owned(),
            description: self.catalog.description().map(str::to_owned),
            source,
            replaces_shipped: self.replaces_shipped,
            folder: self.root.display().to_string(),
            reactor: self.reactor.is_some(),
            facts: self.offered(|entry| matches!(entry, Entry::Fact(_))),
            requests: self.offered(|entry| matches!(entry, Entry::Request { .. })),
            queries: self.offered(|entry| matches!(entry, Entry::Query { .. })),
            hears: self.catalog.reacts().to_vec(),
            settings: self.catalog.settings().is_some(),
            apps: self
                .manifest
                .sections
                .iter()
                .map(|section| section.title.clone())
                .collect(),
            scratches: self
                .contributions
                .iter()
                .filter(|(kind, _)| kind == SCRATCH)
                .filter_map(|(_, table)| serde_json::from_str(table).ok())
                .collect(),
            tools: self
                .manifest
                .tools
                .iter()
                .map(|tool| tool.function.clone())
                .collect(),
            uses: self
                .uses
                .iter()
                .map(|used| mozaic_catalog::Used {
                    pkg: used.package.clone(),
                    optional: used.optional,
                    installed: used.installed,
                })
                .collect(),
        }
    }

    fn offered(&self, wanted: fn(&Entry) -> bool) -> Vec<Offered> {
        let own = format!("{}/", self.package);
        self.catalog
            .entries()
            .iter()
            .filter(|(_, entry)| wanted(entry))
            .filter_map(|(type_name, _)| {
                Some(Offered {
                    name: type_name.strip_prefix(&own)?.to_owned(),
                    doc: self.catalog.doc(type_name).map(str::to_owned),
                })
            })
            .collect()
    }

    pub fn check(&self, role: Role, type_name: &str, payload: &Value) -> Result<(), String> {
        check(&self.catalog, &self.package, role, type_name, payload)
    }

    pub fn settings(&self, yours: &toml::Table) -> Result<Option<String>, String> {
        let Some(shape) = self.catalog.settings() else {
            return if yours.is_empty() {
                Ok(None)
            } else {
                Err("it has no settings".to_owned())
            };
        };
        let layered = layered_settings(&self.manifest.settings, yours);
        let toml = serde_json::to_value(layered).map_err(|error| error.to_string())?;
        let settings = shape
            .read_toml(&toml)
            .map_err(|invalid| invalid.to_string())?;
        Ok(Some(settings.to_string()))
    }

    pub fn described(&self) -> Option<DescribedSettings> {
        let shape = self.catalog.settings()?;
        let defaults = self.settings(&toml::Table::new()).ok().flatten()?;
        Some(DescribedSettings {
            pkg: self.package.clone(),
            shape: shape.describe().to_string(),
            defaults,
        })
    }

    pub fn preset(
        &self,
        id: &str,
        name: &str,
        description: Option<&str>,
        settings: &toml::Table,
        yours: bool,
    ) -> Result<String, String> {
        let shape = self
            .catalog
            .settings()
            .ok_or_else(|| "it has no settings".to_owned())?;
        let toml = serde_json::to_value(settings).map_err(|error| error.to_string())?;
        let values = shape
            .read_toml_values(&toml)
            .map_err(|invalid| invalid.to_string())?;
        let settings: Vec<Value> = values
            .into_iter()
            .map(|(key, value)| serde_json::json!({"key": key, "value": value.to_string()}))
            .collect();
        Ok(serde_json::json!({
            "id": id,
            "name": name,
            "description": description,
            "yours": yours,
            "settings": settings,
        })
        .to_string())
    }

    pub fn setting(&self, key: &[String], value: &Value) -> Result<(Vec<String>, Value), String> {
        let shape = self
            .catalog
            .settings()
            .ok_or_else(|| "it has no settings".to_owned())?;
        shape
            .write_toml(key, value)
            .map_err(|invalid| invalid.to_string())
    }
}

fn offers_request(catalog: &Catalog, package: &str, name: &str) -> bool {
    matches!(
        catalog.get(&format!("{package}/{name}")),
        Some(Entry::Request { .. })
    )
}

fn names_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    settings: &toml::Table,
    kind: &str,
    table: &Value,
) -> Option<String> {
    kit.named(kind).iter().find_map(|(path, name)| {
        named_at(table, path).into_iter().find_map(|value| {
            let (exists, what) = match name.as_str() {
                REQUEST => (
                    offers_request(catalog, package, value),
                    format!("a request in {package}'s WIT"),
                ),
                QUERY => (
                    matches!(
                        catalog.get(&format!("{package}/{value}")),
                        Some(Entry::Query { .. })
                    ),
                    format!("a query in {package}'s WIT"),
                ),
                SETTING => (settings.contains_key(value), "in its [settings]".to_owned()),
                BOOL_SETTING => (
                    settings.get(value).is_some_and(toml::Value::is_bool),
                    "a bool in its [settings]".to_owned(),
                ),
                _ => (true, String::new()),
            };
            (!exists).then(|| format!("`{value}` isn't {what}"))
        })
    })
}

fn not_tools_problem(catalog: &Catalog, package: &str, manifest: &Manifest) -> Option<String> {
    manifest.not_tools.iter().find_map(|function| {
        if !crate::tools::offers(catalog, package, function) {
            return Some(format!(
                "`{function}` isn't a query or request in {package}'s WIT"
            ));
        }
        manifest
            .tools
            .iter()
            .any(|tool| tool.function == *function)
            .then(|| format!("`{function}` is a [[tool]] too"))
    })
}

fn named_by_tables(package: &str, manifest: &Manifest, kit: &Kit) -> anyhow::Result<Vec<String>> {
    let mut named: Vec<String> = manifest
        .sections
        .iter()
        .flat_map(|section| {
            [
                Some(section.query.clone()),
                section.badge.clone(),
                section.status.clone(),
            ]
        })
        .flatten()
        .collect();
    for (kind, table) in contributions(package, manifest, kit)? {
        let table: Value = serde_json::from_str(&table)?;
        for (path, name) in kit.named(&kind) {
            if name == REQUEST || name == QUERY {
                named.extend(named_at(&table, path).into_iter().map(str::to_owned));
            }
        }
    }
    Ok(named)
}

fn unoffered_in(
    package: &str,
    manifest: &Manifest,
    catalog: &Catalog,
    kit: &Kit,
) -> anyhow::Result<Vec<String>> {
    let named = named_by_tables(package, manifest, kit)?;
    let own = format!("{package}/");
    let reached = |function: &str| {
        manifest.tools.iter().any(|tool| tool.function == function)
            || manifest.not_tools.iter().any(|name| name == function)
            || named.iter().any(|name| name == function)
    };
    Ok(catalog
        .entries()
        .iter()
        .filter(|(_, entry)| matches!(entry, Entry::Query { .. } | Entry::Request { .. }))
        .filter_map(|(type_name, _)| type_name.strip_prefix(&own))
        .filter(|function| !reached(function))
        .map(str::to_owned)
        .collect())
}

pub fn unoffered(root: &Path, wit: &WitPackage, shared: &Path) -> anyhow::Result<Vec<String>> {
    let manifest = Manifest::load(&root.join(MANIFEST))?;
    let catalog = Catalog::new(&wit.resolve, wit.package)?;
    unoffered_in(&package_of(wit), &manifest, &catalog, &Kit::read(shared)?)
}

fn package_of(wit: &WitPackage) -> String {
    let name = &wit.resolve.packages[wit.package].name;
    format!("{}:{}", name.namespace, name.name)
}

fn named_at<'v>(value: &'v Value, path: &[String]) -> Vec<&'v str> {
    match (value, path.split_first()) {
        (Value::Array(items), _) => items.iter().flat_map(|item| named_at(item, path)).collect(),
        (Value::String(text), None) => vec![text.as_str()],
        (Value::Object(fields), Some((field, rest))) => fields
            .get(field)
            .map_or_else(Vec::new, |inner| named_at(inner, rest)),
        _ => Vec::new(),
    }
}

fn command_problem(command: &toml::Table) -> Option<String> {
    let named = |key: &str| command.get(key).and_then(toml::Value::as_str);
    let inline = command.get("inline").and_then(toml::Value::as_bool) == Some(true);
    match (named("request"), named("choices")) {
        (None, None) => Some("it needs a `request` to send or `choices` to list".to_owned()),
        (_, None) if inline => Some("only `choices` can be listed inline".to_owned()),
        _ => None,
    }
}

fn rail_action_problem(action: &toml::Table) -> Option<String> {
    let named = |key: &str| action.get(key).and_then(toml::Value::as_str);
    match (named("toggles"), named("request")) {
        (None, None) => {
            Some("it needs a bool setting it `toggles` or a `request` to send".to_owned())
        }
        (Some(_), Some(_)) => {
            Some("it `toggles` a setting or sends a `request`, not both".to_owned())
        }
        _ => None,
    }
}

fn request_answers(
    catalog: &Catalog,
    package: &str,
    request: &str,
    reply: &Validator,
    takes: Option<&Validator>,
) -> bool {
    let Some(Entry::Request {
        payload,
        reply: answered,
    }) = catalog.get(&format!("{package}/{request}"))
    else {
        return false;
    };
    let replies = answered.same_encoding(reply);
    let asked = match takes {
        Some(args) => payload.same_encoding(args),
        None => payload.validate(&serde_json::json!({})).is_ok(),
    };
    replies && asked
}

fn setting_choices_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    settings: &toml::Table,
    choices: &toml::Table,
) -> Option<String> {
    let named = |key: &str| choices.get(key).and_then(toml::Value::as_str);
    let (setting, request) = (named("setting")?, named("request")?);
    if !settings
        .get(setting)
        .is_some_and(|value| value.is_array() || value.is_str())
    {
        return Some(format!(
            "`{setting}` isn't a list or text in its [settings]"
        ));
    }
    (!request_answers(catalog, package, request, &kit.choices, None)).then(|| {
        format!("`{request}` isn't a request in {package}'s WIT taking nothing and answering `list<choice-option>`")
    })
}

fn setting_editor_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    editor: &toml::Table,
) -> Option<String> {
    let request = editor.get("request").and_then(toml::Value::as_str)?;
    let rails = editor.get("rails").and_then(toml::Value::as_bool) == Some(true);
    let takes = rails.then_some(&kit.rail_args);
    (!request_answers(catalog, package, request, &kit.drawn, takes)).then(|| {
        let given = if rails { "`rails`" } else { "nothing" };
        format!("`{request}` isn't a request in {package}'s WIT taking {given} and answering `list<block>`")
    })
}

fn asks_nothing(catalog: &Catalog, query: &str, shape: &Validator) -> bool {
    match catalog.get(query) {
        Some(Entry::Query { args, reply }) => {
            reply.same_encoding(shape) && args.validate(&serde_json::json!({})).is_ok()
        }
        _ => false,
    }
}

fn panel_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    panel: &toml::Table,
) -> Option<String> {
    let named = |key: &str| panel.get(key).and_then(toml::Value::as_str);
    let query = named("query")?;
    let body = format!("{package}/{query}");
    if panel.get("follows-here").and_then(toml::Value::as_bool) == Some(true) {
        if !(asks_where_you_are(kit, catalog, &body) && draws_a_section(kit, catalog, &body)) {
            return Some(format!(
                "`{query}` isn't a query in {package}'s WIT taking `here` and answering `list<block>`"
            ));
        }
    } else if !asks_nothing(catalog, &body, &kit.content) {
        return Some(format!(
            "`{query}` isn't a query in {package}'s WIT taking nothing and answering `list<block>`"
        ));
    }
    if let Some(name) = named("name")
        && !asks_nothing(catalog, &format!("{package}/{name}"), &kit.text)
    {
        return Some(format!(
            "`{name}` isn't a query in {package}'s WIT taking nothing and answering `string`"
        ));
    }
    for field in ["key", "folder"] {
        if let Some(query) = named(field)
            && !asks_nothing(catalog, &format!("{package}/{query}"), &kit.key)
        {
            return Some(format!(
                "`{query}` isn't a query in {package}'s WIT taking nothing and answering `option<string>`"
            ));
        }
    }
    if let Some(busy) = named("busy")
        && !asks_nothing(catalog, &format!("{package}/{busy}"), &kit.flag)
    {
        return Some(format!(
            "`{busy}` isn't a query in {package}'s WIT taking nothing and answering `bool`"
        ));
    }
    if let Some(close) = named("close") {
        let takes = matches!(
            catalog.get(&format!("{package}/{close}")),
            Some(Entry::Request { payload, .. }) if payload.validate(&serde_json::json!({})).is_ok()
        );
        if !takes {
            return Some(format!(
                "`{close}` isn't a request in {package}'s WIT taking nothing"
            ));
        }
    }
    let field = panel
        .get("ask")
        .and_then(toml::Value::as_table)
        .and_then(|ask| ask.get("field"))
        .and_then(toml::Value::as_str);
    let mut payload = field.map_or_else(
        || serde_json::json!({}),
        |field| serde_json::json!({ field: "" }),
    );
    let here = panel.get("here").and_then(toml::Value::as_bool) == Some(true);
    if here {
        payload["here"] = Value::Null;
    }
    match (named("open"), field) {
        (None, Some(_)) => Some("it asks for something but has no `open` to send it to".to_owned()),
        (Some(open), _) => {
            let takes = match catalog.get(&format!("{package}/{open}")) {
                Some(Entry::Request { payload: takes, .. }) => takes.validate(&payload).is_ok(),
                _ => false,
            };
            let given = match (field, here) {
                (Some(field), true) => format!("`{field}` and `here`"),
                (Some(field), false) => format!("`{field}`"),
                (None, true) => "`here`".to_owned(),
                (None, false) => "nothing".to_owned(),
            };
            (!takes).then(|| format!("`{open}` isn't a request in {package}'s WIT taking {given}"))
        }
        (None, None) => None,
    }
}

fn viewer_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    viewer: &toml::Table,
) -> Option<String> {
    let types = viewer.get("types").and_then(toml::Value::as_array);
    if types.is_none_or(|types| {
        types.is_empty()
            || types.iter().any(|kind| {
                kind.as_str()
                    .is_none_or(|kind| kind.is_empty() || kind.contains('.'))
            })
    }) {
        return Some(
            "`types` needs file name extensions, without the dot, such as `csv`".to_owned(),
        );
    }
    let request = viewer.get("request").and_then(toml::Value::as_str)?;
    (!request_answers(catalog, package, request, &kit.drawn, Some(&kit.viewer_args))).then(|| {
        format!(
            "`{request}` isn't a request in {package}'s WIT taking `path` and `content` and answering `list<block>`"
        )
    })
}

fn stream_source_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    source: &toml::Table,
) -> Option<String> {
    let query = source.get("query").and_then(toml::Value::as_str)?;
    let items = matches!(
        catalog.get(&format!("{package}/{query}")),
        Some(Entry::Query { args, reply }) if args.same_encoding(&kit.count_args) && reply.same_encoding(&kit.stream_items)
    );
    (!items).then(|| {
        format!("`{query}` isn't a query in {package}'s WIT taking `count` and answering `list<stream-item>`")
    })
}

fn stream_menu_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    menu: &toml::Table,
) -> Option<String> {
    let source = menu
        .get("source")
        .and_then(toml::Value::as_str)
        .unwrap_or_default();
    if !source.contains(':') {
        return Some(format!(
            "`{source}` isn't a package, such as `mozaic:terminal`"
        ));
    }
    let request = menu.get("request").and_then(toml::Value::as_str)?;
    (!request_answers(catalog, package, request, &kit.entries, Some(&kit.id_args))).then(|| {
        format!(
            "`{request}` isn't a request in {package}'s WIT taking `id` and answering `list<entry>`"
        )
    })
}

fn marker_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    marker: &toml::Table,
) -> Option<String> {
    let query = marker.get("query").and_then(toml::Value::as_str)?;
    let marks = matches!(
        catalog.get(&format!("{package}/{query}")),
        Some(Entry::Query { args, reply }) if args.same_encoding(&kit.path_args) && reply.same_encoding(&kit.marks)
    );
    (!marks).then(|| {
        format!(
            "`{query}` isn't a query in {package}'s WIT taking `path` and answering `list<mark>`"
        )
    })
}

fn shell_command_problem(
    catalog: &Catalog,
    package: &str,
    command: &toml::Table,
) -> Option<String> {
    let named = |key: &str| {
        command
            .get(key)
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
    };
    let (name, request) = (named("name"), named("request"));
    let word = !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        });
    if !word {
        return Some(format!(
            "`{name}` isn't lowercase letters, digits, and dashes"
        ));
    }
    if MOZAIC_COMMANDS.contains(&name) {
        return Some(format!("`mozaic {name}` is Mozaic's own"));
    }
    let takes = match catalog.get(&format!("{package}/{request}")) {
        Some(Entry::Request { payload, .. }) => payload
            .validate(&serde_json::json!({ "args": [], "cwd": "/", "colored": false }))
            .is_ok(),
        _ => false,
    };
    (!takes).then(|| {
        format!(
            "`{request}` isn't a request in {package}'s WIT taking `args`, `cwd`, and `colored`"
        )
    })
}

fn takes(catalog: &Catalog, package: &str, request: &str, payload: &Value) -> bool {
    matches!(
        catalog.get(&format!("{package}/{request}")),
        Some(Entry::Request { payload: takes, .. }) if takes.validate(payload).is_ok()
    )
}

fn input_mode_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    settings: &toml::Table,
    mode: &toml::Table,
) -> Option<String> {
    let named = |key: &str| mode.get(key).and_then(toml::Value::as_str);
    let prefix = named("prefix").unwrap_or_default();
    let mut characters = prefix.chars();
    let single = matches!(
        (characters.next(), characters.next()),
        (Some(character), None)
            if !character.is_alphanumeric() && !character.is_whitespace() && character != '|'
    );
    if !single {
        return Some(format!(
            "its prefix `{prefix}` isn't one character other than a letter, a digit, a space, or `|`"
        ));
    }
    let request = named("request").unwrap_or_default();
    let sent = serde_json::json!({ "text": "", "cwd": "", "excerpts": [] });
    if !takes(catalog, package, request, &sent) {
        return Some(format!(
            "`{request}` isn't a request in {package}'s WIT taking `text`, `cwd`, and `excerpts`"
        ));
    }
    if let Some(opened) = named("opened")
        && !takes(catalog, package, opened, &serde_json::json!({ "cwd": "" }))
    {
        return Some(format!(
            "`{opened}` isn't a request in {package}'s WIT taking `cwd`"
        ));
    }
    if let Some(history) = named("history")
        && !asks_nothing(catalog, &format!("{package}/{history}"), &kit.strings)
    {
        return Some(format!(
            "`{history}` isn't a query in {package}'s WIT taking nothing and answering `list<string>`"
        ));
    }
    if let Some(bar) = named("bar")
        && !asks_nothing(catalog, &format!("{package}/{bar}"), &kit.bar_items)
    {
        return Some(format!(
            "`{bar}` isn't a query in {package}'s WIT taking nothing and answering `list<bar-item>`"
        ));
    }
    if let Some(hide) = named("hide")
        && !settings.get(hide).is_some_and(toml::Value::is_array)
    {
        return Some(format!("`{hide}` isn't a list in its [settings]"));
    }
    if let Some(attached) = named("attached")
        && !asks_nothing(catalog, &format!("{package}/{attached}"), &kit.attachments)
    {
        return Some(format!(
            "`{attached}` isn't a query in {package}'s WIT taking nothing and answering `list<field-attachment>`"
        ));
    }
    let selection = serde_json::json!({ "selection": { "panel": "", "text": "" } });
    if let Some(attach) = named("attach")
        && !takes(catalog, package, attach, &selection)
    {
        return Some(format!(
            "`{attach}` isn't a request in {package}'s WIT taking `selection`"
        ));
    }
    let detach = named("detach")?;
    (!takes(catalog, package, detach, &serde_json::json!({ "key": "" })))
        .then(|| format!("`{detach}` isn't a request in {package}'s WIT taking `key`"))
}

fn layout_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    layout: &toml::Table,
) -> Option<String> {
    let named = |key: &str| {
        layout
            .get(key)
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
    };
    let query = named("arrangement");
    if !asks_nothing(catalog, &format!("{package}/{query}"), &kit.arrangement) {
        return Some(format!(
            "`{query}` isn't a query in {package}'s WIT taking nothing and answering an `arrangement`"
        ));
    }
    let requests = [
        (
            "place",
            json!({ "panel": "", "x": 0, "y": 0, "w": 1, "h": 1 }),
            "`panel`, `x`, `y`, `w`, and `h`",
        ),
        ("place-all", json!({ "panels": [] }), "`panels`"),
        (
            "camera",
            json!({ "x": 0, "y": 0, "zoom": 100 }),
            "`x`, `y`, and `zoom`",
        ),
        (
            "tabs",
            json!({ "open": [], "active": null, "tiling": "one" }),
            "`open`, `active`, and `tiling`",
        ),
        ("view", json!({ "view": "canvas" }), "`view`"),
        (
            "collapse-group",
            json!({ "group": "", "collapsed": false }),
            "`group` and `collapsed`",
        ),
        (
            "collapse-panel",
            json!({ "panel": "", "collapsed": false }),
            "`panel` and `collapsed`",
        ),
        ("sections", json!({ "sections": null }), "`sections`"),
    ];
    let wrong = requests.into_iter().find_map(|(key, payload, taking)| {
        let request = named(key);
        (!takes(catalog, package, request, &payload))
            .then(|| format!("`{request}` isn't a request in {package}'s WIT taking {taking}"))
    });
    wrong.or_else(|| docking_problem(kit, catalog, package, layout))
}

fn docking_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    layout: &toml::Table,
) -> Option<String> {
    let named = |key: &str| layout.get(key).and_then(toml::Value::as_str);
    match (named("docked"), named("dock")) {
        (None, None) => None,
        (Some(query), Some(request)) => {
            if !asks_nothing(catalog, &format!("{package}/{query}"), &kit.docked) {
                return Some(format!(
                    "`{query}` isn't a query in {package}'s WIT taking nothing and answering `docked`"
                ));
            }
            (!takes(catalog, package, request, &json!({ "panels": [] })))
                .then(|| format!("`{request}` isn't a request in {package}'s WIT taking `panels`"))
        }
        _ => Some("`docked` and `dock` go together".to_owned()),
    }
}

fn selection_action_problem(
    kit: &Kit,
    catalog: &Catalog,
    package: &str,
    action: &toml::Table,
) -> Option<String> {
    let named = |key: &str| action.get(key).and_then(toml::Value::as_str);
    let request = named("request").unwrap_or_default();
    if !request_answers(
        catalog,
        package,
        request,
        &kit.noted,
        Some(&kit.selected_args),
    ) {
        return Some(format!(
            "`{request}` isn't a request in {package}'s WIT taking `selection` and `text` and answering a string"
        ));
    }
    let target = named("target")?;
    (!request_answers(
        catalog,
        package,
        target,
        &kit.targeted,
        Some(&kit.panel_args),
    ))
    .then(|| {
        format!(
            "`{target}` isn't a request in {package}'s WIT taking `panel` and answering an `item`"
        )
    })
}

fn replies_with(catalog: &Catalog, query: &str, shape: &Validator) -> bool {
    matches!(catalog.get(query), Some(Entry::Query { reply, .. }) if reply.same_encoding(shape))
}

fn draws_a_section(kit: &Kit, catalog: &Catalog, query: &str) -> bool {
    replies_with(catalog, query, &kit.content)
}

fn counts_for_a_badge(kit: &Kit, catalog: &Catalog, query: &str) -> bool {
    replies_with(catalog, query, &kit.count)
}

fn shows_a_status(kit: &Kit, catalog: &Catalog, query: &str) -> bool {
    replies_with(catalog, query, &kit.status)
}

fn asks_where_you_are(kit: &Kit, catalog: &Catalog, query: &str) -> bool {
    matches!(catalog.get(query), Some(Entry::Query { args, .. }) if args.same_encoding(&kit.here_args))
}

pub fn check(
    catalog: &Catalog,
    package: &str,
    role: Role,
    type_name: &str,
    payload: &Value,
) -> Result<(), String> {
    let (validator, what) = match (role, catalog.get(type_name)) {
        (Role::Fact, Some(Entry::Fact(validator))) => (validator, "fact"),
        (Role::Live, Some(Entry::Live(validator))) => (validator, "live update"),
        (Role::Request, Some(Entry::Request { payload, .. })) => (payload, "request"),
        (Role::Reply, Some(Entry::Request { reply, .. })) => (reply, "reply"),
        (Role::Fact, _) => return Err(format!("`{type_name}` isn't a {package} fact")),
        (Role::Live, _) => return Err(format!("`{type_name}` isn't a {package} live update")),
        (Role::Request | Role::Reply, _) => {
            return Err(format!("`{type_name}` isn't a {package} request"));
        }
    };
    validator
        .validate(payload)
        .map_err(|invalid| format!("`{type_name}`'s {what} isn't valid: {invalid}"))
}

pub fn check_folder(paths: &Paths, root: &Path, compiled: &Path) -> Result<(), String> {
    check_for(crate::RELEASE, paths, root, compiled)
}

fn check_for(
    release: Option<&str>,
    paths: &Paths,
    root: &Path,
    compiled: &Path,
) -> Result<(), String> {
    let load = || -> anyhow::Result<Extension> {
        let builtin_roots = roots(&paths.builtins)?;
        let (_, never_run) = split_downloads(&paths.installed(), &builtin_roots);
        let cache = Cache::new(compiled.to_owned(), mozaic_host::engine()?);
        Loader {
            cache: &cache,
            kit: Kit::read(&paths.wit)?,
            release,
            shared: wit_sources(&[&paths.wit])?,
            folders: folders_wit(
                &builtin_roots,
                &paths.your_extensions(),
                &paths.installed(),
                &never_run,
            )?,
        }
        .load_among_folders(root, Whose::Downloaded)
    };
    load().map(drop).map_err(|error| {
        out_of_range(&error).map_or_else(|| format!("{error:#}"), ToString::to_string)
    })
}

pub fn load<'a>(
    builtins: &Path,
    yours: &Path,
    installed: &Path,
    shared: &Path,
    cache: &'a Cache,
) -> anyhow::Result<Loaded<'a>> {
    load_for(crate::RELEASE, builtins, yours, installed, shared, cache)
}

fn load_for<'a>(
    release: Option<&'a str>,
    builtins: &Path,
    yours: &Path,
    installed: &Path,
    shared: &Path,
    cache: &'a Cache,
) -> anyhow::Result<Loaded<'a>> {
    let builtin_roots = roots(builtins)?;
    let your_roots = if yours.is_dir() {
        roots(yours)?
    } else {
        Vec::new()
    };
    let (to_load, never_run) = split_downloads(installed, &builtin_roots);
    let mut loaded = Loaded {
        extensions: Vec::new(),
        problems: Vec::new(),
        unplaced: Vec::new(),
        shadowed: Vec::new(),
        not_loaded: Vec::new(),
        from_before: HashSet::new(),
        loader: Loader {
            cache,
            kit: Kit::read(shared)?,
            release,
            shared: wit_sources(&[shared])?,
            folders: folders_wit(&builtin_roots, yours, installed, &never_run)?,
        },
    };
    for root in &builtin_roots {
        match loaded.loader.load_among_folders(root, Whose::Shipped) {
            Ok(extension) => loaded.add(extension),
            Err(error) if out_of_range(&error).is_some() => {
                loaded.didnt_load(root, Whose::Shipped, &error);
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("loading the extension in {}", root.display()));
            }
        }
    }
    for root in &your_roots {
        if root.join(BUILDING).is_file() {
            continue;
        }
        if !root.join("folds.wasm").is_file() && root.join(CARGO).is_file() {
            loaded.problems.push(format!(
                "your extension in {} isn't built yet: run mozaic build {0}",
                root.display()
            ));
            continue;
        }
        loaded.load(root, Whose::Yours);
    }
    for (root, problem) in &never_run {
        loaded
            .problems
            .push(didnt_load(root, Whose::Downloaded, problem));
    }
    for root in &to_load {
        loaded.load(root, Whose::Downloaded);
    }
    Ok(loaded)
}

fn split_downloads(
    installed: &Path,
    builtin_roots: &[PathBuf],
) -> (Vec<PathBuf>, Vec<(PathBuf, String)>) {
    let shipped: Vec<String> = builtin_roots
        .iter()
        .filter_map(|root| package_in(root))
        .collect();
    let (mut to_load, mut never_run) = (Vec::new(), Vec::new());
    for root in downloads(installed) {
        match download_problem(&root, &shipped) {
            Some(problem) => never_run.push((root, problem)),
            None => to_load.push(root),
        }
    }
    (to_load, never_run)
}

fn folders_wit(
    builtin_roots: &[PathBuf],
    yours: &Path,
    installed: &Path,
    never_run: &[(PathBuf, String)],
) -> anyhow::Result<Vec<WitSource>> {
    let wits: Vec<PathBuf> = builtin_roots
        .iter()
        .map(|root| root.join("wit"))
        .chain(mozaic_witgen::extension_wit_dirs_beside(yours, installed)?)
        .filter(|wit| wit.is_dir() && wit.parent().is_some_and(has_manifest))
        .filter(|wit| !never_run.iter().any(|(root, _)| wit.starts_with(root)))
        .collect();
    wit_sources(&wits.iter().map(PathBuf::as_path).collect::<Vec<_>>())
}

fn downloads(installed: &Path) -> Vec<PathBuf> {
    if !installed.is_dir() {
        return Vec::new();
    }
    roots(installed).unwrap_or_else(|error| {
        eprintln!("mozaicd: {error:#}, so none of your downloads load");
        Vec::new()
    })
}

fn download_problem(root: &Path, shipped: &[String]) -> Option<String> {
    let package = package_in(root)?;
    if !named_for(root, &package) {
        return Some(format!(
            "it holds {package}, but its folder is named for another package"
        ));
    }
    shipped.contains(&package).then(|| {
        format!(
            "Mozaic ships {package} now, so this download is off; mozaic ext remove {package} takes it away"
        )
    })
}

fn named_for(root: &Path, package: &str) -> bool {
    root.file_name()
        .is_some_and(|name| name == folder_of(package).as_str())
}

fn has_manifest(root: &Path) -> bool {
    root.join(MANIFEST).is_file()
}

fn outside(manifest: &Path, release: &str) -> Option<OutOfRange> {
    uses::outside_release(&std::fs::read_to_string(manifest).ok()?, release)
}

fn out_of_range(error: &anyhow::Error) -> Option<&OutOfRange> {
    error.chain().find_map(|cause| cause.downcast_ref())
}

fn why(error: &anyhow::Error) -> String {
    out_of_range(error).map_or_else(|| format!("{error:#}"), OutOfRange::while_running)
}

fn didnt_load(root: &Path, whose: Whose, reason: &str) -> String {
    let whose = match whose {
        Whose::Shipped => "Mozaic's",
        Whose::Downloaded | Whose::Yours => "your",
    };
    format!(
        "{whose} extension in {} didn't load: {reason}",
        root.display()
    )
}

pub(crate) fn package_in(root: &Path) -> Option<String> {
    let file = package_file(&root.join("wit")).ok()?;
    package_line(&std::fs::read_to_string(file).ok()?)
}

fn at_version<'a>(running: &[&'a WitSource], package: &str) -> Option<&'a Version> {
    running
        .iter()
        .find(|source| source.package() == package)
        .and_then(|source| source.version())
}

impl Loader<'_> {
    fn load_among_folders(&self, root: &Path, whose: Whose) -> anyhow::Result<Extension> {
        let beside: Vec<&WitSource> = self.shared.iter().chain(&self.folders).collect();
        self.load(root, &beside, &[], whose)
    }

    fn load_among_running(
        &self,
        root: &Path,
        running: &[&WitSource],
        whose: Whose,
    ) -> anyhow::Result<Extension> {
        let own = package_file(&root.join("wit"))
            .and_then(|file| WitSource::read(&file))
            .ok();
        let (ranged, unranged): (Vec<&WitSource>, Vec<&WitSource>) =
            self.folders.iter().partition(|source| {
                own.as_ref()
                    .is_some_and(|own| own.uses.range(&source.package()).is_some())
            });
        let beside = [running, &unranged].concat();
        self.load(root, &beside, &ranged, whose)
    }

    fn load(
        &self,
        root: &Path,
        beside: &[&WitSource],
        for_others: &[&WitSource],
        whose: Whose,
    ) -> anyhow::Result<Extension> {
        load_one(
            root,
            beside,
            for_others,
            &self.kit,
            self.cache,
            self.release,
            whose,
        )
    }
}

impl Extension {
    fn outranks(&self, other: &Extension) -> bool {
        (self.whose, Reverse(&self.root)) > (other.whose, Reverse(&other.root))
    }

    fn removed(&self) -> bool {
        matches!(self.root.join(MANIFEST).try_exists(), Ok(false))
            || package_in(&self.root).is_some_and(|package| package != self.package)
    }

    fn optional(&self, package: &str) -> bool {
        self.uses
            .iter()
            .any(|used| used.optional && used.package == package)
    }

    fn does_without(&self, package: &str) -> bool {
        self.uses
            .iter()
            .any(|used| !used.installed && used.package == package)
    }

    fn outside(&self, running: &[&WitSource]) -> Option<OutOfRange> {
        let ranges = &self.wit.uses;
        ranges
            .packages()
            .filter(|package| !self.optional(package))
            .find_map(|package| ranges.outside(package, at_version(running, package)))
    }

    fn resolved_otherwise(&self, running: &[&WitSource]) -> bool {
        let ranges = &self.wit.uses;
        ranges.packages().any(|package| {
            let resolved = self.resolved.get(package);
            let runs = at_version(running, package);
            match runs.filter(|_| ranges.outside(package, runs).is_none()) {
                Some(version) => {
                    self.does_without(package)
                        || resolved.is_some_and(|all| all.iter().any(|each| each != version))
                }
                None => resolved.is_some(),
            }
        })
    }

    fn may_fit_what_runs(&self, running: &[&WitSource]) -> bool {
        running
            .iter()
            .filter(|source| self.wit.uses.range(&source.package()).is_none())
            .any(|source| {
                let package = source.package();
                let newer =
                    |all: &BTreeSet<Version>| all.iter().any(|each| Some(each) > source.version());
                self.does_without(&package) || self.resolved.get(&package).is_some_and(newer)
            })
    }

    fn unheard(&self, running: &[&WitSource]) -> Vec<String> {
        let ranges = &self.wit.uses;
        ranges
            .packages()
            .filter(|package| self.does_without(package))
            .filter_map(|package| ranges.outside(package, at_version(running, package)))
            .filter_map(|out| out.unheard_by(&self.package))
            .collect()
    }
}

impl Loaded<'_> {
    pub fn settle(&mut self, before: &[Extension]) {
        self.put_back_removed(before);
        self.keep_running(before);
        loop {
            self.try_again(before);
            let turned_off = self.turn_off(before);
            let gave_way = self.match_versions(before);
            if !(turned_off || gave_way) {
                break;
            }
        }
        self.say_what_didnt_load(before);
        self.say_what_was_removed();
        self.note_what_replaces_shipped();
        self.leave_out_items_without_a_place();
    }

    pub fn lines(&self) -> Vec<String> {
        [self.problems.as_slice(), &self.unplaced].concat()
    }

    pub fn unheard(&self) -> Vec<String> {
        let running = self.running(&[]);
        self.extensions
            .iter()
            .flat_map(|extension| extension.unheard(&running))
            .collect()
    }

    pub fn put_back(&mut self, old: &Extension) {
        for extension in &mut self.extensions {
            if extension.package == old.package {
                *extension = old.clone();
            }
        }
        self.leave_out_items_without_a_place();
    }

    fn holds(&self, package: &str) -> bool {
        self.position(package).is_some()
    }

    fn position(&self, package: &str) -> Option<usize> {
        self.extensions
            .iter()
            .position(|extension| extension.package == package)
    }

    fn running<'s>(&'s self, before: &'s [Extension]) -> Vec<&'s WitSource> {
        let kept = before.iter().filter(|old| !self.holds(&old.package));
        self.loader
            .shared
            .iter()
            .chain(self.extensions.iter().chain(kept).map(|each| &each.wit))
            .collect()
    }

    fn try_again(&mut self, before: &[Extension]) {
        while let Some((at, extension)) = self.loads_now(before) {
            self.not_loaded.remove(at);
            self.add(extension);
        }
    }

    fn loads_now(&mut self, before: &[Extension]) -> Option<(usize, Extension)> {
        for at in 0..self.not_loaded.len() {
            let off = &self.not_loaded[at];
            if off.had_loaded {
                continue;
            }
            let running = self.running(before);
            match self
                .loader
                .load_among_running(&off.root, &running, off.whose)
            {
                Ok(extension) => return Some((at, extension)),
                Err(error) => {
                    let off = &mut self.not_loaded[at];
                    off.turned_off |= out_of_range(&error).is_some();
                    off.reason = why(&error);
                }
            }
        }
        None
    }

    fn turn_off(&mut self, before: &[Extension]) -> bool {
        let mut any = false;
        while let Some((package, out)) = self.next_outside(before) {
            self.give_way(&package, out.while_running(), before);
            any = true;
        }
        any
    }

    fn next_outside(&self, before: &[Extension]) -> Option<(String, OutOfRange)> {
        let running = self.running(before);
        let outside: Vec<(&str, OutOfRange)> = self
            .checked()
            .filter_map(|extension| {
                Some((extension.package.as_str(), extension.outside(&running)?))
            })
            .collect();
        let stays = |provider: &str| !outside.iter().any(|(package, _)| *package == provider);
        let (package, out) = outside
            .iter()
            .find(|(_, out)| stays(&out.package))
            .or(outside.first())?;
        Some(((*package).to_owned(), out.clone()))
    }

    fn match_versions(&mut self, before: &[Extension]) -> bool {
        let running = self.running(before);
        let again: Vec<String> = self
            .checked()
            .filter(|extension| {
                extension.resolved_otherwise(&running) || extension.may_fit_what_runs(&running)
            })
            .map(|extension| extension.package.clone())
            .collect();
        let mut gave_way = false;
        for package in again {
            let Some(at) = self.position(&package) else {
                continue;
            };
            let old = &self.extensions[at];
            let running = self.running(before);
            match self
                .loader
                .load_among_running(&old.root, &running, old.whose)
            {
                Ok(extension) => self.extensions[at] = extension,
                Err(error) => {
                    self.give_way(&package, why(&error), before);
                    gave_way = true;
                }
            }
        }
        gave_way
    }

    fn checked(&self) -> impl Iterator<Item = &Extension> {
        self.extensions
            .iter()
            .filter(|extension| extension.yours() && !self.from_before.contains(&extension.package))
    }

    fn give_way(&mut self, package: &str, reason: String, before: &[Extension]) {
        let Some(at) = self.position(package) else {
            return;
        };
        let off = self.extensions.remove(at);
        if let Some(instead) = self.instead_of(Some(package), &off.root, before) {
            self.extensions.insert(at, instead);
        }
        self.not_loaded.push(NotLoaded {
            root: off.root,
            whose: off.whose,
            package: Some(off.package),
            reason,
            turned_off: true,
            had_loaded: true,
        });
    }

    fn instead_of(
        &mut self,
        package: Option<&str>,
        root: &Path,
        before: &[Extension],
    ) -> Option<Extension> {
        let same = |other: &Extension| Some(other.package.as_str()) == package;
        if let Some(at) = self.shadowed.iter().position(same) {
            return Some(self.shadowed.remove(at));
        }
        let old = before
            .iter()
            .find(|old| same(old))
            .or_else(|| before.iter().find(|old| old.root == root))
            .filter(|old| !self.holds(&old.package))?;
        self.from_before.insert(old.package.clone());
        Some(old.clone())
    }

    fn say_what_didnt_load(&mut self, before: &[Extension]) {
        for off in std::mem::take(&mut self.not_loaded) {
            let package = off.package.as_deref();
            if !package.is_some_and(|package| self.holds(package)) {
                let instead = self.instead_of(package, &off.root, before);
                self.extensions.extend(instead);
            }
            if self.runs_under_yours(&off) {
                continue;
            }
            let instead = if off.turned_off {
                self.what_runs_instead(&off)
            } else {
                ""
            };
            let reason = format!("{}{instead}", off.reason);
            self.problems
                .push(didnt_load(&off.root, off.whose, &reason));
        }
    }

    fn runs_under_yours(&self, off: &NotLoaded) -> bool {
        off.whose == Whose::Downloaded
            && self.extensions.iter().any(|runs| {
                runs.whose == Whose::Yours && named_for(&off.root, &runs.package) && !runs.removed()
            })
    }

    fn say_what_was_removed(&mut self) {
        let removed = self
            .extensions
            .iter()
            .filter(|runs| self.from_before.contains(&runs.package) && runs.removed())
            .map(|runs| {
                format!(
                    "{} was removed; it keeps running until Mozaic restarts",
                    runs.package
                )
            });
        self.problems.extend(removed);
    }

    fn note_what_replaces_shipped(&mut self) {
        for extension in &mut self.extensions {
            extension.replaces_shipped = self
                .shadowed
                .iter()
                .any(|under| under.whose == Whose::Shipped && under.package == extension.package);
        }
    }

    fn what_runs_instead(&self, off: &NotLoaded) -> &'static str {
        let runs = self
            .extensions
            .iter()
            .find(|runs| off.package.as_ref() == Some(&runs.package) || runs.root == off.root);
        match runs {
            Some(runs) if off.whose == Whose::Yours && runs.whose == Whose::Shipped => {
                "; the one that came with Mozaic runs instead"
            }
            Some(runs) if off.whose == Whose::Yours && runs.whose == Whose::Downloaded => {
                "; the download under it runs instead"
            }
            Some(runs) if self.from_before.contains(&runs.package) => {
                "; it keeps running as it was until Mozaic restarts"
            }
            _ => "",
        }
    }

    fn load(&mut self, root: &Path, whose: Whose) {
        match self.loader.load_among_folders(root, whose) {
            Ok(extension) => self.add(extension),
            Err(error) => self.didnt_load(root, whose, &error),
        }
    }

    fn didnt_load(&mut self, root: &Path, whose: Whose, error: &anyhow::Error) {
        self.not_loaded.push(NotLoaded {
            root: root.to_owned(),
            whose,
            package: package_in(root),
            reason: why(error),
            turned_off: out_of_range(error).is_some(),
            had_loaded: false,
        });
    }

    fn leave_out_items_without_a_place(&mut self) {
        let places: Vec<String> = self
            .extensions
            .iter()
            .flat_map(|extension| {
                extension
                    .declared
                    .iter()
                    .filter(|(kind, _)| *kind == "place")
                    .filter_map(|(_, table)| {
                        let place: Value = serde_json::from_str(table).ok()?;
                        Some(format!("{}/{}", extension.package, place["id"].as_str()?))
                    })
            })
            .collect();
        self.unplaced.clear();
        for extension in &mut self.extensions {
            let package = extension.package.clone();
            let unplaced = &mut self.unplaced;
            extension.contributions.clone_from(&extension.declared);
            extension.contributions.retain(|(kind, table)| {
                if *kind != "item" {
                    return true;
                }
                let place = serde_json::from_str::<Value>(table)
                    .ok()
                    .and_then(|item| item["place"].as_str().map(str::to_owned))
                    .unwrap_or_default();
                let known = places.contains(&place);
                if !known {
                    unplaced.push(format!(
                        "{package}'s item is for `{place}`, which no loaded extension offers"
                    ));
                }
                known
            });
        }
    }

    fn put_back_removed(&mut self, before: &[Extension]) {
        for old in before {
            if !self.holds(&old.package) && old.removed() {
                self.keep(old);
            }
        }
    }

    fn keep_running(&mut self, before: &[Extension]) {
        for old in before {
            let stopped_on_a_range = self
                .not_loaded
                .iter()
                .any(|off| off.turned_off && off.root == old.root);
            let loaded = self
                .extensions
                .iter()
                .chain(&self.shadowed)
                .any(|new| new.root == old.root);
            let outranked = self
                .position(&old.package)
                .is_some_and(|at| !old.outranks(&self.extensions[at]));
            if !(stopped_on_a_range || loaded || outranked || old.removed()) {
                self.keep(old);
            }
        }
    }

    fn keep(&mut self, old: &Extension) {
        self.add(old.clone());
        self.from_before.insert(old.package.clone());
    }

    fn add(&mut self, extension: Extension) {
        let Some(at) = self.position(&extension.package) else {
            self.extensions.push(extension);
            return;
        };
        let there = &self.extensions[at];
        let from_before = self.from_before.contains(&there.package);
        let stands_in = from_before && (there.root == extension.root || there.removed());
        if !(stands_in || extension.outranks(there)) {
            self.goes_under(at, extension);
            return;
        }
        let package = extension.package.clone();
        let gave_way = std::mem::replace(&mut self.extensions[at], extension);
        if !self.from_before.remove(&package) {
            self.goes_under(at, gave_way);
        }
    }

    fn goes_under(&mut self, at: usize, extension: Extension) {
        let runs = &self.extensions[at];
        if runs.whose == extension.whose {
            self.problems.push(format!(
                "{} and {} both hold {}, so only the first loads",
                runs.root.display(),
                extension.root.display(),
                extension.package
            ));
        } else {
            self.shadowed.push(extension);
        }
    }
}

pub fn fingerprint(dirs: &[&Path], shared: &Path) -> Fingerprint {
    let mut files: Fingerprint = dirs
        .iter()
        .flat_map(|dir| roots(dir).unwrap_or_default())
        .collect::<Vec<_>>()
        .iter()
        .flat_map(|root| {
            let wit = std::fs::read_dir(root.join("wit"))
                .into_iter()
                .flatten()
                .filter_map(|entry| Some(entry.ok()?.path()));
            [MANIFEST, "folds.wasm", "reactor.wasm", BUILDING]
                .map(|file| root.join(file))
                .into_iter()
                .chain(wit)
        })
        .chain(std::iter::once(shared.join(UI_WIT)))
        .filter_map(|path| {
            let metadata = std::fs::metadata(&path).ok()?;
            Some((path, metadata.len(), metadata.modified().ok()))
        })
        .collect();
    files.sort();
    files
}

pub(crate) fn roots(dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut roots: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("reading the extensions in {}", dir.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| has_manifest(path))
        .collect();
    roots.sort();
    Ok(roots)
}

fn fitting(part: &str, installed: anyhow::Result<Installed>) -> anyhow::Result<Installed> {
    installed.map_err(|error| {
        if error.is::<Misfit>() {
            error.context(format!("{part} built for a different Mozaic"))
        } else {
            error
        }
    })
}

fn load_one(
    root: &Path,
    beside: &[&WitSource],
    for_others: &[&WitSource],
    kit: &Kit,
    cache: &Cache,
    release: Option<&str>,
    whose: Whose,
) -> anyhow::Result<Extension> {
    let manifest = root.join(MANIFEST);
    if let Some(out) = release.and_then(|release| outside(&manifest, release)) {
        return Err(out.into());
    }
    let manifest = Manifest::load(&manifest)?;
    let source = WitSource::read(&package_file(&root.join("wit"))?)?;
    let wit = WitPackage::load_among(&source, beside, for_others)?;
    let package = package_of(&wit);
    let catalog = Catalog::new(&wit.resolve, wit.package)?;
    let folds_path = root.join("folds.wasm");
    let folds = if folds_path.is_file() {
        Some(fitting(
            "its folds were",
            cache.install(&read(&folds_path)?),
        )?)
    } else if catalog.folds().is_empty() {
        None
    } else {
        bail!(
            "{package} folds facts but has no folds.wasm: run mozaic build {}",
            root.display()
        );
    };
    let reactor_path = root.join("reactor.wasm");
    let reactor = if reactor_path.exists() {
        Some(fitting(
            "its reactor was",
            cache.install_reactor(&read(&reactor_path)?),
        )?)
    } else {
        None
    };
    for section in &manifest.sections {
        let query = format!("{package}/{}", section.query);
        if !draws_a_section(kit, &catalog, &query) {
            bail!(
                "{}'s section `{}`: `{query}` isn't a query that replies with Mozaic's section content (`mozaic:ui`)",
                package,
                section.id
            );
        }
        if section.here && !asks_where_you_are(kit, &catalog, &query) {
            bail!(
                "{}'s section `{}`: with `here = true`, `{query}` takes one argument, `here: here` from `mozaic:ui`",
                package,
                section.id
            );
        }
        if let Some(badge) = &section.badge {
            let query = format!("{package}/{badge}");
            if !counts_for_a_badge(kit, &catalog, &query) {
                bail!(
                    "{}'s section `{}`: its badge `{query}` isn't a query that replies with a count (`u32`)",
                    package,
                    section.id
                );
            }
        }
        if let Some(status) = &section.status {
            let query = format!("{package}/{status}");
            if !shows_a_status(kit, &catalog, &query) {
                bail!(
                    "{}'s section `{}`: its status `{query}` isn't a query that replies with an item (`option<item>`)",
                    package,
                    section.id
                );
            }
        }
    }
    if let Some(tool) = manifest
        .tools
        .iter()
        .find(|tool| !crate::tools::offers(&catalog, &package, &tool.function))
    {
        bail!(
            "{}'s tool `{}` isn't a query or request in {package}'s WIT",
            package,
            tool.function
        );
    }
    if let Some(problem) = not_tools_problem(&catalog, &package, &manifest) {
        bail!("{package}'s not-tools: {problem}");
    }
    let contributions = contributions(&package, &manifest, kit)?;
    for (kind, table) in &contributions {
        let table: Value = serde_json::from_str(table)?;
        if let Some(problem) =
            names_problem(kit, &catalog, &package, &manifest.settings, kind, &table)
        {
            bail!("{}'s [[{kind}]]: {problem}", package);
        }
    }
    for command in manifest.tables("command") {
        if let Some(problem) = command_problem(command) {
            bail!(
                "{}'s [[command]] `{}`: {problem}",
                package,
                command
                    .get("id")
                    .and_then(toml::Value::as_str)
                    .unwrap_or_default()
            );
        }
    }
    for action in manifest.tables("rail-action") {
        if let Some(problem) = rail_action_problem(action) {
            bail!(
                "{}'s [[rail-action]] `{}`: {problem}",
                package,
                action
                    .get("id")
                    .and_then(toml::Value::as_str)
                    .unwrap_or_default()
            );
        }
    }
    for panel in manifest.tables("panel") {
        if let Some(problem) = panel_problem(kit, &catalog, &package, panel) {
            bail!(
                "{}'s [[panel]] `{}`: {problem}",
                package,
                panel
                    .get("id")
                    .and_then(toml::Value::as_str)
                    .unwrap_or(&package)
            );
        }
    }
    let settings_problems = manifest
        .tables("setting-choices")
        .iter()
        .map(|choices| {
            (
                "setting-choices",
                setting_choices_problem(kit, &catalog, &package, &manifest.settings, choices),
            )
        })
        .chain(manifest.tables("setting-editor").iter().map(|editor| {
            (
                "setting-editor",
                setting_editor_problem(kit, &catalog, &package, editor),
            )
        }));
    for (kind, problem) in settings_problems {
        if let Some(problem) = problem {
            bail!("{}'s [[{kind}]]: {problem}", package);
        }
    }
    if let Some(problem) = manifest
        .tables("shell-command")
        .iter()
        .find_map(|command| shell_command_problem(&catalog, &package, command))
    {
        bail!("{}'s [[shell-command]]: {problem}", package);
    }
    if let Some(problem) = manifest
        .tables("input-mode")
        .iter()
        .find_map(|mode| input_mode_problem(kit, &catalog, &package, &manifest.settings, mode))
    {
        bail!("{}'s [[input-mode]]: {problem}", package);
    }
    if let Some(problem) = manifest
        .tables("layout")
        .iter()
        .find_map(|layout| layout_problem(kit, &catalog, &package, layout))
    {
        bail!("{}'s [[layout]]: {problem}", package);
    }
    if let Some(problem) = manifest
        .tables("selection-action")
        .iter()
        .find_map(|action| selection_action_problem(kit, &catalog, &package, action))
    {
        bail!("{}'s [[selection-action]]: {problem}", package);
    }
    if let Some(problem) = manifest
        .tables("stream-source")
        .iter()
        .find_map(|source| stream_source_problem(kit, &catalog, &package, source))
    {
        bail!("{}'s [[stream-source]]: {problem}", package);
    }
    if let Some(problem) = manifest
        .tables("stream-menu")
        .iter()
        .find_map(|menu| stream_menu_problem(kit, &catalog, &package, menu))
    {
        bail!("{}'s [[stream-menu]]: {problem}", package);
    }
    if let Some(problem) = manifest
        .tables("viewer")
        .iter()
        .find_map(|viewer| viewer_problem(kit, &catalog, &package, viewer))
    {
        bail!("{}'s [[viewer]]: {problem}", package);
    }
    if let Some(problem) = manifest
        .tables("marker")
        .iter()
        .find_map(|marker| marker_problem(kit, &catalog, &package, marker))
    {
        bail!("{}'s [[marker]]: {problem}", package);
    }
    if catalog.settings().is_none() && !manifest.settings.is_empty() {
        bail!(
            "{}'s mozaic.toml has `[settings]`, but its WIT has no `interface settings`",
            package
        );
    }
    let extension = Extension {
        root: root.to_owned(),
        whose,
        replaces_shipped: false,
        contributions,
        manifest,
        package,
        catalog: Arc::new(catalog),
        folds,
        reactor,
        uses: wit.uses,
        wit: source,
        resolved: wit.resolved,
        declared: Vec::new(),
    };
    if let Err(reason) = extension.settings(&toml::Table::new()) {
        bail!("{}'s mozaic.toml settings: {reason}", extension.package);
    }
    let mut extension = extension;
    for shipped in &extension.manifest.presets {
        let preset = extension
            .preset(
                &shipped.id,
                &shipped.name,
                shipped.description.as_deref(),
                &shipped.settings,
                false,
            )
            .map_err(|reason| {
                anyhow::anyhow!(
                    "{}'s [[preset]] `{}`: {reason}",
                    extension.package,
                    shipped.id
                )
            })?;
        extension.contributions.push(("preset".to_owned(), preset));
    }
    extension.declared.clone_from(&extension.contributions);
    Ok(extension)
}

pub(crate) fn package_file(dir: &Path) -> anyhow::Result<PathBuf> {
    let files: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "wit"))
        .collect();
    match files.as_slice() {
        [file] => Ok(file.clone()),
        _ => bail!(
            "{} should hold the extension's one package, but it has {} .wit files",
            dir.display(),
            files.len()
        ),
    }
}

fn read(path: &Path) -> anyhow::Result<Vec<u8>> {
    std::fs::read(path).with_context(|| format!("reading {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const UI: &str = include_str!("../../../wit/ui.wit");

    fn kit() -> Kit {
        Kit::parse(UI).unwrap()
    }

    fn contributions_of(manifest: &Manifest) -> anyhow::Result<Vec<(String, String)>> {
        contributions("t:test", manifest, &kit())
    }

    const SHAPED: &str = "package t:shaped@0.1.0;
        interface types { record content-ref { hash: string, bytes: u64 } }
        interface facts { record noted { text: string } }
        interface folds { use facts.{noted}; }
        interface requests {
          use mozaic:ui/section@0.1.0.{block, choice-option, entry};
          use mozaic:ui/rail-action@0.1.0.{rails};
          use mozaic:ui/shell-command@0.1.0.{printed};
          use mozaic:ui/selection-action@0.1.0.{selection};
          use mozaic:ui/section@0.1.0.{item};
          use types.{content-ref};
          use mozaic:ui/layout@0.1.0.{docked-panel};
          make: func(name: string) -> result<_, string>;
          dock: func(panels: list<docked-panel>) -> result<_, string>;
          ran: func(args: list<string>, cwd: string, colored: bool) -> result<printed, string>;
          options: func() -> result<list<choice-option>, string>;
          editor: func() -> result<list<block>, string>;
          rail-editor: func(rails: rails) -> result<list<block>, string>;
          open-path: func(path: string) -> result<_, string>;
          table: func(path: string, content: content-ref) -> result<list<block>, string>;
          entry-menu: func(id: string) -> result<list<entry>, string>;
          jot: func(text: string, cwd: string, excerpts: list<string>) -> result<_, string>;
          start: func(cwd: string) -> result<_, string>;
          attach: func(selection: selection) -> result<_, string>;
          detach: func(key: string) -> result<_, string>;
          tell: func(selection: selection, text: string) -> result<string, string>;
          target: func(panel: string) -> result<item, string>;
        }
        interface queries {
          use mozaic:ui/section@0.1.0.{block, here, mark, item};
          use mozaic:ui/streams@0.1.0.{stream-item};
          use mozaic:ui/input-mode@0.1.0.{field-attachment, bar-item};
          use mozaic:ui/layout@0.1.0.{arrangement, docked};
          section: func() -> list<block>;
          browse: func(here: here) -> list<block>;
          names: func() -> list<string>;
          waiting: func() -> u32;
          standing: func() -> option<item>;
          title: func() -> string;
          marks: func(path: string) -> list<mark>;
          items: func(count: u32) -> list<stream-item>;
          bar: func() -> list<bar-item>;
          attached: func() -> list<field-attachment>;
          arranged: func() -> arrangement;
          docks: func() -> docked;
        }";

    fn manifest(text: &str) -> Manifest {
        Manifest::parse(text).unwrap()
    }

    #[test]
    fn a_theme_is_checked_against_its_shape_when_its_extension_loads() {
        let canvas = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions/canvas/mozaic.toml"),
        )
        .unwrap();
        let checked = contributions_of(&manifest(&canvas)).unwrap();
        let ids: Vec<String> = checked
            .iter()
            .filter(|(kind, _)| *kind == "theme")
            .map(|(_, table)| {
                serde_json::from_str::<Value>(table).unwrap()["id"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(ids, ["frappe", "latte", "macchiato", "mocha"]);
        let error = contributions_of(&manifest(
            "[[theme]]\nid = \"half\"\nname = \"Half\"\nappearance = \"dusk\"\n",
        ))
        .unwrap_err();
        assert!(
            error.to_string().starts_with("t:test's [[theme]] #1"),
            "{error}"
        );
    }

    fn written(folder: &Path, name: &str, wit: &str, manifest: &str) {
        written_in(&folder.join(name), name, wit, manifest);
    }

    fn written_in(root: &Path, name: &str, wit: &str, manifest: &str) {
        std::fs::create_dir_all(root.join("wit")).unwrap();
        std::fs::write(root.join("mozaic.toml"), manifest).unwrap();
        std::fs::write(
            root.join("wit").join(format!("{name}.wit")),
            format!("package t:{name}@{wit}"),
        )
        .unwrap();
    }

    struct Settled {
        extensions: Vec<Extension>,
        problems: Vec<String>,
        unheard: Vec<String>,
        shadowed: Vec<(String, Whose)>,
    }

    fn settled_for(release: Option<&str>, dir: &Path, before: &[Extension]) -> Settled {
        let (builtins, yours) = (dir.join("builtins"), dir.join("yours"));
        std::fs::create_dir_all(&builtins).unwrap();
        let cache = Cache::new(dir.join("folds"), mozaic_host::engine().unwrap());
        let wit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wit");
        let mut loaded = load_for(
            release,
            &builtins,
            &yours,
            &dir.join("installed"),
            &wit,
            &cache,
        )
        .unwrap();
        loaded.settle(before);
        Settled {
            problems: loaded.lines(),
            unheard: loaded.unheard(),
            shadowed: loaded
                .shadowed
                .iter()
                .map(|each| (each.package.clone(), each.whose))
                .collect(),
            extensions: loaded.extensions,
        }
    }

    fn loaded_for(release: Option<&str>, dir: &Path) -> Settled {
        settled_for(release, dir, &[])
    }

    fn packages(loaded: &Settled) -> Vec<&str> {
        loaded
            .extensions
            .iter()
            .map(|extension| extension.package.as_str())
            .collect()
    }

    #[test]
    fn one_out_of_range_is_a_problem_and_the_ones_beside_it_still_load() {
        let dir = tempfile::tempdir().unwrap();
        let (builtins, yours) = (dir.path().join("builtins"), dir.path().join("yours"));
        let hears = "0.1.0; interface types { use t:agent/types@0.13.0.{id}; }";
        written(
            &builtins,
            "agent",
            "0.15.0; interface types { type id = string; }",
            "",
        );
        written(
            &yours,
            "other",
            "0.1.0; interface types { type id = string; }",
            "",
        );
        written(
            &yours,
            "queue",
            hears,
            "[uses]\n\"t:agent\" = \">=0.13, <0.15\"\n",
        );
        let loaded = loaded_for(None, dir.path());
        assert_eq!(packages(&loaded), ["t:agent", "t:other"]);
        assert_eq!(
            loaded.problems,
            [format!(
                "your extension in {} didn't load: it works with t:agent >=0.13, <0.15, and 0.15.0 is running",
                yours.join("queue").display()
            )]
        );
        written(
            &yours,
            "queue",
            hears,
            "[uses]\n\"t:agent\" = \">=0.13, <0.16\"\n",
        );
        let loaded = loaded_for(None, dir.path());
        assert_eq!(packages(&loaded), ["t:agent", "t:other", "t:queue"]);
        assert_eq!(loaded.problems, Vec::<String>::new());
    }

    #[test]
    fn one_for_a_newer_mozaic_says_so_before_anything_this_one_cant_read() {
        let dir = tempfile::tempdir().unwrap();
        let yours = dir.path().join("yours");
        let newer = "brand-new = true\n[uses]\nmozaic = \">=0.3\"\n";
        written(&yours, "queue", "0.1.0; interface {", newer);
        let said = |release: Option<&str>| {
            let loaded = loaded_for(release, dir.path());
            assert!(loaded.extensions.is_empty());
            assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
            loaded.problems[0].clone()
        };
        assert_eq!(
            said(Some("0.2.0")),
            format!(
                "your extension in {} didn't load: it works with Mozaic >=0.3, and this is Mozaic 0.2.0",
                yours.join("queue").display()
            )
        );
        for release in [Some("0.3.0-rc.1"), None] {
            let said = said(release);
            assert!(said.contains("unknown field `brand-new`"), "{said}");
        }
    }

    #[test]
    fn a_build_with_no_release_loads_one_that_names_a_mozaic() {
        let dir = tempfile::tempdir().unwrap();
        written(
            &dir.path().join("yours"),
            "queue",
            "0.1.0; interface types { type id = string; }",
            "[uses]\nmozaic = \">=0.3\"\n",
        );
        assert_eq!(packages(&loaded_for(None, dir.path())), ["t:queue"]);
        assert!(packages(&loaded_for(Some("0.2.0"), dir.path())).is_empty());
    }

    const DOWNLOADED: Whose = Whose::Downloaded;
    const SHIPPED: Whose = Whose::Shipped;
    const YOURS: Whose = Whose::Yours;
    const PROVIDES: &str = "interface facts { record turned { at: u64 } } interface requests { send: func() -> result<_, string>; }";
    const PLAIN: &str = "interface types { type id = string; }";
    const KEEPS_RUNNING: &str = "; it keeps running as it was until Mozaic restarts";
    const SHIPPED_RUNS: &str = "; the one that came with Mozaic runs instead";

    struct Folders(tempfile::TempDir);

    impl Folders {
        fn new() -> Self {
            Folders(tempfile::tempdir().unwrap())
        }

        fn holder(&self, whose: Whose) -> PathBuf {
            self.0.path().join(match whose {
                DOWNLOADED => "installed",
                SHIPPED => "builtins",
                YOURS => "yours",
            })
        }

        fn root(&self, whose: Whose, name: &str) -> PathBuf {
            self.holder(whose).join(match whose {
                DOWNLOADED => format!("t-{name}"),
                SHIPPED | YOURS => name.to_owned(),
            })
        }

        fn write(&self, whose: Whose, name: &str, version: &str, wit: &str, uses: &[(&str, &str)]) {
            let uses: String = uses
                .iter()
                .map(|(package, range)| format!("\"{package}\" = \"{range}\"\n"))
                .collect();
            written_in(
                &self.root(whose, name),
                name,
                &format!("{version}; {wit}"),
                &format!("[uses]\n{uses}"),
            );
        }

        fn provide(&self, whose: Whose, version: &str) {
            self.write(whose, "agent", version, PROVIDES, &[]);
        }

        fn queue(&self, range: &str) {
            self.write(YOURS, "queue", "0.1.0", LOGS_AGENT, &[("t:agent", range)]);
        }

        fn broken(&self, name: &str, version: &str) {
            self.break_it(YOURS, name, version);
        }

        fn break_it(&self, whose: Whose, name: &str, version: &str) {
            written_in(
                &self.root(whose, name),
                name,
                &format!("{version}; {PROVIDES}"),
                "brand-new = true\n",
            );
        }

        fn remove(&self, whose: Whose, name: &str) {
            std::fs::remove_dir_all(self.root(whose, name)).unwrap();
        }

        fn start(&self) -> Settled {
            settled_for(None, self.0.path(), &[])
        }

        fn reload(&self, before: &Settled) -> Settled {
            settled_for(None, self.0.path(), &before.extensions)
        }

        fn didnt_load(&self, name: &str, reason: &str) -> String {
            self.said(YOURS, name, reason)
        }

        fn said(&self, whose: Whose, name: &str, reason: &str) -> String {
            format!(
                "your extension in {} didn't load: {reason}",
                self.root(whose, name).display()
            )
        }
    }

    const LOGS_AGENT: &str = "interface logs { use t:agent/facts@0.13.0.{turned}; }";

    impl Settled {
        fn of(&self, package: &str) -> &Extension {
            self.extensions
                .iter()
                .find(|extension| extension.package == package)
                .unwrap_or_else(|| panic!("{package} isn't in {:?}", packages(self)))
        }

        fn stamps(&self, package: &str) -> Vec<&str> {
            let logs = self.of(package).catalog.logs();
            logs.iter().map(|(_, version)| version.as_str()).collect()
        }

        fn no_problems(&self) {
            assert_eq!(self.problems, Vec::<String>::new());
        }
    }

    #[test]
    fn at_a_start_one_out_of_range_takes_the_ones_that_need_it_with_it() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.15.0");
        folders.write(
            YOURS,
            "last",
            "0.1.0",
            "world uses { import t:mid/requests@0.1.0; }",
            &[("t:mid", ">=0.1")],
        );
        folders.write(
            YOURS,
            "mid",
            "0.1.0",
            "interface requests { send: func() -> result<_, string>; } world uses { import t:agent/requests@0.13.0; }",
            &[("t:agent", ">=0.13, <0.15")],
        );
        folders.write(YOURS, "other", "0.1.0", PLAIN, &[]);
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:agent", "t:other"]);
        assert_eq!(
            loaded.problems,
            [
                folders.didnt_load(
                    "mid",
                    "it works with t:agent >=0.13, <0.15, and 0.15.0 is running"
                ),
                folders.didnt_load("last", "it works with t:mid >=0.1, which isn't running"),
            ]
        );
    }

    #[test]
    fn a_provider_that_didnt_load_turns_off_only_the_ones_with_a_range_for_it() {
        let folders = Folders::new();
        folders.broken("agent", "0.13.0");
        folders.write(YOURS, "plain", "0.1.0", LOGS_AGENT, &[]);
        folders.write(YOURS, "other", "0.1.0", PLAIN, &[("t:agent", ">=0.13")]);
        folders.queue(">=0.13");
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:plain"]);
        let off = "it works with t:agent >=0.13, which isn't running";
        for name in ["other", "queue"] {
            let line = folders.didnt_load(name, off);
            assert!(loaded.problems.contains(&line), "{:?}", loaded.problems);
        }
        assert_eq!(loaded.problems.len(), 3, "{:?}", loaded.problems);
    }

    #[test]
    fn one_out_of_range_comes_back_when_the_versions_fit() {
        let folders = Folders::new();
        folders.queue(">=0.13, <0.15");
        folders.provide(SHIPPED, "0.15.0");
        let off = folders.start();
        assert_eq!(packages(&off), ["t:agent"]);
        folders.provide(SHIPPED, "0.14.0");
        let back = folders.reload(&off);
        assert_eq!(packages(&back), ["t:agent", "t:queue"]);
        back.no_problems();
    }

    #[test]
    fn your_copy_out_of_range_gives_way_to_the_shipped_one_at_a_start_and_on_a_reload() {
        let folders = Folders::new();
        folders.write(SHIPPED, "base", "0.1.0", PLAIN, &[]);
        folders.provide(SHIPPED, "0.13.0");
        folders.write(YOURS, "agent", "0.14.0", PROVIDES, &[("t:base", "<0.2")]);
        folders.queue("<0.14");
        let running = folders.start();
        assert!(running.of("t:agent").yours() && running.of("t:agent").replaces_shipped);
        assert_eq!(
            running.problems,
            [folders.didnt_load(
                "queue",
                "it works with t:agent <0.14, and 0.14.0 is running"
            )]
        );

        let gave_way = |loaded: &Settled, said: &str| {
            assert_eq!(packages(loaded), ["t:agent", "t:base", "t:queue"]);
            assert_eq!(loaded.of("t:agent").version(), "0.13.0");
            assert!(!loaded.of("t:agent").yours());
            assert_eq!(loaded.stamps("t:queue"), ["0.13.0"]);
            assert_eq!(
                loaded.problems,
                [folders.didnt_load("agent", &format!("{said}{SHIPPED_RUNS}"))]
            );
        };
        folders.write(YOURS, "base", "0.2.0", PLAIN, &[]);
        let second = "it works with t:base <0.2, and 0.2.0 is running";
        gave_way(&folders.start(), second);
        gave_way(&folders.reload(&running), second);
        folders.remove(YOURS, "base");
        folders.write(SHIPPED, "base", "0.3.0", PLAIN, &[]);
        let first = "it works with t:base <0.2, and 0.3.0 is running";
        gave_way(&folders.start(), first);
        gave_way(&folders.reload(&running), first);
    }

    #[test]
    fn one_that_works_with_the_version_still_running_from_memory_stays_on() {
        let folders = Folders::new();
        folders.provide(YOURS, "0.14.0");
        folders.queue(">=0.13, <0.15");
        let running = folders.start();
        running.no_problems();
        folders.broken("agent", "0.15.0");
        for range in [">=0.13, <0.15", ">=0.13, <0.16"] {
            folders.queue(range);
            let loaded = folders.reload(&running);
            assert_eq!(loaded.of("t:agent").version(), "0.14.0");
            assert_eq!(loaded.stamps("t:queue"), ["0.14.0"]);
            assert!(loaded.of("t:queue").manifest.uses["t:agent"] == range);
            assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
            assert!(loaded.problems[0].contains("brand-new"));
        }
        assert_eq!(packages(&folders.start()), Vec::<&str>::new());
    }

    #[test]
    fn one_is_loaded_against_the_version_running_and_not_the_one_its_pin_found() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.13.0");
        folders.provide(YOURS, "0.14.0");
        folders.write(SHIPPED, "queue", "0.1.0", PLAIN, &[]);
        folders.queue(">=0.13, <0.15");
        folders.write(
            YOURS,
            "twice",
            "0.1.0",
            "interface types { use t:agent/facts@0.14.0.{turned}; } interface logs { use t:agent/facts@0.13.0.{turned}; }",
            &[("t:agent", ">=0.13")],
        );
        folders.write(YOURS, "pinned", "0.1.0", LOGS_AGENT, &[]);
        let loaded = folders.start();
        loaded.no_problems();
        assert_eq!(loaded.stamps("t:queue"), ["0.14.0"]);
        assert!(loaded.of("t:queue").replaces_shipped);
        assert_eq!(loaded.stamps("t:twice"), ["0.14.0"]);
        assert_eq!(loaded.stamps("t:pinned"), ["0.13.0"]);
    }

    #[test]
    fn one_loaded_again_still_finds_a_package_it_has_no_range_for_that_isnt_running() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.13.0");
        folders.provide(YOURS, "0.14.0");
        folders.broken("broken", "0.1.0");
        folders.write(
            YOURS,
            "queue",
            "0.1.0",
            "interface logs { use t:agent/facts@0.13.0.{turned}; } world uses { import t:broken/requests@0.1.0; }",
            &[("t:agent", ">=0.13")],
        );
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:agent", "t:queue"]);
        assert_eq!(loaded.stamps("t:queue"), ["0.14.0"]);
    }

    const TURNS_AT_BASE: &str =
        "interface facts { use t:base/types@0.1.0.{id}; record turned { at: id } }";

    #[test]
    fn one_loaded_again_isnt_turned_off_for_what_its_provider_pins() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.13.0");
        folders.write(YOURS, "agent", "0.14.0", TURNS_AT_BASE, &[]);
        folders.write(SHIPPED, "base", "0.1.0", PLAIN, &[]);
        folders.write(YOURS, "base", "0.2.0", PLAIN, &[]);
        folders.queue(">=0.13");
        let loaded = folders.start();
        loaded.no_problems();
        assert_eq!(loaded.stamps("t:queue"), ["0.14.0"]);
    }

    #[test]
    fn one_loaded_again_keeps_the_pin_of_a_package_it_has_no_range_for() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.13.0");
        folders.provide(YOURS, "0.14.0");
        folders.write(SHIPPED, "base", "0.1.0", PROVIDES, &[]);
        folders.write(YOURS, "base", "0.2.0", PROVIDES, &[]);
        folders.write(
            YOURS,
            "queue",
            "0.1.0",
            &format!("{LOGS_AGENT} world uses {{ import t:base/requests@0.1.0; }}"),
            &[("t:agent", ">=0.13")],
        );
        let loaded = folders.start();
        loaded.no_problems();
        assert_eq!(loaded.stamps("t:queue"), ["0.14.0"]);
    }

    #[test]
    fn one_does_without_an_optional_package_that_isnt_running_though_its_provider_pins_it() {
        let folders = Folders::new();
        folders.write(YOURS, "agent", "0.13.0", TURNS_AT_BASE, &[]);
        written(
            &folders.holder(YOURS),
            "base",
            &format!("0.1.0; {PROVIDES} {PLAIN}"),
            "brand-new = true\n",
        );
        folders.write(
            YOURS,
            "queue",
            "0.1.0",
            &format!("{LOGS_AGENT} world optional {{ import t:base/requests@0.1.0; }}"),
            &[("t:agent", ">=0.13"), ("t:base", ">=0.1")],
        );
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:agent", "t:queue"]);
        assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
        assert!(loaded.of("t:queue").does_without("t:base"));
    }

    #[test]
    fn one_that_cant_load_beside_what_runs_gives_way_and_so_do_the_ones_that_need_it() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.13.0");
        folders.write(YOURS, "agent", "0.14.0", PLAIN, &[]);
        folders.queue(">=0.13");
        folders.write(YOURS, "last", "0.1.0", PLAIN, &[("t:queue", ">=0.1")]);
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:agent"]);
        assert_eq!(loaded.problems.len(), 2, "{:?}", loaded.problems);
        assert!(loaded.problems[0].starts_with(&folders.didnt_load("queue", "")));
        let off = "it works with t:queue >=0.1, which isn't running";
        assert_eq!(loaded.problems[1], folders.didnt_load("last", off));
    }

    #[test]
    fn the_shipped_one_runs_alone_when_your_copy_needs_a_newer_mozaic_and_cant_be_read() {
        let folders = Folders::new();
        let load = |before: &[Extension]| settled_for(Some("0.2.0"), folders.0.path(), before);
        folders.provide(SHIPPED, "0.13.0");
        folders.provide(YOURS, "0.14.0");
        let running = load(&[]);
        assert!(running.of("t:agent").yours());
        written(
            &folders.holder(YOURS),
            "agent",
            "0.15.0 and more",
            "[uses]\nmozaic = \">=0.3\"\n",
        );
        let loaded = load(&running.extensions);
        assert_eq!(packages(&loaded), ["t:agent"]);
        assert!(!loaded.of("t:agent").yours());
        assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
    }

    #[test]
    fn on_a_reload_one_out_of_range_and_the_ones_that_need_it_keep_running() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.14.0");
        let mid = |version: &str| {
            folders.write(
                YOURS,
                "mid",
                version,
                "interface requests { send: func() -> result<_, string>; } world uses { import t:agent/requests@0.13.0; }",
                &[("t:agent", ">=0.13, <0.15")],
            );
        };
        mid("0.1.0");
        folders.write(
            YOURS,
            "last",
            "0.1.0",
            "world uses { import t:mid/requests@0.1.0; }",
            &[("t:mid", "<0.2")],
        );
        let mut running = folders.start();
        running.no_problems();
        folders.provide(SHIPPED, "0.15.0");
        mid("0.2.0");
        for _ in 0..2 {
            running = folders.reload(&running);
            assert_eq!(packages(&running).len(), 3);
            assert_eq!(running.of("t:agent").version(), "0.15.0");
            assert_eq!(running.of("t:mid").version(), "0.1.0");
            assert_eq!(
                running.problems,
                [folders.didnt_load(
                    "mid",
                    &format!(
                        "it works with t:agent >=0.13, <0.15, and 0.15.0 is running{KEEPS_RUNNING}"
                    )
                )]
            );
        }
    }

    #[test]
    fn a_provider_out_of_its_own_range_is_judged_by_the_build_that_keeps_running() {
        let folders = Folders::new();
        folders.write(SHIPPED, "base", "0.1.0", PLAIN, &[]);
        folders.provide(YOURS, "0.14.0");
        folders.queue("<0.15");
        let running = folders.start();
        folders.write(YOURS, "base", "0.2.0", PLAIN, &[]);
        folders.write(YOURS, "agent", "0.15.0", PROVIDES, &[("t:base", "<0.2")]);
        let loaded = folders.reload(&running);
        assert_eq!(loaded.of("t:agent").version(), "0.14.0");
        assert_eq!(loaded.stamps("t:queue"), ["0.14.0"]);
        assert_eq!(
            loaded.problems,
            [folders.didnt_load(
                "agent",
                &format!("it works with t:base <0.2, and 0.2.0 is running{KEEPS_RUNNING}")
            )]
        );
    }

    #[test]
    fn a_shipped_one_and_one_kept_from_before_arent_turned_off_by_what_runs() {
        let folders = Folders::new();
        let uses = [("t:agent", "<0.14")];
        folders.provide(SHIPPED, "0.13.0");
        folders.write(SHIPPED, "git", "0.1.0", PLAIN, &uses);
        folders.write(SHIPPED, "queue", "0.1.0", PLAIN, &[]);
        folders.write(YOURS, "queue", "0.1.0", PLAIN, &uses);
        let running = folders.start();
        running.no_problems();
        folders.provide(YOURS, "0.14.0");
        folders.broken("queue", "0.2.0");
        let loaded = folders.reload(&running);
        assert_eq!(packages(&loaded), ["t:agent", "t:git", "t:queue"]);
        assert!(loaded.of("t:queue").yours());
        assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
        assert!(loaded.problems[0].contains("brand-new"));
        let gave_way = ["t:agent", "t:queue"].map(|package| (package.to_owned(), SHIPPED));
        assert_eq!(loaded.shadowed, gave_way);
    }

    #[test]
    fn one_isnt_turned_off_for_a_provider_that_is_about_to_give_way() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.13.0");
        folders.provide(YOURS, "0.14.0");
        for name in ["asks", "base"] {
            folders.write(SHIPPED, name, "0.1.0", PLAIN, &[]);
        }
        folders.write(YOURS, "asks", "0.1.0", PLAIN, &[("t:base", "<0.2")]);
        folders.write(YOURS, "base", "0.2.0", PLAIN, &[("t:agent", "<0.14")]);
        let loaded = folders.start();
        assert!(loaded.of("t:asks").yours());
        assert_eq!(loaded.of("t:base").version(), "0.1.0");
        let said = format!("it works with t:agent <0.14, and 0.14.0 is running{SHIPPED_RUNS}");
        assert_eq!(loaded.problems, [folders.didnt_load("base", &said)]);
    }

    #[test]
    fn two_that_cant_run_beside_each_other_are_settled_and_nothing_goes_round() {
        let folders = Folders::new();
        for (name, other) in [("one", "two"), ("two", "one")] {
            folders.write(
                YOURS,
                name,
                "0.2.0",
                PLAIN,
                &[
                    (&format!("t:{other}"), "<0.2"),
                    (&format!("t:{name}"), ">=0.1"),
                ],
            );
        }
        let loaded = folders.start();
        assert_eq!(packages(&loaded), Vec::<&str>::new());
        assert_eq!(loaded.problems.len(), 2, "{:?}", loaded.problems);
    }

    #[test]
    fn a_shipped_one_out_of_its_own_range_is_left_out_at_a_start_and_kept_on_a_reload() {
        let folders = Folders::new();
        let agent = |version: &str, range: &str| {
            folders.write(SHIPPED, "agent", version, PROVIDES, &[("mozaic", range)]);
        };
        agent("0.13.0", ">=0.2");
        folders.write(SHIPPED, "git", "0.1.0", PLAIN, &[]);
        let load = |before: &[Extension]| settled_for(Some("0.2.0"), folders.0.path(), before);
        let running = load(&[]);
        running.no_problems();
        agent("0.14.0", ">=0.3");
        let said = |ending: &str| {
            format!(
                "Mozaic's extension in {} didn't load: it works with Mozaic >=0.3, and this is Mozaic 0.2.0{ending}",
                folders.holder(SHIPPED).join("agent").display()
            )
        };
        let started = load(&[]);
        assert_eq!(packages(&started), ["t:git"]);
        assert_eq!(started.problems, [said("")]);
        let reloaded = load(&running.extensions);
        assert_eq!(reloaded.of("t:agent").version(), "0.13.0");
        assert_eq!(packages(&reloaded).len(), 2);
        assert_eq!(reloaded.problems, [said(KEEPS_RUNNING)]);
        folders.provide(YOURS, "0.13.5");
        let yours = load(&running.extensions);
        assert!(yours.of("t:agent").yours());
        assert_eq!(yours.problems, [said("")]);
    }

    #[test]
    fn one_that_now_needs_a_newer_mozaic_keeps_running_even_when_its_wit_cant_be_read() {
        let folders = Folders::new();
        let load = |before: &[Extension]| settled_for(Some("0.2.0"), folders.0.path(), before);
        folders.write(YOURS, "queue", "0.1.0", PLAIN, &[]);
        let running = load(&[]);
        let said = folders.didnt_load(
            "queue",
            &format!("it works with Mozaic >=0.3, and this is Mozaic 0.2.0{KEEPS_RUNNING}"),
        );
        for wit in ["0.2.0; interface {", "0.2.0 and more"] {
            written(
                &folders.holder(YOURS),
                "queue",
                wit,
                "[uses]\nmozaic = \">=0.3\"\n",
            );
            let loaded = load(&running.extensions);
            assert_eq!(loaded.of("t:queue").version(), "0.1.0", "{wit}");
            assert_eq!(loaded.problems, [said.as_str()], "{wit}");
        }
    }

    const MAY_HEAR_AGENT: &str = "interface reacts { use t:agent/facts@0.13.0.{turned}; } world optional { import t:agent/requests@0.13.0; }";

    #[test]
    fn an_optional_package_is_heard_only_while_its_running_version_is_in_range() {
        let folders = Folders::new();
        let queue = |range: &str| {
            folders.write(
                YOURS,
                "queue",
                "0.1.0",
                MAY_HEAR_AGENT,
                &[("t:agent", range)],
            );
        };
        let hears = |loaded: &Settled| !loaded.of("t:queue").catalog.reacts().is_empty();
        queue(">=0.13, <0.15");
        folders.provide(SHIPPED, "0.13.0");
        folders.provide(YOURS, "0.14.0");
        let running = folders.start();
        assert!(hears(&running));
        assert_eq!(running.unheard, Vec::<String>::new());

        folders.provide(YOURS, "0.15.0");
        let without = folders.reload(&running);
        assert!(!hears(&without));
        without.no_problems();
        assert_eq!(
            without.unheard,
            [
                "t:queue no longer hears t:agent: it works with >=0.13, <0.15, and 0.15.0 is running; what it asks of it may fail"
            ]
        );
        assert!(!running.of("t:queue").same_as(without.of("t:queue")));

        folders.remove(SHIPPED, "agent");
        folders.broken("agent", "0.15.0");
        assert!(hears(&folders.reload(&running)));
        folders.broken("agent", "0.14.0");
        let missing = folders.start();
        assert!(!hears(&missing));
        assert_eq!(missing.unheard, Vec::<String>::new());
    }

    #[test]
    fn one_that_stamps_another_version_on_a_fact_isnt_the_same() {
        let folders = Folders::new();
        folders.queue(">=0.13");
        folders.provide(SHIPPED, "0.13.0");
        let before = folders.start();
        assert!(before.of("t:queue").same_as(folders.start().of("t:queue")));
        folders.provide(SHIPPED, "0.14.0");
        assert!(!before.of("t:queue").same_as(folders.start().of("t:queue")));
    }

    const SHOWS: &str = "interface facts { record seen { at: u64 } } interface folds { use facts.{seen}; } interface queries { shown: func() -> string; }";

    fn placed(folders: &Folders, name: &str, version: &str, tables: &str) {
        let holder = folders.holder(YOURS);
        written(&holder, name, &format!("{version}; {SHOWS}"), tables);
        let fold = include_str!("../../../fixtures/components/fold.wat");
        std::fs::write(holder.join(name).join("folds.wasm"), fold).unwrap();
    }

    fn items(loaded: &Settled) -> Vec<&str> {
        let declares = |extension: &&Extension| {
            extension
                .contributions
                .iter()
                .any(|(kind, _)| kind == "item")
        };
        loaded
            .extensions
            .iter()
            .filter(declares)
            .map(|extension| extension.package.as_str())
            .collect()
    }

    #[test]
    fn an_item_is_on_whenever_the_build_that_runs_offers_its_place() {
        let folders = Folders::new();
        let item = "[[item]]\nplace = \"t:holds/menu\"\nquery = \"shown\"\n";
        let place = "[[place]]\nid = \"menu\"\nscope = \"workspace\"\nholds = \"blocks\"\ndescription = \"A menu\"\n";
        placed(&folders, "asks", "0.1.0", item);
        placed(&folders, "holds", "0.1.0", "");
        let none = folders.start();
        assert_eq!(items(&none), Vec::<&str>::new());
        assert_eq!(none.problems.len(), 1, "{:?}", none.problems);

        placed(&folders, "asks", "0.2.0", "brand-new = true\n");
        placed(&folders, "holds", "0.2.0", place);
        let asks_kept = folders.reload(&none);
        assert_eq!(asks_kept.of("t:asks").version(), "0.1.0");
        assert_eq!(items(&asks_kept), ["t:asks"]);

        placed(&folders, "asks", "0.3.0", item);
        placed(&folders, "holds", "0.3.0", "brand-new = true\n");
        let holds_kept = folders.reload(&asks_kept);
        assert_eq!(holds_kept.of("t:holds").version(), "0.2.0");
        assert_eq!(items(&holds_kept), ["t:asks"]);
        assert_eq!(holds_kept.problems.len(), 1, "{:?}", holds_kept.problems);
    }

    #[test]
    fn one_of_yours_still_building_is_left_alone_and_one_never_built_is_a_problem() {
        let dir = tempfile::tempdir().unwrap();
        let (builtins, yours) = (dir.path().join("builtins"), dir.path().join("yours"));
        for name in ["building", "unbuilt"] {
            std::fs::create_dir_all(yours.join(name)).unwrap();
            std::fs::write(yours.join(name).join("mozaic.toml"), "id = \"me.x\"\n").unwrap();
            std::fs::write(yours.join(name).join(CARGO), "[package]\n").unwrap();
        }
        std::fs::create_dir_all(&builtins).unwrap();
        std::fs::write(yours.join("building").join(BUILDING), "").unwrap();
        let cache = Cache::new(dir.path().join("folds"), mozaic_host::engine().unwrap());
        let wit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wit");
        let loaded = load(
            &builtins,
            &yours,
            &dir.path().join("installed"),
            &wit,
            &cache,
        )
        .unwrap();
        assert!(loaded.extensions.is_empty());
        assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
        assert!(loaded.problems[0].contains("unbuilt isn't built yet"));
    }

    #[test]
    fn a_stale_copy_of_a_shipped_package_is_a_problem_and_the_shipped_ones_using_it_still_load() {
        let dir = tempfile::tempdir().unwrap();
        let (builtins, yours) = (dir.path().join("builtins"), dir.path().join("yours"));
        for (folder, name, text) in [
            (
                &builtins,
                "base",
                "package t:base@0.1.0; interface types { type id = string; }",
            ),
            (
                &builtins,
                "mid",
                "package t:mid@0.1.0; interface types { use t:base/types@0.1.0.{id}; record named { id: id } }",
            ),
            (
                &builtins,
                "top",
                "package t:top@0.1.0; interface types { use t:base/types@0.1.0.{id}; use t:mid/types@0.1.0.{named}; }",
            ),
            (
                &yours,
                "base",
                "package t:base@0.1.0; interface types { use t:shell/facts@0.5.0.{started}; type id = string; }",
            ),
        ] {
            let wit = folder.join(name).join("wit");
            std::fs::create_dir_all(&wit).unwrap();
            std::fs::write(folder.join(name).join("mozaic.toml"), "").unwrap();
            std::fs::write(wit.join(format!("{name}.wit")), text).unwrap();
        }
        let cache = Cache::new(dir.path().join("folds"), mozaic_host::engine().unwrap());
        let wit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wit");
        let mut loaded = load(
            &builtins,
            &yours,
            &dir.path().join("installed"),
            &wit,
            &cache,
        )
        .unwrap();
        loaded.settle(&[]);
        let packages: Vec<&str> = loaded
            .extensions
            .iter()
            .map(|extension| extension.package.as_str())
            .collect();
        assert_eq!(packages, ["t:base", "t:mid", "t:top"]);
        assert!(loaded.extensions.iter().all(|extension| !extension.yours()));
        assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
        assert!(
            loaded.problems[0].contains("package 't:shell@0.5.0' not found"),
            "{}",
            loaded.problems[0]
        );
    }

    #[test]
    fn a_copy_built_for_a_different_mozaic_is_a_problem_and_the_shipped_one_loads() {
        let dir = tempfile::tempdir().unwrap();
        let (builtins, yours) = (dir.path().join("builtins"), dir.path().join("yours"));
        let fold = include_str!("../../../fixtures/components/fold.wat");
        let reactor = include_str!("../../../fixtures/components/reactor.wat");
        for (folder, name, folds, reactor) in [
            (&builtins, "one", fold, reactor),
            (&builtins, "two", fold, reactor),
            (&yours, "one", "(component)", reactor),
            (&yours, "two", fold, "(component)"),
            (&yours, "three", "not a component", reactor),
        ] {
            let root = folder.join(name);
            std::fs::create_dir_all(root.join("wit")).unwrap();
            std::fs::write(root.join("mozaic.toml"), "").unwrap();
            std::fs::write(
                root.join("wit").join(format!("{name}.wit")),
                format!("package t:{name}@0.1.0; interface types {{ type id = string; }}"),
            )
            .unwrap();
            std::fs::write(root.join("folds.wasm"), folds).unwrap();
            std::fs::write(root.join("reactor.wasm"), reactor).unwrap();
        }
        let cache = Cache::new(dir.path().join("folds"), mozaic_host::engine().unwrap());
        let wit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wit");
        let mut loaded = load(
            &builtins,
            &yours,
            &dir.path().join("installed"),
            &wit,
            &cache,
        )
        .unwrap();
        loaded.settle(&[]);
        let packages: Vec<(&str, bool)> = loaded
            .extensions
            .iter()
            .map(|extension| (extension.package.as_str(), extension.yours()))
            .collect();
        assert_eq!(packages, [("t:one", false), ("t:two", false)]);
        let said = |name: &str| {
            let start = format!(
                "your extension in {} didn't load: ",
                yours.join(name).display()
            );
            loaded
                .problems
                .iter()
                .find_map(|line| line.strip_prefix(&start))
                .unwrap_or_else(|| panic!("{name}: {:?}", loaded.problems))
        };
        assert_eq!(loaded.problems.len(), 3, "{:?}", loaded.problems);
        assert_eq!(
            said("one"),
            "its folds were built for a different Mozaic: no export `apply` found"
        );
        assert_eq!(
            said("two"),
            "its reactor was built for a different Mozaic: no export `handle` found"
        );
        assert!(
            said("three").starts_with("compiling the fold: "),
            "{}",
            said("three")
        );
    }

    const REMOVED: &str = "t:agent was removed; it keeps running until Mozaic restarts";
    const DOWNLOAD_RUNS: &str = "; the download under it runs instead";

    impl Settled {
        fn runs(&self, package: &str, whose: Whose, version: &str) {
            let runs = self.of(package);
            assert_eq!((runs.whose, runs.version()), (whose, version));
        }

        fn under(&self, shadowed: &[Whose]) {
            let all: Vec<Whose> = self.shadowed.iter().map(|(_, whose)| *whose).collect();
            assert_eq!(all, shadowed);
        }

        fn says_only(&self, start: &str) {
            assert_eq!(self.problems.len(), 1, "{:?}", self.problems);
            assert!(self.problems[0].starts_with(start), "{:?}", self.problems);
        }
    }

    #[test]
    fn a_download_runs_when_nothing_else_holds_its_package_and_goes_under_your_copy() {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.13.0");
        let alone = folders.start();
        alone.no_problems();
        alone.runs("t:agent", DOWNLOADED, "0.13.0");
        assert_eq!(alone.of("t:agent").listed().source, Source::Yours);
        folders.provide(YOURS, "0.14.0");
        let yours = folders.start();
        yours.no_problems();
        yours.runs("t:agent", YOURS, "0.14.0");
        yours.under(&[DOWNLOADED]);
        assert!(!yours.of("t:agent").replaces_shipped);
    }

    #[test]
    fn a_download_of_a_package_mozaic_ships_or_in_a_folder_named_for_another_never_loads() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.13.0");
        folders.provide(DOWNLOADED, "0.14.0");
        written(
            &folders.holder(DOWNLOADED),
            "queue",
            &format!("0.1.0; {PLAIN}"),
            "",
        );
        let lines = [
            format!(
                "your extension in {} didn't load: it holds t:queue, but its folder is named for another package",
                folders.holder(DOWNLOADED).join("queue").display()
            ),
            folders.said(
                DOWNLOADED,
                "agent",
                "Mozaic ships t:agent now, so this download is off; mozaic ext remove t:agent takes it away",
            ),
        ];
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:agent"]);
        loaded.runs("t:agent", SHIPPED, "0.13.0");
        loaded.under(&[]);
        assert_eq!(loaded.problems, lines);
        folders.provide(YOURS, "0.15.0");
        let yours = folders.start();
        yours.runs("t:agent", YOURS, "0.15.0");
        assert!(yours.of("t:agent").replaces_shipped);
        yours.under(&[SHIPPED]);
        assert_eq!(yours.problems, lines);
    }

    #[test]
    fn a_download_runs_at_a_start_when_your_copy_cant_and_is_a_problem_only_when_yours_doesnt_run()
    {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.13.0");
        folders.broken("agent", "0.14.0");
        let instead = folders.start();
        instead.runs("t:agent", DOWNLOADED, "0.13.0");
        instead.says_only(&folders.didnt_load("agent", ""));

        folders.break_it(DOWNLOADED, "agent", "0.13.0");
        let neither = folders.start();
        assert_eq!(packages(&neither), Vec::<&str>::new());
        assert_eq!(neither.problems.len(), 2, "{:?}", neither.problems);

        folders.provide(YOURS, "0.14.0");
        folders.start().no_problems();
        written_in(
            &folders.root(DOWNLOADED, "agent"),
            "agent",
            "0.15.0 and more",
            "",
        );
        folders.start().no_problems();
        folders.write(DOWNLOADED, "agent", "0.15.0", PROVIDES, &[("t:none", "1")]);
        folders.start().no_problems();
    }

    #[test]
    fn your_copy_takes_over_from_a_running_download_and_the_download_from_a_removed_copy() {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.13.0");
        let download = folders.start();
        folders.provide(YOURS, "0.13.0");
        let fork = folders.reload(&download);
        fork.no_problems();
        fork.runs("t:agent", YOURS, "0.13.0");
        fork.under(&[DOWNLOADED]);
        assert!(!fork.of("t:agent").same_as(download.of("t:agent")));

        folders.broken("agent", "0.14.0");
        let mut kept = folders.reload(&fork);
        for _ in 0..2 {
            kept.runs("t:agent", YOURS, "0.13.0");
            kept.under(&[DOWNLOADED]);
            kept.says_only(&folders.didnt_load("agent", ""));
            kept = folders.reload(&kept);
        }

        folders.remove(YOURS, "agent");
        let back = folders.reload(&kept);
        back.no_problems();
        back.runs("t:agent", DOWNLOADED, "0.13.0");
        back.under(&[]);
    }

    #[test]
    fn a_removed_package_keeps_running_and_says_so_until_a_restart() {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.13.0");
        folders.queue(">=0.13");
        let mut running = folders.start();
        folders.remove(DOWNLOADED, "agent");
        for _ in 0..2 {
            running = folders.reload(&running);
            running.runs("t:agent", DOWNLOADED, "0.13.0");
            assert_eq!(running.stamps("t:queue"), ["0.13.0"]);
            assert_eq!(running.problems, [REMOVED]);
        }
        folders.provide(YOURS, "0.14.0");
        let again = folders.reload(&running);
        again.no_problems();
        again.runs("t:agent", YOURS, "0.14.0");

        folders.break_it(DOWNLOADED, "agent", "0.13.0");
        folders.remove(YOURS, "agent");
        let last = folders.reload(&again);
        last.runs("t:agent", YOURS, "0.14.0");
        assert_eq!(last.problems.len(), 2, "{:?}", last.problems);
        assert!(last.problems.contains(&REMOVED.to_owned()));
        assert_eq!(packages(&folders.start()), Vec::<&str>::new());
    }

    #[test]
    fn a_package_whose_folder_now_holds_another_keeps_running_beside_it() {
        let folders = Folders::new();
        folders.provide(YOURS, "0.13.0");
        let running = folders.start();
        std::fs::remove_file(folders.root(YOURS, "agent").join("wit/agent.wit")).unwrap();
        written_in(
            &folders.root(YOURS, "agent"),
            "renamed",
            &format!("0.1.0; {PLAIN}"),
            "",
        );
        let mut loaded = folders.reload(&running);
        for _ in 0..2 {
            assert_eq!(packages(&loaded), ["t:renamed", "t:agent"]);
            assert_eq!(loaded.problems, [REMOVED]);
            loaded = folders.reload(&loaded);
        }
    }

    #[test]
    fn a_download_whose_update_doesnt_load_keeps_running_until_your_copy_takes_over() {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.13.0");
        let running = folders.start();
        folders.break_it(DOWNLOADED, "agent", "0.14.0");
        let kept = folders.reload(&running);
        kept.runs("t:agent", DOWNLOADED, "0.13.0");
        kept.says_only(&folders.said(DOWNLOADED, "agent", ""));
        folders.provide(YOURS, "0.15.0");
        let yours = folders.reload(&kept);
        yours.runs("t:agent", YOURS, "0.15.0");
        yours.no_problems();
    }

    #[test]
    fn of_two_of_yours_with_one_package_the_first_by_folder_runs_whichever_was_running() {
        let folders = Folders::new();
        let (first, second) = (
            folders.holder(YOURS).join("a"),
            folders.holder(YOURS).join("b"),
        );
        let good = |root: &Path, version: &str| {
            written_in(root, "agent", &format!("{version}; {PROVIDES}"), "");
        };
        let broken = |root: &Path| {
            written_in(
                root,
                "agent",
                &format!("0.15.0; {PROVIDES}"),
                "brand-new = true\n",
            );
        };
        let both = format!(
            "{} and {} both hold t:agent, so only the first loads",
            first.display(),
            second.display()
        );
        broken(&first);
        good(&second, "0.14.0");
        let running = folders.start();
        running.runs("t:agent", YOURS, "0.14.0");

        good(&first, "0.13.0");
        for then in [both.as_str(), "your extension in "] {
            let loaded = folders.reload(&running);
            loaded.runs("t:agent", YOURS, "0.13.0");
            loaded.says_only(then);
            broken(&second);
        }

        good(&second, "0.14.0");
        let running = folders.reload(&running);
        broken(&first);
        let kept = folders.reload(&running);
        kept.runs("t:agent", YOURS, "0.13.0");
        assert!(kept.problems.contains(&both), "{:?}", kept.problems);
        assert_eq!(kept.problems.len(), 2, "{:?}", kept.problems);
    }

    #[test]
    fn one_pinned_to_the_download_loads_while_your_copy_of_it_doesnt_run() {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.13.0");
        folders.write(
            DOWNLOADED,
            "last",
            "0.1.0",
            "world uses { import t:queue/types@0.1.0; }",
            &[],
        );
        folders.write(
            YOURS,
            "queue",
            "0.1.0",
            &format!("{LOGS_AGENT} {PLAIN}"),
            &[],
        );
        let all = ["t:agent", "t:last", "t:queue"];
        let sorted = |loaded: &Settled| {
            let mut all: Vec<String> = packages(loaded).into_iter().map(str::to_owned).collect();
            all.sort();
            all
        };
        let building = folders.root(YOURS, "agent").join(BUILDING);
        folders.broken("agent", "0.14.0");
        let broken = folders.start();
        assert_eq!(sorted(&broken), all);
        broken.says_only(&folders.didnt_load("agent", ""));
        folders.provide(YOURS, "0.14.0");
        std::fs::write(&building, "").unwrap();
        let running = folders.start();
        assert_eq!(sorted(&running), all);
        running.no_problems();
        assert_eq!(running.stamps("t:queue"), ["0.13.0"]);

        std::fs::remove_file(&building).unwrap();
        let started = folders.start();
        assert!(!sorted(&started).contains(&"t:queue".to_owned()));
        assert!(started.problems[0].starts_with(&folders.didnt_load("queue", "")));
        let reloaded = folders.reload(&running);
        assert_eq!(sorted(&reloaded), all);
        reloaded.runs("t:agent", YOURS, "0.14.0");
        assert_eq!(reloaded.stamps("t:queue"), ["0.13.0"]);
        assert!(reloaded.problems[0].starts_with(&folders.didnt_load("queue", "")));
    }

    #[test]
    fn one_pinned_to_the_download_is_matched_to_it_while_your_newer_copy_doesnt_run() {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.13.0");
        folders.write(YOURS, "queue", "0.1.0", LOGS_AGENT, &[]);
        folders.write(YOURS, "hears", "0.1.0", MAY_HEAR_AGENT, &[]);
        let hears = |loaded: &Settled| !loaded.of("t:hears").catalog.reacts().is_empty();
        for version in ["0.13.5", "0.14.0"] {
            folders.broken("agent", version);
            let loaded = folders.start();
            loaded.runs("t:agent", DOWNLOADED, "0.13.0");
            loaded.says_only(&folders.didnt_load("agent", ""));
            assert_eq!(loaded.stamps("t:queue"), ["0.13.0"]);
            assert!(hears(&loaded));
        }
    }

    #[test]
    fn nothing_loads_against_a_download_that_never_runs() {
        let folders = Folders::new();
        folders.provide(SHIPPED, "0.12.0");
        folders.provide(DOWNLOADED, "0.13.0");
        written(
            &folders.holder(DOWNLOADED),
            "base",
            &format!("0.1.0; {PLAIN}"),
            "",
        );
        folders.write(YOURS, "queue", "0.1.0", LOGS_AGENT, &[]);
        folders.write(YOURS, "turns", "0.1.0", TURNS_AT_BASE, &[]);
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:agent"]);
        assert_eq!(loaded.problems.len(), 4, "{:?}", loaded.problems);
    }

    #[test]
    fn a_download_that_loads_only_beside_what_runs_still_takes_over_from_a_removed_copy() {
        let folders = Folders::new();
        folders.write(DOWNLOADED, "base", "0.1.0", PLAIN, &[]);
        folders.write(DOWNLOADED, "agent", "0.13.0", TURNS_AT_BASE, &[]);
        folders.provide(YOURS, "0.14.0");
        let running = folders.start();
        running.no_problems();
        folders.broken("base", "0.2.0");
        folders.remove(YOURS, "agent");
        let loaded = folders.reload(&running);
        loaded.runs("t:agent", DOWNLOADED, "0.13.0");
        loaded.says_only(&folders.didnt_load("base", ""));
    }

    #[test]
    fn your_copy_out_of_range_gives_way_to_the_download_which_is_checked_too() {
        let folders = Folders::new();
        folders.write(SHIPPED, "base", "0.2.0", PLAIN, &[]);
        folders.provide(DOWNLOADED, "0.13.0");
        folders.queue(">=0.13");
        let running = folders.start();
        folders.write(YOURS, "agent", "0.14.0", PROVIDES, &[("t:base", "<0.2")]);
        let off = format!("it works with t:base <0.2, and 0.2.0 is running{DOWNLOAD_RUNS}");
        for loaded in [folders.start(), folders.reload(&running)] {
            loaded.runs("t:agent", DOWNLOADED, "0.13.0");
            assert_eq!(loaded.problems, [folders.didnt_load("agent", &off)]);
            assert_eq!(loaded.stamps("t:queue"), ["0.13.0"]);
        }
        folders.write(
            DOWNLOADED,
            "agent",
            "0.13.1",
            PROVIDES,
            &[("t:base", "<0.1")],
        );
        let kept = folders.reload(&running);
        kept.runs("t:agent", DOWNLOADED, "0.13.0");
        let under = format!("it works with t:base <0.1, and 0.2.0 is running{KEEPS_RUNNING}");
        assert_eq!(
            kept.problems,
            [
                folders.didnt_load("agent", &off),
                folders.said(DOWNLOADED, "agent", &under)
            ]
        );
    }

    #[test]
    fn what_cant_be_read_among_the_downloads_stops_nothing_else() {
        let folders = Folders::new();
        folders.write(YOURS, "other", "0.1.0", PLAIN, &[]);
        folders.provide(DOWNLOADED, "0.13.0");
        folders.write(DOWNLOADED, "queue", "0.1.0", PLAIN, &[]);
        let locked = |folder: &Path, load: &dyn Fn() -> Settled| {
            let mode = |mode| {
                let permissions = std::os::unix::fs::PermissionsExt::from_mode(mode);
                std::fs::set_permissions(folder, permissions).unwrap();
            };
            mode(0o000);
            let loaded = load();
            mode(0o755);
            loaded
        };
        let wit = folders.root(DOWNLOADED, "agent").join("wit");
        let one = locked(&wit, &|| folders.start());
        assert_eq!(packages(&one), ["t:other", "t:queue"]);
        one.says_only(&folders.said(DOWNLOADED, "agent", "reading "));
        let installed = folders.holder(DOWNLOADED);
        let none = locked(&installed, &|| folders.start());
        assert_eq!(packages(&none), ["t:other"]);
        none.no_problems();
        let running = folders.start();
        let kept = locked(&installed, &|| folders.reload(&running));
        assert_eq!(packages(&kept).len(), 3);
        kept.no_problems();
    }

    struct Checked {
        folders: Folders,
        paths: Paths,
    }

    impl Checked {
        fn new() -> Self {
            let folders = Folders::new();
            let dir = folders.0.path();
            let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let paths = Paths {
                builtins: dir.join("builtins"),
                ..Paths::under(dir, &repo)
            };
            std::fs::create_dir_all(&paths.builtins).unwrap();
            Checked { folders, paths }
        }

        fn staged(&self) -> PathBuf {
            self.folders.0.path().join("staged")
        }

        fn stage(&self, version: &str, wit: &str, manifest: &str) {
            written_in(
                &self.staged(),
                "queue",
                &format!("{version}; {wit}"),
                manifest,
            );
        }

        fn check(&self, release: Option<&str>) -> Result<(), String> {
            let compiled = self.folders.0.path().join("compiled");
            check_for(release, &self.paths, &self.staged(), &compiled)
        }

        fn stage_reactor(&self, wat: &str) {
            let wasm = wat::parse_str(wat).unwrap();
            std::fs::write(self.staged().join("reactor.wasm"), wasm).unwrap();
        }
    }

    #[test]
    fn a_folder_that_would_load_passes_and_compiles_only_where_it_was_told() {
        let checked = Checked::new();
        let cache = checked.paths.folds();
        std::fs::create_dir_all(&cache).unwrap();
        let other = cache.join("abc-another0engine00.cwasm");
        std::fs::write(&other, "").unwrap();
        checked.stage("0.1.0", PLAIN, "");
        checked.stage_reactor(include_str!("../../../fixtures/components/reactor.wat"));
        assert_eq!(checked.check(None), Ok(()));
        assert!(checked.folders.0.path().join("compiled").is_dir());
        let held: Vec<PathBuf> = std::fs::read_dir(&cache)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(held, [other]);
    }

    #[test]
    fn a_folder_built_for_a_different_mozaic_or_that_cant_be_read_doesnt_pass() {
        let checked = Checked::new();
        checked.stage("0.1.0", PLAIN, "");
        checked.stage_reactor("(component)");
        assert_eq!(
            checked.check(None).unwrap_err(),
            "its reactor was built for a different Mozaic: no export `handle` found"
        );
        checked.stage("0.1.0", PLAIN, "brand-new = true\n");
        let said = checked.check(None).unwrap_err();
        assert!(said.contains("unknown field `brand-new`"), "{said}");
    }

    #[test]
    fn a_folder_is_checked_against_what_is_installed_and_this_mozaic() {
        let checked = Checked::new();
        let agent = checked.paths.builtins.join("agent");
        written_in(&agent, "agent", &format!("0.15.0; {PROVIDES}"), "");
        let uses = |range: &str| format!("[uses]\n\"t:agent\" = \"{range}\"\n");
        checked.stage("0.1.0", LOGS_AGENT, &uses(">=0.13"));
        assert_eq!(checked.check(None), Ok(()));
        checked.stage("0.1.0", LOGS_AGENT, &uses(">=0.13, <0.15"));
        assert_eq!(
            checked.check(None).unwrap_err(),
            "it works with t:agent >=0.13, <0.15, and 0.15.0 is installed"
        );
        std::fs::remove_dir_all(&agent).unwrap();
        assert_eq!(
            checked.check(None).unwrap_err(),
            "it works with t:agent >=0.13, <0.15, which isn't installed"
        );
        checked.stage("0.1.0", PLAIN, "[uses]\nmozaic = \">=0.3\"\n");
        assert_eq!(
            checked.check(Some("0.2.0")).unwrap_err(),
            "it works with Mozaic >=0.3, and this is Mozaic 0.2.0"
        );
        assert_eq!(checked.check(None), Ok(()));
    }

    #[test]
    fn a_folder_is_checked_beside_your_extensions_and_downloads_but_not_the_copy_it_replaces() {
        let checked = Checked::new();
        let yours = checked.paths.your_extensions().join("agent");
        written_in(&yours, "agent", &format!("0.13.0; {PROVIDES}"), "");
        checked
            .folders
            .write(DOWNLOADED, "queue", "0.1.0", PLAIN, &[]);
        checked.stage("0.2.0", LOGS_AGENT, "");
        assert_eq!(checked.check(None), Ok(()));
        std::fs::remove_dir_all(&yours).unwrap();
        assert!(checked.check(None).is_err());
        checked.folders.provide(DOWNLOADED, "0.13.0");
        assert_eq!(checked.check(None), Ok(()));
        let shipped = checked.paths.builtins.join("agent");
        written_in(&shipped, "agent", &format!("0.15.0; {PROVIDES}"), "");
        assert!(checked.check(None).is_err());
    }

    #[test]
    fn the_versions_an_extension_keeps_in_history_are_only_for_builds() {
        let folders = Folders::new();
        folders.provide(DOWNLOADED, "0.14.0");
        let history = folders.root(DOWNLOADED, "agent").join("wit/history");
        std::fs::create_dir_all(&history).unwrap();
        std::fs::write(
            history.join("agent@0.13.0.wit"),
            format!("package t:agent@0.13.0; {PROVIDES}"),
        )
        .unwrap();
        folders.write(YOURS, "queue", "0.1.0", LOGS_AGENT, &[]);
        let loaded = folders.start();
        assert_eq!(packages(&loaded), ["t:agent"]);
        loaded.says_only(&folders.didnt_load("queue", ""));
    }

    #[test]
    fn a_section_query_must_reply_in_mozaics_section_shape() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        assert!(draws_a_section(&kit(), &catalog, "t:shaped/section"));
        assert!(!draws_a_section(&kit(), &catalog, "t:shaped/names"));
        assert!(!draws_a_section(&kit(), &catalog, "t:shaped/missing"));
    }

    #[test]
    fn a_section_that_asks_where_you_are_takes_here_alone() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        assert!(asks_where_you_are(&kit(), &catalog, "t:shaped/browse"));
        assert!(draws_a_section(&kit(), &catalog, "t:shaped/browse"));
        assert!(!asks_where_you_are(&kit(), &catalog, "t:shaped/section"));
        assert!(!asks_where_you_are(&kit(), &catalog, "t:shaped/missing"));
    }

    #[test]
    fn not_tools_names_the_extensions_own_queries_and_requests_that_arent_tools() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let problem = |text: &str| not_tools_problem(&catalog, "t:shaped", &manifest(text));
        assert_eq!(problem("not-tools = [\"names\", \"make\"]"), None);
        assert_eq!(
            problem("not-tools = [\"missing\"]"),
            Some("`missing` isn't a query or request in t:shaped's WIT".to_owned())
        );
        assert_eq!(
            problem("not-tools = [\"make\"]\n[[tool]]\nfunction = \"make\""),
            Some("`make` is a [[tool]] too".to_owned())
        );
    }

    #[test]
    fn claude_cant_reach_a_function_no_tool_table_or_not_tools_names() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let reached = manifest(
            "not-tools = [\"ran\"]\n\
             [[tool]]\nfunction = \"make\"\n\
             [[section]]\nid = \"s\"\ntitle = \"S\"\nquery = \"section\"\nbadge = \"waiting\"\nstatus = \"standing\"\n\
             [[command]]\nid = \"c\"\nlabel = \"C\"\ngroup = \"G\"\nchoices = \"entry-menu\"\n",
        );
        let unoffered = unoffered_in("t:shaped", &reached, &catalog, &kit()).unwrap();
        for named in [
            "make",
            "ran",
            "section",
            "waiting",
            "standing",
            "entry-menu",
        ] {
            assert!(!unoffered.iter().any(|name| name == named), "{named}");
        }
        assert!(
            unoffered.iter().any(|name| name == "names"),
            "{unoffered:?}"
        );
        assert!(!unoffered.iter().any(|name| name.contains('/')));
    }

    #[test]
    fn a_command_sends_a_request_or_lists_choices_and_only_choices_go_inline() {
        let problem = |text: &str| command_problem(&toml::from_str(text).unwrap());
        assert_eq!(problem("request = \"make\""), None);
        assert_eq!(problem("choices = \"make\""), None);
        assert!(problem("label = \"x\"").is_some());
        assert_eq!(problem("choices = \"make\"\ninline = true"), None);
        assert_eq!(
            problem("request = \"make\"\ninline = true"),
            Some("only `choices` can be listed inline".to_owned())
        );
    }

    #[test]
    fn a_rail_action_toggles_a_setting_or_sends_a_request_but_not_both() {
        let problem = |text: &str| rail_action_problem(&toml::from_str(text).unwrap());
        assert_eq!(problem("toggles = \"explain\""), None);
        assert_eq!(problem("request = \"make\""), None);
        assert!(problem("toggles = \"explain\"\nrequest = \"make\"").is_some());
        assert!(problem("title = \"x\"").is_some());
    }

    #[test]
    fn a_tables_names_must_be_the_extensions_own_requests_queries_and_settings() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let settings: toml::Table = toml::from_str("explain = true\nname = \"x\"").unwrap();
        let kit = kit();
        let problem = |kind: &str, text: &str| {
            let table: toml::Table = toml::from_str(text).unwrap();
            let read = kit
                .table(kind)
                .unwrap()
                .read_toml(&serde_json::to_value(&table).unwrap())
                .unwrap();
            names_problem(&kit, &catalog, "t:shaped", &settings, kind, &read)
        };
        let item = "place = \"t:shaped/row\"\n";
        assert_eq!(problem("item", &format!("{item}query = \"names\"")), None);
        assert_eq!(
            problem(
                "item",
                &format!("{item}query = \"names\"\nshown-while = \"explain\"")
            ),
            None
        );
        assert_eq!(
            problem("item", &format!("{item}query = \"make\"")),
            Some("`make` isn't a query in t:shaped's WIT".to_owned())
        );
        assert_eq!(
            problem(
                "item",
                &format!("{item}query = \"names\"\nshown-while = \"name\"")
            ),
            Some("`name` isn't a bool in its [settings]".to_owned())
        );
        assert_eq!(
            problem(
                "command",
                "id = \"c\"\nlabel = \"C\"\ngroup = \"G\"\nrequest = \"make\"\nchoices = \"names\""
            ),
            Some("`names` isn't a request in t:shaped's WIT".to_owned())
        );
        assert_eq!(
            problem(
                "rail-action",
                "id = \"r\"\ntitle = \"R\"\nicon = \"list\"\ntoggles = \"missing\""
            ),
            Some("`missing` isn't a bool in its [settings]".to_owned())
        );
        assert_eq!(
            problem(
                "setting-editor",
                "request = \"editor\"\nsettings = [\"name\", \"gone\"]"
            ),
            Some("`gone` isn't in its [settings]".to_owned())
        );
    }

    #[test]
    fn a_viewer_reads_file_types_by_extension_through_a_request_answering_blocks() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let kit = kit();
        let problem =
            |text: &str| viewer_problem(&kit, &catalog, "t:shaped", &toml::from_str(text).unwrap());
        assert_eq!(problem("title = \"Read\"\ntypes = [\"md\"]"), None);
        assert_eq!(
            problem("title = \"Table\"\ntypes = [\"csv\"]\nrequest = \"table\""),
            None
        );
        assert!(problem("title = \"Table\"\ntypes = [\".csv\"]").is_some());
        assert!(problem("title = \"Table\"\ntypes = []").is_some());
        assert_eq!(
            problem("title = \"Table\"\ntypes = [\"csv\"]\nrequest = \"editor\""),
            Some(
                "`editor` isn't a request in t:shaped's WIT taking `path` and `content` and answering `list<block>`"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_stream_source_answers_items_and_a_stream_menu_adds_to_another_packages_entries() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let kit = kit();
        let source = |query: &str| {
            let table = toml::from_str(&format!(
                "query = \"{query}\"\none = \"note\"\nmany = \"notes\""
            ))
            .unwrap();
            stream_source_problem(&kit, &catalog, "t:shaped", &table)
        };
        assert_eq!(source("items"), None);
        assert!(source("marks").is_some());
        let menu = |text: &str| {
            stream_menu_problem(&kit, &catalog, "t:shaped", &toml::from_str(text).unwrap())
        };
        assert_eq!(
            menu("source = \"mozaic:terminal\"\nrequest = \"entry-menu\""),
            None
        );
        assert!(menu("source = \"terminal\"\nrequest = \"entry-menu\"").is_some());
        assert!(menu("source = \"mozaic:terminal\"\nrequest = \"options\"").is_some());
    }

    #[test]
    fn a_marker_names_a_query_taking_a_path_and_answering_marks() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let kit = kit();
        let problem = |query: &str| {
            let marker = toml::from_str(&format!("query = \"{query}\"")).unwrap();
            marker_problem(&kit, &catalog, "t:shaped", &marker)
        };
        assert_eq!(problem("marks"), None);
        assert_eq!(
            problem("browse"),
            Some(
                "`browse` isn't a query in t:shaped's WIT taking `path` and answering `list<mark>`"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_shell_command_is_a_new_word_after_mozaic_sent_to_a_request_taking_its_arguments() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let problem = |text: &str| {
            shell_command_problem(&catalog, "t:shaped", &toml::from_str(text).unwrap())
        };
        assert_eq!(problem("name = \"http\"\nrequest = \"ran\""), None);
        assert_eq!(problem("name = \"curl-2\"\nrequest = \"ran\""), None);
        assert!(problem("name = \"Http\"\nrequest = \"ran\"").is_some());
        assert!(problem("name = \"\"\nrequest = \"ran\"").is_some());
        assert_eq!(
            problem("name = \"open\"\nrequest = \"ran\""),
            Some("`mozaic open` is Mozaic's own".to_owned())
        );
        assert!(problem("name = \"http\"\nrequest = \"make\"").is_some());
    }

    #[test]
    fn an_input_mode_is_one_character_the_shell_wont_mistake_for_a_word_or_a_pipe() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let kit = kit();
        let field = "title = \"Notes\"\nplaceholder = \"Note\"\nrequest = \"jot\"";
        let settings: toml::Table = toml::from_str("hidden = []\nname = \"x\"").unwrap();
        let problem = |prefix: &str, rest: &str| {
            let mode: toml::Table =
                toml::from_str(&format!("prefix = {prefix:?}\n{field}\n{rest}")).unwrap();
            input_mode_problem(&kit, &catalog, "t:shaped", &settings, &mode)
        };
        assert_eq!(problem("@", ""), None);
        assert_eq!(
            problem("%", "opened = \"start\"\nhistory = \"names\""),
            None
        );
        for refused in ["", "@@", "a", "7", " ", "|"] {
            assert!(problem(refused, "").is_some(), "{refused:?}");
        }
        assert!(problem("@", "opened = \"jot\"").is_some());
        assert!(problem("@", "history = \"title\"").is_some());
        assert_eq!(problem("@", "bar = \"bar\"\nhide = \"hidden\""), None);
        assert_eq!(
            problem("@", "bar = \"names\""),
            Some("`names` isn't a query in t:shaped's WIT taking nothing and answering `list<bar-item>`".to_owned())
        );
        assert_eq!(
            problem("@", "bar = \"bar\"\nhide = \"name\""),
            Some("`name` isn't a list in its [settings]".to_owned())
        );
        assert_eq!(
            problem(
                "@",
                "attached = \"attached\"\nattach = \"attach\"\ndetach = \"detach\""
            ),
            None
        );
        assert!(problem("@", "attached = \"names\"").is_some());
        assert!(problem("@", "attach = \"jot\"").is_some());
        assert!(problem("@", "detach = \"attach\"").is_some());
    }

    #[test]
    fn a_layout_names_a_query_answering_an_arrangement_and_requests_that_move_panels() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let kit = kit();
        let problem = |arrangement: &str, place: &str| {
            let layout = toml::from_str(&format!(
                "arrangement = \"{arrangement}\"\nplace = \"{place}\"\nplace-all = \"p\"\ncamera = \"c\"\ntabs = \"t\"\nview = \"v\"\ncollapse-group = \"g\"\ncollapse-panel = \"f\"\nsections = \"s\""
            ))
            .unwrap();
            layout_problem(&kit, &catalog, "t:shaped", &layout)
        };
        assert_eq!(
            problem("names", "make"),
            Some("`names` isn't a query in t:shaped's WIT taking nothing and answering an `arrangement`".to_owned())
        );
        assert_eq!(
            problem("arranged", "make"),
            Some(
                "`make` isn't a request in t:shaped's WIT taking `panel`, `x`, `y`, `w`, and `h`"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_layout_that_docks_names_a_query_answering_docked_panels_and_a_request_taking_them() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let kit = kit();
        let problem = |named: &str| {
            docking_problem(&kit, &catalog, "t:shaped", &toml::from_str(named).unwrap())
        };
        assert_eq!(problem(""), None);
        assert_eq!(problem("docked = \"docks\"\ndock = \"dock\""), None);
        assert_eq!(
            problem("docked = \"names\"\ndock = \"dock\""),
            Some(
                "`names` isn't a query in t:shaped's WIT taking nothing and answering `docked`"
                    .to_owned()
            )
        );
        assert_eq!(
            problem("docked = \"docks\"\ndock = \"make\""),
            Some("`make` isn't a request in t:shaped's WIT taking `panels`".to_owned())
        );
        assert_eq!(
            problem("docked = \"docks\""),
            Some("`docked` and `dock` go together".to_owned())
        );
    }

    #[test]
    fn a_selection_action_takes_a_selection_and_text_and_answers_what_to_say() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let kit = kit();
        let problem = |text: &str| {
            let action = toml::from_str(&format!("label = \"Tell\"\n{text}")).unwrap();
            selection_action_problem(&kit, &catalog, "t:shaped", &action)
        };
        assert_eq!(problem("request = \"tell\"\ntarget = \"target\""), None);
        assert_eq!(
            problem("request = \"attach\""),
            Some("`attach` isn't a request in t:shaped's WIT taking `selection` and `text` and answering a string".to_owned())
        );
        assert_eq!(
            problem("request = \"tell\"\ntarget = \"tell\""),
            Some(
                "`tell` isn't a request in t:shaped's WIT taking `panel` and answering an `item`"
                    .to_owned()
            )
        );
    }

    #[test]
    fn setting_choices_name_a_list_or_text_setting_and_a_request_answering_choice_options() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let settings: toml::Table = toml::from_str("hidden = []\nname = \"x\"\ncount = 3").unwrap();
        let problem = |text: &str| {
            setting_choices_problem(
                &kit(),
                &catalog,
                "t:shaped",
                &settings,
                &toml::from_str(text).unwrap(),
            )
        };
        assert_eq!(problem("setting = \"hidden\"\nrequest = \"options\""), None);
        assert_eq!(problem("setting = \"name\"\nrequest = \"options\""), None);
        assert_eq!(
            problem("setting = \"count\"\nrequest = \"options\""),
            Some("`count` isn't a list or text in its [settings]".to_owned())
        );
        assert!(problem("setting = \"hidden\"\nrequest = \"editor\"").is_some());
        assert!(problem("setting = \"hidden\"\nrequest = \"make\"").is_some());
    }

    #[test]
    fn a_setting_editor_draws_blocks_for_its_own_settings_given_the_rails_when_it_asks() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let problem = |text: &str| {
            setting_editor_problem(&kit(), &catalog, "t:shaped", &toml::from_str(text).unwrap())
        };
        assert_eq!(problem("request = \"editor\"\nsettings = [\"left\"]"), None);
        assert_eq!(
            problem("request = \"rail-editor\"\nsettings = [\"left\", \"hidden\"]\nrails = true"),
            None
        );
        assert_eq!(
            problem("request = \"rail-editor\"\nsettings = [\"left\"]"),
            Some("`rail-editor` isn't a request in t:shaped's WIT taking nothing and answering `list<block>`".to_owned())
        );
        assert_eq!(
            problem("request = \"editor\"\nsettings = [\"left\"]\nrails = true"),
            Some("`editor` isn't a request in t:shaped's WIT taking `rails` and answering `list<block>`".to_owned())
        );
        assert!(problem("request = \"options\"\nsettings = []").is_some());
    }

    #[test]
    fn a_panel_draws_and_names_itself_from_queries_and_opens_with_what_it_asks_for() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        let problem = |text: &str| {
            panel_problem(&kit(), &catalog, "t:shaped", &toml::from_str(text).unwrap())
        };
        assert_eq!(problem("query = \"section\""), None);
        assert_eq!(
            problem(
                "query = \"section\"\nname = \"title\"\nopen = \"open-path\"\nask = { field = \"path\", placeholder = \"A file\", pick = \"file\" }"
            ),
            None
        );
        assert_eq!(
            problem("query = \"names\""),
            Some("`names` isn't a query in t:shaped's WIT taking nothing and answering `list<block>`".to_owned())
        );
        assert_eq!(
            problem("query = \"browse\""),
            Some("`browse` isn't a query in t:shaped's WIT taking nothing and answering `list<block>`".to_owned())
        );
        assert_eq!(problem("query = \"browse\"\nfollows-here = true"), None);
        assert_eq!(
            problem("query = \"section\"\nfollows-here = true"),
            Some("`section` isn't a query in t:shaped's WIT taking `here` and answering `list<block>`".to_owned())
        );
        assert_eq!(
            problem("query = \"section\"\nname = \"waiting\""),
            Some(
                "`waiting` isn't a query in t:shaped's WIT taking nothing and answering `string`"
                    .to_owned()
            )
        );
        assert_eq!(
            problem("query = \"section\"\nask = { field = \"path\", placeholder = \"A file\" }"),
            Some("it asks for something but has no `open` to send it to".to_owned())
        );
        assert_eq!(
            problem("query = \"section\"\nopen = \"open-path\""),
            Some("`open-path` isn't a request in t:shaped's WIT taking nothing".to_owned())
        );
        assert_eq!(
            problem(
                "query = \"section\"\nopen = \"open-path\"\nask = { field = \"name\", placeholder = \"A name\" }"
            ),
            Some("`open-path` isn't a request in t:shaped's WIT taking `name`".to_owned())
        );
    }

    #[test]
    fn a_section_badge_must_reply_with_a_count() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        assert!(counts_for_a_badge(&kit(), &catalog, "t:shaped/waiting"));
        assert!(!counts_for_a_badge(&kit(), &catalog, "t:shaped/names"));
        assert!(!counts_for_a_badge(&kit(), &catalog, "t:shaped/missing"));
    }

    #[test]
    fn a_section_status_must_reply_with_an_item() {
        let package = WitPackage::parse(&[UI, SHAPED]).unwrap();
        let catalog = Catalog::new(&package.resolve, package.package).unwrap();
        assert!(shows_a_status(&kit(), &catalog, "t:shaped/standing"));
        assert!(!shows_a_status(&kit(), &catalog, "t:shaped/waiting"));
        assert!(!shows_a_status(&kit(), &catalog, "t:shaped/missing"));
    }
}
