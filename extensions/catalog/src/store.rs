use crate::mozaic_catalog::{Store, StoreEntry};
use std::collections::BTreeSet;
use std::fmt::Write;

const SECTION: &str = "## Extensions";
const GITHUB: &str = "https://github.com/";
const RAW: &str = "https://raw.githubusercontent.com";
const RAW_HOST: &str = "raw.githubusercontent.com";
pub const ABOUT_FILE: &str = "ABOUT.md";
pub const LISTING_STEPS: &str =
    "https://github.com/autumn-air/mozaic/blob/main/docs/extensions/store.md#get-yours-listed";

#[derive(Debug, PartialEq, Eq)]
pub enum View<'a> {
    Installed,
    Store,
    Entry(&'a str),
}

const STORE: &str = ":store";
const ENTRY: &str = ":store:";

pub fn view_of(pkg: Option<&str>) -> View<'_> {
    match pkg {
        Some(STORE) => View::Store,
        Some(entry) => entry
            .strip_prefix(ENTRY)
            .map_or(View::Installed, View::Entry),
        None => View::Installed,
    }
}

pub fn store_pkg() -> String {
    STORE.to_owned()
}

pub fn entry_pkg(link: &str) -> String {
    format!("{ENTRY}{link}")
}

fn entry(line: &str) -> Option<StoreEntry> {
    let rest = line
        .trim_start()
        .strip_prefix("- ")
        .or_else(|| line.trim_start().strip_prefix("* "))?;
    let (name, rest) = rest.strip_prefix('[')?.split_once("](")?;
    let (link, rest) = rest.split_once(')')?;
    let linked = link.starts_with("https://") || link.starts_with("http://");
    (linked && !name.trim().is_empty()).then(|| StoreEntry {
        name: name.trim().to_owned(),
        link: link.trim().to_owned(),
        summary: rest.trim_start().trim_start_matches(':').trim().to_owned(),
    })
}

pub fn entries(markdown: &str) -> Vec<StoreEntry> {
    let listed = markdown
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case(SECTION));
    let mut inside = !listed;
    let mut found = Vec::new();
    for line in markdown.lines() {
        if line.starts_with('#') {
            inside = !listed || line.trim().eq_ignore_ascii_case(SECTION);
        } else if inside {
            found.extend(entry(line));
        }
    }
    found
}

fn repo_of(link: &str) -> Option<(&str, &str)> {
    let path = link.strip_prefix(GITHUB)?;
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?;
    Some((owner, repo.strip_suffix(".git").unwrap_or(repo)))
}

pub fn owner_of(link: &str) -> Option<&str> {
    repo_of(link).map(|(owner, _)| owner)
}

pub fn about_url(link: &str) -> Option<String> {
    let (owner, repo) = repo_of(link)?;
    Some(format!("{RAW}/{owner}/{repo}/HEAD/{ABOUT_FILE}"))
}

pub fn without_pictures(markdown: &str) -> String {
    markdown
        .lines()
        .filter(|line| !line.trim_start().starts_with("!["))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

pub fn settled(before: &[Store], read: Vec<Store>) -> Vec<Store> {
    read.into_iter()
        .map(|store| {
            match (
                &store.failed,
                before.iter().find(|old| old.url == store.url),
            ) {
                (Some(_), Some(old)) => Store {
                    entries: old.entries.clone(),
                    ..store
                },
                _ => store,
            }
        })
        .collect()
}

pub fn label_of(url: &str) -> String {
    let bare = url.split_once("://").map_or(url, |(_, rest)| rest);
    let mut parts = bare.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(RAW_HOST), Some(owner), Some(repo)) => format!("{owner}/{repo}"),
        _ => bare.to_owned(),
    }
}

const GUIDE_LIMIT: usize = 60;

fn store_line(entry: &StoreEntry) -> String {
    let said = if entry.summary.is_empty() {
        String::new()
    } else {
        format!(" {}", entry.summary)
    };
    format!(
        "- **{}** (in the store, not installed):{said} Repo: {}\n",
        entry.name, entry.link
    )
}

fn is_installed(entry: &StoreEntry, installed: &[&str]) -> bool {
    let repo = repo_of(&entry.link).map(|(_, repo)| repo);
    installed.iter().any(|name| {
        name.eq_ignore_ascii_case(&entry.name)
            || repo.is_some_and(|repo| name.eq_ignore_ascii_case(repo))
    })
}

