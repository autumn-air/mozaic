use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaic_design::check;
use mozaic_ui::Block;
use mozaic_witgen::lints::{self, Repeated, StalePin, Unmet};
use mozaic_witgen::uses::{self, OutOfRange};
use mozaic_witgen::{Catalog, Entry, WitPackage};
use mozaicd::Paths;

use crate::build::{Location, Problem};
use crate::bump::{
    HEAD, Package, committed, next_version, package_of, package_wit, read, still_accepted,
    version_after, wit_dirs,
};
use crate::dependents::version;
use crate::engines;
use crate::since::{Against, SINCE, wit_at};

pub const DOCS: &str = "docs";
pub const HELD_RECORDS: &str = "held-records";
pub const BUMP: &str = "bump";
pub const UNCOMPARED: &str = "bump-uncompared";
pub const PINS: &str = "pins";
pub const RANGES: &str = "ranges";
pub const FOLD_TESTS: &str = "fold-tests";
pub const APPROVALS: &str = "approvals";
pub const PACKAGE_NAMES: &str = "package-names";
pub const TOOLS: &str = "tools";
pub const DESIGN: &str = "design";
pub const UI_DEFAULTS: &str = "ui-defaults";
pub const RISK: &str = "risk";
pub const ENGINES: &str = "engines";

const LAST_COMMIT: &str = "the last commit";
const RUN_BUMP: &str = "run mozaic ext bump";
const HISTORY: &str = "history";
const FIXTURES: &str = "fixtures";
const BLOCKS_FIXTURE: &str = ".blocks.json";
const MANIFEST: &str = "mozaic.toml";
const TESTS_START: &str = "#[cfg(test)]";
const NEAR_MISS: usize = 2;
const RISK_LEVELS: [&str; 4] = ["safe", "changes", "sends-out", "destroys"];

#[derive(Debug, PartialEq)]
pub struct Finding {
    pub lint: &'static str,
    pub message: String,
    pub at: Option<Location>,
}

impl fmt::Display for Finding {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(at) = &self.at {
            write!(out, "{}:{}:{}: ", at.file, at.line, at.column)?;
        }
        write!(out, "{} ({})", self.message, self.lint)
    }
}

impl From<Finding> for Problem {
    fn from(finding: Finding) -> Self {
        Problem {
            message: format!("{} ({})", finding.message, finding.lint),
            at: finding.at,
        }
    }
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let (folder, since) = match args {
        [] => (None, None),
        [flag, named] if flag == SINCE => (None, Some(named)),
        [folder] if folder != SINCE => (Some(folder), None),
        [folder, flag, named] if flag == SINCE => (Some(folder), Some(named)),
        _ => return Err(crate::USAGE.to_owned()),
    };
    let folder = match folder {
        Some(folder) => PathBuf::from(folder),
        None => std::env::current_dir().map_err(|error| format!("finding this folder: {error}"))?,
    };
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let against = match since {
        Some(named) => Against::named(&folder, named)?,
        None => Against::LastCommit,
    };
    let found = lint_against(&folder, &paths, &against)?;
    for finding in &found {
        println!("{finding}");
    }
    if found.is_empty() {
        println!("{} has nothing to fix", folder.display());
        return Ok(ExitCode::SUCCESS);
    }
    Ok(ExitCode::from(1))
}

pub fn lint(folder: &Path, paths: &Paths) -> Result<Vec<Finding>, String> {
    lint_against(folder, paths, &Against::LastCommit)
}

fn lint_against(folder: &Path, paths: &Paths, against: &Against) -> Result<Vec<Finding>, String> {
    let panel = crate::panel::is_panel(folder);
    let wit = if panel {
        folder.join(crate::panel::SOURCE)
    } else {
        package_wit(folder)?
    };
    let text = if panel {
        crate::panel::installed(&read(&wit)?)?.text
    } else {
        read(&wit)?
    };
    let dirs = wit_dirs(paths)?;
    let own = wit.parent().map(Path::to_path_buf);
    let beside: Vec<&Path> = dirs.iter().chain(&own).map(PathBuf::as_path).collect();
    let current = match WitPackage::load_text_beside(&wit, &text, &beside) {
        Ok(current) => Ok(current),
        Err(error) if error.is::<OutOfRange>() => Err(wit_error(error)),
        Err(error) => return Err(wit_error(error)),
    };
    let source = Source {
        path: &wit,
        text: &text,
    };
    let mut found = Vec::new();
    if let Ok(current) = &current {
        found.extend(undocumented(&source, current)?);
        found.extend(repeated(&source, current)?);
        if let Against::LastCommit = against {
            found.extend(unbumped(folder, &source, current, &beside)?);
        }
        found.extend(unoffered(folder, &source, current, paths)?);
        found.extend(risks(folder, current)?);
    }
    if let Against::Ref { named, commit } = against {
        let current = current.as_ref().map_err(String::as_str);
        found.extend(unbumped_since(
            folder, &source, current, &beside, named, commit,
        ));
    }
    let installed: Vec<&Path> = beside
        .iter()
        .copied()
        .filter(|dir| !dir.ends_with(HISTORY))
        .collect();
    found.extend(stale(&source, &installed)?);
    found.extend(unmet(&source, &installed)?);
    let code = Code::read(folder)?;
    found.extend(code.hand_built_envelopes());
    found.extend(code.approving_tests());
    let own = package_of(&text)
        .map(|package| package.name)
        .unwrap_or_default();
    let packages = lints::installed_packages(&installed).map_err(wit_error)?;
    found.extend(code.typed_package_names(&own, &packages, &crates(folder)?));
    found.extend(designed(folder)?);
    if !folder.starts_with(&paths.sdk) {
        found.extend(code.unfinished_ui_records(&ui_records(paths)));
    }
    Ok(found)
}

fn ui_records(paths: &Paths) -> Vec<String> {
    std::fs::read_to_string(paths.sdk.join("wit/ui.wit"))
        .map(|text| records_with_options(&text))
        .unwrap_or_default()
}

