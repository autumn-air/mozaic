use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Terminal,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub root: String,
    pub common: String,
}

struct Panel {
    kind: Kind,
    place: Option<Place>,
}

pub struct Moved<W> {
    pub started: Option<(String, W)>,
    pub stopped: Option<W>,
}

pub struct Showing {
    pub panel: String,
    pub kind: Kind,
    pub root: String,
}

pub struct Following<W> {
    panels: HashMap<String, Panel>,
    repos: HashMap<String, W>,
}

impl<W> Default for Following<W> {
    fn default() -> Self {
        Following {
            panels: HashMap::new(),
            repos: HashMap::new(),
        }
    }
}

impl<W: Copy> Following<W> {
    pub fn follow(&mut self, panel: &str, kind: Kind) -> bool {
        if let Some(known) = self.panels.get_mut(panel) {
            known.kind = kind;
            return false;
        }
        self.panels
            .insert(panel.to_owned(), Panel { kind, place: None });
        true
    }

    pub fn forget(&mut self, panel: &str) -> Option<Option<W>> {
        let gone = self.panels.remove(panel)?;
        Some(gone.place.and_then(|place| self.released(&place.common)))
    }

    pub fn place(
        &mut self,
        panel: &str,
        place: Option<Place>,
        start: impl FnOnce(&str) -> W,
    ) -> Moved<W> {
        let mut moved = Moved {
            started: None,
            stopped: None,
        };
        let Some(known) = self.panels.get_mut(panel) else {
            return moved;
        };
        let before = std::mem::replace(&mut known.place, place.clone());
        if let Some(place) = place
            && !self.repos.contains_key(&place.common)
        {
            let watch = start(&place.common);
            self.repos.insert(place.common.clone(), watch);
            moved.started = Some((place.common, watch));
        }
        moved.stopped = before.and_then(|before| self.released(&before.common));
        moved
    }

    pub fn stands_in(&self, panel: &str, root: &str) -> bool {
        self.panels
            .get(panel)
            .and_then(|known| known.place.as_ref())
            .is_some_and(|place| place.root == root)
    }

    pub fn showing(&self, common: &str) -> Vec<Showing> {
        let mut showing: Vec<Showing> = self
            .panels
            .iter()
            .filter_map(|(panel, known)| {
                let place = known.place.as_ref()?;
                (place.common == common).then(|| Showing {
                    panel: panel.clone(),
                    kind: known.kind,
                    root: place.root.clone(),
                })
            })
            .collect();
        showing.sort_by(|one, other| one.panel.cmp(&other.panel));
        showing
    }

    fn released(&mut self, common: &str) -> Option<W> {
        let still_shown = self.panels.values().any(|known| {
            known
                .place
                .as_ref()
                .is_some_and(|place| place.common == common)
        });
        if still_shown {
            return None;
        }
        self.repos.remove(common)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(root: &str) -> Option<Place> {
        Some(Place {
            root: root.to_owned(),
            common: "/repo/.git".to_owned(),
        })
    }

    fn started(moved: &Moved<u32>) -> Option<u32> {
        moved.started.as_ref().map(|(_, watch)| *watch)
    }

    #[test]
    fn panels_on_one_repo_share_a_watch_that_stops_with_the_last_of_them() {
        let mut following = Following::default();
        assert!(following.follow("terminal:a", Kind::Terminal));
        assert!(!following.follow("terminal:a", Kind::Terminal));
        following.follow("file:b", Kind::File);
        assert_eq!(
            started(&following.place("terminal:a", at("/repo"), |_| 1)),
            Some(1)
        );
        assert_eq!(
            started(&following.place("file:b", at("/tree"), |_| 2)),
            None
        );
        let roots: Vec<String> = following
            .showing("/repo/.git")
            .into_iter()
            .map(|showing| showing.root)
            .collect();
        assert_eq!(roots, ["/tree", "/repo"]);
        assert_eq!(following.forget("terminal:a"), Some(None));
        assert_eq!(following.forget("file:b"), Some(Some(1)));
        assert_eq!(following.forget("file:b"), None);
    }

    #[test]
    fn a_panel_that_leaves_its_repo_stops_the_watch_and_a_closed_one_starts_none() {
        let mut following = Following::default();
        following.follow("terminal:a", Kind::Terminal);
        following.place("terminal:a", at("/repo"), |_| 1);
        assert_eq!(
            following.place("terminal:a", at("/repo"), |_| 2).stopped,
            None
        );
        assert!(following.stands_in("terminal:a", "/repo"));
        assert_eq!(following.place("terminal:a", None, |_| 3).stopped, Some(1));
        following.forget("terminal:a");
        assert_eq!(
            started(&following.place("terminal:a", at("/repo"), |_| 4)),
            None
        );
    }
}
