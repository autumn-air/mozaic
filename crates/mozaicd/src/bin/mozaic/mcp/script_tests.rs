use mozaic_window::ToolKind;

use super::*;

fn tool(name: &str, typ: &str, reads: bool) -> OfferedTool {
    OfferedTool {
        name: name.into(),
        typ: typ.into(),
        kind: ToolKind::Query,
        description: "A tool.".into(),
        schema: json!({"type": "object", "properties": {}, "required": []}).to_string(),
        reads,
        strm: None,
        answers: Some(json!({"type": "string"}).to_string()),
    }
}

fn toolbox() -> Toolbox {
    ruled(Rules::default())
}

fn ruled(rules: Rules) -> Toolbox {
    let offered = vec![
        tool("git_branches", "mozaic:git/branches", true),
        tool("file_show", "mozaic:file/show", false),
        tool("slots_status", "acme:slots/status", false),
        tool("queue_next", "mozaic:queue/next", true),
        tool("queue_next", "acme:queue/next", true),
        tool("mozaic_change_setting", "acme:mozaic/change-setting", true),
        tool("mozaic_run_script", "acme:mozaic/run-script", true),
    ];
    Toolbox::new(offered, rules)
}

fn why_not(name: &str) -> String {
    match toolbox().find(name) {
        Ok(_) => panic!("{name} can be called"),
        Err(reason) => reason,
    }
}

#[test]
fn a_script_calls_the_reading_tools_and_mozaics_own() {
    assert!(matches!(
        toolbox().find("git_branches"),
        Ok(Found::Extension(_))
    ));
    assert!(matches!(
        toolbox().find("mozaic_settings"),
        Ok(Found::Core(CoreTool::Settings))
    ));
}

#[test]
fn mozaics_own_changes_unconfirmed_tools_and_the_script_tool_cant_be_called() {
    for name in ["unconfirmed", "mozaic_run_script"] {
        assert!(
            why_not(name).starts_with("Mozaic has no tool a script can call named"),
            "{name}"
        );
    }
    for name in [
        "mozaic_change_setting",
        "mozaic_apply_preset",
        "mozaic_run_command",
    ] {
        assert_eq!(
            why_not(name),
            format!(
                "a script can't call {name}, as it can send out or change what your agent may do. Call {name} on its own, outside a script"
            )
        );
    }
}

#[test]
fn a_rule_on_the_acting_tools_keeps_a_change_out() {
    let toolbox = ruled(Rules::of_deny("mcp__mozaic-act__file_show"));
    assert!(toolbox.find("file_show").is_err());
    assert!(toolbox.find("git_branches").is_ok());
    let toolbox = ruled(Rules::of_deny("mcp__mozaic-act"));
    assert!(toolbox.find("file_show").is_err());
    assert!(toolbox.find("git_branches").is_ok());
}

#[test]
fn a_name_two_extensions_offer_says_which_two() {
    assert_eq!(
        why_not("queue_next"),
        "a script can't call queue_next, as mozaic:queue and acme:queue both offer it"
    );
}

#[test]
fn describing_a_tool_answers_its_argument_and_answer_schemas() {
    let described = toolbox().describe("git_branches").unwrap();
    assert_eq!(described["answers"], json!({"type": "string"}));
    assert_eq!(
        described["arguments"]["properties"]["terminal"]["type"],
        "string"
    );
    assert_eq!(
        toolbox().describe("mozaic_settings").unwrap()["answers"],
        Value::Null
    );
}

#[test]
fn a_tool_a_rule_covers_is_neither_called_nor_described() {
    let toolbox = ruled(Rules::of_deny("mcp__mozaic__git_branches"));
    let refused =
        "a script can't call git_branches, as a permission rule in settings.json denies it";
    assert_eq!(toolbox.find("git_branches").err().unwrap(), refused);
    assert_eq!(toolbox.describe("git_branches").unwrap_err(), refused);
    assert!(toolbox.find("mozaic_settings").is_ok());
}

struct Silent;

impl Tools for Silent {
    fn call(&mut self, _tool: &str, _arguments: &str, _left: Duration) -> Called {
        not_run(Ok("null".to_owned()))
    }
}

#[test]
fn a_string_comes_back_as_it_is_and_too_long_a_result_is_refused_whole() {
    let limits = Limits {
        characters: 10,
        ..LIMITS
    };
    let code = Code::built_in().unwrap();
    let text = |script: &str| ran(&code, script, limits, Silent).returned;
    assert_eq!(text("return 'héllo';"), Ok("héllo".to_owned()));
    assert_eq!(text("return;"), Ok("Nothing.".to_owned()));
    assert_eq!(
        text("return 'x'.repeat(11);").unwrap_err(),
        "the script returned 11 characters, over the limit of 10. Return less: filter the answers, pick fields, or count them"
    );
    assert_eq!(
        text("throw new Error('y'.repeat(20));").unwrap_err(),
        "line 1: yy\n(an error of 28 characters, cut at 10)"
    );
}

#[test]
fn the_result_names_the_tools_called_apart_from_what_the_script_returned() {
    let answered = result(
        Ok("done".to_owned()),
        &[("git_branches".to_owned(), 2), ("queue_next".to_owned(), 1)],
    );
    assert_eq!(answered["content"][0]["text"], "done");
    assert_eq!(
        answered["content"][1]["text"],
        "Tools this script called: git_branches ×2, queue_next ×1."
    );
    assert_eq!(
        answered["_meta"]["mozaic/calls"],
        json!({"git_branches": 2, "queue_next": 1})
    );
    assert_eq!(answered["isError"], Value::Null);
    let failed = result(Err("no".to_owned()), &[]);
    assert_eq!(failed["isError"], true);
    assert_eq!(
        failed["content"][1]["text"],
        "Tools this script called: none."
    );
}

