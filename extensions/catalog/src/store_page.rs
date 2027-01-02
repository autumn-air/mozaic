use crate::mozaic_catalog::{Store, StoreAboutRead, StoreEntry};
use crate::page::{badge, color_of, initials, markdown, sending, showing, text};
use crate::store::{self, View};
use mozaic_ui::{
    Action, Badge, Banner, Block, Choice, ChoiceOption, Does, Emphasis, EmptyState, Entry, Filter,
    FilterChip, Grouping, Header, ListEntry, Listing, Row, SectionHeading, Sent, Tone,
};

const PICK_VIEW: &str = "pick-view";
const OPEN_ENTRY: &str = "mozaic:catalog/open-store-entry";
const REFRESH: &str = "mozaic:catalog/refresh-store";
const INSTALLED: &str = "installed";
const STORE: &str = "store";
const INSTALLED_LABEL: &str = "Installed";
const STORE_LABEL: &str = "Store";
const ADD: &str = ":add:";
const REFRESH_ICON: &str = "update";
const ICON: &str = "puzzle";

pub struct Known<'a> {
    pub stores: &'a [Store],
    pub fetched: Option<&'a str>,
    pub abouts: &'a [StoreAboutRead],
    pub customizable: bool,
}

pub struct Listed<'a> {
    pub entry: &'a StoreEntry,
    pub from: &'a str,
}

pub fn merged(stores: &[Store]) -> Vec<Listed<'_>> {
    let mut seen = std::collections::BTreeSet::new();
    let mut listed: Vec<Listed> = stores
        .iter()
        .flat_map(|store| {
            store.entries.iter().map(|entry| Listed {
                entry,
                from: store.url.as_str(),
            })
        })
        .filter(|listed| seen.insert(listed.entry.link.as_str()))
        .collect();
    listed.sort_by_key(|listed| listed.entry.name.to_lowercase());
    listed
}

pub fn tabs(view: &View, installed: usize) -> Block {
    let in_store = !matches!(view, View::Installed);
    Block::Tabs(Choice {
        label: "Extensions".to_owned(),
        options: vec![
            ChoiceOption {
                value: INSTALLED.to_owned(),
                label: format!("{INSTALLED_LABEL} · {installed}"),
            },
            ChoiceOption {
                value: STORE.to_owned(),
                label: STORE_LABEL.to_owned(),
            },
        ],
        chosen: if in_store { STORE } else { INSTALLED }.to_owned(),
        sent: Some(Sent {
            request: PICK_VIEW.to_owned(),
            payload: serde_json::json!({}).to_string(),
        }),
    })
}

pub fn filter(placeholder: &str, chips: Vec<FilterChip>, views: Vec<FilterChip>) -> Block {
    Block::Filter(Filter {
        placeholder: placeholder.to_owned(),
        chips: chips.into_iter().chain(views).collect(),
        current: None,
    })
}

fn row(listed: &Listed, many: bool, current: bool) -> ListEntry {
    let entry = listed.entry;
    let by = store::owner_of(&entry.link).map(|owner| Badge {
        text: format!("by {owner}"),
        tone: Some(Tone::Idle),
        color: None,
    });
    ListEntry {
        row: Row {
            tone: None,
            label: entry.name.clone(),
            detail: Some(entry.summary.clone()),
            panel: None,
            at: None,
        },
        actions: Vec::new(),
        key: Some(entry.link.clone()),
        glyph: Some(initials(&entry.name)),
        color: Some(color_of(&entry.name).to_owned()),
        current,
        open: Some(sending(
            &format!("More about {}", entry.name),
            OPEN_ENTRY,
            serde_json::json!({ "link": entry.link }),
        )),
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: Some(ICON.to_owned()),
        controls: Vec::new(),
        badges: by.into_iter().collect(),
        edge: None,
        tags: Vec::new(),
        group: many.then(|| store::label_of(listed.from)),
        mark: None,
        hint: None,
        detail_lines: None,
        unfold: None,
    }
}

fn unread(store: &Store) -> Option<Block> {
    store.failed.as_ref().map(|why| {
        let kept = if store.entries.is_empty() {
            "Nothing from it is listed."
        } else {
            "Its list from before is shown."
        };
        Block::Banner(Banner {
            details: None,
            tone: Tone::Warn,
            title: format!("Couldn't read {}", store::label_of(&store.url)),
            detail: Some(kept.to_owned()),
            output: Some(why.clone()),
            primary: None,
            actions: Vec::new(),
        })
    })
}

