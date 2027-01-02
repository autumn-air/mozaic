use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use mozaicd::installed::{self, Download, Found};
use mozaicd::{Paths, write_extensions_workspace, write_workspace_in};
use semver::Version;

use crate::bump::{Package, package_in, package_of, wit_dirs};
use crate::doctor::Needs;
use crate::forget;
use crate::prebuilt::{self, Answer, EXPECT, Flags, JSON, Told, say};
use crate::review::{Review, review, shown};
use crate::source::{self, Source};
use crate::staging::{self, Staging};
use crate::updating::{self, After, Built};
use crate::{doctor, git, package, panel, pins, prompt, reads, update};

const YES: &str = "--yes";
const REV: &str = "--rev";
const BUILD: &str = "--build";
const FORGET: &str = "--forget";
const YOURS: &str = "--yours";
const REMOVE: &str = "usage: mozaic ext remove <name> [--yours] [--forget] [--yes]";
pub const COMMIT: &str = "mozaic.commit";
pub const PINNED: &str = "mozaic.rev";
const ADDING: &str = "adding";
const MANIFEST: &str = "Cargo.toml";
const COMMIT_DIGITS: [usize; 2] = [40, 64];
const HISTORY: &str = "history";
pub use mozaicd::ADDED;

struct Staged {
    staging: Staging,
    folder: PathBuf,
    package: Package,
    source: Source,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub what: String,
    pub rev: Option<String>,
    pub expect: Option<String>,
    pub yes: bool,
    pub build: bool,
    pub json: bool,
}

pub struct Sources<'a> {
    pub paths: &'a Paths,
    pub wait: Duration,
    pub build: &'a dyn Fn(&Path) -> Result<(), String>,
    pub loads: &'a dyn Fn(&Paths, &Path, &Path) -> Result<(), String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Given<'a> {
    pub what: &'a str,
    pub yes: bool,
    pub build: bool,
    pub rev: Option<&'a str>,
}

pub fn given(args: &[String]) -> Result<Given<'_>, String> {
    let mut what = None;
    let mut yes = false;
    let mut build = false;
    let mut rev = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == YES {
            yes = true;
        } else if arg == BUILD {
            build = true;
        } else if arg == REV {
            rev = Some(rest.next().ok_or_else(|| crate::USAGE.to_owned())?.as_str());
        } else if let Some(value) = arg.strip_prefix("--rev=") {
            rev = Some(value);
        } else if what.is_none() && !arg.starts_with("--") {
            what = Some(arg.as_str());
        } else {
            return Err(crate::USAGE.to_owned());
        }
    }
    match (what, rev) {
        (Some(what), Some(rev)) if rev.is_empty() || rev.starts_with('-') => {
            Err(format!("{rev:?} isn't a commit or tag to pin {what} to"))
        }
        (Some(what), rev) => Ok(Given {
            what,
            yes,
            build,
            rev,
        }),
        _ => Err(crate::USAGE.to_owned()),
    }
}

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let flags = Flags::of(args, &[JSON], &[EXPECT])?;
    let Given {
        what,
        yes,
        build,
        rev,
    } = given(&flags.others)?;
    Ok(Wanted {
        what: what.to_owned(),
        rev: rev.map(str::to_owned),
        expect: flags.expected().as_deref().map(whole_commit).transpose()?,
        yes,
        build,
        json: flags.given.contains(JSON),
    })
}

fn whole_commit(given: &str) -> Result<String, String> {
    prebuilt::hex_of(given, &COMMIT_DIGITS).ok_or_else(|| {
        format!(
            "{given:?} isn't a commit's whole id, which has {} hex digits",
            COMMIT_DIGITS[0]
        )
    })
}

fn paths() -> Result<Paths, String> {
    crate::folders::paths().map_err(|error| format!("{error:#}"))
}

fn repo_name(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    let last = trimmed.rsplit(['/', ':']).next().unwrap_or(trimmed);
    last.strip_suffix(".git").unwrap_or(last).to_owned()
}

