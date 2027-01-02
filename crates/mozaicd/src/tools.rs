use std::path::Path;
use std::process::Command;

use mozaic_window::{OfferedTool, ToolKind};
use mozaic_witgen::{Catalog, Entry, Validator};
use serde_json::{Map, Value, json};

use crate::extensions::Extension;
use crate::installed;

pub const ADDED: &str = "mozaic.added";
pub const READS_CONFIRMED: &str = "mozaic.reads-confirmed";

fn git_in(folder: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(folder);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
}

fn git_config(folder: &Path, key: &str) -> std::io::Result<Option<String>> {
    let output = git_in(folder).args(["config", "--get", key]).output()?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned()))
}

pub fn added(folder: &Path) -> bool {
    installed::downloaded(folder)
        || !folder.is_dir()
        || git_config(folder, ADDED).map_or(true, |url| url.is_some())
}

fn reads_confirmed(root: &Path, tool: &str) -> bool {
    if installed::downloaded(root) {
        return installed::record(root)
            .is_ok_and(|record| record.reads_confirmed.iter().any(|named| named == tool));
    }
    git_config(root, READS_CONFIRMED).is_ok_and(|said| said.as_deref() == Some("true"))
}

fn quiet_in(root: &Path, yours: bool, tool: &str, marked: bool) -> bool {
    if !marked || !yours {
        return marked;
    }
    !added(root) || reads_confirmed(root, tool)
}

pub fn offered(extension: &Extension) -> Vec<OfferedTool> {
    extension
        .manifest
        .tools
        .iter()
        .filter_map(|tool| {
            let typ = format!("{}/{}", extension.package, tool.function);
            let (args, reply, kind, reads) = match extension.catalog.get(&typ)? {
                Entry::Query { args, reply } => (args, reply, ToolKind::Query, true),
                Entry::Request { payload, reply } => (
                    payload,
                    reply,
                    ToolKind::Request,
                    quiet_in(
                        &extension.root,
                        extension.yours(),
                        &tool.function,
                        tool.reads,
                    ),
                ),
                Entry::Fact(_) | Entry::Live(_) => return None,
            };
            let description = extension.catalog.doc(&typ).map_or_else(
                || format!("{} from {}", tool.function, extension.package),
                str::to_owned,
            );
            Some(OfferedTool {
                name: named(&extension.package, &tool.function),
                kind,
                description,
                schema: schema_of(args),
                answers: Some(schema_of(reply)),
                reads,
                strm: tool.stream.clone(),
                typ,
            })
        })
        .collect()
}

fn schema_of(value: &Validator) -> String {
    json_schema(&value.describe()).to_string()
}

pub fn offers(catalog: &Catalog, package: &str, function: &str) -> bool {
    matches!(
        catalog.get(&format!("{package}/{function}")),
        Some(Entry::Query { .. } | Entry::Request { .. })
    )
}

pub fn short_name(package: &str) -> &str {
    package.rsplit(':').next().unwrap_or(package)
}

fn named(package: &str, function: &str) -> String {
    format!("{}_{function}", short_name(package)).replace('-', "_")
}

pub fn json_schema(shape: &Value) -> Value {
    let mut schema = match shape["kind"].as_str() {
        Some("switch") => json!({"type": "boolean"}),
        Some("number") if shape["wide"] == true => {
            json!({"type": "string", "pattern": "^-?[0-9]+$"})
        }
        Some("number") if shape["whole"] == true => json!({"type": "integer"}),
        Some("number") => json!({"type": "number"}),
        Some("text") => json!({"type": "string"}),
        Some("choice") => {
            let values: Vec<Value> = shape["options"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|option| option["value"].clone())
                .collect();
            json!({"type": "string", "enum": values})
        }
        Some("group") => object(shape),
        Some("optional") => json_schema(&shape["of"]),
        Some("list") => json!({"type": "array", "items": json_schema(&shape["of"])}),
        _ => json!({}),
    };
    if let Some(doc) = shape["doc"].as_str() {
        schema["description"] = doc.into();
    }
    schema
}

