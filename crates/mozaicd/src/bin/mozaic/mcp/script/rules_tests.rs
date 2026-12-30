use serde_json::json;
use tempfile::TempDir;

use super::*;

struct Home {
    dir: TempDir,
}

impl Home {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn write(&self, path: &str, text: &str) -> PathBuf {
        let file = self.dir.path().join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    }

    fn places(&self, start: &str) -> Places {
        let root = self.dir.path();
        std::fs::create_dir_all(root.join(start)).unwrap();
        Places {
            managed: root.join("managed"),
            user: Some(root.join("user")),
            start: Some(root.join(start)),
        }
    }

    fn rules(&self) -> Rules {
        Rules::read(&self.places("work"))
    }
}

fn denying(rule: &str) -> String {
    json!({"permissions": {"deny": [rule]}}).to_string()
}

#[test]
fn no_settings_files_refuse_nothing() {
    assert_eq!(Home::new().rules().refusal(READS, "git_branches"), None);
}

#[test]
fn every_settings_file_can_deny_a_tool() {
    for path in [
        "managed/managed-settings.json",
        "managed/managed-settings.d/10-team.json",
        "user/settings.json",
        "work/.claude/settings.json",
        "work/.claude/settings.local.json",
    ] {
        let home = Home::new();
        let file = home.write(path, &denying("mcp__mozaic__git_branches"));
        assert_eq!(
            home.rules().refusal(READS, "git_branches"),
            Some(format!(
                "a script can't call git_branches, as a permission rule in {} denies it",
                file.display()
            )),
            "{path}"
        );
        assert_eq!(home.rules().refusal(READS, "queue_next"), None, "{path}");
    }
}

#[test]
fn an_ask_rule_says_to_call_the_tool_on_its_own() {
    let home = Home::new();
    let file = home.write(
        "user/settings.json",
        &json!({"permissions": {"ask": ["mcp__mozaic__git_branches"]}}).to_string(),
    );
    assert_eq!(
        home.rules().refusal(READS, "git_branches"),
        Some(format!(
            "a script can't call git_branches, as a permission rule in {} asks about it. Call the tool on its own, outside a script, where the rule can ask",
            file.display()
        ))
    );
}

#[test]
fn a_tool_both_denied_and_asked_about_is_said_to_be_denied() {
    let home = Home::new();
    home.write(
        "user/settings.json",
        &json!({"permissions": {"ask": ["mcp__mozaic"]}}).to_string(),
    );
    home.write("work/.claude/settings.json", &denying("mcp__mozaic"));
    let said = home.rules().refusal(READS, "git_branches").unwrap();
    assert!(said.ends_with("denies it"), "{said}");
}

#[test]
fn rules_cover_a_tool_by_name_by_server_and_by_pattern() {
    for rule in [
        "mcp__mozaic",
        "mcp__mozaic__*",
        "mcp__mozaic__git_*",
        "mcp__mozaic__*_branches",
        "mcp__*",
        "*",
        "mcp__mozaic__git_branches(repo:x)",
    ] {
        let home = Home::new();
        home.write("user/settings.json", &denying(rule));
        assert!(
            home.rules().refusal(READS, "git_branches").is_some(),
            "{rule}"
        );
    }
}

#[test]
fn rules_about_other_tools_and_allow_rules_refuse_nothing() {
    for rule in [
        "mcp__mozaic-act",
        "mcp__mozaic-act__git_branches",
        "mcp__mozaic__git",
        "mcp__mozaic__git_branches_all",
        "mcp__mozaic__queue_*",
        "mcp__other__*",
        "Bash(*)",
        "Read(.env)",
    ] {
        let home = Home::new();
        home.write("user/settings.json", &denying(rule));
        assert_eq!(home.rules().refusal(READS, "git_branches"), None, "{rule}");
    }
    let home = Home::new();
    home.write(
        "user/settings.json",
        &json!({"permissions": {"allow": ["mcp__mozaic"]}}).to_string(),
    );
    assert_eq!(home.rules().refusal(READS, "git_branches"), None);
}

#[test]
fn a_session_in_a_subfolder_still_obeys_the_repositorys_rules() {
    let home = Home::new();
    home.write("repo/.git/HEAD", "ref: refs/heads/main\n");
    home.write(
        "repo/.claude/settings.local.json",
        &denying("mcp__mozaic__git_branches"),
    );
    let rules = Rules::read(&home.places("repo/crates/inner"));
    assert!(rules.refusal(READS, "git_branches").is_some());
}

#[test]
fn a_worktree_obeys_the_main_checkouts_rules() {
    let home = Home::new();
    let git_dir = home.dir.path().join("main/.git/worktrees/topic");
    home.write("main/.git/worktrees/topic/commondir", "../..\n");
    home.write("topic/.git", &format!("gitdir: {}\n", git_dir.display()));
    home.write(
        "main/.claude/settings.local.json",
        &denying("mcp__mozaic__git_branches"),
    );
    let rules = Rules::read(&home.places("topic"));
    assert!(rules.refusal(READS, "git_branches").is_some());
}

#[test]
fn a_file_that_isnt_settings_refuses_every_tool_and_quotes_none_of_it() {
    for text in [
        "{\"permissions\": {\"deny\": [}",
        "// secret\n{}",
        "{\"env\": {\"TOKEN\": \"secret\"},}",
        "[\"secret\"]",
        "{\"permissions\": \"secret\"}",
        "{\"permissions\": {\"deny\": \"secret\"}}",
        "{\"permissions\": {\"ask\": [1]}}",
    ] {
        let home = Home::new();
        let file = home.write("work/.claude/settings.json", text);
        assert_eq!(
            home.rules().refusal(READS, "git_branches"),
            Some(format!(
                "a script can't call git_branches, as {} couldn't be read as settings, so its permission rules aren't known. Call the tool on its own, outside a script",
                file.display()
            )),
            "{text}"
        );
    }
}

#[test]
fn a_settings_file_that_cant_be_opened_refuses_every_tool() {
    let home = Home::new();
    std::fs::create_dir_all(home.dir.path().join("user/settings.json")).unwrap();
    assert!(home.rules().refusal(READS, "git_branches").is_some());
}

#[test]
fn an_empty_file_has_no_rules() {
    let home = Home::new();
    home.write("user/settings.json", "\n");
    assert_eq!(home.rules().refusal(READS, "git_branches"), None);
}
