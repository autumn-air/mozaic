use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;

use mozaic_witgen::uses::{self, Uses};

use crate::bump::{package_of, read};

pub(crate) type Version = (u64, u64, u64);

struct Bumped {
    name: String,
    rust: String,
    old: Version,
    new: Version,
    shown: String,
    now: semver::Version,
    changed: BTreeSet<String>,
}

struct Pin {
    line: usize,
    at: Range<usize>,
    version: Version,
}

struct Ranged {
    manifest: PathBuf,
    range: uses::Range,
}

struct Dependent {
    wit: PathBuf,
    text: String,
    pins: Vec<Pin>,
    ranged: Result<Option<Ranged>, String>,
}

pub(crate) fn version(text: &str) -> Option<Version> {
    let mut numbers = text.split(['-', '+']).next()?.split('.').map(str::parse);
    Some((
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
    ))
}

pub(crate) fn accepts(pin: Version, installed: Version) -> bool {
    pin.0 == installed.0 && (pin.0 != 0 || pin.1 == installed.1) && installed >= pin
}

pub(crate) fn is_patch(from: Version, to: Version) -> bool {
    (from.0, from.1) == (to.0, to.1)
}

fn shown((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

fn code(line: &str) -> &str {
    line.split_once("//").map_or(line, |(code, _)| code)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|character: char| {
        !(character.is_ascii_alphanumeric() || character == '-' || character == '_')
    })
    .filter(|word| !word.is_empty())
}

fn closing(text: &str) -> usize {
    let mut depth = 0;
    for (at, character) in text.char_indices() {
        match character {
            '{' | '(' | '<' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            ')' => depth -= 1,
            '>' if !text[..at].ends_with('-') => depth -= 1,
            ';' if depth == 0 => return at + 1,
            _ => {}
        }
    }
    text.len()
}

fn definitions(wit: &str) -> BTreeMap<String, String> {
    let bare = wit.lines().map(code).collect::<Vec<_>>().join("\n");
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut at = 0;
    for line in bare.split_inclusive('\n') {
        let start = at + line.len() - line.trim_start().len();
        at += line.len();
        let line = line.trim();
        let typed = [
            "record ",
            "variant ",
            "enum ",
            "flags ",
            "resource ",
            "type ",
        ]
        .into_iter()
        .find_map(|keyword| line.strip_prefix(keyword))
        .and_then(|rest| words(rest).next());
        let name = typed.or_else(|| {
            let (name, rest) = line.split_once(':')?;
            rest.trim_start().starts_with("func").then_some(name.trim())
        });
        if let Some(name) = name {
            let rest = &bare[start..];
            let body = rest[..closing(rest)]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            found.entry(name.to_owned()).or_default().push_str(&body);
        }
    }
    found
}

fn changed(old: &str, new: &str) -> BTreeSet<String> {
    let (old, new) = (definitions(old), definitions(new));
    let mut changed: BTreeSet<String> = old
        .iter()
        .filter(|(name, body)| new.get(*name) != Some(*body))
        .map(|(name, _)| name.clone())
        .collect();
    loop {
        let holding: Vec<String> = old
            .iter()
            .filter(|(name, body)| {
                !changed.contains(*name) && words(body).any(|word| changed.contains(word))
            })
            .map(|(name, _)| name.clone())
            .collect();
        if holding.is_empty() {
            return changed;
        }
        changed.extend(holding);
    }
}

fn pins(text: &str, name: &str) -> Vec<Pin> {
    let mut found = Vec::new();
    let mut at = 0;
    for (number, line) in text.split_inclusive('\n').enumerate() {
        let code = code(line);
        for (start, _) in code.match_indices(name) {
            let after = &code[start + name.len()..];
            if !after.starts_with(['/', '@']) {
                continue;
            }
            let Some(sign) = after.find('@') else {
                continue;
            };
            let written = &after[sign + 1..];
            let length = written
                .find(|character: char| !(character.is_ascii_digit() || character == '.'))
                .unwrap_or(written.len());
            let pinned = written[..length].trim_end_matches('.');
            if let Some(version) = version(pinned) {
                let from = at + start + name.len() + sign + 1;
                found.push(Pin {
                    line: number + 1,
                    at: from..from + pinned.len(),
                    version,
                });
            }
        }
        at += line.len();
    }
    found
}

fn ranged(wit: &Path, name: &str) -> Result<Option<Ranged>, String> {
    let Some(manifest) = uses::manifest_beside(wit) else {
        return Ok(None);
    };
    let uses = Uses::beside(wit).map_err(|error| format!("{error:#}"))?;
    Ok(uses
        .range(name)
        .cloned()
        .map(|range| Ranged { manifest, range }))
}

fn used_in_wit(text: &str, name: &str) -> Vec<(usize, String)> {
    let bare = text.lines().map(code).collect::<Vec<_>>().join("\n");
    let mut found = Vec::new();
    for (start, _) in bare.match_indices("use ") {
        let used = &bare[start..];
        let Some(end) = used.find(';') else {
            continue;
        };
        let used = &used[..end];
        let Some((from, names)) = used.split_once('{') else {
            continue;
        };
        if !from.contains(&format!("{name}/")) {
            continue;
        }
        let line = bare[..start].matches('\n').count() + 1;
        found.extend(
            names
                .split(',')
                .filter_map(|each| words(each).next())
                .map(|each| (line, each.to_owned())),
        );
    }
    found
}

fn pascal(kebab: &str) -> String {
    kebab
        .split('-')
        .map(|part| {
            let mut letters = part.chars();
            letters
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + letters.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            rust_files(&path, found);
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn used_in_rust(extension: &Path, bumped: &Bumped) -> Vec<(PathBuf, usize, String)> {
    let typed: BTreeSet<String> = bumped.changed.iter().map(|name| pascal(name)).collect();
    let mut files = Vec::new();
    rust_files(&extension.join("src"), &mut files);
    files.sort();
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        if !text.contains(&bumped.rust) {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            for word in words(line) {
                if typed.contains(word) && seen.insert(word.to_owned()) {
                    found.push((file.clone(), number + 1, word.to_owned()));
                }
            }
        }
    }
    found
}

pub(crate) fn kept_versions(history: &Path, short: &str) -> Vec<(Version, PathBuf)> {
    std::fs::read_dir(history)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let kept = version(
                name.strip_prefix(short)?
                    .strip_prefix('@')?
                    .strip_suffix(".wit")?,
            )?;
            Some((kept, entry.path()))
        })
        .collect()
}

fn newest_before(history: &Path, short: &str, current: Version) -> Option<(Version, String)> {
    kept_versions(history, short)
        .into_iter()
        .filter(|(kept, _)| *kept < current)
        .max()
        .and_then(|(kept, path)| Some((kept, std::fs::read_to_string(path).ok()?)))
}

fn bumped(wit: &Path) -> Result<Option<Bumped>, String> {
    let text = read(wit)?;
    let Some(package) = package_of(&text) else {
        return Ok(None);
    };
    let (Some(new), Ok(now)) = (version(&package.version), package.version.parse()) else {
        return Ok(None);
    };
    let history = wit.with_file_name("history");
    Ok(
        newest_before(&history, &package.short, new).map(|(old, kept)| Bumped {
            rust: format!("mozaic_{}", package.short.replace('-', "_")),
            name: package.name,
            old,
            new,
            shown: package.version,
            now,
            changed: changed(&kept, &text),
        }),
    )
}

fn git(folder: &Path, args: &[&str]) -> Option<String> {
    let mut git = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            git.env_remove(key);
        }
    }
    let output = git.current_dir(folder).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn checkout(folder: &Path) -> Option<(PathBuf, Vec<PathBuf>)> {
    let top = git(folder, &["rev-parse", "--show-toplevel"])?;
    let top = Path::new(top.trim_end_matches('\n')).canonicalize().ok()?;
    let listed = git(
        &top,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            "*.wit",
        ],
    )?;
    let files = listed
        .split_terminator('\0')
        .map(|path| top.join(path))
        .collect();
    Some((top, files))
}