fn cloned(root: &Path, url: &str, into: &str, rev: Option<&str>) -> Result<(), String> {
    let Some(rev) = rev else {
        return git::run(root, &["clone", "--quiet", "--depth", "1", url, into]).map(drop);
    };
    git::run(root, &["clone", "--quiet", "--no-checkout", url, into])?;
    let folder = root.join(into);
    git::run(
        &folder,
        &[
            "checkout",
            "--quiet",
            "--detach",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .map(drop)
    .map_err(|_| format!("{url} has no commit or tag {rev}"))
}

impl Staged {
    fn of(paths: &Paths, url: &str, rev: Option<&str>, wait: Duration) -> Result<Self, String> {
        let staging = Staging::of_sources(&paths.cache.join(ADDING), wait)?;
        let name = repo_name(url);
        let root = staging.files();
        std::fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;
        let clone = root.join(&name);
        cloned(&root, url, &clone.display().to_string(), rev)?;
        if !clone.join("mozaic.toml").is_file() {
            return Err(format!(
                "{url} has no mozaic.toml at its root, so it isn't an extension"
            ));
        }
        let package = package_of(&panel::wit_of(&clone)?)
            .ok_or_else(|| format!("{url}'s WIT has no versioned package line"))?;
        let source = source::inspect(&clone, url, rev)?;
        let named_for_commit = staging.folder().join(&source.sha);
        std::fs::rename(&root, &named_for_commit)
            .map_err(|error| format!("{}: {error}", named_for_commit.display()))?;
        Ok(Staged {
            staging,
            folder: named_for_commit.join(name),
            package,
            source,
        })
    }

    fn write_workspace(&self, paths: &Paths) -> Result<(), String> {
        let root = self.staging.folder();
        write_workspace_in(paths, root).map_err(|error| format!("{error:#}"))?;
        if !self.folder.join(MANIFEST).is_file() {
            return Ok(());
        }
        let path = root.join(MANIFEST);
        let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let mut manifest: toml::Table = crate::bump::read(&path)?
            .parse()
            .map_err(|error: toml::de::Error| failed(&error))?;
        let member = self.folder.strip_prefix(root).unwrap_or(&self.folder);
        let members = vec![toml::Value::String(member.display().to_string())];
        manifest
            .get_mut("workspace")
            .and_then(toml::Value::as_table_mut)
            .ok_or_else(|| failed(&"it has no [workspace]"))?
            .insert("members".to_owned(), toml::Value::Array(members));
        let text = toml::to_string(&manifest).map_err(|error| failed(&error))?;
        std::fs::write(&path, text).map_err(|error| failed(&error))
    }

    fn told<'a>(&'a self, result: &'a str) -> Told<'a> {
        Told {
            result,
            from: None,
            to: &self.package.version,
            id: &self.source.sha,
            link: None,
        }
    }
}

pub fn reviewed(paths: &Paths, folder: &Path) -> Result<Review, String> {
    let dirs = wit_dirs(paths)?;
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    review(folder, &dirs)
}

pub fn defined(paths: &Paths, folder: &Path) -> Result<pins::Definitions, String> {
    let dirs = wit_dirs(paths)?;
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    pins::definitions(folder, &dirs)
}

pub struct Confirmed {
    pub tools: pins::Definitions,
    pub notes: Vec<String>,
}

impl Confirmed {
    pub fn of(
        defined: Result<pins::Definitions, String>,
        before: &pins::Definitions,
        name: &str,
        seen: bool,
    ) -> Self {
        let now = match defined {
            Ok(now) => now,
            Err(problem) => {
                return Confirmed {
                    tools: pins::Definitions::new(),
                    notes: vec![format!(
                        "your agent doesn't see these tools until you confirm them: {problem}"
                    )],
                };
            }
        };
        if seen {
            return Confirmed {
                tools: now,
                notes: Vec::new(),
            };
        }
        let tools = pins::seen(before, now.clone());
        let notes = now
            .keys()
            .filter(|key| !tools.contains_key(*key))
            .filter_map(|key| pins::engine(key))
            .map(|language| waiting(name, language))
            .collect();
        Confirmed { tools, notes }
    }
}

fn confirm_tools(
    paths: &Paths,
    folder: &Path,
    package: &str,
    seen: bool,
    out: &mut dyn Write,
) -> Result<(), String> {
    let before = pins::pinned(folder).ok().flatten().unwrap_or_default();
    let name = installed::named(folder, package);
    let Confirmed { tools, notes } = Confirmed::of(defined(paths, folder), &before, name, seen);
    for note in notes {
        say(out, &format!("{note}\n"))?;
    }
    pins::pin(folder, &tools)
}

fn waiting(name: &str, language: &str) -> String {
    format!(
        "scripts can't run on the {language} engine until you run mozaic ext tools {name} in a terminal of your own"
    )
}

fn tool_changes(paths: &Paths, folder: &Path, staged: &Path) -> Result<String, String> {
    let before = match pins::pinned(folder) {
        Ok(Some(pinned)) => pinned,
        Ok(None) => defined(paths, folder).unwrap_or_default(),
        Err(_) => pins::Definitions::new(),
    };
    Ok(pins::shown(&pins::changes(
        &before,
        &defined(paths, staged)?,
    )))
}

fn pinned_by(paths: &Paths, name: &str) -> Result<(PathBuf, String), String> {
    match staging::found(paths, name)? {
        Some(Found::Download(download)) => Ok((download.folder, download.name)),
        Some(Found::Yours(folder)) if git::run(&folder, &["config", "--get", ADDED]).is_ok() => {
            Ok((folder, name.to_owned()))
        }
        _ => Err(format!(
            "{name} isn't an extension you added from a git URL, so its tools aren't pinned"
        )),
    }
}

pub fn tools(name: &str) -> Result<ExitCode, String> {
    let paths = paths()?;
    let (folder, name) = pinned_by(&paths, name)?;
    let now = defined(&paths, &folder)?;
    let changes = pins::changes(&pins::pinned(&folder)?.unwrap_or_default(), &now);
    if changes.is_empty() {
        println!("{name}'s tools are as you confirmed them");
        return Ok(ExitCode::SUCCESS);
    }
    print!("{}", pins::shown(&changes));
    if !prompt::answerable() {
        println!("Run mozaic ext tools {name} in a terminal of your own to confirm them");
        return Ok(ExitCode::from(1));
    }
    let what = if changes
        .iter()
        .any(|change| pins::engine(&change.function).is_some())
    {
        "Let your agent see these, and run scripts on the engine, as they are now?".to_owned()
    } else {
        format!("Let your agent see {name}'s tools as they are now?")
    };
    if !prompt::confirmed(&what, false) {
        return Ok(ExitCode::from(1));
    }
    pins::pin(&folder, &now)?;
    println!("confirmed; your agent sees them within half a minute");
    Ok(ExitCode::SUCCESS)
}

fn shipped_package(paths: &Paths, name: &str) -> Result<bool, String> {
    let dirs = mozaic_witgen::repo_wit_dirs(&paths.sdk).map_err(|error| format!("{error:#}"))?;
    holds(&dirs, name)
}

pub fn holds(dirs: &[PathBuf], name: &str) -> Result<bool, String> {
    let current: Vec<&Path> = dirs
        .iter()
        .map(PathBuf::as_path)
        .filter(|dir| !dir.ends_with(HISTORY))
        .collect();
    let installed =
        mozaic_witgen::lints::installed_packages(&current).map_err(|error| format!("{error:#}"))?;
    Ok(installed.iter().any(|package| package == name))
}

pub fn agreed(yes: bool, question: &str, otherwise: &str) -> bool {
    if yes {
        return true;
    }
    if prompt::answerable() {
        return prompt::confirmed(question, false);
    }
    println!("{otherwise}");
    false
}

pub fn rev_flag(rev: Option<&str>) -> String {
    rev.map_or_else(String::new, |rev| format!(" --rev {rev}"))
}

pub fn add(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == prebuilt::PREBUILT) {
        return prebuilt::add(args);
    }
    let wanted = wanted(args)?;
    let paths = paths()?;
    let mut ask = |question: &str| prompt::confirmed(question, false);
    let answer = prompt::answerable().then_some(&mut ask as _);
    Sources::usual(&paths).add(&wanted, answer, &mut std::io::stdout())
}

fn agrees(yes: bool, answer: &mut Answer, question: &str) -> bool {
    yes || answer.as_mut().is_some_and(|ask| ask(question))
}

impl<'a> Sources<'a> {
    fn usual(paths: &'a Paths) -> Self {
        Sources {
            paths,
            wait: staging::WAIT,
            build: &crate::build::build_unopened,
            loads: &mozaicd::check_folder,
        }
    }
}

impl Sources<'_> {
    pub fn add(
        &self,
        wanted: &Wanted,
        answer: Answer,
        out: &mut dyn Write,
    ) -> Result<ExitCode, String> {
        let paths = self.paths;
        let mut answer = answer.filter(|_| !wanted.json);
        let Wanted {
            what: url,
            rev,
            yes,
            build,
            ..
        } = wanted;
        if let Some(stopped) = doctor::refused(paths, Needs::GIT) {
            return Ok(stopped);
        }
        let staged = Staged::of(paths, url, rev.as_deref(), self.wait)?;
        let Staged {
            package, source, ..
        } = &staged;
        let name = &package.short;
        unclaimed(paths, package)?;
        if shipped_package(paths, &package.name)? {
            return Err(format!(
                "Mozaic ships {}; to change it, Customize it instead",
                package.name
            ));
        }
        prebuilt::as_expected(wanted.expect.as_deref(), name, &source.sha)?;
        let run = format!("add {url}");
        say(out, &source::shown(source))?;
        if !agrees(*yes || *build, &mut answer, &format!("Build {name}?")) {
            let told = staged.told("build");
            return wanted.waits(&answer, &told, &run, "build and add it", out);
        }
        if let Some(stopped) = doctor::refused(paths, Needs::to_build(&staged.folder)) {
            return Ok(stopped);
        }
        let review = self.built(&staged)?;
        say(out, &shown(&review, None))?;
        say(
            out,
            &format!("from {url} at {}\n", source::short(&source.sha)),
        )?;
        if !agrees(*yes, &mut answer, &format!("Add {name}?")) {
            return wanted.waits(&answer, &staged.told("add"), &run, "add it", out);
        }
        unclaimed(paths, package)?;
        let folder = paths.your_extensions().join(name);
        std::fs::create_dir_all(paths.your_extensions())
            .map_err(|error| format!("{}: {error}", paths.your_extensions().display()))?;
        std::fs::rename(&staged.folder, &folder)
            .map_err(|error| format!("moving {name} into {}: {error}", folder.display()))?;
        recorded(&folder, url, &source.sha, rev.as_deref())?;
        let answer = if *yes { None } else { answer };
        confirm_tools(paths, &folder, &package.name, answer.is_some(), out)?;
        reads::ask(&folder, &package.name, answer, out)?;
        write_extensions_workspace(paths).map_err(|error| format!("{error:#}"))?;
        say(
            out,
            &format!(
                "added {name} at {}; Mozaic loads it within a few seconds\n",
                source::short(&source.sha)
            ),
        )?;
        wanted.done(&staged.told("added"), out)
    }

    fn built(&self, staged: &Staged) -> Result<Review, String> {
        staged.write_workspace(self.paths)?;
        (self.build)(&staged.folder)?;
        reviewed(self.paths, &staged.folder)
    }
}

