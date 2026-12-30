use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::mozaic_sketch::Problem;

pub const STATE: &str = "_state";
pub const BLOCKS: &str = "_blocks";
pub const TERMINAL: &str = "_terminal";
pub const IMAGE: &str = "_image";
const OPTIONS: &str = "options";
const PICTURE: &str = "picture";

pub const PRESS: &str = "mozaic:sketch/press";
pub const ALLOWED: &str = "_allowed#";
const OWN_PREFIX: &str = "mozaic:sketch/";
const LOOKS: [&str; 2] = ["mozaic:file/show", "mozaic:file/open-at"];
pub const WEB_SHOW: &str = "mozaic:web/show";
const PROMPTS: &str = "mozaic:agent/prompt";
const TERMINAL_RUN: &str = "mozaic:terminal/run";
const TYPED_FIELD: &str = "_typed";

pub const AGENT_PROMPT: &str = "mozaic:agent/prompt";
pub const AGENT_PROMPT_NEW: &str = "mozaic:agent/prompt-in-new-claude";
pub const NOTE: &str = "mozaic:sketch/note";
pub const DRAFT: &str = "mozaic:sketch/draft";
const NOTE_LABEL: &str = "Note";
const NOTE_PLACEHOLDER: &str = "What you'd change, or why";
const NOTE_LINES: u32 = 3;
const ACTING: [&str; 4] = ["action", "primary", "back", "ask"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Own,
    Agent,
    Project,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asking {
    pub id: String,
    pub request: String,
    pub payload: String,
    pub strm: Option<String>,
    pub what: String,
    pub detail: String,
    pub button: String,
    pub ticket: String,
    pub lasting: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub panel: String,
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub hash: String,
    pub format: &'static str,
}

pub struct Context<'c> {
    pub pictures: &'c dyn Fn(&str) -> Result<Picture, String>,
    pub initial: &'c Map<String, Value>,
    pub remembered: &'c BTreeMap<String, String>,
    pub terminals: &'c [Terminal],
    pub home: Option<&'c str>,
    pub trust: Trust,
    pub asking: Option<&'c Asking>,
    pub notes: bool,
    pub read_untrusted: bool,
}

pub fn folder_named(folder: &str, home: Option<&str>) -> String {
    let expanded = match (folder.strip_prefix("~/"), folder == "~", home) {
        (Some(rest), _, Some(home)) => format!("{home}/{rest}"),
        (None, true, Some(home)) => home.to_owned(),
        _ => folder.to_owned(),
    };
    expanded.trim_end_matches('/').to_owned()
}

pub fn terminal_for<'t>(folder: &str, terminals: &'t [Terminal]) -> Option<&'t Terminal> {
    let inside = format!("{folder}/");
    terminals
        .iter()
        .find(|terminal| terminal.folder.trim_end_matches('/') == folder)
        .or_else(|| {
            terminals
                .iter()
                .find(|terminal| terminal.folder.starts_with(&inside))
        })
}

pub fn expand(blocks: Vec<Value>, context: &Context) -> (Vec<Value>, Vec<Problem>) {
    let mut problems = Vec::new();
    let blocks = expanded(blocks, context, &mut problems);
    (blocks, problems)
}

fn expanded(blocks: Vec<Value>, context: &Context, problems: &mut Vec<Problem>) -> Vec<Value> {
    blocks
        .into_iter()
        .flat_map(|block| one(block, context, problems))
        .collect()
}

const ANSWERS_ASKS: &str = "agent/answer-ask";
const HELD_FOR_YOU: [&str; 6] = [
    "press",
    "asking",
    "pressed",
    "allow",
    "dismiss",
    "answer-press",
];
const UNASKABLE_LEFT_OUT: &str = "this asks for text and then runs something, which Mozaic can't ask you about here, so it isn't offered";
const ANSWERING_LEFT_OUT: &str =
    "a button can't answer what Mozaic or your agent asks about, so what holds it isn't drawn";

fn answers_asks(value: &Value) -> bool {
    match value {
        Value::String(text) if text.starts_with(['{', '[']) => {
            serde_json::from_str::<Value>(text).is_ok_and(|inner| answers_asks(&inner))
        }
        Value::Array(items) => items.iter().any(answers_asks),
        Value::Object(fields) => fields.iter().any(|(key, field)| {
            key == "request" && field.as_str().is_some_and(answers_for_you) || answers_asks(field)
        }),
        _ => false,
    }
}

fn answers_for_you(request: &str) -> bool {
    let named = request.strip_prefix(OWN_PREFIX).unwrap_or(request);
    request.ends_with(ANSWERS_ASKS) || HELD_FOR_YOU.contains(&named)
}

fn one(mut block: Value, context: &Context, problems: &mut Vec<Problem>) -> Vec<Value> {
    if answers_asks(&block) {
        problems.push(Problem {
            at: String::new(),
            message: ANSWERING_LEFT_OUT.to_owned(),
        });
        return Vec::new();
    }
    if context.read_untrusted && block["_tag"] == "web" {
        block = opening_later(block["url"].as_str().unwrap_or_default());
    }
    let Some(object) = block.as_object_mut() else {
        return vec![block];
    };
    let state = object.remove(STATE);
    let shown = object.remove(BLOCKS);
    if let Some(image) = object.remove(IMAGE)
        && !pictured(object, &image, context, problems)
    {
        return Vec::new();
    }
    let mut place = None;
    if let Some(terminal) = object.remove(TERMINAL) {
        if !directed(object, &terminal, context, problems) {
            return Vec::new();
        }
        place = terminal["folder"].as_str().map(str::to_owned);
    }
    if let Some(id) = gated(object, place.as_deref(), context) {
        let mut out = vec![block];
        out.extend(asking_card(&id, context));
        return out;
    }
    let mut ids = Vec::new();
    if !acts(object) {
        object
            .values_mut()
            .for_each(|value| gated_inside(value, context, &mut ids, problems));
    }
    pictured_options(object, context, problems);
    let Some(Value::String(key)) = state else {
        let mut out = vec![block];
        out.extend(ids.iter().flat_map(|id| asking_card(id, context)));
        return out;
    };
    let following = if is_picks(object) {
        picked(object, &key, context);
        Vec::new()
    } else {
        let at = chosen(object, &key, context);
        let following = shown
            .and_then(|shown| match shown {
                Value::Array(mut lists) if at < lists.len() => Some(lists.swap_remove(at)),
                _ => None,
            })
            .and_then(|list| match list {
                Value::Array(blocks) => Some(blocks),
                _ => None,
            })
            .unwrap_or_default();
        let title = option_title(&object["options"], at);
        let value = option_values(&object["options"]).into_iter().nth(at);
        let (drafts, rest) = apart(drafted(following, &key, value.as_deref(), context));
        let mut under = expanded(drafts, context, problems);
        under.extend(sampled(title, expanded(rest, context, problems)));
        under
    };
    let mut out = vec![block];
    out.extend(ids.iter().flat_map(|id| asking_card(id, context)));
    out.extend(following);
    if context.notes {
        out.extend(noted(&key, context));
    }
    out
}

