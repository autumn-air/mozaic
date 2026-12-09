use mozaic_reactor::{Restarted, Showing};
use mozaic_ui::GraphPoint;
use mozaic_wit_json::{Answer, Event, Fact, WitResult};
use mozaic_workspace::{Workspace, Workspaces};

use crate::checks::{checked, free_id};
use crate::drawing::{self, NOTHING_DRAWN};
use crate::mozaic_diagram::{
    AddShape, AddShapeReply, Connect, ConnectReply, Delete, DeleteReply, Deleted, Diagram,
    DiagramDrawn, Draw, DrawReply, Drawing, Edge, EdgeAdded, EdgeChanged, Link, MoveShape,
    MoveShapeReply, Node, Open, OpenReply, PACKAGE, Reactor, Read, ReadReply, Relabel, RelabelEdge,
    RelabelEdgeReply, RelabelReply, Reshape, ReshapeReply, ShapeAdded, ShapeChanged, ShapeMoved,
};

const MOST_DIAGRAMS: usize = 64;

#[derive(Default)]
pub struct Drawer;

fn panels_near(workspaces: &[Workspace], stream: &str) -> Vec<String> {
    let holding: Vec<&Workspace> = workspaces
        .iter()
        .filter(|workspace| workspace.panels.iter().any(|each| each.panel == stream))
        .collect();
    let near = if holding.is_empty() {
        workspaces.iter().collect()
    } else {
        holding
    };
    near.into_iter()
        .flat_map(|workspace| &workspace.panels)
        .filter(|each| each.kind == PACKAGE)
        .map(|each| each.panel.clone())
        .take(MOST_DIAGRAMS)
        .collect()
}

fn diagrams_near(stream: &str) -> Vec<(String, Drawing)> {
    let workspaces =
        mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {}).unwrap_or_default();
    panels_near(&workspaces, stream)
        .into_iter()
        .filter_map(|panel| {
            let drawing = mozaic_reactor::query(&panel, &Diagram {}).ok().flatten()?;
            Some((panel, drawing))
        })
        .collect()
}

fn named(drawings: Vec<Drawing>, diagram: Option<&str>) -> Result<Vec<Drawing>, String> {
    let Some(name) = diagram.map(str::trim) else {
        return Ok(drawings);
    };
    let names: Vec<String> = drawings
        .iter()
        .map(|drawing| format!("`{}`", drawing.diagram))
        .collect();
    let found: Vec<Drawing> = drawings
        .into_iter()
        .filter(|drawing| drawing.diagram == name)
        .collect();
    match (found.is_empty(), names.is_empty()) {
        (false, _) => Ok(found),
        (true, true) => Err(format!(
            "no diagram is named `{name}`: there are no diagrams in this workspace"
        )),
        (true, false) => Err(format!(
            "no diagram is named `{name}`; this workspace has {}",
            names.join(", ")
        )),
    }
}

fn drawn(payload: Draw, stream: &str, caused_by: &str) -> Result<String, String> {
    let Draw {
        diagram,
        label,
        nodes,
        edges,
    } = payload;
    let drawing = checked(Drawing {
        diagram,
        label,
        nodes,
        edges,
    })?;
    let name = drawing.diagram.clone();
    let existing = diagrams_near(stream)
        .into_iter()
        .find(|(_, each)| each.diagram == name);
    if let Some((panel, _)) = &existing {
        let redrawn = DiagramDrawn {
            drawing: drawing.clone(),
        };
        mozaic_reactor::emit(panel, &redrawn, Some(caused_by))?;
    }
    let showing = Showing {
        key: Some(name.clone()),
        beside: (stream != PACKAGE).then(|| stream.to_owned()),
        line: None,
    };
    let open = Open {
        drawing: Some(drawing),
    };
    mozaic_reactor::show_panel(None, &open, showing)?;
    Ok(name)
}

fn opened(payload: Open, stream: &str, caused_by: &str) -> Result<(), String> {
    let Some(drawing) = payload.drawing else {
        return Ok(());
    };
    let drawing = checked(drawing)?;
    mozaic_reactor::emit(stream, &DiagramDrawn { drawing }, Some(caused_by))
}

fn current(stream: &str) -> Result<Drawing, String> {
    mozaic_reactor::query(stream, &Diagram {})?.ok_or_else(|| NOTHING_DRAWN.to_owned())
}

fn edited<F: Fact>(
    stream: &str,
    caused_by: &str,
    fact: &F,
    change: impl FnOnce(&mut Drawing) -> Result<(), String>,
) -> Result<(), String> {
    let mut drawing = current(stream)?;
    change(&mut drawing)?;
    mozaic_reactor::emit(stream, fact, Some(caused_by))
}

fn shape_added(payload: AddShape, stream: &str, caused_by: &str) -> Result<String, String> {
    let AddShape { label, shape, x, y } = payload;
    let label = label.trim().to_owned();
    if label.is_empty() {
        return Err("a shape needs a label".to_owned());
    }
    let mut drawing = current(stream)?;
    let id = free_id(&drawing, &label);
    let node = Node {
        id: id.clone(),
        label,
        detail: None,
        tone: None,
        shape,
        change: None,
        at: Some(GraphPoint { x, y }),
    };
    drawing::added(&mut drawing, node.clone())?;
    mozaic_reactor::emit(stream, &ShapeAdded { node }, Some(caused_by))?;
    Ok(id)
}

fn arrow(from: String, to: String) -> Edge {
    Edge {
        from,
        to,
        label: None,
        ends: None,
        style: None,
        faint: None,
        change: None,
    }
}

impl Restarted for Drawer {}