pub fn reading_again(label: &str, request: &str) -> Action {
    Action {
        emphasis: Some(Emphasis::Quiet),
        icon: Some(REFRESH_ICON.to_owned()),
        ..sending(label, request, serde_json::json!({}))
    }
}

pub fn counted(count: String, again: Option<Action>) -> Block {
    Block::Section(SectionHeading {
        rename: None,
        title: String::new(),
        count: Some(count),
        folds: None,
        closed: None,
        sort: None,
        actions: again.into_iter().collect(),
        priority: None,
        remember: None,
        check: None,
    })
}

fn heading(listed: usize, fetched: Option<&str>) -> Block {
    let read = fetched.map_or_else(
        || "reading the store…".to_owned(),
        |when| format!("read {when}"),
    );
    counted(
        format!("{listed} · {read}"),
        Some(reading_again("Refresh", REFRESH)),
    )
}

fn empty() -> Vec<Block> {
    vec![
        Block::Empty(EmptyState {
            icon: Some(ICON.to_owned()),
            title: "Nothing in the store yet".to_owned(),
            detail: Some(
                "Yours could be the first: put it on GitHub, then open a pull request that lists it."
                    .to_owned(),
            ),
            action: None,
        }),
        markdown(format!("[How to get yours listed]({})", store::LISTING_STEPS)),
    ]
}

pub fn list(known: &Known, current: Option<&str>) -> Vec<Block> {
    let listed = merged(known.stores);
    let mut blocks: Vec<Block> = known.stores.iter().filter_map(unread).collect();
    blocks.push(heading(listed.len(), known.fetched));
    if listed.is_empty() && known.fetched.is_some() {
        blocks.extend(empty());
    } else if !listed.is_empty() {
        let many = known.stores.len() > 1;
        blocks.push(Block::Listing(Listing {
            selectable: None,
            entries: listed
                .iter()
                .map(|each| row(each, many, current == Some(each.entry.link.as_str())))
                .collect(),
            grouping: if many {
                Grouping::ByGroup
            } else {
                Grouping::AsGiven
            },
            fold_in_front: false,
            empty: Some("Nothing in the store matches.".to_owned()),
            reorder: None,
            stacked: None,
            fold_groups: None,
        }));
    }
    blocks
}

fn about_blocks(known: &Known, link: &str) -> Vec<Block> {
    let heading = Block::Section(SectionHeading {
        rename: None,
        title: "What it does".to_owned(),
        count: None,
        folds: None,
        closed: None,
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    });
    let read = known.abouts.iter().find(|about| about.link == link);
    let body = match read {
        None => text("Reading its ABOUT.md…"),
        Some(StoreAboutRead {
            text: Some(said), ..
        }) => markdown(said.clone()),
        Some(_) => text(
            "Its repository has no ABOUT.md that Mozaic could read, so Add… will show what it asks for.",
        ),
    };
    vec![heading, body]
}