fn records_with_options(wit: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut open: Option<(String, bool)> = None;
    for line in wit.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("record ") {
            let name = rest.trim_end_matches('{').trim();
            open = Some((pascal(name), false));
        } else if line == "}" {
            if let Some((name, true)) = open.take() {
                found.push(name);
            }
            open = None;
        } else if let Some((_, optional)) = open.as_mut() {
            *optional |= !line.starts_with("///") && line.contains("option<");
        }
    }
    found
}

fn pascal(name: &str) -> String {
    name.split('-')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

fn unfinished_literals(text: &str, records: &[String]) -> Vec<(usize, usize, String)> {
    let mut found = Vec::new();
    for name in records {
        let needle = format!("{name} {{");
        for (at, _) in text.match_indices(&needle) {
            let before = text[..at].chars().next_back();
            let header = ["struct", "impl", "for"]
                .iter()
                .any(|word| text[..at].trim_end().ends_with(word));
            if header || before.is_some_and(|letter| letter.is_alphanumeric() || letter == '_') {
                continue;
            }
            let body_at = at + needle.len();
            let mut depth = 1;
            let mut end = None;
            for (offset, letter) in text[body_at..].char_indices() {
                match letter {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    end = Some(body_at + offset);
                    break;
                }
            }
            let Some(end) = end else {
                continue;
            };
            if text[body_at..end].contains("..") {
                continue;
            }
            let line = text[..at].matches('\n').count();
            let column = at - text[..at].rfind('\n').map_or(0, |newline| newline + 1);
            found.push((line, column, name.clone()));
        }
    }
    found.sort();
    found
}

fn fixtures(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = folder.join(FIXTURES);
    let Ok(listed) = std::fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut found: Vec<PathBuf> = listed
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()
        .map_err(|error| format!("{}: {error}", dir.display()))?;
    found.retain(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(BLOCKS_FIXTURE))
    });
    found.sort();
    Ok(found)
}

fn designed_fixture(file: &Path) -> Result<Vec<Finding>, String> {
    let text = read(file)?;
    let at = Location {
        file: file.display().to_string(),
        line: 1,
        column: 1,
    };
    let finding = |message: String| Finding {
        lint: DESIGN,
        message,
        at: Some(at.clone()),
    };
    let blocks: Vec<Block> = match serde_json::from_str(&text) {
        Ok(blocks) => blocks,
        Err(error) => {
            return Ok(vec![finding(format!(
                "this isn't a JSON list of blocks: {error}"
            ))]);
        }
    };
    Ok(check(&blocks)
        .into_iter()
        .map(|note| {
            finding(format!(
                "{}: {}",
                note.at(|index| format!("blocks[{index}]")),
                note.message
            ))
        })
        .collect())
}

fn designed(folder: &Path) -> Result<Vec<Finding>, String> {
    let mut found = Vec::new();
    for file in fixtures(folder)? {
        found.extend(designed_fixture(&file)?);
    }
    Ok(found)
}

struct Source<'a> {
    path: &'a Path,
    text: &'a str,
}

impl Source<'_> {
    fn finding(&self, lint: &'static str, message: String, needles: &[String]) -> Finding {
        Finding {
            lint,
            message,
            at: self.located(needles),
        }
    }

    fn located(&self, needles: &[String]) -> Option<Location> {
        self.text.lines().enumerate().find_map(|(index, line)| {
            let column = needles.iter().find_map(|needle| word_at(line, needle))?;
            Some(Location {
                file: self.path.display().to_string(),
                line: u32::try_from(index + 1).ok()?,
                column: u32::try_from(column + 1).ok()?,
            })
        })
    }

    fn changed(&self, type_name: &str, package: &Package, message: String) -> Finding {
        let mut needles = self.declared(type_name);
        needles.push(format!("package {}@", package.name));
        self.finding(BUMP, message, &needles)
    }

    fn declared(&self, type_name: &str) -> Vec<String> {
        match type_name.split_once('/') {
            Some((_, name)) => ["record", "variant", "enum"]
                .iter()
                .map(|kind| format!("{kind} {name} {{"))
                .chain([format!("{name}: func(")])
                .collect(),
            None => vec![format!("package {type_name}@")],
        }
    }
}

fn word_at(line: &str, needle: &str) -> Option<usize> {
    line.match_indices(needle).map(|(at, _)| at).find(|at| {
        !line[..*at].ends_with(|before: char| before.is_ascii_alphanumeric() || before == '-')
    })
}

fn wit_error(error: anyhow::Error) -> String {
    format!("{error:#}")
}

fn undocumented(source: &Source, current: &WitPackage) -> Result<Vec<Finding>, String> {
    Ok(lints::undocumented(current)
        .map_err(wit_error)?
        .into_iter()
        .map(|item| {
            let message =
                format!("`{item}` has no doc comment, so the Extensions page can't say what it is");
            source.finding(DOCS, message, &source.declared(&item))
        })
        .collect())
}

fn repeated(source: &Source, current: &WitPackage) -> Result<Vec<Finding>, String> {
    Ok(lints::repeated_records(current)
        .map_err(wit_error)?
        .into_iter()
        .map(|Repeated { fact, record }| {
            let message = format!(
                "`{fact}` repeats every field of `{record}`; hold it as `{record}: {record}` instead"
            );
            source.finding(HELD_RECORDS, message, &source.declared(&fact))
        })
        .collect())
}

fn unbumped(
    folder: &Path,
    source: &Source,
    current: &WitPackage,
    beside: &[&Path],
) -> Result<Option<Finding>, String> {
    let Some(head) = committed(folder, source.path, HEAD).ok().map(|head| {
        if crate::panel::is_panel(folder) {
            crate::panel::installed(&head).map_or(head, |made| made.text)
        } else {
            head
        }
    }) else {
        return Ok(None);
    };
    let Some(package) = package_of(source.text) else {
        return Ok(None);
    };
    let Some(published) = package_of(&head) else {
        return Ok(None);
    };
    let same = published.version == package.version;
    if same && (head == source.text || only_commit(folder))
        || !same && !still_accepted(&published.version, &package.version)
    {
        return Ok(None);
    }
    let old = match WitPackage::load_text_beside(source.path, &head, beside) {
        Ok(old) => old,
        Err(error) if !same || error.is::<OutOfRange>() => return Ok(None),
        Err(error) => return Err(wit_error(error)),
    };
    let Some(type_name) = changed_type(&old, current, same)? else {
        return Ok(None);
    };
    let message = if same {
        unbumped_message(&type_name, LAST_COMMIT, &package, RUN_BUMP)
    } else {
        let needed = next_version(&published.version)?;
        too_low_message(&type_name, LAST_COMMIT, &needed, &package.version, RUN_BUMP)
    };
    Ok(Some(source.changed(&type_name, &package, message)))
}

