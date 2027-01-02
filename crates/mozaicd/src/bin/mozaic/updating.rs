use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mozaicd::ADDED;
use serde::{Deserialize, Serialize};

use crate::ext::shell_word;
use crate::share::{COMMIT, PINNED, unsaved, untouched};
use crate::source::short;
use crate::{git, panel, pins};

pub const WAIT: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(50);
const UPDATING: &str = "mozaic.updating";
pub const LOCK: &str = ".git/mozaic-updating.lock";
const KEPT: &str = ".git/mozaic-updating";
const BEFORE: &str = "before.json";
const PLACING: &str = ".git/mozaic-placing";
const GIT: &str = ".git";
const REFS: &str = ".git/refs";
const WASM: [&str; 2] = ["folds.wasm", "reactor.wasm"];
const WIT: &str = "wit";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Kept,
    Marked,
    Reset,
    Placed,
    Recorded,
    Unmarked,
    BackReset,
    BackPlaced,
    BackRecorded,
}

pub type After<'a> = &'a mut dyn FnMut(Step) -> Result<(), String>;

#[derive(Debug, PartialEq, Eq)]
pub struct Built(BTreeMap<PathBuf, Vec<u8>>);

#[derive(Debug, Serialize, Deserialize)]
struct Before {
    commit: String,
    added: Option<String>,
    pin: Option<String>,
    tools: Option<String>,
}

#[derive(Clone, Copy)]
struct Yours<'a> {
    folder: &'a Path,
    name: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Look {
    pub commit: String,
    pub pin: Option<String>,
    pub stays: Option<String>,
}

#[derive(Debug)]
pub struct Alone<'a> {
    folder: &'a Path,
    name: &'a str,
    _lock: File,
}

fn failed(path: &Path) -> impl Fn(std::io::Error) -> String {
    move |error| format!("{}: {error}", path.display())
}

fn files_under(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed(folder)(error)),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(failed(folder))?.path();
        if path.is_dir() {
            files.extend(files_under(&path)?);
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

fn built_files(folder: &Path, wit: bool) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = WASM
        .iter()
        .map(|name| folder.join(name))
        .filter(|path| path.is_file())
        .collect();
    if wit {
        files.extend(files_under(&folder.join(WIT))?);
    }
    Ok(files)
}

impl Built {
    pub fn of(folder: &Path) -> Result<Self, String> {
        Self::read(folder, panel::is_panel(folder))
    }

    fn read(folder: &Path, wit: bool) -> Result<Self, String> {
        built_files(folder, wit)?
            .into_iter()
            .map(|path| {
                let bytes = std::fs::read(&path).map_err(failed(&path))?;
                let name = path.strip_prefix(folder).unwrap_or(&path).to_owned();
                Ok((name, bytes))
            })
            .collect::<Result<_, String>>()
            .map(Self)
    }

    fn holds_wit(&self) -> bool {
        self.0.keys().any(|path| path.starts_with(WIT))
    }

    fn write(&self, folder: &Path) -> Result<(), String> {
        for (name, bytes) in &self.0 {
            let path = folder.join(name);
            with_its_folder(&path)?;
            std::fs::write(&path, bytes).map_err(failed(&path))?;
        }
        Ok(())
    }

    fn place(&self, folder: &Path) -> Result<(), String> {
        let placing = folder.join(PLACING);
        for (name, bytes) in &self.0 {
            let path = folder.join(name);
            with_its_folder(&path)?;
            std::fs::write(&placing, bytes).map_err(failed(&placing))?;
            std::fs::rename(&placing, &path).map_err(failed(&path))?;
        }
        for path in built_files(folder, panel::is_panel(folder))? {
            let name = path.strip_prefix(folder).unwrap_or(&path);
            if !self.0.contains_key(name) {
                std::fs::remove_file(&path).map_err(failed(&path))?;
            }
        }
        Ok(())
    }
}

fn with_its_folder(path: &Path) -> Result<(), String> {
    path.parent().map_or(Ok(()), |parent| {
        std::fs::create_dir_all(parent).map_err(failed(parent))
    })
}

fn config(folder: &Path, key: &str) -> Option<String> {
    git::run(folder, &["config", "--get", key]).ok()
}

fn configure(folder: &Path, key: &str, value: Option<&str>) -> Result<(), String> {
    match value {
        Some(value) => git::run(folder, &["config", key, value]).map(drop),
        None if config(folder, key).is_none() => Ok(()),
        None => git::run(folder, &["config", "--unset", key]).map(drop),
    }
}

