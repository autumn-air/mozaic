use std::sync::Arc;

use mozaic_file::{FileOpened, OpenedFile, View};
use mozaic_language_servers::{GoToDefinition, Hover, References};
use mozaic_test::{Rig, Spawned};
use mozaic_wit_json::WitResult;
use serde_json::{Value, json};

const STREAM: &str = "mozaic:language-servers";

fn opened(path: &str) -> FileOpened {
    FileOpened {
        file: OpenedFile {
            path: path.to_owned(),
            view: View::Edit,
        },
    }
}

fn started(rig: &Rig) -> Spawned {
    let check = rig.spawned();
    check.exit(Some(0));
    rig.spawned()
}

fn method_of(message: &Value) -> &str {
    message["method"].as_str().unwrap_or_default()
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_file_opened_after_the_server_is_ready_is_sent_and_answers_references() {
    let folder = tempfile::tempdir().unwrap();
    let first = folder.path().join("a.ts").display().to_string();
    let second = folder.path().join("b.ts").display().to_string();
    std::fs::write(&first, "export const a = 1;\n").unwrap();
    std::fs::write(&second, "import { a } from './a';\n").unwrap();
    let rig = Rig::new(&["extensions/file", "extensions/language-servers"]);
    rig.log("file:a", &opened(&first));
    let server = Arc::new(started(&rig));
    let initialize = server.next_frame();
    assert_eq!(method_of(&initialize), "initialize");
    server.send_frame(&json!({"jsonrpc": "2.0", "id": initialize["id"], "result": {}}));
    assert_eq!(method_of(&server.next_frame()), "initialized");
    let did_open = server.next_frame();
    assert_eq!(method_of(&did_open), "textDocument/didOpen");
    assert!(
        did_open["params"]["textDocument"]["uri"]
            .as_str()
            .unwrap()
            .ends_with("a.ts")
    );

    rig.log("file:b", &opened(&second));
    let late = server.next_frame();
    assert_eq!(method_of(&late), "textDocument/didOpen");
    assert!(
        late["params"]["textDocument"]["uri"]
            .as_str()
            .unwrap()
            .ends_with("b.ts")
    );
    assert_eq!(late["params"]["textDocument"]["version"], 1);

    let answering = Arc::clone(&server);
    let driver = std::thread::spawn(move || {
        let asked = answering.next_frame();
        assert_eq!(method_of(&asked), "textDocument/references");
        answering.send_frame(&json!({"jsonrpc": "2.0", "id": asked["id"], "result": []}));
    });
    let reply = rig.request(
        STREAM,
        &References {
            path: second,
            line: 1,
            column: 10,
        },
    );
    driver.join().unwrap();
    assert!(matches!(reply, WitResult::Ok { .. }), "{reply:?}");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn hover_and_definition_on_a_file_not_yet_sent_say_the_server_is_starting() {
    let folder = tempfile::tempdir().unwrap();
    let first = folder.path().join("a.ts").display().to_string();
    let second = folder.path().join("b.ts").display().to_string();
    std::fs::write(&first, "export const a = 1;\n").unwrap();
    std::fs::write(&second, "import { a } from './a';\n").unwrap();
    let rig = Rig::new(&["extensions/file", "extensions/language-servers"]);
    rig.log("file:a", &opened(&first));
    rig.log("file:b", &opened(&second));
    let _server = started(&rig);

    let hover = rig.request(
        STREAM,
        &Hover {
            path: second.clone(),
            line: 1,
            column: 10,
        },
    );
    let definition = rig.request(
        STREAM,
        &GoToDefinition {
            path: second.clone(),
            line: 1,
            column: 10,
        },
    );
    for reply in [format!("{hover:?}"), format!("{definition:?}")] {
        assert!(
            reply.contains("is starting: ask again in a moment"),
            "{reply}"
        );
    }
}