fn unbumped_since(
    folder: &Path,
    source: &Source,
    current: Result<&WitPackage, &str>,
    beside: &[&Path],
    named: &str,
    commit: &str,
) -> Option<Finding> {
    compared_since(folder, source, current, beside, named, commit).unwrap_or_else(|why| {
        let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
        let message = format!("couldn't compare this with {named}: {why}");
        Some(source.finding(UNCOMPARED, message, &["package ".to_owned()]))
    })
}

fn compared_since(
    folder: &Path,
    source: &Source,
    current: Result<&WitPackage, &str>,
    beside: &[&Path],
    named: &str,
    commit: &str,
) -> Result<Option<Finding>, String> {
    let panel = crate::panel::is_panel(folder);
    let Some(kept) = wit_at(folder, source.path, commit)? else {
        return Ok(None);
    };
    let kept = if panel {
        crate::panel::installed(&kept)?.text
    } else {
        kept
    };
    if kept == source.text {
        return Ok(None);
    }
    let package = package_of(source.text).ok_or("it has no versioned package line")?;
    let released = package_of(&kept).ok_or("it had no versioned package line there")?;
    if released.name != package.name {
        return Ok(None);
    }
    let same = released.version == package.version;
    if !same && !still_accepted(&released.version, &package.version) {
        return went_on(&released, &package).map(|()| None);
    }
    let old = WitPackage::load_text_beside(source.path, &kept, beside)
        .map_err(|error| format!("its WIT there doesn't load: {}", wit_error(error)))?;
    let current = current.map_err(|why| format!("its WIT doesn't load now: {why}"))?;
    let Some(type_name) = changed_type(&old, current, same)? else {
        return Ok(None);
    };
    let breaks = !same || changed_type(&old, current, false)?.is_some();
    let needed = version_after(&released.version, breaks)?;
    let remedy = if panel {
        format!(
            "a panel has no upcasters, so put it back and add something new beside it, or set the package line to {needed}"
        )
    } else {
        format!(
            "keep the WIT from {named} as wit/history/{}@{}.wit, set the package line to {needed}, then {RUN_BUMP} to add the upcasters",
            released.short, released.version
        )
    };
    let message = if same {
        unbumped_message(&type_name, named, &package, &remedy)
    } else {
        too_low_message(&type_name, named, &needed, &package.version, &remedy)
    };
    Ok(Some(source.changed(&type_name, &package, message)))
}

fn went_on(released: &Package, package: &Package) -> Result<(), String> {
    match (version(&released.version), version(&package.version)) {
        (Some(then), Some(now)) if now > then => Ok(()),
        _ => Err(format!(
            "{} was {} there and is {} now, which isn't a later version",
            package.name, released.version, package.version
        )),
    }
}

fn changed_type(
    old: &WitPackage,
    current: &WitPackage,
    same: bool,
) -> Result<Option<String>, String> {
    let changed = if same {
        lints::changed
    } else {
        lints::breaking
    };
    changed(old, current).map_err(wit_error)
}

fn only_commit(folder: &Path) -> bool {
    crate::git::run(folder, &["rev-list", "--count", "HEAD"]).is_ok_and(|count| count == "1")
}

fn unbumped_message(type_name: &str, since: &str, package: &Package, remedy: &str) -> String {
    format!(
        "`{type_name}` changed since {since}, but {} is still {}, so its events already in the log won't read; {remedy}",
        package.name, package.version
    )
}

fn too_low_message(
    type_name: &str,
    since: &str,
    needed: &str,
    version: &str,
    remedy: &str,
) -> String {
    format!("`{type_name}` changed since {since}, so this needs {needed}, not {version}; {remedy}")
}

fn unoffered(
    folder: &Path,
    source: &Source,
    current: &WitPackage,
    paths: &Paths,
) -> Result<Vec<Finding>, String> {
    if !folder.join(MANIFEST).is_file() || crate::panel::is_panel(folder) {
        return Ok(Vec::new());
    }
    let package = package_of(source.text)
        .map(|package| package.name)
        .unwrap_or_default();
    Ok(mozaicd::unoffered(folder, current, &paths.wit)
        .map_err(wit_error)?
        .into_iter()
        .map(|function| {
            let message = format!(
                "`{function}` isn't a [[tool]], named by another table, or in not-tools: offer it to Claude as a [[tool]] in {MANIFEST}, or list it in not-tools when Claude has no use for it"
            );
            source.finding(TOOLS, message, &source.declared(&format!("{package}/{function}")))
        })
        .collect())
}

fn risk_problems(manifest: &toml::Table, catalog: &Catalog, package: &str) -> Vec<String> {
    let rows = manifest
        .get("risk")
        .and_then(toml::Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut seen: Vec<&str> = Vec::new();
    let mut problems = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let number = index + 1;
        let text = |key: &str| row.get(key).and_then(toml::Value::as_str);
        if let Some(request) = text("request") {
            let offered = matches!(
                catalog.get(&format!("{package}/{request}")),
                Some(Entry::Request { .. })
            );
            if !offered {
                problems.push(format!(
                    "[[risk]] #{number}: `{request}` isn't a request in {package}'s WIT"
                ));
            } else if seen.contains(&request) {
                problems.push(format!(
                    "[[risk]] #{number}: `{request}` already has a [[risk]]; say its level once"
                ));
            }
            seen.push(request);
        }
        if let Some(level) = text("level")
            && !RISK_LEVELS.contains(&level)
        {
            problems.push(format!(
                "[[risk]] #{number}: `{level}` isn't a level; use {}",
                RISK_LEVELS.join(", ")
            ));
        }
    }
    problems
}

