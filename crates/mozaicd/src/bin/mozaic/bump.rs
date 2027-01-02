use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context;
use mozaic_witgen::{WitPackage, lints};
use mozaicd::Paths;

use crate::dependents::{Version, accepts, kept_versions, version};
use crate::git;

const PACKAGE: &str = "package ";
const UPCASTERS: &str = "Upcasters for ";

pub(crate) struct Package {
    pub(crate) name: String,
    pub(crate) short: String,
    pub(crate) version: String,
}

pub fn bump(args: &[String]) -> Result<ExitCode, String> {
    let (folder, to) = match args {
        [] => (None, None),
        [flag, version] if flag == "--to" => (None, Some(version.clone())),
        [folder] => (Some(folder.clone()), None),
        [folder, flag, version] if flag == "--to" => (Some(folder.clone()), Some(version.clone())),
        _ => return Err(crate::USAGE.to_owned()),
    };
    let folder = match folder {
        Some(folder) => PathBuf::from(folder),
        None => std::env::current_dir().map_err(|error| format!("finding this folder: {error}"))?,
    };
    crate::ext::refuse_download(&folder)?;
    let code = bump_in(&folder, to)?;
    let yours = crate::folders::paths()
        .ok()
        .map(|paths| paths.your_extensions());
    let followed = crate::dependents::follow(&folder, &package_wit(&folder)?, yours.as_deref())
        .unwrap_or_else(|error| vec![format!("Couldn't check what depends on it: {error}")]);
    for line in followed {
        println!("{line}");
    }
    Ok(code)
}

enum Since {
    Unedited,
    Uncompared,
    Added,
    Changed(String),
}

struct Edited<'a> {
    folder: &'a Path,
    wit: &'a Path,
    text: &'a str,
    package: &'a Package,
    beside: &'a [&'a Path],
}

impl Edited<'_> {
    fn since(&self, head: Option<&str>) -> Result<Since, String> {
        let Some(head) = head else {
            return Ok(Since::Uncompared);
        };
        if head == self.text {
            return Ok(Since::Unedited);
        }
        let own = self.wit.parent();
        let beside: Vec<&Path> = self.beside.iter().copied().chain(own).collect();
        let load = |text: &str| WitPackage::load_text_beside(self.wit, text, &beside);
        let changed = load(head)
            .context("your last commit's WIT")
            .and_then(|old| lints::breaking(&old, &load(self.text)?))
            .map_err(|error| undone(&format!("{error:#}")))?;
        Ok(changed.map_or(Since::Added, Since::Changed))
    }

    fn snapshot(&self, version: &str) -> PathBuf {
        self.wit
            .with_file_name("history")
            .join(format!("{}@{version}.wit", self.package.short))
    }

    fn step(&self, next: &str, from: &str, old: &str) -> Result<Vec<String>, String> {
        let history = self.wit.with_file_name("history");
        let snapshot = self.snapshot(from);
        let kept = !snapshot.exists();
        if kept {
            std::fs::create_dir_all(&history)
                .map_err(|error| format!("{}: {error}", history.display()))?;
            write(&snapshot, old)?;
        }
        write(self.wit, &versioned(self.text, &self.package.version, next))?;
        stubbed(self.folder, self.wit, self.beside).or_else(|reason| {
            write(self.wit, self.text)?;
            if kept {
                drop(std::fs::remove_file(&snapshot));
                drop(std::fs::remove_dir(&history));
            }
            Err(undone(&reason))
        })
    }

    fn raised(
        &self,
        from: &str,
        head: &str,
        to: Option<&str>,
    ) -> Result<Option<Vec<String>>, String> {
        let now = &self.package.version;
        if !still_accepted(from, now) {
            return Ok(None);
        }
        let Since::Changed(what) = self.since(Some(head))? else {
            return Ok(None);
        };
        let next = match to {
            Some(version) => version.to_owned(),
            None => next_version(from)?,
        };
        if next == *now {
            return Ok(None);
        }
        let added = self.step(&next, from, head)?;
        let mut said = vec![format!(
            "Raised {} from {now} to {next}: {what} changed since your last commit.",
            self.package.name
        )];
        if still_accepted(from, &next) {
            said.push(too_low(&what, from, &next)?);
        }
        said.extend(added);
        Ok(Some(said))
    }
}