fn object(shape: &Value) -> Value {
    let fields = shape["fields"].as_array().cloned().unwrap_or_default();
    let properties: Map<String, Value> = fields
        .iter()
        .map(|field| {
            let key = field["key"].as_str().unwrap_or_default().to_owned();
            (key, json_schema(&field["shape"]))
        })
        .collect();
    let required: Vec<Value> = fields
        .iter()
        .filter(|field| field["shape"]["kind"] != "optional")
        .map(|field| field["key"].clone())
        .collect();
    json!({"type": "object", "properties": properties, "required": required})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installed::tests::{download, written};

    fn git(folder: &Path, args: &[&str]) {
        let mut command = git_in(folder);
        assert!(command.args(args).status().unwrap().success());
    }

    #[test]
    fn an_added_extensions_read_tools_ask_until_you_confirm_that_extension() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "--quiet"]);
        let root = dir.path();
        assert!(quiet_in(root, true, "look", true));
        git(dir.path(), &["config", ADDED, "https://example.com/x"]);
        assert!(!quiet_in(root, true, "look", true));
        assert!(!quiet_in(root, true, "look", false));
        git(dir.path(), &["config", READS_CONFIRMED, "true"]);
        assert!(quiet_in(root, true, "look", true));
        assert!(!quiet_in(root, true, "look", false));
        git(dir.path(), &["config", READS_CONFIRMED, "false"]);
        assert!(!quiet_in(root, true, "look", true));
    }

    #[test]
    fn a_shipped_extensions_read_tools_never_ask() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "--quiet"]);
        git(dir.path(), &["config", ADDED, "https://example.com/x"]);
        assert!(quiet_in(dir.path(), false, "look", true));
    }

    #[test]
    fn a_downloads_read_tools_ask_until_its_record_names_each_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = &download(dir.path(), &written().to_string());
        assert!(quiet_in(root, true, "look", true));
        assert!(!quiet_in(root, true, "look", false));
        assert!(!quiet_in(root, true, "added-by-an-update", true));
        for record in ["", "{\"readsConfirmed\": [\"look\"]}"] {
            download(dir.path(), record);
            assert!(!quiet_in(root, true, "look", true), "{record}");
        }
        std::fs::remove_dir_all(dir.path().join("installed/.records")).unwrap();
        assert!(!quiet_in(root, true, "look", true));
    }

    #[test]
    fn a_download_cant_vouch_for_itself_with_git() {
        let dir = tempfile::tempdir().unwrap();
        let root = &download(dir.path(), "");
        git(root, &["init", "--quiet"]);
        git(root, &["config", READS_CONFIRMED, "true"]);
        assert!(added(root));
        assert!(!quiet_in(root, true, "look", true));
    }

    #[test]
    fn an_extension_whose_folder_is_gone_counts_as_added_with_nothing_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        let yours = dir.path().join("extensions/queue");
        assert!(added(&yours));
        assert!(!quiet_in(&yours, true, "look", true));
        let theirs = download(dir.path(), &written().to_string());
        std::fs::remove_dir(&theirs).unwrap();
        assert!(added(&theirs));
        assert!(!quiet_in(&theirs, true, "look", true));
    }

    #[test]
    fn only_a_query_or_request_can_be_a_tool() {
        let wit = mozaic_witgen::WitPackage::parse(&[r#"package t:tooled@0.1.0;

interface facts {
  record seen {
    name: string,
  }
}

interface folds {
  use facts.{seen};
}

interface requests {
  act: func(name: string) -> result<_, string>;
}

interface queries {
  look: func() -> option<string>;
}
"#])
        .unwrap();
        let catalog = Catalog::new(&wit.resolve, wit.package).unwrap();
        assert!(offers(&catalog, "t:tooled", "act"));
        assert!(offers(&catalog, "t:tooled", "look"));
        assert!(!offers(&catalog, "t:tooled", "seen"));
        assert!(!offers(&catalog, "t:tooled", "missing"));
    }

    #[test]
    fn a_tools_answer_schema_matches_its_wit_reply() {
        let wit = mozaic_witgen::WitPackage::parse(&[r#"package t:tooled@0.1.0;

interface facts {
  record seen {
    name: string,
  }
}

interface folds {
  use facts.{seen};
}

interface types {
  record found {
    name: string,
    size: option<u32>,
  }
}

interface queries {
  use types.{found};

  look: func() -> list<found>;
}
"#])
        .unwrap();
        let catalog = Catalog::new(&wit.resolve, wit.package).unwrap();
        let Some(Entry::Query { reply, .. }) = catalog.get("t:tooled/look") else {
            panic!("look is a query");
        };
        let schema: Value = serde_json::from_str(&schema_of(reply)).unwrap();
        assert_eq!(
            schema,
            json!({
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {"name": {"type": "string"}, "size": {"type": "integer"}},
                    "required": ["name"],
                },
            })
        );
    }

    #[test]
    fn a_tool_is_named_for_its_extension_and_function() {
        assert_eq!(named("mozaic:git", "switch-branch"), "git_switch_branch");
        assert_eq!(named("acme:slots", "status"), "slots_status");
    }

    #[test]
    fn arguments_become_a_json_schema_with_optional_ones_left_unrequired() {
        let shape = json!({
            "kind": "group",
            "fields": [
                {"key": "name", "name": "name", "shape": {"kind": "text"}},
                {"key": "create", "name": "create", "shape": {"kind": "switch"}},
                {"key": "count", "name": "count", "shape": {"kind": "number", "whole": true, "wide": false}},
                {"key": "block", "name": "block", "shape": {"kind": "number", "whole": true, "wide": true}},
                {"key": "view", "name": "view", "shape": {"kind": "choice", "options": [{"value": "read", "name": "read"}, {"value": "edit", "name": "edit"}]}},
                {"key": "beside", "name": "beside", "shape": {"kind": "optional", "of": {"kind": "text"}}},
                {"key": "tags", "name": "tags", "shape": {"kind": "list", "of": {"kind": "text"}}},
            ],
        });
        assert_eq!(
            json_schema(&shape),
            json!({
                "type": "object",
                "properties": {
                    "name": {"type": "string"},
                    "create": {"type": "boolean"},
                    "count": {"type": "integer"},
                    "block": {"type": "string", "pattern": "^-?[0-9]+$"},
                    "view": {"type": "string", "enum": ["read", "edit"]},
                    "beside": {"type": "string"},
                    "tags": {"type": "array", "items": {"type": "string"}},
                },
                "required": ["name", "create", "count", "block", "view", "tags"],
            })
        );
        assert_eq!(
            json_schema(&json!({"kind": "group", "fields": []})),
            json!({"type": "object", "properties": {}, "required": []})
        );
    }
}
