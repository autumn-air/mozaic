use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::UNIX_EPOCH;

use crate::browse::inside;

const KEPT_AT_MOST: usize = 1_000;

pub type Stamp = Option<u128>;

pub fn stamp(folder: &str) -> Stamp {
    std::fs::metadata(folder)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|at| at.as_nanos())
}

struct Listed {
    stamp: Stamp,
    at: u64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Watching {
    pub start: Option<String>,
    pub stop: Vec<String>,
}

#[derive(Default)]
pub struct Listings {
    folders: HashMap<String, HashMap<String, Listed>>,
    roots: BTreeSet<String>,
    next: u64,
}

impl Listings {
    pub fn listed(&mut self, stream: &str, folder: &str, stamp: Stamp) -> Watching {
        self.next += 1;
        let listed = Listed {
            stamp,
            at: self.next,
        };
        self.folders
            .entry(folder.to_owned())
            .or_default()
            .insert(stream.to_owned(), listed);
        let mut watching = Watching::default();
        if self.folders.len() > KEPT_AT_MOST {
            watching.stop.extend(self.forget_oldest());
        }
        if self.roots.iter().any(|root| inside(folder, root)) {
            return watching;
        }
        let covered: Vec<String> = self
            .roots
            .iter()
            .filter(|root| inside(root, folder))
            .cloned()
            .collect();
        self.roots.retain(|root| !covered.contains(root));
        self.roots.insert(folder.to_owned());
        watching.stop.extend(covered);
        watching.start = Some(folder.to_owned());
        watching
    }

    fn forget_oldest(&mut self) -> Option<String> {
        let oldest = self
            .folders
            .iter()
            .min_by_key(|(_, streams)| streams.values().map(|listed| listed.at).max())
            .map(|(folder, _)| folder.clone())?;
        self.folders.remove(&oldest);
        let root = self
            .roots
            .iter()
            .find(|root| inside(&oldest, root))
            .cloned()?;
        let unlisted = !self.folders.keys().any(|folder| inside(folder, &root));
        unlisted.then(|| {
            self.roots.remove(&root);
            root
        })
    }

