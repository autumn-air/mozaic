use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::extensions::{package_in, roots};
use crate::paths::folder_of;
use crate::{Paths, short_name, trashed};

pub(crate) const FOLDER: &str = "installed";
const RECORDS: &str = ".records";
const PREVIOUS: &str = ".previous";
pub const FORMAT: u32 = 1;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub folder: PathBuf,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Yours(PathBuf),
    Download(Download),
}

impl Found {
    pub fn folder(&self) -> &Path {
        match self {
            Found::Yours(folder) | Found::Download(Download { folder, .. }) => folder,
        }
    }
}

impl Download {
    pub fn at(folder: &Path) -> Option<Self> {
        let folder = folder.canonicalize().ok()?;
        let beside_records = downloaded(&folder) && folder.parent()?.join(RECORDS).is_dir();
        beside_records.then(|| Self::in_folder(folder))
    }

    pub fn trash(&self, paths: &Paths) -> Result<String, String> {
        let own = self.folder_name();
        let into = trashed(paths, &self.folder, &own)?;
        let previous = paths.installed().join(PREVIOUS);
        for left in [
            std::fs::remove_file(record_of(&self.folder)?),
            std::fs::remove_dir_all(previous.join(&own)),
            std::fs::remove_file(previous.join(format!("{own}.json"))),
        ] {
            left.or_else(|error| match error.kind() {
                ErrorKind::NotFound => Ok(()),
                _ => Err(format!(
                    "{} is in the Trash as {into}, but what Mozaic kept about it isn't gone: {error}",
                    self.name
                )),
            })?;
        }
        Ok(into)
    }

    fn in_folder(folder: PathBuf) -> Self {
        let own = name_of(&folder);
        let name = [
            package_in(&folder),
            record(&folder).ok().map(|record| record.package),
        ]
        .into_iter()
        .flatten()
        .find(|package| folder_of(package) == own)
        .unwrap_or(own);
        Self { folder, name }
    }

    fn folder_name(&self) -> String {
        name_of(&self.folder)
    }
}

fn name_of(folder: &Path) -> String {
    folder
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub fn downloads(paths: &Paths) -> Result<Vec<Download>, String> {
    let installed = paths.installed();
    let failed = |error: std::io::Error| format!("{}: {error}", installed.display());
    let entries = match std::fs::read_dir(&installed) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(failed)?,
    };
    let mut folders = entries
        .map(|entry| entry.map(|entry| entry.path()).map_err(failed))
        .collect::<Result<Vec<_>, _>>()?;
    folders.retain(|folder| folder.is_dir() && !name_of(folder).starts_with('.'));
    folders.sort();
    Ok(folders.into_iter().map(Download::in_folder).collect())
}

pub fn folder(paths: &Paths, package: &str) -> PathBuf {
    paths.installed().join(folder_of(package))
}

pub fn holding(dir: &Path, package: &str) -> Option<PathBuf> {
    roots(dir)
        .unwrap_or_default()
        .into_iter()
        .find(|root| package_in(root).is_some_and(|held| held == package))
}

pub fn find(paths: &Paths, name: &str) -> Result<Option<Found>, String> {
    let whole = name.contains(':');
    if !whole && let Some(folder) = yours(paths, name) {
        return Ok(Some(Found::Yours(folder)));
    }
    let all = downloads(paths)?;
    let first = |wanted: &dyn Fn(&Download) -> bool| all.iter().find(|each| wanted(each)).cloned();
    if whole {
        return Ok(first(&|each| each.name == name).map(Found::Download));
    }
    if let Some(download) = first(&|each| each.folder_name() == name) {
        return Ok(Some(Found::Download(download)));
    }
    let short: Vec<&Download> = all
        .iter()
        .filter(|each| short_name(&each.name) == name)
        .collect();
    match short.as_slice() {
        [] => Ok(None),
        [only] => Ok(Some(Found::Download((*only).clone()))),
        several => Err(shared(name, several)),
    }
}

fn yours(paths: &Paths, name: &str) -> Option<PathBuf> {
    let mut parts = Path::new(name).components();
    let plain = matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(_)), None)
    );
    let folder = paths.your_extensions().join(name);
    (plain && std::fs::symlink_metadata(&folder).is_ok()).then_some(folder)
}

