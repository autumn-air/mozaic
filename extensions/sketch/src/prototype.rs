use mozaic_attention::{Raise, Severity};
use serde_json::json;

use crate::names::place_in;
use crate::reader::{Place, Read, Where};

const MARKED: &str = "Prototype";
const NOT_OPENED: &str =
    "This is an extension prototype. Ask your agent to show it, and it opens its places.";

pub fn inbox_prefix(file: &str) -> String {
    format!("{file}#inbox-")
}

pub fn inbox_key(file: &str, index: usize) -> String {
    format!("{}{index}", inbox_prefix(file))
}

pub fn named(read: &Read, place: Option<&Place>) -> String {
    let base = place
        .and_then(|place| place.title.clone())
        .or_else(|| read.title.clone())
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| "Extension".to_owned());
    if base.ends_with(MARKED) {
        base
    } else {
        format!("{base} · {MARKED}")
    }
}

pub fn viewed(address: &str, mut read: Read) -> Read {
    if !read.extension_prototype {
        return read;
    }
    let shown = place_in(address)
        .and_then(|index| read.prototype_places.get(index).cloned())
        .filter(|place| place.at != Where::Inbox);
    match shown {
        Some(place) => {
            read.title = Some(named(&read, Some(&place)));
            read.places = place.block_places;
            read.blocks = Some(place.blocks);
        }
        None => {
            read.title = Some(named(&read, None));
            read.places = Vec::new();
            read.blocks = Some(vec![json!({ "_tag": "text", "value": NOT_OPENED })]);
        }
    }
    read
}

pub fn opening(read: &Read) -> Vec<usize> {
    read.prototype_places
        .iter()
        .enumerate()
        .filter(|(_, place)| place.at != Where::Inbox)
        .map(|(index, _)| index)
        .collect()
}

pub fn raises(file: &str, read: &Read, maker: Option<&str>) -> Vec<Raise> {
    read.prototype_places
        .iter()
        .enumerate()
        .filter(|(_, place)| place.at == Where::Inbox)
        .map(|(index, place)| stand_in(file, index, place, read, maker))
        .collect()
}

fn stand_in(file: &str, index: usize, place: &Place, read: &Read, maker: Option<&str>) -> Raise {
    let severity = match place.severity.as_deref() {
        Some("info") => Severity::Info,
        Some("bad") => Severity::Bad,
        _ => Severity::Warn,
    };
    let said = place.detail.as_deref().map_or_else(
        || MARKED.to_owned(),
        |detail| format!("{MARKED} · {detail}"),
    );
    Raise {
        key: inbox_key(file, index),
        severity,
        title: place
            .title
            .clone()
            .or_else(|| read.title.clone())
            .unwrap_or_else(|| "Extension".to_owned()),
        detail: Some(said),
        panel: maker.map(str::to_owned),
        workspace: None,
        actions: Vec::new(),
    }
}

pub fn inbox_keys(file: &str, read: Option<&Read>) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(read) = read {
        keys.extend(
            read.prototype_places
                .iter()
                .enumerate()
                .filter(|(_, place)| place.at == Where::Inbox)
                .map(|(index, _)| inbox_key(file, index)),
        );
    }
    keys
}

pub fn side_of(place: &Place) -> &str {
    place.side.as_deref().unwrap_or("right")
}

pub fn built_message(file: &str) -> String {
    format!(
        "Build it: the prototype in {file} is approved. Build the extension from that file. My comments on its places reached you as threads while I wrote them; each place is a panel named {file}#place- and its number, and its threads are on it."
    )
}