impl Wanted {
    fn waits(
        &self,
        answer: &Answer,
        told: &Told<'_>,
        run: &str,
        what: &str,
        out: &mut dyn Write,
    ) -> Result<ExitCode, String> {
        if self.json {
            say(out, &told.line()?)?;
        } else if answer.is_none() {
            let rev = rev_flag(self.rev.as_deref());
            say(
                out,
                &format!(
                    "Run mozaic ext {run}{rev} {EXPECT} {} --yes to {what}.\n",
                    told.id
                ),
            )?;
        }
        Ok(ExitCode::from(1))
    }

    fn done(&self, told: &Told<'_>, out: &mut dyn Write) -> Result<ExitCode, String> {
        if self.json {
            say(out, &told.line()?)?;
        }
        Ok(ExitCode::SUCCESS)
    }
}

fn unclaimed(paths: &Paths, package: &Package) -> Result<(), String> {
    let name = &package.short;
    if std::fs::symlink_metadata(paths.your_extensions().join(name)).is_ok() {
        return Err(format!(
            "{name} is yours already; mozaic ext update {name} takes in its changes"
        ));
    }
    refuse_downloaded(paths, &package.name)
}

pub fn refuse_downloaded(paths: &Paths, package: &str) -> Result<(), String> {
    let all = installed::downloads(paths)?;
    if all.iter().any(|download| download.name == package) {
        return Err(format!(
            "{package} is installed already; mozaic ext update {package} takes in its changes"
        ));
    }
    Ok(())
}

fn marked_added(folder: &Path, url: &str) -> Result<(), String> {
    git::run(folder, &["config", ADDED, url]).map(drop)
}

fn recorded(folder: &Path, url: &str, sha: &str, rev: Option<&str>) -> Result<(), String> {
    marked_added(folder, url)?;
    git::run(folder, &["config", COMMIT, sha])?;
    match rev {
        Some(rev) => git::run(folder, &["config", PINNED, rev]).map(drop),
        None => {
            drop(git::run(folder, &["config", "--unset", PINNED]));
            Ok(())
        }
    }
}

fn pin_of(folder: &Path) -> Option<String> {
    git::run(folder, &["config", "--get", PINNED])
        .ok()
        .filter(|pin| !pin.is_empty())
}

pub fn untouched(folder: &Path, name: &str) -> Result<(), String> {
    let status = ["--no-optional-locks", "status", "--porcelain"];
    let changed = !git::run(folder, &status)?.is_empty();
    let head = git::run(folder, &["rev-parse", "HEAD"])?;
    let committed = match git::run(folder, &["config", "--get", COMMIT]) {
        Ok(recorded) => head != recorded,
        Err(_) => head != git::run(folder, &["rev-parse", "@{upstream}"])?,
    };
    if changed || committed {
        return Err(unsaved(name));
    }
    Ok(())
}

pub fn unsaved(name: &str) -> String {
    format!("{name} has changes of yours that an update would lose; move them aside first")
}

fn update_shown(after: &Review, before: Result<Review, String>) -> String {
    match before {
        Ok(before) => shown(after, Some(&before)),
        Err(_) => format!(
            "The version you have can't be read, so nothing is marked new.\n{}",
            shown(after, None)
        ),
    }
}

fn code_changes(
    folder: &Path,
    old: &str,
    new: &str,
    answer: &mut Answer,
    out: &mut dyn Write,
) -> Result<(), String> {
    git::run(folder, &["fetch", "--quiet", "--depth", "1", "origin", new])?;
    let changed = git::run(folder, &["diff", "--stat", old, new])?;
    say(out, &format!("{changed}\n"))?;
    let Some(ask) = answer else {
        let folder = folder.display();
        return say(
            out,
            &format!("To read it all: git -C {folder} diff {old} {new}\n"),
        );
    };
    if ask("Read the whole code diff?") {
        let diff = git::output(folder, &["diff", old, new], &[])?;
        say(out, &String::from_utf8_lossy(&diff))?;
    }
    Ok(())
}

fn compared(url: &str, old: &str, new: &str) -> Option<String> {
    package::address(url).map(|repo| format!("{repo}/compare/{old}...{new}"))
}

fn version_in(folder: &Path) -> Option<String> {
    Some(package_of(&panel::wit_of(folder).ok()?)?.version)
}

pub fn update(args: &[String]) -> Result<ExitCode, String> {
    let paths = paths()?;
    if let Some(done) = update::of_a_download(&paths, args)? {
        return Ok(done);
    }
    let wanted = wanted(args)?;
    let mut ask = |question: &str| prompt::confirmed(question, false);
    let answer = prompt::answerable().then_some(&mut ask as _);
    let out = &mut std::io::stdout();
    Sources::usual(&paths).update(&wanted, answer, out, &mut |_| Ok(()))
}