impl Reactor for Drawer {
    fn draw(&mut self, event: Event<Draw>) -> Result<Answer<DrawReply>, String> {
        let outcome = drawn(event.payload, &event.stream, &event.id);
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn read(&mut self, event: Event<Read>) -> Result<Answer<ReadReply>, String> {
        let drawings = diagrams_near(&event.stream)
            .into_iter()
            .map(|(_, drawing)| drawing)
            .collect();
        let outcome = named(drawings, event.payload.diagram.as_deref());
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn open(&mut self, event: Event<Open>) -> Result<Answer<OpenReply>, String> {
        let outcome = opened(event.payload, &event.stream, &event.id);
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn move_shape(&mut self, event: Event<MoveShape>) -> Result<Answer<MoveShapeReply>, String> {
        let MoveShape { node, x, y } = event.payload;
        let at = GraphPoint { x, y };
        let fact = ShapeMoved {
            node: node.clone(),
            at: at.clone(),
        };
        let outcome = edited(&event.stream, &event.id, &fact, |drawing| {
            drawing::moved(drawing, &node, at)
        });
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn add_shape(&mut self, event: Event<AddShape>) -> Result<Answer<AddShapeReply>, String> {
        let outcome = shape_added(event.payload, &event.stream, &event.id);
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn connect(&mut self, event: Event<Connect>) -> Result<Answer<ConnectReply>, String> {
        let Connect { from, to } = event.payload;
        let edge = arrow(from, to);
        let fact = EdgeAdded { edge: edge.clone() };
        let outcome = edited(&event.stream, &event.id, &fact, |drawing| {
            drawing::connected(drawing, edge)
        });
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn reshape(&mut self, event: Event<Reshape>) -> Result<Answer<ReshapeReply>, String> {
        let Reshape { node, shape } = event.payload;
        let fact = ShapeChanged {
            node: node.clone(),
            label: None,
            shape: Some(shape),
        };
        let outcome = edited(&event.stream, &event.id, &fact, |drawing| {
            drawing::changed(drawing, &node, None, Some(shape))
        });
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn relabel(&mut self, event: Event<Relabel>) -> Result<Answer<RelabelReply>, String> {
        let Relabel { node, label } = event.payload;
        let label = label.trim().to_owned();
        let fact = ShapeChanged {
            node: node.clone(),
            label: Some(label.clone()),
            shape: None,
        };
        let outcome = edited(&event.stream, &event.id, &fact, |drawing| {
            drawing::changed(drawing, &node, Some(label), None)
        });
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn relabel_edge(
        &mut self,
        event: Event<RelabelEdge>,
    ) -> Result<Answer<RelabelEdgeReply>, String> {
        let RelabelEdge { from, to, label } = event.payload;
        let link = Link { from, to };
        let label = label.trim().to_owned();
        let fact = EdgeChanged {
            link: link.clone(),
            label: label.clone(),
        };
        let outcome = edited(&event.stream, &event.id, &fact, |drawing| {
            drawing::edges_relabelled(drawing, &link, &label)
        });
        Ok(Answer::Now(WitResult::from(outcome)))
    }

    fn delete(&mut self, event: Event<Delete>) -> Result<Answer<DeleteReply>, String> {
        let Delete { nodes, edges } = event.payload;
        let fact = Deleted {
            nodes: nodes.clone(),
            edges: edges.clone(),
        };
        let outcome = edited(&event.stream, &event.id, &fact, |drawing| {
            drawing::deleted(drawing, &nodes, &edges)
        });
        Ok(Answer::Now(WitResult::from(outcome)))
    }
}

#[cfg(test)]
mod tests {
    use mozaic_workspace::Panel;
    use serde_json::json;

    use super::*;
    use crate::drawing::tests::{drawing, flow};

    fn workspace(id: &str, panels: &[(&str, &str)]) -> Workspace {
        Workspace {
            workspace: id.to_owned(),
            name: id.to_owned(),
            glyph: "W".to_owned(),
            color: "blue".to_owned(),
            panels: panels
                .iter()
                .map(|(panel, kind)| Panel {
                    panel: (*panel).to_owned(),
                    kind: (*kind).to_owned(),
                })
                .collect(),
            groups: Vec::new(),
            folders: Vec::new(),
        }
    }

    #[test]
    fn the_diagrams_near_a_panel_are_its_workspaces_or_every_ones_when_it_has_none() {
        let workspaces = [
            workspace(
                "w1",
                &[
                    ("panel:claude", "mozaic:terminal"),
                    ("panel:d1", PACKAGE),
                    ("panel:f", "mozaic:file"),
                ],
            ),
            workspace("w2", &[("panel:d2", PACKAGE)]),
        ];
        assert_eq!(panels_near(&workspaces, "panel:claude"), ["panel:d1"]);
        assert_eq!(panels_near(&workspaces, PACKAGE), ["panel:d1", "panel:d2"]);
    }

    #[test]
    fn reading_by_name_answers_that_diagram_or_says_which_there_are() {
        let other =
            drawing(json!({"diagram": "other", "label": "Other", "nodes": [], "edges": []}));
        let both = || vec![flow(), other.clone()];
        assert_eq!(named(both(), None).unwrap().len(), 2);
        assert_eq!(named(both(), Some(" flow ")).unwrap()[0].diagram, "flow");
        assert_eq!(
            named(both(), Some("gone")).unwrap_err(),
            "no diagram is named `gone`; this workspace has `flow`, `other`"
        );
        assert!(
            named(Vec::new(), Some("gone"))
                .unwrap_err()
                .contains("no diagrams")
        );
    }
}