fn shared(name: &str, downloads: &[&Download]) -> String {
    let count = if downloads.len() == 2 {
        "two"
    } else {
        "several"
    };
    let names: Vec<&str> = downloads.iter().map(|each| each.name.as_str()).collect();
    format!(
        "{count} downloads are named {name}: {}; use the full name",
        names.join(" and ")
    )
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

    fn holds(folder: &Path, package: &str) -> PathBuf {
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        std::fs::write(folder.join("mozaic.toml"), "").unwrap();
        std::fs::write(
            folder.join("wit/extension.wit"),
            format!("package {package}@0.3.0;\n"),
        )
        .unwrap();
        folder.to_owned()
    }

    fn theirs(folder: &Path, name: &str) -> Option<Found> {
        Some(Found::Download(Download {
            folder: folder.to_owned(),
            name: name.to_owned(),
        }))
    }

    #[test]
    fn a_download_is_found_by_its_package_its_folder_and_its_short_name() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::Paths::under(dir.path(), Path::new("/repo"));
        assert_eq!(find(&paths, "queue"), Ok(None));
        std::fs::create_dir_all(paths.your_extensions()).unwrap();
        let folder = holds(&paths.installed().join("kim-queue"), "kim:queue");
        std::fs::create_dir_all(paths.installed().join(RECORDS)).unwrap();
        for name in ["kim:queue", "kim-queue", "queue"] {
            assert_eq!(
                find(&paths, name),
                Ok(theirs(&folder, "kim:queue")),
                "{name}"
            );
        }
        for name in [
            "kim",
            "lee:queue",
            RECORDS,
            "",
            "..",
            "../installed/kim-queue",
        ] {
            assert_eq!(find(&paths, name), Ok(None), "{name}");
        }
    }

    #[test]
    fn your_folder_wins_a_short_name_and_never_a_whole_package() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::Paths::under(dir.path(), Path::new("/repo"));
        let theirs_at = holds(&paths.installed().join("kim-queue"), "kim:queue");
        for name in ["queue", "kim-queue", "kim:queue"] {
            let yours = holds(&paths.your_extensions().join(name), "me:queue");
            let found = if name.contains(':') {
                theirs(&theirs_at, "kim:queue")
            } else {
                Some(Found::Yours(yours))
            };
            assert_eq!(find(&paths, name), Ok(found), "{name}");
        }
    }

    #[test]
    fn a_folder_name_wins_over_a_short_one_and_two_short_ones_need_the_whole() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::Paths::under(dir.path(), Path::new("/repo"));
        let a = holds(&paths.installed().join("a-queue"), "a:queue");
        holds(&paths.installed().join("b-queue"), "b:queue");
        holds(&paths.installed().join("c-a-queue"), "c:a-queue");
        assert_eq!(
            find(&paths, "queue"),
            Err("two downloads are named queue: a:queue and b:queue; use the full name".to_owned())
        );
        assert_eq!(find(&paths, "a-queue"), Ok(theirs(&a, "a:queue")));
        assert_eq!(find(&paths, "a:queue"), Ok(theirs(&a, "a:queue")));
        holds(&paths.installed().join("d-queue"), "d:queue");
        assert_eq!(
            find(&paths, "queue"),
            Err(
                "several downloads are named queue: a:queue and b:queue and d:queue; use the full name"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_download_that_cant_say_its_package_is_named_by_its_record_or_else_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::Paths::under(dir.path(), Path::new("/repo"));
        let folder = download(dir.path(), &written().to_string());
        assert_eq!(find(&paths, "queue"), Ok(theirs(&folder, "kim:queue")));
        std::fs::remove_dir_all(dir.path().join("installed/.records")).unwrap();
        assert_eq!(find(&paths, "kim-queue"), Ok(theirs(&folder, "kim-queue")));
        let misnamed = holds(&paths.installed().join("other"), "kim:queue");
        assert_eq!(find(&paths, "other"), Ok(theirs(&misnamed, "other")));
        assert_eq!(find(&paths, "kim:queue"), Ok(None));
    }

    #[test]
    fn a_folder_is_a_download_when_it_lies_beside_the_records() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let folder = holds(&root.join("installed/kim-queue"), "kim:queue");
        assert_eq!(Download::at(&folder), None);
        std::fs::create_dir_all(root.join("installed/.records")).unwrap();
        let found = Some(Download {
            folder: folder.clone(),
            name: "kim:queue".to_owned(),
        });
        assert_eq!(Download::at(&folder), found);
        assert_eq!(Download::at(&folder.join("wit/..")), found);
        let link = root.join("queue");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        assert_eq!(Download::at(&link), found);
        assert_eq!(Download::at(&folder.join("wit")), None);
        assert_eq!(Download::at(&root.join("installed/kim-gone")), None);
    }

    #[test]
    fn a_trashed_download_leaves_no_record_and_no_version_before_it() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::Paths::under(dir.path(), Path::new("/repo"));
        let folder = download(dir.path(), &written().to_string());
        let installed = paths.installed();
        for name in ["kim-queue", "kim-other"] {
            std::fs::create_dir_all(installed.join(".previous").join(name)).unwrap();
            std::fs::write(installed.join(format!(".previous/{name}.json")), "{}").unwrap();
        }
        let Ok(Some(Found::Download(found))) = find(&paths, "kim:queue") else {
            panic!("it wasn't found");
        };
        assert_eq!(found.trash(&paths), Ok("kim-queue".to_owned()));
        assert!(dir.path().join(".Trash/kim-queue").is_dir());
        assert!(!folder.exists());
        assert!(!installed.join(".records/kim-queue.json").exists());
        assert!(!installed.join(".previous/kim-queue").exists());
        assert!(!installed.join(".previous/kim-queue.json").exists());
        assert!(installed.join(".previous/kim-other").is_dir());
        assert!(installed.join(".previous/kim-other.json").is_file());
        download(dir.path(), "{}");
        std::fs::remove_dir_all(installed.join(".records")).unwrap();
        assert!(found.trash(&paths).is_ok());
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