fn locked(folder: &Path, name: &str, wait: Duration) -> Result<File, String> {
    let path = folder.join(LOCK);
    let lock = File::create(&path).map_err(failed(&path))?;
    let until = Instant::now() + wait;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(LOOK_AGAIN);
            }
            Err(TryLockError::WouldBlock) => {
                return Err(format!(
                    "another update of {name} is running; try again when it's done"
                ));
            }
            Err(TryLockError::Error(error)) => return Err(failed(&path)(error)),
        }
    }
}

fn listed(folder: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let listed = git::output(folder, args, &[])?;
    Ok(String::from_utf8_lossy(&listed)
        .split_terminator('\0')
        .map(str::to_owned)
        .collect())
}

pub fn alone<'a>(
    folder: &'a Path,
    name: &'a str,
    wait: Duration,
    after: After<'_>,
) -> Result<Alone<'a>, String> {
    let alone = Alone {
        folder,
        name,
        _lock: locked(folder, name, wait)?,
    };
    if let Some(next) = config(folder, UPDATING) {
        let yours = Yours { folder, name };
        let before = yours.before()?;
        yours.unchanged_since(&before, &next)?;
        alone.put_back(&before, after)?;
        println!(
            "{name}'s last update was cut short, so {} was put back first",
            short(&before.commit)
        );
    }
    Ok(alone)
}

pub fn look(folder: &Path, name: &str) -> Result<Look, String> {
    let yours = Yours { folder, name };
    let lock = File::open(folder.join(LOCK)).ok();
    let busy = lock
        .as_ref()
        .is_some_and(|lock| lock.try_lock_shared().is_err());
    let head = git::run(folder, &["rev-parse", "HEAD"])?;
    let pin = config(folder, PINNED);
    let Some(next) = config(folder, UPDATING) else {
        let stays = if busy { None } else { yours.kept_by_you()? };
        return Ok(Look {
            commit: head,
            pin,
            stays,
        });
    };
    let (commit, pin, stays) = match yours.before() {
        Ok(before) => {
            let changed = || yours.unchanged_since(&before, &next).err();
            let stays = if busy { None } else { changed() };
            (before.commit, before.pin, stays)
        }
        Err(_) if busy => (head, pin, None),
        Err(why) => (head, pin, Some(why)),
    };
    Ok(Look { commit, pin, stays })
}

impl Alone<'_> {
    pub fn take_in(
        &self,
        commit: &str,
        built: &Built,
        record: impl FnOnce() -> Result<(), String>,
        after: After<'_>,
    ) -> Result<(), String> {
        let before = self.keep()?;
        after(Step::Kept)?;
        let Err(why) = self.changed(commit, built, record, after) else {
            drop(std::fs::remove_dir_all(self.folder.join(KEPT)));
            return Ok(());
        };
        let Self { name, .. } = self;
        let had = short(&before.commit);
        Err(match self.put_back(&before, after) {
            Ok(()) => format!("{name} couldn't be updated, so {had} was put back: {why}"),
            Err(again) => format!(
                "{name} couldn't be updated ({why}), and {had} couldn't be put back ({again}); run mozaic ext update {name} to put it back"
            ),
        })
    }

    fn keep(&self) -> Result<Before, String> {
        let kept = self.folder.join(KEPT);
        match std::fs::remove_dir_all(&kept) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(&kept)(error)),
            _ => std::fs::create_dir_all(&kept).map_err(failed(&kept))?,
        }
        Built::of(self.folder)?.write(&kept)?;
        let before = Before {
            commit: git::run(self.folder, &["rev-parse", "HEAD"])?,
            added: config(self.folder, ADDED),
            pin: config(self.folder, PINNED),
            tools: config(self.folder, pins::PINNED),
        };
        let path = kept.join(BEFORE);
        let text = serde_json::to_string(&before).map_err(|error| error.to_string())?;
        std::fs::write(&path, text).map_err(failed(&path))?;
        Ok(before)
    }

    fn changed(
        &self,
        commit: &str,
        built: &Built,
        record: impl FnOnce() -> Result<(), String>,
        after: After<'_>,
    ) -> Result<(), String> {
        configure(self.folder, UPDATING, Some(commit))?;
        after(Step::Marked)?;
        self.reset(commit, built)?;
        after(Step::Reset)?;
        built.place(self.folder)?;
        after(Step::Placed)?;
        record()?;
        after(Step::Recorded)?;
        configure(self.folder, UPDATING, None)?;
        after(Step::Unmarked)
    }

    fn reset(&self, commit: &str, built: &Built) -> Result<(), String> {
        let wit = self.folder.join(WIT);
        if panel::is_panel(self.folder) && !built.holds_wit() && wit.is_dir() {
            std::fs::remove_dir_all(&wit).map_err(failed(&wit))?;
        }
        git::run(self.folder, &["reset", "--quiet", "--hard", commit]).map(drop)
    }

    fn put_back(&self, before: &Before, after: After<'_>) -> Result<(), String> {
        for left in self.yours().left_by_git()? {
            std::fs::remove_file(&left).map_err(failed(&left))?;
        }
        let kept = self.folder.join(KEPT);
        let built = Built::read(&kept, true)?;
        self.reset(&before.commit, &built)?;
        after(Step::BackReset)?;
        built.place(self.folder)?;
        after(Step::BackPlaced)?;
        for (key, value) in [
            (COMMIT, Some(&before.commit)),
            (ADDED, before.added.as_ref()),
            (PINNED, before.pin.as_ref()),
            (pins::PINNED, before.tools.as_ref()),
        ] {
            configure(self.folder, key, value.map(String::as_str))?;
        }
        after(Step::BackRecorded)?;
        configure(self.folder, UPDATING, None)?;
        drop(std::fs::remove_dir_all(kept));
        Ok(())
    }

    fn yours(&self) -> Yours<'_> {
        let Self { folder, name, .. } = *self;
        Yours { folder, name }
    }
}

