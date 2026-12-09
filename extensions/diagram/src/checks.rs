use std::collections::BTreeSet;

use crate::drawing::{MOST_EDGES, MOST_NODES, holds, worded};
use crate::mozaic_diagram::{Drawing, Edge, Node};

const SLUG_LENGTH: usize = 40;
const SHAPE: &str = "shape";

fn trimmed(text: &str) -> String {
    text.trim().to_owned()
}

fn or_else(text: &str, fallback: &str) -> String {
    Some(trimmed(text))
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

fn checked_node(index: usize, node: Node) -> Result<Node, String> {
    let id = trimmed(&node.id);
    if id.is_empty() {
        return Err(format!("nodes[{index}] needs an `id`"));
    }
    Ok(Node {
        label: or_else(&node.label, &id),
        detail: worded(node.detail),
        id,
        ..node
    })
}

fn checked_edge(index: usize, edge: Edge, ids: &BTreeSet<String>) -> Result<Edge, String> {
    let from = trimmed(&edge.from);
    let to = trimmed(&edge.to);
    for (end, id) in [("from", &from), ("to", &to)] {
        if !ids.contains(id) {
            return Err(format!(
                "edges[{index}].{end} is `{id}`, which no node's `id` is"
            ));
        }
    }
    Ok(Edge {
        from,
        to,
        label: worded(edge.label),
        ..edge
    })
}

pub fn checked(drawing: Drawing) -> Result<Drawing, String> {
    let diagram = trimmed(&drawing.diagram);
    if diagram.is_empty() {
        return Err("a diagram needs a name in `diagram`, such as `bond-codes-flow`".to_owned());
    }
    if drawing.nodes.len() > MOST_NODES {
        return Err(format!("a diagram holds at most {MOST_NODES} nodes"));
    }
    if drawing.edges.len() > MOST_EDGES {
        return Err(format!("a diagram holds at most {MOST_EDGES} edges"));
    }
    let nodes = drawing
        .nodes
        .into_iter()
        .enumerate()
        .map(|(index, node)| checked_node(index, node))
        .collect::<Result<Vec<_>, _>>()?;
    let mut ids = BTreeSet::new();
    for node in &nodes {
        if !ids.insert(node.id.clone()) {
            return Err(format!("two nodes have the `id` `{}`", node.id));
        }
    }
    let edges = drawing
        .edges
        .into_iter()
        .enumerate()
        .map(|(index, edge)| checked_edge(index, edge, &ids))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Drawing {
        label: or_else(&drawing.label, &diagram),
        diagram,
        nodes,
        edges,
    })
}

fn slug(label: &str) -> String {
    let mut slug = String::new();
    for letter in label.trim().chars().flat_map(char::to_lowercase) {
        if letter.is_alphanumeric() {
            slug.push(letter);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let short: String = slug.chars().take(SLUG_LENGTH).collect();
    or_else(short.trim_end_matches('-'), SHAPE)
}

pub fn free_id(drawing: &Drawing, label: &str) -> String {
    let base = slug(label);
    let mut id = base.clone();
    let mut count = 1;
    while holds(drawing, &id) {
        count += 1;
        id = format!("{base}-{count}");
    }
    id
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::drawing::tests::{drawing, flow, ids};

    fn refused(value: Value) -> String {
        checked(drawing(value)).unwrap_err()
    }

    #[test]
    fn a_drawing_is_trimmed_and_a_missing_label_takes_its_name() {
        let drawn = checked(drawing(json!({
            "diagram": "  flow ",
            "label": " ",
            "nodes": [{"id": " a ", "label": ""}, {"id": "b", "label": " B ", "detail": " "}],
            "edges": [{"from": "a ", "to": " b", "label": "  "}],
        })))
        .unwrap();
        assert_eq!(drawn.diagram, "flow");
        assert_eq!(drawn.label, "flow");
        assert_eq!(ids(&drawn), ["a", "b"]);
        assert_eq!(drawn.nodes[0].label, "a");
        assert_eq!(drawn.nodes[1].label, "B");
        assert_eq!(drawn.nodes[1].detail, None);
        assert_eq!(drawn.edges[0].from, "a");
        assert_eq!(drawn.edges[0].label, None);
    }

    #[test]
    fn a_drawing_with_no_name_twin_ids_or_a_loose_edge_is_refused() {
        assert!(
            refused(json!({"diagram": " ", "label": "x", "nodes": [], "edges": []}))
                .contains("name")
        );
        assert_eq!(
            refused(json!({"diagram": "d", "label": "x", "nodes": [
                {"id": "a", "label": "A"}, {"id": "a", "label": "B"}
            ], "edges": []})),
            "two nodes have the `id` `a`"
        );
        assert_eq!(
            refused(
                json!({"diagram": "d", "label": "x", "nodes": [{"id": "a", "label": "A"}],
                "edges": [{"from": "a", "to": "z"}]})
            ),
            "edges[0].to is `z`, which no node's `id` is"
        );
        assert_eq!(
            refused(
                json!({"diagram": "d", "label": "x", "nodes": [{"id": " ", "label": "A"}], "edges": []})
            ),
            "nodes[0] needs an `id`"
        );
    }

    #[test]
    fn a_drawing_past_its_limits_is_refused() {
        let nodes: Vec<Value> = (0..=MOST_NODES)
            .map(|index| json!({"id": format!("n{index}"), "label": "N"}))
            .collect();
        assert!(
            refused(json!({"diagram": "d", "label": "x", "nodes": nodes, "edges": []}))
                .contains("at most")
        );
    }

    #[test]
    fn a_new_shape_takes_a_free_id_from_its_label() {
        let drawing = flow();
        assert_eq!(free_id(&drawing, "Tables"), "tables-2");
        assert_eq!(free_id(&drawing, "GET bond-codes!"), "get-bond-codes");
        assert_eq!(free_id(&drawing, "…"), "shape");
        assert!(free_id(&drawing, &"word ".repeat(30)).len() <= SLUG_LENGTH);
    }
}
