use mozaic_diagram::{
    AddShape, Connect, Delete, Diagram, DiagramDrawn, Draw, Drawing, Edge, Key, Link, MoveShape,
    Name, Node, Open, Panel as Body, Read, Relabel, RelabelEdge, Reshape, ShapeMoved,
};
use mozaic_test::Rig;
use mozaic_ui::{Block, GraphPoint, NodeShape};
use mozaic_wit_json::WitResult;
use mozaic_workspace::{Panel, PanelAdded, WorkspaceCreated};
use serde_json::Value;

const PACKAGE: &str = "mozaic:diagram";
const WORKSPACES: &str = "mozaic:workspace";
const CLAUDE: &str = "panel:claude";
const ELSEWHERE: &str = "panel:elsewhere";
const DIAGRAM: &str = "panel:diagram";
const FLOW: &str = "bond-codes-flow";

fn rig() -> Rig {
    let rig = Rig::new(&["extensions/diagram", "extensions/workspace"]);
    for (workspace, terminal) in [("w1", CLAUDE), ("w2", ELSEWHERE)] {
        rig.log(
            WORKSPACES,
            &WorkspaceCreated {
                workspace: workspace.into(),
                name: workspace.into(),
                glyph: "W".into(),
                color: "blue".into(),
            },
        );
        added(&rig, workspace, terminal, "mozaic:terminal");
    }
    rig
}

fn added(rig: &Rig, workspace: &str, panel: &str, kind: &str) {
    rig.log(
        WORKSPACES,
        &PanelAdded {
            workspace: workspace.into(),
            panel: Panel {
                panel: panel.into(),
                kind: kind.into(),
            },
        },
    );
}

fn node(id: &str, label: &str, shape: Option<NodeShape>) -> Node {
    Node {
        id: id.into(),
        label: label.into(),
        detail: None,
        tone: None,
        shape,
        change: None,
        at: None,
    }
}

fn edge(from: &str, to: &str, label: Option<&str>) -> Edge {
    Edge {
        from: from.into(),
        to: to.into(),
        label: label.map(str::to_owned),
        ends: None,
        style: None,
        faint: None,
        change: None,
    }
}

fn flow(label: &str) -> Draw {
    Draw {
        diagram: FLOW.into(),
        label: label.into(),
        nodes: vec![
            node("lists", "CheckTypes lists", None),
            node("tables", "CheckType tables", Some(NodeShape::Cylinder)),
            node("page", "Bond Codes page", Some(NodeShape::Stadium)),
        ],
        edges: vec![
            edge("lists", "tables", Some("HasData seed")),
            edge("tables", "page", None),
        ],
    }
}

fn drawn(rig: &Rig, stream: &str, draw: &Draw) -> String {
    match rig.request(stream, draw) {
        WitResult::Ok { value } => value,
        WitResult::Err { value } => panic!("draw refused: {value}"),
    }
}

fn open_shown(rig: &Rig, panel: &str) {
    let wanted = rig.shown_panels().pop().expect("a panel shown");
    let open: Open = serde_json::from_str(&wanted.args).expect("open's payload");
    assert!(matches!(rig.request(panel, &open), WitResult::Ok { .. }));
    added(rig, "w1", panel, PACKAGE);
}

fn on_canvas(rig: &Rig) {
    drawn(rig, CLAUDE, &flow("Where the nine codes come from"));
    open_shown(rig, DIAGRAM);
}

fn diagram(rig: &Rig) -> Drawing {
    rig.query(DIAGRAM, &Diagram {}).expect("a diagram")
}

fn at(rig: &Rig, id: &str) -> Option<GraphPoint> {
    diagram(rig)
        .nodes
        .into_iter()
        .find(|node| node.id == id)
        .and_then(|node| node.at)
}

