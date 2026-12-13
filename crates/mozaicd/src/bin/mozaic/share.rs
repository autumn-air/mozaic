use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaicd::{Paths, write_extensions_workspace, write_workspace_in};

use crate::bump::{Package, package_of, package_wit, read, wit_dirs};
use crate::review::{Review, review, shown};
use crate::{git, prompt};

const YES: &str = "--yes";
const STAGING: &str = "adding";
const HISTORY: &str = "history";
pub const ADDED: &str = "mozaic.added";

struct Staged {
    folder: PathBuf,
}

impl Drop for Staged {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

fn given(args: &[String]) -> Result<(&str, bool), String> {
    match args {
        [what] => Ok((what, false)),
        [what, flag] | [flag, what] if flag == YES => Ok((what, true)),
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

fn staged(paths: &Paths, url: &str) -> Result<(Staged, Package), String> {
    let root = paths.cache.join(STAGING);
    let folder = root.join(repo_name(url));
    drop(std::fs::remove_dir_all(&folder));
    std::fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let into = folder.display().to_string();
    git::run(&root, &["clone", "--quiet", "--depth", "1", url, &into])?;
    let staged = Staged { folder };
    if !staged.folder.join("mozaic.toml").is_file() {
        return Err(format!(
            "{url} has no mozaic.toml at its root, so it isn't an extension"
        ));
    }
    let package = package_of(&read(&package_wit(&staged.folder)?)?)
        .ok_or_else(|| format!("{url}'s WIT has no versioned package line"))?;
    Ok((staged, package))
}

fn built(paths: &Paths, staged: &Staged) -> Result<Review, String> {
    let root = paths.cache.join(STAGING);
    write_workspace_in(paths, &root).map_err(|error| format!("{error:#}"))?;
    crate::build::build(&staged.folder, &staged.folder)?;
    reviewed(paths, &staged.folder)
}

fn reviewed(paths: &Paths, folder: &Path) -> Result<Review, String> {
    let dirs = wit_dirs(paths)?;
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    review(folder, &dirs)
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

fn agreed(yes: bool, question: &str, otherwise: &str) -> bool {
    if yes {
        return true;
    }
    if prompt::answerable() {
        return prompt::confirmed(question, false);
    }
    println!("{otherwise}");
    false
}

pub fn add(args: &[String]) -> Result<ExitCode, String> {
    let (url, yes) = given(args)?;
    let paths = paths()?;
    let (staged, package) = staged(&paths, url)?;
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
    let review = built(&paths, &staged)?;
    print!("{}", shown(&review, None));
    println!("from {url}");
    if !agreed(
        yes,
        &format!("Add {name}?"),
        &format!("Run mozaic ext add {url} --yes to add it."),
    ) {
        return Ok(ExitCode::from(1));
    }
    std::fs::create_dir_all(paths.your_extensions())
        .map_err(|error| format!("{}: {error}", paths.your_extensions().display()))?;
    std::fs::rename(&staged.folder, &folder)
        .map_err(|error| format!("moving {name} into {}: {error}", folder.display()))?;
    marked_added(&folder, url)?;
    write_extensions_workspace(&paths).map_err(|error| format!("{error:#}"))?;
    println!("added {name}; Mozaic loads it within a few seconds");
    Ok(ExitCode::SUCCESS)
}

fn marked_added(folder: &Path, url: &str) -> Result<(), String> {
    git::run(folder, &["config", ADDED, url]).map(drop)
}

fn untouched(folder: &Path, name: &str) -> Result<(), String> {
    let changed = !git::run(folder, &["status", "--porcelain"])?.is_empty();
    let committed = git::run(folder, &["rev-parse", "HEAD"])?
        != git::run(folder, &["rev-parse", "@{upstream}"])?;
    if changed || committed {
        return Err(format!(
            "{name} has changes of yours that an update would lose; move them aside first"
        ));
    }
    Ok(())
}

pub fn update(args: &[String]) -> Result<ExitCode, String> {
    let (name, yes) = given(args)?;
    let paths = paths()?;
    let folder = paths.your_extensions().join(name);
    let metadata = std::fs::symlink_metadata(&folder)
        .map_err(|_| format!("you have no extension named {name}"))?;
    if metadata.file_type().is_symlink() {
        return Err(format!("{name} is linked, so it changes when you build it"));
    }
    let url = git::run(&folder, &["remote", "get-url", "origin"]).map_err(|_| {
        format!("{name} wasn't added from a git URL, so there's nothing to update it from")
    })?;
    untouched(&folder, name)?;
    let (staged, package) = staged(&paths, &url)?;
    let now = git::run(&folder, &["rev-parse", "HEAD"])?;
    let newest = git::run(&staged.folder, &["rev-parse", "HEAD"])?;
    if now == newest {
        println!("{name} is up to date");
        return Ok(ExitCode::SUCCESS);
    }
    if package.short != name {
        return Err(format!("{url} now holds {}, not {name}", package.name));
    }
    let before = reviewed(&paths, &folder)?;
    let after = built(&paths, &staged)?;
    print!("{}", shown(&after, Some(&before)));
    println!("from {url}");
    if !agreed(
        yes,
        &format!("Update {name}?"),
        &format!("Run mozaic ext update {name} --yes to update it."),
    ) {
        return Ok(ExitCode::from(1));
    }
    git::run(&folder, &["fetch", "--quiet", "--depth", "1", "origin"])?;
    if git::run(&folder, &["rev-parse", "FETCH_HEAD"])? != newest {
        return Err(format!(
            "{url} changed again while you looked; run mozaic ext update {name} again"
        ));
    }
    git::run(&folder, &["reset", "--quiet", "--hard", &newest])?;
    crate::build::build(&folder, &folder)?;
    println!("updated {name}; Mozaic loads the new build within a few seconds");
    Ok(ExitCode::SUCCESS)
}

pub fn remove(name: &str) -> Result<ExitCode, String> {
    let paths = paths()?;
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
    if metadata.file_type().is_symlink() {
        std::fs::remove_file(&folder)
            .map_err(|error| format!("unlinking {}: {error}", folder.display()))?;
        println!("removed the link to {name}; {after}");
        return Ok(ExitCode::SUCCESS);
    }
    let into = mozaicd::trashed(&paths, &folder, name)?;
    write_extensions_workspace(&paths).map_err(|error| format!("{error:#}"))?;
    println!("removed {name}: it's in the Trash as {into}, and {after}");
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

    #[test]
    fn yes_can_come_before_or_after_what_it_adds() {
        let args = |list: &[&str]| list.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        assert_eq!(given(&args(&["url"])).unwrap(), ("url", false));
        assert_eq!(given(&args(&["url", "--yes"])).unwrap(), ("url", true));
        assert_eq!(given(&args(&["--yes", "url"])).unwrap(), ("url", true));
        assert!(given(&args(&[])).is_err());
    }
}
