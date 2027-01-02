use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use mozaic_witgen::uses::{self, Uses};
use mozaicd::Paths;
use mozaicd::installed::{self, Download, Found, Record, Source};
use semver::Version;
use serde::Serialize;

use crate::bump::{package_in, package_of};
use crate::fetch::{CURL, Fetcher, Most, Stopped};
use crate::limited::{self, Ended, TOO_LONG};
use crate::package::{self, MANIFEST, printable};
use crate::prebuilt::{Flags, JSON};
use crate::{doctor, git, panel, share, source, update, updating};

const LOCAL: &str = "--local";
const FORMAT: u32 = 1;
const LIMIT: Duration = Duration::from_secs(20);
const AT_ONCE: usize = 4;
const CHECKING: &str = "checking";
const LEFT_BEHIND: Duration = Duration::from_secs(60 * 60);
const HISTORY: &str = "history";
const CRATE: &str = "Cargo.toml";
const MOST_LISTED: usize = 1 << 20;
const YOUR_CHANGES: &str = "it has changes of yours that an update would lose";
const NOBODYS: &str = "you haven't added anyone's extensions";
const NO_GIT: &str = "git isn't installed, so any you added from source weren't checked; run mozaic doctor --building";
const NOT_TOLD: &str = "git didn't say why";
const NO_ANSWER: [&str; 9] = [
    "ssh: ",
    "kex_exchange_identification: ",
    "banner exchange: ",
    "Connection closed by ",
    "Connection reset by ",
    "Connection timed out",
    "fatal: unable to look up ",
    "fatal: unable to connect to ",
    "error: RPC failed; curl ",
];
const UNABLE: &str = "fatal: unable to access ";
const AN_ANSWER: &str = "The requested URL returned error";
const SSH_SAID_WHY: &str = "fatal: Could not read from remote repository.";

#[derive(Debug, PartialEq, Eq)]
struct Wanted {
    names: Vec<String>,
    local: bool,
    json: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Theirs {
    Download(Download),
    Source { name: String, folder: PathBuf },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Unchecked,
    Current,
    Ready,
    Waits,
    Held,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Shown {
    id: String,
    label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Entry {
    name: String,
    folder: PathBuf,
    from: String,
    have: Shown,
    latest: Option<Shown>,
    state: State,
    reached: Option<bool>,
    said: Option<String>,
}

#[derive(Serialize)]
struct Listed<'a> {
    format: u32,
    extensions: &'a [Entry],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct At {
    id: String,
    version: Option<String>,
}

struct Answer {
    state: State,
    latest: Option<At>,
    reached: Option<bool>,
    said: Option<String>,
}

struct Failure {
    reached: Option<bool>,
    why: String,
}

#[derive(Default)]
struct OnDisk<'a> {
    release: Option<&'a str>,
    versions: BTreeMap<String, Version>,
}

struct Looking<'a> {
    paths: &'a Paths,
    curl: &'a Path,
    git: &'a Path,
    limit: Duration,
    local: bool,
    on_disk: OnDisk<'a>,
}

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let flags = Flags::of(args, &[LOCAL, JSON], &[])?;
    if flags.others.iter().any(|arg| arg.starts_with('-')) {
        return Err(crate::USAGE.to_owned());
    }
    Ok(Wanted {
        local: flags.given.contains(LOCAL),
        json: flags.given.contains(JSON),
        names: flags.others,
    })
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let wanted = wanted(args)?;
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let (found, without_git) = theirs(&paths, &wanted.names, || doctor::git_runs(&paths))?;
    clean(&paths.cache.join(CHECKING), SystemTime::now());
    let on_disk = if wanted.local || found.is_empty() {
        OnDisk::default()
    } else {
        OnDisk::read(&paths, mozaicd::RELEASE)?
    };
    let looking = Looking {
        paths: &paths,
        curl: Path::new(CURL),
        git: Path::new(git::GIT),
        limit: LIMIT,
        local: wanted.local,
        on_disk,
    };
    let entries = looking.entries(&found);
    if wanted.json {
        println!("{}", json(&entries)?);
        return Ok(ExitCode::SUCCESS);
    }
    if without_git {
        eprintln!("mozaic ext: {NO_GIT}");
    } else if entries.is_empty() {
        println!("{NOBODYS}");
    }
    for entry in &entries {
        println!("{}", entry.line());
    }
    Ok(ExitCode::SUCCESS)
}

fn json(entries: &[Entry]) -> Result<String, String> {
    serde_json::to_string(&Listed {
        format: FORMAT,
        extensions: entries,
    })
    .map_err(|error| error.to_string())
}

