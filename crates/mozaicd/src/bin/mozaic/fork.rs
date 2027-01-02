use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use mozaicd::installed::{self, Download, Found, Record};
use mozaicd::{ADDED, BUILDING, Paths, short_name, write_extensions_workspace};
use serde::Serialize;

use crate::build::{crate_name, mark_building};
use crate::bump::{Package, package_in, package_of, read};
use crate::package::printable;
use crate::prebuilt::{Answer, Flags, JSON, say};
use crate::source::{self, short};
use crate::{build, doctor, git, panel, prompt, scaffold, shipped, staging, update};

const YES: &str = "--yes";
const FORKING: &str = "forking";
const FORKED: &str = "mozaic.forked";
const UPSTREAM: &str = "upstream";
const ORIGINAL: &str = "original";
const BRANCH: &str = "fork";
const GUIDE: &str = include_str!("forked.md");
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 60 * 60);
const TOOLS: [&str; 2] = ["cargo", "wasm-tools"];
const TRUST: &str = "Forking builds this on your Mac, which runs its build scripts.\nFrom then on Mozaic trusts it as your own code: its tools aren't held back when they change, and its labels are believed.\nThe download stays underneath. Updates to it don't change your fork.\n";

#[derive(Debug, PartialEq, Eq)]
struct Wanted {
    name: String,
    yes: bool,
    json: bool,
}

#[derive(Serialize)]
struct Told<'a> {
    name: &'a str,
    folder: &'a Path,
}

struct Building(PathBuf);

impl Drop for Building {
    fn drop(&mut self) {
        drop(std::fs::remove_file(self.0.join(BUILDING)));
    }
}

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let flags = Flags::of(args, &[YES, JSON], &[])?;
    match flags.others.as_slice() {
        [name] if !name.starts_with("--") => Ok(Wanted {
            name: name.clone(),
            yes: flags.given.contains(YES),
            json: flags.given.contains(JSON),
        }),
        _ => Err(crate::USAGE.to_owned()),
    }
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let wanted = wanted(args)?;
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let mut ask = |question: &str| prompt::confirmed(question, false);
    let asks = !wanted.yes && !wanted.json && prompt::answerable();
    let answer: Answer = if asks { Some(&mut ask) } else { None };
    fork_in(
        &paths,
        &wanted,
        || TOOLS.into_iter().try_for_each(there),
        |folder| build::build(folder, folder),
        answer,
        &mut std::io::stdout(),
    )
}

fn there(tool: &str) -> Result<(), String> {
    let ran = Command::new(tool)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| doctor::unran(tool, &error))?;
    if ran.success() {
        Ok(())
    } else {
        Err(doctor::unran(tool, &std::io::ErrorKind::NotFound.into()))
    }
}

fn fork_in(
    paths: &Paths,
    wanted: &Wanted,
    tools: impl FnOnce() -> Result<(), String>,
    build: impl FnOnce(&Path) -> Result<(), String>,
    mut answer: Answer,
    out: &mut dyn Write,
) -> Result<ExitCode, String> {
    let download = to_fork(paths, &wanted.name)?;
    let name = &download.name;
    let record = update::kept(&download, "forked")?;
    folder_for(paths, name)?;
    let temporary = temporary(paths)?;
    let clone = temporary.path().join(short_name(name));
    cloned(temporary.path(), &clone, &record)?;
    of_the_release(&clone, &record)?;
    if clone.join("Cargo.toml").is_file() || panel::is_panel(&clone) {
        tools()?;
    }
    crate_apart(paths, &clone, name)?;
    let source = source::inspect(&clone, &record.repo, None)?;
    say(out, &printable(&source::shown(&source)))?;
    say(out, TRUST)?;
    let agreed = wanted.yes
        || answer
            .as_mut()
            .is_some_and(|ask| ask(&format!("Fork {}?", short_name(name))));
    if !agreed {
        if answer.is_none() {
            say(
                out,
                &format!("Run mozaic ext fork {name} {YES} to do it.\n"),
            )?;
        }
        return Ok(ExitCode::from(1));
    }
    to_fork(paths, name)?;
    let folder = folder_for(paths, name)?;
    made_yours(paths, &clone, &record)?;
    let _building = placed(paths, &clone, &folder)?;
    let code = match build(&scaffold::resolved(&folder)?) {
        Ok(()) => {
            say(
                out,
                &format!(
                    "forked {name}: your copy is {}, and Mozaic loads it in place of the download within a few seconds\n",
                    folder.display()
                ),
            )?;
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("mozaic ext fork: {problem}");
            say(
                out,
                &format!(
                    "forked {name} into {}, but it didn't build, so the download keeps running until it does\n",
                    folder.display()
                ),
            )?;
            ExitCode::from(1)
        }
    };
    if wanted.json {
        let told = Told {
            name: &name_of(&folder),
            folder: &folder,
        };
        let told = serde_json::to_string(&told).map_err(|error| error.to_string())?;
        say(out, &format!("{told}\n"))?;
    }
    Ok(code)
}

