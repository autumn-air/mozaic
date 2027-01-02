use std::collections::BTreeMap;
use std::path::{Component, Path};

use serde_json::json;
use sha2::{Digest, Sha256};

pub const TABLE: &str = "script-engine";
pub const BUILT_IN: &str = "javascript";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub language: String,
    pub file: String,
    pub description: String,
}

const MOST_BYTES: u64 = 64 << 20;
const RESERVED: [&str; 2] = [BUILT_IN, "js"];
const LONGEST_NAME: usize = 32;

pub fn named(language: &str) -> bool {
    language.starts_with(|first: char| first.is_ascii_lowercase())
        && language.len() <= LONGEST_NAME
        && language
            .chars()
            .all(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || one == '-')
}

pub fn reserved(language: &str) -> bool {
    RESERVED.contains(&language)
}

pub fn rows(manifest: &toml::Table) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for entry in manifest
        .get(TABLE)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let text = |key: &str| entry.get(key).and_then(toml::Value::as_str);
        let (Some(language), Some(file), Some(description)) =
            (text("language"), text("file"), text("description"))
        else {
            continue;
        };
        if !named(language) || reserved(language) || rows.iter().any(|row| row.language == language)
        {
            continue;
        }
        rows.push(Row {
            language: language.to_owned(),
            file: file.to_owned(),
            description: description.to_owned(),
        });
    }
    rows
}

pub fn rows_in(folder: &Path) -> Vec<Row> {
    std::fs::read_to_string(folder.join("mozaic.toml"))
        .ok()
        .and_then(|manifest| manifest.parse().ok())
        .map_or_else(Vec::new, |manifest| rows(&manifest))
}

pub fn read(folder: &Path, file: &str) -> Result<Vec<u8>, String> {
    let failed = |error: std::io::Error| format!("reading {file}: {error}");
    let outside = || format!("{file} isn't a file inside its extension's folder");
    let inside = Path::new(file)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    if !inside {
        return Err(outside());
    }
    let root = folder.canonicalize().map_err(failed)?;
    let found = root.join(file).canonicalize().map_err(failed)?;
    if !found.starts_with(&root) {
        return Err(outside());
    }
    let about = std::fs::metadata(&found).map_err(failed)?;
    if !about.is_file() {
        return Err(outside());
    }
    if about.len() > MOST_BYTES {
        return Err(format!(
            "{file} is over {} MB, more than an engine may be",
            MOST_BYTES >> 20
        ));
    }
    std::fs::read(&found).map_err(failed)
}

pub fn key(language: &str) -> String {
    format!("{TABLE} {language}")
}

pub fn defined(row: &Row, wasm: Result<&[u8], &str>) -> String {
    let file = match wasm {
        Ok(bytes) => format!("{:x}", Sha256::digest(bytes)),
        Err(why) => why.to_owned(),
    };
    let definition = json!({
        "language": row.language,
        "file": row.file,
        "description": row.description,
        "sha256": file,
    });
    format!("{definition:#}")
}

pub fn definitions(folder: &Path, manifest: &toml::Table) -> BTreeMap<String, String> {
    rows(manifest)
        .iter()
        .map(|row| {
            let wasm = read(folder, &row.file);
            let wasm = wasm.as_deref().map_err(String::as_str);
            (key(&row.language), defined(row, wasm))
        })
        .collect()
}

#[cfg(test)]
#[path = "engines_tests.rs"]
mod tests;
