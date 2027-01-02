use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use mozaicd::Paths;
use mozaicd::installed::{self, Download, Found, Record, Source};

use crate::ext::shell_word;
use crate::fetch::{Fetcher, Stopped};
use crate::package::{self, Asked, Files, Release, printable};
use crate::prebuilt::{self, Answer, EXPECT, Flags, JSON, NO_RELEASE, Told, say};
use crate::share::{self, Confirmed, Given};
use crate::staging::{self, Staging};
use crate::{pins, prompt, reads, review, swap};

const FROM: &str = "--from";
const BACK: &str = "--back";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Wanted {
    name: String,
    rev: Option<String>,
    from: Option<PathBuf>,
    expect: Option<String>,
    yes: bool,
    json: bool,
    back: bool,
}

struct Updating<'a> {
    paths: &'a Paths,
    fetcher: Fetcher,
    wait: Duration,
}

struct Change<'a> {
    before: &'a Record,
    asked: &'a Asked,
    release: &'a Release,
    edited: bool,
}

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let flags = Flags::of(args, &[JSON, BACK], &[EXPECT, FROM])?;
    let Given {
        what,
        yes,
        build,
        rev,
    } = share::given(&flags.others)?;
    let back = flags.given.contains(BACK);
    let json = flags.given.contains(JSON);
    if back && (json || build || rev.is_some() || !flags.valued.is_empty()) {
        return Err(crate::USAGE.to_owned());
    }
    Ok(Wanted {
        name: what.to_owned(),
        rev: rev.map(str::to_owned),
        from: flags.valued.get(FROM).map(PathBuf::from),
        expect: flags.expected(),
        yes,
        json,
        back,
    })
}

pub fn of_a_download(paths: &Paths, args: &[String]) -> Result<Option<ExitCode>, String> {
    let mut wanted = wanted(args)?;
    let download = match staging::found(paths, &wanted.name)? {
        Some(Found::Download(download)) => download,
        Some(Found::Yours(folder)) => {
            return forked(paths, &wanted.name, &folder)?.map_or(Ok(None), Err);
        }
        None => return Ok(None),
    };
    wanted.expect = wanted.expect.as_deref().map(prebuilt::digest).transpose()?;
    let updating = Updating {
        paths,
        fetcher: Fetcher::default(),
        wait: staging::WAIT,
    };
    let mut ask = |question: &str| prompt::confirmed(question, false);
    let asks = !wanted.yes && !wanted.json && prompt::answerable();
    let answer: Answer = if asks { Some(&mut ask) } else { None };
    let out = &mut std::io::stdout();
    if wanted.back {
        updating.back(&download, wanted.yes, answer, out)
    } else {
        updating.update(&download, &wanted, answer, out)
    }
    .map(Some)
}

fn forked(paths: &Paths, name: &str, folder: &Path) -> Result<Option<String>, String> {
    if folder.is_symlink() || mozaicd::added(folder) {
        return Ok(None);
    }
    let Some(package) = crate::bump::package_in(folder).map(|own| own.name) else {
        return Ok(None);
    };
    let under = installed::downloads(paths)?
        .iter()
        .any(|download| download.name == package);
    Ok(under.then(|| {
        format!(
            "{name} is your fork of {package}; mozaic ext update {package} updates the download under it"
        )
    }))
}

pub fn kept(download: &Download, done: &str) -> Result<Record, String> {
    let name = &download.name;
    installed::record(&download.folder)
        .and_then(|record| {
            if record.package == *name {
                Ok(record)
            } else {
                Err(format!("it is about {}", record.package))
            }
        })
        .map_err(|why| {
            format!(
                "what Mozaic kept about {name} can't be read, so it can't be {done} ({why}); remove it and add it again. Its data stays."
            )
        })
}

