use crate::mozaic_canvas::{DockSide, DockedPanel};

const DOCK: &str = "dock:";
const WORKSPACES: &str = "mozaic:workspace/workspaces";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rails {
    pub left: Vec<String>,
    pub top: Vec<String>,
    pub right: Vec<String>,
}

pub fn dock_key(panel: &str) -> String {
    format!("{DOCK}{panel}")
}

pub fn docked_with(docked: Vec<DockedPanel>, panel: &str, kind: &str) -> Vec<DockedPanel> {
    let mut held = docked_without(docked, panel);
    held.push(DockedPanel {
        panel: panel.to_owned(),
        kind: kind.to_owned(),
    });
    held
}

pub fn docked_without(docked: Vec<DockedPanel>, panel: &str) -> Vec<DockedPanel> {
    docked
        .into_iter()
        .filter(|each| each.panel != panel)
        .collect()
}

fn without(keys: Vec<String>, key: &str) -> Vec<String> {
    keys.into_iter().filter(|each| each != key).collect()
}

pub fn railed(rails: Rails, key: &str, side: &DockSide) -> Rails {
    let Rails { left, top, right } = rails;
    let (mut left, top, mut right) = (without(left, key), without(top, key), without(right, key));
    match side {
        DockSide::Left => left.push(key.to_owned()),
        DockSide::Right => right.push(key.to_owned()),
    }
    Rails { left, top, right }
}

pub fn opened(sections: Option<Vec<String>>, key: &str) -> Vec<String> {
    let mut open = sections.unwrap_or_else(|| vec![WORKSPACES.to_owned()]);
    if !open.iter().any(|each| each == key) {
        open.push(key.to_owned());
    }
    open
}

pub fn closed(sections: Option<Vec<String>>, key: &str) -> Vec<String> {
    without(sections.unwrap_or_else(|| vec![WORKSPACES.to_owned()]), key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docked(panels: &[&str]) -> Vec<DockedPanel> {
        panels
            .iter()
            .map(|panel| DockedPanel {
                panel: (*panel).to_owned(),
                kind: "mozaic:terminal".to_owned(),
            })
            .collect()
    }

    fn names(docked: &[DockedPanel]) -> Vec<&str> {
        docked.iter().map(|each| each.panel.as_str()).collect()
    }

    fn keys(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|key| (*key).to_owned()).collect()
    }

    #[test]
    fn a_panel_is_docked_once_and_leaves_the_dock_when_put_back() {
        let held = docked_with(docked(&["panel:a"]), "panel:b", "mozaic:web");
        assert_eq!(names(&held), ["panel:a", "panel:b"]);
        assert_eq!(held[1].kind, "mozaic:web");
        let again = docked_with(held, "panel:a", "mozaic:terminal");
        assert_eq!(names(&again), ["panel:b", "panel:a"]);
        assert_eq!(names(&docked_without(again, "panel:b")), ["panel:a"]);
    }

    #[test]
    fn a_docked_panels_button_goes_to_the_end_of_the_side_asked_and_off_the_others() {
        let rails = Rails {
            left: keys(&["a", "dock:panel:x"]),
            top: keys(&["t"]),
            right: keys(&["b"]),
        };
        let moved = railed(rails, "dock:panel:x", &DockSide::Right);
        assert_eq!(moved.left, keys(&["a"]));
        assert_eq!(moved.top, keys(&["t"]));
        assert_eq!(moved.right, keys(&["b", "dock:panel:x"]));
        let again = railed(moved, "dock:panel:x", &DockSide::Right);
        assert_eq!(again.right, keys(&["b", "dock:panel:x"]));
    }

    #[test]
    fn a_docked_panels_section_opens_after_the_ones_open_and_closes_when_put_back() {
        assert_eq!(
            opened(None, "dock:panel:x"),
            keys(&["mozaic:workspace/workspaces", "dock:panel:x"])
        );
        assert_eq!(
            opened(Some(keys(&["a", "dock:panel:x"])), "dock:panel:x"),
            keys(&["a", "dock:panel:x"])
        );
        assert_eq!(
            closed(Some(keys(&["a", "dock:panel:x"])), "dock:panel:x"),
            keys(&["a"])
        );
        assert_eq!(
            closed(None, "dock:panel:x"),
            keys(&["mozaic:workspace/workspaces"])
        );
        assert_eq!(dock_key("panel:x"), "dock:panel:x");
    }
}