fn to_fork(paths: &Paths, name: &str) -> Result<Download, String> {
    let (package, download) = match staging::found(paths, name)? {
        Some(Found::Yours(folder)) => return Err(yours(&folder)),
        Some(Found::Download(download)) => (download.name.clone(), Some(download)),
        None => (name.to_owned(), None),
    };
    if let Some(folder) = installed::holding(&paths.your_extensions(), &package) {
        return Err(yours(&folder));
    }
    if installed::holding(&paths.builtins, &package).is_some() {
        return Err(comes_with_mozaic(short_name(&package)));
    }
    download.ok_or_else(|| {
        let short = name.strip_prefix("mozaic:").unwrap_or(name);
        if shipped::ships(paths, short) {
            comes_with_mozaic(short)
        } else {
            format!("you have no extension named {name}")
        }
    })
}

fn comes_with_mozaic(name: &str) -> String {
    format!("{name} comes with Mozaic; mozaic ext customize {name} makes your copy")
}

fn yours(folder: &Path) -> String {
    let name = name_of(folder);
    let shown = folder.display();
    if git::run_outside_hooks(folder, &["config", "--get", ADDED]).is_ok() {
        format!(
            "{name} was added from its source, so you can change it in {shown}; an update won't take in the author's changes until you move yours aside"
        )
    } else {
        format!("{name} is yours already, in {shown}")
    }
}

fn name_of(folder: &Path) -> String {
    folder
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn folder_for(paths: &Paths, package: &str) -> Result<PathBuf, String> {
    let yours = paths.your_extensions();
    let short = short_name(package);
    let whole = format!("{}-fork", name_of(&installed::folder(paths, package)));
    [short, &whole]
        .into_iter()
        .filter(|name| !shipped::ships(paths, name))
        .map(|name| yours.join(name))
        .find(|folder| std::fs::symlink_metadata(folder).is_err())
        .ok_or_else(|| {
            format!(
                "your fork of {package} would go in {short} or {whole}, and both names are taken in {}; move one of them away first",
                yours.display()
            )
        })
}

fn temporary(paths: &Paths) -> Result<tempfile::TempDir, String> {
    let root = paths.cache.join(FORKING);
    let failed = |error: std::io::Error| format!("{}: {error}", root.display());
    std::fs::create_dir_all(&root).map_err(failed)?;
    clear_left_behind(&root);
    tempfile::tempdir_in(&root).map_err(failed)
}

fn clear_left_behind(root: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let age = entry
            .metadata()
            .and_then(|about| about.modified())
            .ok()
            .and_then(|changed| changed.elapsed().ok());
        if age.is_some_and(|age| age > LEFT_BEHIND) {
            drop(std::fs::remove_dir_all(entry.path()));
        }
    }
}

