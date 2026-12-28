use crate::page::{chip, choices, heading, markdown, showing, text};
use mozaic_ui::{
    Badge, Block, Card, ChoiceOption, Does, Emphasis, Entry, Filter, Form, FormField, FormInput,
    Grouping, Header, Item, ListEntry, Listing, NumberRange, PathKind, PickOption, Picks, Row,
    SectionHeading, Tone,
};
use mozaic_ui_shapes::{named_blocks, shapes};

pub const KIT: &str = ":kit";

pub const TITLE: &str = "Blocks and components";

const INTRO: &str = "Every block an extension's app or panel answers, and every block a sketch writes, is drawn by one of the window's components, so a page looks like the rest of Mozaic without asking for it. Each tab shows one component drawn, then the blocks that draw it, as a sketch writes them.";

struct Component {
    tab: &'static str,
    name: &'static str,
    said: &'static str,
    blocks: &'static [&'static str],
    drawn: fn() -> Vec<Block>,
}

const COMPONENTS: [Component; 8] = [
    Component {
        tab: "button",
        name: "Button",
        said: "A button in one of four emphases. A page's one `primary` is filled; every `action`, and a header's, card's, or banner's buttons, are secondary. Any of them can ask for another `emphasis`, `quiet` or `danger`, and put a named `icon` before its label.",
        blocks: &["primary", "action"],
        drawn: buttons,
    },
    Component {
        tab: "menu",
        name: "Menu",
        said: "A menu with an icon column, details, checks, groups, and an entry's `shortcut` at its end, and a filter once it holds more than 12 items. A `menu` block opens one from its button, as do a header's and a listing row's ⋮.",
        blocks: &["menu"],
        drawn: menu,
    },
    Component {
        tab: "chip",
        name: "Chip",
        said: "A thing you choose or attach, such as what you add to Claude's field. A `filter`'s chips narrow the listing after them, each with its count and a tone when it holds problems, once Settings → Canvas → Filter style is Chips; by default they're one Show dropdown.",
        blocks: &["filter"],
        drawn: chips,
    },
    Component {
        tab: "badge",
        name: "Badge",
        said: "A state in a tone, or a kind in a palette color, never pressed. Headers, cards, rows, and listing entries carry them.",
        blocks: &["badge"],
        drawn: badges,
    },
    Component {
        tab: "card",
        name: "Card",
        said: "A named group with a head and a body. A `card` holds the blocks after it, as many as `holds` says.",
        blocks: &["card"],
        drawn: card,
    },
    Component {
        tab: "tabs",
        name: "Tabs",
        said: "A row of tabs over the blocks after it, moved with the arrow keys. The tabs at the top of this page are one; an app has one `tabs` or one `choice`.",
        blocks: &["tabs"],
        drawn: Vec::new,
    },
    Component {
        tab: "field",
        name: "Field",
        said: "A label, a hint, a control, and a problem, stacked in a form, in a row in Settings, or inline for a choice. A `form`'s fields and a `choice` draw through it.",
        blocks: &["form", "choice"],
        drawn: form,
    },
    Component {
        tab: "tooltip",
        name: "Tooltip",
        said: "Words cut short and icon buttons show the rest in a tip, half a second after you rest on them or at once when you Tab to them. No block asks for one; rest on the cut row below.",
        blocks: &["row"],
        drawn: cut,
    },
];

fn looked(label: &str) -> mozaic_ui::Action {
    showing(label.to_owned(), Some(KIT))
}

fn emphasized(label: &str, emphasis: Emphasis) -> mozaic_ui::Action {
    mozaic_ui::Action {
        emphasis: Some(emphasis),
        ..looked(label)
    }
}

fn buttons() -> Vec<Block> {
    vec![
        Block::Primary(looked("Primary")),
        Block::Action(looked("Secondary")),
        Block::Action(emphasized("Quiet", Emphasis::Quiet)),
        Block::Action(emphasized("Danger", Emphasis::Danger)),
        Block::Action(mozaic_ui::Action {
            icon: Some("add".to_owned()),
            ..looked("With an icon")
        }),
    ]
}

