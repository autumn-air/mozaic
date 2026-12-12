use mozaic_ui::{Block, EmptyState};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::drawing::{self, NOTHING_DRAWN};
use crate::graph::{graph, redrawn};
use crate::mozaic_diagram::{
    Deleted, DiagramDrawn, DiagramReply, Drawing, EdgeAdded, EdgeChanged, Fold, KeyReply,
    NameReply, PanelReply, ShapeAdded, ShapeChanged, ShapeMoved, Upcasters,
};

const UNNAMED: &str = "Diagram";
const ICON: &str = "diagram";
const NOTHING_YET: &str = "Nothing drawn yet";
const FILL_IT: &str = "Ask your agent to draw it, such as how a request reaches an extension.";

#[derive(Default, Serialize, Deserialize)]
pub struct DiagramPanel {
    drawing: Option<Drawing>,
}

impl DiagramPanel {
    fn edit(
        &mut self,
        change: impl FnOnce(&mut Drawing) -> Result<(), String>,
    ) -> Result<(), String> {
        let drawing = self
            .drawing
            .as_mut()
            .ok_or_else(|| NOTHING_DRAWN.to_owned())?;
        let mut next = drawing.clone();
        change(&mut next)?;
        *drawing = next;
        Ok(())
    }
}

impl Fold for DiagramPanel {
    fn diagram_drawn(&mut self, event: Event<DiagramDrawn>) -> Result<(), String> {
        self.drawing = Some(redrawn(self.drawing.as_ref(), event.payload.drawing));
        Ok(())
    }

    fn shape_moved(&mut self, event: Event<ShapeMoved>) -> Result<(), String> {
        let ShapeMoved { node, at } = event.payload;
        self.edit(|drawing| drawing::moved(drawing, &node, at))
    }

    fn shape_added(&mut self, event: Event<ShapeAdded>) -> Result<(), String> {
        self.edit(|drawing| drawing::added(drawing, event.payload.node))
    }

    fn edge_added(&mut self, event: Event<EdgeAdded>) -> Result<(), String> {
        self.edit(|drawing| drawing::connected(drawing, event.payload.edge))
    }

    fn shape_changed(&mut self, event: Event<ShapeChanged>) -> Result<(), String> {
        let ShapeChanged { node, label, shape } = event.payload;
        self.edit(|drawing| drawing::changed(drawing, &node, label, shape))
    }

    fn edge_changed(&mut self, event: Event<EdgeChanged>) -> Result<(), String> {
        let EdgeChanged { link, label } = event.payload;
        self.edit(|drawing| drawing::edges_relabelled(drawing, &link, &label))
    }

    fn deleted(&mut self, event: Event<Deleted>) -> Result<(), String> {
        let Deleted { nodes, edges } = event.payload;
        self.edit(|drawing| drawing::deleted(drawing, &nodes, &edges))
    }

    fn panel(&self) -> PanelReply {
        match self
            .drawing
            .as_ref()
            .filter(|drawing| !drawing.nodes.is_empty())
        {
            Some(drawing) => vec![Block::Graph(graph(drawing))],
            None => vec![Block::Empty(EmptyState {
                icon: Some(ICON.to_owned()),
                title: NOTHING_YET.to_owned(),
                detail: Some(FILL_IT.to_owned()),
                action: None,
            })],
        }
    }

    fn name(&self) -> NameReply {
        self.drawing
            .as_ref()
            .map_or_else(|| UNNAMED.to_owned(), |drawing| drawing.label.clone())
    }

    fn key(&self) -> KeyReply {
        self.drawing.as_ref().map(|drawing| drawing.diagram.clone())
    }

    fn diagram(&self) -> DiagramReply {
        self.drawing.clone()
    }
}

impl Upcasters for DiagramPanel {}

#[cfg(test)]
mod tests {
    use mozaic_fold::testing::Folded;
    use serde_json::{Value, json};

    use super::*;

    fn folded() -> Folded<DiagramPanel> {
        mozaic_fold::folded!(DiagramPanel, crate::mozaic_diagram)
    }

    fn flow() -> Value {
        json!({
            "diagram": "bond-codes-flow",
            "label": "Where the nine codes come from",
            "nodes": [
                {"id": "lists", "label": "Lists", "change": "added"},
                {"id": "tables", "label": "Tables", "shape": "cylinder"},
                {"id": "page", "label": "Bond Codes page", "shape": "stadium"},
            ],
            "edges": [
                {"from": "lists", "to": "tables", "label": "HasData seed"},
                {"from": "tables", "to": "page"},
            ],
        })
    }

