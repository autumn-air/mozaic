use std::fmt::Write;

pub const LIMIT: usize = 28_000;

const FACTS: &str = "facts";
const REQUESTS: &str = "requests";
const QUERIES: &str = "queries";
const TYPES: &str = "types";
const MORE: &str = "more";
const LIVE: &str = "live";
const SETTINGS: &str = "settings";
const REACTS: &str = "reacts";
const RUST: &str = "rust";

const SKIPPED_TABLES: [&str; 12] = [
    "settings",
    "not-tools",
    "icon",
    "color",
    "feature",
    "budgets",
    "tool",
    "preset",
    "settings-tab",
    "setting-group",
    "setting-row",
    "setting-also",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Use,
    Import,
    Type,
    Record,
    Enum,
    Variant,
    Flags,
    Func,
    Other,
}

#[derive(Debug, Clone)]
pub struct Member {
    pub text: String,
    pub doc: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub doc: Option<String>,
    pub members: Vec<Member>,
    pub text: String,
    ret: String,
}

impl Item {
    pub fn returns(&self) -> &str {
        &self.ret
    }

    fn new(kind: Kind, doc: Option<String>) -> Self {
        Self {
            kind,
            name: String::new(),
            doc,
            members: Vec::new(),
            text: String::new(),
            ret: String::new(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Wit {
    doc: Option<String>,
    package: String,
    pub interfaces: Vec<(String, Vec<Item>)>,
    pub interface_docs: Vec<String>,
}

impl Wit {
    pub fn items(&self, interface: &str) -> &[Item] {
        self.interfaces
            .iter()
            .find(|(name, _)| name == interface)
            .map_or(&[], |(_, items)| items)
    }

    fn of_kind(&self, interface: &str, kind: &Kind) -> Vec<&Item> {
        self.items(interface)
            .iter()
            .filter(|item| &item.kind == kind)
            .collect()
    }
}

fn without_comment(line: &str) -> &str {
    if line.trim_start().starts_with("///") {
        return line;
    }
    line.find("//").map_or(line, |at| &line[..at])
}

fn doc_of(line: &str) -> Option<&str> {
    line.trim().strip_prefix("///").map(str::trim)
}

fn flat(docs: &[String]) -> Option<String> {
    if docs.is_empty() {
        return None;
    }
    let joined = docs.join(" ");
    Some(joined.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub(crate) fn split_top(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for letter in text.chars() {
        match letter {
            '<' | '(' | '{' => depth += 1,
            '>' | ')' | '}' => depth -= 1,
            _ => {}
        }
        if letter == ',' && depth == 0 {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(letter);
        }
    }
    parts.push(current);
    parts
        .into_iter()
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

fn members_of(lines: &[&str]) -> Vec<Member> {
    let mut members = Vec::new();
    let mut docs: Vec<String> = Vec::new();
    for raw in lines {
        if let Some(doc) = doc_of(raw) {
            docs.push(doc.to_owned());
            continue;
        }
        let code = without_comment(raw).trim();
        if code.is_empty() {
            continue;
        }
        for piece in split_top(code) {
            members.push(Member {
                text: piece,
                doc: flat(&docs),
            });
            docs.clear();
        }
    }
    members
}

fn depth_change(line: &str) -> i32 {
    line.chars().fold(0, |depth, letter| match letter {
        '{' | '(' => depth + 1,
        '}' | ')' => depth - 1,
        _ => depth,
    })
}

fn ends_item(line: &str) -> bool {
    let code = without_comment(line).trim();
    code.ends_with(';') || code.ends_with('}')
}

fn name_of(text: &str) -> (&str, &str) {
    let end = text
        .find(|letter: char| !(letter.is_alphanumeric() || letter == '-' || letter == '_'))
        .unwrap_or(text.len());
    (&text[..end], &text[end..])
}

fn shaped(head: &str) -> Option<(Kind, &str, &str)> {
    let (word, rest) = head.split_once(char::is_whitespace)?;
    let kind = match word {
        "record" => Kind::Record,
        "enum" => Kind::Enum,
        "variant" => Kind::Variant,
        "flags" => Kind::Flags,
        _ => return None,
    };
    let (name, after) = name_of(rest.trim_start());
    let body = after.trim_start().strip_prefix('{')?;
    (!name.is_empty()).then_some((kind, name, body))
}

fn function(code: &str, doc: Option<String>) -> Option<Item> {
    let (name, rest) = name_of(code);
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix("func")?.trim_start();
    let inside = rest.strip_prefix('(')?;
    let mut depth = 1;
    let mut close = None;
    for (at, letter) in inside.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            close = Some(at);
            break;
        }
    }
    let close = close?;
    let after = inside[close + 1..].trim().strip_suffix(';')?.trim();
    let mut item = Item::new(Kind::Func, doc);
    item.name = name.to_owned();
    item.text = split_top(&inside[..close]).join(", ");
    item.ret = after
        .strip_prefix("->")
        .map(|ret| ret.trim().to_owned())
        .unwrap_or_default();
    Some(item)
}

fn parsed(chunk: &[&str], doc: Option<String>) -> Item {
    let head = without_comment(chunk[0]).trim();
    let code = chunk
        .iter()
        .filter(|line| doc_of(line).is_none())
        .map(|line| without_comment(line).trim())
        .collect::<Vec<_>>()
        .join(" ");
    if let Some((kind, name, rest)) = shaped(head) {
        let mut body: Vec<&str> = vec![rest];
        body.extend(&chunk[1..]);
        let text = body.join("\n");
        let cut = text.rfind('}').unwrap_or(text.len());
        let lines: Vec<&str> = text[..cut].lines().collect();
        let mut item = Item::new(kind, doc);
        item.name = name.to_owned();
        item.members = members_of(&lines);
        return item;
    }
    if let Some(rest) = code.strip_prefix("use ") {
        let mut item = Item::new(Kind::Use, doc);
        item.text = rest
            .trim_end_matches(';')
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        return item;
    }
    if let Some(rest) = code.strip_prefix("type ")
        && let Some((name, ty)) = rest.split_once('=')
    {
        let mut item = Item::new(Kind::Type, doc);
        item.name = name.trim().to_owned();
        item.text = ty.trim().trim_end_matches(';').trim().to_owned();
        return item;
    }
    if let Some(item) = function(&code, doc.clone()) {
        return item;
    }
    let mut item = Item::new(
        if code.starts_with("import ") {
            Kind::Import
        } else {
            Kind::Other
        },
        doc,
    );
    item.text = code;
    item
}

pub fn read(text: &str) -> Wit {
    let lines: Vec<&str> = text.lines().collect();
    let mut wit = Wit::default();
    let mut docs: Vec<String> = Vec::new();
    let mut inside: Option<(bool, usize)> = None;
    let mut at = 0;
    while at < lines.len() {
        let raw = lines[at];
        if let Some(doc) = doc_of(raw) {
            docs.push(doc.to_owned());
            at += 1;
            continue;
        }
        let code = without_comment(raw).trim();
        if code.is_empty() {
            at += 1;
            continue;
        }
        if let Some(package) = code.strip_prefix("package ") {
            package
                .trim_end_matches(';')
                .trim()
                .clone_into(&mut wit.package);
            wit.doc = flat(&docs);
            docs.clear();
            at += 1;
            continue;
        }
        if inside.is_none()
            && let Some((is_interface, name)) = opens_block(code)
        {
            if is_interface {
                wit.interfaces.push((name, Vec::new()));
                wit.interface_docs.append(&mut docs);
            }
            inside = Some((is_interface, wit.interfaces.len().saturating_sub(1)));
            docs.clear();
            at += 1;
            continue;
        }
        if code == "}" && inside.is_some() {
            inside = None;
            docs.clear();
            at += 1;
            continue;
        }
        let Some((is_interface, slot)) = inside else {
            at += 1;
            continue;
        };
        let mut chunk = vec![raw];
        let mut depth = depth_change(code);
        while !(depth <= 0 && ends_item(chunk[chunk.len() - 1])) {
            at += 1;
            if at >= lines.len() {
                break;
            }
            chunk.push(lines[at]);
            if doc_of(lines[at]).is_none() {
                depth += depth_change(without_comment(lines[at]).trim());
            }
        }
        at += 1;
        let item = parsed(&chunk, flat(&docs));
        docs.clear();
        if is_interface {
            wit.interfaces[slot].1.push(item);
        }
    }
    wit
}

fn opens_block(code: &str) -> Option<(bool, String)> {
    let (word, rest) = code.split_once(char::is_whitespace)?;
    let is_interface = match word {
        "interface" => true,
        "world" => false,
        _ => return None,
    };
    let (name, after) = name_of(rest.trim_start());
    (after.trim_start().starts_with('{') && !name.is_empty())
        .then(|| (is_interface, name.to_owned()))
}

fn described(doc: Option<&String>) -> String {
    doc.map_or_else(String::new, |doc| format!(" {doc}"))
}

pub fn member_line(member: &Member) -> String {
    format!("- `{}`{}", member.text, described(member.doc.as_ref()))
}

pub fn shape_lines(item: &Item) -> Vec<String> {
    let doc = described(item.doc.as_ref());
    let cases = || {
        item.members
            .iter()
            .map(|member| member.text.as_str())
            .collect::<Vec<_>>()
    };
    if matches!(item.kind, Kind::Enum | Kind::Variant) {
        return vec![format!("- `{}`: {}.{doc}", item.name, cases().join(" | "))];
    }
    if item.members.iter().all(|member| member.doc.is_none()) {
        let inner = cases().join(", ");
        return vec![format!("- `{} {{ {inner} }}`{doc}", item.name)];
    }
    let mut lines = vec![format!("- `{}`{doc}", item.name)];
    for member in &item.members {
        lines.push(format!("  {}", member_line(member)));
    }
    lines
}

fn function_line(item: &Item) -> String {
    let ret = if item.ret.is_empty() {
        String::new()
    } else {
        format!(" -> {}", item.ret)
    };
    format!(
        "- `{}({}){ret}`{}",
        item.name,
        item.text,
        described(item.doc.as_ref())
    )
}

fn json_of(value: &toml::Value) -> String {
    let listed = |items: Vec<String>| items.join(", ");
    match value {
        toml::Value::Array(items) => format!("[{}]", listed(items.iter().map(json_of).collect())),
        toml::Value::Table(table) => format!(
            "{{{}}}",
            listed(
                table
                    .iter()
                    .map(|(key, value)| format!(
                        "{}: {}",
                        serde_json::to_string(key).unwrap_or_default(),
                        json_of(value)
                    ))
                    .collect()
            )
        ),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn setting_lines(wit: &Wit, defaults: &toml::Table) -> Vec<String> {
    let items = wit.items(SETTINGS);
    let record = |name: &str| {
        items
            .iter()
            .find(|item| item.kind == Kind::Record && item.name == name)
    };
    let Some(top) = record(SETTINGS) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    settings_in(items, top, "", Some(defaults), &mut lines);
    lines
}

fn settings_in(
    items: &[Item],
    record: &Item,
    prefix: &str,
    values: Option<&toml::Table>,
    lines: &mut Vec<String>,
) {
    for member in &record.members {
        let Some((key, ty)) = member.text.split_once(':') else {
            continue;
        };
        let (key, ty) = (key.trim(), ty.trim());
        let value = values.and_then(|values| values.get(key));
        if let Some(nested) = items
            .iter()
            .find(|item| item.kind == Kind::Record && item.name == ty)
        {
            let table = value.and_then(toml::Value::as_table);
            settings_in(items, nested, &format!("{prefix}{key}."), table, lines);
            continue;
        }
        let shown = items
            .iter()
            .find(|item| item.kind == Kind::Enum && item.name == ty)
            .map_or_else(
                || ty.to_owned(),
                |item| {
                    let cases: Vec<&str> = item.members.iter().map(|m| m.text.as_str()).collect();
                    cases.join(" | ")
                },
            );
        let default = value.map_or_else(String::new, |value| format!(" = {}", json_of(value)));
        lines.push(format!(
            "- `{prefix}{key}: {shown}{default}`{}",
            described(member.doc.as_ref())
        ));
    }
}

fn pick_keys(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "section" => &["id", "title", "query", "opens"],
        "panel" => &["id", "title", "query"],
        "item" => &["place", "query", "order"],
        "command" => &["id", "label", "request", "choices"],
        "stream-source" | "panel-state" | "marker" => &["query"],
        "input-mode" => &["prefix", "title", "request"],
        "selection-action" => &["label", "request"],
        "shell-command" => &["name", "request"],
        "viewer" => &["title", "types", "request"],
        "layout" => &["arrangement"],
        "launcher" => &["request"],
        "rail-action" => &["id", "title"],
        "stream-menu" => &["source", "request"],
        "window-hook" => &["when", "request"],
        "swept-content" => &["kind"],
        "risk" => &["request", "level"],
        "theme" | "scratch" => &["id", "name"],
        _ => return None,
    })
}

fn table_line(kind: &str, table: &toml::Table) -> String {
    if kind == "place" {
        let text = |key: &str| table.get(key).and_then(toml::Value::as_str).unwrap_or("");
        return format!(
            "- `[[place]] {}` ({}): {}",
            text("id"),
            text("scope"),
            text("description")
        );
    }
    let keys: Vec<&str> = pick_keys(kind).map_or_else(
        || table.keys().take(3).map(String::as_str).collect(),
        <[&str]>::to_vec,
    );
    let parts: Vec<String> = keys
        .iter()
        .filter_map(|key| {
            table
                .get(*key)
                .map(|value| format!("{key} = {}", json_of(value)))
        })
        .collect();
    format!("- `[[{kind}]]` {}", parts.join(", "))
}

pub fn text_of<'a>(table: &'a toml::Table, key: &str) -> Option<&'a str> {
    table.get(key).and_then(toml::Value::as_str)
}

pub fn tables_of<'a>(manifest: &'a toml::Table, kind: &str) -> Vec<&'a toml::Table> {
    manifest
        .get(kind)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
        .collect()
}

fn kinds_in_order(manifest: &str) -> Vec<String> {
    manifest
        .parse::<toml_edit::DocumentMut>()
        .map(|document| document.iter().map(|(kind, _)| kind.to_owned()).collect())
        .unwrap_or_default()
}

fn adds_lines(manifest: &toml::Table, order: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    let tools = tables_of(manifest, "tool");
    if !tools.is_empty() {
        let listed: Vec<String> = tools
            .iter()
            .filter_map(|tool| {
                let name = text_of(tool, "function")?;
                let reads = tool.get("reads").and_then(toml::Value::as_bool) == Some(true);
                Some(if reads {
                    format!("{name} (reads)")
                } else {
                    name.to_owned()
                })
            })
            .collect();
        lines.push(format!("- `[[tool]]` {}", listed.join(", ")));
    }
    for kind in order {
        if SKIPPED_TABLES.contains(&kind.as_str()) {
            continue;
        }
        for table in tables_of(manifest, kind) {
            lines.push(table_line(kind, table));
        }
    }
    let presets: Vec<&str> = tables_of(manifest, "preset")
        .iter()
        .filter_map(|preset| text_of(preset, "id"))
        .collect();
    if !presets.is_empty() {
        lines.push(format!("- `[[preset]]` {}", presets.join(", ")));
    }
    lines
}

fn section(title: &str, lines: Vec<String>) -> String {
    let mut text = format!("### {title}\n\n");
    for line in lines {
        text.push_str(&line);
        text.push('\n');
    }
    text
}

fn use_lines(wit: &Wit) -> Vec<String> {
    let (bare, version) = wit.package.split_once('@').unwrap_or((&wit.package, ""));
    let facts = wit.of_kind("facts", &Kind::Record);
    let requests = wit.of_kind("requests", &Kind::Func);
    let queries = wit.of_kind("queries", &Kind::Func);
    let mut lines = Vec::new();
    if !facts.is_empty() {
        let names: Vec<&str> = facts.iter().map(|fact| fact.name.as_str()).collect();
        lines.push(format!(
            "interface reacts {{ use {bare}/facts@{version}.{{{}}}; }}",
            names.join(", ")
        ));
    }
    let imports: Vec<String> = [
        ("requests", !requests.is_empty()),
        ("queries", !queries.is_empty()),
    ]
    .iter()
    .filter(|(_, any)| *any)
    .map(|(name, _)| format!("import {bare}/{name}@{version};"))
    .collect();
    if !imports.is_empty() {
        lines.push(format!("world uses {{ {} }}", imports.join(" ")));
    }
    lines
}

struct Part {
    key: &'static str,
    text: String,
}

fn parts_of(wit: &Wit, manifest: &toml::Table, order: &[String], rust: bool) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut facts = Vec::new();
    let recorded: Vec<&Item> = wit.of_kind("facts", &Kind::Record);
    if !recorded.is_empty() {
        let lines = recorded.iter().flat_map(|item| shape_lines(item)).collect();
        facts.push(section("Facts it records", lines));
    }
    let live: Vec<&Item> = wit.of_kind(LIVE, &Kind::Record);
    if !live.is_empty() {
        let lines = live.iter().flat_map(|item| shape_lines(item)).collect();
        facts.push(section("Live updates", lines));
    }
    if !facts.is_empty() {
        parts.push(Part {
            key: FACTS,
            text: facts.join("\n"),
        });
    }
    for (key, interface, title) in [
        (REQUESTS, "requests", "Requests: what it does when asked"),
        (QUERIES, "queries", "Queries: what it answers"),
    ] {
        let funcs = wit.of_kind(interface, &Kind::Func);
        if !funcs.is_empty() {
            let lines = funcs.iter().map(|item| function_line(item)).collect();
            parts.push(Part {
                key,
                text: section(title, lines),
            });
        }
    }
    let types: Vec<&Item> = wit
        .items(TYPES)
        .iter()
        .filter(|item| {
            matches!(
                item.kind,
                Kind::Record | Kind::Enum | Kind::Variant | Kind::Flags
            )
        })
        .collect();
    if !types.is_empty() {
        let lines = types.iter().flat_map(|item| shape_lines(item)).collect();
        parts.push(Part {
            key: TYPES,
            text: section("Its types", lines),
        });
    }
    let mut more = Vec::new();
    let heard: Vec<String> = wit
        .of_kind(REACTS, &Kind::Use)
        .iter()
        .map(|item| format!("- `{}`", item.text))
        .collect();
    if !heard.is_empty() {
        more.push(section("What it hears", heard));
    }
    let defaults = manifest
        .get(SETTINGS)
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    let settings = setting_lines(wit, &defaults);
    if !settings.is_empty() {
        more.push(section("Settings", settings));
    }
    let used = use_lines(wit);
    if !used.is_empty() {
        let mut text = String::from(
            "### Use it from yours\n\nName what you hear and ask in your WIT; `world optional` in place of `world uses` does without it when it isn't installed.\n\n```wit\n",
        );
        for line in used {
            text.push_str(&line);
            text.push('\n');
        }
        text.push_str("```\n");
        more.push(text);
    }
    let adds = adds_lines(manifest, order);
    if !adds.is_empty() {
        more.push(section("What its mozaic.toml adds", adds));
    }
    if !more.is_empty() {
        parts.push(Part {
            key: MORE,
            text: more.join("\n"),
        });
    }
    let methods = if rust {
        crate::rust_shapes::lines(wit)
    } else {
        Vec::new()
    };
    if !methods.is_empty() {
        parts.push(Part {
            key: RUST,
            text: section("Rust to write", methods),
        });
    }
    parts
}

