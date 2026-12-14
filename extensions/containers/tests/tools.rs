use std::path::Path;

fn manifest() -> toml::Table {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("mozaic.toml");
    std::fs::read_to_string(path).unwrap().parse().unwrap()
}

fn tools(manifest: &toml::Table) -> Vec<&str> {
    manifest["tool"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["function"].as_str().unwrap())
        .collect()
}

#[test]
fn your_agent_can_only_ask_to_leave_its_container_never_move_itself() {
    let manifest = manifest();
    let tools = tools(&manifest);
    assert!(tools.contains(&"ask-use-mac"));
    assert!(!tools.contains(&"use-mac"));
}

#[test]
fn no_tool_of_containers_is_marked_as_a_read() {
    let manifest = manifest();
    assert!(
        manifest["tool"]
            .as_array()
            .unwrap()
            .iter()
            .all(|tool| tool.get("reads").is_none())
    );
}

#[test]
fn the_extension_says_in_its_wit_that_the_agent_only_asks() {
    let wit =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("wit/containers.wit"))
            .unwrap();
    assert!(wit.contains("ask-use-mac: func() -> result<_, string>;"));
}
