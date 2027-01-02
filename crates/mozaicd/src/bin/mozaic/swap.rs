use std::ffi::CString;
use std::io::{self, ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use mozaicd::installed::{self, Record};

use crate::package;
use crate::staging::{FILES, PREVIOUS, RECORDS};

const OLD: &str = "old.json";
const WAS: &str = "was";

type Exchange = fn(&Path, &Path) -> io::Result<()>;
type After<'a> = &'a mut dyn FnMut(Step) -> Result<(), String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    OldRecordKept,
    NewRecordWritten,
    OldMovedOut,
    OldMovedBack,
    Exchanged,
    EarlierRemoved,
    OldBecameEarlier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Updated,
    AsBefore,
}

struct Places {
    live: PathBuf,
    record: PathBuf,
    files: PathBuf,
    was: PathBuf,
    old: PathBuf,
    earlier: PathBuf,
    earlier_record: PathBuf,
}

impl Places {
    fn of(installed: &Path, staged: &Path, package: &str) -> Self {
        let name = package.replace(':', "-");
        let json = format!("{name}.json");
        Places {
            live: installed.join(&name),
            record: installed.join(RECORDS).join(&json),
            files: staged.join(FILES),
            was: staged.join(WAS),
            old: staged.join(OLD),
            earlier: installed.join(PREVIOUS).join(&name),
            earlier_record: installed.join(PREVIOUS).join(&json),
        }
    }

    fn still_holds_the_new_files(&self) -> bool {
        match installed::record(&self.live) {
            Ok(record) => package::holds_only(&self.files, &record.files).unwrap_or(false),
            Err(_) => there(&self.files),
        }
    }
}

pub fn swap(installed: &Path, staged: &Path, record: &Record) -> Result<(), String> {
    swap_by(exchange, installed, staged, record)
}

fn swap_by(
    exchange: Exchange,
    installed: &Path,
    staged: &Path,
    record: &Record,
) -> Result<(), String> {
    let Err(why) = steps(exchange, installed, staged, record, &mut |_| Ok(())) else {
        return Ok(());
    };
    match settle(installed, staged) {
        Ok(Ended::Updated) => Ok(()),
        Ok(Ended::AsBefore) => Err(why),
        Err(also) => Err(format!(
            "{} was left half changed: {also}; the next mozaic ext command that changes a download tries again",
            record.package
        )),
    }
}

fn steps(
    exchange: Exchange,
    installed: &Path,
    staged: &Path,
    record: &Record,
    after: After,
) -> Result<(), String> {
    let at = Places::of(installed, staged, &record.package);
    write_whole(&at.old, &read(&at.record)?)?;
    after(Step::OldRecordKept)?;
    installed::keep(&at.live, record)?;
    after(Step::NewRecordWritten)?;
    if exchange(&at.files, &at.live).is_err() {
        moved(&at.live, &at.was)?;
        after(Step::OldMovedOut)?;
        moved(&at.files, &at.live)?;
    }
    after(Step::Exchanged)?;
    keep_earlier(&at, after)
}

pub fn unsettled(staged: &Path) -> bool {
    there(&staged.join(OLD))
}

pub fn settle(installed: &Path, staged: &Path) -> Result<Ended, String> {
    settle_by(installed, staged, &mut |_| Ok(()))
}

fn settle_by(installed: &Path, staged: &Path, after: After) -> Result<Ended, String> {
    if !unsettled(staged) {
        return Ok(Ended::AsBefore);
    }
    let old = staged.join(OLD);
    let kept = read(&old)?;
    let record: Record =
        serde_json::from_slice(&kept).map_err(|error| format!("{}: {error}", old.display()))?;
    let at = Places::of(installed, staged, &record.package);
    let moved_back = there(&at.was) && !there(&at.live);
    if moved_back {
        moved(&at.was, &at.live)?;
        after(Step::OldMovedBack)?;
    }
    let never_changed = read(&at.record).is_ok_and(|now| now == kept);
    if never_changed || !there(&at.live) {
        removed(&old)?;
        return Ok(Ended::AsBefore);
    }
    if moved_back || (!there(&at.was) && at.still_holds_the_new_files()) {
        moved(&old, &at.record)?;
        return Ok(Ended::AsBefore);
    }
    keep_earlier(&at, after)?;
    Ok(Ended::Updated)
}

fn keep_earlier(at: &Places, after: After) -> Result<(), String> {
    let old = [&at.was, &at.files].into_iter().find(|place| there(place));
    if let Some(old) = old {
        removed(&at.earlier_record)?;
        removed(&at.earlier)?;
        after(Step::EarlierRemoved)?;
        moved(old, &at.earlier)?;
        after(Step::OldBecameEarlier)?;
    }
    moved(&at.old, &at.earlier_record)
}

pub fn earlier(installed: &Path, package: &str) -> Option<(PathBuf, Record)> {
    let at = Places::of(installed, installed, package);
    let record: Record = serde_json::from_slice(&read(&at.earlier_record).ok()?).ok()?;
    let usable = record.format == installed::FORMAT && record.package == package;
    (usable && at.earlier.is_dir()).then_some((at.earlier, record))
}

fn exchange(one: &Path, other: &Path) -> io::Result<()> {
    let one = CString::new(one.as_os_str().as_bytes())?;
    let other = CString::new(other.as_os_str().as_bytes())?;
    let done = unsafe { libc::renamex_np(one.as_ptr(), other.as_ptr(), libc::RENAME_SWAP) };
    if done == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn failed(path: &Path) -> impl Fn(io::Error) -> String + '_ {
    move |error| format!("{}: {error}", path.display())
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(failed(path))
}

fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let written = || {
        let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(path))?;
        file.write_all(bytes)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    };
    written().map_err(failed(path))
}

fn moved(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(failed(folder))?;
    }
    std::fs::rename(from, to)
        .map_err(|error| format!("moving {} to {}: {error}", from.display(), to.display()))
}

pub fn removed(path: &Path) -> Result<(), String> {
    let gone = match std::fs::symlink_metadata(path) {
        Ok(about) if about.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(error) => Err(error),
    };
    gone.or_else(|error| match error.kind() {
        ErrorKind::NotFound => Ok(()),
        _ => Err(failed(path)(error)),
    })
}

#[cfg(test)]
#[path = "swap_tests.rs"]
pub mod tests;
