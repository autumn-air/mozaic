use std::collections::BTreeMap;

use tempfile::TempDir;

use super::*;
use crate::pins::{self, Unconfirmed};
use crate::{downloads, staging};

const PACKAGE: &str = "kim:queue";
const BY_EXCHANGE: Exchange = exchange;
const BY_RENAMES: Exchange = |_, _| Err(io::Error::from_raw_os_error(libc::ENOTSUP));
const WAYS: [Exchange; 2] = [BY_EXCHANGE, BY_RENAMES];
const STEPS: [Step; 7] = [
    Step::OldRecordKept,
    Step::NewRecordWritten,
    Step::OldMovedOut,
    Step::OldMovedBack,
    Step::Exchanged,
    Step::EarlierRemoved,
    Step::OldBecameEarlier,
];

struct Downloads {
    _dir: TempDir,
    installed: PathBuf,
    staged: PathBuf,
    new: Record,
}

#[derive(Debug, PartialEq, Eq)]
struct Found {
    now: (String, String),
    earlier: (String, String),
}

fn found(now: &str, earlier: &str) -> Found {
    let twice = |version: &str| (version.to_owned(), version.to_owned());
    Found {
        now: twice(now),
        earlier: twice(earlier),
    }
}

fn holding(folder: &Path, version: &str, tools: &[&str]) -> Record {
    downloads::holding(folder, PACKAGE, version);
    let offered: String = tools
        .iter()
        .map(|tool| {
            format!("  /// {tool} at {version}.\n  {tool}: func() -> result<string, string>;\n")
        })
        .collect();
    let wit = format!("package {PACKAGE}@{version};\n\ninterface requests {{\n{offered}}}\n");
    std::fs::write(folder.join("wit/extension.wit"), wit).unwrap();
    let rows: String = tools
        .iter()
        .map(|tool| format!("[[tool]]\nfunction = \"{tool}\"\nreads = true\n"))
        .collect();
    std::fs::write(folder.join("mozaic.toml"), rows).unwrap();
    Record {
        version: version.to_owned(),
        files: downloads::files_in(folder),
        tools: pins::definitions(folder, &[]).unwrap(),
        ..downloads::record_of(PACKAGE)
    }
}

fn downloaded() -> Downloads {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().canonicalize().unwrap().join("installed");
    let staged = installed.join(".staging/cut");
    let at = Places::of(&installed, &staged, PACKAGE);
    for (folder, record, version) in [
        (&at.earlier, &at.earlier_record, "0.2.0"),
        (&at.live, &at.record, "0.3.0"),
    ] {
        let kept = holding(folder, version, &["look"]);
        std::fs::create_dir_all(record.parent().unwrap()).unwrap();
        std::fs::write(record, serde_json::to_vec(&kept).unwrap()).unwrap();
    }
    let mut new = holding(&at.files, "0.4.0", &["look", "peek"]);
    new.tools.remove("peek");
    std::fs::write(staged.join("lock"), "").unwrap();
    Downloads {
        _dir: dir,
        installed,
        staged,
        new,
    }
}

fn stopping_at(stop: Option<Step>) -> impl FnMut(Step) -> Result<(), String> {
    move |step| {
        if Some(step) == stop {
            Err("cut short".to_owned())
        } else {
            Ok(())
        }
    }
}

pub fn cut_short(installed: &Path, staged: &Path, new: &Record) {
    let mut stop = stopping_at(Some(Step::Exchanged));
    steps(BY_EXCHANGE, installed, staged, new, &mut stop).unwrap_err();
}

impl Downloads {
    fn at(&self) -> Places {
        Places::of(&self.installed, &self.staged, PACKAGE)
    }

    fn cut(&self, way: Exchange, stop: Step) -> bool {
        let mut stop = stopping_at(Some(stop));
        steps(way, &self.installed, &self.staged, &self.new, &mut stop).is_err()
    }

    fn found(&self) -> Found {
        let pair = |folder: &Path, record: &Path| {
            let whole: Record = serde_json::from_slice(&std::fs::read(record).unwrap()).unwrap();
            assert!(package::holds_only(folder, &whole.files).unwrap());
            let holds = crate::bump::package_in(folder).unwrap();
            (holds.version, whole.version)
        };
        let at = self.at();
        Found {
            now: pair(&at.live, &at.record),
            earlier: pair(&at.earlier, &at.earlier_record),
        }
    }

