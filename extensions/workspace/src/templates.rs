use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item};

use crate::mozaic_workspace::{
    Template, TemplateFile, TemplateGroup, TemplatePanel, TemplatePlace,
};

const EXTENSION: &str = "toml";
const OURS: &str = "mozaic:";

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Written {
    workspace: Header,
    #[serde(default, rename = "panel", skip_serializing_if = "Vec::is_empty")]
    panels: Vec<Panel>,
    #[serde(default, rename = "group", skip_serializing_if = "Vec::is_empty")]
    groups: Vec<Group>,
    #[serde(default)]
    layout: Layout,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Header {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    glyph: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    folders: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Panel {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view: Option<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Group {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    panels: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Layout {
    #[serde(default)]
    canvas: Canvas,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Canvas {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    collapsed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    collapsed_groups: Vec<String>,
    #[serde(default)]
    panels: BTreeMap<String, Rect>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rect {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

pub fn path_of(folder: &Path, file: &str) -> Result<PathBuf, String> {
    let named = !file.is_empty()
        && !file.starts_with('.')
        && file
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '));
    if !named {
        return Err(format!(
            "`{file}` can't name a template file: use letters, digits, spaces, `-`, `_`, or `.`"
        ));
    }
    Ok(folder.join(format!("{file}.{EXTENSION}")))
}

pub struct Saved<'a> {
    pub template: &'a Template,
    pub folders: &'a [String],
}

pub fn save(
    folder: &Path,
    file: &str,
    saved: &Saved<'_>,
    home: &Path,
    replace: bool,
) -> Result<(), String> {
    let path = path_of(folder, file)?;
    if !replace && path.exists() {
        return Err(format!("{file}.{EXTENSION} already exists"));
    }
    let text = toml::to_string(&written(saved, home)).map_err(|error| error.to_string())?;
    let text = one_line_places(&text).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("making {}: {error}", folder.display()))?;
    let staged = path.with_extension("toml.saving");
    std::fs::write(&staged, text)
        .and_then(|()| std::fs::rename(&staged, &path))
        .map_err(|error| format!("writing {}: {error}", path.display()))
}

fn one_line_places(text: &str) -> Result<String, toml_edit::TomlError> {
    let mut document: DocumentMut = text.parse()?;
    let places = document
        .get_mut("layout")
        .and_then(|layout| layout.get_mut("canvas"))
        .and_then(|canvas| canvas.get_mut("panels"))
        .and_then(Item::as_table_mut);
    if let Some(places) = places {
        places.set_implicit(false);
        for (mut key, place) in places.iter_mut() {
            key.fmt();
            if let Some(table) = place.as_table() {
                let mut inline = table.clone().into_inline_table();
                inline.fmt();
                *place = Item::Value(toml_edit::Value::InlineTable(inline));
            }
        }
    }
    Ok(document.to_string())
}

pub fn read(folder: &Path, file: &str, home: &Path) -> Result<(Template, Vec<String>), String> {
    let path = path_of(folder, file)?;
    let reading = |error: String| format!("reading {}: {error}", path.display());
    let text = std::fs::read_to_string(&path).map_err(|error| reading(error.to_string()))?;
    let written: Written = toml::from_str(&text).map_err(|error| reading(error.to_string()))?;
    checked(&written).map_err(reading)?;
    let folders = written
        .workspace
        .folders
        .iter()
        .map(|folder| full(folder, home))
        .collect();
    Ok((template(written, home), folders))
}

pub fn list(folder: &Path) -> Vec<TemplateFile> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<TemplateFile> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == EXTENSION)
        })
        .filter_map(|path| {
            let file = path.file_stem()?.to_str()?.to_owned();
            let name = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| toml::from_str::<Written>(&text).ok())
                .map_or_else(|| file.clone(), |written| written.workspace.name);
            Some(TemplateFile { file, name })
        })
        .collect();
    files.sort_by_key(|file| file.name.to_lowercase());
    files
}

fn checked(written: &Written) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    for panel in &written.panels {
        if !ids.insert(panel.id.as_str()) {
            return Err(format!("two panels are named `{}`", panel.id));
        }
        if panel.kind == "file" && panel.path.is_none() {
            return Err(format!("panel `{}` is a file with no `path`", panel.id));
        }
    }
    let known = |id: &String| ids.contains(id.as_str());
    let named = written
        .groups
        .iter()
        .flat_map(|group| &group.panels)
        .chain(&written.layout.canvas.collapsed)
        .chain(written.layout.canvas.panels.keys());
    for id in named {
        if !known(id) {
            return Err(format!("no panel is named `{id}`"));
        }
    }
    let groups: BTreeSet<&str> = written
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    if let Some(name) = written
        .layout
        .canvas
        .collapsed_groups
        .iter()
        .find(|name| !groups.contains(name.as_str()))
    {
        return Err(format!("no group is named `{name}`"));
    }
    Ok(())
}