impl Sources<'_> {
    pub fn update(
        &self,
        wanted: &Wanted,
        answer: Answer,
        out: &mut dyn Write,
        after_step: After<'_>,
    ) -> Result<ExitCode, String> {
        let paths = self.paths;
        let mut answer = answer.filter(|_| !wanted.json);
        let Wanted {
            what: name,
            yes,
            build,
            ..
        } = wanted;
        let folder = paths.your_extensions().join(name);
        let metadata = std::fs::symlink_metadata(&folder)
            .map_err(|_| format!("you have no extension named {name}"))?;
        if metadata.file_type().is_symlink() {
            return Err(format!("{name} is linked, so it changes when you build it"));
        }
        if let Some(stopped) = doctor::refused(paths, Needs::GIT) {
            return Ok(stopped);
        }
        let url = git::run(&folder, &["remote", "get-url", "origin"]).map_err(|_| {
            format!("{name} wasn't added from a git URL, so there's nothing to update it from")
        })?;
        let alone = updating::alone(&folder, name, self.wait, after_step)?;
        untouched(&folder, name)?;
        let now = git::run(&folder, &["rev-parse", "HEAD"])?;
        let had = version_in(&folder);
        let pin = pin_of(&folder);
        drop(alone);
        let rev = wanted.rev.as_deref().or(pin.as_deref());
        if let (Some(pin), None) = (&pin, &wanted.rev) {
            say(
                out,
                &format!("{name} is pinned at {pin}; pass --rev to move it\n"),
            )?;
        }
        let staged = Staged::of(paths, &url, rev, self.wait)?;
        let Staged {
            package, source, ..
        } = &staged;
        let (old, new) = (source::short(&now), source::short(&source.sha));
        if now == source.sha {
            say(out, &format!("{name} is up to date at {old}\n"))?;
            let current = Told {
                from: Some(&package.version),
                ..staged.told("current")
            };
            return wanted.done(&current, out);
        }
        if package.short != *name {
            return Err(format!("{url} now holds {}, not {name}", package.name));
        }
        prebuilt::as_expected(wanted.expect.as_deref(), name, &source.sha)?;
        let link = compared(&url, &now, &source.sha);
        let told = |result| Told {
            from: had.as_deref(),
            link: link.as_deref(),
            ..staged.told(result)
        };
        let run = format!("update {name}");
        say(out, &format!("{name} would go from {old} to {new}\n"))?;
        code_changes(&folder, &now, &source.sha, &mut answer, out)?;
        say(out, &source::shown(source))?;
        let question = format!("Build the update of {name}?");
        if !agrees(*yes || *build, &mut answer, &question) {
            return wanted.waits(&answer, &told("build"), &run, "build and update it", out);
        }
        if let Some(stopped) = doctor::refused(paths, Needs::to_build(&staged.folder)) {
            return Ok(stopped);
        }
        let after = self.built(&staged)?;
        (self.loads)(paths, &staged.folder, &staged.staging.compiled()).map_err(|reason| {
            format!(
                "{name} {} can't run in this Mozaic: {reason}",
                package.version
            )
        })?;
        let files = Built::of(&staged.folder)?;
        say(out, &update_shown(&after, reviewed(paths, &folder)))?;
        say(out, &tool_changes(paths, &folder, &staged.folder)?)?;
        say(out, &format!("from {url} at {new}\n"))?;
        if !agrees(*yes, &mut answer, &format!("Update {name}?")) {
            return wanted.waits(&answer, &told("update"), &run, "update it", out);
        }
        let alone = updating::alone(&folder, name, self.wait, after_step)?;
        untouched(&folder, name)?;
        if git::run(&folder, &["rev-parse", "HEAD"])? != now {
            return Err(staging::changed_meanwhile(name));
        }
        let seen = !yes && answer.is_some();
        let record = || {
            recorded(&folder, &url, &source.sha, rev)?;
            confirm_tools(paths, &folder, &package.name, seen, out)
        };
        alone.take_in(&source.sha, &files, record, after_step)?;
        write_extensions_workspace(paths).map_err(|error| format!("{error:#}"))?;
        say(
            out,
            &format!("updated {name} to {new}; Mozaic loads the new build within a few seconds\n"),
        )?;
        wanted.done(&told("updated"), out)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Removal<'a> {
    name: &'a str,
    yours: bool,
    forget: bool,
    yes: bool,
}

fn removal(args: &[String]) -> Result<Removal<'_>, String> {
    let mut found = Removal {
        name: "",
        yours: false,
        forget: false,
        yes: false,
    };
    for arg in args {
        match arg.as_str() {
            YOURS => found.yours = true,
            FORGET => found.forget = true,
            YES => found.yes = true,
            other if other.starts_with("--") => {
                return Err(format!("mozaic ext remove doesn't take {other}"));
            }
            _ if found.name.is_empty() => found.name = arg,
            _ => return Err(REMOVE.to_owned()),
        }
    }
    if found.name.is_empty() {
        return Err(REMOVE.to_owned());
    }
    Ok(found)
}

pub fn remove(args: &[String]) -> Result<ExitCode, String> {
    let Removal {
        name,
        yours,
        forget,
        yes,
    } = removal(args)?;
    let paths = paths()?;
    let found = sought(&paths, name, yours)?;
    let code = remove_found(&paths, name, &found, forget, |question, otherwise| {
        agreed(yes, question, otherwise)
    })?;
    if code == ExitCode::SUCCESS && matches!(found, Found::Yours(_)) {
        write_extensions_workspace(&paths).map_err(|error| format!("{error:#}"))?;
    }
    Ok(code)
}

fn sought(paths: &Paths, name: &str, yours: bool) -> Result<Found, String> {
    match staging::found(paths, name)? {
        Some(Found::Download(download)) if yours => Err(format!(
            "you have no folder of your own named {name}; {} is a download, so it stays",
            download.name
        )),
        found => found.ok_or_else(|| format!("you have no extension named {name}")),
    }
}

fn download_of(paths: &Paths, package: &str) -> Result<Option<Download>, String> {
    if installed::holding(&paths.builtins, package).is_some() {
        return Ok(None);
    }
    Ok(installed::downloads(paths)?
        .into_iter()
        .find(|download| download.name == package))
}

