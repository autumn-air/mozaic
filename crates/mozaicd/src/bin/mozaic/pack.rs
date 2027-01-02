use std::collections::btree_map::Entry;
use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaicd::Paths;

use crate::build::{self, Folders, Packing, Profile, Report};
use crate::ext::shell_word;
use crate::package::{self, Asked, Files, Held, Kind, Release};
use crate::{engines, git, source};

pub const PACKING: &str = "packing";
const PACKED: &str = "packed";
const LOCK: &str = ".lock";
const CODE: [&str; 2] = ["folds.wasm", "reactor.wasm"];
const LINK: &str = "120000";
const PICTURES: &str = "screenshots/";

#[derive(Debug, PartialEq, Eq)]
struct Committed {
    path: String,
    link: bool,
    hidden_by: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
struct Source {
    folder: PathBuf,
    repo: String,
    commit: String,
    files: Vec<Committed>,
}

struct Packed {
    folder: PathBuf,
    release: Release,
    left_out: Vec<String>,
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let (folder, into) = build::given(args)?;
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let source = Source::of(&folder)?;
    let packing = Packing {
        target: paths.cache.join(PACKING),
        folders: folders(
            &paths,
            &folder,
            std::env::var_os("CARGO_HOME"),
            std::env::var_os("RUSTUP_HOME"),
        ),
    };
    let built = temporary()?;
    let alone = alone(&packing.target)?;
    build::built(
        &folder,
        built.path(),
        Report::Human,
        Profile::Release,
        Some(&packing),
    )
    .map_err(|problems| problems.summary())?;
    drop(alone);
    if Source::of(&folder)? != source {
        return Err(format!(
            "{} changed while it was being built; run it again",
            folder.display()
        ));
    }
    let packed = packed(
        &paths,
        &source,
        built.path(),
        &packing.folders,
        into.as_deref(),
    )?;
    print!("{}", said(&packed));
    Ok(ExitCode::SUCCESS)
}

fn temporary() -> Result<tempfile::TempDir, String> {
    tempfile::tempdir().map_err(|error| format!("making a temporary folder: {error}"))
}

fn alone(target: &Path) -> Result<File, String> {
    let lock = target.join(LOCK);
    let failed = |error: std::io::Error| format!("{}: {error}", lock.display());
    std::fs::create_dir_all(target).map_err(failed)?;
    let file = File::create(&lock).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => return Ok(file),
        Err(TryLockError::WouldBlock) => {
            eprintln!("waiting for another mozaic ext pack to finish building");
        }
        Err(TryLockError::Error(error)) => return Err(failed(error)),
    }
    file.lock().map_err(failed)?;
    Ok(file)
}

fn folders(
    paths: &Paths,
    folder: &Path,
    cargo: Option<OsString>,
    rustup: Option<OsString>,
) -> Folders {
    let or_in_home = |given: Option<OsString>, usual: &str| {
        given.map_or_else(|| paths.home.join(usual), PathBuf::from)
    };
    Folders::new(vec![
        (paths.home.clone(), "/home"),
        (paths.cache.clone(), "/cache"),
        (or_in_home(cargo, ".cargo"), "/cargo"),
        (or_in_home(rustup, ".rustup"), "/rustup"),
        (paths.sdk.clone(), "/mozaic"),
        (folder.to_owned(), "/extension"),
    ])
}

impl Source {
    fn of(folder: &Path) -> Result<Self, String> {
        let shown = folder.display();
        let git = |args: &[&str]| git::run_outside_hooks(folder, args);
        let top = git(&["rev-parse", "--show-toplevel"]).map_err(|_| {
            format!(
                "{shown} isn't a git repository, and a release names the commit it was built from"
            )
        })?;
        let real = folder
            .canonicalize()
            .map_err(|error| format!("{shown}: {error}"))?;
        if Path::new(&top) != real {
            return Err(format!(
                "{shown} isn't the top of its git repository, {top}; a release is for an extension with a repository of its own"
            ));
        }
        let repo = git(&["remote", "get-url", "origin"])
            .ok()
            .and_then(|origin| package::address(&origin))
            .ok_or_else(|| {
                format!("{shown} has no origin on GitHub, such as https://github.com/kim/github-prs, for a release to be on")
            })?;
        let changed = git(&[
            "status",
            "--porcelain",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ])?;
        if !changed.is_empty() {
            return Err(
                "commit your changes first, so the release names the commit it was built from"
                    .to_owned(),
            );
        }
        let files: Vec<Committed> = git(&["ls-files", "-v", "--stage", "-z"])?
            .split('\0')
            .filter_map(committed)
            .collect();
        refuse_hidden(&files)?;
        Ok(Source {
            folder: real,
            repo,
            commit: git(&["rev-parse", "HEAD"])?,
            files,
        })
    }
}

fn committed(line: &str) -> Option<Committed> {
    let (about, path) = line.split_once('\t')?;
    let (mark, about) = about.split_once(' ')?;
    Some(Committed {
        path: path.to_owned(),
        link: about.starts_with(LINK),
        hidden_by: hidden_by(mark),
    })
}

fn hidden_by(mark: &str) -> Option<&'static str> {
    match mark {
        "S" | "s" => Some("skip-worktree"),
        _ if mark.starts_with(|one: char| one.is_ascii_lowercase()) => Some("assume-unchanged"),
        _ => None,
    }
}

fn refuse_hidden(files: &[Committed]) -> Result<(), String> {
    let hidden = files
        .iter()
        .find_map(|file| Some((&file.path, file.hidden_by?)));
    hidden.map_or(Ok(()), |(path, flag)| {
        Err(format!(
            "git was told to hide changes to {path}; run git update-index --no-{flag} {}, then commit what changed",
            shell_word(Path::new(path))
        ))
    })
}

