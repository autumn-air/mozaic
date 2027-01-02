use std::path::Path;

use serde_json::{Value, json};

use crate::showme;

pub const SCRIPT: &str = "exec claude -p --strict-mcp-config --mcp-config \"$7\" --disable-slash-commands --no-session-persistence --setting-sources \"\" --settings '{\"autoMemoryEnabled\":false}' --permission-mode dontAsk --tools \"$1\" --allowedTools \"$2\" --disallowedTools \"$3\" --max-turns \"$4\" --output-format json --system-prompt \"$5\" --model \"$6\" < \"$0\"";

pub const TOOLS: &str = "Read,Write";

const READS: &str = "mcp__mozaic__catalog_about,mcp__mozaic__catalog_guide,mcp__mozaic__sketch_see_panel,mcp__mozaic__sketch_format,mcp__mozaic__sketch_check,mcp__mozaic__workspace_list_panels";

pub const DENIED: &str = "Bash,NotebookEdit,WebFetch,WebSearch,mcp__mozaic-act";

pub const TURNS: &str = "30";

pub const SERVER: &str = "mozaic";

pub const SYSTEM: &str = "You show a person how to use one thing an extension adds to Mozaic, in a short sketch page. You may read files, use Mozaic's read tools, and write the one sketch file you are told to write; you can do nothing else, and you never change any other file. Your final answer is one short line and nothing else.";

pub const PROMPT: &str = "Show me how to use this thing the {name} extension adds to Mozaic: {label}.{detail}\n\nWrite a short sketch page that shows me, in plain words, how to get there and use it:\n1. Read `catalog_about` named {name} for what the extension does, and `sketch_format` for how a sketch is written.\n2. Take a picture of the place where I'd use it with `sketch_see_panel` (a sidebar app's id looks like `app:mozaic:{name}/<section id>`, and `workspace_list_panels` lists open panels), then look at the PNG it answers with `Read`. Put the picture in the sketch as an `image` block with the PNG's full path and an `alt` that says what it shows.\n3. Write the sketch to exactly {file} with `Write`, and nowhere else. It is a sketch file, `{\"sketch\": 1, \"title\": ..., \"blocks\": [...]}`, titled `{title}`: a markdown block of 3 to 5 short numbered steps that say what to click or type and what happens, and the picture. Speak to me as \"you\". Leave out any Ask again button: Mozaic adds it.\n\nYour whole final answer is one short line saying what the page shows.";

pub fn prompt(name: &str, line: &showme::Line, file: &str) -> String {
    let detail = line
        .detail
        .as_deref()
        .map(|detail| format!(" It says: {detail}"))
        .unwrap_or_default();
    PROMPT
        .replace("{name}", name)
        .replace("{label}", &line.label)
        .replace("{detail}", &detail)
        .replace("{file}", file)
        .replace("{title}", &showme::panel_title(&line.label))
}

pub fn allowed(file: &str) -> String {
    format!("Read,Edit(//{}),{READS}", file.trim_start_matches('/'))
}

fn data_folder(socket: &str) -> String {
    Path::new(socket)
        .parent()
        .map(|folder| folder.display().to_string())
        .unwrap_or_default()
}

pub fn mcp_config(bin: &str, socket: &str, config: &str, cache: &str) -> String {
    json!({
        "mcpServers": {
            SERVER: {
                "command": format!("{}/mozaic", bin.trim_end_matches('/')),
                "args": ["mcp", "reads"],
                "env": {
                    "MOZAIC_SOCKET": socket,
                    "MOZAIC_DATA_DIR": data_folder(socket),
                    "MOZAIC_CONFIG_DIR": config,
                    "MOZAIC_CACHE_DIR": cache,
                },
            }
        }
    })
    .to_string()
}

pub fn arguments(prompt_file: &str, model: &str, mcp: &str, file: &str) -> Vec<String> {
    let allowed = allowed(file);
    [
        "-c",
        SCRIPT,
        prompt_file,
        TOOLS,
        &allowed,
        DENIED,
        TURNS,
        SYSTEM,
        model,
        mcp,
    ]
    .iter()
    .map(|argument| (*argument).to_owned())
    .collect()
}

pub fn answer(output: &str) -> Result<String, String> {
    let said: Value = serde_json::from_str(output.trim())
        .map_err(|_| "Claude's answer wasn't JSON".to_owned())?;
    let text = said["result"].as_str().unwrap_or_default().trim();
    if said["is_error"].as_bool().unwrap_or(false) {
        return Err(format!("Claude stopped: {text}"));
    }
    Ok(text.to_owned())
}

fn again(pkg: &str, feature: &str) -> Value {
    json!({
        "action": {
            "label": "Ask again",
            "request": "mozaic:catalog/show-me",
            "payload": { "pkg": pkg, "feature": feature, "again": true },
            "strm": crate::mozaic_catalog::PACKAGE,
            "emphasis": "quiet",
        }
    })
}

fn is_again(block: &Value) -> bool {
    block["action"]["request"] == "mozaic:catalog/show-me"
}