pub fn places(manifest: &str) -> usize {
    manifest
        .parse::<toml::Table>()
        .map_or(0, |manifest| tables_of(&manifest, "place").len())
}

pub struct Reading<'a> {
    pub name: &'a str,
    pub pkg: &'a str,
    pub version: &'a str,
    pub folder: &'a str,
    pub wit: &'a str,
    pub manifest: &'a str,
    pub rust: bool,
    pub download: bool,
}

fn header(reading: &Reading, wit: &Wit) -> String {
    let mut text = format!(
        "## {} ({}@{})\n\n",
        reading.name, reading.pkg, reading.version
    );
    if let Some(doc) = &wit.doc {
        let _ = write!(text, "{doc}\n\n");
    }
    let _ = write!(text, "Folder: {}, its WIT in wit/.\n\n", reading.folder);
    if reading.download {
        let _ = write!(
            text,
            "Don't edit its folder. `mozaic ext fork {}` makes a copy to change.\n\n",
            reading.pkg
        );
    }
    text
}

pub fn fitted(text: String) -> String {
    if text.chars().count() <= LIMIT {
        return text;
    }
    let kept: String = text.chars().take(LIMIT).collect();
    let cut = kept.rfind('\n').unwrap_or(kept.len());
    let more = text.chars().count() - kept[..cut].chars().count();
    format!(
        "{}\n\n(Cut here: {more} more characters than one read holds.)\n",
        &kept[..cut]
    )
}

