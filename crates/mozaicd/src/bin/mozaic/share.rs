use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use mozaicd::{Paths, write_extensions_workspace, write_workspace_in};

use crate::bump::{Package, package_of, wit_dirs};
use crate::forget;
use crate::pins;
use crate::review::{Review, review, shown};
use crate::source::{self, Source};
use crate::updating::{self, After, Built};
use crate::{git, panel, prompt};

const YES: &str = "--yes";
const REV: &str = "--rev";
const BUILD: &str = "--build";
const FORGET: &str = "--forget";
pub const COMMIT: &str = "mozaic.commit";
pub const PINNED: &str = "mozaic.rev";
const STAGING: &str = "adding";
const HISTORY: &str = "history";
pub use mozaicd::ADDED;

struct Staged {
    folder: PathBuf,
}

impl Drop for Staged {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Given<'a> {
    pub what: &'a str,
    pub yes: bool,
    pub build: bool,
    pub rev: Option<&'a str>,
}

fn given(args: &[String]) -> Result<Given<'_>, String> {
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

fn paths() -> Result<Paths, String> {
    Paths::from_env().map_err(|error| format!("{error:#}"))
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

fn staged(
    paths: &Paths,
    url: &str,
    rev: Option<&str>,
) -> Result<(Staged, Package, Source), String> {
    let root = paths.cache.join(STAGING);
    let folder = root.join(repo_name(url));
    drop(std::fs::remove_dir_all(&folder));
    std::fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let into = folder.display().to_string();
    let staged = Staged {
        folder: folder.clone(),
    };
    cloned(&root, url, &into, rev)?;
    if !staged.folder.join("mozaic.toml").is_file() {
        return Err(format!(
            "{url} has no mozaic.toml at its root, so it isn't an extension"
        ));
    }
    let package = package_of(&panel::wit_of(&staged.folder)?)
        .ok_or_else(|| format!("{url}'s WIT has no versioned package line"))?;
    let source = source::inspect(&staged.folder, url, rev)?;
    Ok((staged, package, source))
}

fn built(
    paths: &Paths,
    staged: &Staged,
    build: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Review, String> {
    let root = paths.cache.join(STAGING);
    write_workspace_in(paths, &root).map_err(|error| format!("{error:#}"))?;
    build(&staged.folder)?;
    reviewed(paths, &staged.folder)
}

pub fn reviewed(paths: &Paths, folder: &Path) -> Result<Review, String> {
    let dirs = wit_dirs(paths)?;
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    review(folder, &dirs)
}

fn defined(paths: &Paths, folder: &Path) -> Result<pins::Definitions, String> {
    let dirs = wit_dirs(paths)?;
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    pins::definitions(folder, &dirs)
}

fn confirm_tools(paths: &Paths, folder: &Path, seen: bool) -> Result<(), String> {
    let definitions = defined(paths, folder).unwrap_or_else(|problem| {
        println!("your agent doesn't see these tools until you confirm them: {problem}");
        pins::Definitions::new()
    });
    pins::pin(folder, &kept_engines(folder, definitions, seen)?)
}

fn kept_engines(
    folder: &Path,
    now: pins::Definitions,
    seen: bool,
) -> Result<pins::Definitions, String> {
    if seen {
        return Ok(now);
    }
    let before = pins::pinned(folder).ok().flatten().unwrap_or_default();
    let kept = pins::seen(&before, now.clone());
    for language in now
        .keys()
        .filter(|key| !kept.contains_key(*key))
        .filter_map(|key| pins::engine(key))
    {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        println!(
            "scripts can't run on the {language} engine until you run mozaic ext tools {name} in a terminal of your own"
        );
    }
    Ok(kept)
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

pub fn tools(name: &str) -> Result<ExitCode, String> {
    let paths = paths()?;
    let folder = paths.your_extensions().join(name);
    if git::run(&folder, &["config", "--get", ADDED]).is_err() {
        return Err(format!(
            "{name} isn't an extension you added from a git URL, so its tools aren't pinned"
        ));
    }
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

fn rev_flag(rev: Option<&str>) -> String {
    rev.map_or_else(String::new, |rev| format!(" --rev {rev}"))
}

pub fn add(args: &[String]) -> Result<ExitCode, String> {
    let Given {
        what: url,
        yes,
        build,
        rev,
    } = given(args)?;
    let paths = paths()?;
    let (staged, package, source) = staged(&paths, url, rev)?;
    let name = package.short.clone();
    let folder = paths.your_extensions().join(&name);
    if std::fs::symlink_metadata(&folder).is_ok() {
        return Err(format!(
            "{name} is yours already; mozaic ext update {name} takes in its changes"
        ));
    }
    if shipped_package(&paths, &package.name)? {
        return Err(format!(
            "Mozaic ships {}; to change it, Customize it instead",
            package.name
        ));
    }
    print!("{}", source::shown(&source));
    if !agreed(
        yes || build,
        &format!("Build {name}?"),
        &format!(
            "Run mozaic ext add {url}{} --yes to build and add it.",
            rev_flag(rev)
        ),
    ) {
        return Ok(ExitCode::from(1));
    }
    let review = built(&paths, &staged, crate::build::build_unopened)?;
    print!("{}", shown(&review, None));
    println!("from {url} at {}", source::short(&source.sha));
    if !agreed(
        yes,
        &format!("Add {name}?"),
        &format!("Run mozaic ext add {url}{} --yes to add it.", rev_flag(rev)),
    ) {
        return Ok(ExitCode::from(1));
    }
    std::fs::create_dir_all(paths.your_extensions())
        .map_err(|error| format!("{}: {error}", paths.your_extensions().display()))?;
    std::fs::rename(&staged.folder, &folder)
        .map_err(|error| format!("moving {name} into {}: {error}", folder.display()))?;
    recorded(&folder, url, &source.sha, rev)?;
    confirm_tools(&paths, &folder, !yes && prompt::answerable())?;
    crate::reads::ask(&folder, &name, yes)?;
    write_extensions_workspace(&paths).map_err(|error| format!("{error:#}"))?;
    println!(
        "added {name} at {}; Mozaic loads it within a few seconds",
        source::short(&source.sha)
    );
    Ok(ExitCode::SUCCESS)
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

fn untouched(folder: &Path, name: &str) -> Result<(), String> {
    let changed = !git::run(folder, &["status", "--porcelain"])?.is_empty();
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

fn code_changes(folder: &Path, old: &str, new: &str, answerable: bool) -> Result<(), String> {
    git::run(folder, &["fetch", "--quiet", "--depth", "1", "origin", new])?;
    println!("{}", git::run(folder, &["diff", "--stat", old, new])?);
    if answerable {
        if prompt::confirmed("Read the whole code diff?", false) {
            let diff = git::output(folder, &["diff", old, new], &[])?;
            print!("{}", String::from_utf8_lossy(&diff));
        }
    } else {
        println!(
            "To read it all: git -C {} diff {old} {new}",
            folder.display()
        );
    }
    Ok(())
}

pub fn update(args: &[String]) -> Result<ExitCode, String> {
    update_in(
        &paths()?,
        &given(args)?,
        prompt::answerable(),
        updating::WAIT,
        crate::build::build_unopened,
        |question, otherwise| agreed(false, question, otherwise),
        &mut |_| Ok(()),
    )
}

pub fn update_in(
    paths: &Paths,
    given: &Given<'_>,
    answerable: bool,
    wait: Duration,
    build_in: impl FnOnce(&Path) -> Result<(), String>,
    mut agree: impl FnMut(&str, &str) -> bool,
    after_step: After<'_>,
) -> Result<ExitCode, String> {
    let &Given {
        what: name,
        yes,
        build,
        rev,
    } = given;
    let given_rev = rev;
    let folder = paths.your_extensions().join(name);
    let metadata = std::fs::symlink_metadata(&folder)
        .map_err(|_| format!("you have no extension named {name}"))?;
    if metadata.file_type().is_symlink() {
        return Err(format!("{name} is linked, so it changes when you build it"));
    }
    let url = git::run(&folder, &["remote", "get-url", "origin"]).map_err(|_| {
        format!("{name} wasn't added from a git URL, so there's nothing to update it from")
    })?;
    let alone = updating::alone(&folder, name, wait, after_step)?;
    untouched(&folder, name)?;
    let now = git::run(&folder, &["rev-parse", "HEAD"])?;
    let pin = pin_of(&folder);
    drop(alone);
    let rev = rev.or(pin.as_deref());
    if let (Some(pin), None) = (&pin, given_rev) {
        println!("{name} is pinned at {pin}; pass --rev to move it");
    }
    let (staged, package, source) = staged(paths, &url, rev)?;
    if now == source.sha {
        println!("{name} is up to date at {}", source::short(&now));
        return Ok(ExitCode::SUCCESS);
    }
    if package.short != name {
        return Err(format!("{url} now holds {}, not {name}", package.name));
    }
    println!(
        "{name} would go from {} to {}",
        source::short(&now),
        source::short(&source.sha)
    );
    code_changes(&folder, &now, &source.sha, answerable)?;
    print!("{}", source::shown(&source));
    let building = yes
        || build
        || agree(
            &format!("Build the update of {name}?"),
            &format!(
                "Run mozaic ext update {name}{} --yes to build and update it.",
                rev_flag(rev)
            ),
        );
    if !building {
        return Ok(ExitCode::from(1));
    }
    let after = built(paths, &staged, build_in)?;
    let files = Built::of(&staged.folder)?;
    print!("{}", update_shown(&after, reviewed(paths, &folder)));
    print!("{}", tool_changes(paths, &folder, &staged.folder)?);
    println!("from {url} at {}", source::short(&source.sha));
    let taking_in = yes
        || agree(
            &format!("Update {name}?"),
            &format!(
                "Run mozaic ext update {name}{} --yes to update it.",
                rev_flag(rev)
            ),
        );
    if !taking_in {
        return Ok(ExitCode::from(1));
    }
    let alone = updating::alone(&folder, name, wait, after_step)?;
    untouched(&folder, name)?;
    if git::run(&folder, &["rev-parse", "HEAD"])? != now {
        return Err(format!(
            "{name} changed while you were looking at it; run it again"
        ));
    }
    let record = || {
        recorded(&folder, &url, &source.sha, rev)?;
        confirm_tools(paths, &folder, !yes && answerable)
    };
    alone.take_in(&source.sha, &files, record, after_step)?;
    write_extensions_workspace(paths).map_err(|error| format!("{error:#}"))?;
    println!(
        "updated {name} to {}; Mozaic loads the new build within a few seconds",
        source::short(&source.sha)
    );
    Ok(ExitCode::SUCCESS)
}

#[derive(Debug, PartialEq, Eq)]
struct Removal<'a> {
    name: &'a str,
    forget: bool,
    yes: bool,
}

fn removal(args: &[String]) -> Result<Removal<'_>, String> {
    let mut found = Removal {
        name: "",
        forget: false,
        yes: false,
    };
    for arg in args {
        match arg.as_str() {
            FORGET => found.forget = true,
            YES => found.yes = true,
            other if other.starts_with("--") => {
                return Err(format!("mozaic ext remove doesn't take {other}"));
            }
            _ if found.name.is_empty() => found.name = arg,
            _ => return Err("usage: mozaic ext remove <name> [--forget] [--yes]".to_owned()),
        }
    }
    if found.name.is_empty() {
        return Err("usage: mozaic ext remove <name> [--forget] [--yes]".to_owned());
    }
    Ok(found)
}

pub fn remove(args: &[String]) -> Result<ExitCode, String> {
    let Removal { name, forget, yes } = removal(args)?;
    let paths = paths()?;
    let code = remove_in(&paths, name, forget, |question, otherwise| {
        agreed(yes, question, otherwise)
    })?;
    if code == ExitCode::SUCCESS {
        write_extensions_workspace(&paths).map_err(|error| format!("{error:#}"))?;
    }
    Ok(code)
}

fn remove_in(
    paths: &Paths,
    name: &str,
    forget: bool,
    agree: impl FnOnce(&str, &str) -> bool,
) -> Result<ExitCode, String> {
    let folder = paths.your_extensions().join(name);
    let metadata = std::fs::symlink_metadata(&folder)
        .map_err(|_| format!("you have no extension named {name}"))?;
    let shipped = paths
        .sdk
        .join("extensions")
        .join(name)
        .join("mozaic.toml")
        .is_file();
    let after = if shipped {
        format!("the shipped {name} loads again within a few seconds")
    } else {
        "Mozaic stops running it when it next starts".to_owned()
    };
    let forgetting = if forget {
        Some(forget::plan(paths, &folder)?)
    } else {
        None
    };
    if let Some(plan) = &forgetting {
        println!("Removing {name} ({}) will:", plan.package);
        println!("  move its folder to the Trash: {}", folder.display());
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
    if metadata.file_type().is_symlink() {
        std::fs::remove_file(&folder)
            .map_err(|error| format!("unlinking {}: {error}", folder.display()))?;
        println!("removed the link to {name}; {after}");
    } else {
        let into = mozaicd::trashed(paths, &folder, name)?;
        println!("removed {name}: it's in the Trash as {into}, and {after}");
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
        code_changes(&mine, &first, &second, false).unwrap();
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
                name: "pr-watch",
                forget: true,
                yes: true
            }
        );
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
