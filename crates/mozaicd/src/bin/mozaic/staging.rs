use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mozaicd::Paths;
use mozaicd::installed::{self, Found};

use crate::swap;

pub const WAIT: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(50);
const CHANGING: &str = ".lock";
const STAGING: &str = ".staging";
pub const RECORDS: &str = ".records";
pub const PREVIOUS: &str = ".previous";
const IN_USE: &str = "lock";
pub const FILES: &str = "files";
const COMPILED: &str = "compiled";
const BUSY: &str =
    "another mozaic ext command is changing your downloads; try again when it's done";
const CLEARING: &str =
    "another mozaic ext command is clearing what was left in the cache; try again when it's done";

#[derive(Debug)]
pub struct Alone {
    _lock: File,
}

#[derive(Debug)]
pub struct Staging {
    folder: PathBuf,
    _lock: File,
}

fn locked(root: &Path, wait: Duration, busy: &str) -> Result<File, String> {
    let path = root.join(CHANGING);
    let failed = |error: std::io::Error| format!("{}: {error}", path.display());
    std::fs::create_dir_all(root).map_err(failed)?;
    let lock = File::create(&path).map_err(failed)?;
    let until = Instant::now() + wait;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(LOOK_AGAIN);
            }
            Err(TryLockError::WouldBlock) => return Err(busy.to_owned()),
            Err(TryLockError::Error(error)) => return Err(failed(error)),
        }
    }
}

pub fn alone(installed: &Path, wait: Duration) -> Result<Alone, String> {
    let lock = locked(installed, wait, BUSY)?;
    clean(installed)?;
    Ok(Alone { _lock: lock })
}

pub fn alone_with(download: &Path, wait: Duration) -> Result<Alone, String> {
    let installed = download
        .parent()
        .ok_or_else(|| format!("{} isn't a download", download.display()))?;
    alone(installed, wait)
}

pub fn found(paths: &Paths, name: &str) -> Result<Option<Found>, String> {
    let found = installed::find(paths, name)?;
    let installed = paths.installed();
    if found.is_some() || inside(&installed.join(STAGING)).is_empty() {
        return Ok(found);
    }
    drop(alone(&installed, WAIT)?);
    installed::find(paths, name)
}

pub fn changed_meanwhile(name: &str) -> String {
    format!("{name} changed while you were looking at it; run it again")
}

fn clean(installed: &Path) -> Result<(), String> {
    for folder in inside(&installed.join(STAGING)) {
        if !in_use(&folder) {
            swap::settle(installed, &folder).map_err(|why| {
                format!("an update was cut short, and what it left can't be put right: {why}")
            })?;
            drop(std::fs::remove_dir_all(folder));
        }
    }
    for kept in [RECORDS, PREVIOUS] {
        for kept in inside(&installed.join(kept)) {
            if without_a_folder(installed, &kept) {
                drop(swap::removed(&kept));
            }
        }
    }
    Ok(())
}

fn clear_left_in(root: &Path) {
    for left in inside(root) {
        if !left.is_dir() {
            if left != root.join(CHANGING) {
                drop(std::fs::remove_file(left));
            }
        } else if !in_use(&left) {
            drop(std::fs::remove_dir_all(left));
        }
    }
}

fn inside(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect()
}

fn in_use(folder: &Path) -> bool {
    match File::open(folder.join(IN_USE)) {
        Ok(lock) => lock.try_lock().is_err(),
        Err(error) => error.kind() != ErrorKind::NotFound,
    }
}

fn without_a_folder(installed: &Path, kept: &Path) -> bool {
    kept.file_stem()
        .is_some_and(|name| matches!(installed.join(name).try_exists(), Ok(false)))
}

impl Staging {
    pub fn new(installed: &Path, wait: Duration) -> Result<Self, String> {
        let _alone = alone(installed, wait)?;
        Self::within(&installed.join(STAGING))
    }

    pub fn of_sources(root: &Path, wait: Duration) -> Result<Self, String> {
        let _lock = locked(root, wait, CLEARING)?;
        clear_left_in(root);
        Self::within(root)
    }