fn wits(extension: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(extension.join("wit"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|wit| wit.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "wit"))
        .collect()
}

fn extensions_in(parent: &Path) -> Option<Vec<PathBuf>> {
    let entries = std::fs::read_dir(parent).ok()?;
    Some(entries.flatten().map(|entry| entry.path()).collect())
}

fn beside(folder: &Path) -> Option<(PathBuf, Vec<PathBuf>)> {
    let parent = folder.parent()?.to_path_buf();
    let files = extensions_in(&parent)?
        .into_iter()
        .flat_map(|extension| wits(&extension))
        .collect();
    Some((parent, files))
}

fn elsewhere(yours: &Path, top: &Path, folder: &Path, bumped: &Bumped) -> Vec<String> {
    let mut extensions: Vec<PathBuf> = extensions_in(yours)
        .into_iter()
        .flatten()
        .filter_map(|extension| extension.canonicalize().ok())
        .filter(|extension| !extension.starts_with(top) && extension != folder)
        .collect();
    extensions.sort();
    extensions.dedup();
    let mut said = Vec::new();
    for extension in extensions {
        if let Ok(Some(ranged)) = ranged(&extension.join("wit"), &bumped.name) {
            said.extend(left_behind(&ranged, bumped));
            continue;
        }
        let files = wits(&extension);
        for dependent in dependents(&extension, files, folder, &bumped.name) {
            let old = dependent.pins.iter().filter(|pin| {
                accepts(pin.version, bumped.old) && !accepts(pin.version, bumped.new)
            });
            said.extend(old.map(|pin| {
                format!(
                    "{}:{} pins {}@{}, outside this checkout, so it isn't edited.",
                    dependent.wit.display(),
                    pin.line,
                    bumped.name,
                    shown(pin.version)
                )
            }));
        }
    }
    said
}

