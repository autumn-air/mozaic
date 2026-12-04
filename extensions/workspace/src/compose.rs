use std::collections::HashMap;

use mozaic_canvas::{Arrangement, View};

use crate::mozaic_workspace::{Template, TemplateGroup, TemplatePanel, TemplatePlace, Workspace};

const TERMINAL: &str = mozaic_terminal::PACKAGE;
const FILE: &str = mozaic_file::PACKAGE;

#[derive(Default)]
pub struct Described {
    pub cwd: Option<String>,
    pub path: Option<String>,
    pub view: Option<String>,
}

pub fn slug(name: &str) -> String {
    let mut slugged = String::new();
    let mut apart = false;
    for character in name.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            if apart && !slugged.is_empty() {
                slugged.push('-');
            }
            apart = false;
            slugged.push(character);
        } else {
            apart = true;
        }
    }
    slugged
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn named(kind: &str, described: &Described) -> String {
    match (kind, &described.path, &described.cwd) {
        (FILE, Some(path), _) => {
            let file = last(path);
            slug(file.rsplit_once('.').map_or(file, |(stem, _)| stem))
        }
        (TERMINAL, _, Some(cwd)) => slug(last(cwd)),
        _ => slug(kind.rsplit(':').next().unwrap_or(kind)),
    }
}

fn unique(wanted: Vec<String>) -> Vec<String> {
    let mut taken: HashMap<String, usize> = HashMap::new();
    wanted
        .into_iter()
        .map(|id| {
            let base = if id.is_empty() {
                "panel".to_owned()
            } else {
                id
            };
            let count = taken.entry(base.clone()).or_default();
            *count += 1;
            if *count == 1 {
                base
            } else {
                format!("{base}-{count}")
            }
        })
        .collect()
}

