use mozaic_ui::{
    Action, AskAction, Asked, Block, Emphasis, Grouping, ListEntry, Listing, Row, SectionHeading,
};
use serde_json::json;

use crate::sources::ADDED_SITES_READ;
use crate::urlguard::clean_host;

const TITLE: &str = "Sites it may read";
const ABOUT: &str = "When Read what's new is on, Tune-ups reads these sites as well as Anthropic's pages and a few paper sites, once a week, over https only. Add a host name such as `blog.example.org`; a site on your own network is never read.";

fn requested(name: &str) -> String {
    format!("{}/{name}", crate::mozaic_tune::PACKAGE)
}

fn remove(host: &str) -> Action {
    Action {
        label: "Remove".to_owned(),
        request: requested("remove-site"),
        payload: json!({ "host": host }).to_string(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn entry(host: &str) -> ListEntry {
    ListEntry {
        row: Row {
            tone: None,
            label: host.to_owned(),
            detail: None,
            panel: None,
            at: None,
        },
        actions: vec![remove(host)],
        key: None,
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
        tags: Vec::new(),
        group: None,
        mark: None,
        hint: None,
        detail_lines: None,
        unfold: None,
    }
}

fn add() -> AskAction {
    AskAction {
        label: "Add a site…".to_owned(),
        asked: Asked {
            request: requested("add-site"),
            payload: "{}".to_owned(),
            field: "host".to_owned(),
            placeholder: "blog.example.org".to_owned(),
        },
        strm: None,
        emphasis: Some(Emphasis::Primary),
        open_lines: None,
        open_text: None,
        draft: None,
    }
}

pub fn editor(sites: &[String]) -> Vec<Block> {
    vec![
        Block::Section(SectionHeading {
            rename: None,
            title: TITLE.to_owned(),
            count: (!sites.is_empty()).then(|| sites.len().to_string()),
            folds: Some(3),
            closed: None,
            sort: None,
            actions: Vec::new(),
            priority: None,
            remember: None,
            check: None,
        }),
        Block::Markdown {
            value: ABOUT.to_owned(),
        },
        Block::Listing(Listing {
            selectable: None,
            entries: sites.iter().map(|host| entry(host)).collect(),
            grouping: Grouping::AsGiven,
            fold_in_front: false,
            empty: Some("No sites added".to_owned()),
            reorder: None,
            stacked: None,
            fold_groups: None,
        }),
        Block::Ask(add()),
    ]
}

pub fn added(sites: &[String], typed: &str) -> Result<Vec<String>, String> {
    let host = clean_host(typed).ok_or_else(|| {
        "That isn't a public site name: write a host such as blog.example.org".to_owned()
    })?;
    if sites.contains(&host) {
        return Err(format!("{host} is already on the list"));
    }
    if sites.len() >= ADDED_SITES_READ {
        return Err(format!(
            "Tune-ups reads at most {ADDED_SITES_READ} added sites"
        ));
    }
    let mut now = sites.to_vec();
    now.push(host);
    Ok(now)
}

pub fn removed(sites: &[String], typed: &str) -> Vec<String> {
    sites
        .iter()
        .filter(|each| *each != typed)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_says_what_it_is_has_a_remove_for_each_site_and_asks_for_a_host_to_add() {
        let blocks = editor(&["blog.example.org".to_owned()]);
        let Block::Section(heading) = &blocks[0] else {
            panic!("a section")
        };
        assert_eq!(heading.title, "Sites it may read");
        assert_eq!(heading.count.as_deref(), Some("1"));
        let Block::Listing(listing) = &blocks[2] else {
            panic!("a listing")
        };
        assert_eq!(listing.entries[0].row.label, "blog.example.org");
        assert_eq!(listing.entries[0].actions[0].label, "Remove");
        assert_eq!(
            listing.entries[0].actions[0].payload,
            r#"{"host":"blog.example.org"}"#
        );
        let Block::Ask(ask) = &blocks[3] else {
            panic!("an ask")
        };
        assert_eq!(ask.label, "Add a site…");
        assert_eq!(ask.asked.field, "host");
        assert_eq!(ask.asked.request, "mozaic:tune/add-site");
        let Block::Listing(empty) = &editor(&[])[2] else {
            panic!("a listing")
        };
        assert_eq!(empty.empty.as_deref(), Some("No sites added"));
    }

    #[test]
    fn only_a_public_host_name_is_added_once_and_at_most_eight() {
        let none: Vec<String> = Vec::new();
        assert_eq!(
            added(&none, " https://Blog.Example.org/ ").unwrap(),
            ["blog.example.org"]
        );
        for typed in [
            "localhost",
            "10.0.0.1",
            "wiki.internal",
            "evil.com/x",
            "u@evil.com",
            "",
        ] {
            assert!(added(&none, typed).is_err(), "{typed}");
        }
        let one = vec!["blog.example.org".to_owned()];
        assert!(
            added(&one, "BLOG.example.org")
                .unwrap_err()
                .contains("already")
        );
        let eight: Vec<String> = (0..8).map(|n| format!("s{n}.example.org")).collect();
        assert!(
            added(&eight, "more.example.org")
                .unwrap_err()
                .contains("at most 8")
        );
        assert_eq!(removed(&eight, "s0.example.org").len(), 7);
        assert_eq!(removed(&eight, "nope.example.org").len(), 8);
    }
}
