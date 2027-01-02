use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::short_name;

pub(crate) const FOLDER: &str = "installed";
const RECORDS: &str = ".records";
const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub format: u32,
    pub package: String,
    pub version: String,
    pub repo: String,
    pub commit: String,
    pub source: Source,
    pub archive: Archive,
    pub files: Vec<File>,
    pub installed_at: String,
    pub tools: BTreeMap<String, String>,
    pub reads_confirmed: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Github { tag: String, pinned: bool },
    Folder { path: PathBuf },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Archive {
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct File {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

pub fn downloaded(folder: &Path) -> bool {
    folder.parent().and_then(Path::file_name) == Some(OsStr::new(FOLDER))
}

pub fn named<'a>(folder: &Path, package: &'a str) -> &'a str {
    if downloaded(folder) {
        package
    } else {
        short_name(package)
    }
}

fn record_of(folder: &Path) -> Result<PathBuf, String> {
    match (folder.parent(), folder.file_name()) {
        (Some(installed), Some(name)) if downloaded(folder) => Ok(installed
            .join(RECORDS)
            .join(format!("{}.json", name.to_string_lossy()))),
        _ => Err(format!("{} isn't a download", folder.display())),
    }
}

pub fn record(folder: &Path) -> Result<Record, String> {
    let path = record_of(folder)?;
    if !folder.is_dir() {
        return Err(format!("{} is gone", folder.display()));
    }
    let failed = |why: String| format!("{}: {why}", path.display());
    let text = std::fs::read(&path).map_err(|error| failed(error.to_string()))?;
    let record: Record =
        serde_json::from_slice(&text).map_err(|error| failed(error.to_string()))?;
    if record.format != FORMAT {
        return Err(failed("it was written by another Mozaic".to_owned()));
    }
    Ok(record)
}

pub fn keep(folder: &Path, record: &Record) -> Result<(), String> {
    let text = serde_json::to_string_pretty(record).map_err(|error| error.to_string())?;
    crate::settings::write(&record_of(folder)?, &text).map_err(|error| format!("{error:#}"))
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::{Value, json};

    use super::*;

    pub(crate) fn written() -> Value {
        json!({
            "format": 1,
            "package": "kim:queue",
            "version": "0.3.0",
            "repo": "https://github.com/kim/queue",
            "commit": "1a2b3c4d5e6f1a2b3c4d5e6f1a2b3c4d5e6f1a2b",
            "source": {"kind": "github", "tag": "v0.3.0", "pinned": false},
            "archive": {"size": 1_468_006, "sha256": "ab"},
            "files": [{"path": "mozaic.toml", "size": 812, "sha256": "cd"}],
            "installedAt": "2027-01-01T09:12:00Z",
            "tools": {"look": "{}"},
            "readsConfirmed": ["look"],
        })
    }

    pub(crate) fn download(data: &Path, record: &str) -> PathBuf {
        let folder = data.join("installed/kim-queue");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(data.join("installed/.records")).unwrap();
        std::fs::write(data.join("installed/.records/kim-queue.json"), record).unwrap();
        folder
    }

    #[test]
    fn a_download_is_told_by_the_folder_it_is_in_even_once_that_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::Paths::under(dir.path(), Path::new("/repo"));
        let theirs = paths.installed().join("kim-queue");
        assert!(downloaded(&theirs));
        std::fs::create_dir_all(&theirs).unwrap();
        assert!(downloaded(&theirs));
        assert!(downloaded(&paths.installed().join("kim-queue/")));
        let yours = paths.your_extensions();
        std::fs::create_dir_all(&yours).unwrap();
        assert!(!downloaded(&yours.join("queue")));
        assert!(!downloaded(&yours.join("installed")));
        std::os::unix::fs::symlink(dir.path(), yours.join("linked")).unwrap();
        assert!(!downloaded(&yours.join("linked")));
        std::os::unix::fs::symlink(&yours, paths.installed().join("kim-linked")).unwrap();
        assert!(downloaded(&paths.installed().join("kim-linked")));
        assert!(!downloaded(Path::new("/")));
    }

    #[test]
    fn a_download_is_named_by_its_whole_package_and_yours_by_its_short_name() {
        assert_eq!(
            named(Path::new("/d/installed/kim-git"), "kim:git"),
            "kim:git"
        );
        assert_eq!(named(Path::new("/c/extensions/git"), "kim:git"), "git");
    }

    #[test]
    fn a_record_reads_back_as_it_was_kept() {
        let dir = tempfile::tempdir().unwrap();
        let folder = download(dir.path(), &written().to_string());
        let mut read = record(&folder).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), written());
        read.source = Source::Folder {
            path: "/packed/kim-queue-0.3.0".into(),
        };
        keep(&folder, &read).unwrap();
        assert_eq!(record(&folder).unwrap(), read);
    }

    #[test]
    fn a_record_with_a_field_this_mozaic_doesnt_know_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let mut newer = written();
        newer["starred"] = true.into();
        newer["source"]["host"] = "github.com".into();
        let folder = download(dir.path(), &newer.to_string());
        assert_eq!(
            serde_json::to_value(record(&folder).unwrap()).unwrap(),
            written()
        );
    }

    #[test]
    fn a_record_that_is_missing_broken_newer_or_has_no_folder_isnt_read() {
        let dir = tempfile::tempdir().unwrap();
        let folder = download(dir.path(), "{\"format\": 1");
        assert!(record(&folder).is_err());
        let mut newer = written();
        newer["format"] = 2.into();
        download(dir.path(), &newer.to_string());
        assert!(record(&folder).is_err());
        std::fs::remove_file(dir.path().join("installed/.records/kim-queue.json")).unwrap();
        assert!(record(&folder).is_err());
        download(dir.path(), &written().to_string());
        assert!(record(&folder).is_ok());
        std::fs::remove_dir(&folder).unwrap();
        assert!(record(&folder).is_err());
        assert!(record(&dir.path().join("extensions/queue")).is_err());
    }
}