fn bump_in(folder: &Path, to: Option<String>) -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let wit = package_wit(folder)?;
    let beside = wit_dirs(&paths)?;
    let beside: Vec<&Path> = beside.iter().map(PathBuf::as_path).collect();
    let text = read(&wit)?;
    let package = package_of(&text)
        .ok_or_else(|| format!("{} has no versioned package line", wit.display()))?;
    let edited = Edited {
        folder,
        wit: &wit,
        text: &text,
        package: &package,
        beside: &beside,
    };
    let head = committed(folder, &wit);
    let head_version = head
        .as_deref()
        .and_then(package_of)
        .map(|head| head.version);
    if let (Some(head), Some(version)) = (&head, &head_version)
        && let Some(said) = edited.raised(version, head, to.as_deref())?
    {
        println!("{}", said.join("\n"));
        return Ok(ExitCode::SUCCESS);
    }
    let published = head.filter(|_| head_version.as_ref() == Some(&package.version));
    let changed_since_commit = published.as_ref().is_some_and(|head| *head != text);
    if !edited.snapshot(&package.version).exists() && !changed_since_commit {
        let added = stubbed(folder, &wit, &beside)?;
        if !added.is_empty() {
            println!("{}", added.join("\n"));
            return Ok(ExitCode::SUCCESS);
        }
    }
    let bumped = head_version
        .as_ref()
        .is_some_and(|head| *head != package.version);
    if bumped || unchanged_since(&wit.with_file_name("history"), &package, &text) {
        println!(
            "{} is already at {}, past the version wit/history keeps. Change its records, then run mozaic ext bump again to add their upcasters.",
            package.name, package.version
        );
        return Ok(ExitCode::SUCCESS);
    }
    let since = edited.since(published.as_deref())?;
    let next = match &to {
        Some(version) => version.clone(),
        None => stepped(&package.version, &since)?,
    };
    let old = published.as_deref().unwrap_or(&text);
    let added = edited.step(&next, &package.version, old)?;
    println!(
        "Bumped {} to {next}; wit/history/{}@{}.wit keeps {}.",
        package.name, package.short, package.version, package.version
    );
    if let Some(reason) = reason(&package.version, &next, &since, to.is_some()) {
        println!("{reason}");
    }
    if !added.is_empty() {
        println!("{}", added.join("\n"));
    } else if matches!(since, Since::Unedited | Since::Uncompared) {
        println!("Change its records now, then run mozaic ext bump again to add their upcasters.");
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn still_accepted(from: &str, to: &str) -> bool {
    match (version(from), version(to)) {
        (Some(old), Some(new)) => from != to && accepts(old, new),
        _ => false,
    }
}

fn stepped(version: &str, since: &Since) -> Result<String, String> {
    match since {
        Since::Added if before_1(version) => next_patch(version),
        _ => next_version(version),
    }
}

fn reason(from: &str, to: &str, since: &Since, asked: bool) -> Option<String> {
    let level = level(version(from)?, version(to)?);
    match since {
        Since::Uncompared => Some(format!(
            "It's a {level}: there's no commit to compare it with, so nothing shows that it only adds."
        )),
        Since::Changed(what) if still_accepted(from, to) => too_low(what, from, to).ok(),
        Since::Changed(what) => Some(format!(
            "It's a {level}: {what} changed, so extensions that use it need to allow {to}."
        )),
        _ if still_accepted(from, to) => Some(format!(
            "It's a {level}: nothing that was there changed, so extensions that use it keep loading."
        )),
        _ if asked => None,
        _ if before_1(from) => Some(format!(
            "Nothing has changed yet, so this is a {level}. If you only add things, change the WIT first and bump after, or pass --to {}.",
            next_patch(from).ok()?
        )),
        _ => Some(format!(
            "It's a {level}, as every bump is from 1.0 on, so extensions that use it need to allow {to}."
        )),
    }
}

fn too_low(what: &str, from: &str, to: &str) -> Result<String, String> {
    Ok(format!(
        "{what} changed, so this needs {}, not {to}: extensions that use it load beside {to} as if nothing had.",
        next_version(from)?
    ))
}

fn level(from: Version, to: Version) -> &'static str {
    if from.0 != to.0 {
        "major version"
    } else if from.1 != to.1 {
        "minor version"
    } else {
        "patch"
    }
}

fn undone(reason: &str) -> String {
    if reason.contains(" was removed in ") {
        format!(
            "{reason}, so nothing was bumped. While nobody else has this extension, commit the change instead, since the check compares a shape with your last commit; once it's shared, keep the fact and stop recording it"
        )
    } else {
        format!("{reason}, so nothing was bumped")
    }
}