fn theirs(
    paths: &Paths,
    names: &[String],
    git_runs: impl FnOnce() -> bool,
) -> Result<(Vec<Theirs>, bool), String> {
    let mut found = Vec::new();
    let mut yours = Vec::new();
    if names.is_empty() {
        let downloads = installed::downloads(paths)?;
        found.extend(downloads.into_iter().map(Theirs::Download));
        yours = in_git(&paths.your_extensions());
    }
    for name in names {
        match installed::find(paths, name)? {
            Some(Found::Download(download)) => found.push(Theirs::Download(download)),
            Some(Found::Yours(folder)) => yours.push(folder),
            None => return Err(nobodys(name)),
        }
    }
    let without_git = !yours.is_empty() && !git_runs();
    for folder in yours {
        let name = folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let linked = folder.is_symlink();
        if !linked && without_git {
            continue;
        }
        if !linked && mozaicd::added(&folder) {
            found.push(Theirs::Source { name, folder });
        } else if !names.is_empty() {
            return Err(nobodys(&name));
        }
    }
    let mut once = Vec::new();
    for theirs in found {
        if !once.contains(&theirs) {
            once.push(theirs);
        }
    }
    Ok((once, without_git))
}

fn nobodys(name: &str) -> String {
    format!("{name} isn't an extension you added from someone else, so nothing newer can be out")
}

fn in_git(yours: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = std::fs::read_dir(yours)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|folder| !folder.is_symlink() && folder.join(".git").exists())
        .collect();
    folders.sort();
    folders
}

fn clean(checking: &Path, now: SystemTime) {
    for left in std::fs::read_dir(checking).into_iter().flatten().flatten() {
        let changed = left.metadata().and_then(|about| about.modified());
        let old = changed
            .ok()
            .and_then(|changed| now.duration_since(changed).ok())
            .is_some_and(|since| since > LEFT_BEHIND);
        if old {
            drop(std::fs::remove_dir_all(left.path()));
        }
    }
}

fn at_once<T: Sync, R: Send>(items: &[T], most: usize, look: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut found = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else {
                return found;
            };
            found.push((at, look(item)));
        }
    };
    let mut found: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..most.min(items.len()))
            .map(|_| scope.spawn(work))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, found)| found).collect()
}

impl OnDisk<'_> {
    fn read<'a>(paths: &Paths, release: Option<&'a str>) -> Result<OnDisk<'a>, String> {
        let failed = |error: anyhow::Error| format!("{error:#}");
        let installed = paths.installed();
        let (downloads, yours): (Vec<PathBuf>, Vec<PathBuf>) =
            mozaic_witgen::extension_wit_dirs_beside(&paths.your_extensions(), &installed)
                .map_err(failed)?
                .into_iter()
                .partition(|wit| wit.starts_with(&installed));
        let shipped = mozaic_witgen::extension_wit_dirs(&paths.builtins).map_err(failed)?;
        let in_the_order_they_run = [yours, shipped, vec![paths.wit.clone()], downloads].concat();
        let dirs: Vec<&Path> = in_the_order_they_run
            .iter()
            .map(PathBuf::as_path)
            .filter(|dir| dir.is_dir() && !dir.ends_with(HISTORY))
            .collect();
        let mut versions = BTreeMap::new();
        for wit in mozaic_witgen::wit_sources(&dirs).map_err(failed)? {
            if let Some(version) = wit.version() {
                versions
                    .entry(wit.package())
                    .or_insert_with(|| version.clone());
            }
        }
        Ok(OnDisk { release, versions })
    }

    fn misfit(&self, manifest: &str, optional: &[String]) -> Result<Option<String>, String> {
        let release = self
            .release
            .and_then(|release| uses::outside_release(manifest, release));
        if let Some(release) = release {
            return Ok(Some(release.to_string()));
        }
        let manifest: toml::Table = manifest.parse().map_err(|error: toml::de::Error| {
            format!("its {MANIFEST} can't be read: {}", error.message())
        })?;
        let uses = Uses::read(&manifest).map_err(|error| format!("{error:#}"))?;
        Ok(uses
            .packages()
            .filter(|package| !optional.iter().any(|one| one == package))
            .find_map(|package| uses.outside(package, self.versions.get(package)))
            .map(|outside| outside.to_string()))
    }
}

