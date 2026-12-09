use mozaic_ui::{EdgeStyle, Graph, GraphEdge, GraphNode};

use crate::mozaic_diagram::{Drawing, Edge, Node};

pub fn redrawn(before: Option<&Drawing>, mut drawing: Drawing) -> Drawing {
    let kept = |id: &str| {
        before
            .and_then(|before| before.nodes.iter().find(|node| node.id == id))
            .and_then(|node| node.at.clone())
    };
    for node in &mut drawing.nodes {
        if node.at.is_none() {
            node.at = kept(&node.id);
        }
    }
    drawing
}

fn graph_node(node: &Node) -> GraphNode {
    GraphNode {
        id: node.id.clone(),
        label: node.label.clone(),
        detail: node.detail.clone(),
        tone: node.tone,
        action: None,
        shape: node.shape,
        change: node.change,
        at: node.at.clone(),
    }
}

fn graph_edge(edge: &Edge) -> GraphEdge {
    GraphEdge {
        from: edge.from.clone(),
        to: edge.to.clone(),
        style: edge.style.unwrap_or(EdgeStyle::Solid),
        faint: edge.faint.unwrap_or(false),
        label: edge.label.clone(),
        ends: edge.ends,
        change: edge.change,
    }
}

pub fn graph(drawing: &Drawing) -> Graph {
    Graph {
        label: drawing.label.clone(),
        nodes: drawing.nodes.iter().map(graph_node).collect(),
        edges: drawing.edges.iter().map(graph_edge).collect(),
    }
}

#[cfg(test)]
mod tests {
    use mozaic_ui::NodeShape;

    use super::*;
    use crate::drawing::moved;
    use crate::drawing::tests::{flow, ids, point};

    #[test]
    fn drawing_again_keeps_where_shapes_were_moved_unless_given_again() {
        let mut before = flow();
        moved(&mut before, "tables", point(40, 300)).unwrap();
        moved(&mut before, "page", point(0, 500)).unwrap();
        let mut again = flow();
        again.nodes.retain(|node| node.id != "page");
        again.nodes[0].at = Some(point(9, 9));
        let drawn = redrawn(Some(&before), again);
        assert_eq!(drawn.nodes[0].at, Some(point(9, 9)));
        assert_eq!(drawn.nodes[1].at, Some(point(40, 300)));
        assert_eq!(ids(&drawn), ["lists", "tables"]);
        assert_eq!(redrawn(None, flow()).nodes[1].at, None);
    }

    #[test]
    fn the_graph_is_the_drawing_with_solid_lines_and_no_clicks_by_default() {
        let mut drawing = flow();
        moved(&mut drawing, "lists", point(5, 6)).unwrap();
        drawing.edges[1].style = Some(EdgeStyle::Dashed);
        let graph = graph(&drawing);
        assert_eq!(graph.label, "The flow");
        assert_eq!(graph.nodes[0].at, Some(point(5, 6)));
        assert_eq!(graph.nodes[1].shape, Some(NodeShape::Cylinder));
        assert!(graph.nodes.iter().all(|node| node.action.is_none()));
        assert_eq!(graph.edges[0].style, EdgeStyle::Solid);
        assert!(!graph.edges[0].faint);
        assert_eq!(graph.edges[1].style, EdgeStyle::Dashed);
        assert_eq!(graph.edges[0].label.as_deref(), Some("seed"));
    }
}
