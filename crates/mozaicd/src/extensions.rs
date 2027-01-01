use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use anyhow::{Context, bail};
use mozaic_catalog::{Offered, Source};
use mozaic_host::{Cache, Installed, Misfit, Role};
use mozaic_window::DescribedSettings;
use mozaic_witgen::uses::{self, OutOfRange};
use mozaic_witgen::{Catalog, Entry, Used, Validator, WitPackage};
use serde_json::{Value, json};

use crate::kit::{BOOL_SETTING, Kit, QUERY, REQUEST, SETTING, UI_WIT};
use crate::settings::{Manifest, layered_settings};

pub const BUILDING: &str = ".building";

#[derive(Clone)]
pub struct Extension {
    pub root: PathBuf,
    pub yours: bool,
    pub replaces_shipped: bool,
    pub contributions: Vec<(String, String)>,
    pub manifest: Manifest,
    pub package: String,
    pub catalog: Arc<Catalog>,
    pub folds: Option<Installed>,
    pub reactor: Option<Installed>,
    pub uses: Vec<Used>,
}

pub type Fingerprint = Vec<(PathBuf, u64, Option<SystemTime>)>;

#[derive(Default)]
pub struct Loaded {
    pub extensions: Vec<Extension>,
    pub problems: Vec<String>,
}

const MOZAIC_COMMANDS: [&str; 7] = ["build", "ext", "test", "stop", "health", "open", "mcp"];
const SCRATCH: &str = "scratch";
const CARGO: &str = "Cargo.toml";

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

    pub fn same_as(&self, other: &Extension) -> bool {
        self.package == other.package
            && self.version() == other.version()
            && self.manifest == other.manifest
            && self.folds == other.folds
            && self.reactor == other.reactor
    }

    pub fn listed(&self) -> mozaic_catalog::Extension {
        let source = if !self.yours {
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
    let manifest = Manifest::load(&root.join("mozaic.toml"))?;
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

pub fn load(builtins: &Path, yours: &Path, shared: &Path, cache: &Cache) -> anyhow::Result<Loaded> {
    load_for(crate::RELEASE, builtins, yours, shared, cache)
}

fn load_for(
    release: Option<&str>,
    builtins: &Path,
    yours: &Path,
    shared: &Path,
    cache: &Cache,
) -> anyhow::Result<Loaded> {
    let builtin_roots = roots(builtins)?;
    let your_roots = if yours.is_dir() {
        roots(yours)?
    } else {
        Vec::new()
    };
    let wits: Vec<PathBuf> = std::iter::once(shared.to_owned())
        .chain(
            builtin_roots
                .iter()
                .chain(&your_roots)
                .map(|root| root.join("wit"))
                .filter(|wit| wit.is_dir()),
        )
        .collect();
    let wits: Vec<&Path> = wits.iter().map(PathBuf::as_path).collect();
    let kit = Kit::read(shared)?;
    let mut loaded = Loaded {
        extensions: builtin_roots
            .iter()
            .map(|root| {
                load_one(root, &wits, &kit, cache, release, false)
                    .with_context(|| format!("loading the extension in {}", root.display()))
            })
            .collect::<anyhow::Result<_>>()?,
        problems: Vec::new(),
    };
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
        match load_one(root, &wits, &kit, cache, release, true) {
            Ok(extension) => loaded.add_yours(extension),
            Err(error) => loaded.problems.push(format!(
                "your extension in {} didn't load: {}",
                root.display(),
                why(&error)
            )),
        }
    }
    loaded.leave_out_items_without_a_place();
    Ok(loaded)
}

fn outside(manifest: &Path, release: &str) -> Option<OutOfRange> {
    uses::outside_release(&std::fs::read_to_string(manifest).ok()?, release)
}

fn why(error: &anyhow::Error) -> String {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<OutOfRange>())
        .map_or_else(|| format!("{error:#}"), OutOfRange::while_running)
}

