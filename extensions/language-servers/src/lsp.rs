use mozaic_ui::Definition;
use serde_json::{Value, json};

use crate::mozaic_language_servers::{Problem, Severity};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub end: u32,
}

pub const MOST_PROBLEMS: usize = 200;
pub const MOST_HOVER_CHARS: usize = 20_000;

pub fn uri_of(path: &str) -> String {
    let mut uri = String::from("file://");
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'.' | b'_' | b'~' => {
                uri.push(char::from(byte));
            }
            byte => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

pub fn path_of(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes.get(at + 1..at + 3).and_then(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        });
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                at += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

pub fn request(id: i64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

pub fn notification(method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": method, "params": params})
}

pub fn result(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub fn initialize(id: i64, folder: &str) -> Value {
    let name = folder.rsplit('/').next().unwrap_or(folder);
    request(
        id,
        "initialize",
        json!({
            "processId": null,
            "clientInfo": {"name": "Mozaic"},
            "rootUri": uri_of(folder),
            "rootPath": folder,
            "workspaceFolders": [{"uri": uri_of(folder), "name": name}],
            "capabilities": {
                "general": {"positionEncodings": ["utf-16"]},
                "workspace": {"workspaceFolders": true, "configuration": true},
                "textDocument": {
                    "synchronization": {"didSave": true},
                    "publishDiagnostics": {"relatedInformation": false},
                    "hover": {"contentFormat": ["markdown", "plaintext"]},
                    "definition": {"linkSupport": true}
                }
            }
        }),
    )
}

pub fn initialized() -> Value {
    notification("initialized", json!({}))
}

pub fn did_open(path: &str, language_id: &str, version: i64, text: &str) -> Value {
    notification(
        "textDocument/didOpen",
        json!({"textDocument": {
            "uri": uri_of(path), "languageId": language_id, "version": version, "text": text
        }}),
    )
}

pub fn did_change(path: &str, version: i64, text: &str) -> Value {
    notification(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": uri_of(path), "version": version},
            "contentChanges": [{"text": text}]
        }),
    )
}

pub fn did_save(path: &str) -> Value {
    notification(
        "textDocument/didSave",
        json!({"textDocument": {"uri": uri_of(path)}}),
    )
}

fn at_position(id: i64, method: &str, path: &str, line: u32, column: u32) -> Value {
    request(
        id,
        method,
        json!({
            "textDocument": {"uri": uri_of(path)},
            "position": {
                "line": line.saturating_sub(1),
                "character": column.saturating_sub(1)
            }
        }),
    )
}

pub fn hover(id: i64, path: &str, line: u32, column: u32) -> Value {
    at_position(id, "textDocument/hover", path, line, column)
}

pub fn definition(id: i64, path: &str, line: u32, column: u32) -> Value {
    at_position(id, "textDocument/definition", path, line, column)
}

pub fn references(id: i64, path: &str, line: u32, column: u32) -> Value {
    let mut asked = at_position(id, "textDocument/references", path, line, column);
    asked["params"]["context"] = json!({"includeDeclaration": true});
    asked
}

pub fn did_close(path: &str) -> Value {
    notification(
        "textDocument/didClose",
        json!({"textDocument": {"uri": uri_of(path)}}),
    )
}

pub fn answer_to_server(method: &str, params: &Value) -> Value {
    match method {
        "workspace/configuration" => {
            let asked = params["items"].as_array().map_or(0, Vec::len);
            Value::Array(vec![Value::Null; asked])
        }
        _ => Value::Null,
    }
}

pub fn published(params: &Value) -> Option<(String, Vec<Problem>)> {
    let path = path_of(params["uri"].as_str()?)?;
    let problems = params["diagnostics"]
        .as_array()?
        .iter()
        .filter_map(problem)
        .take(MOST_PROBLEMS)
        .collect();
    Some((path, problems))
}

fn problem(found: &Value) -> Option<Problem> {
    let severity = match found["severity"].as_u64().unwrap_or(1) {
        1 => Severity::Error,
        2 => Severity::Warning,
        3 => Severity::Information,
        _ => return None,
    };
    let start = &found["range"]["start"];
    Some(Problem {
        severity,
        line: u32::try_from(start["line"].as_u64()? + 1).ok()?,
        column: u32::try_from(start["character"].as_u64().unwrap_or(0) + 1).ok()?,
        message: found["message"].as_str()?.to_owned(),
        code: code_of(&found["code"]),
    })
}

fn marked(content: &Value) -> Option<String> {
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Object(object) => {
            let value = object.get("value")?.as_str()?;
            match object.get("language").and_then(Value::as_str) {
                Some(language) => format!("```{language}\n{value}\n```"),
                None => value.to_owned(),
            }
        }
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

pub fn hover_text(result: &Value) -> Option<String> {
    let contents = result.get("contents")?;
    let text = match contents {
        Value::Array(parts) => parts
            .iter()
            .filter_map(marked)
            .collect::<Vec<_>>()
            .join("\n\n"),
        one => marked(one)?,
    };
    (!text.is_empty()).then(|| text.chars().take(MOST_HOVER_CHARS).collect())
}

pub fn definition_place(result: &Value) -> Option<Definition> {
    let first = match result {
        Value::Array(found) => found.first()?,
        one => one,
    };
    let uri = first.get("targetUri").or_else(|| first.get("uri"))?;
    let range = first
        .get("targetSelectionRange")
        .or_else(|| first.get("range"))?;
    let start = &range["start"];
    Some(Definition {
        path: path_of(uri.as_str()?)?,
        line: u32::try_from(start["line"].as_u64()? + 1).ok()?,
        column: u32::try_from(start["character"].as_u64().unwrap_or(0) + 1).ok()?,
    })
}

pub fn reference_spans(result: &Value) -> Vec<Span> {
    result
        .as_array()
        .map(|found| found.iter().filter_map(span).collect())
        .unwrap_or_default()
}

fn span(found: &Value) -> Option<Span> {
    let start = &found["range"]["start"];
    let end = &found["range"]["end"];
    let line = start["line"].as_u64()?;
    let column = start["character"].as_u64().unwrap_or(0);
    let last = if end["line"].as_u64() == Some(line) {
        end["character"].as_u64().unwrap_or(column).max(column)
    } else {
        column
    };
    Some(Span {
        path: path_of(found["uri"].as_str()?)?,
        line: u32::try_from(line + 1).ok()?,
        column: u32::try_from(column + 1).ok()?,
        end: u32::try_from(last + 1).ok()?,
    })
}

fn code_of(code: &Value) -> Option<String> {
    match code {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_a_file_uri_with_what_isnt_plain_escaped_and_back_again() {
        let path = "/Users/me/My Code/résumé #1.ts";
        let uri = uri_of(path);
        assert_eq!(uri, "file:///Users/me/My%20Code/r%C3%A9sum%C3%A9%20%231.ts");
        assert_eq!(path_of(&uri).as_deref(), Some(path));
        assert_eq!(path_of("file:///a/b%2.rs").as_deref(), Some("/a/b%2.rs"));
        assert_eq!(path_of("https://x/y"), None);
    }

    #[test]
    fn the_server_is_told_the_folder_and_that_columns_are_utf16() {
        let message = initialize(1, "/work/My App");
        assert_eq!(message["method"], "initialize");
        assert_eq!(message["params"]["rootUri"], "file:///work/My%20App");
        assert_eq!(message["params"]["workspaceFolders"][0]["name"], "My App");
        assert_eq!(
            message["params"]["capabilities"]["general"]["positionEncodings"],
            json!(["utf-16"])
        );
    }

    #[test]
    fn what_a_server_asks_of_its_client_is_answered_so_it_never_waits() {
        let asked = json!({"items": [{"section": "a"}, {"section": "b"}]});
        assert_eq!(
            answer_to_server("workspace/configuration", &asked),
            json!([null, null])
        );
        assert_eq!(
            answer_to_server("client/registerCapability", &json!({})),
            Value::Null
        );
    }

    #[test]
    fn diagnostics_become_problems_with_columns_from_one_and_hints_left_out() {
        let params = json!({"uri": "file:///w/a.cs", "diagnostics": [
            {"severity": 2, "code": "CS8602", "message": "Dereference of a possibly null reference",
             "range": {"start": {"line": 2, "character": 27}, "end": {"line": 2, "character": 33}}},
            {"severity": 1, "code": 308, "message": "mismatched types",
             "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}}},
            {"message": "no severity means an error",
             "range": {"start": {"line": 4, "character": 1}, "end": {"line": 4, "character": 2}}},
            {"severity": 4, "message": "unused",
             "range": {"start": {"line": 5, "character": 0}, "end": {"line": 5, "character": 2}}},
            {"severity": 3, "message": "no range"}
        ]});
        let (path, problems) = published(&params).unwrap();
        assert_eq!(path, "/w/a.cs");
        assert_eq!(problems.len(), 3);
        assert_eq!(
            (problems[0].severity, problems[0].line, problems[0].column),
            (Severity::Warning, 3, 28)
        );
        assert_eq!(problems[0].code.as_deref(), Some("CS8602"));
        assert_eq!(problems[1].code.as_deref(), Some("308"));
        assert_eq!(problems[2].severity, Severity::Error);
    }

    #[test]
    fn a_position_is_sent_from_zero_and_a_hover_is_read_in_each_shape_a_server_answers_in() {
        let asked = hover(7, "/w/a.rs", 3, 5);
        assert_eq!(asked["method"], "textDocument/hover");
        assert_eq!(
            asked["params"]["position"],
            json!({"line": 2, "character": 4})
        );
        let markup =
            json!({"contents": {"kind": "markdown", "value": "```rust\nfn a()\n```\n\ndocs"}});
        assert_eq!(
            hover_text(&markup).as_deref(),
            Some("```rust\nfn a()\n```\n\ndocs")
        );
        let plain = json!({"contents": "just words"});
        assert_eq!(hover_text(&plain).as_deref(), Some("just words"));
        let several =
            json!({"contents": [{"language": "ts", "value": "let a: number"}, "docs", ""]});
        assert_eq!(
            hover_text(&several).as_deref(),
            Some("```ts\nlet a: number\n```\n\ndocs")
        );
        assert_eq!(
            hover_text(&json!({"contents": {"kind": "plaintext", "value": " "}})),
            None
        );
        assert_eq!(hover_text(&Value::Null), None);
    }

    #[test]
    fn a_hover_is_cut_to_a_bounded_length() {
        let long = "x".repeat(MOST_HOVER_CHARS + 500);
        let text = hover_text(&json!({"contents": long})).unwrap();
        assert_eq!(text.chars().count(), MOST_HOVER_CHARS);
    }

    #[test]
    fn a_definition_is_the_first_place_in_any_shape_with_lines_and_columns_from_one() {
        let range =
            json!({"start": {"line": 9, "character": 3}, "end": {"line": 9, "character": 6}});
        let one = json!({"uri": "file:///w/My%20Dir/b.ts", "range": range});
        let place = definition_place(&one).unwrap();
        assert_eq!(
            (place.path.as_str(), place.line, place.column),
            ("/w/My Dir/b.ts", 10, 4)
        );
        let many = json!([one, {"uri": "file:///w/c.ts", "range": range}]);
        assert_eq!(definition_place(&many).unwrap().path, "/w/My Dir/b.ts");
        let link = json!([{
            "targetUri": "file:///w/d.ts",
            "targetRange": {"start": {"line": 0, "character": 0}},
            "targetSelectionRange": range
        }]);
        let place = definition_place(&link).unwrap();
        assert_eq!((place.path.as_str(), place.line), ("/w/d.ts", 10));
        assert!(definition_place(&json!([])).is_none());
        assert!(definition_place(&Value::Null).is_none());
    }

    #[test]
    fn references_are_asked_with_the_definition_and_read_as_places_from_one() {
        let asked = references(4, "/w/a.rs", 3, 5);
        assert_eq!(asked["method"], "textDocument/references");
        assert_eq!(
            asked["params"]["position"],
            json!({"line": 2, "character": 4})
        );
        assert_eq!(
            asked["params"]["context"],
            json!({"includeDeclaration": true})
        );
        let found = json!([
            {"uri": "file:///w/My%20Dir/b.ts", "range": {"start": {"line": 9, "character": 3}, "end": {"line": 9, "character": 8}}},
            {"uri": "file:///w/c.ts", "range": {"start": {"line": 0, "character": 2}, "end": {"line": 4, "character": 0}}},
            {"uri": "https://x/y", "range": {"start": {"line": 0, "character": 0}}},
            {"uri": "file:///w/d.ts"}
        ]);
        assert_eq!(
            reference_spans(&found),
            [
                Span {
                    path: "/w/My Dir/b.ts".to_owned(),
                    line: 10,
                    column: 4,
                    end: 9
                },
                Span {
                    path: "/w/c.ts".to_owned(),
                    line: 1,
                    column: 3,
                    end: 3
                },
            ]
        );
        assert!(reference_spans(&Value::Null).is_empty());
    }

    #[test]
    fn a_file_keeps_only_its_first_problems() {
        let many: Vec<Value> = (0..MOST_PROBLEMS + 50)
            .map(|line| json!({"message": "x", "range": {"start": {"line": line, "character": 0}}}))
            .collect();
        let (_, problems) =
            published(&json!({"uri": "file:///a.rs", "diagnostics": many})).unwrap();
        assert_eq!(problems.len(), MOST_PROBLEMS);
    }
}
