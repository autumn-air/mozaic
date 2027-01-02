use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mozaicd::Paths;
use mozaicd::installed::{self, Archive, Download, Record, Source};
use serde::Serialize;

use crate::ext::shell_word;
use crate::fetch::{Fetcher, Stopped};
use crate::package::{self, Asked, Release, printable};
use crate::share::{self, Confirmed, Given};
use crate::staging::{self, Staging};
use crate::{pins, prompt, reads, review, source, storage};

pub const PREBUILT: &str = "--prebuilt";
pub const EXPECT: &str = "--expect";
pub const JSON: &str = "--json";
const DIGEST_DIGITS: usize = 64;
pub const NO_RELEASE: u8 = 3;
const DAY_SECONDS: u64 = 24 * 60 * 60;

#[derive(Debug, PartialEq, Eq)]
struct Wanted {
    from: String,
    rev: Option<String>,
    expect: Option<String>,
    yes: bool,
    json: bool,
}

#[derive(Serialize)]
pub struct Told<'a> {
    pub result: &'a str,
    pub from: Option<&'a str>,
    pub to: &'a str,
    pub id: &'a str,
    pub link: Option<&'a str>,
}

impl Told<'_> {
    pub fn line(&self) -> Result<String, String> {
        serde_json::to_string(self)
            .map(|told| told + "\n")
            .map_err(|error| error.to_string())
    }
}

#[derive(Default)]
pub struct Flags<'a> {
    pub given: BTreeSet<&'a str>,
    pub valued: BTreeMap<&'a str, &'a str>,
    pub others: Vec<String>,
}

impl<'a> Flags<'a> {
    pub fn of(
        args: &'a [String],
        switches: &[&'a str],
        valued: &[&'a str],
    ) -> Result<Self, String> {
        let mut flags = Self::default();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            let (name, value) = arg
                .split_once('=')
                .map_or((arg.as_str(), None), |(name, value)| (name, Some(value)));
            if let Some(flag) = switches.iter().find(|flag| *flag == arg) {
                flags.given.insert(flag);
            } else if let Some(flag) = valued.iter().find(|flag| **flag == name) {
                let value = value.or_else(|| rest.next().map(String::as_str));
                flags
                    .valued
                    .insert(flag, value.ok_or_else(|| crate::USAGE.to_owned())?);
            } else {
                flags.others.push(arg.clone());
            }
        }
        Ok(flags)
    }

    pub fn expected(&self) -> Option<String> {
        self.valued.get(EXPECT).map(|id| (*id).to_owned())
    }
}

struct Adding<'a> {
    paths: &'a Paths,
    fetcher: Fetcher,
    wait: Duration,
}

pub type Answer<'a> = Option<&'a mut dyn FnMut(&str) -> bool>;

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let flags = Flags::of(args, &[PREBUILT, JSON], &[EXPECT])?;
    let Given {
        what,
        yes,
        build,
        rev,
    } = share::given(&flags.others)?;
    if build {
        return Err(crate::USAGE.to_owned());
    }
    Ok(Wanted {
        from: what.to_owned(),
        rev: rev.map(str::to_owned),
        expect: flags.expected().as_deref().map(digest).transpose()?,
        yes,
        json: flags.given.contains(JSON),
    })
}

pub fn digest(given: &str) -> Result<String, String> {
    hex_of(given, &[DIGEST_DIGITS])
        .ok_or_else(|| format!("{given:?} isn't a sha256, which has {DIGEST_DIGITS} hex digits"))
}

pub fn hex_of(given: &str, digits: &[usize]) -> Option<String> {
    let hex = digits.contains(&given.len()) && given.bytes().all(|one| one.is_ascii_hexdigit());
    hex.then(|| given.to_ascii_lowercase())
}

