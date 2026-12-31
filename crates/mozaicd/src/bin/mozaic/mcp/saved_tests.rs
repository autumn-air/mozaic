use mozaic_window::ToolKind;
use serde_json::json;

use super::*;

fn tool(name: &str) -> OfferedTool {
    OfferedTool {
        name: name.into(),
        typ: format!("acme:acme/{name}"),
        kind: ToolKind::Query,
        description: "A tool.".into(),
        schema: "{}".into(),
        reads: false,
        strm: None,
        answers: None,
    }
}

fn saved(name: &str) -> Saved {
    Saved {
        name: name.into(),
        description: "Lists cards with no size".into(),
        language: "javascript".into(),
        extension: None,
        script: "return 1;".into(),
        uses: vec!["queue_list_items".into()],
        changes: Vec::new(),
        inputs: Vec::new(),
    }
}

fn names(listed: &[Value]) -> Vec<&str> {
    listed
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect()
}

#[test]
fn a_name_that_is_already_a_tools_cant_be_taken() {
    let offered = vec![tool("queue_next"), tool("agent_read_saved_script")];
    for name in [
        "queue_next",
        "agent_read_saved_script",
        "mozaic_settings",
        "mozaic_run_command",
        "mozaic_run_script",
        "mozaic_save_script",
        "describe",
        "input",
    ] {
        assert!(shadows(name, &offered), "{name}");
    }
    assert!(!shadows("cards_with_no_size", &offered));
}

#[test]
fn a_saved_script_is_listed_under_its_own_name_unless_a_tool_took_it_since() {
    let kept = vec![saved("cards_with_no_size"), saved("queue_next")];
    let listed = listing(&kept, &[tool("queue_next")]);
    assert_eq!(names(&listed), ["cards_with_no_size"]);
    assert_eq!(listed[0]["annotations"]["readOnlyHint"], true);
    let description = listed[0]["description"].as_str().unwrap();
    assert!(
        description.starts_with("Lists cards with no size"),
        "{description}"
    );
    assert_eq!(listed[0]["inputSchema"]["properties"], json!({}));
    assert_eq!(
        clashing(&kept, &[tool("queue_next")])
            .iter()
            .map(|one| one.name.as_str())
            .collect::<Vec<_>>(),
        ["queue_next"]
    );
}

#[test]
fn inputs_are_optional_text_and_nothing_else_is_taken() {
    let mut script = saved("cards");
    script.inputs = vec![Input {
        name: "stage".into(),
        about: "The column to look in".into(),
    }];
    let listed = listing(std::slice::from_ref(&script), &[]);
    assert_eq!(
        listed[0]["inputSchema"]["properties"]["stage"],
        json!({"type": "string", "description": "The column to look in"})
    );
    assert_eq!(given(&script, &Value::Null), Ok(json!({})));
    assert_eq!(
        given(&script, &json!({"stage": "next"})),
        Ok(json!({"stage": "next"}))
    );
    for refused in [json!({"stage": 1}), json!({"other": "x"}), json!([1])] {
        assert!(given(&script, &refused).is_err(), "{refused}");
    }
}

#[test]
fn an_offer_takes_a_name_a_line_a_script_and_the_tools_it_uses() {
    let asked = json!({
        "name": "cards", "description": "Lists.", "script": "return 1;",
        "uses": ["queue_next", "queue_next"],
        "inputs": [{"name": "stage", "about": "Which column"}],
    });
    let read = read_offer(&asked).unwrap();
    assert_eq!(read.uses, ["queue_next"]);
    assert_eq!(read.inputs[0].name, "stage");
    for missing in ["name", "description", "script", "uses"] {
        let mut broken = asked.clone();
        broken.as_object_mut().unwrap().remove(missing);
        let said = read_offer(&broken).unwrap_err();
        assert!(said.contains(missing), "{said}");
    }
}
