use anyhow::Context;
use mozaic_window::{DescribedSettings, OfferedContribution};
use mozaicd::{json_schema, short_name};
use serde_json::{Value, json};

use crate::daemon::Daemon;

const PRESET: &str = "preset";
const AGENT: &str = "mozaic:agent";
const APPROVAL: [&str; 4] = [
    "mozaic-tools",
    "quiet-reads",
    "add-asks-to-queue",
    "auto-mode",
];

pub fn approval_setting(pkg: &str, key: &[String]) -> Option<&'static str> {
    if pkg != AGENT {
        return None;
    }
    APPROVAL
        .into_iter()
        .find(|guarded| key.first().is_some_and(|first| first == guarded))
}

fn approval_in_preset(pkg: &str, preset: &Value) -> Option<&'static str> {
    preset["settings"]
        .as_object()?
        .keys()
        .find_map(|name| approval_setting(pkg, std::slice::from_ref(name)))
}

fn refused(setting: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "{setting} decides what your agent may do without asking, so your agent can't change it. You can change it in Settings, under Your agent."
    )
}

pub async fn listed(daemon: &mut Daemon) -> anyhow::Result<Value> {
    let described = daemon.settings().await?;
    let presets = daemon.contributions(PRESET).await?;
    let mut listed = Vec::new();
    for settings in &described {
        let values = match daemon.setting_values(&settings.pkg).await {
            Ok(values) => values,
            Err(_) => serde_json::from_str(&settings.defaults)?,
        };
        let shape: Value = serde_json::from_str(&settings.shape)?;
        listed.push(json!({
            "extension": settings.pkg,
            "settings": leaves(&shape, &values),
            "presets": presets_of(&presets, &settings.pkg),
        }));
    }
    Ok(Value::Array(listed))
}

pub async fn change(daemon: &mut Daemon, arguments: &Value) -> anyhow::Result<()> {
    let pkg = package(daemon, &arguments["extension"]).await?;
    let key: Vec<String> = serde_json::from_value(arguments["key"].clone())
        .context("say which setting, by its key from mozaic_settings")?;
    if let Some(setting) = approval_setting(&pkg, &key) {
        return Err(refused(setting));
    }
    daemon.save_setting(&pkg, &key, &arguments["value"]).await
}

pub async fn apply(daemon: &mut Daemon, arguments: &Value) -> anyhow::Result<()> {
    let pkg = package(daemon, &arguments["extension"]).await?;
    let preset = arguments["preset"]
        .as_str()
        .context("say which preset, by its id from mozaic_settings")?;
    let offered = daemon.contributions(PRESET).await?;
    let touched = offered
        .iter()
        .filter(|offered| offered.pkg == pkg)
        .filter_map(|offered| serde_json::from_str::<Value>(&offered.table).ok())
        .filter(|table| table["id"] == preset)
        .find_map(|table| approval_in_preset(&pkg, &table));
    if let Some(setting) = touched {
        return Err(refused(setting));
    }
    daemon.apply_preset(&pkg, preset).await
}

async fn package(daemon: &mut Daemon, named: &Value) -> anyhow::Result<String> {
    let named = named
        .as_str()
        .context("say which extension, such as mozaic:terminal or terminal")?;
    named_in(&daemon.settings().await?, named)
}

fn named_in(described: &[DescribedSettings], named: &str) -> anyhow::Result<String> {
    described
        .iter()
        .map(|settings| settings.pkg.as_str())
        .find(|pkg| *pkg == named || short_name(pkg) == named)
        .map(str::to_owned)
        .with_context(|| format!("no extension with settings is called {named}"))
}

fn leaves(shape: &Value, values: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    leaves_under(shape, values, &mut Vec::new(), &mut found);
    found
}

fn leaves_under(shape: &Value, values: &Value, key: &mut Vec<String>, found: &mut Vec<Value>) {
    if shape["kind"] != "group" {
        found.push(json!({"key": key, "value": values, "takes": json_schema(shape)}));
        return;
    }
    for field in shape["fields"].as_array().into_iter().flatten() {
        let (Some(field_key), Some(name)) = (field["key"].as_str(), field["name"].as_str()) else {
            continue;
        };
        key.push(name.to_owned());
        leaves_under(&field["shape"], &values[field_key], key, found);
        key.pop();
    }
}