pub fn compose(
    workspace: &Workspace,
    described: &HashMap<String, Described>,
    arrangement: Option<&Arrangement>,
) -> Template {
    let nothing = Described::default();
    let about = |panel: &str| described.get(panel).unwrap_or(&nothing);
    let ids: HashMap<&str, String> = workspace
        .panels
        .iter()
        .map(|panel| panel.panel.as_str())
        .zip(unique(
            workspace
                .panels
                .iter()
                .map(|panel| named(&panel.kind, about(&panel.panel)))
                .collect(),
        ))
        .collect();
    let kept = |panels: &[String]| -> Vec<String> {
        panels
            .iter()
            .filter_map(|panel| ids.get(panel.as_str()).cloned())
            .collect()
    };
    let panels = workspace
        .panels
        .iter()
        .map(|panel| {
            let Described { cwd, path, view } = about(&panel.panel);
            let file = panel.kind == FILE;
            TemplatePanel {
                id: ids[panel.panel.as_str()].clone(),
                kind: panel.kind.clone(),
                cwd: if panel.kind == TERMINAL {
                    cwd.clone()
                } else {
                    None
                },
                run: None,
                path: if file { path.clone() } else { None },
                view: if file { view.clone() } else { None },
            }
        })
        .collect();
    let collapsed_groups = arrangement.map_or(&[][..], |arranged| &arranged.collapsed[..]);
    Template {
        name: workspace.name.clone(),
        glyph: Some(workspace.glyph.clone()),
        color: Some(workspace.color.clone()),
        panels,
        groups: workspace
            .groups
            .iter()
            .map(|group| TemplateGroup {
                name: group.name.clone(),
                color: Some(group.color.clone()),
                panels: kept(&group.panels),
            })
            .collect(),
        places: arrangement
            .map(|arranged| {
                arranged
                    .panels
                    .iter()
                    .filter_map(|place| {
                        Some(TemplatePlace {
                            panel: ids.get(place.panel.as_str())?.clone(),
                            x: place.x,
                            y: place.y,
                            w: place.w,
                            h: place.h,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        collapsed: arrangement.map_or_else(Vec::new, |arranged| kept(&arranged.collapsed_panels)),
        collapsed_groups: workspace
            .groups
            .iter()
            .filter(|group| collapsed_groups.contains(&group.group))
            .map(|group| group.name.clone())
            .collect(),
        view: Some(
            match arrangement.map(|arranged| arranged.view) {
                Some(View::Lst) => "list",
                _ => "canvas",
            }
            .to_owned(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn workspace() -> Workspace {
        serde_json::from_value(json!({
            "workspace": "workspace:a",
            "name": "Finance UI",
            "glyph": "◆",
            "color": "peach",
            "panels": [
                {"panel": "terminal:1", "kind": "mozaic:terminal"},
                {"panel": "terminal:2", "kind": "mozaic:terminal"},
                {"panel": "file:3", "kind": "mozaic:file"},
            ],
            "groups": [{"group": "group:1", "name": "API", "color": "teal", "panels": ["terminal:2", "file:3"]}],
            "folders": [],
        }))
        .unwrap()
    }

    fn described() -> HashMap<String, Described> {
        let terminal = || Described {
            cwd: Some("/Users/me/source/finance".into()),
            ..Described::default()
        };
        HashMap::from([
            ("terminal:1".into(), terminal()),
            ("terminal:2".into(), terminal()),
            (
                "file:3".into(),
                Described {
                    path: Some("/Users/me/source/finance/Plan Notes.md".into()),
                    view: Some("read".into()),
                    ..Described::default()
                },
            ),
        ])
    }

    fn arrangement() -> Arrangement {
        serde_json::from_value(json!({
            "panels": [
                {"panel": "terminal:1", "x": 0, "y": 0, "w": 720, "h": 460},
                {"panel": "file:3", "x": 760, "y": 0, "w": 600, "h": 400},
                {"panel": "terminal:gone", "x": 9, "y": 9, "w": 9, "h": 9},
            ],
            "camera": null,
            "tabs": {"open": [], "active": null, "tiling": "one"},
            "collapsed": ["group:1"],
            "view": "lst",
            "collapsedPanels": ["file:3"],
            "sections": null,
        }))
        .unwrap()
    }

    #[test]
    fn each_panel_is_named_for_its_folder_or_file_once() {
        let template = compose(&workspace(), &described(), Some(&arrangement()));
        let ids: Vec<&str> = template
            .panels
            .iter()
            .map(|panel| panel.id.as_str())
            .collect();
        assert_eq!(ids, ["finance", "finance-2", "plan-notes"]);
        assert_eq!(
            template.panels[2],
            TemplatePanel {
                id: "plan-notes".into(),
                kind: "mozaic:file".into(),
                cwd: None,
                run: None,
                path: Some("/Users/me/source/finance/Plan Notes.md".into()),
                view: Some("read".into()),
            }
        );
    }

    #[test]
    fn the_workspaces_groups_places_folds_and_view_are_kept_by_those_names() {
        let template = compose(&workspace(), &described(), Some(&arrangement()));
        assert_eq!(template.name, "Finance UI");
        assert_eq!(template.glyph.as_deref(), Some("◆"));
        assert_eq!(template.groups[0].panels, ["finance-2", "plan-notes"]);
        let places: Vec<(&str, i32)> = template
            .places
            .iter()
            .map(|place| (place.panel.as_str(), place.x))
            .collect();
        assert_eq!(places, [("finance", 0), ("plan-notes", 760)]);
        assert_eq!(template.collapsed, ["plan-notes"]);
        assert_eq!(template.collapsed_groups, ["API"]);
        assert_eq!(template.view.as_deref(), Some("list"));
    }

    #[test]
    fn a_workspace_whose_layout_hasnt_loaded_is_still_described() {
        let template = compose(&workspace(), &HashMap::new(), None);
        let ids: Vec<&str> = template
            .panels
            .iter()
            .map(|panel| panel.id.as_str())
            .collect();
        assert_eq!(ids, ["terminal", "terminal-2", "file"]);
        assert!(template.places.is_empty());
        assert_eq!(template.view.as_deref(), Some("canvas"));
    }

    #[test]
    fn a_file_name_comes_from_a_workspaces_name() {
        assert_eq!(slug("Finance UI"), "finance-ui");
        assert_eq!(slug("  ACME — Forms!  "), "acme-forms");
    }
}
