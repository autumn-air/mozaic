use std::fmt;

use serde_json::Value;

pub const SDK_DEPENDENCY: &str = "dependencies.@anthropic-ai/claude-agent-sdk";
const AUTO_DEFAULT: Version = Version(0, 101, 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace().next()?.split('.');
        let mut part = || parts.next()?.parse().ok();
        let version = Version(part()?, part()?, part()?);
        parts.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Adapter {
    pub version: Version,
    pub claude: Version,
}

fn rows(json: &str) -> Result<Vec<Value>, String> {
    match serde_json::from_str(json).map_err(|error| error.to_string())? {
        Value::Array(rows) => Ok(rows),
        row @ Value::Object(_) => Ok(vec![row]),
        other => Err(format!("npm answered {other}")),
    }
}

fn pairs(json: &str, field: &str) -> Result<Vec<(Version, Version)>, String> {
    Ok(rows(json)?
        .iter()
        .filter_map(|row| {
            Some((
                Version::parse(row["version"].as_str()?)?,
                Version::parse(row[field].as_str()?)?,
            ))
        })
        .collect())
}

pub fn adapters(adapters: &str, sdks: &str) -> Result<Vec<Adapter>, String> {
    let sdks = pairs(sdks, "claudeCodeVersion")?;
    Ok(pairs(adapters, SDK_DEPENDENCY)?
        .into_iter()
        .filter_map(|(version, sdk)| {
            let claude = sdks.iter().find(|(found, _)| *found == sdk)?.1;
            Some(Adapter { version, claude })
        })
        .collect())
}

pub fn newest_for(adapters: &[Adapter], claude: Version) -> Option<Adapter> {
    adapters
        .iter()
        .filter(|adapter| adapter.claude <= claude)
        .max_by_key(|adapter| adapter.version)
        .copied()
}

pub fn start_mode(adapter: Version, settings: Option<&str>) -> Option<String> {
    let named = settings
        .and_then(|settings| serde_json::from_str::<Value>(settings).ok())
        .is_some_and(|settings| !settings["permissions"]["defaultMode"].is_null());
    (adapter < AUTO_DEFAULT && !named).then(|| "auto".to_owned())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Probe {
    pub node: Option<String>,
    pub claude: Option<String>,
    pub version: Option<Version>,
    pub settings: Option<String>,
}

impl Probe {
    pub fn parse(output: &str) -> Self {
        let mut probe = Probe::default();
        for (key, value) in output.lines().filter_map(|line| line.split_once('\t')) {
            let given = (!value.is_empty()).then(|| value.to_owned());
            match key {
                "node" => probe.node = given,
                "claude" => probe.claude = given,
                "version" => probe.version = Version::parse(value),
                "settings" => probe.settings = given,
                _ => {}
            }
        }
        probe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADAPTERS: &str = r#"[
        {"version": "0.94.0", "dependencies.@anthropic-ai/claude-agent-sdk": "0.3.303"},
        {"version": "0.98.0", "dependencies.@anthropic-ai/claude-agent-sdk": "0.3.310"},
        {"version": "0.99.0", "dependencies.@anthropic-ai/claude-agent-sdk": "0.3.312"},
        {"version": "0.101.1", "dependencies.@anthropic-ai/claude-agent-sdk": "0.3.319"}
    ]"#;
    const SDKS: &str = r#"[
        {"version": "0.3.303", "claudeCodeVersion": "2.1.303"},
        {"version": "0.3.310", "claudeCodeVersion": "2.1.310"},
        {"version": "0.3.312", "claudeCodeVersion": "2.1.312"},
        {"version": "0.3.319", "claudeCodeVersion": "2.1.319"}
    ]"#;

    #[test]
    fn versions_read_from_claudes_own_output() {
        assert_eq!(
            Version::parse("2.1.311 (Claude Code)"),
            Some(Version(2, 1, 311))
        );
        assert_eq!(Version::parse("0.101.1"), Some(Version(0, 101, 1)));
        assert_eq!(Version::parse("0.101.2-preview.1"), None);
        assert_eq!(Version::parse("2.1"), None);
        assert!(Version(0, 101, 0) > Version(0, 99, 1));
        assert_eq!(Version(2, 1, 311).to_string(), "2.1.311");
    }

    #[test]
    fn the_newest_adapter_built_for_your_claude_or_older_is_chosen() {
        let adapters = adapters(ADAPTERS, SDKS).unwrap();
        let pick = |claude| newest_for(&adapters, claude).map(|adapter| adapter.version);
        assert_eq!(pick(Version(2, 1, 311)), Some(Version(0, 98, 0)));
        assert_eq!(pick(Version(2, 1, 312)), Some(Version(0, 99, 0)));
        assert_eq!(pick(Version(2, 1, 400)), Some(Version(0, 101, 1)));
        assert_eq!(pick(Version(2, 1, 200)), None);
        assert_eq!(
            newest_for(&adapters, Version(2, 1, 311)).unwrap().claude,
            Version(2, 1, 310)
        );
    }

    #[test]
    fn npm_answers_one_match_as_an_object() {
        let one =
            r#"{"version": "0.94.0", "dependencies.@anthropic-ai/claude-agent-sdk": "0.3.303"}"#;
        let sdk = r#"{"version": "0.3.303", "claudeCodeVersion": "2.1.303"}"#;
        assert_eq!(
            adapters(one, sdk).unwrap(),
            [Adapter {
                version: Version(0, 94, 0),
                claude: Version(2, 1, 303)
            }]
        );
        assert!(adapters("npm ERR!", sdk).is_err());
    }

    #[test]
    fn auto_is_asked_for_only_from_adapters_that_default_to_default_and_when_settings_name_no_mode()
    {
        let old = Version(0, 98, 0);
        assert_eq!(start_mode(old, None).as_deref(), Some("auto"));
        assert_eq!(
            start_mode(old, Some(r#"{"permissions": {"allow": []}}"#)).as_deref(),
            Some("auto")
        );
        assert_eq!(
            start_mode(old, Some(r#"{"permissions": {"defaultMode": "plan"}}"#)),
            None
        );
        assert_eq!(start_mode(Version(0, 101, 1), None), None);
    }

    #[test]
    fn the_probe_reads_what_the_login_shell_found() {
        let probe = Probe::parse(
            "node\t/opt/node\nclaude\t/opt/homebrew/bin/claude\nversion\t2.1.311 (Claude Code)\nsettings\t{ \"permissions\": {} } \n",
        );
        assert_eq!(
            probe,
            Probe {
                node: Some("/opt/node".into()),
                claude: Some("/opt/homebrew/bin/claude".into()),
                version: Some(Version(2, 1, 311)),
                settings: Some(r#"{ "permissions": {} } "#.into()),
            }
        );
        let bare = Probe::parse("node\t\nclaude\t\nsettings\t\n");
        assert_eq!(bare, Probe::default());
    }
}