fn read(folder: &Path, path: &str) -> Result<Vec<u8>, String> {
    let file = folder.join(path);
    std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))
}

fn from_built(built: &Path) -> Result<Held, String> {
    let wit = built.join("wit");
    let wits = std::fs::read_dir(&wit)
        .map_err(|error| format!("{}: {error}", wit.display()))?
        .flatten()
        .map(|entry| format!("wit/{}", entry.file_name().to_string_lossy()))
        .filter(|path| Kind::of(path) == Some(Kind::Wit));
    let code = CODE
        .into_iter()
        .filter(|path| built.join(path).is_file())
        .map(str::to_owned);
    std::iter::once(package::MANIFEST.to_owned())
        .chain(wits)
        .chain(code)
        .map(|path| Ok((path.clone(), read(built, &path)?)))
        .collect()
}

fn add_committed(files: &mut Held, source: &Source) -> Result<(), String> {
    for Committed { path, link, .. } in &source.files {
        if !matches!(
            Kind::of(path),
            Some(Kind::History | Kind::Words | Kind::Picture)
        ) {
            continue;
        }
        if *link {
            return Err(format!(
                "{path} is a link, and a release holds only plain files; commit a copy of what it links to"
            ));
        }
        files.insert(path.clone(), read(&source.folder, path)?);
    }
    Ok(())
}

fn add_engines(files: &mut Held, source: &Source) -> Result<(), String> {
    for path in package::engine_files(&package::manifest(files)?) {
        if let Entry::Vacant(missing) = files.entry(path) {
            let bytes = engines::read(&source.folder, missing.key())?;
            missing.insert(bytes);
        }
    }
    Ok(())
}

fn left_out(source: &Source) -> Vec<String> {
    source
        .files
        .iter()
        .map(|file| &file.path)
        .filter(|path| {
            path.strip_prefix(PICTURES)
                .is_some_and(|name| !name.starts_with('.'))
                && Kind::of(path).is_none()
        })
        .cloned()
        .collect()
}

fn stays_here(files: &Held, here: &Folders) -> Result<(), String> {
    for (path, bytes) in files {
        let named = here
            .iter()
            .map(|(folder, _)| folder)
            .find(|folder| names(bytes, folder));
        if let Some(folder) = named {
            return Err(format!(
                "{path} names {}, a folder on this Mac, which everyone who installs it could read; an env! of a folder in its code does that, and so does an engine built without rustc's --remap-path-prefix",
                folder.display()
            ));
        }
    }
    Ok(())
}

fn names(bytes: &[u8], folder: &Path) -> bool {
    let folder = folder.as_os_str().as_encoded_bytes();
    bytes
        .iter()
        .enumerate()
        .any(|(at, byte)| *byte == b'/' && bytes[at..].starts_with(folder))
}

fn packed(
    paths: &Paths,
    source: &Source,
    built: &Path,
    here: &Folders,
    into: Option<&Path>,
) -> Result<Packed, String> {
    let mut files = from_built(built)?;
    add_committed(&mut files, source)?;
    add_engines(&mut files, source)?;
    stays_here(&files, here)?;
    let archive = package::archived(&files)?;
    let release = Release::of(&files, &source.repo, &source.commit, &archive)?;
    let asked = Asked::Release {
        repo: release.repo.clone(),
        tag: release.tag(),
    };
    let made = Files {
        description: release.written()?,
        archive,
    };
    let opened = temporary()?;
    package::verify(
        paths,
        &asked,
        &made,
        &opened.path().join("files"),
        &opened.path().join("compiled"),
    )?;
    let folder = into.map_or_else(|| usual_folder(paths, &release), Path::to_path_buf);
    write(&folder, &made)?;
    Ok(Packed {
        folder,
        release,
        left_out: left_out(source),
    })
}

fn usual_folder(paths: &Paths, release: &Release) -> PathBuf {
    paths.cache.join(PACKED).join(format!(
        "{}-{}",
        release.package.replace(':', "-"),
        release.version
    ))
}

fn write(folder: &Path, made: &Files) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    for (name, bytes) in [
        (package::ARCHIVE, &made.archive),
        (package::DESCRIPTION, &made.description),
    ] {
        let file = folder.join(name);
        std::fs::write(&file, bytes).map_err(|error| format!("{}: {error}", file.display()))?;
    }
    Ok(())
}

fn said(packed: &Packed) -> String {
    let Packed {
        folder,
        release,
        left_out,
    } = packed;
    let files = [package::ARCHIVE, package::DESCRIPTION].map(|name| folder.join(name));
    let mut out: String = left_out
        .iter()
        .map(|path| {
            format!(
                "left out {path}: a release's pictures are the png, jpg, jpeg, gif, and svg files directly in {PICTURES}\n"
            )
        })
        .collect();
    out.push_str(&format!(
        "packed {} {} at {}\n",
        release.package,
        release.version,
        source::short(&release.commit)
    ));
    for file in &files {
        out.push_str(&format!("  {}\n", file.display()));
    }
    out.push_str(&format!(
        "Push that commit, then attach both files to a release:\n  gh release create {} --target {} {}\nTry it first with: mozaic ext add {} --prebuilt\n",
        release.tag(),
        release.commit,
        files.map(|file| shell_word(&file)).join(" "),
        shell_word(folder)
    ));
    out
}

#[cfg(test)]
#[path = "pack_tests.rs"]
mod tests;
