use std::fmt;

use serde_json::Value;

pub const PINNED_PACKAGE_JSON: &str = include_str!("../../../scripts/agent/package.json");
pub const PINNED_LOCK: &str = include_str!("../../../scripts/agent/package-lock.json");
const PINNED_CLAUDE_CODE: Version = Version(2, 1, 303);
const ADAPTER_PACKAGE: &str = "@agentclientprotocol/claude-agent-acp";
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

pub fn pinned() -> Adapter {
    let pin: Value = serde_json::from_str(PINNED_PACKAGE_JSON).unwrap_or_default();
    let version = pin["dependencies"][ADAPTER_PACKAGE]
        .as_str()
        .and_then(Version::parse)
        .unwrap_or(Version(0, 0, 0));
    Adapter {
        version,
        claude: PINNED_CLAUDE_CODE,
    }
}

pub fn for_claude(claude: Version) -> Result<Adapter, String> {
    let adapter = pinned();
    if adapter.claude <= claude {
        return Ok(adapter);
    }
    Err(format!(
        "Mozaic's Claude adapter {} needs Claude Code {} or newer, and yours is {claude}",
        adapter.version, adapter.claude
    ))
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
    fn the_adapter_is_the_one_version_mozaic_tested() {
        assert_eq!(
            pinned(),
            Adapter {
                version: Version(0, 94, 0),
                claude: Version(2, 1, 303)
            }
        );
        assert_eq!(for_claude(Version(2, 1, 303)), Ok(pinned()));
        assert_eq!(for_claude(Version(2, 1, 400)), Ok(pinned()));
        assert!(for_claude(Version(2, 1, 302)).is_err());
    }

    #[test]
    fn the_lockfile_holds_exactly_the_pinned_adapter_with_integrity_hashes() {
        let lock: Value = serde_json::from_str(PINNED_LOCK).unwrap();
        let packages = lock["packages"].as_object().unwrap();
        let adapter = &packages[&format!("node_modules/{ADAPTER_PACKAGE}")];
        assert_eq!(adapter["version"], pinned().version.to_string());
        let sdk = packages["node_modules/@anthropic-ai/claude-agent-sdk"]["version"]
            .as_str()
            .and_then(Version::parse)
            .unwrap();
        assert_eq!(sdk.2, pinned().claude.2);
        assert!(
            packages
                .iter()
                .filter(|(path, _)| !path.is_empty())
                .all(|(_, package)| package["integrity"].is_string()
                    && package["hasInstallScript"].is_null())
        );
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
