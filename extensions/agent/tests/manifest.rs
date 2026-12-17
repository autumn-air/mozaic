const MANIFEST: &str = include_str!("../mozaic.toml");

#[test]
fn every_kind_of_tool_content_agent_keeps_is_swept() {
    for kind in [
        "command-output",
        "tool-output",
        "tool-input",
        "tool-diff",
        "tool-image",
    ] {
        let swept = format!("[[swept-content]]\nkind = \"{kind}\"");
        assert!(MANIFEST.contains(&swept), "{kind} is kept but never swept");
    }
}

#[test]
fn screenshots_are_kept_for_7_days_and_500_mb() {
    let declared =
        "[[swept-content]]\nkind = \"tool-image\"\nmax-age = \"7d\"\nmax-size = \"500MB\"";
    assert!(
        MANIFEST.contains(declared),
        "tool-image has no limit of its own"
    );
}