impl Updating<'_> {
    fn update(
        &self,
        download: &Download,
        wanted: &Wanted,
        mut answer: Answer,
        out: &mut dyn Write,
    ) -> Result<ExitCode, String> {
        let paths = self.paths;
        let name = &download.name;
        let staging = Staging::new(&paths.installed(), self.wait)?;
        let before = kept(download, "updated")?;
        let (asked, files) = match self.fetched(&before, wanted, out) {
            Ok(fetched) => fetched,
            Err(Stopped::Failed(why)) => return Err(why),
            Err(Stopped::NoRelease) => {
                eprintln!("mozaic ext: {}", no_release(&before, wanted));
                return Ok(ExitCode::from(NO_RELEASE));
            }
        };
        let release =
            package::described(&files.description).map_err(|reason| asked.refused(&reason))?;
        of_the_same(&before, &asked, &release)?;
        let edited = !package::holds_only(&download.folder, &before.files).unwrap_or(false);
        let same = release.archive.sha256 == before.archive.sha256;
        if same && !edited {
            let said = format!("{name} is up to date at {}", before.version);
            return nothing_newer(&before, &said, wanted, out);
        }
        prebuilt::release_as_expected(wanted.expect.as_deref(), &release)?;
        let older = share::newer(&before.version, &release.version);
        if older && wanted.rev.is_none() && wanted.from.is_none() {
            let said = too_old(&before, &asked, &release.version);
            return nothing_newer(&before, &said, wanted, out);
        }
        let staged = staging.files();
        let release = package::verify(paths, &asked, &files, &staged, &staging.compiled())?;
        drop(files);
        let change = Change {
            before: &before,
            asked: &asked,
            release: &release,
            edited,
        };
        let now = share::defined(paths, &staged)?;
        say(out, &printable(&change.said()))?;
        say(out, &self.reviewed(download, &staged)?)?;
        let tools = pins::shown(&pins::changes(&before.tools, &now));
        say(out, &printable(&tools))?;
        let agreed = wanted.yes
            || answer
                .as_mut()
                .is_some_and(|ask| ask(&format!("Update {name}?")));
        if !agreed {
            if answer.is_none() {
                say(out, &change.waiting(wanted)?)?;
            }
            return Ok(ExitCode::from(1));
        }
        let Confirmed { tools, notes } =
            Confirmed::of(Ok(now), &before.tools, name, answer.is_some());
        for note in notes {
            say(out, &format!("{note}\n"))?;
        }
        let pinned = match before.source {
            Source::Github { pinned, .. } => pinned || wanted.rev.is_some(),
            Source::Folder { .. } => false,
        };
        let mut record = Record {
            tools,
            ..prebuilt::record(&release, &asked, pinned, SystemTime::now())
        };
        record.reads_confirmed = reads_after(
            &before,
            &record,
            &reads::flagged(&download.folder).unwrap_or_default(),
            reads::flagged(&staged)?,
            answer,
            out,
        )?;
        self.place(&staging, download, &before, &record)?;
        say(
            out,
            &format!(
                "updated {name} to {}; {}\n",
                release.version,
                self.what_runs(name)
            ),
        )?;
        if wanted.json {
            say(out, &change.line("updated")?)?;
        }
        Ok(ExitCode::SUCCESS)
    }

    fn fetched(
        &self,
        before: &Record,
        wanted: &Wanted,
        out: &mut dyn Write,
    ) -> Result<(Asked, Files), Stopped> {
        let name = &before.package;
        let rev = wanted.rev.as_deref();
        match (&before.source, &wanted.from) {
            (Source::Folder { path }, from) => {
                self.fetcher.in_folder(from.as_ref().unwrap_or(path), rev)
            }
            (Source::Github { .. }, Some(_)) => Err(Stopped::Failed(format!(
                "{name} came from GitHub; remove it first to try one from a folder. Its data stays."
            ))),
            (Source::Github { tag, pinned }, None) => {
                let pin = pinned.then_some(tag.as_str());
                if let (Some(pin), None) = (pin, rev) {
                    say(
                        out,
                        &format!("{name} is pinned at {pin}; pass --rev to move it\n"),
                    )?;
                }
                let repo = package::address(&before.repo).ok_or_else(|| {
                    format!("{name} came from {}, which isn't on GitHub", before.repo)
                })?;
                self.fetcher.on_github(repo, rev.or(pin))
            }
        }
    }

    fn reviewed(&self, download: &Download, staged: &Path) -> Result<String, String> {
        let now = share::reviewed(self.paths, staged)?;
        Ok(match share::reviewed(self.paths, &download.folder) {
            Ok(before) => review::shown(&now, Some(&before)),
            Err(_) => format!(
                "The version you have can't be read, so nothing is marked new.\n{}",
                review::shown(&now, None)
            ),
        })
    }

    fn back(
        &self,
        download: &Download,
        yes: bool,
        mut answer: Answer,
        out: &mut dyn Write,
    ) -> Result<ExitCode, String> {
        let installed = self.paths.installed();
        let name = &download.name;
        let staging = Staging::new(&installed, self.wait)?;
        let now = kept(download, "updated")?;
        let (folder, earlier) = swap::earlier(&installed, name)
            .ok_or_else(|| format!("there's no earlier {name} to go back to"))?;
        let staged = staging.files();
        copied(&folder, &earlier, &staged).ok_or_else(|| {
            format!(
                "the {name} {} that Mozaic kept isn't as it was installed, so it can't be gone back to",
                earlier.version
            )
        })?;
        mozaicd::check_folder(self.paths, &staged, &staging.compiled()).map_err(|reason| {
            format!(
                "{name} {} can't run in this Mozaic: {reason}",
                earlier.version
            )
        })?;
        if share::newer(&now.version, &earlier.version) {
            let unread = share::facts_unread(&now.version, &earlier.version);
            say(out, &format!("{unread}\n"))?;
        }
        let question = format!("Go back from {} to {}?", now.version, earlier.version);
        let agreed = yes || answer.as_mut().is_some_and(|ask| ask(&question));
        if !agreed {
            if answer.is_none() {
                say(
                    out,
                    &format!(
                        "Run mozaic ext update {name} {BACK} --yes to go back from {} to {}.\n",
                        now.version, earlier.version
                    ),
                )?;
            }
            return Ok(ExitCode::from(1));
        }
        let (reads_confirmed, turned_off) = reads_back(
            &now,
            reads::flagged(&download.folder)
                .as_deref()
                .unwrap_or(&earlier.reads_confirmed),
            earlier.reads_confirmed.clone(),
        );
        if !turned_off.is_empty() {
            say(out, &format!("{}\n", reads::asked_first(name, &turned_off)))?;
        }
        let record = Record {
            reads_confirmed,
            ..earlier
        };
        self.place(&staging, download, &now, &record)?;
        say(
            out,
            &format!(
                "{name} is back at {}; {}\n",
                record.version,
                self.what_runs(name)
            ),
        )?;
        Ok(ExitCode::SUCCESS)
    }

    fn place(
        &self,
        staging: &Staging,
        download: &Download,
        before: &Record,
        after: &Record,
    ) -> Result<(), String> {
        let installed = self.paths.installed();
        let _alone = staging::alone(&installed, self.wait)?;
        if installed::record(&download.folder).as_ref() != Ok(before) {
            return Err(staging::changed_meanwhile(&download.name));
        }
        package::still_holds(&staging.files(), &after.files)?;
        swap::swap(&installed, staging.folder(), after)
    }

    fn what_runs(&self, name: &str) -> String {
        installed::holding(&self.paths.your_extensions(), name).map_or_else(
            || "Mozaic loads it within a few seconds".to_owned(),
            |fork| format!("your fork in {} keeps running", fork.display()),
        )
    }
}

