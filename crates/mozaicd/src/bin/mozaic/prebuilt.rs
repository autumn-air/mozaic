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
const EXPECT: &str = "--expect";
const JSON: &str = "--json";
const DIGEST_DIGITS: usize = 64;
const NO_RELEASE: u8 = 3;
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
struct Told<'a> {
    result: &'a str,
    from: Option<&'a str>,
    to: &'a str,
    id: &'a str,
    link: Option<&'a str>,
}

struct Adding<'a> {
    paths: &'a Paths,
    fetcher: Fetcher,
    wait: Duration,
}

type Answer<'a> = Option<&'a mut dyn FnMut(&str) -> bool>;

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let usage = || crate::USAGE.to_owned();
    let mut expect = None;
    let mut json = false;
    let mut others = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == JSON {
            json = true;
        } else if arg == EXPECT {
            expect = Some(rest.next().ok_or_else(usage)?.as_str());
        } else if let Some(digest) = arg.strip_prefix("--expect=") {
            expect = Some(digest);
        } else if arg != PREBUILT {
            others.push(arg.clone());
        }
    }
    let Given {
        what,
        yes,
        build,
        rev,
    } = share::given(&others)?;
    if build {
        return Err(usage());
    }
    Ok(Wanted {
        from: what.to_owned(),
        rev: rev.map(str::to_owned),
        expect: expect.map(digest).transpose()?,
        yes,
        json,
    })
}

fn digest(given: &str) -> Result<String, String> {
    let hex = given.len() == DIGEST_DIGITS && given.bytes().all(|one| one.is_ascii_hexdigit());
    if hex {
        Ok(given.to_ascii_lowercase())
    } else {
        Err(format!(
            "{given:?} isn't a sha256, which has {DIGEST_DIGITS} hex digits"
        ))
    }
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
        Err(Stopped::Failed(why)) => Err(why),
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
        as_expected(wanted, &release)?;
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
        let reads_confirmed = confirmed_reads(&release.package, marked, answer, out)?;
        let record = Record {
            tools,
            reads_confirmed,
            ..record(&release, &asked, wanted, SystemTime::now())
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
            say(out, &told("added", &release)?)?;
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
        package::still_holds(&staging.files(), &release.files)?;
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

fn say(out: &mut dyn Write, text: &str) -> Result<(), String> {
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

fn as_expected(wanted: &Wanted, release: &Release) -> Result<(), String> {
    let now = &release.archive.sha256;
    match &wanted.expect {
        Some(expected) if expected != now => Err(format!(
            "{} changed after you looked at it: it's at {now} now, not {expected}; look at it again",
            mozaicd::short_name(&release.package)
        )),
        _ => Ok(()),
    }
}

fn from(release: &Release, asked: &Asked) -> String {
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
        return told("add", release);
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

fn told(result: &str, release: &Release) -> Result<String, String> {
    let told = Told {
        result,
        from: None,
        to: &release.version,
        id: &release.archive.sha256,
        link: None,
    };
    serde_json::to_string(&told)
        .map(|told| told + "\n")
        .map_err(|error| error.to_string())
}

fn confirmed_reads(
    name: &str,
    marked: Vec<String>,
    answer: Answer,
    out: &mut dyn Write,
) -> Result<Vec<String>, String> {
    if marked.is_empty() {
        return Ok(marked);
    }
    say(out, &format!("{}\n", reads::marked(name, &marked)))?;
    let allowed = answer.is_some_and(|ask| ask(reads::QUESTION));
    say(out, &format!("{}\n", reads::answered(name, allowed)))?;
    Ok(if allowed { marked } else { Vec::new() })
}

fn record(release: &Release, asked: &Asked, wanted: &Wanted, now: SystemTime) -> Record {
    Record {
        format: installed::FORMAT,
        package: release.package.clone(),
        version: release.version.clone(),
        repo: release.repo.clone(),
        commit: release.commit.clone(),
        source: match asked {
            Asked::Release { tag, .. } => Source::Github {
                tag: tag.clone(),
                pinned: wanted.rev.is_some(),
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
mod tests;