    fn drawn(folded: &mut Folded<DiagramPanel>, drawing: Value) {
        folded.fold("diagram-drawn", json!({ "drawing": drawing }));
    }

    fn at(folded: &Folded<DiagramPanel>, id: &str) -> Value {
        let diagram = folded.ask("diagram", json!({}));
        let nodes = diagram["nodes"].as_array().unwrap();
        nodes
            .iter()
            .find(|node| node["id"] == id)
            .map_or(Value::Null, |node| node["at"].clone())
    }

    #[test]
    fn an_empty_panel_is_named_diagram_and_says_nothing_is_drawn_yet() {
        let folded = folded();
        assert_eq!(folded.ask("name", json!({})), "Diagram");
        assert!(folded.ask("key", json!({})).is_null());
        let body = folded.ask("panel", json!({}));
        assert_eq!(body[0]["_tag"], "empty");
        assert_eq!(body[0]["title"], "Nothing drawn yet");
        assert_eq!(body[0]["icon"], "diagram");
        assert_eq!(
            body[0]["detail"],
            "Ask your agent to draw it, such as how a request reaches an extension."
        );
        assert!(folded.ask("diagram", json!({})).is_null());
    }

    #[test]
    fn a_drawn_diagram_is_its_panels_name_key_and_graph() {
        let mut folded = folded();
        drawn(&mut folded, flow());
        assert_eq!(
            folded.ask("name", json!({})),
            "Where the nine codes come from"
        );
        assert_eq!(folded.ask("key", json!({})), "bond-codes-flow");
        let body = folded.ask("panel", json!({}));
        assert_eq!(body[0]["_tag"], "graph");
        let graph = &body[0];
        assert_eq!(graph["label"], "Where the nine codes come from");
        assert_eq!(graph["nodes"][1]["shape"], "cylinder");
        assert_eq!(graph["nodes"][0]["change"], "added");
        assert_eq!(graph["edges"][0]["style"], "solid");
        assert_eq!(graph["edges"][0]["label"], "HasData seed");
    }

    #[test]
    fn a_moved_shape_stays_put_when_the_diagram_is_drawn_again() {
        let mut folded = folded();
        drawn(&mut folded, flow());
        folded.fold(
            "shape-moved",
            json!({"node": "tables", "at": {"x": 320, "y": -40}}),
        );
        assert_eq!(at(&folded, "tables"), json!({"x": 320, "y": -40}));
        assert_eq!(
            folded.ask("panel", json!({}))[0]["nodes"][1]["at"],
            json!({"x": 320, "y": -40})
        );
        let mut again = flow();
        again["nodes"][1]["label"] = json!("CheckType tables");
        drawn(&mut folded, again);
        assert_eq!(at(&folded, "tables"), json!({"x": 320, "y": -40}));
        assert!(at(&folded, "lists").is_null());
    }

    #[test]
    fn edits_add_connect_reshape_relabel_and_delete() {
        let mut folded = folded();
        drawn(&mut folded, flow());
        folded.fold(
            "shape-added",
            json!({"node": {"id": "endpoint", "label": "GET bond-codes", "shape": "parallelogram", "at": {"x": 10, "y": 400}}}),
        );
        folded.fold(
            "edge-added",
            json!({"edge": {"from": "tables", "to": "endpoint"}}),
        );
        folded.fold(
            "shape-changed",
            json!({"node": "endpoint", "shape": "hexagon"}),
        );
        folded.fold(
            "edge-changed",
            json!({"link": {"from": "tables", "to": "endpoint"}, "label": "reads"}),
        );
        let diagram = folded.ask("diagram", json!({}));
        assert_eq!(diagram["nodes"][3]["shape"], "hexagon");
        assert_eq!(diagram["nodes"][3]["label"], "GET bond-codes");
        assert_eq!(diagram["edges"][2]["label"], "reads");
        folded.fold("deleted", json!({"nodes": ["tables"], "edges": []}));
        let diagram = folded.ask("diagram", json!({}));
        assert_eq!(diagram["nodes"].as_array().unwrap().len(), 3);
        assert_eq!(diagram["edges"], json!([]));
    }

    #[test]
    fn an_edit_that_does_not_fit_is_refused_and_changes_nothing() {
        let mut folded = folded();
        assert!(
            folded
                .try_fold(
                    "shape-moved",
                    json!({"node": "tables", "at": {"x": 0, "y": 0}})
                )
                .is_err()
        );
        drawn(&mut folded, flow());
        assert!(
            folded
                .try_fold("deleted", json!({"nodes": ["tables", "nope"], "edges": []}))
                .is_err()
        );
        assert_eq!(
            folded.ask("diagram", json!({}))["nodes"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
    }
}