fn no_release(before: &Record, wanted: &Wanted) -> String {
    let (at, other) = match (&before.source, &wanted.from) {
        (Source::Folder { .. }, Some(from)) => (from.display().to_string(), ""),
        (Source::Folder { path }, None) => (
            path.display().to_string(),
            "; --from <folder> names another",
        ),
        (Source::Github { .. }, _) => (before.repo.clone(), ""),
    };
    let named = wanted
        .rev
        .as_ref()
        .map_or_else(String::new, |rev| format!(" named {rev}"));
    printable(&format!(
        "{at} has no prebuilt release{named} Mozaic can install, so {} stays at {}{other}",
        before.package, before.version
    ))
}

fn of_the_same(before: &Record, asked: &Asked, release: &Release) -> Result<(), String> {
    let name = &before.package;
    if !release.repo.eq_ignore_ascii_case(&before.repo) {
        return Err(asked.refused(&format!(
            "its release names {}; add it from there, after mozaic ext remove {name}. Its data stays.",
            release.repo
        )));
    }
    if release.package != *name {
        return Err(asked.refused(&format!("it holds {}, not {name}", release.package)));
    }
    Ok(())
}

fn nothing_newer(
    before: &Record,
    said: &str,
    wanted: &Wanted,
    out: &mut dyn Write,
) -> Result<ExitCode, String> {
    say(out, &format!("{said}\n"))?;
    if wanted.json {
        let current = Told {
            result: "current",
            from: Some(&before.version),
            to: &before.version,
            id: &before.archive.sha256,
            link: None,
        };
        say(out, &current.line()?)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn too_old(before: &Record, asked: &Asked, version: &str) -> String {
    let (what, flag) = match (asked, &before.source) {
        (Asked::Release { tag, .. }, Source::Github { pinned: true, .. }) => {
            (format!("release {tag}"), share::rev_flag(Some(tag)))
        }
        (Asked::Release { tag, .. }, _) => {
            ("the latest release".to_owned(), share::rev_flag(Some(tag)))
        }
        (Asked::Folder(folder), _) => (
            format!("the release in {}", folder.display()),
            format!(" {FROM} {}", shell_word(folder)),
        ),
    };
    format!(
        "{what} is {version}, older than the {} you have; pass{flag} to go back",
        before.version
    )
}

impl Change<'_> {
    fn link(&self) -> Option<String> {
        let (before, now) = (&self.before.commit, &self.release.commit);
        (before != now).then(|| format!("{}/compare/{before}...{now}", self.release.repo))
    }

    fn what_is_new(&self) -> String {
        let Change {
            before,
            asked,
            release,
            ..
        } = self;
        if release.version != before.version {
            return format!(
                "{} would go from {} to {}\n",
                before.package, before.version, release.version
            );
        }
        if release.archive.sha256 == before.archive.sha256 {
            return String::new();
        }
        let (what, same_place) = match (asked, &before.source) {
            (Asked::Release { tag, .. }, Source::Github { tag: had, .. }) => {
                (format!("release {tag}"), tag == had)
            }
            (Asked::Folder(folder), Source::Folder { path }) => (
                format!("the release in {}", folder.display()),
                folder == path,
            ),
            (Asked::Release { tag, .. }, _) => (format!("release {tag}"), false),
            (Asked::Folder(folder), _) => (format!("the release in {}", folder.display()), false),
        };
        if same_place {
            format!("{what} was changed after you installed it\n")
        } else {
            format!(
                "{what} holds another {} than the one you have\n",
                before.version
            )
        }
    }

    fn said(&self) -> String {
        let mut said = self.what_is_new();
        if self.edited {
            said.push_str(&format!(
                "The files in {}'s folder were changed after you installed it; updating puts the release's in their place\n",
                self.before.package
            ));
        }
        if let Some(link) = self.link() {
            said.push_str(&format!("What changed in its source: {link}\n"));
        }
        if share::newer(&self.before.version, &self.release.version) {
            said.push_str(&share::facts_unread(
                &self.before.version,
                &self.release.version,
            ));
            said.push('\n');
        }
        said + &prebuilt::from(self.release, self.asked)
    }

    fn told<'b>(&'b self, result: &'b str, link: Option<&'b str>) -> Told<'b> {
        Told {
            result,
            from: Some(&self.before.version),
            to: &self.release.version,
            id: &self.release.archive.sha256,
            link,
        }
    }

    fn line(&self, result: &str) -> Result<String, String> {
        self.told(result, self.link().as_deref()).line()
    }

    fn waiting(&self, wanted: &Wanted) -> Result<String, String> {
        if wanted.json {
            return self.line("update");
        }
        let from = match (self.asked, &wanted.from) {
            (Asked::Folder(folder), Some(_)) => format!(" {FROM} {}", shell_word(folder)),
            _ => String::new(),
        };
        Ok(format!(
            "Run mozaic ext update {}{}{from} {EXPECT} {} --yes to update it.\n",
            self.before.package,
            share::rev_flag(wanted.rev.as_deref()),
            self.release.archive.sha256
        ))
    }
}