pub fn add(args: &[String]) -> Result<ExitCode, String> {
    let wanted = wanted(args)?;
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let adding = Adding {
        paths: &paths,
        fetcher: Fetcher::default(),
        wait: staging::WAIT,
    };
    let mut ask = |question: &str| prompt::confirmed(question, false);
    let asks = !wanted.yes && !wanted.json && prompt::answerable();
    let answer: Answer = if asks { Some(&mut ask) } else { None };
    match adding.add(&wanted, answer, &mut std::io::stdout()) {
        Ok(code) => Ok(code),
        Err(Stopped::Failed(why) | Stopped::Unreached(why)) => Err(why),
        Err(Stopped::NoRelease) => {
            eprintln!(
                "mozaic ext: {} has no prebuilt release Mozaic can install; without {PREBUILT}, mozaic ext add builds it from source",
                printable(&wanted.from)
            );
            Ok(ExitCode::from(NO_RELEASE))
        }
    }
}

impl Adding<'_> {
    fn add(
        &self,
        wanted: &Wanted,
        mut answer: Answer,
        out: &mut dyn Write,
    ) -> Result<ExitCode, Stopped> {
        let Adding {
            paths,
            fetcher,
            wait,
        } = self;
        let (asked, files) = fetcher.release(&wanted.from, wanted.rev.as_deref())?;
        let staging = Staging::new(&paths.installed(), *wait)?;
        let staged = staging.files();
        let release = package::verify(paths, &asked, &files, &staged, &staging.compiled())?;
        drop(files);
        unclaimed(paths, &asked, &release.package)?;
        release_as_expected(wanted.expect.as_deref(), &release)?;
        let marked = reads::flagged(&staged)?;
        let reviewed = review::shown(&share::reviewed(paths, &staged)?, None);
        let defined = share::defined(paths, &staged);
        say(out, &printable(&from(&release, &asked)))?;
        say(out, &reviewed)?;
        let short = mozaicd::short_name(&release.package);
        let agreed = wanted.yes
            || answer
                .as_mut()
                .is_some_and(|ask| ask(&format!("Add {short}?")));
        if !agreed {
            if answer.is_none() {
                say(out, &waiting(wanted, &asked, &release)?)?;
            }
            return Ok(ExitCode::from(1));
        }
        let Confirmed { tools, notes } = Confirmed::of(
            defined,
            &pins::Definitions::new(),
            &release.package,
            answer.is_some(),
        );
        for note in notes {
            say(out, &format!("{note}\n"))?;
        }
        let otherwise = reads::answered(&release.package, false);
        let reads_confirmed = if !marked.is_empty()
            && reads_allowed(&release.package, &marked, &otherwise, answer, out)?
        {
            marked
        } else {
            Vec::new()
        };
        let record = Record {
            tools,
            reads_confirmed,
            ..record(&release, &asked, wanted.rev.is_some(), SystemTime::now())
        };
        self.place(&staging, &asked, &release, &record)?;
        say(
            out,
            &format!(
                "added {} {}; Mozaic loads it within a few seconds\n",
                release.package, release.version
            ),
        )?;
        if wanted.json {
            say(out, &told("added", &release).line()?)?;
        }
        Ok(ExitCode::SUCCESS)
    }

    fn place(
        &self,
        staging: &Staging,
        asked: &Asked,
        release: &Release,
        record: &Record,
    ) -> Result<(), String> {
        let _alone = staging::alone(&self.paths.installed(), self.wait)?;
        unclaimed(self.paths, asked, &release.package)?;
        package::still_holds(&staging.files(), &record.files)?;
        let folder = installed::folder(self.paths, &release.package);
        installed::keep(&folder, record)?;
        std::fs::rename(staging.files(), &folder).map_err(|error| {
            format!(
                "moving {} into {}: {error}",
                release.package,
                folder.display()
            )
        })
    }
}

pub fn say(out: &mut dyn Write, text: &str) -> Result<(), String> {
    out.write_all(text.as_bytes())
        .map_err(|error| format!("printing: {error}"))
}

fn unclaimed(paths: &Paths, asked: &Asked, package: &str) -> Result<(), String> {
    if let Some(folder) = installed::holding(&paths.your_extensions(), package) {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        return Err(format!(
            "{name} is yours already, in {}; to use the download instead, run mozaic ext remove {name} first. Its data and settings stay.",
            folder.display()
        ));
    }
    share::refuse_downloaded(paths, package)?;
    let folder = installed::folder(paths, package);
    if std::fs::symlink_metadata(&folder).is_ok() {
        return Err(asked.refused(&taken(&folder)));
    }
    Ok(())
}