fn presets_of(offered: &[OfferedContribution], pkg: &str) -> Vec<Value> {
    offered
        .iter()
        .filter(|offered| offered.pkg == pkg)
        .filter_map(|offered| serde_json::from_str::<Value>(&offered.table).ok())
        .map(|preset| {
            json!({
                "id": preset["id"],
                "name": preset["name"],
                "description": preset["description"],
                "yours": preset["yours"],
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn the_settings_that_decide_what_the_agent_may_do_unasked_are_refused() {
        for name in [
            "mozaic-tools",
            "quiet-reads",
            "add-asks-to-queue",
            "auto-mode",
        ] {
            assert_eq!(approval_setting("mozaic:agent", &key(&[name])), Some(name));
        }
        assert_eq!(
            approval_setting("mozaic:agent", &key(&["tool-calls"])),
            None
        );
        assert_eq!(
            approval_setting("mozaic:terminal", &key(&["quiet-reads"])),
            None
        );
        assert_eq!(approval_setting("mozaic:agent", &[]), None);
        assert!(
            refused("quiet-reads")
                .to_string()
                .contains("You can change it in Settings")
        );
    }

    #[test]
    fn a_preset_that_names_one_of_them_is_refused() {
        let touching =
            json!({"id": "all-quiet", "settings": {"tool-calls": "last", "quiet-reads": true}});
        let harmless =
            json!({"id": "quiet", "settings": {"tool-calls": "last", "announce-after": 300}});
        assert_eq!(
            approval_in_preset("mozaic:agent", &touching),
            Some("quiet-reads")
        );
        assert_eq!(approval_in_preset("mozaic:agent", &harmless), None);
        assert_eq!(approval_in_preset("mozaic:terminal", &touching), None);
        assert_eq!(
            approval_in_preset("mozaic:agent", &json!({"id": "bare"})),
            None
        );
    }

    #[test]
    fn each_setting_is_listed_by_its_key_as_settings_toml_spells_it_with_its_value() {
        let shape = json!({
            "kind": "group",
            "fields": [
                {"key": "cursor", "name": "cursor", "shape": {"kind": "choice", "doc": "The cursor's shape.", "options": [{"value": "block", "name": "block"}, {"value": "bar", "name": "bar"}]}},
                {"key": "blockOutput", "name": "block-output", "shape": {"kind": "group", "fields": [
                    {"key": "maxAge", "name": "max-age", "shape": {"kind": "text"}},
                ]}},
            ],
        });
        let values = json!({"cursor": "bar", "blockOutput": {"maxAge": "12h"}});
        assert_eq!(
            leaves(&shape, &values),
            [
                json!({"key": ["cursor"], "value": "bar", "takes": {"type": "string", "enum": ["block", "bar"], "description": "The cursor's shape."}}),
                json!({"key": ["block-output", "max-age"], "value": "12h", "takes": {"type": "string"}}),
            ]
        );
    }

    #[test]
    fn an_extension_is_named_by_its_package_or_its_name_and_its_presets_go_with_it() {
        let described = ["mozaic:terminal", "mozaic", "acme:slots"].map(|pkg| DescribedSettings {
            pkg: pkg.into(),
            shape: String::new(),
            defaults: String::new(),
        });
        assert_eq!(named_in(&described, "terminal").unwrap(), "mozaic:terminal");
        assert_eq!(named_in(&described, "acme:slots").unwrap(), "acme:slots");
        assert_eq!(named_in(&described, "mozaic").unwrap(), "mozaic");
        assert!(named_in(&described, "git").is_err());
        let offered = [
            ("mozaic:terminal", json!({"id": "quiet", "name": "Quiet", "description": null, "yours": false, "settings": []})),
            ("mozaic:canvas", json!({"id": "full", "name": "Full", "description": null, "yours": false, "settings": []})),
        ]
        .map(|(pkg, table)| OfferedContribution {
            pkg: pkg.into(),
            table: table.to_string(),
        });
        assert_eq!(
            presets_of(&offered, "mozaic:terminal"),
            [json!({"id": "quiet", "name": "Quiet", "description": null, "yours": false})]
        );
    }
}