pub fn extension(reading: &Reading, part: Option<&str>) -> Result<String, String> {
    let wit = read(reading.wit);
    let manifest: toml::Table = reading
        .manifest
        .parse()
        .map_err(|error| format!("couldn't read {}'s mozaic.toml: {error}", reading.name))?;
    let parts = parts_of(
        &wit,
        &manifest,
        &kinds_in_order(reading.manifest),
        reading.rust,
    );
    let top = header(reading, &wit);
    if let Some(wanted) = part {
        let Some(found) = parts.iter().find(|each| each.key == wanted) else {
            let known: Vec<&str> = parts.iter().map(|each| each.key).collect();
            return Err(format!(
                "{} has no part {wanted}; its parts are {}",
                reading.name,
                known.join(", ")
            ));
        };
        return Ok(fitted(format!("{top}{}", found.text)));
    }
    let whole = format!(
        "{top}{}",
        parts
            .iter()
            .map(|each| each.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    if whole.chars().count() <= LIMIT {
        return Ok(whole);
    }
    let mut text = format!(
        "{top}All of it is {} characters, more than one read holds. Ask for one part at a time:\n\n",
        whole.chars().count()
    );
    let asked_as = if reading.download {
        reading.pkg
    } else {
        reading.name
    };
    for each in &parts {
        let _ = writeln!(
            text,
            "- `mozaic guide {} {}`: {} characters",
            asked_as,
            each.key,
            each.text.chars().count()
        );
    }
    Ok(text)
}

pub struct Line<'a> {
    pub name: &'a str,
    pub pkg: &'a str,
    pub version: &'a str,
    pub source: Option<&'a str>,
    pub doc: &'a str,
    pub facts: usize,
    pub requests: usize,
    pub queries: usize,
    pub places: usize,
    pub settings: bool,
}

fn counted(count: usize, one: &str, many: &str) -> Option<String> {
    match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        count => Some(format!("{count} {many}")),
    }
}