fn left_behind(Ranged { manifest, range }: &Ranged, bumped: &Bumped) -> Option<String> {
    let (major, minor, patch) = bumped.old;
    if range.holds(&bumped.now) || !range.holds(&semver::Version::new(major, minor, patch)) {
        return None;
    }
    let (line, _) = uses::declared_at(&std::fs::read_to_string(manifest).ok()?, &bumped.name)?;
    Some(format!(
        "{}:{line} says it works with {} {range}, outside this checkout, so it isn't edited.",
        manifest.display(),
        bumped.name
    ))
}

fn inside(top: &Path, file: &Path) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|metadata| metadata.is_file())
        && file.canonicalize().is_ok_and(|real| real == file)
        && file.starts_with(top)
}

fn kept_aside(top: &Path, file: &Path) -> bool {
    file.strip_prefix(top).is_ok_and(|path| {
        path.components()
            .any(|part| matches!(part.as_os_str().to_str(), Some("history" | "deps")))
    })
}

fn dependents(top: &Path, mut files: Vec<PathBuf>, folder: &Path, name: &str) -> Vec<Dependent> {
    files.sort();
    files.dedup();
    files
        .into_iter()
        .filter(|file| {
            !file.starts_with(folder.join("wit")) && inside(top, file) && !kept_aside(top, file)
        })
        .filter_map(|wit| {
            let text = std::fs::read_to_string(&wit).ok()?;
            let pins = pins(&text, name);
            let ranged = ranged(&wit, name);
            (!pins.is_empty() || matches!(ranged, Ok(Some(_)))).then_some(Dependent {
                wit,
                text,
                pins,
                ranged,
            })
        })
        .collect()
}

fn repinned(text: &str, pins: &[&Pin], to: &str) -> String {
    let mut text = text.to_owned();
    for pin in pins.iter().rev() {
        text.replace_range(pin.at.clone(), to);
    }
    text
}

fn extension_of(wit: &Path) -> Option<&Path> {
    wit.parent()?.parent()
}

fn at(top: &Path, file: &Path, line: usize, name: &str) -> String {
    let file = file.strip_prefix(top).unwrap_or(file);
    format!("  {}:{line} names {name}", file.display())
}

fn named_in_wit(top: &Path, dependent: &Dependent, bumped: &Bumped) -> Vec<String> {
    used_in_wit(&dependent.text, &bumped.name)
        .into_iter()
        .filter(|(_, name)| bumped.changed.contains(name))
        .map(|(line, name)| at(top, &dependent.wit, line, &name))
        .collect()
}

fn named_in_rust(top: &Path, extension: Option<&Path>, bumped: &Bumped) -> Vec<String> {
    extension
        .map(|extension| used_in_rust(extension, bumped))
        .unwrap_or_default()
        .into_iter()
        .map(|(file, line, name)| at(top, &file, line, &name))
        .collect()
}

fn beside_ranges(top: &Path, dependents: &[Dependent], bumped: &Bumped) -> Vec<String> {
    let mut extensions: BTreeMap<&Path, (&uses::Range, Vec<&Dependent>)> = BTreeMap::new();
    for dependent in dependents {
        if let Ok(Some(Ranged { manifest, range })) = &dependent.ranged {
            let found = extensions.entry(manifest).or_insert((range, Vec::new()));
            found.1.push(dependent);
        }
    }
    extensions
        .into_iter()
        .filter_map(|(manifest, (range, wits))| beside_range(top, manifest, range, &wits, bumped))
        .collect()
}