fn reads_after(
    before: &Record,
    now: &Record,
    marked_before: &[String],
    marked: Vec<String>,
    answer: Answer,
    out: &mut dyn Write,
) -> Result<Vec<String>, String> {
    let confirmed = |tool: &String| before.reads_confirmed.contains(tool);
    let unchanged = |tool: &String| {
        let definition = before.tools.get(tool);
        definition.is_some() && definition == now.tools.get(tool)
    };
    let (mut kept, others): (Vec<String>, Vec<String>) = marked
        .into_iter()
        .partition(|tool| confirmed(tool) && unchanged(tool));
    let asks_about: Vec<String> = others
        .into_iter()
        .filter(|tool| confirmed(tool) || !marked_before.contains(tool))
        .collect();
    if asks_about.is_empty() {
        return Ok(kept);
    }
    let otherwise = reads::asked_first(&now.package, &asks_about);
    if prebuilt::reads_allowed(&now.package, &asks_about, &otherwise, answer, out)? {
        kept.extend(asks_about);
    }
    Ok(kept)
}

fn reads_back(
    now: &Record,
    marked_now: &[String],
    earlier: Vec<String>,
) -> (Vec<String>, Vec<String>) {
    earlier
        .into_iter()
        .partition(|tool| now.reads_confirmed.contains(tool) || !marked_now.contains(tool))
}

fn copied(from: &Path, record: &Record, into: &Path) -> Option<()> {
    for file in &record.files {
        let to = into.join(&file.path);
        std::fs::create_dir_all(to.parent()?).ok()?;
        std::fs::copy(from.join(&file.path), to).ok()?;
    }
    package::holds_only(into, &record.files).ok()?.then_some(())
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