    pub fn due(
        &mut self,
        root: &str,
        changed: &[String],
        stamp: impl Fn(&str) -> Stamp,
    ) -> BTreeMap<String, Vec<String>> {
        let everything = matches!(changed, [only] if only == root);
        let changed: HashSet<&str> = changed.iter().map(String::as_str).collect();
        let mut looked: Vec<String> = self
            .folders
            .keys()
            .filter(|folder| {
                if everything {
                    inside(folder, root)
                } else {
                    changed.contains(folder.as_str())
                }
            })
            .cloned()
            .collect();
        looked.sort();
        let mut due: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for folder in looked {
            let now = stamp(&folder);
            let Some(streams) = self.folders.get_mut(&folder) else {
                continue;
            };
            for (stream, listed) in streams.iter_mut() {
                if listed.stamp != now {
                    listed.stamp = now;
                    due.entry(stream.clone()).or_default().push(folder.clone());
                }
            }
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: &str = "panel:files";
    const OTHER: &str = "panel:other";

    fn folders(folders: &[&str]) -> Vec<String> {
        folders.iter().map(|folder| (*folder).to_owned()).collect()
    }

    fn stamps(now: &[(&str, u128)]) -> impl Fn(&str) -> Stamp {
        let now: HashMap<String, u128> = now
            .iter()
            .map(|(folder, at)| ((*folder).to_owned(), *at))
            .collect();
        move |folder| now.get(folder).copied()
    }

    #[test]
    fn only_folders_a_stream_listed_reach_it_and_only_when_their_entries_changed() {
        let mut listings = Listings::default();
        listings.listed(FILES, "/repo", Some(1));
        listings.listed(FILES, "/repo/src", Some(1));
        listings.listed(OTHER, "/repo/docs", Some(1));
        let now = stamps(&[("/repo", 1), ("/repo/src", 2), ("/repo/docs", 1)]);
        let built = folders(&["/repo/src", "/repo/target/debug"]);
        let due = listings.due("/repo", &built, &now);
        assert_eq!(
            due,
            BTreeMap::from([(FILES.to_owned(), folders(&["/repo/src"]))])
        );
        assert!(listings.due("/repo", &built, &now).is_empty());
        let docs = folders(&["/repo/docs"]);
        assert!(listings.due("/repo", &docs, &now).is_empty());
        let added = stamps(&[("/repo", 1), ("/repo/src", 2), ("/repo/docs", 3)]);
        let due = listings.due("/repo", &docs, &added);
        assert_eq!(due, BTreeMap::from([(OTHER.to_owned(), docs)]));
    }

    #[test]
    fn each_stream_hears_of_a_folder_it_listed_before_the_change() {
        let mut listings = Listings::default();
        listings.listed(FILES, "/repo", Some(1));
        listings.listed(OTHER, "/repo", Some(2));
        let due = listings.due("/repo", &folders(&["/repo"]), stamps(&[("/repo", 2)]));
        assert_eq!(
            due,
            BTreeMap::from([(FILES.to_owned(), folders(&["/repo"]))])
        );
    }

    #[test]
    fn just_the_root_looks_at_every_folder_listed_in_it_and_a_gone_one_is_heard_once() {
        let mut listings = Listings::default();
        for folder in ["/repo", "/repo/src", "/repo/target", "/notes"] {
            listings.listed(FILES, folder, Some(1));
        }
        let root = folders(&["/repo"]);
        let now = stamps(&[("/repo", 1), ("/repo/src", 2), ("/notes", 5)]);
        let due = listings.due("/repo", &root, &now);
        let expected = folders(&["/repo/src", "/repo/target"]);
        assert_eq!(due, BTreeMap::from([(FILES.to_owned(), expected)]));
        assert!(listings.due("/repo", &root, &now).is_empty());
        let back = stamps(&[("/repo", 1), ("/repo/src", 2), ("/repo/target", 6)]);
        let due = listings.due("/repo", &root, &back);
        assert_eq!(
            due,
            BTreeMap::from([(FILES.to_owned(), folders(&["/repo/target"]))])
        );
    }

    #[test]
    fn one_watch_covers_each_root_and_a_wider_one_replaces_those_inside_it() {
        let mut listings = Listings::default();
        let watching = |start: Option<&str>, stop: &[&str]| Watching {
            start: start.map(str::to_owned),
            stop: folders(stop),
        };
        let mut list = |stream: &str, folder: &str| listings.listed(stream, folder, None);
        assert_eq!(list(FILES, "/repo/src"), watching(Some("/repo/src"), &[]));
        assert_eq!(list(FILES, "/notes"), watching(Some("/notes"), &[]));
        assert_eq!(
            list(FILES, "/repo"),
            watching(Some("/repo"), &["/repo/src"])
        );
        assert_eq!(list(OTHER, "/repo/src/deep"), watching(None, &[]));
        assert_eq!(
            list(FILES, "/repository"),
            watching(Some("/repository"), &[])
        );
    }

    #[test]
    fn listings_past_the_most_kept_forget_the_oldest_and_a_root_left_with_none_stops() {
        let mut listings = Listings::default();
        let mut stopped = listings.listed(FILES, "/old", Some(1)).stop;
        stopped.extend(listings.listed(FILES, "/repo", Some(1)).stop);
        for at in 0..KEPT_AT_MOST {
            if at == 1 {
                stopped.extend(listings.listed(FILES, "/repo", Some(1)).stop);
            }
            stopped.extend(listings.listed(FILES, &format!("/repo/{at}"), Some(1)).stop);
        }
        assert_eq!(stopped, ["/old"]);
        assert_eq!(listings.folders.len(), KEPT_AT_MOST);
        assert!(listings.folders.contains_key("/repo"));
        assert!(!listings.folders.contains_key("/repo/0"));
        assert_eq!(listings.roots, BTreeSet::from(["/repo".to_owned()]));
    }
}
