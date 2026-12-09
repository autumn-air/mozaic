use mozaic_ui::{GraphPoint, NodeShape};

use crate::mozaic_diagram::{Drawing, Edge, Link, Node};

pub const MOST_NODES: usize = 200;
pub const MOST_EDGES: usize = 400;
pub const NOTHING_DRAWN: &str = "this panel has no diagram yet";

pub fn worded(label: Option<String>) -> Option<String> {
    label
        .map(|label| label.trim().to_owned())
        .filter(|label| !label.is_empty())
}

pub fn holds(drawing: &Drawing, id: &str) -> bool {
    drawing.nodes.iter().any(|node| node.id == id)
}

fn node_mut<'d>(drawing: &'d mut Drawing, id: &str) -> Result<&'d mut Node, String> {
    drawing
        .nodes
        .iter_mut()
        .find(|node| node.id == id)
        .ok_or_else(|| format!("the diagram has no shape `{id}`"))
}

fn joins(edge: &Edge, link: &Link) -> bool {
    edge.from == link.from && edge.to == link.to
}

fn no_arrow(link: &Link) -> String {
    format!("no arrow goes from `{}` to `{}`", link.from, link.to)
}

pub fn moved(drawing: &mut Drawing, id: &str, at: GraphPoint) -> Result<(), String> {
    node_mut(drawing, id)?.at = Some(at);
    Ok(())
}

pub fn added(drawing: &mut Drawing, node: Node) -> Result<(), String> {
    if holds(drawing, &node.id) {
        return Err(format!("the diagram already has a shape `{}`", node.id));
    }
    if drawing.nodes.len() >= MOST_NODES {
        return Err(format!("a diagram holds at most {MOST_NODES} nodes"));
    }
    drawing.nodes.push(node);
    Ok(())
}

pub fn connected(drawing: &mut Drawing, edge: Edge) -> Result<(), String> {
    for id in [&edge.from, &edge.to] {
        if !holds(drawing, id) {
            return Err(format!("the diagram has no shape `{id}`"));
        }
    }
    if edge.from == edge.to {
        return Err("an arrow joins two different shapes".to_owned());
    }
    let link = Link {
        from: edge.from.clone(),
        to: edge.to.clone(),
    };
    if drawing.edges.iter().any(|each| joins(each, &link)) {
        return Err(format!(
            "an arrow already goes from `{}` to `{}`",
            link.from, link.to
        ));
    }
    if drawing.edges.len() >= MOST_EDGES {
        return Err(format!("a diagram holds at most {MOST_EDGES} edges"));
    }
    drawing.edges.push(edge);
    Ok(())
}

pub fn changed(
    drawing: &mut Drawing,
    id: &str,
    label: Option<String>,
    shape: Option<NodeShape>,
) -> Result<(), String> {
    let label = label.map(|label| label.trim().to_owned());
    if label.as_deref() == Some("") {
        return Err("a shape needs a label".to_owned());
    }
    let node = node_mut(drawing, id)?;
    if let Some(label) = label {
        node.label = label;
    }
    if shape.is_some() {
        node.shape = shape;
    }
    Ok(())
}

pub fn edges_relabelled(drawing: &mut Drawing, link: &Link, label: &str) -> Result<(), String> {
    let label = worded(Some(label.to_owned()));
    let mut found = false;
    for edge in drawing.edges.iter_mut().filter(|edge| joins(edge, link)) {
        edge.label.clone_from(&label);
        found = true;
    }
    if found { Ok(()) } else { Err(no_arrow(link)) }
}