fn copying(label: &str, description: Option<&str>, shortcut: Option<&str>) -> Entry {
    Entry {
        label: label.to_owned(),
        description: description.map(str::to_owned),
        current: false,
        does: Does::Copy {
            value: label.to_owned(),
        },
        fold: None,
        shortcut: shortcut.map(str::to_owned),
    }
}

fn menu() -> Vec<Block> {
    vec![Block::Menu(Item {
        text: "Open a menu".to_owned(),
        detail: None,
        tone: None,
        menu: vec![
            Entry {
                label: "Copy".to_owned(),
                description: None,
                current: false,
                does: Does::Heading,
                fold: None,
                shortcut: None,
            },
            copying("A word", Some("Copies it"), Some("⌃⌥⌘E")),
            copying("Another", None, None),
        ],
        more: None,
        popover: None,
        placing: None,
    })]
}

fn entry(label: &str, tags: &[&str]) -> ListEntry {
    ListEntry {
        row: Row {
            tone: None,
            label: label.to_owned(),
            detail: None,
            panel: None,
            at: None,
        },
        actions: Vec::new(),
        key: Some(label.to_owned()),
        glyph: None,
        color: None,
        current: false,
        open: None,
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: None,
        controls: Vec::new(),
        badges: Vec::new(),
        edge: None,
        tags: tags.iter().map(|&tag| tag.to_owned()).collect(),
        group: None,
        mark: None,
        hint: None,
        detail_lines: None,
        unfold: None,
    }
}

fn listing(entries: Vec<ListEntry>) -> Block {
    Block::Listing(Listing {
        selectable: None,
        entries,
        grouping: Grouping::AsGiven,
        fold_in_front: false,
        empty: None,
        reorder: None,
        stacked: None,
        fold_groups: None,
    })
}

fn chips() -> Vec<Block> {
    vec![
        Block::Filter(Filter {
            placeholder: "Search".to_owned(),
            chips: vec![
                chip("Failing", "failing", Some(Tone::Bad)),
                chip("Yours", "yours", None),
            ],
            current: None,
        }),
        listing(vec![
            entry("A failing build", &["failing"]),
            entry("Your extension", &["yours"]),
            entry("Another", &[]),
        ]),
    ]
}

fn badge(text: &str, tone: Option<Tone>, color: Option<&str>) -> Badge {
    Badge {
        text: text.to_owned(),
        tone,
        color: color.map(str::to_owned),
    }
}

fn badges() -> Vec<Block> {
    vec![Block::Header(Header {
        rename: None,
        title: "A header".to_owned(),
        subtitle: Some("With a badge in each tone, and one in a palette color".to_owned()),
        description: None,
        glyph: None,
        color: None,
        icon: None,
        badges: vec![
            badge("ok", Some(Tone::Ok), None),
            badge("warn", Some(Tone::Warn), None),
            badge("bad", Some(Tone::Bad), None),
            badge("info", Some(Tone::Info), None),
            badge("idle", Some(Tone::Idle), None),
            badge("Customized", None, Some("purple")),
        ],
        primary: None,
        actions: Vec::new(),
        menu: Vec::new(),
    })]
}

fn card() -> Vec<Block> {
    vec![
        Block::Card(Card {
            holds: 1,
            person: None,
            title: Some("A card".to_owned()),
            path: None,
            said: Some("with a head and a body".to_owned()),
            badges: vec![badge("ok", Some(Tone::Ok), None)],
            label: Some("Draft".to_owned()),
            color: None,
            actions: Vec::new(),
            rail: false,
            priority: None,
        }),
        text("What the card holds."),
    ]
}

fn option(value: &str) -> ChoiceOption {
    ChoiceOption {
        value: value.to_owned(),
        label: value.to_owned(),
    }
}

