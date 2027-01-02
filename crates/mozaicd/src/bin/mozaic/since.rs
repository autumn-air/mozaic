use std::path::Path;

use crate::bump::committed;
use crate::{git, panel};

pub const SINCE: &str = "--since";

pub enum Against {
    LastCommit,
    Ref { named: String, commit: String },
}

impl Against {
    pub fn named(folder: &Path, named: &str) -> Result<Self, String> {
        if !folder.is_dir() {
            return Err(format!("{} isn't a folder", folder.display()));
        }
        git::run(folder, &["rev-parse", "--git-dir"])
            .map_err(|error| format!("{SINCE} needs a git repository: {error}"))?;
        let wanted = format!("{named}^{{commit}}");
        let found = git::run(folder, &["rev-parse", "--verify", "--quiet", &wanted]);
        match found {
            Ok(commit) if !named.starts_with(['-', '^']) => Ok(Against::Ref {
                named: named.to_owned(),
                commit,
            }),
            _ => Err(format!(
                "`{named}` isn't a commit, tag or branch git knows in {}",
                folder.display()
            )),
        }
    }
}

pub fn wit_at(folder: &Path, wit: &Path, commit: &str) -> Result<Option<String>, String> {
    let inside = wit.strip_prefix(folder).unwrap_or(wit);
    if !listed(folder, commit, &[&inside.display().to_string()])?.is_empty() {
        return committed(folder, wit, commit).map(Some);
    }
    let others: Vec<String> = listed(folder, commit, &["wit/", panel::SOURCE])?
        .into_iter()
        .filter(|name| name.ends_with(".wit"))
        .collect();
    if others.is_empty() {
        return Ok(None);
    }
    Err(format!("its WIT was {} there", others.join(", ")))
}

fn listed(folder: &Path, commit: &str, paths: &[&str]) -> Result<Vec<String>, String> {
    let paths: Vec<String> = paths.iter().map(|path| format!("./{path}")).collect();
    let mut args = vec!["ls-tree", "-z", "--name-only", commit, "--"];
    args.extend(paths.iter().map(String::as_str));
    let names = git::output(folder, &args, &[])?;
    Ok(String::from_utf8_lossy(&names)
        .split_terminator('\0')
        .map(str::to_owned)
        .collect())
}