fn short(path: &str, home: &Path) -> String {
    if home.as_os_str().is_empty() {
        return path.to_owned();
    }
    match Path::new(path).strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.to_owned(),
    }
}

fn full(path: &str, home: &Path) -> String {
    if home.as_os_str().is_empty() {
        return path.to_owned();
    }
    match path.strip_prefix('~') {
        Some("") => home.display().to_string(),
        Some(rest) if rest.starts_with('/') => format!("{}{rest}", home.display()),
        _ => path.to_owned(),
    }
}

fn written(saved: &Saved<'_>, home: &Path) -> Written {
    let Saved { template, folders } = saved;
    let short_one = |path: &str| short(path, home);
    let short = |path: &Option<String>| path.as_deref().map(short_one);
    Written {
        workspace: Header {
            name: template.name.clone(),
            glyph: template.glyph.clone(),
            color: template.color.clone(),
            folders: folders.iter().map(|folder| short_one(folder)).collect(),
        },
        panels: template
            .panels
            .iter()
            .map(|panel| Panel {
                id: panel.id.clone(),
                kind: panel
                    .kind
                    .strip_prefix(OURS)
                    .unwrap_or(&panel.kind)
                    .to_owned(),
                cwd: short(&panel.cwd),
                run: panel.run.clone(),
                path: short(&panel.path),
                view: panel.view.clone(),
            })
            .collect(),
        groups: template
            .groups
            .iter()
            .map(|group| Group {
                name: group.name.clone(),
                color: group.color.clone(),
                panels: group.panels.clone(),
            })
            .collect(),
        layout: Layout {
            canvas: Canvas {
                view: template.view.clone(),
                collapsed: template.collapsed.clone(),
                collapsed_groups: template.collapsed_groups.clone(),
                panels: template
                    .places
                    .iter()
                    .map(|place| {
                        let rect = Rect {
                            x: place.x,
                            y: place.y,
                            w: place.w,
                            h: place.h,
                        };
                        (place.panel.clone(), rect)
                    })
                    .collect(),
            },
        },
    }
}