pub fn guide_section(read: Option<&[Store]>, installed: &[&str]) -> String {
    let Some(stores) = read else {
        return "## In the stores\n\nNo store has been read yet. A read has just started: run `mozaic guide` again in a few seconds, or open Extensions, then Store.\n".to_owned();
    };
    let mut seen = BTreeSet::new();
    let entries: Vec<&StoreEntry> = stores
        .iter()
        .flat_map(|store| &store.entries)
        .filter(|entry| !is_installed(entry, installed) && seen.insert(entry.link.as_str()))
        .collect();
    let mut text = format!("## In the stores, not installed ({})\n\n", entries.len());
    if stores.is_empty() {
        text.push_str("The `store-links` setting names no store page.\n");
    }
    for store in stores {
        if let Some(why) = &store.failed {
            let _ = writeln!(text, "Couldn't read {}: {why}\n", store.url);
        }
    }
    for entry in entries.iter().take(GUIDE_LIMIT) {
        text.push_str(&store_line(entry));
    }
    if entries.len() > GUIDE_LIMIT {
        let _ = writeln!(
            text,
            "- And {} more: open Extensions, then Store.",
            entries.len() - GUIDE_LIMIT
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(url: &str, entries: &[(&str, &str, &str)]) -> Store {
        Store {
            url: url.to_owned(),
            entries: entries
                .iter()
                .map(|(name, link, summary)| StoreEntry {
                    name: (*name).to_owned(),
                    link: (*link).to_owned(),
                    summary: (*summary).to_owned(),
                })
                .collect(),
            failed: None,
        }
    }

    #[test]
    fn the_guide_lists_a_store_entry_with_its_repo_and_sentence_as_not_installed() {
        let stores = [listed(
            "https://s/a.md",
            &[(
                "pr-watch",
                "https://github.com/me/pr-watch",
                "Watches pull requests.",
            )],
        )];
        let text = guide_section(Some(&stores), &["git"]);
        assert!(text.contains("## In the stores, not installed (1)"));
        assert!(text.contains(
            "- **pr-watch** (in the store, not installed): Watches pull requests. Repo: https://github.com/me/pr-watch\n"
        ));
    }

    #[test]
    fn the_guide_leaves_out_what_is_installed_and_what_two_stores_both_list() {
        let both = [
            ("git", "https://github.com/me/git", "Git."),
            ("x", "https://github.com/me/x", "X."),
        ];
        let stores = [listed("a", &both), listed("b", &both[1..])];
        let text = guide_section(Some(&stores), &["git"]);
        assert!(text.contains("(1)"));
        assert!(!text.contains("**git**"));
        assert_eq!(text.matches("**x**").count(), 1);
    }

    #[test]
    fn the_guide_says_when_no_store_has_been_read_and_how_to_fill_it() {
        let text = guide_section(None, &[]);
        assert!(text.contains("No store has been read yet"));
        assert!(text.contains("run `mozaic guide` again"));
        assert!(text.contains("Extensions, then Store"));
    }

    #[test]
    fn the_guide_says_which_page_could_not_be_read_and_stops_at_a_limit() {
        let many: Vec<(String, String)> = (0..GUIDE_LIMIT + 3)
            .map(|n| (format!("e{n}"), format!("https://github.com/me/e{n}")))
            .collect();
        let borrowed: Vec<(&str, &str, &str)> = many
            .iter()
            .map(|(n, l)| (n.as_str(), l.as_str(), ""))
            .collect();
        let mut stores = vec![listed("a", &borrowed)];
        stores.push(Store {
            failed: Some("offline".to_owned()),
            ..listed("b", &[])
        });
        let text = guide_section(Some(&stores), &[]);
        assert!(text.contains("Couldn't read b: offline"));
        assert!(text.contains("- And 3 more"));
        assert_eq!(
            text.matches("(in the store, not installed)").count(),
            GUIDE_LIMIT
        );
    }

    const PAGE: &str = "# Extension store\n\n- [not-listed](https://example.com/x): above the list.\n\n## Extensions\n\n- [pr-board](https://github.com/jlee/pr-board): your open pull requests as a board in a sidebar.\n* [port-names](https://github.com/mira-k/port-names.git) : names each port.\n- [no-link]: nothing to open\n- [local](file:///tmp/x): not a web link\n\n## Get yours listed\n\n- [pr-board](https://github.com/you/pr-board): an example.\n";

    #[test]
    fn a_store_page_lists_the_lines_under_its_extensions_heading_only() {
        let names: Vec<String> = entries(PAGE).into_iter().map(|each| each.name).collect();
        assert_eq!(names, ["pr-board", "port-names"]);
        let first = &entries(PAGE)[0];
        assert_eq!(first.link, "https://github.com/jlee/pr-board");
        assert_eq!(
            first.summary,
            "your open pull requests as a board in a sidebar."
        );
        assert_eq!(entries(PAGE)[1].summary, "names each port.");
    }

    #[test]
    fn a_page_without_an_extensions_heading_lists_every_line_and_an_empty_one_lists_none() {
        let bare = "- [a](https://github.com/x/a): one.\n- [b](https://github.com/x/b): two.";
        assert_eq!(entries(bare).len(), 2);
        let empty = "## Extensions\n\nNo extensions are listed yet. Yours could be the first.\n";
        assert!(entries(empty).is_empty());
        assert!(entries("").is_empty());
    }

    #[test]
    fn the_owner_and_about_file_come_from_a_github_link() {
        assert_eq!(owner_of("https://github.com/jlee/pr-board"), Some("jlee"));
        assert_eq!(
            owner_of("https://github.com/mira-k/port-names.git/"),
            Some("mira-k")
        );
        assert_eq!(owner_of("https://github.com/jlee"), None);
        assert_eq!(owner_of("https://gitlab.com/jlee/pr-board"), None);
        assert_eq!(
            about_url("https://github.com/mira-k/port-names.git").as_deref(),
            Some("https://raw.githubusercontent.com/mira-k/port-names/HEAD/ABOUT.md")
        );
        assert_eq!(about_url("https://example.com/a/b"), None);
    }

    #[test]
    fn a_store_is_named_by_its_repository_or_its_address() {
        assert_eq!(
            label_of(
                "https://raw.githubusercontent.com/autumn-air/mozaic/main/docs/extensions/store.md"
            ),
            "autumn-air/mozaic"
        );
        assert_eq!(label_of("file:///tmp/mine.md"), "/tmp/mine.md");
    }

    #[test]
    fn a_page_that_cannot_be_read_keeps_the_entries_it_listed_before() {
        let listed = |url: &str, name: &str, failed: Option<&str>| Store {
            url: url.to_owned(),
            entries: vec![StoreEntry {
                name: name.to_owned(),
                link: format!("https://github.com/x/{name}"),
                summary: String::new(),
            }],
            failed: failed.map(str::to_owned),
        };
        let before = [listed("a", "old", None), listed("b", "kept", None)];
        let read = vec![
            Store {
                entries: Vec::new(),
                ..listed("a", "", Some("offline"))
            },
            listed("b", "new", None),
            Store {
                entries: Vec::new(),
                ..listed("c", "", Some("offline"))
            },
        ];
        let settled = settled(&before, read);
        let names: Vec<Vec<&str>> = settled
            .iter()
            .map(|store| {
                store
                    .entries
                    .iter()
                    .map(|entry| entry.name.as_str())
                    .collect()
            })
            .collect();
        assert_eq!(names, [vec!["old"], vec!["new"], vec![]]);
        assert_eq!(settled[0].failed.as_deref(), Some("offline"));
    }

    #[test]
    fn an_about_loses_its_picture_lines_until_remote_pictures_are_shown() {
        let about = "Shows pull requests.\n\n![board](screenshots/board.png \"The board\")\n\nAdd it and open it.";
        assert_eq!(
            without_pictures(about),
            "Shows pull requests.\n\n\nAdd it and open it."
        );
    }

    #[test]
    fn the_view_comes_from_what_the_app_shows() {
        assert_eq!(view_of(None), View::Installed);
        assert_eq!(view_of(Some("mozaic:git")), View::Installed);
        assert_eq!(view_of(Some(":store")), View::Store);
        let link = "https://github.com/jlee/pr-board";
        assert_eq!(view_of(Some(&entry_pkg(link))), View::Entry(link));
    }
}
