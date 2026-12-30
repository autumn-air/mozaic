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

fn keys_of(preset: &str) -> Vec<&str> {
    MANIFEST
        .split("[[preset]]")
        .find(|block| block.contains(&format!("id = \"{preset}\"")))
        .expect("the preset is declared")
        .split("[preset.settings]")
        .nth(1)
        .expect("the preset sets something")
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(" = ").map(|(key, _)| key))
        .collect()
}

#[test]
fn show_everything_sets_back_each_setting_quiet_changes() {
    let back = keys_of("everything");
    for key in keys_of("quiet") {
        assert!(
            back.contains(&key),
            "Show everything leaves {key} as Quiet set it"
        );
    }
    assert!(MANIFEST.contains("explain-tools = true\nannounce-after = 30\n"));
}

#[test]
fn adding_asks_to_queue_sits_in_its_own_folded_group() {
    assert!(MANIFEST.contains(
        "title = \"Queue\"\nsettings = [\"add-asks-to-queue\"]\norder = 41\nfold = true\n"
    ));
    assert_eq!(MANIFEST.matches("\"add-asks-to-queue\"").count(), 1);
}