pub fn entry_page(known: &Known, link: &str) -> Vec<Block> {
    let Some(listed) = merged(known.stores)
        .into_iter()
        .find(|listed| listed.entry.link == link)
    else {
        return vec![
            Block::Back(showing("Store".to_owned(), Some(&store::store_pkg()))),
            text("That extension isn't in the store now."),
        ];
    };
    let entry = listed.entry;
    let owner = store::owner_of(&entry.link);
    let adding = known
        .customizable
        .then(|| showing("Add…".to_owned(), Some(&format!("{ADD}{}", entry.link))));
    let opening = Entry {
        label: "Open on GitHub".to_owned(),
        description: None,
        current: false,
        does: Does::Link {
            value: entry.link.clone(),
        },
        fold: None,
        shortcut: None,
    };
    let mut blocks = vec![
        Block::Back(showing("Store".to_owned(), Some(&store::store_pkg()))),
        Block::Header(Header {
            rename: None,
            title: entry.name.clone(),
            subtitle: Some(match owner {
                Some(owner) => format!("In the store, by {owner}"),
                None => "In the store".to_owned(),
            }),
            description: Some(entry.summary.clone()),
            glyph: Some(initials(&entry.name)),
            color: Some(color_of(&entry.name).to_owned()),
            icon: None,
            badges: owner
                .map(|owner| badge(owner, "teal"))
                .into_iter()
                .collect(),
            primary: adding,
            actions: Vec::new(),
            menu: vec![opening],
        }),
    ];
    if !known.customizable {
        blocks.push(markdown(format!(
            "Run `mozaic ext add {}` in a terminal to add it.",
            entry.link
        )));
    }
    blocks.extend(about_blocks(known, link));
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, owner: &str) -> StoreEntry {
        StoreEntry {
            name: name.to_owned(),
            link: format!("https://github.com/{owner}/{name}"),
            summary: format!("{name} does a thing."),
        }
    }

    fn store(url: &str, entries: Vec<StoreEntry>) -> Store {
        Store {
            url: url.to_owned(),
            entries,
            failed: None,
        }
    }

    fn known<'a>(stores: &'a [Store], abouts: &'a [StoreAboutRead]) -> Known<'a> {
        Known {
            stores,
            fetched: Some("Dec 5, 14:03"),
            abouts,
            customizable: true,
        }
    }

    fn heading_of(blocks: &[Block]) -> &SectionHeading {
        blocks
            .iter()
            .find_map(|block| match block {
                Block::Section(heading) => Some(heading),
                _ => None,
            })
            .expect("a heading")
    }

    #[test]
    fn the_stores_heading_counts_what_is_listed_says_when_it_was_read_and_has_a_quiet_refresh() {
        let stores = [store(
            "a",
            vec![entry("standup", "sam"), entry("pr-board", "jlee")],
        )];
        let blocks = list(&known(&stores, &[]), None);
        let heading = heading_of(&blocks);
        assert_eq!(heading.title, "");
        assert_eq!(heading.count.as_deref(), Some("2 · read Dec 5, 14:03"));
        assert_eq!(heading.actions[0].label, "Refresh");
        assert_eq!(heading.actions[0].request, "mozaic:catalog/refresh-store");
        assert_eq!(heading.actions[0].emphasis, Some(Emphasis::Quiet));
        assert!(
            !blocks
                .iter()
                .any(|block| matches!(block, Block::Text { .. } | Block::Action(_)))
        );
    }

    #[test]
    fn the_stores_heading_leaves_out_the_word_store_the_tab_already_says() {
        let stores = [store("a", vec![entry("standup", "sam")])];
        let blocks = list(&known(&stores, &[]), None);
        let heading = heading_of(&blocks);
        assert_eq!(heading.title, "");
        assert_eq!(heading.count.as_deref(), Some("1 · read Dec 5, 14:03"));
        assert_eq!(heading.actions.len(), 1);
    }

    fn listing(blocks: &[Block]) -> &Listing {
        blocks
            .iter()
            .find_map(|block| match block {
                Block::Listing(listing) => Some(listing),
                _ => None,
            })
            .expect("a listing")
    }

    #[test]
    fn every_stores_entries_merge_by_name_and_a_link_listed_twice_shows_once() {
        let stores = [
            store(
                "a",
                vec![entry("standup", "sam"), entry("pr-board", "jlee")],
            ),
            store(
                "b",
                vec![entry("pr-board", "jlee"), entry("Port-names", "mira")],
            ),
        ];
        let names: Vec<(&str, &str)> = merged(&stores)
            .iter()
            .map(|listed| (listed.entry.name.as_str(), listed.from))
            .collect();
        assert_eq!(
            names,
            [("Port-names", "b"), ("pr-board", "a"), ("standup", "a")]
        );
    }

    #[test]
    fn a_row_names_the_extension_its_sentence_and_its_owner() {
        let stores = [store("a", vec![entry("pr-board", "jlee")])];
        let blocks = list(&known(&stores, &[]), None);
        let rows = &listing(&blocks).entries;
        assert_eq!(rows[0].row.label, "pr-board");
        assert_eq!(
            rows[0].row.detail.as_deref(),
            Some("pr-board does a thing.")
        );
        assert_eq!(rows[0].badges[0].text, "by jlee");
        assert_eq!(rows[0].group, None);
        assert_eq!(listing(&blocks).grouping, Grouping::AsGiven);
    }

    #[test]
    fn with_more_than_one_store_each_row_says_which_store_it_came_from() {
        let stores = [
            store(
                "https://raw.githubusercontent.com/autumn-air/mozaic/main/store.md",
                vec![entry("a", "x")],
            ),
            store("file:///tmp/mine.md", vec![entry("b", "y")]),
        ];
        let blocks = list(&known(&stores, &[]), None);
        let groups: Vec<_> = listing(&blocks)
            .entries
            .iter()
            .map(|row| row.group.clone())
            .collect();
        assert_eq!(
            groups,
            [
                Some("autumn-air/mozaic".to_owned()),
                Some("/tmp/mine.md".to_owned())
            ]
        );
        assert_eq!(listing(&blocks).grouping, Grouping::ByGroup);
    }

    #[test]
    fn an_empty_store_says_so_and_points_to_how_to_get_listed() {
        let stores = [store("a", Vec::new())];
        let blocks = list(&known(&stores, &[]), None);
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Empty(empty) if empty.title == "Nothing in the store yet"
        )));
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Markdown { value } if value.contains(store::LISTING_STEPS)
        )));
    }

    #[test]
    fn a_store_that_could_not_be_read_says_why_and_the_list_before_stays() {
        let mut stores = [store("a", vec![entry("pr-board", "jlee")])];
        stores[0].failed = Some("curl: (6) Could not resolve host".to_owned());
        let blocks = list(&known(&stores, &[]), None);
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Banner(banner) if banner.output.as_deref() == Some("curl: (6) Could not resolve host")
        )));
        assert_eq!(listing(&blocks).entries.len(), 1);
    }

    #[test]
    fn before_the_first_read_the_store_says_it_is_reading() {
        let loading = Known {
            stores: &[],
            fetched: None,
            abouts: &[],
            customizable: true,
        };
        let blocks = list(&loading, None);
        assert_eq!(
            heading_of(&blocks).count.as_deref(),
            Some("0 · reading the store…")
        );
        assert!(!blocks.iter().any(|block| matches!(block, Block::Empty(_))));
    }

    #[test]
    fn an_entrys_page_adds_through_the_add_page_with_its_link_and_shows_its_about() {
        let stores = [store("a", vec![entry("pr-board", "jlee")])];
        let link = "https://github.com/jlee/pr-board";
        let reading = entry_page(&known(&stores, &[]), link);
        assert!(reading.iter().any(|block| matches!(
            block,
            Block::Text { value } if value == "Reading its ABOUT.md…"
        )));
        let abouts = [StoreAboutRead {
            link: link.to_owned(),
            text: Some("Shows your pull requests.".to_owned()),
        }];
        let blocks = entry_page(&known(&stores, &abouts), link);
        let Some(Block::Header(header)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Header(_)))
        else {
            panic!("a header");
        };
        let primary = header.primary.as_ref().expect("Add…");
        assert_eq!(primary.label, "Add…");
        assert_eq!(
            primary.payload,
            serde_json::json!({ "pkg": format!(":add:{link}") }).to_string()
        );
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Markdown { value } if value == "Shows your pull requests."
        )));
    }

    #[test]
    fn the_tabs_name_installed_with_its_count_and_the_store_and_choose_the_view_you_are_in() {
        let described = |view: View| match tabs(&view, 18) {
            Block::Tabs(tabs) => (
                tabs.options
                    .into_iter()
                    .map(|option| (option.value, option.label))
                    .collect::<Vec<_>>(),
                tabs.chosen,
                tabs.sent.map(|sent| sent.request),
            ),
            _ => panic!("tabs"),
        };
        let both = vec![
            ("installed".to_owned(), "Installed · 18".to_owned()),
            ("store".to_owned(), "Store".to_owned()),
        ];
        let go = Some(PICK_VIEW.to_owned());
        assert_eq!(
            described(View::Installed),
            (both.clone(), "installed".to_owned(), go.clone())
        );
        assert_eq!(
            described(View::Store),
            (both.clone(), "store".to_owned(), go.clone())
        );
        assert_eq!(described(View::Entry("x")), (both, "store".to_owned(), go));
    }

    #[test]
    fn the_filter_keeps_its_own_choices_and_has_neither_store_nor_installed_among_them() {
        let own = FilterChip {
            label: "Yours".into(),
            tag: "yours".into(),
            tone: None,
            sends: None,
        };
        let Block::Filter(filter) = filter("Search", vec![own], Vec::new()) else {
            panic!("a filter")
        };
        assert_eq!(filter.current, None);
        let labels: Vec<_> = filter
            .chips
            .iter()
            .map(|chip| chip.label.as_str())
            .collect();
        assert_eq!(labels, ["Yours"]);
    }
}
