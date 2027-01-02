use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use semver::{BuildMetadata, Prerelease, Version, VersionReq};
use toml::de::DeTable;
use wit_parser::validate_id;

use crate::{depends, parse_text};

pub const MOZAIC: &str = "mozaic";
const MANIFEST: &str = "mozaic.toml";
const USES: &str = "uses";
const FOLDERS_ABOVE: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Range {
    written: String,
    wanted: VersionReq,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uses {
    ranges: BTreeMap<String, Range>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutOfRange {
    pub package: String,
    pub range: String,
    pub found: Option<Version>,
}

impl Range {
    fn read(value: &toml::Value) -> Option<Self> {
        let written = value.as_str()?;
        Some(Range {
            written: written.to_owned(),
            wanted: VersionReq::parse(written).ok()?,
        })
    }

    pub fn holds(&self, version: &Version) -> bool {
        let named = self.wanted.comparators.iter().any(|wanted| {
            !wanted.pre.is_empty()
                && (wanted.major, wanted.minor, wanted.patch)
                    == (version.major, Some(version.minor), Some(version.patch))
        });
        let pre = if named {
            version.pre.clone()
        } else {
            Prerelease::EMPTY
        };
        self.wanted.matches(&Version {
            pre,
            ..without_build(version)
        })
    }
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

pub fn manifest_beside(wit: &Path) -> Option<PathBuf> {
    wit.ancestors()
        .skip(1)
        .take(1 + FOLDERS_ABOVE)
        .map(|folder| folder.join(MANIFEST))
        .find(|manifest| manifest.is_file())
}

pub fn declared_at(manifest: &str, package: &str) -> Option<(usize, usize)> {
    let table = DeTable::parse(manifest).ok()?;
    let uses = table.get_ref().get(USES)?.get_ref().as_table()?;
    let (key, _) = uses.get_key_value(package)?;
    let before = &manifest[..key.span().start];
    let line = before.matches('\n').count() + 1;
    let column = before.len() - before.rfind('\n').map_or(0, |newline| newline + 1) + 1;
    Some((line, column))
}

pub fn optional_in(wit: &Path, text: &str) -> anyhow::Result<Vec<String>> {
    Ok(depends::optional_packages(&parse_text(wit, text)?))
}

impl Uses {
    pub fn beside(wit: &Path) -> anyhow::Result<Self> {
        let Some(manifest) = manifest_beside(wit) else {
            return Ok(Uses::default());
        };
        let reading = || format!("reading {}", manifest.display());
        let text = std::fs::read_to_string(&manifest).with_context(reading)?;
        Self::read(&toml::from_str(&text).with_context(reading)?)
    }

    pub fn read(manifest: &toml::Table) -> anyhow::Result<Self> {
        let Some(uses) = manifest.get(USES) else {
            return Ok(Uses::default());
        };
        let Some(uses) = uses.as_table() else {
            bail!(
                "mozaic.toml's [uses] isn't a table of packages and ranges, such as \"mozaic:agent\" = \">=0.13, <0.15\""
            );
        };
        let mut ranges = BTreeMap::new();
        for (key, value) in uses {
            if key != MOZAIC && !names_a_package(key) {
                bail!(
                    "mozaic.toml's [uses]: \"{key}\" isn't a package name, such as \"mozaic:agent\""
                );
            }
            let range = Range::read(value).with_context(|| {
                format!(
                    "mozaic.toml's [uses]: \"{key}\" = {value} isn't a range of versions, such as \">=0.13, <0.15\""
                )
            })?;
            ranges.insert(key.clone(), range);
        }
        Ok(Uses { ranges })
    }

    pub fn range(&self, package: &str) -> Option<&Range> {
        self.ranges.get(package)
    }

    pub fn packages(&self) -> impl Iterator<Item = &str> {
        self.ranges
            .keys()
            .map(String::as_str)
            .filter(|key| *key != MOZAIC)
    }
}

pub fn outside_release(manifest: &str, release: &str) -> Option<OutOfRange> {
    let release = Version::parse(release).ok()?;
    let manifest: toml::Table = toml::from_str(manifest).ok()?;
    let range = Range::read(manifest.get(USES)?.get(MOZAIC)?)?;
    (!range.holds(&release)).then(|| OutOfRange::new(MOZAIC, &range, Some(&release)))
}

fn names_a_package(key: &str) -> bool {
    key.split_once(':').is_some_and(|(namespace, name)| {
        validate_id(namespace).is_ok() && validate_id(name).is_ok()
    })
}

fn without_build(version: &Version) -> Version {
    Version {
        build: BuildMetadata::EMPTY,
        ..version.clone()
    }
}

impl OutOfRange {
    pub fn new(package: &str, range: &Range, found: Option<&Version>) -> Self {
        OutOfRange {
            package: package.to_owned(),
            range: range.written.clone(),
            found: found.map(without_build),
        }
    }

    pub fn while_running(&self) -> String {
        self.said("running")
    }

    fn said(&self, there: &str) -> String {
        let Self {
            package,
            range,
            found,
        } = self;
        match found {
            Some(release) if package == MOZAIC => {
                format!("it works with Mozaic {range}, and this is Mozaic {release}")
            }
            Some(found) => format!("it works with {package} {range}, and {found} is {there}"),
            None => format!("it works with {package} {range}, which isn't {there}"),
        }
    }
}

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said("installed"))
    }
}

