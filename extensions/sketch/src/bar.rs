use mozaic_ui::{Action, Block, Emphasis, MadeBar};
use serde_json::json;

use crate::mozaic_sketch::{Drawing, Home, SketchOpened};
use crate::names::{BUILD, DROP, file_of, last_name, place_in};

pub const PROTOTYPE: &str = "Prototype · stand-in data";

pub const KEEP: &str = "mozaic:sketch/keep";

const YOURS_NAME: &str = "Yours";

fn parent_name(path: &str) -> &str {
    path.rsplit_once('/')
        .map_or(path, |(folder, _)| last_name(folder))
}

fn label(opened: &SketchOpened) -> String {
    let file = &opened.file;
    match file.home {
        Home::Yours => YOURS_NAME.to_owned(),
        _ if opened.maker.is_some() || matches!(file.home, Home::Recent) => "Claude".to_owned(),
        _ => format!(
            "From {}",
            file.project
                .as_deref()
                .map_or_else(|| parent_name(&file.path), last_name)
        ),
    }
}

fn prototype_action(label: &str, request: &str, emphasis: Emphasis, address: &str) -> Action {
    Action {
        label: label.to_owned(),
        request: request.to_owned(),
        payload: json!({ "path": file_of(address) }).to_string(),
        strm: None,
        confirm: None,
        emphasis: Some(emphasis),
        icon: None,
        hint: None,
    }
}

fn keeping(opened: &SketchOpened) -> Option<Action> {
    let file = &opened.file;
    let place = file.project.as_deref().map_or(YOURS_NAME, last_name);
    matches!(file.home, Home::Recent).then(|| Action {
        label: format!("Keep in {place}"),
        request: KEEP.to_owned(),
        payload: json!({ "path": file.path }).to_string(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    })
}

pub fn bar(opened: &SketchOpened, drawing: &Drawing, asks: bool) -> Block {
    let file = &opened.file;
    if place_in(&file.path).is_some() {
        return Block::Made(MadeBar {
            tinted: true,
            maker: None,
            label: Some(PROTOTYPE.to_owned()),
            live: true,
            revision: Some(drawing.revision.clone()),
            actions: vec![
                prototype_action("Build it", BUILD, Emphasis::Primary, &file.path),
                prototype_action("Drop it", DROP, Emphasis::Quiet, &file.path),
            ],
        });
    }
    let maker = opened
        .maker
        .clone()
        .filter(|_| !matches!(file.home, Home::Yours));
    Block::Made(MadeBar {
        tinted: asks && (maker.is_some() || matches!(file.home, Home::Recent)),
        maker,
        label: Some(label(opened)),
        live: asks,
        revision: Some(drawing.revision.clone()),
        actions: keeping(opened).into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mozaic_sketch::{ContentRef, SketchFile};

    fn opened(path: &str) -> SketchOpened {
        SketchOpened {
            file: SketchFile {
                path: path.to_owned(),
                title: "Port chips".to_owned(),
                home: Home::Recent,
                project: None,
            },
            maker: Some("panel:claude".to_owned()),
            pinned: None,
        }
    }

    fn drawing() -> Drawing {
        Drawing {
            title: "Port chips · Prototype".to_owned(),
            blocks: ContentRef::default(),
            revision: "r1".to_owned(),
            problems: Vec::new(),
            ..Drawing::default()
        }
    }

    #[test]
    fn a_prototypes_place_has_a_prototype_bar_with_build_it_and_drop_it_and_no_agent_or_keep() {
        let Block::Made(bar) = bar(&opened("/s/p.sketch.json#place-0"), &drawing(), false) else {
            panic!("a bar");
        };
        assert_eq!(bar.label.as_deref(), Some("Prototype · stand-in data"));
        assert_eq!(bar.maker, None);
        let labels: Vec<&str> = bar.actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Build it", "Drop it"]);
        assert_eq!(bar.actions[0].request, "mozaic:sketch/build-prototype");
        assert_eq!(bar.actions[0].emphasis, Some(Emphasis::Primary));
        assert_eq!(bar.actions[0].payload, r#"{"path":"/s/p.sketch.json"}"#);
        assert_eq!(bar.actions[1].request, "mozaic:sketch/drop-prototype");
        assert_eq!(bar.actions[1].emphasis, Some(Emphasis::Quiet));
        let Block::Made(plain) = super::bar(&opened("/s/p.sketch.json"), &drawing(), false) else {
            panic!("a bar");
        };
        assert_eq!(plain.maker.as_deref(), Some("panel:claude"));
    }
}