fn after_removing(paths: &Paths, name: &str, found: &Found) -> String {
    let stops = "Mozaic stops running it when it next starts";
    match found {
        Found::Download(Download { name, .. }) => {
            if let Some(fork) = installed::holding(&paths.your_extensions(), name) {
                format!("your fork in {} keeps running", fork.display())
            } else if installed::holding(&paths.builtins, name).is_some() {
                format!("the {name} that Mozaic ships keeps running")
            } else {
                stops.to_owned()
            }
        }
        Found::Yours(folder) => match package_in(folder).and_then(|own| under(paths, &own)) {
            Some(back) => back,
            None if crate::shipped::ships(paths, name) => {
                format!("the shipped {name} loads again within a few seconds")
            }
            None => stops.to_owned(),
        },
    }
}

fn under(paths: &Paths, own: &Package) -> Option<String> {
    let Download { folder, name } = download_of(paths, &own.name).ok()??;
    let theirs = package_in(&folder)?.version;
    let back = format!("the downloaded {name} {theirs} loads again within a few seconds");
    Some(if newer(&own.version, &theirs) {
        format!("{back}. {}", facts_unread(&own.version, &theirs))
    } else {
        back
    })
}

pub fn facts_unread(at: &str, by: &str) -> String {
    format!(
        "Facts it recorded at {at} can't be read by {by}, so it may stop until you update again."
    )
}

pub fn newer(version: &str, than: &str) -> bool {
    matches!(
        (Version::parse(version), Version::parse(than)),
        (Ok(version), Ok(than)) if version > than
    )
}

fn forgettable(paths: &Paths, found: &Found) -> Result<forget::Plan, String> {
    let plan = forget::plan(paths, found.folder())?;
    let shares = match found {
        Found::Download(_) => installed::holding(&paths.your_extensions(), &plan.package)
            .map(|fork| {
                format!(
                    "your fork in {} uses the same data; remove it first",
                    fork.display()
                )
            }),
        Found::Yours(_) => download_of(paths, &plan.package)?.map(|Download { name, .. }| {
            format!(
                "the downloaded {name} uses the same data; remove it first with mozaic ext remove {name}"
            )
        }),
    };
    shares.map_or(Ok(plan), Err)
}