    fn within(root: &Path) -> Result<Self, String> {
        let failed = |error: std::io::Error| format!("{}: {error}", root.display());
        std::fs::create_dir_all(root).map_err(failed)?;
        let folder = tempfile::Builder::new()
            .prefix("")
            .tempdir_in(root)
            .map_err(failed)?
            .keep();
        let lock = File::create(folder.join(IN_USE)).map_err(failed)?;
        lock.lock().map_err(failed)?;
        Ok(Staging {
            folder,
            _lock: lock,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn files(&self) -> PathBuf {
        self.folder.join(FILES)
    }

    pub fn compiled(&self) -> PathBuf {
        self.folder.join(COMPILED)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if !swap::unsettled(&self.folder) {
            drop(std::fs::remove_dir_all(&self.folder));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads;

    const AT_ONCE: Duration = Duration::ZERO;

    fn staged(installed: &Path) -> Vec<PathBuf> {
        inside(&installed.join(STAGING))
    }

    #[test]
    fn two_commands_can_wait_at_their_questions_and_neither_loses_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let first = Staging::new(dir.path(), AT_ONCE).unwrap();
        std::fs::create_dir_all(first.files()).unwrap();
        let second = Staging::new(dir.path(), AT_ONCE).unwrap();
        std::fs::create_dir_all(second.files()).unwrap();
        drop(alone(dir.path(), AT_ONCE).unwrap());
        assert!(first.files().is_dir() && second.files().is_dir());
        assert_ne!(first.files(), second.files());
        drop(first);
        assert!(second.files().is_dir());
        drop(second);
        assert_eq!(staged(dir.path()), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_source_gets_a_folder_of_its_own_and_what_ended_runs_left_is_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let running = Staging::of_sources(dir.path(), AT_ONCE).unwrap();
        for left in ["ended/files", "pr-watch/.git", ".cargo"] {
            std::fs::create_dir_all(dir.path().join(left)).unwrap();
        }
        std::fs::write(dir.path().join("ended").join(IN_USE), "").unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        let second = Staging::of_sources(dir.path(), AT_ONCE).unwrap();
        let mut kept = inside(dir.path());
        kept.sort();
        let mut wanted = [
            dir.path().join(CHANGING),
            running.folder.clone(),
            second.folder.clone(),
        ];
        wanted.sort();
        assert_eq!(kept, wanted);
        drop((running, second));
        assert_eq!(inside(dir.path()), [dir.path().join(CHANGING)]);
        let held = locked(dir.path(), AT_ONCE, CLEARING).unwrap();
        assert_eq!(
            Staging::of_sources(dir.path(), AT_ONCE).unwrap_err(),
            CLEARING
        );
        drop(held);
    }

    #[test]
    fn only_one_command_at_a_time_changes_the_downloads() {
        let dir = tempfile::tempdir().unwrap();
        let first = alone(dir.path(), AT_ONCE).unwrap();
        assert_eq!(alone(dir.path(), AT_ONCE).unwrap_err(), BUSY);
        assert_eq!(Staging::new(dir.path(), AT_ONCE).unwrap_err(), BUSY);
        assert_eq!(staged(dir.path()), Vec::<PathBuf>::new());
        drop(first);
        alone(dir.path(), AT_ONCE).unwrap();
    }

    #[test]
    fn a_command_waits_for_the_one_before_it() {
        let dir = tempfile::tempdir().unwrap();
        let first = alone(dir.path(), AT_ONCE).unwrap();
        std::thread::scope(|scope| {
            let second = scope.spawn(|| alone(dir.path(), WAIT).map(drop));
            drop(first);
            second.join().unwrap().unwrap();
        });
    }

    #[test]
    fn what_a_command_that_ended_left_behind_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let running = Staging::new(dir.path(), AT_ONCE).unwrap();
        for (name, lock) in [("ended", true), ("barely-made", false)] {
            let left = dir.path().join(STAGING).join(name);
            std::fs::create_dir_all(left.join(FILES)).unwrap();
            if lock {
                std::fs::write(left.join(IN_USE), "").unwrap();
            }
        }
        drop(alone(dir.path(), AT_ONCE).unwrap());
        assert_eq!(staged(dir.path()), std::slice::from_ref(&running.folder));
    }

    #[test]
    fn a_record_whose_folder_never_came_is_removed_and_the_others_stay() {
        let dir = tempfile::tempdir().unwrap();
        let kept = downloads::installed(dir.path(), "kim:queue", "0.3.0");
        downloads::recorded(&downloads::folder_of(dir.path(), "kim:gone"), "kim:gone");
        let installed = dir.path().join("installed");
        drop(alone(&installed, AT_ONCE).unwrap());
        let records = inside(&installed.join(RECORDS));
        assert_eq!(records, [installed.join(RECORDS).join("kim-queue.json")]);
        mozaicd::installed::record(&kept).unwrap();
    }
}
