use mozaic_ui::{
    Block, Does, Entry, Grouping, Item, ListEntry, Listing, RailButton, RailButtons, Rails, Row,
    SettingChange,
};

const HIDDEN: &str = "hidden-apps";

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Top,
    Right,
}

const SIDES: [Side; 3] = [Side::Left, Side::Top, Side::Right];

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Left => "Left",
            Side::Top => "Top",
            Side::Right => "Right",
        }
    }

    fn setting(self) -> &'static str {
        match self {
            Side::Left => "left-rail",
            Side::Top => "top-rail",
            Side::Right => "right-rail",
        }
    }

    fn doc(self) -> &'static str {
        match self {
            Side::Left => "Top to bottom. Dragging buttons on the rails does the same.",
            Side::Top => "Left to right, in the title bar.",
            Side::Right => "Top to bottom.",
        }
    }

    fn along(self) -> [&'static str; 2] {
        match self {
            Side::Top => ["Move left", "Move right"],
            Side::Left | Side::Right => ["Move up", "Move down"],
        }
    }

    fn of(self, rails: &Rails) -> &RailButtons {
        match self {
            Side::Left => &rails.left,
            Side::Top => &rails.top,
            Side::Right => &rails.right,
        }
    }
}

fn saved(setting: &str, keys: &[&str]) -> SettingChange {
    SettingChange {
        key: vec![setting.to_owned()],
        value: serde_json::json!(keys).to_string(),
    }
}

fn keys(rail: &RailButtons) -> Vec<&str> {
    rail.buttons
        .iter()
        .map(|button| button.key.as_str())
        .collect()
}

fn rail_saved<'a>(side: Side, rail: &'a RailButtons, mut kept: Vec<&'a str>) -> SettingChange {
    kept.extend(rail.away.iter().map(String::as_str));
    saved(side.setting(), &kept)
}

fn hidden(rails: &Rails, key: &str) -> bool {
    rails.hidden.iter().any(|each| each == key)
}

fn moved(rails: &Rails, side: Side, key: &str, by: isize) -> Option<SettingChange> {
    let rail = side.of(rails);
    let shown: Vec<&str> = keys(rail)
        .into_iter()
        .filter(|each| !hidden(rails, each))
        .collect();
    let at = shown.iter().position(|each| *each == key)?;
    let neighbor = *shown.get(at.checked_add_signed(by)?)?;
    let swapped = keys(rail)
        .into_iter()
        .map(|each| match each {
            each if each == key => neighbor,
            each if each == neighbor => key,
            each => each,
        })
        .collect();
    Some(rail_saved(side, rail, swapped))
}

fn shown_on(rails: &Rails, from: Side, key: &str, to: Side) -> Vec<SettingChange> {
    let mut changes = Vec::new();
    if hidden(rails, key) {
        let left: Vec<&str> = rails
            .hidden
            .iter()
            .map(String::as_str)
            .filter(|each| *each != key)
            .collect();
        changes.push(saved(HIDDEN, &left));
    }
    if to != from {
        let without = keys(from.of(rails))
            .into_iter()
            .filter(|each| *each != key)
            .collect();
        changes.push(rail_saved(from, from.of(rails), without));
        let mut with = keys(to.of(rails));
        with.push(key);
        changes.push(rail_saved(to, to.of(rails), with));
    }
    changes
}

fn hid(rails: &Rails, key: &str) -> Vec<SettingChange> {
    if hidden(rails, key) {
        return Vec::new();
    }
    let mut kept: Vec<&str> = rails.hidden.iter().map(String::as_str).collect();
    kept.push(key);
    vec![saved(HIDDEN, &kept)]
}

fn entry(label: &str, current: bool, changes: Vec<SettingChange>) -> Entry {
    Entry {
        label: label.to_owned(),
        description: None,
        current,
        does: Does::Setting { value: changes },
    }
}

fn row(rails: &Rails, side: Side, button: &RailButton) -> ListEntry {
    let key = button.key.as_str();
    let off = hidden(rails, key);
    let moves = side
        .along()
        .into_iter()
        .zip([-1, 1])
        .filter(|_| !off)
        .filter_map(|(label, by)| Some(entry(label, false, vec![moved(rails, side, key, by)?])));
    let places = SIDES.into_iter().map(|to| {
        entry(
            to.name(),
            !off && to == side,
            shown_on(rails, side, key, to),
        )
    });
    let menu = moves
        .chain(places)
        .chain([entry("Hidden", off, hid(rails, key))])
        .collect();
    ListEntry {
        row: Row {
            tone: None,
            label: button.title.clone(),
            detail: None,
            panel: None,
        },
        actions: Vec::new(),
        key: None,
        glyph: None,
        color: None,
        current: false,
        open: None,
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: Some(button.icon.clone()),
        controls: vec![Item {
            text: if off { "Hidden" } else { side.name() }.to_owned(),
            detail: Some(format!("Where {} sits", button.title)),
            tone: None,
            menu,
            more: None,
            placing: None,
        }],
        badges: Vec::new(),
        edge: None,
        tags: Vec::new(),
        group: None,
        mark: None,
    }
}