    fn offers_only_what_was_confirmed(&self) {
        let live = self.at().live;
        if !live.exists() {
            return;
        }
        let was = BTreeMap::from([("look", "look at 0.3.0."), ("peek", "")]);
        let now = BTreeMap::from([("look", "look at 0.4.0."), ("peek", "")]);
        let held = pins::unconfirmed(&live, &[]);
        for (tool, definition) in pins::definitions(&live, &[]).unwrap() {
            let offered = !held
                .as_ref()
                .is_some_and(|held: &Unconfirmed| held.holds(&tool));
            let confirmed = [&was, &now]
                .iter()
                .any(|known| !known[&*tool].is_empty() && definition.contains(known[&*tool]));
            assert!(!offered || confirmed, "{tool} is offered: {definition}");
        }
    }

    fn cleaned(&self) {
        drop(staging::alone(&self.installed, std::time::Duration::ZERO).unwrap());
        let left = std::fs::read_dir(self.installed.join(".staging")).unwrap();
        assert_eq!(left.count(), 0);
    }
}

fn ends_as(stop: Step) -> Found {
    match stop {
        Step::OldRecordKept | Step::NewRecordWritten | Step::OldMovedOut | Step::OldMovedBack => {
            found("0.3.0", "0.2.0")
        }
        Step::Exchanged | Step::EarlierRemoved | Step::OldBecameEarlier => found("0.4.0", "0.3.0"),
    }
}

#[test]
fn a_swap_puts_the_new_version_in_and_keeps_the_one_before_it() {
    for way in WAYS {
        let downloads = downloaded();
        swap_by(way, &downloads.installed, &downloads.staged, &downloads.new).unwrap();
        assert_eq!(downloads.found(), found("0.4.0", "0.3.0"));
        downloads.offers_only_what_was_confirmed();
        assert!(!unsettled(&downloads.staged));
        downloads.cleaned();
        assert_eq!(downloads.found(), found("0.4.0", "0.3.0"));
    }
}

#[test]
fn the_exchange_is_one_step_on_this_macs_own_disk() {
    let dir = tempfile::tempdir().unwrap();
    let [one, other] = ["one", "other"].map(|name| dir.path().join(name));
    for (folder, holds) in [(&one, "first"), (&other, "second")] {
        std::fs::create_dir(folder).unwrap();
        std::fs::write(folder.join("holds"), holds).unwrap();
    }
    exchange(&one, &other).unwrap();
    let holds = |folder: &Path| std::fs::read_to_string(folder.join("holds")).unwrap();
    assert_eq!((&*holds(&one), &*holds(&other)), ("second", "first"));
    assert!(exchange(&one, &dir.path().join("missing")).is_err());
    assert_eq!(holds(&one), "second");
}

#[test]
fn a_swap_cut_short_after_any_step_is_finished_or_undone_by_the_next_command() {
    for way in WAYS {
        for stop in STEPS {
            let downloads = downloaded();
            let was_cut = downloads.cut(way, stop);
            downloads.offers_only_what_was_confirmed();
            downloads.cleaned();
            downloads.offers_only_what_was_confirmed();
            let expected = if was_cut {
                ends_as(stop)
            } else {
                found("0.4.0", "0.3.0")
            };
            assert_eq!(downloads.found(), expected, "{stop:?}");
        }
    }
}

#[test]
fn putting_it_right_can_be_cut_short_too() {
    for way in WAYS {
        for stop in STEPS {
            for again in STEPS {
                let downloads = downloaded();
                if !downloads.cut(way, stop) {
                    continue;
                }
                let mut second = stopping_at(Some(again));
                drop(settle_by(
                    &downloads.installed,
                    &downloads.staged,
                    &mut second,
                ));
                downloads.offers_only_what_was_confirmed();
                downloads.cleaned();
                assert_eq!(downloads.found(), ends_as(stop), "{stop:?}, {again:?}");
            }
        }
    }
}

#[test]
fn a_swap_still_running_is_left_alone() {
    let downloads = downloaded();
    let lock = std::fs::File::open(downloads.staged.join("lock")).unwrap();
    lock.lock().unwrap();
    assert!(downloads.cut(BY_RENAMES, Step::NewRecordWritten));
    drop(staging::alone(&downloads.installed, std::time::Duration::ZERO).unwrap());
    assert!(unsettled(&downloads.staged));
    drop(lock);
    downloads.cleaned();
    assert_eq!(downloads.found(), found("0.3.0", "0.2.0"));
}