pub(crate) fn package_wit(folder: &Path) -> Result<PathBuf, String> {
    let dir = folder.join("wit");
    let mut wits: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "wit"))
        .collect();
    wits.sort();
    let named = folder
        .file_name()
        .map(|name| dir.join(format!("{}.wit", name.to_string_lossy())));
    match (wits.as_slice(), named) {
        ([only], _) => Ok(only.clone()),
        (_, Some(named)) if wits.contains(&named) => Ok(named),
        _ => Err(format!(
            "{} needs one WIT file, or one named for the folder",
            dir.display()
        )),
    }
}

pub(crate) fn package_in(folder: &Path) -> Option<Package> {
    package_of(&read(&package_wit(folder).ok()?).ok()?)
}

pub(crate) fn wit_dirs(paths: &Paths) -> Result<Vec<PathBuf>, String> {
    let mut dirs =
        mozaic_witgen::repo_wit_dirs(&paths.sdk).map_err(|error| format!("{error:#}"))?;
    dirs.extend(
        mozaic_witgen::extension_wit_dirs_beside(&paths.your_extensions(), &paths.installed())
            .map_err(|error| format!("{error:#}"))?,
    );
    Ok(dirs)
}

pub(crate) fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub(crate) fn package_of(text: &str) -> Option<Package> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(PACKAGE))?;
    let named = line.strip_prefix(PACKAGE)?.trim_end_matches(';').trim();
    let (name, version) = named.split_once('@')?;
    Some(Package {
        name: name.to_owned(),
        short: name.rsplit(':').next().unwrap_or(name).to_owned(),
        version: version.to_owned(),
    })
}