fn kept_pictures(value: &mut Value, keep: &mut impl FnMut(&str) -> Option<String>) {
    match value {
        Value::Object(object) => {
            if let Some(Value::String(path)) = object
                .get_mut("image")
                .and_then(|image| image.get_mut("path"))
                && path.starts_with('/')
                && let Some(kept) = keep(path)
            {
                *path = kept;
            }
            for inner in object.values_mut() {
                kept_pictures(inner, keep);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| kept_pictures(item, keep)),
        _ => {}
    }
}

pub fn finished(
    written: &str,
    line: &showme::Line,
    pkg: &str,
    mut keep: impl FnMut(&str) -> Option<String>,
) -> Result<String, String> {
    let mut sketch: Value = serde_json::from_str(written)
        .map_err(|error| format!("what your agent wrote isn't JSON: {error}"))?;
    let Some(object) = sketch.as_object_mut() else {
        return Err("what your agent wrote isn't a sketch".to_owned());
    };
    object.insert("title".to_owned(), json!(showme::panel_title(&line.label)));
    let mut blocks = match object.remove("blocks") {
        Some(Value::Array(blocks)) => blocks,
        _ => return Err("what your agent wrote has no blocks".to_owned()),
    };
    blocks.retain(|block| !is_again(block));
    blocks.push(again(pkg, &line.id));
    object.insert("blocks".to_owned(), Value::Array(blocks));
    object.entry("sketch").or_insert(json!(1));
    kept_pictures(&mut sketch, &mut keep);
    serde_json::to_string_pretty(&sketch).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};

    use super::*;

    fn line() -> showme::Line {
        showme::Line {
            id: "search".into(),
            label: "Search a terminal with ?".into(),
            detail: Some("Type ? at an empty prompt".into()),
        }
    }

    const FILE: &str = "/home/me/.config/mozaic/show-me/mozaic-terminal/search.sketch.json";

    #[test]
    fn the_prompt_names_the_thing_the_file_and_the_title_and_leaves_no_blanks() {
        let text = prompt("terminal", &line(), FILE);
        for needed in [
            "the terminal extension adds to Mozaic: Search a terminal with ?.",
            "It says: Type ? at an empty prompt",
            FILE,
            "`Show me · Search a terminal with ?`",
            "sketch_see_panel",
            "catalog_about",
            "Leave out any Ask again button",
        ] {
            assert!(text.contains(needed), "{needed}");
        }
        assert!(!text.contains("{name}") && !text.contains("{file}") && !text.contains("{detail}"));
        assert!(!text.contains("{{"));
    }

    #[test]
    fn the_run_may_read_look_with_mozaics_read_tools_and_write_only_the_one_file() {
        let allowed = allowed(FILE);
        assert!(allowed.starts_with(&format!("Read,Edit(/{FILE})")));
        assert_eq!(allowed.matches("Edit(").count(), 1);
        assert!(!allowed.contains("Write"));
        for tool in [
            "mcp__mozaic__sketch_see_panel",
            "mcp__mozaic__catalog_about",
        ] {
            assert!(allowed.contains(tool), "{tool}");
        }
        assert!(!allowed.contains("Bash") && !allowed.contains("NotebookEdit"));
        assert!(!allowed.contains("mozaic-act") && !allowed.contains("__terminal"));
        assert_eq!(TOOLS, "Read,Write");
        for denied in [
            "Bash",
            "NotebookEdit",
            "WebFetch",
            "WebSearch",
            "mozaic-act",
        ] {
            assert!(DENIED.contains(denied), "{denied}");
        }
    }

    #[test]
    fn the_run_reaches_mozaics_reads_through_one_server_and_only_it() {
        let config: Value = serde_json::from_str(&mcp_config(
            "/mozaic/bin/",
            "/data/mozaicd.sock",
            "/config",
            "/cache",
        ))
        .unwrap();
        let servers = config["mcpServers"].as_object().unwrap();
        assert_eq!(servers.len(), 1);
        let server = &servers[SERVER];
        assert_eq!(server["command"], "/mozaic/bin/mozaic");
        assert_eq!(server["args"], json!(["mcp", "reads"]));
        assert_eq!(
            server["env"],
            json!({
                "MOZAIC_SOCKET": "/data/mozaicd.sock",
                "MOZAIC_DATA_DIR": "/data",
                "MOZAIC_CONFIG_DIR": "/config",
                "MOZAIC_CACHE_DIR": "/cache",
            })
        );
    }

    #[test]
    fn the_answer_is_the_result_text_unless_claude_stopped_on_an_error() {
        let said = json!({"is_error": false, "result": " Shows the steps.\n"});
        assert_eq!(answer(&said.to_string()).unwrap(), "Shows the steps.");
        let failed = json!({"is_error": true, "result": "Not signed in"});
        assert!(
            answer(&failed.to_string())
                .unwrap_err()
                .contains("Not signed in")
        );
        assert!(answer("nope").unwrap_err().contains("wasn't JSON"));
    }

    #[test]
    fn the_arguments_pin_the_tools_the_model_the_servers_and_never_ask() {
        let folder = tempfile::tempdir().unwrap();
        let bin = folder.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let fake = bin.join("claude");
        std::fs::write(
            &fake,
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$FAKE_ARGS\"\ncat > \"$FAKE_STDIN\"\nprintf '%s' '{\"is_error\":false,\"result\":\"done\"}'\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let prompt_file = folder.path().join("prompt.txt");
        std::fs::write(&prompt_file, "the whole prompt\nover two lines").unwrap();
        let mcp = mcp_config("/mozaic/bin", "/data/mozaicd.sock", "/config", "/cache");
        let output = Command::new("/bin/sh")
            .args(arguments(
                prompt_file.to_str().unwrap(),
                "sonnet",
                &mcp,
                FILE,
            ))
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("FAKE_ARGS", folder.path().join("args"))
            .env("FAKE_STDIN", folder.path().join("stdin"))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            answer(&String::from_utf8_lossy(&output.stdout)).unwrap(),
            "done"
        );
        assert_eq!(
            std::fs::read_to_string(folder.path().join("stdin")).unwrap(),
            "the whole prompt\nover two lines"
        );
        let seen = std::fs::read_to_string(folder.path().join("args")).unwrap();
        let seen: Vec<&str> = seen.lines().collect();
        for flag in [
            "-p",
            "--strict-mcp-config",
            "--mcp-config",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--setting-sources",
            "--settings",
            "--permission-mode",
            "--tools",
            "--allowedTools",
            "--disallowedTools",
            "--max-turns",
            "--output-format",
            "--system-prompt",
            "--model",
        ] {
            assert!(seen.contains(&flag), "{flag} in {seen:?}");
        }
        let after = |flag: &str| seen[seen.iter().position(|each| *each == flag).unwrap() + 1];
        assert_eq!(after("--tools"), TOOLS);
        assert_eq!(after("--allowedTools"), allowed(FILE));
        assert_eq!(after("--disallowedTools"), DENIED);
        assert_eq!(after("--mcp-config"), mcp);
        assert_eq!(after("--setting-sources"), "");
        assert_eq!(after("--permission-mode"), "dontAsk");
        assert_eq!(after("--max-turns"), TURNS);
        assert_eq!(after("--model"), "sonnet");
        assert_eq!(after("--output-format"), "json");
        assert!(!seen.iter().any(|each| each.contains("the whole prompt")));
        assert!(!seen.contains(&"--bare") && !seen.contains(&"--dangerously-skip-permissions"));
    }

    #[test]
    fn a_written_sketch_gets_the_title_and_ends_with_one_ask_again() {
        let written = json!({
            "sketch": 1,
            "title": "whatever",
            "blocks": [
                {"markdown": "1. Click."},
                {"action": {"label": "Ask again", "request": "mozaic:catalog/show-me", "payload": {}}}
            ]
        })
        .to_string();
        let made = finished(&written, &line(), "mozaic:terminal", |_| None).unwrap();
        let made: Value = serde_json::from_str(&made).unwrap();
        assert_eq!(made["title"], "Show me · Search a terminal with ?");
        let blocks = made["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 2);
        let last = &blocks[1]["action"];
        assert_eq!(last["label"], "Ask again");
        assert_eq!(last["request"], "mozaic:catalog/show-me");
        assert_eq!(last["strm"], "mozaic:catalog");
        assert_eq!(
            last["payload"],
            json!({"pkg": "mozaic:terminal", "feature": "search", "again": true})
        );
    }

    #[test]
    fn a_picture_outside_the_folder_is_kept_beside_the_sketch_and_named_by_a_short_path() {
        let written = json!({
            "title": "x",
            "blocks": [
                {"image": {"path": "/cache/pictures/a.png", "alt": "A"}},
                {"image": {"path": "own.png", "alt": "B"}},
                {"options": {"options": [{"blocks": [{"image": {"path": "/cache/b.png", "alt": "C"}}]}]}}
            ]
        })
        .to_string();
        let mut seen = Vec::new();
        let made = finished(&written, &line(), "mozaic:terminal", |path| {
            seen.push(path.to_owned());
            Some(format!("search-{}.png", seen.len()))
        })
        .unwrap();
        assert_eq!(seen, ["/cache/pictures/a.png", "/cache/b.png"]);
        let made: Value = serde_json::from_str(&made).unwrap();
        assert_eq!(made["sketch"], 1);
        assert_eq!(made["blocks"][0]["image"]["path"], "search-1.png");
        assert_eq!(made["blocks"][1]["image"]["path"], "own.png");
        assert_eq!(
            made["blocks"][2]["options"]["options"][0]["blocks"][0]["image"]["path"],
            "search-2.png"
        );
    }

    #[test]
    fn what_is_not_a_sketch_is_refused_with_a_reason() {
        let keep = |_: &str| None;
        assert!(
            finished("nope", &line(), "mozaic:x", keep)
                .unwrap_err()
                .contains("isn't JSON")
        );
        assert!(
            finished("[]", &line(), "mozaic:x", keep)
                .unwrap_err()
                .contains("isn't a sketch")
        );
        assert!(
            finished("{}", &line(), "mozaic:x", keep)
                .unwrap_err()
                .contains("no blocks")
        );
    }
}