impl Looking<'_> {
    fn entries(&self, found: &[Theirs]) -> Vec<Entry> {
        at_once(found, AT_ONCE, |theirs| match theirs {
            Theirs::Download(download) => self.download(download),
            Theirs::Source { name, folder } => self.source(name, folder),
        })
    }

    fn answer(
        &self,
        stays: Option<String>,
        look: impl FnOnce() -> Result<Answer, Failure>,
    ) -> Answer {
        let without_a_request = |state, said| Answer {
            state,
            latest: None,
            reached: None,
            said,
        };
        match stays {
            Some(why) => without_a_request(State::Held, Some(why)),
            None if self.local => without_a_request(State::Unchecked, None),
            None => look().unwrap_or_else(|Failure { reached, why }| Answer {
                reached,
                ..without_a_request(State::Failed, Some(why))
            }),
        }
    }

    fn download(&self, download: &Download) -> Entry {
        let Download { name, folder } = download;
        let record = update::kept(download, "updated");
        let (from, have) = match &record {
            Ok(record) => (
                came_from(record),
                At {
                    id: record.archive.sha256.clone(),
                    version: Some(record.version.clone()),
                },
            ),
            Err(_) => (
                String::new(),
                At {
                    id: String::new(),
                    version: package_in(folder).map(|own| own.version),
                },
            ),
        };
        let stays = if installed::holding(&self.paths.builtins, name).is_some() {
            Some(format!(
                "Mozaic ships {name} now, so this download is off; mozaic ext remove {name} takes it away"
            ))
        } else {
            match record.as_ref().map(|record| &record.source) {
                Ok(Source::Github { tag, pinned: true }) => Some(pinned(name, tag)),
                _ => None,
            }
        };
        let answer = self.answer(stays, || {
            self.newest_release(&record.map_err(Failure::without_a_request)?)
        });
        Entry::of(name, folder, from, have, answer)
    }

    fn newest_release(&self, before: &Record) -> Result<Answer, Failure> {
        let (fetched, asks) = match &before.source {
            Source::Folder { path } => (self.fetcher().described_in(path, None), false),
            Source::Github { .. } => {
                let repo = package::address(&before.repo).ok_or_else(|| {
                    Failure::without_a_request(format!("{} isn't on GitHub", before.repo))
                })?;
                (self.fetcher().described_on_github(&repo, None), true)
            }
        };
        let reached = asks.then_some(true);
        let failed = |why| Failure { reached, why };
        let (asked, description) = fetched.map_err(|stopped| match stopped {
            Stopped::Unreached(why) => Failure {
                reached: asks.then_some(false),
                why,
            },
            Stopped::Failed(why) => failed(why),
            Stopped::NoRelease => failed(format!(
                "{} has no prebuilt release Mozaic can install",
                came_from(before)
            )),
        })?;
        let release =
            package::described(&description).map_err(|reason| failed(asked.refused(&reason)))?;
        if release.package != before.package {
            return Err(failed(format!(
                "its release now holds {}, not {}",
                release.package, before.package
            )));
        }
        update::of_the_same(before, &asked, &release).map_err(failed)?;
        let answer = |state, said| Answer {
            state,
            latest: Some(At {
                id: release.archive.sha256.clone(),
                version: Some(release.version.clone()),
            }),
            reached,
            said,
        };
        if release.archive.sha256 == before.archive.sha256 {
            return Ok(answer(State::Current, None));
        }
        if share::newer(&before.version, &release.version) {
            let older = update::older(before, &asked, &release.version);
            return Ok(answer(State::Current, Some(older)));
        }
        let manifest = toml::to_string(&BTreeMap::from([("uses", &release.uses)]))
            .map_err(|error| failed(error.to_string()))?;
        let misfit = self
            .on_disk
            .misfit(&manifest, &release.optional)
            .map_err(failed)?;
        Ok(match misfit {
            Some(why) => answer(State::Waits, Some(why)),
            None => {
                let replaced =
                    (release.version == before.version).then(|| update::replaced(before, &asked));
                answer(State::Ready, replaced)
            }
        })
    }

    fn source(&self, name: &str, folder: &Path) -> Entry {
        let url = git::run(folder, &["remote", "get-url", "origin"]).unwrap_or_default();
        let from = without_sign_in(&url);
        let look = updating::look(folder, name);
        let (have, stays) = match &look {
            Ok(look) => (
                At {
                    id: look.commit.clone(),
                    version: wit_at(folder, &look.commit, name)
                        .ok()
                        .and_then(|wit| package_of(&wit))
                        .map(|own| own.version),
                },
                stays(name, look),
            ),
            Err(_) => (At::default(), None),
        };
        let mut answer = self.answer(stays, || {
            look.map_err(Failure::without_a_request)?;
            self.newest_commit(name, &url, &have)
        });
        if from != url {
            answer.said = answer.said.map(|said| said.replace(&url, &from));
        }
        Entry::of(name, folder, from, have, answer)
    }

    fn newest_commit(&self, name: &str, url: &str, have: &At) -> Result<Answer, Failure> {
        if url.is_empty() {
            return Err(Failure::without_a_request(format!(
                "{name} wasn't added from a git URL, so there's nothing to update it from"
            )));
        }
        let until = Instant::now() + self.limit;
        let asks = asks_a_host(url);
        let reached = asks.then_some(true);
        let failed = |why| Failure { reached, why };
        let current = || Answer {
            state: State::Current,
            latest: Some(have.clone()),
            reached,
            said: None,
        };
        let listed = self.ask_git(
            &self.paths.your_extensions(),
            &["ls-remote", "--", url, "HEAD"],
            asks,
            until,
        )?;
        let newest = listed
            .lines()
            .find_map(|line| line.strip_suffix("\tHEAD"))
            .ok_or_else(|| failed(format!("{url} has no commits")))?;
        if newest == have.id {
            return Ok(current());
        }
        let cloned = self.cloned(url, asks, until)?;
        let cloned = cloned.path();
        let commit = git::run(cloned, &["rev-parse", "HEAD"]).map_err(failed)?;
        if commit == have.id {
            return Ok(current());
        }
        let manifest = shown_at(cloned, &commit, MANIFEST).map_err(|_| {
            failed(format!(
                "{url} has no {MANIFEST} at its root, so it isn't an extension"
            ))
        })?;
        let declared = wit_at(cloned, &commit, name)
            .and_then(|wit| {
                mozaic_witgen::declared(Path::new("extension.wit"), &wit)
                    .map_err(|error| format!("{error:#}"))
            })
            .map_err(|why| failed(format!("its WIT can't be read: {why}")))?;
        if mozaicd::short_name(&declared.package) != name {
            return Err(failed(format!(
                "{url} now holds {}, not {name}",
                declared.package
            )));
        }
        let misfit = self
            .on_disk
            .misfit(&manifest, &declared.optional)
            .map_err(failed)?;
        Ok(Answer {
            state: if misfit.is_some() {
                State::Waits
            } else {
                State::Ready
            },
            latest: Some(At {
                id: commit,
                version: Some(declared.version),
            }),
            reached,
            said: misfit,
        })
    }

    fn cloned(&self, url: &str, asks: bool, until: Instant) -> Result<tempfile::TempDir, Failure> {
        let checking = self.paths.cache.join(CHECKING);
        let folder = std::fs::create_dir_all(&checking)
            .and_then(|()| tempfile::Builder::new().prefix("").tempdir_in(&checking))
            .map_err(|error| Failure {
                reached: asks.then_some(true),
                why: format!("{}: {error}", checking.display()),
            })?;
        let clone = [
            "clone",
            "--quiet",
            "--depth",
            "1",
            "--no-checkout",
            "--",
            url,
            ".",
        ];
        self.ask_git(folder.path(), &clone, asks, until)?;
        Ok(folder)
    }

    fn ask_git(
        &self,
        at: &Path,
        args: &[&str],
        asks: bool,
        until: Instant,
    ) -> Result<String, Failure> {
        let failed = |answered: bool, why: String| Failure {
            reached: asks.then_some(answered),
            why,
        };
        let mut git = git::asking_nobody(self.git, at, args);
        match limited::run(&mut git, MOST_LISTED, until) {
            Ok(Ended::Done { status, said, .. }) if !status.success() => {
                Err(failed(answered(&said), complaint(&said)))
            }
            Ok(Ended::Done { out, .. } | Ended::TooMuch(out)) => {
                Ok(String::from_utf8_lossy(&out).into_owned())
            }
            Ok(Ended::TooLong) => Err(failed(false, TOO_LONG.to_owned())),
            Err(error) => Err(failed(false, doctor::unran("git", &error))),
        }
    }

    fn fetcher(&self) -> Fetcher {
        Fetcher {
            curl: self.curl.to_owned(),
            description: Most {
                bytes: package::MOST_DESCRIBED,
                time: self.limit,
            },
            ..Fetcher::default()
        }
    }
}