fn template(written: Written, home: &Path) -> Template {
    let full = |path: Option<String>| path.map(|path| full(&path, home));
    let Written {
        workspace,
        panels,
        groups,
        layout,
    } = written;
    Template {
        name: workspace.name,
        glyph: workspace.glyph,
        color: workspace.color,
        panels: panels
            .into_iter()
            .map(|panel| TemplatePanel {
                id: panel.id,
                kind: if panel.kind.contains(':') {
                    panel.kind
                } else {
                    format!("{OURS}{}", panel.kind)
                },
                cwd: full(panel.cwd),
                run: panel.run,
                path: full(panel.path),
                view: panel.view,
            })
            .collect(),
        groups: groups
            .into_iter()
            .map(|group| TemplateGroup {
                name: group.name,
                color: group.color,
                panels: group.panels,
            })
            .collect(),
        places: layout
            .canvas
            .panels
            .into_iter()
            .map(|(panel, rect)| TemplatePlace {
                panel,
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: rect.h,
            })
            .collect(),
        collapsed: layout.canvas.collapsed,
        collapsed_groups: layout.canvas.collapsed_groups,
        view: layout.canvas.view,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/me";

    fn finance() -> Template {
        Template {
            name: "Finance UI".into(),
            glyph: Some("F".into()),
            color: Some("peach".into()),
            panels: vec![
                TemplatePanel {
                    id: "api".into(),
                    kind: "mozaic:terminal".into(),
                    cwd: Some("/Users/me/source/finance".into()),
                    run: Some("npm start".into()),
                    path: None,
                    view: None,
                },
                TemplatePanel {
                    id: "plan".into(),
                    kind: "mozaic:file".into(),
                    cwd: None,
                    run: None,
                    path: Some("/Users/me/source/finance/plan.md".into()),
                    view: Some("read".into()),
                },
            ],
            groups: vec![TemplateGroup {
                name: "Work".into(),
                color: Some("teal".into()),
                panels: vec!["api".into(), "plan".into()],
            }],
            places: vec![
                TemplatePlace {
                    panel: "api".into(),
                    x: 0,
                    y: 0,
                    w: 640,
                    h: 420,
                },
                TemplatePlace {
                    panel: "plan".into(),
                    x: 680,
                    y: -20,
                    w: 600,
                    h: 400,
                },
            ],
            collapsed: vec!["plan".into()],
            collapsed_groups: Vec::new(),
            view: Some("canvas".into()),
        }
    }

    #[test]
    fn a_saved_workspace_reads_like_d62_and_reads_back_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let home = Path::new(HOME);
        let folders = [
            "/Users/me/source/finance".to_owned(),
            "/tmp/scratch".to_owned(),
        ];
        let finance = finance();
        let saved = Saved {
            template: &finance,
            folders: &folders,
        };
        save(dir.path(), "finance-ui", &saved, home, false).unwrap();
        let text = std::fs::read_to_string(dir.path().join("finance-ui.toml")).unwrap();
        assert_eq!(
            text,
            r#"[workspace]
name = "Finance UI"
glyph = "F"
color = "peach"
folders = ["~/source/finance", "/tmp/scratch"]

[[panel]]
id = "api"
type = "terminal"
cwd = "~/source/finance"
run = "npm start"

[[panel]]
id = "plan"
type = "file"
path = "~/source/finance/plan.md"
view = "read"

[[group]]
name = "Work"
color = "teal"
panels = ["api", "plan"]

[layout.canvas]
view = "canvas"
collapsed = ["plan"]

[layout.canvas.panels]
api = { x = 0, y = 0, w = 640, h = 420 }
plan = { x = 680, y = -20, w = 600, h = 400 }
"#
        );
        assert_eq!(
            read(dir.path(), "finance-ui", home).unwrap(),
            (finance, folders.to_vec())
        );
        assert_eq!(
            list(dir.path()),
            vec![TemplateFile {
                file: "finance-ui".into(),
                name: "Finance UI".into()
            }]
        );
    }

    #[test]
    fn a_template_is_never_saved_over_unless_asked_or_outside_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let home = Path::new(HOME);
        let finance = finance();
        let saved = Saved {
            template: &finance,
            folders: &[],
        };
        save(dir.path(), "finance-ui", &saved, home, false).unwrap();
        let again = save(dir.path(), "finance-ui", &saved, home, false).unwrap_err();
        assert_eq!(again, "finance-ui.toml already exists");
        save(dir.path(), "finance-ui", &saved, home, true).unwrap();
        for file in ["../escape", ".hidden", "", "a/b"] {
            assert!(path_of(dir.path(), file).is_err(), "{file}");
        }
    }

    #[test]
    fn a_hand_written_template_is_checked_and_needs_only_a_name() {
        let dir = tempfile::tempdir().unwrap();
        let home = Path::new(HOME);
        let write = |text: &str| std::fs::write(dir.path().join("t.toml"), text).unwrap();
        write("[workspace]\nname = \"Bare\"\n\n[[panel]]\nid = \"shell\"\ntype = \"terminal\"\n");
        let (bare, folders) = read(dir.path(), "t", home).unwrap();
        assert!(folders.is_empty());
        assert_eq!(bare.panels[0].kind, "mozaic:terminal");
        assert_eq!(bare.panels[0].cwd, None);
        assert!(bare.places.is_empty());
        for (text, reason) in [
            (
                "[workspace]\nname = \"x\"\n[[panel]]\nid = \"a\"\ntype = \"file\"\n",
                "panel `a` is a file with no `path`",
            ),
            (
                "[workspace]\nname = \"x\"\n[[group]]\nname = \"g\"\npanels = [\"ghost\"]\n",
                "no panel is named `ghost`",
            ),
            (
                "[workspace]\nname = \"x\"\n[layout.canvas]\ncollapsed-groups = [\"g\"]\n",
                "no group is named `g`",
            ),
            (
                "[workspace]\nname = \"x\"\n[[panel]]\nid = \"a\"\ntype = \"terminal\"\n[[panel]]\nid = \"a\"\ntype = \"terminal\"\n",
                "two panels are named `a`",
            ),
        ] {
            write(text);
            let refused = read(dir.path(), "t", home).unwrap_err();
            assert!(refused.ends_with(reason), "{refused}");
        }
        write("[workspace]\nname = \"x\"\ncolour = \"red\"\n");
        let typo = read(dir.path(), "t", home).unwrap_err();
        assert!(typo.contains("unknown field `colour`"), "{typo}");
    }

    #[test]
    fn home_is_written_as_a_tilde_and_read_back_in_full() {
        let home = Path::new(HOME);
        assert_eq!(short("/Users/me/source", home), "~/source");
        assert_eq!(short("/Users/me", home), "~");
        assert_eq!(short("/Users/meg/x", home), "/Users/meg/x");
        assert_eq!(full("~/source", home), "/Users/me/source");
        assert_eq!(full("~", home), "/Users/me");
        assert_eq!(full("~other/x", home), "~other/x");
        let unknown = Path::new("");
        assert_eq!(short("/usr", unknown), "/usr");
        assert_eq!(full("~/x", unknown), "~/x");
    }
}