fn beside_range(
    top: &Path,
    manifest: &Path,
    range: &uses::Range,
    wits: &[&Dependent],
    bumped: &Bumped,
) -> Option<String> {
    let mut lines: Vec<String> = wits
        .iter()
        .flat_map(|wit| named_in_wit(top, wit, bumped))
        .collect();
    lines.extend(named_in_rust(top, manifest.parent(), bumped));
    let (name, to) = (&bumped.name, &bumped.shown);
    let file = manifest.strip_prefix(top).unwrap_or(manifest).display();
    let says = format!("{file} says it works with {name} {range}");
    let said = if !range.holds(&bumped.now) {
        let result = if wits.iter().any(|wit| does_without(wit, name)) {
            "parts that use it may not work"
        } else {
            "it's turned off"
        };
        format!("{says}, so beside {to} {result}. Check it against {to}, then widen the range.")
    } else if !lines.is_empty() {
        format!("{says}, which takes in {to}, but it names what changed. Check these:")
    } else {
        return None;
    };
    lines.insert(0, said);
    Some(lines.join("\n"))
}

fn does_without(dependent: &Dependent, name: &str) -> bool {
    uses::optional_in(&dependent.wit, &dependent.text)
        .is_ok_and(|optional| optional.iter().any(|each| each == name))
}

pub(crate) fn follow(
    folder: &Path,
    wit: &Path,
    yours: Option<&Path>,
) -> Result<Vec<String>, String> {
    let Some(bumped) = bumped(wit)?.filter(|bumped| !is_patch(bumped.old, bumped.new)) else {
        return Ok(Vec::new());
    };
    let folder = folder
        .canonicalize()
        .map_err(|error| format!("{}: {error}", folder.display()))?;
    let (ours, found) = match checkout(&folder) {
        Some(found) => (true, Some(found)),
        None => (false, beside(&folder)),
    };
    let Some((top, files)) = found else {
        return Ok(Vec::new());
    };
    let (name, to) = (&bumped.name, &bumped.shown);
    let dependents = dependents(&top, files, &folder, name);
    let mut said = beside_ranges(&top, &dependents, &bumped);
    for dependent in dependents {
        if matches!(dependent.ranged, Ok(Some(_))) {
            continue;
        }
        let file = dependent.wit.strip_prefix(&top).unwrap_or(&dependent.wit);
        let file = file.display();
        let behind: Vec<&Pin> = dependent
            .pins
            .iter()
            .filter(|pin| !accepts(pin.version, bumped.new))
            .collect();
        if let Err(reason) = &dependent.ranged {
            if !behind.is_empty() {
                said.push(format!(
                    "{file} depends on {name}, but its ranges can't be read, so its pin is left as it is: {reason}"
                ));
            }
            continue;
        }
        let (movable, stale): (Vec<&Pin>, Vec<&Pin>) = behind
            .into_iter()
            .partition(|pin| accepts(pin.version, bumped.old));
        for pin in stale {
            said.push(format!(
                "{file}:{} pins {name}@{}, which didn't accept {} either, so it's left as it is.",
                pin.line,
                shown(pin.version),
                shown(bumped.old)
            ));
        }
        let mut names = named_in_wit(&top, &dependent, &bumped);
        names.extend(named_in_rust(&top, extension_of(&dependent.wit), &bumped));
        if !names.is_empty() {
            let next = if movable.is_empty() {
                "check these".to_owned()
            } else {
                format!("its pin is left for you: check these, then pin {name}@{to}")
            };
            said.push(format!(
                "{file} depends on {name} and names what changed, so {next}:\n{}",
                names.join("\n")
            ));
        } else if !movable.is_empty() {
            if ours {
                std::fs::write(&dependent.wit, repinned(&dependent.text, &movable, to))
                    .map_err(|error| format!("{}: {error}", dependent.wit.display()))?;
                said.push(format!("Updated {file} to {name}@{to}."));
            } else {
                said.push(format!(
                    "{} depends on {name}; this isn't a git checkout, so pin {name}@{to} there yourself.",
                    dependent.wit.display()
                ));
            }
        }
    }
    if let Some(yours) = yours.filter(|_| ours) {
        said.extend(elsewhere(yours, &top, &folder, &bumped));
    }
    Ok(said)
}

#[cfg(test)]
#[path = "dependents_tests.rs"]
mod tests;