impl Failure {
    fn without_a_request(why: String) -> Self {
        Failure { reached: None, why }
    }
}

impl Entry {
    fn of(name: &str, folder: &Path, from: String, have: At, answer: Answer) -> Self {
        let Answer {
            state,
            latest,
            reached,
            said,
        } = answer;
        let alike = latest
            .as_ref()
            .is_some_and(|latest| latest.version == have.version && latest.id != have.id);
        let shown = |At { id, version }: At| Shown {
            label: version
                .filter(|_| !alike)
                .unwrap_or_else(|| source::short(&id).to_owned()),
            id,
        };
        Entry {
            name: name.to_owned(),
            folder: folder.to_owned(),
            from,
            have: shown(have),
            latest: latest.map(shown),
            state,
            reached,
            said: said.map(|said| printable(&said.trim().replace('\n', " "))),
        }
    }

    fn line(&self) -> String {
        let Entry { name, have, .. } = self;
        let said = self.said.as_deref().unwrap_or_default();
        let at = format!("{name} {}", have.label);
        let at = at.trim_end();
        let to = self
            .latest
            .as_ref()
            .map_or_else(String::new, |latest| format!(" → {}", latest.label));
        match self.state {
            State::Unchecked => format!("{at}: not checked"),
            State::Current if said.is_empty() => format!("{at}: up to date"),
            State::Current | State::Held => format!("{at}: {said}"),
            State::Ready if said.is_empty() => format!("{at}{to}: mozaic ext update {name}"),
            State::Ready => format!("{at}{to}: mozaic ext update {name} ({said})"),
            State::Waits => format!("{at}{to}: {said}"),
            State::Failed => format!("{at}: couldn't check: {said}"),
        }
    }
}