fn language_of(listed: &Value) -> &Value {
    &listed["inputSchema"]["properties"]["language"]["enum"]
}

#[test]
fn the_tool_names_the_languages_there_are_now() {
    let alone = listing(&[]);
    assert_eq!(*language_of(&alone), json!(["javascript"]));
    assert_eq!(alone["description"], DESCRIPTION);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("mozaic.toml"),
        "[[script-engine]]\nlanguage = \"lines\"\nfile = \"engine.wasm\"\ndescription = \"One\\ncall a line.\\u202e\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("engine.wasm"), "wasm").unwrap();
    let declared = engines::declared(&[Installed {
        package: "me:lines".to_owned(),
        folder: dir.path().to_owned(),
        added: false,
    }]);
    let listed = listing(&declared);
    assert_eq!(*language_of(&listed), json!(["javascript", "lines"]));
    let description = listed["description"].as_str().unwrap();
    assert!(
        description.ends_with("lines, from me:lines: One call a line."),
        "{description}"
    );
    assert_eq!(listed["annotations"]["readOnlyHint"], true);
}

fn with_escaped_engine(folder: &Path) -> Extension {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("engine.wasm"), "wasm").unwrap();
    std::fs::write(
        folder.join("mozaic.toml"),
        "[[\"script\\u002dengine\"]]\nlanguage = \"lines\"\nfile = \"engine.wasm\"\ndescription = \"One.\"\n",
    )
    .unwrap();
    serde_json::from_value(json!({
        "pkg": "kim:lines", "version": "0.1.0", "description": null, "source": "yours",
        "replacesShipped": false, "folder": folder, "reactor": false, "facts": [],
        "requests": [], "queries": [], "hears": [], "settings": false, "apps": [],
        "scratches": [], "tools": [], "uses": []
    }))
    .unwrap()
}

fn from_outside(dir: &Path) -> [Extension; 2] {
    let download = with_escaped_engine(&crate::downloads::folder_of(dir, "kim:lines"));
    let cloned = dir.join("extensions/lines");
    let added = with_escaped_engine(&cloned);
    for args in [
        ["init", "--quiet"].as_slice(),
        &["config", mozaicd::ADDED, "https://example.com/x"],
    ] {
        crate::downloads::git(&cloned, args);
    }
    [download, added]
}

#[test]
fn an_engine_from_outside_waits_however_its_manifest_spells_it() {
    let dir = tempfile::tempdir().unwrap();
    for extension in from_outside(dir.path()) {
        let why = engines::pick(&declared(&[extension]), "lines").unwrap_err();
        assert!(why.contains("isn't confirmed"), "{why}");
    }
}

#[test]
fn an_engine_from_outside_that_appears_between_two_looks_waits() {
    let dir = tempfile::tempdir().unwrap();
    for extension in from_outside(dir.path()) {
        let manifest = Path::new(&extension.folder).join("mozaic.toml");
        let engine = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(&manifest, "").unwrap();
        let found = installed_as(&extension);
        std::fs::write(&manifest, engine).unwrap();
        let why = engines::pick(&engines::declared(&[found]), "lines").unwrap_err();
        assert!(why.contains("isn't confirmed"), "{why}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn javascript_is_chosen_without_looking_for_an_engine() {
    for language in [Value::Null, json!("javascript")] {
        assert!(
            Engine::chosen(&language).await.unwrap().is_none(),
            "{language}"
        );
    }
    assert_eq!(
        Engine::chosen(&json!(3)).await.err().unwrap(),
        "say `language` as a name, such as javascript"
    );
}

#[test]
fn only_an_added_extensions_engine_counts_as_reading_text_someone_else_wrote() {
    let engine = |added| Engine {
        declared: Declared {
            found: Installed {
                package: "me:lines".to_owned(),
                folder: "/nowhere".into(),
                added,
            },
            row: crate::engines::Row {
                language: "lines".to_owned(),
                file: "lines.wasm".to_owned(),
                description: "One.".to_owned(),
            },
        },
        wasm: Vec::new(),
    };
    assert_eq!(engine(false).note(), None);
    let note = engine(true).note().unwrap();
    assert_eq!(note.what, "what the lines engine from me:lines wrote");
    assert_eq!(
        untrusted(&[note]),
        ["what the lines engine from me:lines wrote"]
    );
}

#[test]
fn a_saved_script_calls_only_the_tools_it_listed_and_still_under_todays_rules() {
    let listed = Some(vec!["git_branches".to_owned()]);
    let saved = toolbox().limited_to(listed.clone());
    assert!(saved.find("git_branches").is_ok());
    let refused = match saved.find("mozaic_settings") {
        Ok(_) => panic!("mozaic_settings wasn't listed"),
        Err(refused) => refused,
    };
    assert!(refused.contains("only the tools it listed"), "{refused}");
    assert!(saved.describe("mozaic_settings").is_err());
    let denied = ruled(Rules::of_deny("mcp__mozaic__git_branches")).limited_to(listed);
    assert!(
        denied
            .find("git_branches")
            .is_err_and(|why| why.contains("permission rule"))
    );
}

#[test]
fn a_script_cant_save_or_answer_for_you() {
    for name in ["mozaic_save_script", "agent_answer_ask"] {
        assert!(toolbox().find(name).is_err(), "{name}");
    }
}

#[test]
fn a_rule_on_scripts_covers_saved_scripts_too() {
    assert_eq!(covered("cards", &Rules::default()), None);
    let said = covered("cards", &Rules::of_deny("mcp__mozaic__mozaic_run_script")).unwrap();
    assert!(said.contains("permission rule"), "{said}");
}