fn refused<T>(reply: WitResult<T, String>) -> String {
    match reply {
        WitResult::Ok { .. } => panic!("expected a refusal"),
        WitResult::Err { value } => value,
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn drawing_beside_a_terminal_opens_a_bare_diagram_panel_of_its_graph() {
    let rig = rig();
    assert_eq!(
        drawn(&rig, CLAUDE, &flow("Where the nine codes come from")),
        FLOW
    );
    let [wanted] = rig.shown_panels().try_into().expect("one panel shown");
    assert_eq!(wanted.kind, PACKAGE);
    assert_eq!(wanted.key.as_deref(), Some(FLOW));
    assert_eq!(wanted.beside.as_deref(), Some(CLAUDE));
    let args: Value = serde_json::from_str(&wanted.args).expect("args are JSON");
    assert_eq!(args["drawing"]["diagram"], FLOW);

    open_shown(&rig, DIAGRAM);
    assert_eq!(
        rig.query(DIAGRAM, &Name {}),
        "Where the nine codes come from"
    );
    assert_eq!(rig.query(DIAGRAM, &Key {}).as_deref(), Some(FLOW));
    let body: [Block; 1] = rig.query(DIAGRAM, &Body {}).try_into().expect("one block");
    let [Block::Graph(graph)] = body else {
        panic!("expected a graph");
    };
    assert_eq!(graph.nodes.len(), 3);
    assert_eq!(graph.nodes[1].shape, Some(NodeShape::Cylinder));
    assert_eq!(graph.edges[0].label.as_deref(), Some("HasData seed"));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn drawing_again_under_its_name_changes_it_in_place_and_keeps_moved_shapes() {
    let rig = rig();
    on_canvas(&rig);
    assert!(matches!(
        rig.request(
            DIAGRAM,
            &MoveShape {
                node: "tables".into(),
                x: 420,
                y: -30,
            },
        ),
        WitResult::Ok { .. }
    ));
    let [moved]: [ShapeMoved; 1] = rig.facts(DIAGRAM).try_into().expect("one move");
    assert_eq!(moved.node, "tables");

    let mut again = flow("Where the codes come from");
    again
        .nodes
        .push(node("labels", "PaydownCodes.Labels", None));
    drawn(&rig, CLAUDE, &again);
    assert_eq!(rig.facts::<DiagramDrawn>(DIAGRAM).len(), 2);
    assert_eq!(rig.query(DIAGRAM, &Name {}), "Where the codes come from");
    assert_eq!(at(&rig, "tables"), Some(GraphPoint { x: 420, y: -30 }));
    assert_eq!(at(&rig, "labels"), None);
    assert_eq!(diagram(&rig).nodes.len(), 4);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_diagram_in_another_workspace_is_not_drawn_over() {
    let rig = rig();
    on_canvas(&rig);
    drawn(&rig, ELSEWHERE, &flow("Somewhere else"));
    assert_eq!(rig.facts::<DiagramDrawn>(DIAGRAM).len(), 1);
    let wanted = rig.shown_panels().pop().expect("a panel shown");
    assert_eq!(wanted.beside.as_deref(), Some(ELSEWHERE));
    assert_eq!(
        rig.query(DIAGRAM, &Name {}),
        "Where the nine codes come from"
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_drawing_that_does_not_hold_together_is_refused_with_where() {
    let rig = rig();
    let mut loose = flow("Flow");
    loose.edges.push(edge("page", "terminal:acme", None));
    assert_eq!(
        refused(rig.request(CLAUDE, &loose)),
        "edges[2].to is `terminal:acme`, which no node's `id` is"
    );
    assert!(rig.shown_panels().is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn reading_answers_the_workspaces_diagrams_with_moved_shapes() {
    let rig = rig();
    on_canvas(&rig);
    rig.request(
        DIAGRAM,
        &MoveShape {
            node: "page".into(),
            x: 0,
            y: 640,
        },
    );
    let read = |diagram: Option<&str>| {
        rig.request(
            CLAUDE,
            &Read {
                diagram: diagram.map(str::to_owned),
            },
        )
    };
    let WitResult::Ok { value: all } = read(None) else {
        panic!("read refused");
    };
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].diagram, FLOW);
    let page = all[0].nodes.iter().find(|node| node.id == "page").unwrap();
    assert_eq!(page.at, Some(GraphPoint { x: 0, y: 640 }));
    assert!(matches!(read(Some(FLOW)), WitResult::Ok { value } if value.len() == 1));
    assert_eq!(
        refused(read(Some("gone"))),
        "no diagram is named `gone`; this workspace has `bond-codes-flow`"
    );
    let WitResult::Ok { value: elsewhere } = rig.request(ELSEWHERE, &Read { diagram: None }) else {
        panic!("read refused");
    };
    assert!(elsewhere.is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn moving_a_shape_that_is_not_there_or_on_an_empty_panel_is_refused() {
    let rig = rig();
    let empty = MoveShape {
        node: "tables".into(),
        x: 0,
        y: 0,
    };
    assert!(matches!(
        rig.request(DIAGRAM, &Open { drawing: None }),
        WitResult::Ok { .. }
    ));
    assert_eq!(rig.query(DIAGRAM, &Name {}), "Diagram");
    assert_eq!(
        refused(rig.request(DIAGRAM, &empty)),
        "this panel has no diagram yet"
    );
    on_canvas(&rig);
    let missing = MoveShape {
        node: "nope".into(),
        x: 0,
        y: 0,
    };
    assert_eq!(
        refused(rig.request(DIAGRAM, &missing)),
        "the diagram has no shape `nope`"
    );
    assert!(rig.facts::<ShapeMoved>(DIAGRAM).is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn the_editors_requests_add_connect_reshape_relabel_and_delete() {
    let rig = rig();
    on_canvas(&rig);
    let WitResult::Ok { value: id } = rig.request(
        DIAGRAM,
        &AddShape {
            label: "GET bond-codes".into(),
            shape: Some(NodeShape::Parallelogram),
            x: 40,
            y: 300,
        },
    ) else {
        panic!("add refused");
    };
    assert_eq!(id, "get-bond-codes");
    let ok = |reply: WitResult<(), String>| assert!(matches!(reply, WitResult::Ok { .. }));
    ok(rig.request(
        DIAGRAM,
        &Connect {
            from: "tables".into(),
            to: id.clone(),
        },
    ));
    ok(rig.request(
        DIAGRAM,
        &Reshape {
            node: id.clone(),
            shape: NodeShape::Hexagon,
        },
    ));
    ok(rig.request(
        DIAGRAM,
        &Relabel {
            node: id.clone(),
            label: "GET /bond-codes".into(),
        },
    ));
    ok(rig.request(
        DIAGRAM,
        &RelabelEdge {
            from: "tables".into(),
            to: id.clone(),
            label: "reads".into(),
        },
    ));
    let drawing = diagram(&rig);
    let added = drawing.nodes.iter().find(|node| node.id == id).unwrap();
    assert_eq!(added.shape, Some(NodeShape::Hexagon));
    assert_eq!(added.label, "GET /bond-codes");
    assert_eq!(added.at, Some(GraphPoint { x: 40, y: 300 }));
    assert_eq!(drawing.edges[2].label.as_deref(), Some("reads"));

    assert!(matches!(
        rig.request(
            DIAGRAM,
            &Connect {
                from: "tables".into(),
                to: id.clone(),
            },
        ),
        WitResult::Err { .. }
    ));
    ok(rig.request(
        DIAGRAM,
        &Delete {
            nodes: vec!["tables".into()],
            edges: vec![Link {
                from: "lists".into(),
                to: "tables".into(),
            }],
        },
    ));
    let drawing = diagram(&rig);
    assert_eq!(drawing.nodes.len(), 3);
    assert!(drawing.edges.is_empty());
}