fn came_from(record: &Record) -> String {
    match &record.source {
        Source::Folder { path } => path.display().to_string(),
        Source::Github { .. } => record.repo.clone(),
    }
}

fn pinned(name: &str, at: &str) -> String {
    format!("it's pinned at {at}; mozaic ext update {name} --rev <tag> moves it")
}

fn stays(name: &str, look: &updating::Look) -> Option<String> {
    match &look.stays {
        Some(why) if *why == share::unsaved(name) => Some(YOUR_CHANGES.to_owned()),
        Some(why) => Some(why.clone()),
        None => look.pin.as_ref().map(|pin| pinned(name, pin)),
    }
}

fn shown_at(folder: &Path, commit: &str, path: &str) -> Result<String, String> {
    git::run(folder, &["show", &format!("{commit}:{path}")])
}

fn wit_at(folder: &Path, commit: &str, name: &str) -> Result<String, String> {
    let listing = ["ls-tree", "--name-only", commit];
    let paths = [CRATE, panel::CODE, "wit/"];
    let listed = git::run(folder, &[&listing[..], &paths].concat())?;
    let listed: Vec<&str> = listed.lines().collect();
    if listed.contains(&panel::CODE) && !listed.contains(&CRATE) {
        let source = shown_at(folder, commit, panel::SOURCE)?;
        return panel::installed(&source).map(|made| made.text);
    }
    let wits: Vec<&str> = listed
        .into_iter()
        .filter(|path| path.ends_with(".wit"))
        .collect();
    let named = format!("wit/{name}.wit");
    match wits.as_slice() {
        [only] => shown_at(folder, commit, only),
        several if several.contains(&named.as_str()) => shown_at(folder, commit, &named),
        _ => Err(format!("wit/ needs one WIT file, or one named {name}.wit")),
    }
}

fn asks_a_host(url: &str) -> bool {
    match url.split_once("://") {
        Some((scheme, _)) => scheme != "file",
        None => url.split('/').next().unwrap_or_default().contains(':'),
    }
}

fn without_sign_in(url: &str) -> String {
    let bare = || {
        let (scheme, rest) = url.split_once("://")?;
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let (_, host) = host.rsplit_once('@')?;
        scheme
            .starts_with("http")
            .then(|| format!("{scheme}://{host}{path}"))
    };
    bare().unwrap_or_else(|| url.to_owned())
}

fn of_git(said: &str) -> impl DoubleEndedIterator<Item = &str> {
    said.lines().map(str::trim).filter(|line| {
        !(line.is_empty()
            || line.starts_with("remote:")
            || line.to_lowercase().starts_with("warning"))
    })
}

fn answered(said: &str) -> bool {
    !of_git(said).any(|line| {
        NO_ANSWER.iter().any(|start| line.starts_with(start))
            || (line.starts_with(UNABLE) && !line.contains(AN_ANSWER))
    })
}

fn complaint(said: &str) -> String {
    let lines: Vec<&str> = of_git(said)
        .take_while(|line| *line != SSH_SAID_WHY)
        .collect();
    let fatal = lines.iter().rfind(|line| line.starts_with("fatal: "));
    let line = fatal.or(lines.last()).copied().unwrap_or(NOT_TOLD);
    line.strip_prefix("fatal: ").unwrap_or(line).to_owned()
}

#[cfg(test)]
#[path = "outdated_tests.rs"]
mod tests;
