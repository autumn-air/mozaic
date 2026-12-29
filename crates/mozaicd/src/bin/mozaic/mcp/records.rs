use anyhow::Context;
use mozaic_catalog::{Extension, Installed};
use mozaic_window::ActivityRecord;
use mozaicd::short_name;
use serde_json::{Value, json};

use crate::daemon::{Daemon, socket};

const SCHEME: &str = "mozaic://";
const RECORDS: &str = "/records";
const COUNT: u32 = 50;
const JSON: &str = "application/json";

pub async fn listed() -> Vec<Value> {
    match installed().await {
        Ok(extensions) => resources(&extensions),
        Err(_) => Vec::new(),
    }
}

pub async fn read(uri: &str) -> anyhow::Result<Vec<Value>> {
    let name = named_by(uri).with_context(|| format!("Mozaic has no resource {uri}"))?;
    let pkg = installed()
        .await?
        .into_iter()
        .filter(keeps_records)
        .map(|extension| extension.pkg)
        .find(|pkg| short_name(pkg) == name)
        .with_context(|| format!("no installed extension called {name} keeps records"))?;
    let mut daemon = Daemon::connect(&socket()?).await?;
    let records: Vec<Value> = daemon
        .records(&pkg, COUNT)
        .await?
        .iter()
        .map(record)
        .collect::<anyhow::Result<_>>()?;
    Ok(vec![json!({
        "uri": uri,
        "mimeType": JSON,
        "text": serde_json::to_string_pretty(&records)?,
    })])
}

pub(super) async fn installed() -> anyhow::Result<Vec<Extension>> {
    let mut daemon = Daemon::connect(&socket()?).await?;
    daemon.asked(mozaic_catalog::PACKAGE, &Installed {}).await
}

fn keeps_records(extension: &Extension) -> bool {
    extension.reactor || !extension.facts.is_empty() || !extension.requests.is_empty()
}

fn resources(extensions: &[Extension]) -> Vec<Value> {
    extensions
        .iter()
        .filter(|extension| keeps_records(extension))
        .map(|extension| {
            let name = short_name(&extension.pkg);
            json!({
                "uri": format!("{SCHEME}{name}{RECORDS}"),
                "name": format!("{name} records"),
                "description": format!(
                    "The latest {COUNT} records {} logged, oldest first: the facts it noted, the requests it made or got, and their replies.",
                    extension.pkg
                ),
                "mimeType": JSON,
            })
        })
        .collect()
}

fn named_by(uri: &str) -> Option<&str> {
    uri.strip_prefix(SCHEME)?
        .strip_suffix(RECORDS)
        .filter(|name| !name.is_empty() && !name.contains('/'))
}

fn record(record: &ActivityRecord) -> anyhow::Result<Value> {
    let mut value = serde_json::to_value(record)?;
    value["payload"] = serde_json::from_str(&record.payload)
        .unwrap_or_else(|_| Value::String(record.payload.clone()));
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extension(pkg: &str, facts: &[&str], reactor: bool) -> Extension {
        serde_json::from_value(json!({
            "pkg": pkg,
            "version": "0.1.0",
            "description": null,
            "source": "shipped",
            "replacesShipped": false,
            "folder": "/extensions",
            "reactor": reactor,
            "facts": facts.iter().map(|name| json!({"name": name, "doc": null})).collect::<Vec<_>>(),
            "requests": [],
            "queries": [],
            "hears": [],
            "settings": false,
            "apps": [],
            "scratches": [],
            "tools": [],
            "uses": [],
            "icon": null,
            "color": null,
        }))
        .unwrap()
    }

    #[test]
    fn each_extension_that_keeps_records_is_a_resource_named_for_it() {
        let listed = resources(&[
            extension("mozaic:git", &["branch-switched"], false),
            extension("me:watcher", &[], true),
            extension("me:theme", &[], false),
        ]);
        let uris: Vec<&str> = listed
            .iter()
            .filter_map(|resource| resource["uri"].as_str())
            .collect();
        assert_eq!(uris, ["mozaic://git/records", "mozaic://watcher/records"]);
        assert_eq!(listed[0]["mimeType"], JSON);
        assert_eq!(named_by("mozaic://git/records"), Some("git"));
        assert_eq!(named_by("mozaic://git/log"), None);
        assert_eq!(named_by("mozaic:///records"), None);
        assert_eq!(named_by("file://git/records"), None);
    }

    #[test]
    fn a_records_payload_is_read_as_json() {
        let read = record(&ActivityRecord {
            seq: mozaic_wit_json::U64(7),
            ts: mozaic_wit_json::U64(1),
            kind: mozaic_window::ActivityKind::Fact,
            event: "e".into(),
            strm: "terminal:a".into(),
            source: "mozaic:git".into(),
            typ: "mozaic:git/branch-switched".into(),
            caused_by: None,
            payload: r#"{"name":"main"}"#.into(),
        })
        .unwrap();
        assert_eq!(read["payload"], json!({"name": "main"}));
        assert_eq!(read["typ"], "mozaic:git/branch-switched");
    }
}