fn index_line(line: &Line) -> String {
    let mut counts: Vec<String> = [
        counted(line.facts, "fact", "facts"),
        counted(line.requests, "request", "requests"),
        counted(line.queries, "query", "queries"),
        counted(line.places, "place to fill", "places to fill"),
    ]
    .into_iter()
    .flatten()
    .collect();
    if line.settings {
        counts.push("settings".to_owned());
    }
    let source = line.source.map_or_else(String::new, |it| format!(", {it}"));
    let head = format!(
        "- **{}** ({}@{}{source}): {}",
        line.name, line.pkg, line.version, line.doc
    );
    if counts.is_empty() {
        return head;
    }
    let said = counts.join(", ");
    let mut letters = said.chars();
    let first = letters.next().map(|first| first.to_uppercase().to_string());
    format!("{head} {}{}.", first.unwrap_or_default(), letters.as_str())
}

pub struct Where<'a> {
    pub templates: &'a [String],
    pub docs: &'a str,
    pub config: &'a str,
    pub stores: Option<&'a [crate::mozaic_catalog::Store]>,
}

pub fn index(lines: &[Line], at: &Where) -> String {
    let templates = if at.templates.is_empty() {
        String::new()
    } else {
        format!(" Templates: {}.", at.templates.join(", "))
    };
    let count = lines.len();
    let Where { docs, config, .. } = at;
    let mut text = format!(
        "# Building Mozaic extensions

This is `mozaic guide`, made just now from the {count} extensions this Mozaic has loaded. `mozaic guide <name>` prints one of them in full: its facts, requests, queries, types, settings, and what its mozaic.toml adds. `mozaic guide tables` lists what a mozaic.toml can add, `mozaic guide blocks` what an app can draw, and `mozaic guide recipes` how to lay out the pages you'll make most.

## Rule one: build on what's there

Before you make or change an extension, or add a setting, check in this order, and stop at the first that does the job:

1. A setting, a preset, or a command. `mozaic setting` lists every setting with what it takes, and your agent has `mozaic_settings` and `mozaic_change_setting`.
2. An extension below that already does the job. Change that one in your own copy (`mozaic ext customize <name>`), which can then become Make a PR…; for one marked downloaded, `mozaic ext fork <package>` makes the copy. A different way of doing its job is a setting on it, with today's behavior as the default.
3. One in a store, listed under the installed ones below. Tell the person and offer to add it with `mozaic ext add <repo>` instead of building.
4. Only then, a new extension.

Each time, tell the person what you found (the setting and the value you would set, or the extension you would add the feature to), recommend that route, and ask before you change anything. Don't change code or settings, or make a new extension, until they say yes.

## Show a prototype before you build

When the person says yes to a new extension, ask your questions, then show a prototype before you write any code: a sketch whose `kind` is `extension-prototype`, which opens the extension's real places (its panel on the canvas, its app in the rail, its Inbox lines) on stand-in data, each marked Prototype. `mozaic guide recipes extension-prototype` has its shape. The person comments on the places with threads and each comment reaches you; change the file to revise it, and build only when Build it arrives. Build it and Drop it are in each place's Prototype bar and each closes every place; Drop it does not build.

## Making one

Use as little code as the job needs, and stop at the first of these that does it:

- A setting that's already there, such as an installed theme, a key, or a set of values kept with Save as preset… in Settings. No extension.
- A manifest-only extension: `mozaic.toml` and a WIT file with its doc comment, no `Cargo.toml` and nothing to compile. It covers color themes (`[[theme]]`, the `theme` template) and reading more kinds of file as Markdown (`[[viewer]]` with `title` and `types`, and no `request`).
- Code: panels, apps, ⌘P commands, menu items, tools, `mozaic <name>` commands, facts, anything that acts, and settings or presets of its own.

For code:

1. `mozaic ext new <name> --template <template>` makes it in {config}/extensions/<name>/ and builds it.{templates}
2. `mozaic.toml` says what it adds to the window. `wit/<name>.wit` holds its facts, requests, queries, and settings, each with a doc comment. `src/folds.rs` builds state from facts and answers queries, with no files or clock; build a `mozaic_ui` record with the fields you set and `..Default::default()`. `src/reactor.rs` acts: runs programs, reads files, records facts.
3. Mozaic rebuilds it on every save and loads it within seconds. `mozaic test` builds it and runs its tests; `mozaic lint` checks it.
4. A fact is kept forever. Add a new one rather than change one, or run `mozaic ext bump` and write the upcaster.

More: the guide is {docs}/README.md, with walkthrough.md (one built step by step) and reference.md (every detail) beside it.

## Installed now ({count})

"
    );
    for line in lines {
        text.push_str(&index_line(line));
        text.push('\n');
    }
    let installed: Vec<&str> = lines.iter().map(|line| line.name).collect();
    text.push('\n');
    text.push_str(&crate::store::guide_section(at.stores, &installed));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIT: &str = r#"/// Follows each terminal's repo.
package mozaic:git@0.1.0;

interface facts {
  /// A terminal's repo was seen.
  record repo-seen {
    repo: option<repo>,
  }
  /// The branch switched.
  record branch-changed {
    /// Where it is.
    root: string,
    current: string,
  }
}

interface requests {
  /// The branches of the repo.
  branches: func() -> result<list<branch>, string>;
  /// Switch branch.
  switch-branch: func(
    name: string,
    create: bool,
  ) -> result<_, string>;
}

interface queries {
  /// The repo a folder is in.
  current-repo: func() -> option<repo>;
}

interface types {
  /// A repo.
  record repo { root: string, ahead: u32 }
  enum mood { calm, busy }
}

interface settings {
  record settings {
    /// How it looks.
    look: mood,
    /// Limits.
    nest: nested,
    /// Commands it leaves alone.
    quiet: list<string>,
  }
  record nested {
    /// How many.
    count: u8,
  }
  enum mood { calm, busy }
}

interface reacts {
  use mozaic:terminal/facts@0.6.0.{session-started, cwd-changed};
}
"#;

    const MANIFEST: &str = r#"
[settings]
look = "calm"
quiet = ["vim", "less"]

[settings.nest]
count = 3

[[tool]]
function = "branches"
reads = true

[[tool]]
function = "switch-branch"

[[item]]
place = "mozaic:terminal/prompt.where"
query = "current-branch"
order = 30

[[place]]
id = "root"
scope = "file"
description = "The root."

[[command]]
id = "switch"
label = "Switch branch"
"#;

    fn reading<'a>(wit: &'a str, manifest: &'a str) -> Reading<'a> {
        Reading {
            name: "git",
            pkg: "mozaic:git",
            version: "0.1.0",
            folder: "/ext/git",
            wit,
            manifest,
            rust: false,
            download: false,
        }
    }

    #[test]
    fn a_downloads_guide_says_to_fork_it_and_names_its_parts_by_its_package() {
        let wit = long_wit(900);
        let download = Reading {
            pkg: "kim:git",
            folder: "/data/installed/kim-git",
            download: true,
            ..reading(&wit, MANIFEST)
        };
        let whole = extension(&download, None).unwrap();
        assert!(
            whole.contains(
                "Folder: /data/installed/kim-git, its WIT in wit/.\n\nDon't edit its folder. `mozaic ext fork kim:git` makes a copy to change.\n"
            ),
            "{whole}"
        );
        assert!(whole.contains("- `mozaic guide kim:git facts`"), "{whole}");
        let yours = extension(&reading(&wit, MANIFEST), None).unwrap();
        assert!(!yours.contains("ext fork"));
        assert!(yours.contains("- `mozaic guide git facts`"), "{yours}");
    }

    #[test]
    fn rust_to_write_is_a_part_of_an_extension_of_yours_and_not_of_a_shipped_one() {
        let shipped = extension(&reading(WIT, MANIFEST), None).unwrap();
        assert!(!shipped.contains("Rust to write"));
        let yours = Reading {
            rust: true,
            ..reading(WIT, MANIFEST)
        };
        let text = extension(&yours, Some("rust")).unwrap();
        assert!(text.contains("### Rust to write"), "{text}");
        assert!(text.contains("`fn "), "{text}");
    }

    #[test]
    fn an_extension_reads_as_its_facts_requests_queries_types_and_what_it_hears() {
        let text = extension(&reading(WIT, MANIFEST), None).unwrap();
        let expected = [
            "## git (mozaic:git@0.1.0)",
            "Follows each terminal's repo.",
            "Folder: /ext/git, its WIT in wit/.",
            "### Facts it records",
            "- `repo-seen { repo: option<repo> }` A terminal's repo was seen.",
            "- `branch-changed` The branch switched.\n  - `root: string` Where it is.\n  - `current: string`",
            "### Requests: what it does when asked",
            "- `branches() -> result<list<branch>, string>` The branches of the repo.",
            "- `switch-branch(name: string, create: bool) -> result<_, string>` Switch branch.",
            "### Queries: what it answers",
            "- `current-repo() -> option<repo>` The repo a folder is in.",
            "### Its types",
            "- `repo { root: string, ahead: u32 }` A repo.",
            "- `mood`: calm | busy.",
            "### What it hears",
            "- `mozaic:terminal/facts@0.6.0.{session-started, cwd-changed}`",
        ];
        for line in expected {
            assert!(text.contains(line), "missing {line:?} in\n{text}");
        }
    }

    #[test]
    fn settings_show_their_defaults_and_nested_ones_by_their_path() {
        let text = extension(&reading(WIT, MANIFEST), None).unwrap();
        assert!(text.contains("- `look: calm | busy = \"calm\"` How it looks."));
        assert!(text.contains("- `nest.count: u8 = 3` How many."));
    }

    #[test]
    fn it_gives_the_lines_to_hear_it_and_ask_it_from_your_own_wit() {
        let text = extension(&reading(WIT, MANIFEST), None).unwrap();
        assert!(text.contains("```wit\ninterface reacts { use mozaic:git/facts@0.1.0.{repo-seen, branch-changed}; }\nworld uses { import mozaic:git/requests@0.1.0; import mozaic:git/queries@0.1.0; }\n```"));
    }

    #[test]
    fn a_list_setting_shows_its_default_with_a_space_after_each_comma() {
        let text = extension(&reading(WIT, MANIFEST), None).unwrap();
        assert!(
            text.contains(
                "- `quiet: list<string> = [\"vim\", \"less\"]` Commands it leaves alone."
            )
        );
    }

    #[test]
    fn what_its_manifest_adds_is_in_the_files_order() {
        let text = extension(&reading(WIT, MANIFEST), None).unwrap();
        let at = |table: &str| {
            text.find(table)
                .unwrap_or_else(|| panic!("no {table} in\n{text}"))
        };
        assert!(at("- `[[tool]]`") < at("- `[[item]]`"));
        assert!(at("- `[[item]]`") < at("- `[[place]] root`"));
        assert!(at("- `[[place]] root`") < at("- `[[command]]`"));
    }

    #[test]
    fn what_its_manifest_adds_is_one_line_each_with_tools_together() {
        let text = extension(&reading(WIT, MANIFEST), None).unwrap();
        assert!(text.contains("- `[[tool]]` branches (reads), switch-branch"));
        assert!(text.contains("- `[[item]]` place = \"mozaic:terminal/prompt.where\", query = \"current-branch\", order = 30"));
        assert!(text.contains("- `[[place]] root` (file): The root."));
    }

    #[test]
    fn a_part_shows_only_that_part_under_the_header() {
        let text = extension(&reading(WIT, MANIFEST), Some("queries")).unwrap();
        assert!(text.starts_with("## git (mozaic:git@0.1.0)"));
        assert!(text.contains("current-repo"));
        assert!(!text.contains("branches()"));
        let error = extension(&reading(WIT, MANIFEST), Some("nothing")).unwrap_err();
        assert!(error.contains("its parts are facts, requests, queries, types, more"));
    }

    fn long_wit(facts: usize) -> String {
        let mut wit = String::from("/// Big.\npackage acme:big@0.1.0;\n\ninterface facts {\n");
        for number in 0..facts {
            wit.push_str(&format!(
                "  /// Fact number {number} says a good many words about itself so it takes room.\n  record fact-{number} {{ value: string }}\n"
            ));
        }
        wit.push_str("}\n");
        wit
    }

    #[test]
    fn one_too_long_for_a_read_names_its_parts_and_their_sizes_instead() {
        let wit = long_wit(400);
        let text = extension(&reading(&wit, ""), None).unwrap();
        assert!(text.chars().count() < 1_000);
        assert!(text.contains("more than one read holds"));
        assert!(text.contains("- `mozaic guide git facts`: "));
    }

    #[test]
    fn a_part_that_is_itself_too_long_is_cut_at_a_line_with_a_note() {
        let wit = long_wit(900);
        let text = extension(&reading(&wit, ""), Some("facts")).unwrap();
        assert!(text.chars().count() <= LIMIT + 200);
        assert!(text.contains("(Cut here: "));
    }

    #[test]
    fn the_index_has_a_line_for_each_extension_with_what_it_offers() {
        let lines = [
            Line {
                name: "git",
                pkg: "mozaic:git",
                version: "0.1.0",
                source: None,
                doc: "Follows repos.",
                facts: 3,
                requests: 1,
                queries: 2,
                places: 0,
                settings: false,
            },
            Line {
                name: "testing",
                pkg: "me:testing",
                version: "0.1.0",
                source: Some("yours"),
                doc: "Counts.",
                facts: 1,
                requests: 0,
                queries: 0,
                places: 1,
                settings: true,
            },
        ];
        let at = Where {
            templates: &["sidebar-app".to_owned(), "theme".to_owned()],
            docs: "/sdk/docs/extensions",
            config: "/me/.config/mozaic-dev",
            stores: None,
        };
        let text = index(&lines, &at);
        assert!(text.starts_with("# Building Mozaic extensions"));
        assert!(text.contains("from the 2 extensions this Mozaic has loaded"));
        assert!(text.contains("Templates: sidebar-app, theme."));
        assert!(text.contains("/sdk/docs/extensions/README.md"));
        assert!(text.contains("## Installed now (2)"));
        assert!(text.contains(
            "`mozaic guide tables` lists what a mozaic.toml can add, `mozaic guide blocks` what an app can draw, and `mozaic guide recipes` how to lay out the pages you'll make most."
        ));
        assert!(text.contains(
            "- **git** (mozaic:git@0.1.0): Follows repos. 3 facts, 1 request, 2 queries.\n"
        ));
        assert!(text.contains(
            "- **testing** (me:testing@0.1.0, yours): Counts. 1 fact, 1 place to fill, settings.\n"
        ));
    }

    #[test]
    fn the_index_lists_store_entries_after_the_installed_ones_and_says_when_none_was_read() {
        let stores = [crate::mozaic_catalog::Store {
            url: "https://s/a.md".to_owned(),
            entries: vec![crate::mozaic_catalog::StoreEntry {
                name: "pr-watch".to_owned(),
                link: "https://github.com/me/pr-watch".to_owned(),
                summary: "Watches pull requests.".to_owned(),
            }],
            failed: None,
        }];
        let read = Where {
            templates: &[],
            docs: "/d",
            config: "/c",
            stores: Some(&stores),
        };
        let text = index(&[], &read);
        assert!(text.find("## Installed now").unwrap() < text.find("**pr-watch**").unwrap());
        assert!(text.contains("(in the store, not installed): Watches pull requests."));
        let unread = Where {
            stores: None,
            ..read
        };
        assert!(index(&[], &unread).contains("No store has been read yet"));
    }

    #[test]
    fn rule_one_checks_a_setting_then_an_extension_then_the_store_and_asks_first() {
        let at = Where {
            templates: &[],
            docs: "/sdk/docs/extensions",
            config: "/me/.config/mozaic-dev",
            stores: None,
        };
        let text = index(&[], &at);
        let order = [
            "1. A setting, a preset, or a command.",
            "2. An extension below that already does the job.",
            "3. One in a store",
            "4. Only then, a new extension.",
        ];
        let places: Vec<usize> = order.iter().map(|step| text.find(step).unwrap()).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(text.contains("`mozaic setting` lists every setting"));
        assert!(text.contains("or add a setting, check in this order"));
        assert!(text.contains("offer to add it with `mozaic ext add <repo>`"));
        assert!(text.contains("recommend that route, and ask before you change anything"));
    }

    #[test]
    fn making_one_takes_a_setting_then_a_manifest_alone_then_code() {
        let at = Where {
            templates: &[],
            docs: "/sdk/docs/extensions",
            config: "/me/.config/mozaic-dev",
            stores: None,
        };
        let text = index(&[], &at);
        let order = [
            "- A setting that's already there",
            "- A manifest-only extension",
            "- Code:",
        ];
        let places: Vec<usize> = order.iter().map(|step| text.find(step).unwrap()).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(text.contains("no `Cargo.toml` and nothing to compile"));
    }

    #[test]
    fn making_one_names_the_config_folder_this_mozaic_uses() {
        let at = Where {
            templates: &[],
            docs: "/sdk/docs/extensions",
            config: "/me/.config/mozaic-dev",
            stores: None,
        };
        let text = index(&[], &at);
        assert!(
            text.contains("makes it in /me/.config/mozaic-dev/extensions/<name>/ and builds it")
        );
        assert!(!text.contains("~/.config/mozaic"));
    }

    #[test]
    fn after_the_questions_the_guide_says_to_show_a_prototype_and_build_only_on_build_it() {
        let at = Where {
            templates: &[],
            docs: "/sdk/docs/extensions",
            config: "/me/.config/mozaic-dev",
            stores: None,
        };
        let text = index(&[], &at);
        assert!(text.contains("## Show a prototype before you build"));
        assert!(
            text.contains("ask your questions, then show a prototype before you write any code")
        );
        assert!(text.contains("Drop it does not build"));
        assert!(text.contains("build only when Build it arrives"));
        assert!(text.contains("`mozaic guide recipes extension-prototype`"));
    }

    fn shipped() -> Vec<(String, String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut found = Vec::new();
        for entry in std::fs::read_dir(root).unwrap().flatten() {
            let folder = entry.path();
            let (Ok(manifest), Ok(listed)) = (
                std::fs::read_to_string(folder.join("mozaic.toml")),
                std::fs::read_dir(folder.join("wit")),
            ) else {
                continue;
            };
            let mut files: Vec<_> = listed.flatten().map(|file| file.path()).collect();
            files.retain(|file| file.extension().is_some_and(|ext| ext == "wit"));
            files.sort();
            let wit: Vec<String> = files
                .iter()
                .map(|file| std::fs::read_to_string(file).unwrap())
                .collect();
            let name = entry.file_name().to_string_lossy().into_owned();
            found.push((name, wit.join("\n"), manifest));
        }
        found
    }

    #[test]
    fn every_shipped_extension_answers_within_one_read_whole_or_by_part() {
        let all = shipped();
        assert!(all.len() > 10);
        for (name, wit, manifest) in &all {
            let at = reading(wit, manifest);
            let at = Reading { name, ..at };
            let whole = extension(&at, None).unwrap();
            assert!(whole.chars().count() <= LIMIT, "{name} is too long");
            assert!(whole.starts_with(&format!("## {name} (")), "{name}");
            for key in [FACTS, REQUESTS, QUERIES, TYPES, MORE] {
                if let Ok(part) = extension(&at, Some(key)) {
                    assert!(part.chars().count() <= LIMIT + 200, "{name} {key}");
                }
            }
        }
    }

    #[test]
    fn git_reads_as_the_sketch_shows_it() {
        let all = shipped();
        let (_, wit, manifest) = all.iter().find(|(name, ..)| name == "git").unwrap();
        let text = extension(&reading(wit, manifest), None).unwrap();
        assert!(text.contains("- `switch-branch(name: string, create: bool) -> result<_, string>` Switch the terminal's repo to a branch"));
        assert!(text.contains(
            "- `repo { root: string, branch: string, ahead: u32, behind: u32, changed: u32 }`"
        ));
        assert!(text.contains(
            "- `mozaic:terminal/facts@0.6.0.{session-started, cwd-changed, block-finished, session-ended}`"
        ));
        assert!(text.contains("- `[[tool]]` branches (reads), current-repo, switch-branch"));
    }
}