pub fn dropped_message(file: &str) -> String {
    format!("I dropped the prototype in {file}. Don't build it.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::place_address;
    use crate::reader;
    use mozaic_ui_shapes::shapes;
    use serde_json::Value;

    fn read_of(value: &Value) -> Read {
        reader::read(shapes(), value.to_string().as_bytes())
    }

    fn ports() -> Value {
        json!({
            "kind": "extension-prototype",
            "title": "Port chips",
            "icon": "server",
            "places": [
                { "in": "panel", "blocks": [{ "text": "web on 4201" }] },
                { "in": "rail", "title": "Ports", "side": "left", "blocks": [{ "text": "web" }] },
                { "in": "inbox", "title": "web stopped listening", "detail": "4201", "severity": "bad" }
            ]
        })
    }

    #[test]
    fn a_prototype_lists_its_places_with_their_blocks_and_marks() {
        let read = read_of(&ports());
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        assert!(read.extension_prototype);
        assert_eq!(read.icon.as_deref(), Some("server"));
        let at: Vec<Where> = read.prototype_places.iter().map(|place| place.at).collect();
        assert_eq!(at, [Where::Panel, Where::Rail, Where::Inbox]);
        assert_eq!(read.prototype_places[1].title.as_deref(), Some("Ports"));
        assert_eq!(side_of(&read.prototype_places[1]), "left");
        assert_eq!(side_of(&read.prototype_places[0]), "right");
        assert_eq!(read.prototype_places[0].blocks.len(), 1);
    }

    #[test]
    fn a_prototype_without_places_or_places_without_the_kind_or_a_bad_place_is_a_problem() {
        let said = |value: Value| -> Vec<String> {
            read_of(&value)
                .problems
                .into_iter()
                .map(|problem| problem.at)
                .collect()
        };
        assert_eq!(said(json!({ "kind": "extension-prototype" })), ["places"]);
        assert_eq!(said(json!({ "places": [], "blocks": [] })), ["places"]);
        assert_eq!(
            said(json!({ "kind": "extension-prototype", "places": [{ "in": "tray" }] })),
            ["places[0].in"]
        );
        assert_eq!(
            said(
                json!({ "kind": "extension-prototype", "places": [{ "in": "inbox", "severity": "loud" }] })
            ),
            ["places[0].severity"]
        );
        assert_eq!(
            said(
                json!({ "kind": "extension-prototype", "places": [{ "in": "panel", "bark": 1 }] })
            ),
            ["places[0].bark"]
        );
    }

    #[test]
    fn a_place_panel_shows_only_its_blocks_under_a_name_marked_prototype() {
        let read = read_of(&ports());
        let panel = viewed(&place_address("/s/p.sketch.json", 0), read_of(&ports()));
        assert_eq!(panel.title.as_deref(), Some("Port chips · Prototype"));
        assert_eq!(panel.blocks.as_ref().map(Vec::len), Some(1));
        let rail = viewed(&place_address("/s/p.sketch.json", 1), read);
        assert_eq!(rail.title.as_deref(), Some("Ports · Prototype"));
    }

    #[test]
    fn the_file_opened_on_its_own_says_how_to_open_its_places() {
        let plain = viewed("/s/p.sketch.json", read_of(&ports()));
        assert_eq!(plain.title.as_deref(), Some("Port chips · Prototype"));
        let blocks = plain.blocks.expect("blocks");
        assert_eq!(blocks[0]["value"], NOT_OPENED);
        let ordinary = viewed(
            "/s/p.sketch.json",
            read_of(&json!({ "blocks": [{ "text": "a" }] })),
        );
        assert!(ordinary.title.is_none());
    }

    #[test]
    fn the_inbox_has_only_the_lines_the_extension_would_raise_each_marked_prototype() {
        let read = read_of(&ports());
        let raised = raises("/s/p.sketch.json", &read, Some("panel:claude"));
        assert_eq!(raised.len(), 1);
        let stand_in = &raised[0];
        assert_eq!(stand_in.key, "/s/p.sketch.json#inbox-2");
        assert_eq!(stand_in.title, "web stopped listening");
        assert_eq!(stand_in.detail.as_deref(), Some("Prototype · 4201"));
        assert_eq!(stand_in.severity, Severity::Bad);
        assert_eq!(stand_in.panel.as_deref(), Some("panel:claude"));
        assert!(stand_in.actions.is_empty());
        assert_eq!(
            inbox_keys("/s/p.sketch.json", Some(&read)),
            ["/s/p.sketch.json#inbox-2"]
        );
    }

    #[test]
    fn a_name_already_marked_prototype_is_not_marked_twice() {
        let read = viewed("/s/p.sketch.json", read_of(&ports()));
        assert_eq!(named(&read, None), "Port chips · Prototype");
    }

    #[test]
    fn the_places_that_open_are_the_panel_and_the_rail_app() {
        assert_eq!(opening(&read_of(&ports())), [0, 1]);
    }

    #[test]
    fn the_agent_hears_the_go_with_the_path_and_where_the_comments_are_or_that_it_was_dropped() {
        let built = built_message("/s/p.sketch.json");
        assert!(built.starts_with("Build it: the prototype in /s/p.sketch.json is approved."));
        assert!(built.contains("threads"));
        assert_eq!(
            dropped_message("/s/p.sketch.json"),
            "I dropped the prototype in /s/p.sketch.json. Don't build it."
        );
    }
}