pub fn editor(rails: &Rails) -> Vec<Block> {
    SIDES
        .into_iter()
        .flat_map(|side| {
            let entries = side
                .of(rails)
                .buttons
                .iter()
                .map(|button| row(rails, side, button))
                .collect();
            [
                Block::Heading {
                    value: format!("{} rail", side.name()),
                },
                Block::Text {
                    value: side.doc().to_owned(),
                },
                Block::Listing(Listing {
                    entries,
                    grouping: Grouping::AsGiven,
                    fold_in_front: false,
                    empty: Some("No buttons".to_owned()),
                    reorder: None,
                    stacked: None,
                }),
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn rail(keys: &[&str], away: &[&str]) -> RailButtons {
        RailButtons {
            buttons: keys
                .iter()
                .map(|key| RailButton {
                    key: (*key).to_owned(),
                    title: key.to_uppercase(),
                    icon: "bolt".to_owned(),
                })
                .collect(),
            away: away.iter().map(|key| (*key).to_owned()).collect(),
        }
    }

    fn rails() -> Rails {
        Rails {
            left: rail(&["files", "workspaces"], &["gone"]),
            top: rail(&["palette", "explain", "inbox"], &[]),
            right: rail(&[], &[]),
            hidden: vec!["explain".to_owned()],
        }
    }

    fn menu(blocks: &[Block], title: &str) -> Vec<(String, bool, Value)> {
        let row = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Listing(listing) => Some(&listing.entries),
                _ => None,
            })
            .flatten()
            .find(|entry| entry.row.label == title)
            .unwrap();
        row.controls[0]
            .menu
            .iter()
            .map(|entry| {
                let Does::Setting { value } = &entry.does else {
                    panic!("every entry saves settings")
                };
                let changes: Vec<Value> = value
                    .iter()
                    .map(|change| {
                        json!([
                            change.key[0],
                            serde_json::from_str::<Value>(&change.value).unwrap()
                        ])
                    })
                    .collect();
                (entry.label.clone(), entry.current, json!(changes))
            })
            .collect()
    }

    #[test]
    fn each_rail_lists_its_buttons_under_a_heading_each_showing_where_it_sits() {
        let blocks = editor(&rails());
        let headings: Vec<&str> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Heading { value } => Some(value.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(headings, ["Left rail", "Top rail", "Right rail"]);
        let Block::Listing(top) = &blocks[5] else {
            panic!("the top rail's list")
        };
        let shown: Vec<(&str, &str, &str)> = top
            .entries
            .iter()
            .map(|entry| {
                let control = &entry.controls[0];
                (
                    entry.row.label.as_str(),
                    control.text.as_str(),
                    control.detail.as_deref().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("PALETTE", "Top", "Where PALETTE sits"),
                ("EXPLAIN", "Hidden", "Where EXPLAIN sits"),
                ("INBOX", "Top", "Where INBOX sits"),
            ]
        );
    }

    #[test]
    fn moving_swaps_a_button_with_its_shown_neighbor_and_keeps_what_is_away() {
        let blocks = editor(&rails());
        let files = menu(&blocks, "FILES");
        assert_eq!(files[0].0, "Move down");
        assert_eq!(
            files[0].2,
            json!([["left-rail", ["workspaces", "files", "gone"]]])
        );
        assert!(!files.iter().any(|(label, ..)| label == "Move up"));
        let inbox = menu(&blocks, "INBOX");
        assert_eq!(inbox[0].0, "Move left");
        assert_eq!(
            inbox[0].2,
            json!([["top-rail", ["inbox", "explain", "palette"]]])
        );
        assert!(
            !menu(&blocks, "EXPLAIN")
                .iter()
                .any(|(label, ..)| label.starts_with("Move"))
        );
    }

    #[test]
    fn placing_a_button_moves_it_to_the_end_of_another_rail_or_hides_it() {
        let blocks = editor(&rails());
        let files = menu(&blocks, "FILES");
        let place = |label: &str| {
            files
                .iter()
                .find(|(each, ..)| each == label)
                .unwrap()
                .clone()
        };
        assert_eq!(place("Left"), ("Left".to_owned(), true, json!([])));
        assert_eq!(
            place("Right").2,
            json!([
                ["left-rail", ["workspaces", "gone"]],
                ["right-rail", ["files"]]
            ])
        );
        assert_eq!(
            place("Hidden").2,
            json!([["hidden-apps", ["explain", "files"]]])
        );
        let explain = menu(&blocks, "EXPLAIN");
        let shown = explain.iter().find(|(label, ..)| label == "Top").unwrap();
        assert_eq!(shown.2, json!([["hidden-apps", []]]));
        assert!(
            explain
                .iter()
                .any(|(label, current, _)| label == "Hidden" && *current)
        );
    }
}