fn versioned(text: &str, from: &str, to: &str) -> String {
    text.lines()
        .map(|line| {
            if line.trim().starts_with(PACKAGE) {
                line.replace(&format!("@{from};"), &format!("@{to};"))
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + if text.ends_with('\n') { "\n" } else { "" }
}

fn numbers(text: &str) -> Result<Version, String> {
    version(text).ok_or_else(|| format!("{text} isn't a version like 0.1.0"))
}

fn before_1(text: &str) -> bool {
    version(text).is_some_and(|(major, _, _)| major == 0)
}

pub fn next_version(version: &str) -> Result<String, String> {
    Ok(match numbers(version)? {
        (0, minor, _) => format!("0.{}.0", minor + 1),
        (major, _, _) => format!("{}.0.0", major + 1),
    })
}

fn next_patch(version: &str) -> Result<String, String> {
    let (major, minor, patch) = numbers(version)?;
    Ok(format!("{major}.{minor}.{}", patch + 1))
}

pub(crate) fn committed(folder: &Path, wit: &Path) -> Option<String> {
    let inside = wit.strip_prefix(folder).ok()?;
    let shown = git::output(
        folder,
        &["show", &format!("HEAD:./{}", inside.display())],
        &[],
    )
    .ok()?;
    String::from_utf8(shown).ok()
}

fn unchanged_since(history: &Path, package: &Package, text: &str) -> bool {
    let newest = kept_versions(history, &package.short).into_iter().max();
    let Some(newest) = newest.and_then(|(_, path)| std::fs::read_to_string(path).ok()) else {
        return false;
    };
    let Some(kept) = package_of(&newest) else {
        return false;
    };
    versioned(&newest, &kept.version, &package.version) == text
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn upcasters_at(source: &str) -> Option<usize> {
    let mut at = 0;
    source.split_inclusive('\n').find_map(|line| {
        let start = at;
        at += line.len();
        let trimmed = line.trim_start();
        (trimmed.starts_with("impl ") && trimmed.contains(UPCASTERS))
            .then(|| start + line.len() - trimmed.len())
    })
}

pub fn with_stubs(source: &str, stubs: &[String]) -> Option<String> {
    let start = upcasters_at(source)?;
    let open = start + source[start..].find('{')?;
    let mut depth = 0;
    let mut close = None;
    for (at, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + at);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let inside = source[open + 1..close].trim();
    let added = stubs.join("\n");
    Some(if inside.is_empty() {
        format!("{}{{\n{added}}}{}", &source[..open], &source[close + 1..])
    } else {
        format!("{}\n{added}{}", &source[..close], &source[close..])
    })
}

fn stubbed(folder: &Path, wit: &Path, beside: &[&Path]) -> Result<Vec<String>, String> {
    let upcasters = mozaic_witgen::upcasters(wit, beside).map_err(|error| format!("{error:#}"))?;
    let mut files = Vec::new();
    sources(&folder.join("src"), &mut files);
    files.sort();
    let texts: Vec<(PathBuf, String)> = files
        .into_iter()
        .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect();
    let missing: Vec<&mozaic_witgen::Upcaster> = upcasters
        .iter()
        .filter(|upcaster| {
            let written = format!("fn {}(", upcaster.method);
            !texts.iter().any(|(_, text)| text.contains(&written))
        })
        .collect();
    if missing.is_empty() {
        return Ok(Vec::new());
    }
    let stubs: Vec<String> = missing
        .iter()
        .map(|upcaster| upcaster.stub.clone())
        .collect();
    let methods: Vec<&str> = missing
        .iter()
        .map(|upcaster| upcaster.method.as_str())
        .collect();
    let Some((path, text)) = texts.iter().find(|(_, text)| upcasters_at(text).is_some()) else {
        return Err(format!(
            "{} needs these upcasters, and no file in src has an `impl Upcasters for` to put them in:\n{}",
            folder.display(),
            stubs.join("\n")
        ));
    };
    let changed = with_stubs(text, &stubs).ok_or_else(|| {
        format!(
            "couldn't find where `impl Upcasters` ends in {}",
            path.display()
        )
    })?;
    write(path, &changed)?;
    let inside = path.strip_prefix(folder).unwrap_or(path);
    Ok(vec![format!(
        "Added {} to {}: each keeps the fields both versions share, and the build points at the rest.",
        methods.join(", "),
        inside.display()
    )])
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use mozaicd::Paths;

    use super::{
        Package, Since, bump, next_version, reason, stepped, unchanged_since, wit_dirs, with_stubs,
    };
    use crate::downloads;

    #[test]
    fn a_download_isnt_bumped_and_keeps_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let folder = downloads::installed(dir.path(), "kim:queue", "0.3.0");
        let before = downloads::snapshot(dir.path());
        for args in [vec![], vec!["--to".to_owned(), "1.0.0".to_owned()]] {
            let given = std::iter::once(folder.display().to_string()).chain(args);
            assert_eq!(
                bump(&given.collect::<Vec<_>>()).unwrap_err(),
                "kim:queue is a download; mozaic ext fork kim:queue makes your own copy to change"
            );
        }
        assert_eq!(downloads::snapshot(dir.path()), before);
    }

    #[test]
    fn a_build_sees_a_downloads_types_until_a_folder_of_yours_holds_its_package() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        let beside = || -> Vec<PathBuf> {
            let dirs = wit_dirs(&paths).unwrap();
            dirs.into_iter().skip(1).collect()
        };
        let theirs = downloads::installed(&paths.data, "kim:queue", "0.3.0");
        assert_eq!(beside(), [theirs.join("wit")]);
        let yours = paths.your_extensions().join("queue");
        downloads::holding(&yours, "kim:queue", "0.4.0");
        assert_eq!(beside(), [yours.join("wit")]);
    }

    #[test]
    fn a_version_bumps_its_minor_before_1_and_its_major_after() {
        assert_eq!(next_version("0.8.0").unwrap(), "0.9.0");
        assert_eq!(next_version("0.1.3").unwrap(), "0.2.0");
        assert_eq!(next_version("1.4.2").unwrap(), "2.0.0");
        assert!(next_version("one").is_err());
    }

    fn changed() -> Since {
        Since::Changed("me:notes/note-taken".to_owned())
    }

    #[test]
    fn only_adding_before_1_is_a_patch_and_everything_else_is_as_it_was() {
        for (version, since, next) in [
            ("0.13.0", Since::Added, "0.13.1"),
            ("0.13.0", changed(), "0.14.0"),
            ("0.13.0", Since::Unedited, "0.14.0"),
            ("0.13.0", Since::Uncompared, "0.14.0"),
            ("0.13.1", Since::Added, "0.13.2"),
            ("0.13.1", changed(), "0.14.0"),
            ("1.4.2", Since::Added, "2.0.0"),
            ("1.4.2", changed(), "2.0.0"),
            ("1.4.2", Since::Unedited, "2.0.0"),
        ] {
            assert_eq!(stepped(version, &since).unwrap(), next, "{version}");
        }
        assert!(stepped("one", &Since::Added).is_err());
    }

    #[test]
    fn bump_says_why_it_chose_the_version() {
        let said = |from: &str, to: &str, since: Since, asked: bool| {
            reason(from, to, &since, asked).unwrap_or_default()
        };
        assert_eq!(
            said("0.13.0", "0.13.1", Since::Added, false),
            "It's a patch: nothing that was there changed, so extensions that use it keep loading."
        );
        assert_eq!(
            said("0.13.0", "0.14.0", changed(), false),
            "It's a minor version: me:notes/note-taken changed, so extensions that use it need to allow 0.14.0."
        );
        assert_eq!(
            said("0.13.0", "0.14.0", Since::Unedited, false),
            "Nothing has changed yet, so this is a minor version. If you only add things, change the WIT first and bump after, or pass --to 0.13.1."
        );
        assert_eq!(
            said("0.13.0", "0.14.0", Since::Uncompared, false),
            "It's a minor version: there's no commit to compare it with, so nothing shows that it only adds."
        );
        assert_eq!(
            said("1.4.2", "2.0.0", changed(), false),
            "It's a major version: me:notes/note-taken changed, so extensions that use it need to allow 2.0.0."
        );
        assert_eq!(
            said("1.4.2", "2.0.0", Since::Added, false),
            "It's a major version, as every bump is from 1.0 on, so extensions that use it need to allow 2.0.0."
        );
    }

    #[test]
    fn a_version_you_name_that_doesnt_fit_the_change_is_said() {
        let said = |from: &str, to: &str, since: Since| reason(from, to, &since, true);
        assert_eq!(
            said("0.13.0", "0.13.1", changed()).unwrap(),
            "me:notes/note-taken changed, so this needs 0.14.0, not 0.13.1: extensions that use it load beside 0.13.1 as if nothing had."
        );
        assert_eq!(
            said("1.4.2", "1.5.0", changed()).unwrap(),
            "me:notes/note-taken changed, so this needs 2.0.0, not 1.5.0: extensions that use it load beside 1.5.0 as if nothing had."
        );
        assert_eq!(
            said("1.4.2", "1.4.3", Since::Added).unwrap(),
            "It's a patch: nothing that was there changed, so extensions that use it keep loading."
        );
        assert_eq!(said("0.13.0", "0.14.0", Since::Added), None);
        assert_eq!(said("0.13.0", "0.14.0", Since::Unedited), None);
    }

    #[test]
    fn the_newest_history_file_is_the_one_with_the_highest_version() {
        let dir = tempfile::tempdir().unwrap();
        let wit = |version: &str, fields: &str| {
            format!(
                "package me:notes@{version};\n\ninterface facts {{\n  record note-taken {{\n    {fields}\n  }}\n}}\n"
            )
        };
        let keep = |version: &str, fields: &str| {
            std::fs::write(
                dir.path().join(format!("notes@{version}.wit")),
                wit(version, fields),
            )
            .unwrap();
        };
        keep("0.9.0", "text: string,");
        keep("0.13.0", "text: string, pinned: bool,");
        let package = Package {
            name: "me:notes".to_owned(),
            short: "notes".to_owned(),
            version: "0.14.0".to_owned(),
        };
        let unchanged =
            |fields: &str| unchanged_since(dir.path(), &package, &wit("0.14.0", fields));
        assert!(unchanged("text: string, pinned: bool,"));
        assert!(!unchanged("text: string,"));
    }

    #[test]
    fn stubs_go_inside_impl_upcasters_whether_its_empty_or_not() {
        let stub = "    fn started_0_1_0(old: v0_1_0::Started) -> Started {\n        Started {\n        }\n    }\n".to_owned();
        assert_eq!(
            with_stubs(
                "impl Upcasters for Notes {}\n\nfn after() {}\n",
                std::slice::from_ref(&stub)
            )
            .unwrap(),
            format!("impl Upcasters for Notes {{\n{stub}}}\n\nfn after() {{}}\n")
        );
        let written = "impl Upcasters for Notes {\n    fn old_0_1_0(old: v0_1_0::Old) -> Old {\n        Old { a: old.a }\n    }\n}\n";
        let both = with_stubs(written, std::slice::from_ref(&stub)).unwrap();
        assert_eq!(
            both,
            format!(
                "impl Upcasters for Notes {{\n    fn old_0_1_0(old: v0_1_0::Old) -> Old {{\n        Old {{ a: old.a }}\n    }}\n\n{stub}}}\n"
            )
        );
        let named = "impl mozaic_notes::Upcasters for Notes {}\n";
        assert_eq!(
            with_stubs(named, std::slice::from_ref(&stub)).unwrap(),
            format!("impl mozaic_notes::Upcasters for Notes {{\n{stub}}}\n")
        );
        assert!(with_stubs("fn nothing() {}", &[stub]).is_none());
    }
}