#[test]
fn an_exchange_that_fails_leaves_everything_as_it_was() {
    let downloads = downloaded();
    let files = downloads.at().files;
    std::fs::remove_dir_all(&files).unwrap();
    for way in WAYS {
        let why = swap_by(way, &downloads.installed, &downloads.staged, &downloads.new);
        assert!(why.unwrap_err().starts_with("moving "));
        assert_eq!(downloads.found(), found("0.3.0", "0.2.0"));
        assert!(!unsettled(&downloads.staged));
    }
}

#[test]
fn a_new_version_whose_old_one_cant_be_kept_yet_is_finished_later() {
    let downloads = downloaded();
    let previous = downloads.installed.join(PREVIOUS);
    let aside = downloads.installed.join("aside");
    std::fs::rename(&previous, &aside).unwrap();
    std::fs::write(&previous, "").unwrap();
    let why = swap(&downloads.installed, &downloads.staged, &downloads.new).unwrap_err();
    assert!(why.contains("was left half changed"), "{why}");
    assert!(unsettled(&downloads.staged));
    downloads.offers_only_what_was_confirmed();
    let next = staging::alone(&downloads.installed, std::time::Duration::ZERO);
    assert!(
        next.unwrap_err()
            .starts_with("an update was cut short, and what it left can't be put right: ")
    );
    assert!(unsettled(&downloads.staged));
    std::fs::remove_file(&previous).unwrap();
    std::fs::rename(&aside, &previous).unwrap();
    downloads.cleaned();
    assert_eq!(downloads.found(), found("0.4.0", "0.3.0"));
}

#[test]
fn a_file_put_in_the_new_version_doesnt_make_it_look_like_the_old_one() {
    let downloads = downloaded();
    assert!(downloads.cut(BY_EXCHANGE, Step::Exchanged));
    let stray = downloads.at().live.join("notes.txt");
    std::fs::write(&stray, "").unwrap();
    downloads.cleaned();
    std::fs::remove_file(stray).unwrap();
    assert_eq!(downloads.found(), found("0.4.0", "0.3.0"));
}

#[test]
fn a_download_taken_away_after_a_cut_leaves_nothing_behind() {
    for stop in [Step::NewRecordWritten, Step::OldBecameEarlier] {
        let downloads = downloaded();
        assert!(downloads.cut(BY_EXCHANGE, stop));
        std::fs::remove_dir_all(downloads.at().live).unwrap();
        downloads.cleaned();
        let left = |folder: &str| {
            std::fs::read_dir(downloads.installed.join(folder))
                .unwrap()
                .count()
        };
        assert_eq!((left(RECORDS), left(PREVIOUS)), (0, 0));
    }
}

#[test]
fn only_a_whole_version_with_its_own_record_can_be_gone_back_to() {
    let downloads = downloaded();
    let at = downloads.at();
    let version = || earlier(&downloads.installed, PACKAGE).map(|(_, record)| record.version);
    assert_eq!(version().as_deref(), Some("0.2.0"));
    assert!(earlier(&downloads.installed, "kim:other").is_none());
    let text = std::fs::read_to_string(&at.earlier_record).unwrap();
    for broken in [
        text.replace(PACKAGE, "kim:other"),
        text.replace("\"format\":1", "\"format\":2"),
        "{".to_owned(),
    ] {
        std::fs::write(&at.earlier_record, broken).unwrap();
        assert_eq!(version(), None);
    }
    std::fs::write(&at.earlier_record, text).unwrap();
    std::fs::remove_dir_all(&at.earlier).unwrap();
    assert_eq!(version(), None);
}

#[test]
fn a_download_between_two_renames_is_found_once_it_is_moved_back() {
    let downloads = downloaded();
    let data = downloads.installed.parent().unwrap();
    let paths = mozaicd::Paths::under(data, data);
    assert_eq!(paths.installed(), downloads.installed);
    assert!(downloads.cut(BY_RENAMES, Step::OldMovedOut));
    assert_eq!(installed::find(&paths, PACKAGE), Ok(None));
    let found_now = staging::found(&paths, PACKAGE).unwrap().unwrap();
    assert_eq!(found_now.folder(), downloads.at().live);
    assert_eq!(downloads.found(), found("0.3.0", "0.2.0"));
    assert_eq!(staging::found(&paths, "kim:other"), Ok(None));
}

#[test]
fn a_new_record_that_cant_be_read_gives_way_to_the_old_one() {
    let downloads = downloaded();
    assert!(downloads.cut(BY_EXCHANGE, Step::NewRecordWritten));
    std::fs::write(downloads.at().record, "").unwrap();
    downloads.offers_only_what_was_confirmed();
    downloads.cleaned();
    assert_eq!(downloads.found(), found("0.3.0", "0.2.0"));
}