impl std::error::Error for OutOfRange {}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(manifest: &str) -> anyhow::Result<Uses> {
        Uses::read(&manifest.parse().unwrap())
    }

    fn range(written: &str) -> Range {
        Range::read(&toml::Value::String(written.to_owned())).unwrap()
    }

    fn at(version: &str) -> Version {
        Version::parse(version).unwrap()
    }

    #[test]
    fn a_range_names_a_package_or_mozaic_itself() {
        let uses =
            read("[uses]\nmozaic = \">=0.2\"\n\"mozaic:agent\" = \">=0.13, <0.15\"\n").unwrap();
        assert_eq!(uses.range("mozaic:agent"), Some(&range(">=0.13, <0.15")));
        assert_eq!(uses.range(MOZAIC), Some(&range(">=0.2")));
        assert_eq!(uses.range("mozaic:git"), None);
        assert_eq!(read("id = \"me.x\"\n").unwrap(), Uses::default());
    }

    #[test]
    fn a_range_or_a_key_that_cant_be_read_is_said_as_it_was_written() {
        let said = |line: &str| read(&format!("[uses]\n{line}\n")).unwrap_err().to_string();
        assert_eq!(
            said("\"mozaic:agent\" = \"0.13+\""),
            "mozaic.toml's [uses]: \"mozaic:agent\" = \"0.13+\" isn't a range of versions, such as \">=0.13, <0.15\""
        );
        assert_eq!(
            said("mozaic = 2"),
            "mozaic.toml's [uses]: \"mozaic\" = 2 isn't a range of versions, such as \">=0.13, <0.15\""
        );
        for key in [
            "agent",
            "mozaic:agent@0.13.0",
            "mozaic:agent/facts",
            "a:B c",
            "",
        ] {
            assert_eq!(
                said(&format!("\"{key}\" = \">=0.13\"")),
                format!(
                    "mozaic.toml's [uses]: \"{key}\" isn't a package name, such as \"mozaic:agent\""
                )
            );
        }
        assert_eq!(
            read("uses = \"mozaic:agent\"").unwrap_err().to_string(),
            "mozaic.toml's [uses] isn't a table of packages and ranges, such as \"mozaic:agent\" = \">=0.13, <0.15\""
        );
    }

    #[test]
    fn a_range_holds_the_versions_semver_says() {
        let two = range(">=0.13, <0.15");
        for (version, held) in [
            ("0.12.9", false),
            ("0.13.0", true),
            ("0.14.7", true),
            ("0.15.0", false),
        ] {
            assert_eq!(two.holds(&at(version)), held, "{version}");
        }
        assert!(range("0.13.2").holds(&at("0.13.4")));
        assert!(!range("0.13.2").holds(&at("0.14.0")));
    }

    #[test]
    fn a_prerelease_counts_as_its_release_unless_the_range_names_one_of_that_version() {
        assert!(range(">=0.2").holds(&at("0.2.0-rc.1")));
        assert!(range(">=0.2").holds(&at("0.2.0-rc.1+abc")));
        assert!(!range("<0.15").holds(&at("0.15.0-rc.1")));
        let named = range(">=0.2.0-rc.2, <0.3");
        assert!(!named.holds(&at("0.2.0-rc.1")));
        assert!(named.holds(&at("0.2.0-rc.2")));
        assert!(named.holds(&at("0.2.0")));
        assert!(named.holds(&at("0.2.1-rc.1")));
        assert!(!named.holds(&at("0.3.0-rc.1")));
    }

    #[test]
    fn build_metadata_changes_nothing_and_isnt_shown() {
        assert!(range("=0.2.0").holds(&at("0.2.0+abc")));
        let out = OutOfRange::new(
            "mozaic:agent",
            &range(">=0.13, <0.15"),
            Some(&at("0.15.0-rc.1+abc")),
        );
        assert_eq!(
            out.to_string(),
            "it works with mozaic:agent >=0.13, <0.15, and 0.15.0-rc.1 is installed"
        );
    }

    #[test]
    fn a_package_out_of_range_is_installed_in_a_build_and_running_in_the_daemon() {
        let agent = range(">=0.13,<0.15");
        let found = OutOfRange::new("mozaic:agent", &agent, Some(&at("0.15.0")));
        assert_eq!(
            found.to_string(),
            "it works with mozaic:agent >=0.13,<0.15, and 0.15.0 is installed"
        );
        assert_eq!(
            found.while_running(),
            "it works with mozaic:agent >=0.13,<0.15, and 0.15.0 is running"
        );
        let missing = OutOfRange::new("mozaic:agent", &agent, None);
        assert_eq!(
            missing.to_string(),
            "it works with mozaic:agent >=0.13,<0.15, which isn't installed"
        );
        assert_eq!(
            missing.while_running(),
            "it works with mozaic:agent >=0.13,<0.15, which isn't running"
        );
    }

    #[test]
    fn mozaics_own_range_is_read_past_what_this_mozaic_cant_read() {
        let newer = "[uses]\nmozaic = \">=0.3\"\n\"mozaic:agent\" = { version = 1 }\n";
        let out = outside_release(newer, "0.2.0+abc").unwrap();
        let said = "it works with Mozaic >=0.3, and this is Mozaic 0.2.0";
        assert_eq!(out.to_string(), said);
        assert_eq!(out.while_running(), said);
        assert_eq!(outside_release(newer, "0.3.0-rc.1"), None);
        for manifest in ["", "[uses]\nmozaic = \"new\"\n", "[uses\n"] {
            assert_eq!(outside_release(manifest, "0.2.0"), None, "{manifest}");
        }
    }

    #[test]
    fn ranges_come_from_the_nearest_manifest_up_to_two_folders_above_the_wit_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("queue");
        std::fs::create_dir_all(root.join("wit/history/deeper")).unwrap();
        std::fs::write(
            root.join(MANIFEST),
            "[uses]\n\"mozaic:agent\" = \">=0.13\"\n",
        )
        .unwrap();
        let found = |wit: &str| {
            Uses::beside(&root.join(wit))
                .unwrap()
                .range("mozaic:agent")
                .is_some()
        };
        assert!(found("panel.wit"));
        assert!(found("wit/queue.wit"));
        assert!(found("wit/history/queue@0.1.0.wit"));
        assert!(!found("wit/history/deeper/queue.wit"));
        std::fs::write(root.join("wit").join(MANIFEST), "").unwrap();
        assert!(!found("wit/queue.wit"));
    }

    #[test]
    fn a_range_is_found_where_it_is_written() {
        for (manifest, at) in [
            (
                "# \"mozaic:agent\" = \"1\"\n[uses]\n  \"mozaic:agent\" = \"0.13\"\n",
                Some((3, 3)),
            ),
            (
                "uses = { mozaic = \"0.2\", 'mozaic:agent' = \"0.13\" }\n",
                Some((1, 26)),
            ),
            ("\nuses.\"mozaic:agent\" = \"0.13\"\n", Some((2, 6))),
            ("[uses]\n\"mozaic:git\" = \"0.13\"\n", None),
            ("[uses\n", None),
        ] {
            assert_eq!(declared_at(manifest, "mozaic:agent"), at, "{manifest}");
        }
    }

    #[test]
    fn a_manifest_that_isnt_toml_names_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join(MANIFEST);
        std::fs::write(&manifest, "[uses\n").unwrap();
        let error = Uses::beside(&dir.path().join("panel.wit")).unwrap_err();
        assert_eq!(error.to_string(), format!("reading {}", manifest.display()));
    }
}