fn field(name: &str, label: &str, input: FormInput, value: &str) -> FormField {
    FormField {
        name: name.to_owned(),
        label: label.to_owned(),
        input,
        value: value.to_owned(),
        segmented: None,
    }
}

fn form() -> Vec<Block> {
    vec![Block::Form(Form {
        fields: vec![
            FormField {
                name: "branch".to_owned(),
                label: "Branch name".to_owned(),
                input: FormInput::Line {
                    value: "feature/…".to_owned(),
                },
                value: String::new(),
                segmented: None,
            },
            FormField {
                name: "model".to_owned(),
                label: "Model".to_owned(),
                input: FormInput::Choice {
                    value: ["Opus", "Sonnet", "Haiku"].map(option).to_vec(),
                },
                value: "Opus".to_owned(),
                segmented: None,
            },
            FormField {
                name: "checks".to_owned(),
                label: "Which checks run".to_owned(),
                input: FormInput::Picks(Picks {
                    options: vec![
                        PickOption {
                            value: "unit".to_owned(),
                            label: "Unit tests".to_owned(),
                            description: None,
                        },
                        PickOption {
                            value: "flows".to_owned(),
                            label: "Window flows".to_owned(),
                            description: Some("Slower".to_owned()),
                        },
                    ],
                    many: true,
                }),
                value: String::new(),
                segmented: None,
            },
            field(
                "jobs",
                "Jobs at once",
                FormInput::Number(NumberRange {
                    min: Some(1),
                    max: Some(8),
                    step: None,
                    suffix: None,
                }),
                "4",
            ),
            field("loud", "Say it loudly", FormInput::Toggle, "false"),
            field(
                "folder",
                "Folder",
                FormInput::Path {
                    value: PathKind::Folder,
                },
                "",
            ),
            field(
                "editor",
                "Editor",
                FormInput::Combo {
                    value: ["Zed", "Helix", "Neovim"].map(option).to_vec(),
                },
                "",
            ),
        ],
        buttons: Vec::new(),
        off: None,
        preview: None,
        anchor: None,
    })]
}

fn cut() -> Vec<Block> {
    vec![listing(vec![entry(
        "A row whose name is far too long to fit beside everything else in a panel of the usual width, so it is cut and its tip says the rest",
        &[],
    )])]
}

fn section(title: &str) -> Block {
    Block::Section(SectionHeading {
        rename: None,
        title: title.to_owned(),
        count: None,
        folds: None,
        closed: None,
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    })
}

fn written(blocks: &[&str]) -> Block {
    markdown(named_blocks(shapes(), blocks).unwrap_or_else(|error| error))
}

pub fn page(chosen: Option<&str>) -> Vec<Block> {
    let shown = COMPONENTS
        .iter()
        .find(|component| Some(component.tab) == chosen)
        .unwrap_or(&COMPONENTS[0]);
    let tabs: Vec<(&str, &str)> = COMPONENTS
        .iter()
        .map(|component| (component.tab, component.name))
        .collect();
    let mut blocks = vec![
        Block::Back(showing("All extensions".to_owned(), None)),
        heading(TITLE),
        text(INTRO),
        choices("Components", &tabs, shown.tab),
        markdown(shown.said.to_owned()),
    ];
    let drawn = (shown.drawn)();
    if !drawn.is_empty() {
        blocks.push(section("Drawn"));
        blocks.extend(drawn);
    }
    blocks.push(section("The blocks that draw it"));
    blocks.push(written(shown.blocks));
    blocks
}

