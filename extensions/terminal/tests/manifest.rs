const MANIFEST: &str = include_str!("../mozaic.toml");

fn table(from: &str) -> impl Iterator<Item = &str> {
    MANIFEST
        .lines()
        .skip_while(move |line| *line != from)
        .skip(1)
        .take_while(|line| !line.is_empty())
}

fn preset(id: &str) -> impl Iterator<Item = &str> {
    MANIFEST
        .split("[[preset]]")
        .find(|block| block.contains(&format!("id = \"{id}\"")))
        .expect("the preset is declared")
        .lines()
}

#[test]
fn the_detailed_preset_is_how_a_new_mozaic_starts_and_says_so() {
    let defaults: Vec<&str> = table("[settings]").collect();
    for line in preset("detailed").filter(|line| {
        ["density", "spacing", "keep-open"]
            .iter()
            .any(|key| line.starts_with(key))
    }) {
        assert!(defaults.contains(&line), "Detailed sets {line}");
    }
    assert!(preset("detailed").any(|line| line.contains("the latest five open")));
}