fn package_name_of(wit: &WitPackage) -> String {
    let name = &wit.resolve.packages[wit.package].name;
    format!("{}:{}", name.namespace, name.name)
}

fn risks(folder: &Path, current: &WitPackage) -> Result<Vec<Finding>, String> {
    let path = folder.join(MANIFEST);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(Vec::new());
    };
    let manifest: toml::Table =
        toml::from_str(&text).map_err(|error| format!("reading {}: {error}", path.display()))?;
    let catalog = Catalog::new(&current.resolve, current.package).map_err(wit_error)?;
    let package = package_name_of(current);
    let finding = |lint| {
        move |message| Finding {
            lint,
            message,
            at: None,
        }
    };
    Ok(risk_problems(&manifest, &catalog, &package)
        .into_iter()
        .map(finding(RISK))
        .chain(
            engine_problems(folder, &manifest)
                .into_iter()
                .map(finding(ENGINES)),
        )
        .collect())
}

fn engine_problems(folder: &Path, manifest: &toml::Table) -> Vec<String> {
    let rows = manifest
        .get(engines::TABLE)
        .and_then(toml::Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut seen: Vec<&str> = Vec::new();
    let mut problems = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let number = index + 1;
        let text = |key: &str| row.get(key).and_then(toml::Value::as_str);
        let mut found = |problem: String| {
            problems.push(format!("[[script-engine]] #{number}: {problem}"));
        };
        if let Some(language) = text("language") {
            if engines::reserved(language) {
                found(format!(
                    "`{language}` is Mozaic's own; give the language another name"
                ));
            } else if !engines::named(language) {
                found(format!(
                    "`{language}` isn't a language name; start with a lowercase letter and use lowercase letters, digits, and dashes, at most 32"
                ));
            } else if seen.contains(&language) {
                found(format!("`{language}` already has a [[script-engine]]"));
            }
            seen.push(language);
        }
        if let Some(file) = text("file")
            && let Err(why) = engines::read(folder, file)
        {
            found(why);
        }
    }
    problems
}

fn stale(source: &Source, installed: &[&Path]) -> Result<Vec<Finding>, String> {
    Ok(lints::stale_pins(source.path, installed)
        .map_err(wit_error)?
        .into_iter()
        .map(|StalePin { wanted, installed }| {
            let (package, version) = wanted.split_once('@').unwrap_or((&wanted, ""));
            let message = format!(
                "this pins `{wanted}`, but {package} {installed} is installed, so it won't load beside it; pin @{installed}"
            );
            let pins = |line: &&str| {
                line.contains(&format!("{package}/"))
                    && [".", ";"]
                        .iter()
                        .any(|end| line.contains(&format!("@{version}{end}")))
            };
            let pinned: Vec<String> = source
                .text
                .lines()
                .find(pins)
                .map(|line| line.trim().to_owned())
                .into_iter()
                .collect();
            source.finding(PINS, message, &pinned)
        })
        .collect())
}

fn unmet(source: &Source, installed: &[&Path]) -> Result<Vec<Finding>, String> {
    let unmet = lints::unmet_ranges(source.path, source.text, installed).map_err(wit_error)?;
    let Some(manifest) = uses::manifest_beside(source.path).filter(|_| !unmet.is_empty()) else {
        return Ok(Vec::new());
    };
    let text = read(&manifest)?;
    Ok(unmet
        .into_iter()
        .map(|each| Finding {
            lint: RANGES,
            at: uses::declared_at(&text, &each.out.package).and_then(|(line, column)| {
                Some(Location {
                    file: manifest.display().to_string(),
                    line: u32::try_from(line).ok()?,
                    column: u32::try_from(column).ok()?,
                })
            }),
            message: unmet_message(&each),
        })
        .collect())
}

fn unmet_message(Unmet { out, optional }: &Unmet) -> String {
    let OutOfRange {
        package,
        range,
        found,
    } = out;
    let says = format!("this says it works with `{package}` {range}");
    let Some(found) = found else {
        return format!("{says}, which isn't installed, so it's turned off");
    };
    let result = if *optional {
        "parts that use it may not work"
    } else {
        "it's turned off beside it"
    };
    format!(
        "{says}, but {found} is installed, so {result}; check it against {found}, then widen the range"
    )
}

struct RustFile {
    path: PathBuf,
    text: String,
}

impl RustFile {
    fn at(&self, index: usize, column: usize) -> Option<Location> {
        Some(Location {
            file: self.path.display().to_string(),
            line: u32::try_from(index + 1).ok()?,
            column: u32::try_from(column + 1).ok()?,
        })
    }

    fn outside_tests(&self) -> impl Iterator<Item = (usize, &str)> {
        self.text
            .lines()
            .enumerate()
            .take_while(|(_, line)| line.trim() != TESTS_START)
    }
}

struct Code {
    source: Vec<RustFile>,
    tests: Vec<RustFile>,
}

impl Code {
    fn read(folder: &Path) -> Result<Code, String> {
        Ok(Code {
            source: rust_files(&folder.join("src"))?,
            tests: rust_files(&folder.join("tests"))?,
        })
    }

    fn hand_built_envelopes(&self) -> Vec<Finding> {
        self.source
            .iter()
            .filter_map(|file| {
                let (index, column) = file
                    .text
                    .lines()
                    .enumerate()
                    .find_map(|(index, line)| Some((index, line.find("\"causedBy\"")?)))?;
                Some(Finding {
                    lint: FOLD_TESTS,
                    message: "this builds a fold test's events by hand; use mozaic_fold::folded!, which folds at the current version and upcasts older ones".to_owned(),
                    at: file.at(index, column),
                })
            })
            .collect()
    }