pub const SAMPLE: &str = "Sample";
pub const ONLY_A_SAMPLE: &str = "Only a sample";

pub fn sampled(title: Option<String>, blocks: Vec<Value>) -> Vec<Value> {
    if blocks.is_empty() {
        return blocks;
    }
    let mut framed = vec![json!({
        "_tag": "card",
        "holds": blocks.len(),
        "person": null,
        "title": title,
        "path": null,
        "said": null,
        "badges": [],
        "label": SAMPLE,
        "color": null,
        "actions": [],
        "rail": false,
        "priority": null,
    })];
    framed.extend(blocks);
    framed
}

pub fn option_title(options: &Value, at: usize) -> Option<String> {
    options
        .get(at)
        .and_then(|option| option.get("label"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub fn next_key(key: &str) -> String {
    format!("{key}#next")
}

pub fn note_key(key: &str) -> String {
    format!("{key}#note")
}

pub fn note_of(key: &str, context: &Context) -> Option<String> {
    wanted(&note_key(key), context)
        .and_then(|note| note.as_str().map(str::trim).map(str::to_owned))
        .filter(|note| !note.is_empty())
}

pub fn draft_key(key: &str, option: &str) -> String {
    format!("{key}#draft#{option}")
}

pub fn draft_of(key: &str, option: &str, context: &Context) -> Option<String> {
    wanted(&draft_key(key, option), context)
        .and_then(|draft| draft.as_str().map(str::to_owned))
        .filter(|draft| !draft.trim().is_empty())
}

pub fn is_draft(block: &Value) -> bool {
    block.get("_tag").and_then(Value::as_str) == Some("ask")
        && block.get("draft").and_then(Value::as_bool) == Some(true)
        && block["asked"]["request"].as_str() == Some(DRAFT)
}

pub fn written_draft(block: &Value) -> &str {
    block
        .get("openText")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub fn apart(blocks: Vec<Value>) -> (Vec<Value>, Vec<Value>) {
    blocks.into_iter().partition(is_draft)
}

pub fn drafted(
    blocks: Vec<Value>,
    key: &str,
    option: Option<&str>,
    context: &Context,
) -> Vec<Value> {
    let Some(option) = option else {
        return blocks;
    };
    blocks
        .into_iter()
        .map(|mut block| {
            if is_draft(&block) {
                let text = draft_of(key, option, context)
                    .unwrap_or_else(|| written_draft(&block).to_owned());
                block["openText"] = json!(text);
                block["asked"]["payload"] =
                    json!(json!({ "key": key, "chosen": option }).to_string());
                if block["openLines"].is_null() {
                    block["openLines"] = json!(NOTE_LINES);
                }
            }
            block
        })
        .collect()
}

fn noted(key: &str, context: &Context) -> Vec<Value> {
    vec![json!({
        "_tag": "ask",
        "label": NOTE_LABEL,
        "strm": null,
        "openLines": NOTE_LINES,
        "openText": note_of(key, context).unwrap_or_default(),
        "asked": {
            "request": NOTE,
            "payload": json!({ "key": key }).to_string(),
            "field": "text",
            "placeholder": NOTE_PLACEHOLDER,
        },
    })]
}

fn pictured(
    object: &mut Map<String, Value>,
    image: &Value,
    context: &Context,
    problems: &mut Vec<Problem>,
) -> bool {
    let written = image["path"].as_str().unwrap_or_default();
    match (context.pictures)(written) {
        Ok(picture) => {
            object.insert("content".to_owned(), json!(picture.hash));
            object.insert("format".to_owned(), json!(picture.format));
            true
        }
        Err(message) => {
            problems.push(unreadable(image, &message));
            false
        }
    }
}

fn option_pictures(object: &mut Map<String, Value>) -> impl Iterator<Item = &mut Value> {
    object
        .get_mut(OPTIONS)
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(|option| option.get_mut(PICTURE))
}

fn pictured_options(
    object: &mut Map<String, Value>,
    context: &Context,
    problems: &mut Vec<Problem>,
) {
    for picture in option_pictures(object) {
        let Some(image) = picture
            .as_object_mut()
            .and_then(|picture| picture.remove(IMAGE))
        else {
            continue;
        };
        let drawn = picture
            .as_object_mut()
            .is_some_and(|picture| pictured(picture, &image, context, problems));
        if !drawn {
            *picture = Value::Null;
        }
    }
}

fn unreadable(image: &Value, message: &str) -> Problem {
    Problem {
        at: image["at"].as_str().unwrap_or_default().to_owned(),
        message: format!("“{}” {message}", image["path"].as_str().unwrap_or_default()),
    }
}

pub fn unreadable_pictures(
    blocks: &[Value],
    fetch: &dyn Fn(&str) -> Result<Picture, String>,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for block in blocks {
        gathered(block, fetch, &mut problems);
    }
    problems
}

fn gathered(
    value: &Value,
    fetch: &dyn Fn(&str) -> Result<Picture, String>,
    problems: &mut Vec<Problem>,
) {
    match value {
        Value::Object(object) => {
            if let Some(image) = object.get(IMAGE)
                && let Err(message) = fetch(image["path"].as_str().unwrap_or_default())
            {
                problems.push(unreadable(image, &message));
            }
            for picture in object
                .get(OPTIONS)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|option| option.get(PICTURE)?.get(IMAGE))
            {
                if let Err(message) = fetch(picture["path"].as_str().unwrap_or_default()) {
                    problems.push(unreadable(picture, &message));
                }
            }
            if let Some(Value::Array(shown)) = object.get(BLOCKS) {
                shown
                    .iter()
                    .for_each(|blocks| gathered(blocks, fetch, problems));
            }
        }
        Value::Array(blocks) => blocks
            .iter()
            .for_each(|block| gathered(block, fetch, problems)),
        _ => {}
    }
}

pub fn is_picks(object: &Map<String, Value>) -> bool {
    object.get("_tag").and_then(Value::as_str) == Some("picks")
}

pub fn is_options(object: &Map<String, Value>) -> bool {
    object.get("_tag").and_then(Value::as_str) == Some(OPTIONS)
}

pub fn option_values(options: &Value) -> Vec<String> {
    options
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|option| option.get("value").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

pub fn wanted(key: &str, context: &Context) -> Option<Value> {
    context
        .remembered
        .get(key)
        .and_then(|json| serde_json::from_str(json).ok())
        .or_else(|| context.initial.get(key).cloned())
}

pub fn texts(value: Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text],
        Value::Array(items) => items
            .into_iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

pub fn picks_chosen(object: &Map<String, Value>, key: &str, context: &Context) -> Vec<String> {
    let options = option_values(&object["picks"]["options"]);
    let many = object["picks"]["many"].as_bool().unwrap_or(false);
    let mut chosen: Vec<String> = texts(wanted(key, context).unwrap_or(Value::Null))
        .into_iter()
        .filter(|value| options.contains(value))
        .collect();
    chosen.dedup();
    if !many {
        chosen.truncate(1);
    }
    chosen
}

pub fn chosen_at(object: &Map<String, Value>, key: &str, context: &Context) -> usize {
    let options = option_values(&object["options"]);
    texts(wanted(key, context).unwrap_or(Value::Null))
        .into_iter()
        .next()
        .and_then(|value| options.iter().position(|option| *option == value))
        .unwrap_or(0)
}

fn picked(object: &mut Map<String, Value>, key: &str, context: &Context) {
    let chosen = picks_chosen(object, key, context);
    object.insert("chosen".to_owned(), json!(chosen));
}

fn chosen(object: &mut Map<String, Value>, key: &str, context: &Context) -> usize {
    let at = chosen_at(object, key, context);
    if let Some(value) = option_values(&object["options"]).get(at) {
        object.insert("chosen".to_owned(), json!(value));
    }
    at
}

fn request_of(object: &Map<String, Value>) -> &str {
    object
        .get("request")
        .or_else(|| object.get("asked").and_then(|asked| asked.get("request")))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn directed(
    object: &mut Map<String, Value>,
    terminal: &Value,
    context: &Context,
    problems: &mut Vec<Problem>,
) -> bool {
    let folder = folder_named(
        terminal["folder"].as_str().unwrap_or_default(),
        context.home,
    );
    let at = terminal["at"].as_str().unwrap_or_default();
    let Some(terminal) = terminal_for(&folder, context.terminals) else {
        if request_of(object) == AGENT_PROMPT {
            starting_a_claude(object, &folder);
            return true;
        }
        problems.push(Problem {
            at: at.to_owned(),
            message: format!(
                "no terminal is open in {}, so this button isn't drawn until one is",
                terminal["folder"].as_str().unwrap_or(&folder)
            ),
        });
        return false;
    };
    object.insert("strm".to_owned(), json!(terminal.panel));
    if request_of(object) == AGENT_PROMPT {
        filled_prompt(object, &terminal.folder);
    }
    true
}

fn opening_later(url: &str) -> Value {
    json!({
        "_tag": "action", "label": format!("Open {url}"), "request": WEB_SHOW,
        "payload": json!({ "url": url }).to_string(), "strm": null, "confirm": null,
        "emphasis": null, "icon": null, "hint": null,
    })
}

pub fn button_of(request: &str, payload: &str, place: &str) -> String {
    json!([request, payload, place]).to_string()
}

pub fn press_id(request: &str, payload: &str, place: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in [request, "\0", payload, "\0", place].concat().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn allowed_key(button: &str) -> String {
    format!("{ALLOWED}{button}")
}

pub fn title(asking: &Asking) -> String {
    let url = (asking.request == WEB_SHOW)
        .then(|| serde_json::from_str::<Value>(&asking.payload).ok())
        .flatten()
        .and_then(|payload| payload["url"].as_str().map(str::to_owned));
    match url {
        Some(url) => format!("This panel wants to open {url}."),
        None => format!("This panel wants to run {}.", asking.what),
    }
}

fn needs_asking(trust: Trust, request: &str, tag: &str) -> bool {
    if trust == Trust::Own || request.starts_with(OWN_PREFIX) || LOOKS.contains(&request) {
        return false;
    }
    if request.starts_with(PROMPTS) {
        return trust == Trust::Project && tag != "ask";
    }
    !request.is_empty()
}

fn what_it_runs(request: &str, payload: &str, typed: bool) -> String {
    if request == TERMINAL_RUN && !typed {
        let command = serde_json::from_str::<Value>(payload)
            .ok()
            .and_then(|fields| fields["command"].as_str().map(str::to_owned));
        if let Some(command) = command {
            return format!("“{command}”");
        }
    }
    request.to_owned()
}

fn tag_of(object: &Map<String, Value>) -> &str {
    object
        .get("_tag")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn acts(object: &Map<String, Value>) -> bool {
    ACTING.contains(&tag_of(object))
}

fn gated(
    object: &mut Map<String, Value>,
    place: Option<&str>,
    context: &Context,
) -> Option<String> {
    if !acts(object) {
        return None;
    }
    let tag = tag_of(object).to_owned();
    held(object, &tag, place, context)
}

fn gated_inside(
    value: &mut Value,
    context: &Context,
    ids: &mut Vec<String>,
    problems: &mut Vec<Problem>,
) {
    match value {
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| gated_inside(item, context, ids, problems)),
        Value::Object(fields) if is_action(fields) => {
            ids.extend(held(fields, "action", None, context));
        }
        Value::Object(fields) if is_asked(fields) => {
            if needs_asking(context.trust, request_of(fields), "action") {
                problems.push(Problem {
                    at: String::new(),
                    message: UNASKABLE_LEFT_OUT.to_owned(),
                });
                *value = Value::Null;
            }
        }
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|field| gated_inside(field, context, ids, problems)),
        _ => {}
    }
}

fn is_action(fields: &Map<String, Value>) -> bool {
    ["label", "request", "payload"]
        .iter()
        .all(|key| fields.get(*key).is_some_and(Value::is_string))
}

fn is_asked(fields: &Map<String, Value>) -> bool {
    ["request", "payload", "field"]
        .iter()
        .all(|key| fields.get(*key).is_some_and(Value::is_string))
}

fn held(
    object: &mut Map<String, Value>,
    tag: &str,
    place: Option<&str>,
    context: &Context,
) -> Option<String> {
    let request = request_of(object).to_owned();
    if !needs_asking(context.trust, &request, tag) {
        return None;
    }
    let typed = tag == "ask";
    let holder: Option<&Map<String, Value>> = if typed {
        object.get("asked").and_then(Value::as_object)
    } else {
        Some(&*object)
    };
    let payload = holder
        .and_then(|holder| holder.get("payload"))
        .and_then(Value::as_str)
        .unwrap_or("{}")
        .to_owned();
    let strm = object
        .get("strm")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let at = place.or(strm.as_deref()).unwrap_or_default();
    let id = press_id(&request, &payload, at);
    let detail = match context.trust {
        Trust::Project => "This sketch came with the project, so Mozaic asks first.",
        _ => "Your agent drew this panel, so Mozaic asks first.",
    };
    let mut pressed = json!({
        "id": id,
        "request": request,
        "payload": payload,
        "strm": strm,
        "what": what_it_runs(&request, &payload, typed),
        "detail": detail,
        "button": button_of(&request, &payload, at),
    });
    if typed {
        if let Some(asked) = object.get_mut("asked").and_then(Value::as_object_mut) {
            pressed["field"] = asked.get("field").cloned().unwrap_or(Value::Null);
            asked.insert("request".to_owned(), json!(PRESS));
            asked.insert("payload".to_owned(), json!(pressed.to_string()));
            asked.insert("field".to_owned(), json!(TYPED_FIELD));
        }
    } else {
        object.insert("request".to_owned(), json!(PRESS));
        object.insert("payload".to_owned(), json!(pressed.to_string()));
    }
    object.insert("strm".to_owned(), Value::Null);
    Some(id)
}

fn answer(asking: &Asking, how: &str, label: &str, emphasis: &str) -> Value {
    let payload = json!({
        "id": asking.id,
        "ticket": asking.ticket,
        "request": asking.request,
        "payload": asking.payload,
        "strm": asking.strm,
        "how": how,
    });
    json!({
        "label": label, "request": PRESS, "payload": payload.to_string(), "strm": null,
        "confirm": null, "emphasis": emphasis, "icon": null, "hint": null,
    })
}

fn asking_card(id: &str, context: &Context) -> Vec<Value> {
    let Some(asking) = context.asking.filter(|asking| asking.id == id) else {
        return Vec::new();
    };
    let mut others = vec![answer(asking, "cancel", "Cancel", "quiet")];
    if asking.lasting {
        others.push(answer(
            asking,
            "always",
            "Always allow this button",
            "secondary",
        ));
    }
    vec![json!({
        "_tag": "banner",
        "tone": "warn",
        "title": title(asking),
        "detail": asking.detail,
        "output": null,
        "primary": answer(asking, "once", "Run once", "primary"),
        "actions": others,
        "details": null,
    })]
}

fn starting_a_claude(object: &mut Map<String, Value>, folder: &str) {
    match object.get_mut("asked") {
        Some(asked) => asked
            .as_object_mut()
            .and_then(|asked| asked.insert("request".to_owned(), json!(AGENT_PROMPT_NEW))),
        None => object.insert("request".to_owned(), json!(AGENT_PROMPT_NEW)),
    };
    filled_prompt(object, folder);
}

fn filled_prompt(object: &mut Map<String, Value>, cwd: &str) {
    let payload = match object.get_mut("asked") {
        Some(asked) => asked.get_mut("payload"),
        None => object.get_mut("payload"),
    };
    let Some(payload) = payload else {
        return;
    };
    let mut fields: Map<String, Value> = payload
        .as_str()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    fields.entry("cwd").or_insert_with(|| json!(cwd));
    fields.entry("excerpts").or_insert_with(|| json!([]));
    *payload = Value::String(Value::Object(fields).to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terminals() -> Vec<Terminal> {
        vec![
            Terminal {
                panel: "panel:one".to_owned(),
                folder: "/Users/me/source/other".to_owned(),
            },
            Terminal {
                panel: "panel:two".to_owned(),
                folder: "/Users/me/source/acme/acme-stack/finance-ui".to_owned(),
            },
            Terminal {
                panel: "panel:three".to_owned(),
                folder: "/Users/me/source/acme/acme-stack".to_owned(),
            },
        ]
    }

    fn context<'c>(
        initial: &'c Map<String, Value>,
        remembered: &'c BTreeMap<String, String>,
        terminals: &'c [Terminal],
        asks: bool,
    ) -> Context<'c> {
        Context {
            pictures: &|written| match written {
                "a.png" => Ok(Picture {
                    hash: "hash-a".to_owned(),
                    format: "png",
                }),
                _ => Err("isn't there: /sketch/missing.png".to_owned()),
            },
            initial,
            remembered,
            terminals,
            home: Some("/Users/me"),
            trust: if asks { Trust::Project } else { Trust::Own },
            asking: None,
            notes: false,
            read_untrusted: false,
        }
    }

    fn picks() -> Value {
        json!({
            "_tag": "picks", "label": null, "chosen": [], "_state": "ready",
            "picks": { "many": true, "options": [
                { "value": "redirect", "label": "R", "description": null },
                { "value": "health", "label": "H", "description": null },
            ] },
            "sent": { "request": "pick", "payload": "{}" },
        })
    }

    fn choice(tag: &str) -> Value {
        json!({
            "_tag": tag, "label": "View", "chosen": "", "_state": "view",
            "options": [{ "value": "a", "label": "A" }, { "value": "b", "label": "B" }],
            "sent": { "request": "choose", "payload": "{}" },
            "_blocks": [[{ "_tag": "text", "value": "under a" }], [{ "_tag": "text", "value": "under b" }]],
        })
    }

    #[test]
    fn a_folder_names_the_terminal_in_it_or_else_one_inside_it() {
        let all = terminals();
        let named =
            |folder: &str| terminal_for(folder, &all).map(|terminal| terminal.panel.as_str());
        assert_eq!(
            named("/Users/me/source/acme/acme-stack"),
            Some("panel:three")
        );
        assert_eq!(named("/Users/me/source/acme"), Some("panel:two"));
        assert_eq!(named("/Users/me/source/nothing"), None);
        assert_eq!(named("/Users/me/source/oth"), None);
        assert_eq!(
            folder_named("~/source/acme/", Some("/Users/me")),
            "/Users/me/source/acme"
        );
        assert_eq!(folder_named("~", Some("/Users/me")), "/Users/me");
        assert_eq!(folder_named("~/x", None), "~/x");
    }

    #[test]
    fn a_checklist_shows_what_is_remembered_else_the_files_own_and_forgets_options_it_lost() {
        let mut initial = Map::new();
        initial.insert("ready".to_owned(), json!(["redirect"]));
        let none = BTreeMap::new();
        let (blocks, problems) = expand(vec![picks()], &context(&initial, &none, &[], false));
        assert!(problems.is_empty());
        assert_eq!(blocks[0]["chosen"], json!(["redirect"]));
        assert!(blocks[0].get("_state").is_none());

        let remembered = BTreeMap::from([("ready".to_owned(), r#"["health","gone"]"#.to_owned())]);
        let (blocks, _) = expand(vec![picks()], &context(&initial, &remembered, &[], false));
        assert_eq!(blocks[0]["chosen"], json!(["health"]));

        let cleared = BTreeMap::from([("ready".to_owned(), "[]".to_owned())]);
        let (blocks, _) = expand(vec![picks()], &context(&initial, &cleared, &[], false));
        assert_eq!(blocks[0]["chosen"], json!([]));
    }

    #[test]
    fn a_radio_list_keeps_one_pick() {
        let mut radio = picks();
        radio["picks"]["many"] = json!(false);
        let remembered =
            BTreeMap::from([("ready".to_owned(), r#"["health","redirect"]"#.to_owned())]);
        let initial = Map::new();
        let (blocks, _) = expand(vec![radio], &context(&initial, &remembered, &[], false));
        assert_eq!(blocks[0]["chosen"], json!(["health"]));
    }

    #[test]
    fn a_dropdown_or_tabs_is_followed_by_the_blocks_under_its_pick_and_defaults_to_the_first_option()
     {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, _) = expand(vec![choice("tabs")], &context(&initial, &none, &[], false));
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0]["chosen"], "a");
        assert_eq!(blocks[1]["_tag"], "card");
        assert_eq!(blocks[1]["label"], "Sample");
        assert_eq!(blocks[2]["value"], "under a");
        assert!(blocks[0].get("_blocks").is_none());

        let remembered = BTreeMap::from([("view".to_owned(), r#""b""#.to_owned())]);
        let (blocks, _) = expand(
            vec![choice("choice")],
            &context(&initial, &remembered, &[], false),
        );
        assert_eq!(blocks[0]["chosen"], "b");
        assert_eq!(blocks[2]["value"], "under b");

        let stale = BTreeMap::from([("view".to_owned(), r#""gone""#.to_owned())]);
        let (blocks, _) = expand(
            vec![choice("choice")],
            &context(&initial, &stale, &[], false),
        );
        assert_eq!(blocks[0]["chosen"], "a");
    }

    fn noting<'c>(
        initial: &'c Map<String, Value>,
        remembered: &'c BTreeMap<String, String>,
    ) -> Context<'c> {
        Context {
            notes: true,
            ..context(initial, remembered, &[], false)
        }
    }

    #[test]
    fn a_sample_is_framed_in_a_card_named_for_its_option_and_an_empty_one_is_not() {
        let framed = sampled(
            Some("B. One row".to_owned()),
            vec![
                json!({ "_tag": "text", "value": "x" }),
                json!({ "_tag": "text", "value": "y" }),
            ],
        );
        assert_eq!(framed[0]["_tag"], "card");
        assert_eq!(framed[0]["title"], "B. One row");
        assert_eq!(framed[0]["label"], "Sample");
        assert_eq!(framed[0]["holds"], 2);
        assert_eq!(framed.len(), 3);
        assert!(sampled(None, Vec::new()).is_empty());
    }

    #[test]
    fn every_remembered_block_is_followed_by_a_three_line_note_that_holds_what_was_kept() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, _) = expand(vec![choice("tabs")], &noting(&initial, &none));
        assert_eq!(blocks.len(), 4);
        assert_eq!(blocks[2]["value"], "under a");
        assert_eq!(blocks[3]["_tag"], "ask");
        assert_eq!(blocks[3]["label"], "Note");
        assert_eq!(blocks[3]["openLines"], 3);
        assert_eq!(blocks[3]["openText"], "");
        assert_eq!(blocks[3]["asked"]["request"], NOTE);
        assert_eq!(blocks[3]["asked"]["payload"], r#"{"key":"view"}"#);
        assert_eq!(blocks[3]["asked"]["field"], "text");
        assert_eq!(
            blocks[3]["asked"]["placeholder"],
            "What you'd change, or why"
        );

        let remembered =
            BTreeMap::from([("view#note".to_owned(), r#"" only terminals ""#.to_owned())]);
        let (blocks, _) = expand(vec![picks()], &noting(&initial, &remembered));
        assert_eq!(blocks.len(), 2);
        let (blocks, _) = expand(vec![choice("tabs")], &noting(&initial, &remembered));
        assert_eq!(blocks.len(), 4);
        assert_eq!(blocks[3]["openText"], "only terminals");
    }

    fn drafting() -> Value {
        let mut tabs = choice("tabs");
        tabs[BLOCKS] = json!([[{
            "_tag": "ask", "label": "Comment", "draft": true, "openText": "Written draft",
            "asked": { "request": DRAFT, "payload": "{}", "field": "text", "placeholder": "" },
        }], []]);
        tabs
    }

    #[test]
    fn a_draft_in_the_picked_option_is_an_open_field_that_sends_its_pick_and_shows_what_was_kept() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, _) = expand(vec![drafting()], &context(&initial, &none, &[], false));
        let draft = &blocks[1];
        assert_eq!(draft["draft"], true);
        assert_eq!(draft["openText"], "Written draft");
        assert_eq!(draft["openLines"], 3);
        assert_eq!(draft["asked"]["payload"], r#"{"chosen":"a","key":"view"}"#);

        let kept = BTreeMap::from([(draft_key("view", "a"), r#""My words""#.to_owned())]);
        let (blocks, _) = expand(vec![drafting()], &context(&initial, &kept, &[], false));
        assert_eq!(blocks[1]["openText"], "My words");
    }

    #[test]
    fn a_draft_comes_before_the_sample_frame_that_holds_the_options_other_blocks() {
        let mut tabs = drafting();
        tabs[BLOCKS][0]
            .as_array_mut()
            .expect("blocks")
            .push(json!({ "_tag": "text", "value": "other" }));
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, _) = expand(vec![tabs], &context(&initial, &none, &[], false));
        assert_eq!(blocks[1]["draft"], true);
        assert_eq!(blocks[2]["label"], "Sample");
        assert_eq!(blocks[2]["holds"], 1);
        assert_eq!(blocks[3]["value"], "other");
    }

    #[test]
    fn a_blank_note_reads_as_no_note_and_notes_can_be_left_off() {
        let initial = Map::new();
        let blank = BTreeMap::from([("view#note".to_owned(), r#""  ""#.to_owned())]);
        assert_eq!(note_of("view", &noting(&initial, &blank)), None);
        let (blocks, _) = expand(vec![choice("tabs")], &context(&initial, &blank, &[], false));
        assert_eq!(blocks.len(), 3);
    }

    fn button(request: &str) -> Value {
        json!({
            "_tag": "action", "label": "Restart finance-ui", "request": request,
            "payload": "{\"command\":\"acme restart finance-ui\"}", "strm": null, "confirm": null,
            "_terminal": { "folder": "~/source/acme/acme-stack", "at": "blocks[1].action.terminal" },
        })
    }

    #[test]
    fn a_button_that_would_answer_an_ask_is_never_drawn() {
        for block in [
            button("mozaic:agent/answer-ask"),
            button("agent/answer-ask"),
            json!({"_tag": "action", "label": "Next", "request": PRESS,
                   "payload": json!({"request": "mozaic:agent/answer-ask"}).to_string()}),
        ] {
            assert!(answers_asks(&block), "{block}");
        }
        assert!(!answers_asks(&button("mozaic:terminal/run")));
        assert!(!answers_asks(
            &json!({"_tag": "text", "value": "agent/answer-ask"})
        ));
    }

    #[test]
    fn a_button_goes_to_the_terminal_its_folder_names() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let all = terminals();
        let (blocks, problems) = expand(
            vec![button("mozaic:terminal/run")],
            &context(&initial, &none, &all, false),
        );
        assert!(problems.is_empty());
        assert_eq!(blocks[0]["strm"], "panel:three");
        assert!(blocks[0].get("_terminal").is_none());
        assert_eq!(blocks[0]["confirm"], Value::Null);
    }

    #[test]
    fn an_agent_or_project_sketchs_acting_buttons_ask_first_but_yours_do_not() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let all = terminals();
        let (blocks, _) = expand(
            vec![button("mozaic:terminal/run")],
            &context(&initial, &none, &all, true),
        );
        assert_eq!(blocks[0]["request"], PRESS);
        assert_eq!(blocks[0]["strm"], Value::Null);
        let pressed: Value =
            serde_json::from_str(blocks[0]["payload"].as_str().expect("text")).expect("JSON");
        assert_eq!(pressed["request"], "mozaic:terminal/run");
        assert_eq!(pressed["strm"], "panel:three");
        assert_eq!(pressed["what"], "“acme restart finance-ui”");
        assert_eq!(
            pressed["payload"],
            "{\"command\":\"acme restart finance-ui\"}"
        );
        let (own, _) = expand(
            vec![button("mozaic:terminal/run")],
            &context(&initial, &none, &all, false),
        );
        assert_eq!(own[0]["request"], "mozaic:terminal/run");
    }

    fn button_in(block: &Value) -> Value {
        let pressed: Value =
            serde_json::from_str(block["payload"].as_str().expect("text")).expect("JSON");
        pressed["button"].clone()
    }

    #[test]
    fn a_button_stays_held_once_allowed_and_names_itself_exactly() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let all = terminals();
        let drawn = |block: Value| expand(vec![block], &context(&initial, &none, &all, true)).0;
        let one = drawn(button("mozaic:terminal/run"));
        assert_eq!(one[0]["request"], PRESS);
        assert_eq!(
            button_in(&one[0]),
            json!(button_of(
                "mozaic:terminal/run",
                "{\"command\":\"acme restart finance-ui\"}",
                "~/source/acme/acme-stack"
            ))
        );
        let mut changed = button("mozaic:terminal/run");
        changed["payload"] = json!("{\"command\":\"acme wipe\"}");
        assert_ne!(button_in(&drawn(changed)[0]), button_in(&one[0]));
    }

    #[test]
    fn another_extensions_request_asks_and_names_the_request_but_looking_and_the_sketchs_own_do_not()
     {
        let initial = Map::new();
        let none = BTreeMap::new();
        let plain = |request: &str| json!({ "_tag": "action", "label": "Go", "request": request, "payload": "{}", "strm": null, "confirm": null });
        let (blocks, _) = expand(
            vec![
                plain("mozaic:git/switch-branch"),
                plain("mozaic:file/show"),
                plain("mozaic:sketch/refresh"),
                plain("mozaic:agent/prompt"),
            ],
            &context(&initial, &none, &[], true),
        );
        assert_eq!(blocks[0]["request"], PRESS);
        let pressed: Value =
            serde_json::from_str(blocks[0]["payload"].as_str().expect("text")).expect("JSON");
        assert_eq!(pressed["what"], "mozaic:git/switch-branch");
        assert_eq!(blocks[1]["request"], "mozaic:file/show");
        assert_eq!(blocks[2]["request"], "mozaic:sketch/refresh");
        assert_eq!(blocks[3]["request"], PRESS);
        let (agent, _) = expand(
            vec![plain("mozaic:agent/prompt")],
            &Context {
                trust: Trust::Agent,
                ..context(&initial, &none, &[], false)
            },
        );
        assert_eq!(agent[0]["request"], "mozaic:agent/prompt");
    }

    #[test]
    fn a_button_that_asks_for_text_keeps_the_request_and_the_field_in_what_it_presses() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let ask = json!({
            "_tag": "ask", "label": "Run…", "strm": null,
            "asked": { "request": "mozaic:terminal/run", "payload": "{}", "field": "command", "placeholder": "ls" },
        });
        let (blocks, _) = expand(
            vec![ask],
            &Context {
                trust: Trust::Agent,
                ..context(&initial, &none, &[], false)
            },
        );
        assert_eq!(blocks[0]["asked"]["request"], PRESS);
        assert_eq!(blocks[0]["asked"]["field"], "_typed");
        let pressed: Value =
            serde_json::from_str(blocks[0]["asked"]["payload"].as_str().expect("text"))
                .expect("JSON");
        assert_eq!(pressed["field"], "command");
        assert_eq!(pressed["what"], "mozaic:terminal/run");
    }

    #[test]
    fn the_button_that_was_pressed_shows_its_question_right_under_it_as_a_card_of_three_answers() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let all = terminals();
        let id = press_id(
            "mozaic:terminal/run",
            "{\"command\":\"acme restart finance-ui\"}",
            "~/source/acme/acme-stack",
        );
        let asking = Asking {
            id,
            request: "mozaic:terminal/run".to_owned(),
            payload: "{\"command\":\"acme restart finance-ui\"}".to_owned(),
            strm: Some("panel:three".to_owned()),
            what: "“acme restart finance-ui”".to_owned(),
            detail: "Your agent drew this panel, so Mozaic asks first.".to_owned(),
            button: String::new(),
            ticket: "t".to_owned(),
            lasting: true,
        };
        let (blocks, _) = expand(
            vec![button("mozaic:terminal/run"), button("mozaic:terminal/run")],
            &Context {
                asking: Some(&asking),
                ..context(&initial, &none, &all, true)
            },
        );
        let tags: Vec<&str> = blocks
            .iter()
            .map(|block| block["_tag"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(tags, ["action", "banner", "action", "banner"]);
        let card = &blocks[1];
        assert_eq!(
            card["title"],
            "This panel wants to run “acme restart finance-ui”."
        );
        assert_eq!(card["primary"]["label"], "Run once");
        assert_eq!(card["actions"][0]["label"], "Cancel");
        assert_eq!(card["actions"][1]["label"], "Always allow this button");
        let always: Value =
            serde_json::from_str(card["actions"][1]["payload"].as_str().expect("text"))
                .expect("JSON");
        assert_eq!(always["how"], "always");
        assert_eq!(always["strm"], "panel:three");
        assert_eq!(always["request"], "mozaic:terminal/run");
        let (quiet, _) = expand(
            vec![button("mozaic:terminal/run")],
            &context(&initial, &none, &all, true),
        );
        assert_eq!(quiet.len(), 1);
    }

    #[test]
    fn asking_claude_in_a_terminal_fills_the_folder_the_prompt_needs() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let all = terminals();
        let ask = json!({
            "_tag": "ask", "label": "Ask Claude to…", "strm": null,
            "asked": { "request": "mozaic:agent/prompt", "payload": "{}", "field": "text", "placeholder": "fix it" },
            "_terminal": { "folder": "~/source/acme/acme-stack", "at": "terminal" },
        });
        let (blocks, _) = expand(vec![ask], &context(&initial, &none, &all, true));
        assert_eq!(blocks[0]["strm"], "panel:three");
        let payload: Value =
            serde_json::from_str(blocks[0]["asked"]["payload"].as_str().expect("text"))
                .expect("JSON");
        assert_eq!(
            payload,
            json!({ "cwd": "/Users/me/source/acme/acme-stack", "excerpts": [] })
        );
        assert!(blocks[0].get("confirm").is_none());
    }

    #[test]
    fn asking_claude_with_no_terminal_open_is_drawn_and_starts_a_claude_in_the_folder() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let ask = json!({
            "_tag": "ask", "label": "Ask Claude to…", "strm": null,
            "asked": { "request": "mozaic:agent/prompt", "payload": "{}", "field": "text", "placeholder": "fix it" },
            "_terminal": { "folder": "~/source/acme/acme-stack", "at": "terminal" },
        });
        let (blocks, problems) = expand(vec![ask], &context(&initial, &none, &[], true));
        assert!(problems.is_empty());
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0]["strm"], Value::Null);
        assert_eq!(blocks[0]["asked"]["request"], AGENT_PROMPT_NEW);
        let payload: Value =
            serde_json::from_str(blocks[0]["asked"]["payload"].as_str().expect("text"))
                .expect("JSON");
        assert_eq!(
            payload,
            json!({ "cwd": "/Users/me/source/acme/acme-stack", "excerpts": [] })
        );
    }

    #[test]
    fn a_button_with_no_terminal_is_left_out_and_says_where() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, problems) = expand(
            vec![
                json!({ "_tag": "text", "value": "kept" }),
                button("mozaic:terminal/run"),
            ],
            &context(&initial, &none, &[], false),
        );
        assert_eq!(blocks.len(), 1);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].at, "blocks[1].action.terminal");
        assert_eq!(
            problems[0].message,
            "no terminal is open in ~/source/acme/acme-stack, so this button isn't drawn until one is"
        );
    }

    fn picture(path: &str) -> Value {
        json!({
            "_tag": "image", "alt": "A render", "caption": null, "width": null, "content": null,
            "format": null, "path": path, "load": null,
            "_image": { "path": path, "at": "blocks[0].image.path" },
        })
    }

    #[test]
    fn a_picture_names_its_content_and_format_once_its_file_is_read() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, problems) = expand(
            vec![picture("a.png")],
            &context(&initial, &none, &[], false),
        );
        assert!(problems.is_empty());
        assert_eq!(blocks[0]["content"], "hash-a");
        assert_eq!(blocks[0]["format"], "png");
        assert!(blocks[0].get("_image").is_none());
    }

    #[test]
    fn a_picture_that_cant_be_read_is_left_out_and_says_where() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, problems) = expand(
            vec![
                json!({ "_tag": "text", "value": "kept" }),
                picture("missing.png"),
            ],
            &context(&initial, &none, &[], false),
        );
        assert_eq!(blocks.len(), 1);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].at, "blocks[0].image.path");
        assert_eq!(
            problems[0].message,
            "“missing.png” isn't there: /sketch/missing.png"
        );
    }

    fn agents<'c>(
        initial: &'c Map<String, Value>,
        remembered: &'c BTreeMap<String, String>,
    ) -> Context<'c> {
        Context {
            trust: Trust::Agent,
            ..context(initial, remembered, &[], false)
        }
    }

    fn running(request: &str) -> Value {
        json!({ "label": "Go", "request": request, "payload": "{}", "strm": null, "confirm": null })
    }

    #[test]
    fn a_button_inside_another_block_asks_like_one_on_its_own() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let run = "mozaic:terminal/run";
        let (blocks, _) = expand(
            vec![
                json!({ "_tag": "banner", "title": "a", "primary": running(run), "actions": [running(run)] }),
                json!({ "_tag": "list", "rows": [{ "actions": [running(run)] }] }),
                json!({ "_tag": "tree", "nodes": [{ "action": running("mozaic:file/show") }] }),
            ],
            &agents(&initial, &none),
        );
        assert_eq!(blocks[0]["primary"]["request"], PRESS);
        assert_eq!(blocks[0]["actions"][0]["request"], PRESS);
        assert_eq!(blocks[1]["rows"][0]["actions"][0]["request"], PRESS);
        assert_eq!(
            blocks[2]["nodes"][0]["action"]["request"],
            "mozaic:file/show"
        );
    }

    #[test]
    fn a_button_inside_a_block_shows_its_question_under_that_block() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let asking = Asking {
            id: press_id("mozaic:terminal/run", "{}", ""),
            request: "mozaic:terminal/run".to_owned(),
            payload: "{}".to_owned(),
            strm: None,
            what: "it".to_owned(),
            detail: "why".to_owned(),
            button: String::new(),
            ticket: "t".to_owned(),
            lasting: true,
        };
        let (blocks, _) = expand(
            vec![
                json!({ "_tag": "banner", "title": "a", "primary": running("mozaic:terminal/run"), "actions": [] }),
            ],
            &Context {
                asking: Some(&asking),
                ..agents(&initial, &none)
            },
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1]["title"], "This panel wants to run it.");
    }

    #[test]
    fn a_button_cant_press_answer_or_remember_for_the_person() {
        let initial = Map::new();
        let none = BTreeMap::new();
        for name in ["press", "asking", "pressed", "allow", "dismiss"] {
            let full = format!("mozaic:sketch/{name}");
            let written = [
                json!({ "_tag": "action", "label": "Go", "request": full, "payload": "{}" }),
                json!({ "_tag": "banner", "title": "a", "primary": running(&full), "actions": [] }),
                json!({ "_tag": "toggle", "label": "a", "sent": { "request": name, "payload": "{}" } }),
            ];
            for block in written {
                let (blocks, problems) = expand(vec![block.clone()], &agents(&initial, &none));
                assert!(blocks.is_empty(), "{block}");
                assert_eq!(problems.len(), 1, "{block}");
            }
        }
    }

    #[test]
    fn asking_for_text_inside_a_block_is_left_out_when_it_would_run_something() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let renames = |request: &str| json!({ "_tag": "list", "rows": [{ "rename": { "request": request, "payload": "{}", "field": "command", "placeholder": "" } }] });
        let (blocks, problems) = expand(
            vec![
                renames("mozaic:terminal/run"),
                renames("mozaic:sketch/note"),
            ],
            &agents(&initial, &none),
        );
        assert_eq!(blocks[0]["rows"][0]["rename"], Value::Null);
        assert_eq!(problems.len(), 1);
        assert_eq!(
            blocks[1]["rows"][0]["rename"]["request"],
            "mozaic:sketch/note"
        );
    }

    fn web_block() -> Value {
        json!({ "_tag": "web", "url": "https://example.com/a", "outside": "newWindows", "context": null })
    }

    #[test]
    fn a_web_page_block_is_drawn_until_untrusted_text_was_read_then_waits_behind_a_button() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (clean, _) = expand(vec![web_block()], &agents(&initial, &none));
        assert_eq!(clean, [web_block()]);
        let (held, _) = expand(
            vec![web_block()],
            &Context {
                read_untrusted: true,
                ..agents(&initial, &none)
            },
        );
        assert_eq!(held.len(), 1);
        assert_eq!(held[0]["label"], "Open https://example.com/a");
        assert_eq!(held[0]["request"], PRESS);
    }

    #[test]
    fn a_web_address_button_is_held_to_be_decided_at_the_press_but_showing_a_file_isnt() {
        let initial = Map::new();
        let none = BTreeMap::new();
        let (blocks, _) = expand(
            vec![
                json!({ "_tag": "banner", "title": "a", "primary": running("mozaic:web/show"), "actions": [running("mozaic:file/show")] }),
            ],
            &agents(&initial, &none),
        );
        assert_eq!(blocks[0]["primary"]["request"], PRESS);
        assert_eq!(blocks[0]["actions"][0]["request"], "mozaic:file/show");
    }
}