fn cloned(beside: &Path, clone: &Path, record: &Record) -> Result<(), String> {
    let Record {
        package,
        repo,
        commit,
        ..
    } = record;
    git::run_outside_hooks(
        beside,
        &[
            "clone",
            "--quiet",
            "--no-checkout",
            "--origin",
            UPSTREAM,
            "--",
            repo,
            &clone.display().to_string(),
        ],
    )
    .map_err(|why| format!("{repo} can't be cloned, so {package} can't be forked: {why}"))?;
    let git = |args: &[&str]| git::run_outside_hooks(clone, args);
    let held = format!("{commit}^{{commit}}");
    git(&["cat-file", "-e", &held]).map_err(|_| {
        format!(
            "commit {} isn't in {repo} any more, so it can't be forked",
            short(commit)
        )
    })?;
    let theirs = git(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
    git(&["checkout", "--quiet", "--detach", &held])?;
    if let Ok(theirs) = theirs {
        drop(git(&["branch", "--quiet", "-D", &theirs]));
    }
    git(&["branch", "--no-track", ORIGINAL])?;
    git(&["checkout", "--quiet", "--no-track", "-b", BRANCH]).map(drop)
}

fn held_in(clone: &Path) -> Option<Package> {
    if !clone.join("mozaic.toml").is_file() {
        return None;
    }
    if panel::is_panel(clone) {
        let made = panel::installed(&read(&clone.join(panel::SOURCE)).ok()?).ok()?;
        return package_of(&made.text);
    }
    package_in(clone)
}

fn of_the_release(clone: &Path, record: &Record) -> Result<(), String> {
    let commit = short(&record.commit);
    let holds = |what: &str| {
        format!("commit {commit} holds {what}, so the release wasn't built from it as it is")
    };
    let there = held_in(clone).ok_or_else(|| holds("no extension Mozaic can read"))?;
    let Record {
        package, version, ..
    } = record;
    for (there, yours) in [(&there.name, package), (&there.version, version)] {
        if there != yours {
            return Err(holds(&format!("{there}, not the {yours} you have")));
        }
    }
    Ok(())
}

fn crate_apart(paths: &Paths, clone: &Path, package: &str) -> Result<(), String> {
    let Some(name) = crate_name(clone) else {
        return Ok(());
    };
    let same = std::fs::read_dir(paths.your_extensions())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|folder| !folder.is_symlink())
        .find(|folder| crate_name(folder).is_some_and(|theirs| theirs == name));
    same.map_or(Ok(()), |folder| {
        Err(format!(
            "{package}'s crate is named {name}, as the one in {} is, and cargo builds neither while both are there; give yours another name in its Cargo.toml first",
            folder.display()
        ))
    })
}

fn made_yours(paths: &Paths, clone: &Path, record: &Record) -> Result<(), String> {
    git::run_outside_hooks(clone, &["config", FORKED, &record.repo])?;
    if panel::is_panel(clone) {
        panel::write_installed(clone)?;
    }
    let guide = GUIDE
        .replace("{package}", &record.package)
        .replace("{repo}", &record.repo)
        .replace("{version}", &record.version)
        + &scaffold::more(paths);
    let mut excluded = scaffold::built_files(clone);
    for (file, text) in scaffold::guides(&guide) {
        let path = clone.join(file);
        if std::fs::symlink_metadata(&path).is_err() {
            scaffold::write(&path, &text)?;
            excluded.push_str(&format!("/{file}\n"));
        }
    }
    let info = clone.join(".git/info");
    std::fs::create_dir_all(&info).map_err(|error| format!("{}: {error}", info.display()))?;
    scaffold::write(&info.join("exclude"), &excluded)
}

fn placed(paths: &Paths, clone: &Path, folder: &Path) -> Result<Building, String> {
    let yours = paths.your_extensions();
    std::fs::create_dir_all(&yours).map_err(|error| format!("{}: {error}", yours.display()))?;
    mark_building(clone)?;
    std::fs::rename(clone, folder)
        .map_err(|error| format!("moving the fork into {}: {error}", folder.display()))?;
    let building = Building(folder.to_owned());
    write_extensions_workspace(paths).map_err(|error| format!("{error:#}"))?;
    Ok(building)
}

#[cfg(test)]
#[path = "fork_tests.rs"]
mod tests;
