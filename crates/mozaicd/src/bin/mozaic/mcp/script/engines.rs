use std::path::PathBuf;

use mozaicd::short_name;

use crate::engines::{self, Row};
use crate::pins;

#[derive(Clone, Debug)]
pub struct Found {
    pub package: String,
    pub folder: PathBuf,
    pub added: bool,
}

#[derive(Clone, Debug)]
pub struct Declared {
    pub found: Found,
    pub row: Row,
}

impl Declared {
    pub fn said(&self) -> String {
        format!(
            "the {} engine from {}",
            self.row.language, self.found.package
        )
    }

    pub fn wasm(&self) -> Result<Vec<u8>, String> {
        let Found { folder, added, .. } = &self.found;
        let wasm = engines::read(folder, &self.row.file)
            .map_err(|why| format!("{} can't run: {why}", self.said()))?;
        let key = engines::key(&self.row.language);
        if *added && !pins::confirmed(folder, &key, &engines::defined(&self.row, Ok(&wasm))) {
            let name = short_name(&self.found.package);
            return Err(format!(
                "{} isn't confirmed, so nothing runs on it. The person can read it and confirm it with `mozaic ext tools {name}` in a terminal of their own",
                self.said()
            ));
        }
        Ok(wasm)
    }
}

pub fn declared(found: &[Found]) -> Vec<Declared> {
    found
        .iter()
        .flat_map(|found| {
            let manifest = std::fs::read_to_string(found.folder.join("mozaic.toml"))
                .ok()
                .and_then(|text| text.parse::<toml::Table>().ok())
                .unwrap_or_default();
            engines::rows(&manifest).into_iter().map(|row| Declared {
                found: found.clone(),
                row,
            })
        })
        .collect()
}

fn usable<'a>(declared: &'a [Declared], language: &str) -> Vec<(&'a Declared, Vec<u8>)> {
    declared
        .iter()
        .filter(|one| one.row.language == language)
        .filter_map(|one| Some((one, one.wasm().ok()?)))
        .collect()
}

pub fn offered(declared: &[Declared]) -> Vec<&Declared> {
    let mut languages: Vec<&str> = declared
        .iter()
        .map(|one| one.row.language.as_str())
        .collect();
    languages.sort_unstable();
    languages.dedup();
    languages
        .into_iter()
        .filter_map(|language| match usable(declared, language)[..] {
            [(one, _)] => Some(one),
            _ => None,
        })
        .collect()
}

pub fn pick<'a>(
    declared: &'a [Declared],
    language: &str,
) -> Result<(&'a Declared, Vec<u8>), String> {
    let mut found = usable(declared, language);
    if found.len() > 1 {
        let packages: Vec<&str> = found
            .iter()
            .map(|(one, _)| one.found.package.as_str())
            .collect();
        return Err(format!(
            "a script can't be run as {language}, as {} both offer it",
            packages.join(" and ")
        ));
    }
    if let Some(one) = found.pop() {
        return Ok(one);
    }
    let held = declared
        .iter()
        .filter(|one| one.row.language == language)
        .find_map(|one| one.wasm().err());
    Err(held.unwrap_or_else(|| unknown(declared, language)))
}

fn unknown(declared: &[Declared], language: &str) -> String {
    let mut languages = vec![engines::BUILT_IN];
    languages.extend(
        offered(declared)
            .iter()
            .map(|one| one.row.language.as_str()),
    );
    let now = match languages.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            format!("The languages now are {} and {last}", rest.join(", "))
        }
        _ => format!("The only language now is {}", engines::BUILT_IN),
    };
    format!("there's no script engine for {language}. {now}")
}

#[cfg(test)]
#[path = "engines_tests.rs"]
mod tests;
