use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Paths;

pub fn trashed(paths: &Paths, copy: &Path, name: &str) -> Result<String, String> {
    let trash = paths.home.join(".Trash");
    std::fs::create_dir_all(&trash).map_err(|error| format!("{}: {error}", trash.display()))?;
    let into = unused(&trash, name);
    std::fs::rename(copy, &into)
        .map_err(|error| format!("moving {} to the Trash: {error}", copy.display()))?;
    Ok(into
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned())
}

fn unused(trash: &Path, name: &str) -> PathBuf {
    let plain = trash.join(name);
    if !plain.exists() {
        return plain;
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    (stamp..)
        .map(|stamp| trash.join(format!("{name} {stamp}")))
        .find(|stamped| !stamped.exists())
        .unwrap_or(plain)
}