    fn unfinished_ui_records(&self, records: &[String]) -> Vec<Finding> {
        self.source
            .iter()
            .filter(|file| file.text.contains("mozaic_ui"))
            .flat_map(|file| {
                let shipped = file.text.split(TESTS_START).next().unwrap_or_default();
                unfinished_literals(shipped, records)
                    .into_iter()
                    .map(|(line, column, name)| Finding {
                        lint: UI_DEFAULTS,
                        message: format!(
                            "this builds a `{name}` without `..Default::default()`, so it stops compiling when mozaic:ui adds a field; end it with `..Default::default()`"
                        ),
                        at: file.at(line, column),
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn approving_tests(&self) -> Vec<Finding> {
        self.tests
            .iter()
            .flat_map(|file| {
                file.text.lines().enumerate().filter_map(|(index, line)| {
                    let column = line.find("chosen")?;
                    line[column..].contains("\"allow").then(|| Finding {
                        lint: APPROVALS,
                        message: "this test allows an agent's permission request; reject or cancel it, so a real agent never runs a tool".to_owned(),
                        at: file.at(index, column),
                    })
                })
            })
            .collect()
    }

    fn typed_package_names(
        &self,
        own: &str,
        installed: &[String],
        crates: &[String],
    ) -> Vec<Finding> {
        self.source
            .iter()
            .flat_map(|file| {
                file.outside_tests().flat_map(move |(index, line)| {
                    literals(line).filter_map(move |(column, literal)| {
                        Some(Finding {
                            lint: PACKAGE_NAMES,
                            message: typed_out(literal, own, installed, crates)?,
                            at: file.at(index, column),
                        })
                    })
                })
            })
            .collect()
    }
}

fn typed_out(literal: &str, own: &str, installed: &[String], crates: &[String]) -> Option<String> {
    let (namespace, name) = literal.split_once(':')?;
    let module = format!("{namespace}_{name}").replace('-', "_");
    if literal == own {
        return Some(format!(
            "`\"{literal}\"` is this extension's own package; use crate::{module}::PACKAGE"
        ));
    }
    if crates.contains(&format!("{namespace}-{name}")) {
        return Some(format!(
            "`\"{literal}\"` is typed out; use {module}::PACKAGE"
        ));
    }
    let meant = near_miss(literal, installed)?;
    Some(format!(
        "no installed package is named `{literal}`; use {meant}'s generated PACKAGE"
    ))
}

fn literals(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let quotes: Vec<usize> = line.match_indices('"').map(|(at, _)| at).collect();
    let (pairs, _) = quotes.as_chunks::<2>();
    pairs
        .iter()
        .map(|[open, close]| (*open, &line[open + 1..*close]))
        .filter(|(_, literal)| is_package_name(literal))
        .collect::<Vec<_>>()
        .into_iter()
}

fn is_package_name(literal: &str) -> bool {
    let word = |part: &str| {
        part.starts_with(|first: char| first.is_ascii_lowercase())
            && part
                .chars()
                .all(|each| each.is_ascii_lowercase() || each.is_ascii_digit() || each == '-')
    };
    literal
        .split_once(':')
        .is_some_and(|(namespace, name)| word(namespace) && word(name))
}

fn near_miss<'a>(literal: &str, installed: &'a [String]) -> Option<&'a str> {
    if installed.iter().any(|package| package == literal) {
        return None;
    }
    installed
        .iter()
        .find(|package| (1..=NEAR_MISS).contains(&distance(literal, package)))
        .map(String::as_str)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, left) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, right) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(left != *right));
            diagonal = above;
        }
    }
    row[b.len()]
}

fn rust_files(dir: &Path) -> Result<Vec<RustFile>, String> {
    let mut found = Vec::new();
    if !dir.is_dir() {
        return Ok(found);
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            found.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = read(&path)?;
            found.push(RustFile { path, text });
        }
    }
    Ok(found)
}