pub fn opening() -> Block {
    Block::Action(showing(format!("{TITLE} ›"), Some(KIT)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(blocks: &[Block]) -> Vec<&'static str> {
        blocks
            .iter()
            .map(|block| match block {
                Block::Back(_) => "back",
                Block::Heading { .. } => "heading",
                Block::Text { .. } => "text",
                Block::Tabs(_) => "tabs",
                Block::Section(_) => "section",
                Block::Markdown { .. } => "markdown",
                Block::Primary(_) => "primary",
                Block::Action(_) => "action",
                Block::Menu(_) => "menu",
                Block::Filter(_) => "filter",
                Block::Listing(_) => "listing",
                Block::Header(_) => "header",
                Block::Card(_) => "card",
                Block::Form(_) => "form",
                _ => "other",
            })
            .collect()
    }

    #[test]
    fn the_gallery_opens_on_the_button_with_a_tab_for_each_component() {
        let blocks = page(None);
        let Some(Block::Tabs(tabs)) = blocks.get(3) else {
            panic!("no tabs: {blocks:?}");
        };
        assert_eq!(tabs.chosen, "button");
        assert_eq!(
            tabs.options
                .iter()
                .map(|option| option.label.as_str())
                .collect::<Vec<_>>(),
            [
                "Button", "Menu", "Chip", "Badge", "Card", "Tabs", "Field", "Tooltip"
            ]
        );
        assert_eq!(
            tags(&blocks),
            [
                "back", "heading", "text", "tabs", "markdown", "section", "primary", "action",
                "action", "action", "action", "section", "markdown"
            ]
        );
        assert_eq!(page(Some("elsewhere")), blocks);
        let drawn = buttons();
        let looks: Vec<(Option<Emphasis>, Option<&str>)> = drawn
            .iter()
            .filter_map(|block| match block {
                Block::Primary(action) | Block::Action(action) => {
                    Some((action.emphasis, action.icon.as_deref()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            looks,
            [
                (None, None),
                (None, None),
                (Some(Emphasis::Quiet), None),
                (Some(Emphasis::Danger), None),
                (None, Some("add")),
            ]
        );
    }

    #[test]
    fn each_component_is_drawn_beside_the_blocks_that_draw_it() {
        for component in &COMPONENTS {
            let blocks = page(Some(component.tab));
            let Some(Block::Markdown { value }) = blocks.last() else {
                panic!("{} ends without its blocks: {blocks:?}", component.name);
            };
            for block in component.blocks {
                assert!(
                    value.contains(&format!("`{block}`")),
                    "{}: {value}",
                    component.name
                );
            }
        }
        assert_eq!(
            tags(&page(Some("chip")))[5..],
            ["section", "filter", "listing", "section", "markdown"]
        );
        assert_eq!(
            tags(&page(Some("tabs")))[4..],
            ["markdown", "section", "markdown"]
        );
    }

    #[test]
    fn the_form_draws_a_number_a_switch_a_path_and_a_combo() {
        let Some(Block::Form(form)) = form().into_iter().next() else {
            panic!("the Field example is a form");
        };
        let tags: Vec<_> = form
            .fields
            .iter()
            .map(|field| serde_json::to_value(&field.input).unwrap()["_tag"].clone())
            .collect();
        assert_eq!(
            tags[3..],
            ["number", "toggle", "path", "combo"].map(serde_json::Value::from)
        );
    }

    #[test]
    fn the_menu_shows_a_shortcut() {
        let Some(Block::Menu(item)) = menu().into_iter().next() else {
            panic!("no menu");
        };
        let shortcuts: Vec<Option<&str>> = item
            .menu
            .iter()
            .map(|entry| entry.shortcut.as_deref())
            .collect();
        assert_eq!(shortcuts, [None, Some("⌃⌥⌘E"), None]);
    }

    #[test]
    fn the_examples_send_nothing_but_the_gallery_again() {
        for component in &COMPONENTS {
            for block in (component.drawn)() {
                let action = match &block {
                    Block::Primary(action) | Block::Action(action) => Some(action),
                    Block::Form(form) => {
                        assert!(form.buttons.is_empty());
                        None
                    }
                    _ => None,
                };
                if let Some(action) = action {
                    assert_eq!(
                        action.payload,
                        serde_json::json!({ "pkg": KIT }).to_string()
                    );
                }
            }
        }
    }
}