pub fn deleted(drawing: &mut Drawing, ids: &[String], links: &[Link]) -> Result<(), String> {
    if ids.is_empty() && links.is_empty() {
        return Err("there is nothing to delete".to_owned());
    }
    if let Some(id) = ids.iter().find(|id| !holds(drawing, id)) {
        return Err(format!("the diagram has no shape `{id}`"));
    }
    if let Some(link) = links
        .iter()
        .find(|link| !drawing.edges.iter().any(|edge| joins(edge, link)))
    {
        return Err(no_arrow(link));
    }
    drawing.nodes.retain(|node| !ids.contains(&node.id));
    drawing.edges.retain(|edge| {
        !ids.contains(&edge.from)
            && !ids.contains(&edge.to)
            && !links.iter().any(|link| joins(edge, link))
    });
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use serde_json::{Value, json};

    use super::*;

    pub fn drawing(value: Value) -> Drawing {
        serde_json::from_value(value).expect("a drawing")
    }

    pub fn flow() -> Drawing {
        drawing(json!({
            "diagram": "flow",
            "label": "The flow",
            "nodes": [
                {"id": "lists", "label": "Lists"},
                {"id": "tables", "label": "Tables", "shape": "cylinder"},
                {"id": "page", "label": "Page", "shape": "stadium"},
            ],
            "edges": [
                {"from": "lists", "to": "tables", "label": "seed"},
                {"from": "tables", "to": "page"},
            ],
        }))
    }

    pub fn point(x: i32, y: i32) -> GraphPoint {
        GraphPoint { x, y }
    }

    pub fn ids(drawing: &Drawing) -> Vec<&str> {
        drawing.nodes.iter().map(|node| node.id.as_str()).collect()
    }

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
            label: None,
            ends: None,
            style: None,
            faint: None,
            change: None,
        }
    }

    fn link(from: &str, to: &str) -> Link {
        Link {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    #[test]
    fn moving_a_shape_sets_where_it_sits_and_one_not_there_is_refused() {
        let mut drawing = flow();
        assert!(moved(&mut drawing, "nope", point(0, 0)).is_err());
        moved(&mut drawing, "page", point(-20, 30)).unwrap();
        assert_eq!(drawing.nodes[2].at, Some(point(-20, 30)));
    }

    #[test]
    fn a_shape_is_added_once_and_joined_once_to_another() {
        let mut drawing = flow();
        let node = Node {
            id: "rows".to_owned(),
            label: "Rows".to_owned(),
            detail: None,
            tone: None,
            shape: None,
            change: None,
            at: Some(point(10, 20)),
        };
        added(&mut drawing, node.clone()).unwrap();
        assert!(added(&mut drawing, node).is_err());
        connected(&mut drawing, edge("page", "rows")).unwrap();
        assert!(connected(&mut drawing, edge("page", "rows")).is_err());
        assert!(connected(&mut drawing, edge("page", "page")).is_err());
        assert!(connected(&mut drawing, edge("page", "nope")).is_err());
        connected(&mut drawing, edge("rows", "page")).unwrap();
        assert_eq!(drawing.edges.len(), 4);
    }

    #[test]
    fn a_shape_takes_a_new_label_or_outline_and_keeps_the_rest() {
        let mut drawing = flow();
        changed(&mut drawing, "tables", Some(" Rows ".to_owned()), None).unwrap();
        assert_eq!(drawing.nodes[1].label, "Rows");
        assert_eq!(drawing.nodes[1].shape, Some(NodeShape::Cylinder));
        changed(&mut drawing, "tables", None, Some(NodeShape::Hexagon)).unwrap();
        assert_eq!(drawing.nodes[1].label, "Rows");
        assert_eq!(drawing.nodes[1].shape, Some(NodeShape::Hexagon));
        assert!(changed(&mut drawing, "tables", Some(" ".to_owned()), None).is_err());
        assert!(changed(&mut drawing, "nope", None, Some(NodeShape::Circle)).is_err());
    }

    #[test]
    fn an_arrows_words_change_and_empty_words_take_them_off() {
        let mut drawing = flow();
        let seed = link("lists", "tables");
        edges_relabelled(&mut drawing, &seed, "HasData seed").unwrap();
        assert_eq!(drawing.edges[0].label.as_deref(), Some("HasData seed"));
        edges_relabelled(&mut drawing, &seed, " ").unwrap();
        assert_eq!(drawing.edges[0].label, None);
        assert!(edges_relabelled(&mut drawing, &link("tables", "lists"), "x").is_err());
    }

    #[test]
    fn deleting_a_shape_takes_its_arrows_with_it() {
        let mut drawing = flow();
        deleted(&mut drawing, &["tables".to_owned()], &[]).unwrap();
        assert_eq!(ids(&drawing), ["lists", "page"]);
        assert!(drawing.edges.is_empty());
        let mut drawing = flow();
        let read = link("tables", "page");
        deleted(&mut drawing, &[], std::slice::from_ref(&read)).unwrap();
        assert_eq!(drawing.edges.len(), 1);
        assert!(deleted(&mut drawing, &[], &[read]).is_err());
        assert!(deleted(&mut drawing, &["nope".to_owned()], &[]).is_err());
        assert!(deleted(&mut drawing, &[], &[]).is_err());
        assert_eq!(drawing.nodes.len(), 3);
    }
}
