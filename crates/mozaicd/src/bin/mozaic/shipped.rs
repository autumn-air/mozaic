use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaicd::Paths;

use crate::{git, scaffold};

pub const BRANCH: &str = "shipped";
const HEAD: &str = "refs/heads/shipped";

pub fn source(paths: &Paths, name: &str) -> PathBuf {
    paths.sdk.join("extensions").join(name)
}

pub fn ships(paths: &Paths, name: &str) -> bool {
    source(paths, name).join("mozaic.toml").is_file()
}

pub fn newer(name: &str) -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    let base = crate::offer::shipped(&copy, name)?;
    take_in(&paths, &copy, name)?;
    let changes = git::output(&copy, &["diff", &base.base, BRANCH], &[])?;
    std::io::stdout()
        .write_all(&changes)
        .map_err(|error| format!("printing the changes: {error}"))?;
    Ok(ExitCode::SUCCESS)
}

pub fn tip_of(name: &str) -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    crate::offer::shipped(&copy, name)?;
    take_in(&paths, &copy, name)?;
    println!("{}", git::run(&copy, &["rev-parse", BRANCH])?);
    Ok(ExitCode::SUCCESS)
}

pub fn start(copy: &Path) -> Result<(), String> {
    git::run(copy, &["branch", BRANCH]).map(drop)
}

fn tip(copy: &Path) -> Result<String, String> {
    if let Ok(tip) = git::run(copy, &["rev-parse", "--verify", "--quiet", HEAD]) {
        return Ok(tip);
    }
    let roots = git::run(copy, &["rev-list", "--max-parents=0", "HEAD"])?;
    let root = roots.lines().last().unwrap_or_default().to_owned();
    git::run(copy, &["branch", BRANCH, &root])?;
    Ok(root)
}

fn tree_of(paths: &Paths, copy: &Path, source: &Path, name: &str) -> Result<String, String> {
    let staged = paths.cache.join("shipped").join(name);
    if staged.exists() {
        std::fs::remove_dir_all(&staged)
            .map_err(|error| format!("{}: {error}", staged.display()))?;
    }
    std::fs::create_dir_all(&staged).map_err(|error| format!("{}: {error}", staged.display()))?;
    scaffold::copy_tree(source, &staged, &str::to_owned)?;
    scaffold::ignore(&staged)?;
    let index = copy.join(".git/mozaic-shipped-index");
    drop(std::fs::remove_file(&index));
    let env = [("GIT_INDEX_FILE", index.as_path())];
    let work_tree = staged.display().to_string();
    let tree = git::output(copy, &["--work-tree", &work_tree, "add", "--all"], &env)
        .and_then(|_| git::output(copy, &["write-tree"], &env));
    drop(std::fs::remove_file(&index));
    drop(std::fs::remove_dir_all(&staged));
    Ok(String::from_utf8_lossy(&tree?).trim().to_owned())
}

pub fn take_in(paths: &Paths, copy: &Path, name: &str) -> Result<(), String> {
    let source = source(paths, name);
    if !ships(paths, name) {
        return Err(format!(
            "Mozaic no longer ships an extension named {name} (looked in {})",
            source.display()
        ));
    }
    let tip = tip(copy)?;
    let tree = tree_of(paths, copy, &source, name)?;
    if git::run(copy, &["rev-parse", &format!("{tip}^{{tree}}")])? == tree {
        return Ok(());
    }
    let from = git::run(&source, &["rev-parse", "HEAD"])
        .map(|revision| format!("\n\nFrom {} at {revision}", source.display()))
        .unwrap_or_default();
    let message = format!("Shipped {name}{from}");
    let commit = git::run(
        copy,
        &[
            "-c",
            "user.name=Mozaic",
            "-c",
            "user.email=mozaic@localhost",
            "commit-tree",
            &tree,
            "-p",
            &tip,
            "-m",
            &message,
        ],
    )?;
    git::run(copy, &["update-ref", HEAD, &commit]).map(drop)
}