impl Loaded {
    pub fn leave_out_items_without_a_place(&mut self) {
        let places: Vec<String> = self
            .extensions
            .iter()
            .flat_map(|extension| {
                extension
                    .contributions
                    .iter()
                    .filter(|(kind, _)| *kind == "place")
                    .filter_map(|(_, table)| {
                        let place: Value = serde_json::from_str(table).ok()?;
                        Some(format!("{}/{}", extension.package, place["id"].as_str()?))
                    })
            })
            .collect();
        for extension in &mut self.extensions {
            let package = extension.package.clone();
            let problems = &mut self.problems;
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
                    problems.push(format!(
                        "{package}'s item is for `{place}`, which no loaded extension offers"
                    ));
                }
                known
            });
        }
    }

    pub fn keep_running(&mut self, before: &[Extension]) {
        for old in before {
            let failed = old.yours
                && old.root.join("mozaic.toml").is_file()
                && !self.extensions.iter().any(|new| new.root == old.root);
            if failed {
                self.extensions.retain(|new| new.package != old.package);
                self.extensions.push(old.clone());
            }
        }
    }

    fn add_yours(&mut self, extension: Extension) {
        let same = |other: &Extension| other.package == extension.package;
        match self.extensions.iter().position(same) {
            Some(at) if !self.extensions[at].yours => {
                self.extensions[at] = Extension {
                    replaces_shipped: true,
                    ..extension
                };
            }
            Some(at) => self.problems.push(format!(
                "{} and {} both hold {}, so only the first loads",
                self.extensions[at].root.display(),
                extension.root.display(),
                extension.package
            )),
            None => self.extensions.push(extension),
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
            ["mozaic.toml", "folds.wasm", "reactor.wasm", BUILDING]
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
        .filter(|path| path.join("mozaic.toml").is_file())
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
    wits: &[&Path],
    kit: &Kit,
    cache: &Cache,
    release: Option<&str>,
    yours: bool,
) -> anyhow::Result<Extension> {
    let manifest = root.join("mozaic.toml");
    if let Some(out) = release.and_then(|release| outside(&manifest, release)) {
        return Err(out.into());
    }
    let manifest = Manifest::load(&manifest)?;
    let wit = WitPackage::load_beside(&package_file(&root.join("wit"))?, wits)?;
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
        yours,
        replaces_shipped: false,
        contributions,
        manifest,
        package,
        catalog: Arc::new(catalog),
        folds,
        reactor,
        uses: wit.uses,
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
        let root = folder.join(name);
        std::fs::create_dir_all(root.join("wit")).unwrap();
        std::fs::write(root.join("mozaic.toml"), manifest).unwrap();
        std::fs::write(
            root.join("wit").join(format!("{name}.wit")),
            format!("package t:{name}@{wit}"),
        )
        .unwrap();
    }

    fn loaded_for(release: Option<&str>, dir: &Path) -> Loaded {
        let (builtins, yours) = (dir.join("builtins"), dir.join("yours"));
        std::fs::create_dir_all(&builtins).unwrap();
        let cache = Cache::new(dir.join("folds"), mozaic_host::engine().unwrap());
        let wit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wit");
        load_for(release, &builtins, &yours, &wit, &cache).unwrap()
    }

    fn packages(loaded: &Loaded) -> Vec<&str> {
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
        let loaded = load(&builtins, &yours, &wit, &cache).unwrap();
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
        let loaded = load(&builtins, &yours, &wit, &cache).unwrap();
        let packages: Vec<&str> = loaded
            .extensions
            .iter()
            .map(|extension| extension.package.as_str())
            .collect();
        assert_eq!(packages, ["t:base", "t:mid", "t:top"]);
        assert!(loaded.extensions.iter().all(|extension| !extension.yours));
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
        let loaded = load(&builtins, &yours, &wit, &cache).unwrap();
        let packages: Vec<(&str, bool)> = loaded
            .extensions
            .iter()
            .map(|extension| (extension.package.as_str(), extension.yours))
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