fn taken(folder: &Path) -> String {
    let own = folder.file_name().unwrap_or_default().to_string_lossy();
    let by = Download::at(folder).map_or_else(|| own.to_string(), |download| download.name);
    format!("its folder, {own}, is taken by {by}")
}

pub fn release_as_expected(expect: Option<&str>, release: &Release) -> Result<(), String> {
    let name = mozaicd::short_name(&release.package);
    as_expected(expect, name, &release.archive.sha256)
}

pub fn as_expected(expect: Option<&str>, name: &str, now: &str) -> Result<(), String> {
    match expect {
        Some(expected) if expected != now => Err(format!(
            "{name} changed after you looked at it: it's at {now} now, not {expected}; look at it again"
        )),
        _ => Ok(()),
    }
}

pub fn from(release: &Release, asked: &Asked) -> String {
    let (place, of) = match asked {
        Asked::Release { repo, tag } => (format!("release {tag} of {repo}"), String::new()),
        Asked::Folder(folder) => (
            format!("the release files in {}", folder.display()),
            format!(" of {}", release.repo),
        ),
    };
    format!(
        "{} {}, from {place}\n  Its author built these files. They say they used commit {}{of}.\n  Mozaic hasn't checked the files against that source.\n  {}, {}, sha256 {}\n",
        release.package,
        release.version,
        source::short(&release.commit),
        storage::plural(release.files.len() as u64, "file"),
        storage::size(release.archive.size),
        release.archive.sha256,
    )
}

fn waiting(wanted: &Wanted, asked: &Asked, release: &Release) -> Result<String, String> {
    if wanted.json {
        return told("add", release).line();
    }
    let address = match asked {
        Asked::Release { repo, .. } => repo.clone(),
        Asked::Folder(folder) => shell_word(folder),
    };
    let rev = share::rev_flag(wanted.rev.as_deref());
    Ok(format!(
        "Run mozaic ext add {address} {PREBUILT}{rev} {EXPECT} {} --yes to add it.\n",
        release.archive.sha256
    ))
}

fn told<'a>(result: &'a str, release: &'a Release) -> Told<'a> {
    Told {
        result,
        from: None,
        to: &release.version,
        id: &release.archive.sha256,
        link: None,
    }
}

pub fn reads_allowed(
    name: &str,
    marked: &[String],
    otherwise: &str,
    answer: Answer,
    out: &mut dyn Write,
) -> Result<bool, String> {
    say(out, &format!("{}\n", reads::marked(name, marked)))?;
    let allowed = answer.is_some_and(|ask| ask(reads::QUESTION));
    let said = if allowed {
        reads::answered(name, true)
    } else {
        otherwise.to_owned()
    };
    say(out, &format!("{said}\n"))?;
    Ok(allowed)
}

pub fn record(release: &Release, asked: &Asked, pinned: bool, now: SystemTime) -> Record {
    Record {
        format: installed::FORMAT,
        package: release.package.clone(),
        version: release.version.clone(),
        repo: release.repo.clone(),
        commit: release.commit.clone(),
        source: match asked {
            Asked::Release { tag, .. } => Source::Github {
                tag: tag.clone(),
                pinned,
            },
            Asked::Folder(path) => Source::Folder { path: path.clone() },
        },
        archive: Archive {
            size: release.archive.size,
            sha256: release.archive.sha256.clone(),
        },
        files: release.files.iter().map(Into::into).collect(),
        installed_at: written(now),
        tools: pins::Definitions::new(),
        reads_confirmed: Vec::new(),
    }
}

fn written(at: SystemTime) -> String {
    let seconds = at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (year, month, day) = date(seconds / DAY_SECONDS);
    let time = seconds % DAY_SECONDS;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

fn date(mut days: u64) -> (u64, usize, u64) {
    let leap =
        |year: u64| year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 1;
    for length in [
        31,
        28 + u64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    (year, month, days + 1)
}

#[cfg(test)]
#[path = "prebuilt_tests.rs"]
pub mod tests;