fn crates(folder: &Path) -> Result<Vec<String>, String> {
    let path = folder.join("Cargo.toml");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let manifest: toml::Table =
        toml::from_str(&read(&path)?).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(manifest
        .get("dependencies")
        .and_then(toml::Value::as_table)
        .map(|dependencies| dependencies.keys().cloned().collect())
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    fn extensions(parent: &Path) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(parent)
            .unwrap()
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|folder| folder.join("mozaic.toml").is_file())
            .collect();
        found.sort();
        found
    }

    fn file(path: &str, text: &str) -> RustFile {
        RustFile {
            path: path.into(),
            text: text.to_owned(),
        }
    }

    fn lines(found: &[Finding]) -> Vec<(&'static str, u32)> {
        found
            .iter()
            .map(|finding| (finding.lint, finding.at.as_ref().map_or(0, |at| at.line)))
            .collect()
    }

    #[test]
    fn ui_records_with_options_are_found_in_the_wit() {
        let wit = "interface blocks {\n  record row {\n    /// the tone\n    tone: option<tone>,\n    label: string,\n  }\n  record plain {\n    label: string,\n  }\n  record ask-action {\n    detail: option<string>,\n  }\n}\n";
        assert_eq!(records_with_options(wit), vec!["Row", "AskAction"]);
    }

    #[test]
    fn a_ui_record_without_the_default_rest_is_flagged_and_one_with_it_is_not() {
        let records = vec!["Row".to_owned()];
        let text = "let a = Block::Row(Row {\n    label: x,\n});\nlet b = Row {\n    label: y,\n    ..Default::default()\n};\nstruct Row {\n    x: u8,\n}\nlet c = MyRow { label: z };\n";
        assert_eq!(
            unfinished_literals(text, &records),
            vec![(0, 19, "Row".to_owned())]
        );
    }

    const NOTES_WIT: &str = "package me:notes@0.1.0;\n\ninterface facts {\n  record note-taken {\n    text: string,\n  }\n}\n\ninterface folds {\n  use facts.{note-taken};\n}\n";

    fn holding(field: &str) -> String {
        NOTES_WIT.replace("text: string,", &format!("text: string,\n    {field},"))
    }

    fn git(folder: &Path, args: &[&str]) {
        let mut git = std::process::Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        git.args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(folder)
            .output()
            .unwrap();
    }

    fn unbumped_after(commits: &[&str], edited: &str) -> Option<String> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("wit")).unwrap();
        let path = dir.path().join("wit/notes.wit");
        git(dir.path(), &["init", "-q"]);
        for committed in commits {
            std::fs::write(&path, committed).unwrap();
            git(dir.path(), &["add", "."]);
            git(dir.path(), &["commit", "-q", "-m", "commit"]);
        }
        let current = WitPackage::load_text_beside(&path, edited, &[]).unwrap();
        let source = Source {
            path: &path,
            text: edited,
        };
        unbumped(dir.path(), &source, &current, &[])
            .unwrap()
            .map(|finding| finding.message)
    }

    #[test]
    fn an_extension_with_only_its_first_commit_is_not_told_to_bump() {
        let (tagged, timed) = (holding("tags: list<string>"), holding("when: u64"));
        assert_eq!(unbumped_after(&[NOTES_WIT], &timed), None);
        assert!(unbumped_after(&[NOTES_WIT, &tagged], &timed).is_some());
    }

    #[test]
    fn a_patch_that_changed_what_was_there_needs_the_next_version() {
        let at = |version: &str, field: &str| holding(field).replace("@0.1.0", version);
        let needs = |next: &str, now: &str| {
            Some(format!(
                "`me:notes/note-taken` changed since the last commit, so this needs {next}, not {now}; run mozaic ext bump"
            ))
        };
        let first = [NOTES_WIT];
        assert_eq!(
            unbumped_after(&first, &at("@0.1.1", "when: u64")),
            needs("0.2.0", "0.1.1")
        );
        assert_eq!(
            unbumped_after(&first, &at("@0.1.1", "when: option<u64>")),
            None
        );
        assert_eq!(unbumped_after(&first, &at("@0.2.0", "when: u64")), None);
        let unreadable = NOTES_WIT.replace("  record", "  use me:gone/types@0.1.0.{id};\n  record");
        assert_eq!(
            unbumped_after(&[&unreadable], &at("@0.1.1", "when: u64")),
            None
        );
        let stable = NOTES_WIT.replace("@0.1.0", "@1.4.2");
        assert_eq!(
            unbumped_after(&[&stable], &at("@1.5.0", "when: u64")),
            needs("2.0.0", "1.5.0")
        );
        assert_eq!(unbumped_after(&[&stable], &at("@2.0.0", "when: u64")), None);
    }

    fn ranged(worlds: &str, range: &str, kept: Option<&str>) -> Vec<Finding> {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), &repo());
        let yours = paths.your_extensions();
        let put = |path: &str, text: &str| {
            let path = yours.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let agent = |version: &str| {
            format!(
                "/// Agents.\npackage me:agent@{version};\n\ninterface facts {{\n  /// One began.\n  record began {{\n    id: string,\n  }}\n}}\n"
            )
        };
        put("agent/wit/agent.wit", &agent("0.15.0"));
        if let Some(version) = kept {
            put(
                &format!("agent/wit/history/agent@{version}.wit"),
                &agent(version),
            );
        }
        put(
            "queue/wit/queue.wit",
            &format!("/// Queues.\npackage me:queue@0.1.0;\n\n{worlds}"),
        );
        put(
            "queue/mozaic.toml",
            &format!("# beside me:agent\n\n[uses]\nmozaic = \">=99\"\n{range}\n"),
        );
        lint(&yours.join("queue"), &paths).unwrap()
    }

    const NEEDS_AGENT: &str = "world uses {\n  import me:agent/facts@0.13.0;\n}\n";
    const TWO_MINORS: &str = "\"me:agent\" = \">=0.13, <0.15\"";

    #[test]
    fn a_range_nothing_installed_is_in_is_found_at_its_line_in_the_manifest() {
        for kept in [None, Some("0.13.0")] {
            let found = ranged(NEEDS_AGENT, TWO_MINORS, kept);
            assert_eq!(lines(&found), [(RANGES, 5)], "{kept:?}");
            let at = found[0].at.as_ref().unwrap();
            assert!(at.file.ends_with("queue/mozaic.toml"), "{}", at.file);
            assert_eq!(at.column, 1);
            assert_eq!(
                found[0].message,
                "this says it works with `me:agent` >=0.13, <0.15, but 0.15.0 is installed, so it's turned off beside it; check it against 0.15.0, then widen the range"
            );
        }
    }

    #[test]
    fn a_range_a_package_it_can_do_without_is_out_of_doesnt_say_its_turned_off() {
        let worlds = NEEDS_AGENT.replace("world uses", "world optional");
        let found = ranged(&worlds, TWO_MINORS, None);
        assert_eq!(lines(&found), [(RANGES, 5)]);
        assert_eq!(
            found[0].message,
            "this says it works with `me:agent` >=0.13, <0.15, but 0.15.0 is installed, so parts that use it may not work; check it against 0.15.0, then widen the range"
        );
        let gone = (
            worlds.replace("me:agent", "me:gone"),
            TWO_MINORS.replace("me:agent", "me:gone"),
        );
        assert!(ranged(&gone.0, &gone.1, None).is_empty());
    }

    #[test]
    fn a_range_on_a_package_that_isnt_installed_says_so_at_its_line() {
        let found = ranged(
            &NEEDS_AGENT.replace("me:agent", "me:gone"),
            &TWO_MINORS.replace("me:agent", "me:gone"),
            None,
        );
        assert_eq!(lines(&found), [(RANGES, 5)]);
        assert_eq!(
            found[0].message,
            "this says it works with `me:gone` >=0.13, <0.15, which isn't installed, so it's turned off"
        );
    }

    #[test]
    fn a_range_the_installed_version_is_in_has_nothing_to_find() {
        let found = ranged(NEEDS_AGENT, "\"me:agent\" = \">=0.13, <0.16\"", None);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_last_commit_that_needed_what_is_now_out_of_range_doesnt_stop_lint() {
        let dir = tempfile::tempdir().unwrap();
        let agents = tempfile::tempdir().unwrap();
        let put = |path: &Path, text: &str| std::fs::write(path, text).unwrap();
        put(
            &agents.path().join("agent.wit"),
            "package me:agent@0.15.0;\ninterface facts { record began { id: string } }\n",
        );
        put(
            &dir.path().join(MANIFEST),
            &format!("[uses]\n{TWO_MINORS}\n"),
        );
        let path = dir.path().join("notes.wit");
        let needed = format!("{NOTES_WIT}{NEEDS_AGENT}");
        git(dir.path(), &["init", "-q"]);
        for committed in [NOTES_WIT, &needed] {
            put(&path, committed);
            git(dir.path(), &["add", "."]);
            git(dir.path(), &["commit", "-q", "-m", "commit"]);
        }
        let optional = needed.replace("world uses", "world optional");
        let beside = [agents.path()];
        let current = WitPackage::load_text_beside(&path, &optional, &beside).unwrap();
        let source = Source {
            path: &path,
            text: &optional,
        };
        assert_eq!(
            unbumped(dir.path(), &source, &current, &beside).unwrap(),
            None
        );
    }

    #[test]
    fn a_typed_package_name_points_at_its_constant_and_a_near_miss_is_caught() {
        let code = Code {
            source: vec![file(
                "src/reactor.rs",
                "const OWN: &str = \"me:watch\";\nconst GIT: &str = \"mozaic:git\";\nconst WORK: &str = \"mozaic:workspaces\";\nconst PANEL: &str = \"terminal:1\";\nconst APP: &str = \"mozaic:app\";\nconst SHELL: &str = \"mozaic:terminal/shell\";\n#[cfg(test)]\nmod tests {\n    const OWN: &str = \"me:watch\";\n}\n",
            )],
            tests: Vec::new(),
        };
        let installed = ["me:watch", "mozaic:git", "mozaic:workspace"].map(String::from);
        let found = code.typed_package_names("me:watch", &installed, &["mozaic-git".to_owned()]);
        assert_eq!(
            lines(&found),
            [(PACKAGE_NAMES, 1), (PACKAGE_NAMES, 2), (PACKAGE_NAMES, 3)]
        );
        assert!(found[0].message.contains("crate::me_watch::PACKAGE"));
        assert!(found[1].message.contains("mozaic_git::PACKAGE"));
        assert!(found[2].message.contains("mozaic:workspace's"));
    }

    #[test]
    fn a_fold_test_built_by_hand_and_a_test_allowing_an_ask_are_found() {
        let code = Code {
            source: vec![
                file(
                    "src/folds.rs",
                    "fn a() {}\nlet event = json!({\"causedBy\": null});\n",
                ),
                file("src/lib.rs", "fn b() {}\n"),
            ],
            tests: vec![file(
                "tests/replay.rs",
                "answer(AnswerAsk { ask, chosen: Some(\"reject\".into()) });\nanswer(AnswerAsk { ask, chosen: Some(\"allow_once\".into()) });\n",
            )],
        };
        assert_eq!(lines(&code.hand_built_envelopes()), [(FOLD_TESTS, 2)]);
        assert_eq!(lines(&code.approving_tests()), [(APPROVALS, 2)]);
    }

    const RISK_WIT: &str = "package me:notes@0.1.0;\n\ninterface facts {\n  /// A note.\n  record note-taken {\n    text: string,\n  }\n}\n\ninterface requests {\n  /// Takes a note.\n  take-note: func(text: string) -> result<_, string>;\n  /// Sends the notes.\n  send-notes: func() -> result<_, string>;\n}\n";

    fn risk_problems_of(manifest: &str) -> Vec<String> {
        let wit = WitPackage::parse(&[RISK_WIT]).unwrap();
        let catalog = Catalog::new(&wit.resolve, wit.package).unwrap();
        risk_problems(&toml::from_str(manifest).unwrap(), &catalog, "me:notes")
    }

    #[test]
    fn a_script_engine_needs_a_name_of_its_own_and_a_file_in_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("engine.wasm"), "wasm").unwrap();
        let entry = |language: &str, file: &str| {
            format!(
                "[[script-engine]]\nlanguage = \"{language}\"\nfile = \"{file}\"\ndescription = \"One.\"\n"
            )
        };
        let found = |text: String| engine_problems(dir.path(), &text.parse().unwrap());
        assert_eq!(found(entry("lines", "engine.wasm")), Vec::<String>::new());
        let text = [
            entry("javascript", "engine.wasm"),
            entry("Lines", "engine.wasm"),
            entry("lines", "../engine.wasm"),
            entry("lines", "engine.wasm"),
        ]
        .join("\n");
        assert_eq!(
            found(text),
            [
                "[[script-engine]] #1: `javascript` is Mozaic's own; give the language another name",
                "[[script-engine]] #2: `Lines` isn't a language name; start with a lowercase letter and use lowercase letters, digits, and dashes, at most 32",
                "[[script-engine]] #3: ../engine.wasm isn't a file inside its extension's folder",
                "[[script-engine]] #4: `lines` already has a [[script-engine]]",
            ]
        );
    }

    #[test]
    fn a_risk_naming_a_request_with_a_known_level_is_accepted() {
        let manifest = "[[risk]]\nrequest = \"take-note\"\nlevel = \"changes\"\n\n[[risk]]\nrequest = \"send-notes\"\nlevel = \"sends-out\"\nreason = \"posts them\"\n";
        assert!(risk_problems_of(manifest).is_empty());
    }

    #[test]
    fn a_risk_naming_a_request_that_isnt_there_or_a_level_that_isnt_one_is_found() {
        let manifest = "[[risk]]\nrequest = \"take-nots\"\nlevel = \"changes\"\n\n[[risk]]\nrequest = \"send-notes\"\nlevel = \"dangerous\"\n\n[[risk]]\nrequest = \"note-taken\"\nlevel = \"safe\"\n";
        assert_eq!(
            risk_problems_of(manifest),
            [
                "[[risk]] #1: `take-nots` isn't a request in me:notes's WIT",
                "[[risk]] #2: `dangerous` isn't a level; use safe, changes, sends-out, destroys",
                "[[risk]] #3: `note-taken` isn't a request in me:notes's WIT",
            ]
        );
    }

    #[test]
    fn a_request_with_two_risks_is_found() {
        let manifest = "[[risk]]\nrequest = \"take-note\"\nlevel = \"safe\"\n\n[[risk]]\nrequest = \"take-note\"\nlevel = \"changes\"\n";
        assert_eq!(
            risk_problems_of(manifest),
            ["[[risk]] #2: `take-note` already has a [[risk]]; say its level once"]
        );
    }

    #[test]
    fn an_extension_without_risks_has_none_to_find() {
        assert!(risk_problems_of("[[panel]]\ntitle = \"x\"\nquery = \"view\"\n").is_empty());
    }

    #[test]
    fn a_query_or_request_claude_cant_reach_is_found_where_its_declared() {
        let repo = repo();
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("jar");
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        std::fs::write(
            folder.join("wit/jar.wit"),
            "/// Keeps snippets.\npackage me:jar@0.1.0;\n\ninterface requests {\n  /// Saves `text` as a snippet.\n  save: func(text: string) -> result<_, string>;\n  /// Keeps snippet `text` for good.\n  keep: func(text: string) -> result<_, string>;\n}\n",
        )
        .unwrap();
        std::fs::write(folder.join(MANIFEST), "not-tools = [\"keep\"]\n").unwrap();
        let paths = Paths::under(&repo.join("target/lint"), &repo);
        let found = lint(&folder, &paths).unwrap();
        assert_eq!(lines(&found), [(TOOLS, 6)]);
        assert!(
            found[0].message.starts_with("`save` isn't a [[tool]]"),
            "{}",
            found[0].message
        );
    }

    #[test]
    fn a_panel_extension_is_accepted_with_its_query_left_out_of_the_agents_tools() {
        let repo = repo();
        let paths = Paths::under(&repo.join("target/lint"), &repo);
        let found = lint(&repo.join("templates/panel"), &paths).unwrap();
        assert!(found.is_empty(), "{found:?}");
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("jar");
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        std::fs::write(
            folder.join("wit/jar.wit"),
            "/// Keeps snippets.\npackage me:jar@0.1.0;\n\ninterface facts {\n  /// A snippet was kept.\n  record kept {\n    text: string,\n  }\n}\n\ninterface folds {\n  use facts.{kept};\n}\n\ninterface queries {\n  use mozaic:ui/section@0.1.0.{block};\n  /// The panel.\n  view: func() -> list<block>;\n}\n",
        )
        .unwrap();
        std::fs::write(folder.join(MANIFEST), "").unwrap();
        let found = lint(&folder, &paths).unwrap();
        assert_eq!(lines(&found), [(TOOLS, 18)]);
    }

    #[test]
    fn a_fixture_of_blocks_is_read_by_the_design_check() {
        let repo = repo();
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("jar");
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        std::fs::create_dir_all(folder.join("fixtures")).unwrap();
        std::fs::write(
            folder.join("wit/jar.wit"),
            "/// Keeps snippets.\npackage me:jar@0.1.0;\n",
        )
        .unwrap();
        std::fs::write(
            folder.join("fixtures/list.blocks.json"),
            r#"[
  { "_tag": "primary", "label": "Save", "request": "save", "payload": "{}" },
  { "_tag": "primary", "label": "Keep", "request": "keep", "payload": "{}" },
  { "_tag": "code", "text": "fn main() {}", "language": null }
]"#,
        )
        .unwrap();
        std::fs::write(folder.join("fixtures/broken.blocks.json"), "{").unwrap();
        let paths = Paths::under(&repo.join("target/lint"), &repo);
        let found = lint(&folder, &paths).unwrap();
        let shown: Vec<String> = found.iter().map(ToString::to_string).collect();
        assert_eq!(found.len(), 3, "{shown:#?}");
        assert!(found.iter().all(|finding| finding.lint == DESIGN));
        assert!(shown[0].contains("broken.blocks.json"), "{}", shown[0]);
        assert!(
            shown[0].contains("isn't a JSON list of blocks"),
            "{}",
            shown[0]
        );
        assert!(
            shown[1].contains("blocks[1].primary: a second main button"),
            "{}",
            shown[1]
        );
        assert!(
            shown[2].contains("blocks[2].code.language: a code block with no language"),
            "{}",
            shown[2]
        );
    }

    #[test]
    fn shipped_extensions_reach_shared_crates_through_the_workspace_so_copies_build() {
        let by_path: Vec<String> = extensions(&repo().join("extensions"))
            .into_iter()
            .flat_map(|folder| {
                let text = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap();
                let manifest: toml::Table = toml::from_str(&text).unwrap();
                ["dependencies", "dev-dependencies", "build-dependencies"]
                    .into_iter()
                    .filter_map(|section| manifest.get(section)?.as_table().cloned())
                    .flatten()
                    .filter(|(_, dependency)| dependency.get("path").is_some())
                    .map(|(name, _)| format!("{}: {name}", folder.display()))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(by_path.is_empty(), "{}", by_path.join("\n"));
    }

    #[test]
    fn every_shipped_extension_fixture_and_template_lints_clean() {
        let repo = repo();
        let paths = Paths::under(&repo.join("target/lint"), &repo);
        let found: Vec<String> = ["extensions", "fixtures/extensions", "templates"]
            .iter()
            .flat_map(|parent| extensions(&repo.join(parent)))
            .flat_map(|folder| lint(&folder, &paths).unwrap())
            .map(|finding| finding.to_string())
            .collect();
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    const SILENT_TOOLS: [&str; 10] = [
        "agent: agents",
        "catalog: guide",
        "diagram: read",
        "git: branches",
        "language-servers: references",
        "sketch: check",
        "sketch: see",
        "sketch: see-panel",
        "terminal: command-output",
        "workspace: list-panels",
    ];

    #[test]
    fn the_tools_your_agent_may_call_without_asking_are_the_ones_reviewed_here() {
        let repo = repo();
        let mut found: Vec<String> = extensions(&repo.join("extensions"))
            .into_iter()
            .flat_map(|folder| {
                let manifest: toml::Table =
                    toml::from_str(&std::fs::read_to_string(folder.join("mozaic.toml")).unwrap())
                        .unwrap();
                let name = folder.file_name().unwrap().to_string_lossy().into_owned();
                manifest
                    .get("tool")
                    .and_then(toml::Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|tool| tool.get("reads").and_then(toml::Value::as_bool) == Some(true))
                    .filter_map(|tool| tool.get("function").and_then(toml::Value::as_str))
                    .map(|function| format!("{name}: {function}"))
                    .collect::<Vec<_>>()
            })
            .collect();
        found.sort();
        assert_eq!(
            found, SILENT_TOOLS,
            "a tool marked reads = true runs without asking when Quiet reads is on; add it to SILENT_TOOLS only after reviewing that it reads and nothing else"
        );
    }
}