impl Yours<'_> {
    fn kept_by_you(&self) -> Result<Option<String>, String> {
        match untouched(self.folder, self.name) {
            Err(why) if why == unsaved(self.name) => Ok(Some(why)),
            other => other.map(|()| None),
        }
    }

    fn left_by_git(&self) -> Result<Vec<PathBuf>, String> {
        let git = self.folder.join(GIT);
        let mut left = files_under(&self.folder.join(REFS))?;
        for entry in std::fs::read_dir(&git).map_err(failed(&git))? {
            left.push(entry.map_err(failed(&git))?.path());
        }
        let ours = self.folder.join(LOCK);
        left.retain(|path| path.extension().is_some_and(|end| end == "lock") && *path != ours);
        left.sort();
        Ok(left)
    }

    fn before(&self) -> Result<Before, String> {
        let path = self.folder.join(KEPT).join(BEFORE);
        crate::bump::read(&path)
            .and_then(|text| {
                serde_json::from_str(&text)
                    .map_err(|error| format!("{}: {error}", path.display()))
            })
            .map_err(|why| {
                format!(
                    "{0}'s last update was cut short, and what it kept of the old version can't be read ({why}); run mozaic ext remove {0}, then add it again",
                    self.name
                )
            })
    }

    fn unchanged_since(&self, before: &Before, next: &str) -> Result<(), String> {
        let head = git::run(self.folder, &["rev-parse", "HEAD"])?;
        let status = [
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
        ];
        let edited =
            !git::run(self.folder, &status)?.is_empty() || (head != before.commit && head != next);
        let others = ["ls-files", "-z", "--others", "--exclude-standard"];
        let others = listed(self.folder, &others)?;
        if !edited && others.is_empty() {
            return Ok(());
        }
        let theirs = listed(self.folder, &["ls-tree", "-rz", "--name-only", next])?;
        let half_written = others.iter().any(|path| theirs.contains(path));
        if !edited && !half_written {
            return Err(unsaved(self.name));
        }
        let left = self.left_by_git()?;
        Err(self.cut_short(&before.commit, half_written.then_some(next), &left))
    }

    fn cut_short(&self, commit: &str, through: Option<&str>, left: &[PathBuf]) -> String {
        let Self { name, .. } = self;
        let folder = shell_word(self.folder);
        let command = left
            .iter()
            .map(|lock| format!("rm -f {}", shell_word(lock)))
            .chain(
                through
                    .into_iter()
                    .chain([commit])
                    .map(|commit| format!("git -C {folder} reset --hard {commit}")),
            )
            .collect::<Vec<_>>()
            .join(" && ");
        format!(
            "{name}'s last update was cut short, and its folder has changed since; to put the old version back, run {command}, then mozaic ext update {name}"
        )
    }
}

#[cfg(test)]
#[path = "updating_tests.rs"]
pub mod tests;