fn remove_found(
    paths: &Paths,
    name: &str,
    found: &Found,
    forget: bool,
    agree: impl FnOnce(&str, &str) -> bool,
) -> Result<ExitCode, String> {
    let folder = found.folder();
    let name = match found {
        Found::Download(download) => &download.name,
        Found::Yours(_) => name,
    };
    let after = after_removing(paths, name, found);
    let forgetting = forget.then(|| forgettable(paths, found)).transpose()?;
    if let Some(plan) = &forgetting {
        let whole = if *name == plan.package {
            String::new()
        } else {
            format!(" ({})", plan.package)
        };
        println!("Removing {name}{whole} will:");
        println!("  move its folder to the Trash: {}", folder.display());
        if matches!(found, Found::Download(_)) {
            println!("  delete its install record and the version before it");
        }
        for line in plan.lines() {
            println!("{line}");
        }
        if !agree(
            &format!("Remove {name} and move all of this to the Trash?"),
            &format!("Run mozaic ext remove {name} --forget --yes to do it."),
        ) {
            return Ok(ExitCode::from(1));
        }
    }
    match found {
        Found::Yours(folder) if folder.is_symlink() => {
            std::fs::remove_file(folder)
                .map_err(|error| format!("unlinking {}: {error}", folder.display()))?;
            println!("removed the link to {name}; {after}");
        }
        _ => {
            let into = match found {
                Found::Yours(folder) => mozaicd::trashed(paths, folder, name)?,
                Found::Download(download) => {
                    let _alone = staging::alone_with(&download.folder, staging::WAIT)?;
                    download.trash(paths)?
                }
            };
            println!("removed {name}: it's in the Trash as {into}, and {after}");
        }
    }
    if let Some(plan) = forgetting {
        for line in plan.apply(paths)? {
            println!("{line}");
        }
        println!("{}", forget::HISTORY_STAYS);
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads;

    #[test]
    fn an_engine_that_waits_is_named_for_the_command_that_reaches_it() {
        let named = |folder: &str| waiting(installed::named(Path::new(folder), "kim:git"), "lines");
        let yours = named("/c/extensions/git");
        assert!(yours.contains("mozaic ext tools git in"), "{yours}");
        let theirs = named("/d/installed/kim-git");
        assert!(theirs.contains("mozaic ext tools kim:git in"), "{theirs}");
    }

    #[test]
    fn a_repo_is_named_for_its_last_part() {
        assert_eq!(
            repo_name("https://github.com/someone/pr-watch.git"),
            "pr-watch"
        );
        assert_eq!(repo_name("git@github.com:someone/pr-watch"), "pr-watch");
        assert_eq!(repo_name("/Users/me/code/pr-watch/"), "pr-watch");
    }

    #[test]
    fn an_added_folder_records_where_it_came_from() {
        let folder = std::env::temp_dir().join(format!("mozaic-added-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        git::run(&folder, &["init", "--quiet"]).unwrap();
        marked_added(&folder, "https://github.com/someone/pr-watch").unwrap();
        let said = git::run(&folder, &["config", "--get", ADDED]).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(said, "https://github.com/someone/pr-watch");
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    fn found<'a>(what: &'a str, yes: bool, rev: Option<&'a str>) -> Given<'a> {
        Given {
            what,
            yes,
            build: false,
            rev,
        }
    }

    #[test]
    fn build_agrees_to_the_build_alone() {
        let list = args(&["url", "--build"]);
        let parsed = given(&list).unwrap();
        assert!(parsed.build && !parsed.yes);
    }

    #[test]
    fn yes_can_come_before_or_after_what_it_adds() {
        assert_eq!(given(&args(&["url"])).unwrap(), found("url", false, None));
        assert_eq!(
            given(&args(&["url", "--yes"])).unwrap(),
            found("url", true, None)
        );
        assert_eq!(
            given(&args(&["--yes", "url"])).unwrap(),
            found("url", true, None)
        );
        assert!(given(&args(&[])).is_err());
    }

    #[test]
    fn rev_pins_what_is_added_either_way_it_is_written() {
        assert_eq!(
            given(&args(&["url", "--rev", "v1.2"])).unwrap(),
            found("url", false, Some("v1.2"))
        );
        assert_eq!(
            given(&args(&["--rev=abc123", "url", "--yes"])).unwrap(),
            found("url", true, Some("abc123"))
        );
        assert!(given(&args(&["url", "--rev"])).is_err());
        assert!(given(&args(&["url", "--rev", "--yes"])).is_err());
        assert!(given(&args(&["url", "--other"])).is_err());
    }

    fn commit(folder: &Path, file: &str, text: &str) -> String {
        std::fs::write(folder.join(file), text).unwrap();
        git::run(folder, &["add", "--all"]).unwrap();
        git::run(
            folder,
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@localhost",
                "commit",
                "--quiet",
                "--message",
                text,
            ],
        )
        .unwrap();
        git::run(folder, &["rev-parse", "HEAD"]).unwrap()
    }

    #[test]
    fn a_clone_is_the_newest_commit_or_the_one_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let theirs = dir.path().join("theirs");
        std::fs::create_dir_all(&theirs).unwrap();
        git::run(&theirs, &["init", "--quiet"]).unwrap();
        let first = commit(&theirs, "a", "one");
        git::run(&theirs, &["tag", "v1"]).unwrap();
        let second = commit(&theirs, "a", "two");
        let url = theirs.display().to_string();
        let sha_at = |into: &str, rev: Option<&str>| {
            cloned(dir.path(), &url, into, rev)
                .map(|()| git::run(&dir.path().join(into), &["rev-parse", "HEAD"]).unwrap())
        };
        assert_eq!(sha_at("newest", None).unwrap(), second);
        assert_eq!(sha_at("by-sha", Some(&first)).unwrap(), first);
        assert_eq!(sha_at("by-tag", Some("v1")).unwrap(), first);
        let missing = sha_at("missing", Some("v9")).unwrap_err();
        assert!(missing.ends_with("has no commit or tag v9"), "{missing}");
    }

    #[test]
    fn what_was_added_remembers_its_commit_and_pin() {
        let dir = tempfile::tempdir().unwrap();
        git::run(dir.path(), &["init", "--quiet"]).unwrap();
        let sha = commit(dir.path(), "a", "one");
        recorded(dir.path(), "https://x/y", &sha, Some("v1")).unwrap();
        let config = |key: &str| git::run(dir.path(), &["config", "--get", key]).unwrap();
        assert_eq!(config(ADDED), "https://x/y");
        assert_eq!(config(COMMIT), sha);
        assert_eq!(config(PINNED), "v1");
        untouched(dir.path(), "y").unwrap();
        recorded(dir.path(), "https://x/y", &sha, None).unwrap();
        assert!(git::run(dir.path(), &["config", "--get", PINNED]).is_err());
        commit(dir.path(), "a", "two");
        assert!(untouched(dir.path(), "y").is_err());
    }

    #[test]
    fn a_pin_is_what_an_update_keeps_until_rev_moves_it() {
        let dir = tempfile::tempdir().unwrap();
        git::run(dir.path(), &["init", "--quiet"]).unwrap();
        let sha = commit(dir.path(), "a", "one");
        assert_eq!(pin_of(dir.path()), None);
        recorded(dir.path(), "https://x/y", &sha, Some("v1")).unwrap();
        assert_eq!(pin_of(dir.path()).as_deref(), Some("v1"));
        recorded(dir.path(), "https://x/y", &sha, Some("v2")).unwrap();
        assert_eq!(pin_of(dir.path()).as_deref(), Some("v2"));
        recorded(dir.path(), "https://x/y", &sha, None).unwrap();
        assert_eq!(pin_of(dir.path()), None);
    }

    #[test]
    fn an_update_shows_the_code_that_changed_between_two_commits() {
        let dir = tempfile::tempdir().unwrap();
        let theirs = dir.path().join("theirs");
        std::fs::create_dir_all(&theirs).unwrap();
        git::run(&theirs, &["init", "--quiet"]).unwrap();
        let first = commit(&theirs, "a", "one");
        let mine = dir.path().join("mine");
        cloned(
            dir.path(),
            &theirs.display().to_string(),
            &mine.display().to_string(),
            None,
        )
        .unwrap();
        let second = commit(&theirs, "a", "two");
        let mut out = Vec::new();
        code_changes(&mine, &first, &second, &mut None, &mut out).unwrap();
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("a | 2 +-"), "{said}");
        assert!(said.contains("To read it all: git -C"), "{said}");
        assert!(
            git::run(&mine, &["diff", "--stat", &first, &second])
                .unwrap()
                .contains("a | 2 +-")
        );
    }

    struct Home {
        dir: tempfile::TempDir,
        paths: Paths,
    }

    fn home() -> Home {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        let folder = paths.your_extensions().join("pr-watch");
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        std::fs::write(
            folder.join("wit/pr-watch.wit"),
            "package acme:pr-watch@0.1.0;\n",
        )
        .unwrap();
        for kept in [
            paths.extension_data("acme:pr-watch"),
            paths.extension_cache("acme:pr-watch"),
            paths.extension_cache("acme:other"),
        ] {
            std::fs::create_dir_all(&kept).unwrap();
            std::fs::write(kept.join("note"), "x").unwrap();
        }
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(
            paths.settings(),
            "# mine\n[terminal]\nkeep-prompt-eol-mark = true\n\n[extensions.\"acme:pr-watch\"]\nlimit = 3\n\n[extensions.\"acme:other\"]\nlimit = 5 # five\n",
        )
        .unwrap();
        Home { dir, paths }
    }

    fn trash(home: &Home) -> Vec<String> {
        std::fs::read_dir(home.dir.path().join(".Trash"))
            .map(|entries| {
                entries
                    .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn always(_: &str, _: &str) -> bool {
        true
    }

    #[test]
    fn remove_takes_forget_and_yes_in_either_order() {
        assert_eq!(
            removal(&args(&["--yes", "pr-watch", "--forget"])).unwrap(),
            Removal {
                yours: false,
                name: "pr-watch",
                forget: true,
                yes: true
            }
        );
        assert!(removal(&args(&["tally", "--yours"])).unwrap().yours);
        assert!(removal(&args(&["--forget"])).is_err());
        assert!(removal(&args(&["a", "b"])).is_err());
        assert!(removal(&args(&["a", "--other"])).is_err());
    }

    #[test]
    fn plain_remove_leaves_data_cache_and_settings() {
        let home = home();
        remove_in(&home.paths, "pr-watch", false, |_, _| panic!("no question")).unwrap();
        assert_eq!(trash(&home), ["pr-watch"]);
        assert!(home.paths.extension_data("acme:pr-watch").exists());
        assert!(home.paths.extension_cache("acme:pr-watch").exists());
        assert!(
            std::fs::read_to_string(home.paths.settings())
                .unwrap()
                .contains("acme:pr-watch")
        );
    }

    #[test]
    fn forget_lists_what_it_will_remove_with_paths() {
        let home = home();
        let folder = home.paths.your_extensions().join("pr-watch");
        let plan = forget::plan(&home.paths, &folder).unwrap();
        let lines = plan.lines().join("\n");
        assert_eq!(plan.package, "acme:pr-watch");
        assert!(
            lines.contains(
                &home
                    .paths
                    .extension_data("acme:pr-watch")
                    .display()
                    .to_string()
            )
        );
        assert!(
            lines.contains(
                &home
                    .paths
                    .extension_cache("acme:pr-watch")
                    .display()
                    .to_string()
            )
        );
        assert!(lines.contains("settings.toml"));
        assert!(!lines.contains("acme-other"));
    }

    #[test]
    fn forget_trashes_the_cache_and_data_and_keeps_other_settings() {
        let home = home();
        remove_in(&home.paths, "pr-watch", true, always).unwrap();
        assert!(!home.paths.extension_data("acme:pr-watch").exists());
        assert!(!home.paths.extension_cache("acme:pr-watch").exists());
        assert!(home.paths.extension_cache("acme:other").exists());
        let settings = std::fs::read_to_string(home.paths.settings()).unwrap();
        assert_eq!(
            settings,
            "# mine\n[terminal]\nkeep-prompt-eol-mark = true\n\n[extensions.\"acme:other\"]\nlimit = 5 # five\n"
        );
        let trashed = trash(&home);
        assert!(trashed.contains(&"pr-watch".to_owned()));
        assert!(trashed.contains(&"settings.toml".to_owned()));
        assert_eq!(trashed.len(), 4);
    }

    #[test]
    fn forget_that_is_declined_changes_nothing() {
        let home = home();
        let mut asked = Vec::new();
        let code = remove_in(&home.paths, "pr-watch", true, |question, otherwise| {
            asked.push((question.to_owned(), otherwise.to_owned()));
            false
        })
        .unwrap();
        assert_eq!(code, ExitCode::from(1));
        assert_eq!(
            asked,
            [(
                "Remove pr-watch and move all of this to the Trash?".to_owned(),
                "Run mozaic ext remove pr-watch --forget --yes to do it.".to_owned()
            )]
        );
        assert!(trash(&home).is_empty());
        assert!(home.paths.your_extensions().join("pr-watch").exists());
        assert!(home.paths.extension_cache("acme:pr-watch").exists());
    }

    fn remove_in(
        paths: &Paths,
        name: &str,
        forget: bool,
        agree: impl FnOnce(&str, &str) -> bool,
    ) -> Result<ExitCode, String> {
        remove_found(paths, name, &sought(paths, name, false)?, forget, agree)
    }

    fn after(home: &Home, name: &str) -> String {
        after_removing(
            &home.paths,
            name,
            &sought(&home.paths, name, false).unwrap(),
        )
    }

    #[test]
    fn removing_a_download_moves_it_to_the_trash_and_drops_its_record() {
        let home = home();
        let folder = downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        let data = home.paths.extension_data("kim:queue");
        std::fs::create_dir_all(&data).unwrap();
        assert_eq!(
            after(&home, "queue"),
            "Mozaic stops running it when it next starts"
        );
        remove_in(&home.paths, "queue", false, |_, _| panic!("no question")).unwrap();
        assert_eq!(trash(&home), ["kim-queue"]);
        assert!(!folder.exists());
        assert!(
            !home
                .paths
                .installed()
                .join(".records/kim-queue.json")
                .exists()
        );
        assert!(data.exists());
    }

    #[test]
    fn a_removal_of_only_yours_never_reaches_a_download_with_that_name() {
        let home = home();
        let download = downloads::installed(&home.paths.data, "kim:tally", "0.3.0");
        for name in ["tally", "kim-tally", "kim:tally"] {
            assert_eq!(
                sought(&home.paths, name, true).unwrap_err(),
                format!(
                    "you have no folder of your own named {name}; kim:tally is a download, so it stays"
                )
            );
        }
        assert_eq!(
            sought(&home.paths, "nothing", true).unwrap_err(),
            "you have no extension named nothing"
        );
        let mine = home.paths.your_extensions().join("tally");
        downloads::holding(&mine, "me:tally", "0.1.0");
        assert_eq!(
            sought(&home.paths, "tally", true),
            Ok(Found::Yours(mine.clone()))
        );
        assert!(download.is_dir());
    }

    #[test]
    fn removing_a_download_waits_for_another_command_to_finish_changing_downloads() {
        let home = home();
        let folder = downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        downloads::waits_its_turn(&home.paths.data, || {
            remove_in(&home.paths, "queue", false, |_, _| true).unwrap();
        });
        assert!(!folder.exists());
    }

    #[test]
    fn what_is_downloaded_already_isnt_added_from_source() {
        let home = home();
        downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        assert_eq!(
            refuse_downloaded(&home.paths, "kim:queue").unwrap_err(),
            "kim:queue is installed already; mozaic ext update kim:queue takes in its changes"
        );
        assert_eq!(refuse_downloaded(&home.paths, "me:queue"), Ok(()));
    }

    #[test]
    fn removing_a_download_under_a_fork_or_a_shipped_extension_says_what_keeps_running() {
        let home = home();
        downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        let shipped = home.paths.builtins.join("queue");
        downloads::holding(&shipped, "kim:queue", "0.5.0");
        assert_eq!(
            after(&home, "kim:queue"),
            "the kim:queue that Mozaic ships keeps running"
        );
        std::fs::remove_dir_all(shipped).unwrap();
        let fork = home.paths.your_extensions().join("queue");
        downloads::holding(&fork, "kim:queue", "0.4.0");
        assert_eq!(
            after(&home, "kim:queue"),
            format!("your fork in {} keeps running", fork.display())
        );
        remove_in(&home.paths, "kim:queue", false, always).unwrap();
        assert!(fork.is_dir());
        assert_eq!(trash(&home), ["kim-queue"]);
    }

    #[test]
    fn removing_a_fork_says_its_download_loads_again_and_when_that_is_older() {
        let home = home();
        let fork = home.paths.your_extensions().join("queue");
        let theirs = downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        let back = "the downloaded kim:queue 0.3.0 loads again within a few seconds";
        for version in ["0.3.0", "0.2.9"] {
            downloads::holding(&fork, "kim:queue", version);
            assert_eq!(after(&home, "queue"), back, "{version}");
        }
        for version in ["0.3.1", "0.10.0"] {
            downloads::holding(&fork, "kim:queue", version);
            assert_eq!(
                after(&home, "queue"),
                format!(
                    "{back}. Facts it recorded at {version} can't be read by 0.3.0, so it may stop until you update again."
                )
            );
        }
        downloads::holding(
            &home.paths.sdk.join("extensions/queue"),
            "mozaic:queue",
            "1.0.0",
        );
        assert!(after(&home, "queue").starts_with(back));
        remove_in(&home.paths, "queue", false, always).unwrap();
        assert!(theirs.is_dir());
        assert_eq!(trash(&home), ["queue"]);
        assert!(!after(&home, "pr-watch").contains("download"));
    }

    #[test]
    fn removing_a_linked_fork_takes_only_the_link_and_its_download_loads_again() {
        let home = home();
        let source = downloads::holding(&home.dir.path().join("src/queue"), "kim:queue", "0.3.0");
        let link = home.paths.your_extensions().join("queue");
        std::os::unix::fs::symlink(&source, &link).unwrap();
        let theirs = downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        assert_eq!(
            after(&home, "queue"),
            "the downloaded kim:queue 0.3.0 loads again within a few seconds"
        );
        remove_in(&home.paths, "queue", false, always).unwrap();
        assert!(std::fs::symlink_metadata(link).is_err());
        assert!(source.join("mozaic.toml").is_file());
        assert!(theirs.is_dir());
        assert!(!home.dir.path().join(".Trash").exists());
    }

    #[test]
    fn a_download_mozaic_ships_now_doesnt_come_back_when_your_copy_goes() {
        let home = home();
        downloads::holding(&home.paths.builtins.join("queue"), "kim:queue", "0.5.0");
        let source = home.paths.sdk.join("extensions/queue");
        downloads::holding(&source, "kim:queue", "0.5.0");
        downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        let yours = home.paths.your_extensions().join("queue");
        downloads::holding(&yours, "kim:queue", "0.5.0");
        assert_eq!(
            after(&home, "queue"),
            "the shipped queue loads again within a few seconds"
        );
        remove_in(&home.paths, "queue", true, always).unwrap();
        assert_eq!(trash(&home), ["queue"]);
    }

    #[test]
    fn forget_refuses_while_a_fork_and_its_download_share_their_data() {
        let home = home();
        let fork = home.paths.your_extensions().join("queue");
        downloads::holding(&fork, "kim:queue", "0.3.0");
        downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        let data = home.paths.extension_data("kim:queue");
        std::fs::create_dir_all(&data).unwrap();
        let before = downloads::snapshot(home.dir.path());
        assert_eq!(
            remove_in(&home.paths, "kim:queue", true, always).unwrap_err(),
            format!(
                "your fork in {} uses the same data; remove it first",
                fork.display()
            )
        );
        assert_eq!(
            remove_in(&home.paths, "queue", true, always).unwrap_err(),
            "the downloaded kim:queue uses the same data; remove it first with mozaic ext remove kim:queue"
        );
        assert_eq!(downloads::snapshot(home.dir.path()), before);
        remove_in(&home.paths, "queue", false, always).unwrap();
        let mut asked = Vec::new();
        remove_in(&home.paths, "queue", true, |question, otherwise| {
            asked.push((question.to_owned(), otherwise.to_owned()));
            true
        })
        .unwrap();
        assert_eq!(
            asked,
            [(
                "Remove kim:queue and move all of this to the Trash?".to_owned(),
                "Run mozaic ext remove kim:queue --forget --yes to do it.".to_owned()
            )]
        );
        assert!(!data.exists());
    }

    #[test]
    fn forgetting_a_download_keeps_its_folder_data_and_cache_apart_in_the_trash() {
        let home = home();
        let theirs = downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        let folders = [
            theirs,
            home.paths.extension_data("kim:queue"),
            home.paths.extension_cache("kim:queue"),
            home.paths.your_presets("kim:queue"),
        ];
        for (at, folder) in folders.iter().enumerate() {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join(format!("note-{at}")), "x").unwrap();
        }
        remove_in(&home.paths, "kim:queue", true, always).unwrap();
        let trashed = trash(&home);
        assert_eq!(trashed.len(), folders.len(), "{trashed:?}");
        for (at, folder) in folders.iter().enumerate() {
            let note = format!("note-{at}");
            assert!(!folder.exists());
            assert!(trashed.iter().any(|name| {
                home.dir
                    .path()
                    .join(".Trash")
                    .join(name)
                    .join(&note)
                    .is_file()
            }));
        }
    }

    #[test]
    fn a_downloads_tools_are_shown_by_its_whole_name_and_only_what_was_added_has_any() {
        let home = home();
        let theirs = downloads::installed(&home.paths.data, "kim:pr-watch", "0.3.0");
        assert_eq!(
            pinned_by(&home.paths, "kim:pr-watch"),
            Ok((theirs, "kim:pr-watch".to_owned()))
        );
        for name in ["pr-watch", "nothing"] {
            assert_eq!(
                pinned_by(&home.paths, name),
                Err(format!(
                    "{name} isn't an extension you added from a git URL, so its tools aren't pinned"
                ))
            );
        }
    }

    #[test]
    fn yes_answers_the_question_without_a_terminal() {
        assert!(agreed(true, "Remove?", "Run it with --yes."));
    }

    #[test]
    fn removing_an_extension_you_dont_have_says_so() {
        let home = home();
        let said = remove_in(&home.paths, "nothing", true, always).unwrap_err();
        assert_eq!(said, "you have no extension named nothing");
    }

    fn looking(folder: &Path, wit: &str) {
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        std::fs::write(folder.join("wit/queue.wit"), wit).unwrap();
        std::fs::write(
            folder.join("mozaic.toml"),
            "[[tool]]\nfunction = \"look\"\n",
        )
        .unwrap();
    }

    #[test]
    fn an_update_of_a_version_that_cant_be_read_marks_nothing_new_and_every_tool_new() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        std::fs::create_dir_all(paths.sdk.join("wit")).unwrap();
        let (mine, staged) = (dir.path().join("mine"), dir.path().join("staged"));
        let good = "package acme:queue@0.2.0;\n\ninterface requests {\n  /// Looks.\n  look: func() -> result<_, string>;\n}\n";
        looking(&mine, "package acme:queue@0.1.0;\n\ninterface {");
        looking(&staged, good);
        let after = reviewed(&paths, &staged).unwrap();
        let said = update_shown(&after, reviewed(&paths, &mine));
        assert!(
            said.starts_with(
                "The version you have can't be read, so nothing is marked new.\nacme:queue 0.2.0\n"
            ),
            "{said}"
        );
        assert!(!said.contains("new: "), "{said}");
        let marked = update_shown(&after, Ok(Review::default()));
        assert!(marked.contains("  new: a tool"), "{marked}");

        let tools = |said: &str| said.lines().next().map(str::to_owned);
        let new = Some("The tool look is new".to_owned());
        assert_eq!(tools(&tool_changes(&paths, &mine, &staged).unwrap()), new);
        git::run(&mine, &["init", "--quiet"]).unwrap();
        git::run(&mine, &["config", pins::PINNED, "0000"]).unwrap();
        assert_eq!(tools(&tool_changes(&paths, &mine, &staged).unwrap()), new);
        pins::pin(&mine, &defined(&paths, &staged).unwrap()).unwrap();
        assert_eq!(tool_changes(&paths, &mine, &staged).unwrap(), "");
    }
}

#[cfg(test)]
#[path = "share_tests.rs"]
mod source_tests;
