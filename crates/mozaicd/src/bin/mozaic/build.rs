use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use mozaic_witgen::{Catalog, WitPackage};
use mozaicd::{BUILDING, Paths, write_extensions_workspace};
use serde::Serialize;
use serde_json::Value;

const CARGO: &str = "Cargo.toml";
const BUILT: [&str; 2] = ["folds.wasm", "reactor.wasm"];
const FOLDS_BUILD: &str = "folds/build";
pub(crate) const REACTOR_BUILD: &str = "reactor/build";
const FOLDS_TARGET: &str = "wasm32-unknown-unknown";
const REACTOR_TARGET: &str = "wasm32-wasip2";
const FOLDS_STACK: &str = "-C link-arg=-zstack-size=65536";
const RELEASE: &str = "--release";
const FOLDS_FEATURES: [&str; 3] = ["--no-default-features", "--features", "folds"];
const REACTOR_FEATURES: [&str; 3] = ["--no-default-features", "--features", "reactor"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Quick,
    Release,
}

impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Profile::Quick => "fold-quick",
            Profile::Release => "fold",
        }
    }

    fn settings(self) -> [&'static str; 5] {
        match self {
            Profile::Quick => [
                "profile.fold-quick.inherits=\"release\"",
                "profile.fold-quick.opt-level=\"s\"",
                "profile.fold-quick.lto=false",
                "profile.fold-quick.codegen-units=16",
                "profile.fold-quick.strip=true",
            ],
            Profile::Release => [
                "profile.fold.inherits=\"release\"",
                "profile.fold.opt-level=\"s\"",
                "profile.fold.lto=true",
                "profile.fold.codegen-units=1",
                "profile.fold.strip=true",
            ],
        }
    }
}

struct Crate {
    name: String,
    reactor: bool,
}

const PREPARE: &str = "--prepare";
const WARM: &str = "--warm";
const WARM_TEMPLATE: &str = "sidebar-app";
const WARM_FOLDER: &str = "warm-up";
const WARM_STAMP: &str = "warm-stamp";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Human,
    Json,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Location {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Problem {
    pub message: String,
    pub at: Option<Location>,
}

pub struct Problems(pub Vec<Problem>);

impl From<String> for Problems {
    fn from(message: String) -> Self {
        Problems(vec![Problem { message, at: None }])
    }
}

impl Problems {
    fn summary(&self) -> String {
        let messages: Vec<&str> = self
            .0
            .iter()
            .map(|problem| problem.message.as_str())
            .collect();
        messages.join("; ")
    }
}

const WATCH: &str = "--watch";
const JSON: &str = "--json";

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    let report = if flag(JSON) {
        Report::Json
    } else {
        Report::Human
    };
    let profile = if flag(RELEASE) {
        Profile::Release
    } else {
        Profile::Quick
    };
    let rest: Vec<String> = args
        .iter()
        .filter(|arg| *arg != WATCH && *arg != JSON && *arg != RELEASE)
        .cloned()
        .collect();
    if flag(WARM) {
        return warm(profile).map(|()| ExitCode::SUCCESS);
    }
    if flag(PREPARE) {
        let folders: Vec<&String> = rest.iter().filter(|arg| *arg != PREPARE).collect();
        return prepare(&folders, profile).map(|()| ExitCode::SUCCESS);
    }
    let (folder, into) = arguments(&rest)?;
    if flag(WATCH) {
        return crate::watch::watch(&folder, &into, report, profile);
    }
    Ok(if crate::watch::once(&folder, &into, report, profile) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn arguments(args: &[String]) -> Result<(PathBuf, PathBuf), String> {
    let (given, into) = match args {
        [] => (".", None),
        [folder] => (folder.as_str(), None),
        [flag, into] if flag == "--into" => (".", Some(into)),
        [folder, flag, into] if flag == "--into" => (folder.as_str(), Some(into)),
        _ => return Err(crate::USAGE.to_owned()),
    };
    let folder = Path::new(given)
        .canonicalize()
        .map_err(|error| format!("{given}: {error}"))?;
    if !folder.join("mozaic.toml").is_file() {
        return Err(format!(
            "{} has no mozaic.toml, so it isn't an extension",
            folder.display()
        ));
    }
    let Some(into) = into else {
        return Ok((folder.clone(), folder));
    };
    let into = PathBuf::from(into);
    refuse_overlap(&folder, &into)?;
    Ok((folder, into))
}

fn resolve_existing(path: &Path) -> PathBuf {
    let mut missing = Vec::new();
    let mut at = path.to_path_buf();
    loop {
        if let Ok(found) = at.canonicalize() {
            return missing
                .iter()
                .rev()
                .fold(found, |built, part| built.join(part));
        }
        match (at.file_name().map(ToOwned::to_owned), at.parent()) {
            (Some(name), Some(parent)) => {
                missing.push(name);
                at = if parent.as_os_str().is_empty() {
                    PathBuf::from(".")
                } else {
                    parent.to_path_buf()
                };
            }
            _ => return path.to_path_buf(),
        }
    }
}

fn refuse_overlap(folder: &Path, into: &Path) -> Result<(), String> {
    let resolved = resolve_existing(into);
    if !(resolved.starts_with(folder) || folder.starts_with(&resolved)) {
        return Ok(());
    }
    let through = if resolved == into {
        String::new()
    } else {
        format!(" (through a link: {})", resolved.display())
    };
    let what = if resolved == folder {
        "is the extension's own folder"
    } else if resolved.starts_with(folder) {
        "is inside the extension's folder"
    } else {
        "contains the extension's folder"
    };
    Err(format!(
        "--into {}{through} {what}, and building there would overwrite its source; build into another folder and copy the .wasm files in.",
        into.display()
    ))
}

struct Building(PathBuf);

impl Drop for Building {
    fn drop(&mut self) {
        drop(std::fs::remove_file(&self.0));
    }
}

pub fn mark_building(into: &Path) -> Result<(), String> {
    let marker = into.join(BUILDING);
    std::fs::write(&marker, "").map_err(|error| format!("{}: {error}", marker.display()))
}

pub fn build(folder: &Path, into: &Path) -> Result<(), String> {
    build_reporting(folder, into, Report::Human, Profile::Quick)
        .map(drop)
        .map_err(|problems| problems.summary())
}

pub fn build_reporting(
    folder: &Path,
    into: &Path,
    report: Report,
    profile: Profile,
) -> Result<Vec<Problem>, Problems> {
    built(folder, into, report, profile)?;
    Ok(warnings(folder))
}

pub fn built(folder: &Path, into: &Path, report: Report, profile: Profile) -> Result<(), Problems> {
    if crate::panel::is_panel(folder) {
        return crate::panel::built_panel(folder, into, report, profile);
    }
    if !folder.join(CARGO).is_file() {
        return data_only(folder, into);
    }
    write_workspace_if_yours(folder)?;
    std::fs::create_dir_all(into).map_err(|error| format!("{}: {error}", into.display()))?;
    mark_building(into)?;
    let _building = Building(into.join(BUILDING));
    let krate = read_crate(folder)?;
    let (target, root) = metadata(folder)?;
    let artifact = krate.name.replace('-', "_");
    let cargo = |dir: &Path| Cargo {
        folder,
        root: &root,
        target_dir: dir.to_owned(),
        report,
        profile,
    };
    let (folds_dir, reactor_dir) = target_folders(&target);
    let folds = || -> Result<(), Problems> {
        let cargo = cargo(&folds_dir);
        cargo.build_folds(&krate)?;
        let folds = into.join("folds.wasm");
        run_tool(
            Command::new("wasm-tools")
                .args(["component", "new"])
                .arg(
                    folds_dir
                        .join(FOLDS_TARGET)
                        .join(profile.name())
                        .join(format!("{artifact}.wasm")),
                )
                .arg("-o")
                .arg(&folds),
            "wasm-tools component new",
        )?;
        Ok(refuse_imports(&folds)?)
    };
    let reactor = || -> Result<(), Problems> {
        if !krate.reactor {
            return Ok(());
        }
        cargo(&reactor_dir).build_reactor(&krate)?;
        Ok(copy(
            &reactor_dir
                .join(REACTOR_TARGET)
                .join(profile.name())
                .join(format!("{artifact}.wasm")),
            &into.join("reactor.wasm"),
        )?)
    };
    let (folded, reacted) = std::thread::scope(|scope| {
        let reactor = scope.spawn(reactor);
        let folded = folds();
        (
            folded,
            reactor.join().unwrap_or_else(|_| {
                Err(Problems::from(
                    "the reactor build stopped unexpectedly".to_owned(),
                ))
            }),
        )
    });
    let mut problems = Vec::new();
    for outcome in [folded, reacted] {
        if let Err(Problems(found)) = outcome {
            problems.extend(found);
        }
    }
    if !problems.is_empty() {
        return Err(Problems(problems));
    }
    if into != folder {
        copy_package(folder, into)?;
    }
    Ok(())
}

struct Preparing {
    folder: PathBuf,
    root: PathBuf,
    krate: Crate,
    folds_dir: PathBuf,
    reactor_dir: PathBuf,
}

impl Preparing {
    fn of(given: &str) -> Result<Option<Self>, String> {
        let folder = Path::new(given)
            .canonicalize()
            .map_err(|error| format!("{given}: {error}"))?;
        if !folder.join(CARGO).is_file() {
            return Ok(None);
        }
        let krate = read_crate(&folder)?;
        let (target, root) = metadata(&folder)?;
        let (folds_dir, reactor_dir) = target_folders(&target);
        Ok(Some(Preparing {
            folder,
            root,
            krate,
            folds_dir,
            reactor_dir,
        }))
    }

    fn cargo(&self, target_dir: &Path, profile: Profile) -> Cargo<'_> {
        Cargo {
            folder: &self.folder,
            root: &self.root,
            target_dir: target_dir.to_owned(),
            report: Report::Human,
            profile,
        }
    }
}

fn prepare(folders: &[&String], profile: Profile) -> Result<(), String> {
    let crates = folders
        .iter()
        .filter_map(|given| Preparing::of(given).transpose())
        .collect::<Result<Vec<_>, _>>()?;
    at_once(
        &crates,
        |one| {
            one.cargo(&one.folds_dir, profile)
                .build_folds(&one.krate)
                .map_err(|problems| problems.summary())
        },
        |one| {
            one.cargo(&one.reactor_dir, profile)
                .build_reactor(&one.krate)
                .map_err(|problems| problems.summary())
        },
    )
}

fn at_once<T: Sync>(
    all: &[T],
    folds: impl Fn(&T) -> Result<(), String> + Sync,
    reactor: impl Fn(&T) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let failed = AtomicBool::new(false);
    let each = |build: &(dyn Fn(&T) -> Result<(), String> + Sync)| {
        all.iter()
            .take_while(|_| !failed.load(Ordering::Relaxed))
            .try_for_each(build)
            .inspect_err(|_| failed.store(true, Ordering::Relaxed))
    };
    let (folds, reactor) = std::thread::scope(|scope| {
        let reactor = scope.spawn(|| each(&reactor));
        let folds = each(&folds);
        let reactor = reactor
            .join()
            .unwrap_or_else(|_| Err("compiling the reactors stopped".to_owned()));
        (folds, reactor)
    });
    let problems: Vec<String> = [folds, reactor]
        .into_iter()
        .filter_map(Result::err)
        .collect();
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

fn target_folders(target: &Path) -> (PathBuf, PathBuf) {
    (target.join(FOLDS_BUILD), target.join(REACTOR_BUILD))
}

fn warm_stamp(lock: Option<(u64, u64)>, rustc: &str, profile: Profile) -> String {
    let (size, seconds) = lock.unwrap_or_default();
    format!("{size}:{seconds}\n{}\n{}", rustc.trim(), profile.name())
}

fn sdk_lock(sdk: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(sdk.join("Cargo.lock")).ok()?;
    let seconds = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some((meta.len(), seconds))
}

fn rustc_version() -> String {
    Command::new("rustc")
        .arg("-V")
        .stdin(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

pub fn cache_is_warm(paths: &Paths, profile: Profile) -> bool {
    std::fs::read_to_string(paths.cache.join(WARM_STAMP))
        .is_ok_and(|kept| kept == warm_stamp(sdk_lock(&paths.sdk), &rustc_version(), profile))
}

fn warm(profile: Profile) -> Result<(), String> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let template = paths.sdk.join("templates").join(WARM_TEMPLATE);
    if !template.join(CARGO).is_file() || cache_is_warm(&paths, profile) {
        return Ok(());
    }
    let now = warm_stamp(sdk_lock(&paths.sdk), &rustc_version(), profile);
    let root = paths.cache.join(WARM_FOLDER);
    let folder = root.join(WARM_TEMPLATE);
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    crate::scaffold::copy_tree(&template, &folder, &|text: &str| text.to_owned())?;
    mozaicd::write_workspace_in(&paths, &root).map_err(|error| format!("{error:#}"))?;
    prepare(&[&folder.display().to_string()], profile)?;
    let stamp = paths.cache.join(WARM_STAMP);
    std::fs::write(&stamp, now).map_err(|error| format!("{}: {error}", stamp.display()))
}

fn data_only(folder: &Path, into: &Path) -> Result<(), Problems> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let wit = crate::bump::package_wit(folder)?;
    let dirs = crate::bump::wit_dirs(&paths)?;
    let own = wit.parent().map(Path::to_path_buf);
    let beside: Vec<&Path> = dirs.iter().chain(&own).map(PathBuf::as_path).collect();
    let loaded = WitPackage::load_beside(&wit, &beside).map_err(|error| format!("{error:#}"))?;
    let catalog =
        Catalog::new(&loaded.resolve, loaded.package).map_err(|error| format!("{error:#}"))?;
    let name = &loaded.resolve.packages[loaded.package].name;
    let prefix = format!("{}:{}/", name.namespace, name.name);
    if let Some(needs) = catalog
        .entries()
        .keys()
        .find(|entry| entry.starts_with(&prefix))
    {
        return Err(Problems::from(format!(
            "{} has no Cargo.toml, but its WIT has `{needs}`, which needs Rust to fold or answer: add a crate, as the templates have",
            folder.display()
        )));
    }
    std::fs::create_dir_all(into).map_err(|error| format!("{}: {error}", into.display()))?;
    for built in BUILT {
        let stale = into.join(built);
        if stale.is_file() {
            std::fs::remove_file(&stale)
                .map_err(|error| format!("{}: {error}", stale.display()))?;
        }
    }
    if into != folder {
        copy_package(folder, into)?;
    }
    Ok(())
}

pub fn warnings(folder: &Path) -> Vec<Problem> {
    match Paths::from_env().map_err(|error| format!("{error:#}")) {
        Ok(paths) => warned(folder, &paths),
        Err(reason) => vec![unlintable(reason)],
    }
}

fn warned(folder: &Path, paths: &Paths) -> Vec<Problem> {
    match crate::lint::lint(folder, paths) {
        Ok(found) => found.into_iter().map(Problem::from).collect(),
        Err(reason) => vec![unlintable(reason)],
    }
}

fn unlintable(reason: String) -> Problem {
    Problem {
        message: format!("couldn't lint it: {reason}"),
        at: None,
    }
}

pub fn shown(problem: &Problem) -> String {
    match &problem.at {
        Some(at) => format!("{}:{}:{}: {}", at.file, at.line, at.column, problem.message),
        None => problem.message.clone(),
    }
}

fn write_workspace_if_yours(folder: &Path) -> Result<(), String> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let yours = paths.your_extensions().canonicalize().ok();
    let parent = folder
        .parent()
        .and_then(|parent| parent.canonicalize().ok());
    if parent != yours {
        return Ok(());
    }
    write_extensions_workspace(&paths).map_err(|error| format!("{error:#}"))
}

fn read_crate(folder: &Path) -> Result<Crate, String> {
    let path = folder.join("Cargo.toml");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let name = manifest
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        .ok_or_else(|| format!("{} has no package name", path.display()))?;
    let reactor = manifest
        .get("features")
        .and_then(|features| features.get("reactor"))
        .is_some();
    Ok(Crate {
        name: name.to_owned(),
        reactor,
    })
}

fn metadata(folder: &Path) -> Result<(PathBuf, PathBuf), String> {
    let output = Command::new("cargo")
        .stdin(Stdio::null())
        .current_dir(folder)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(folder.join("Cargo.toml"))
        .output()
        .map_err(|error| crate::doctor::unran("cargo metadata", &error))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("reading cargo metadata: {error}"))?;
    let named = |key: &str| {
        metadata[key]
            .as_str()
            .map(PathBuf::from)
            .ok_or_else(|| format!("cargo metadata names no {key}"))
    };
    Ok((named("target_directory")?, named("workspace_root")?))
}

pub(crate) struct Cargo<'a> {
    folder: &'a Path,
    root: &'a Path,
    target_dir: PathBuf,
    report: Report,
    profile: Profile,
}

impl<'a> Cargo<'a> {
    pub(crate) fn new(
        folder: &'a Path,
        root: &'a Path,
        target_dir: PathBuf,
        report: Report,
        profile: Profile,
    ) -> Self {
        Cargo {
            folder,
            root,
            target_dir,
            report,
            profile,
        }
    }

    fn build_folds(&self, krate: &Crate) -> Result<(), Problems> {
        let features: &[&str] = if krate.reactor { &FOLDS_FEATURES } else { &[] };
        self.build(FOLDS_TARGET, features, Some(FOLDS_STACK))
    }

    fn build_reactor(&self, krate: &Crate) -> Result<(), Problems> {
        if !krate.reactor {
            return Ok(());
        }
        self.build(REACTOR_TARGET, &REACTOR_FEATURES, None)
    }

    pub(crate) fn build(
        &self,
        target: &str,
        features: &[&str],
        rustflags: Option<&str>,
    ) -> Result<(), Problems> {
        let mut command = Command::new("cargo");
        command.stdin(Stdio::null()).current_dir(self.folder).args([
            "build",
            "--quiet",
            "--profile",
            self.profile.name(),
            "--target",
            target,
        ]);
        for setting in self.profile.settings() {
            command.args(["--config", setting]);
        }
        command
            .arg("--manifest-path")
            .arg(self.folder.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&self.target_dir)
            .args(features);
        if let Some(flags) = rustflags {
            command.env("RUSTFLAGS", flags);
        }
        let what = format!("cargo build for {target}");
        if self.report == Report::Human {
            return Ok(run_tool(&mut command, &what)?);
        }
        let output = command
            .arg("--message-format=json")
            .output()
            .map_err(|error| crate::doctor::unran(&what, &error))?;
        if output.status.success() {
            return Ok(());
        }
        let found = compiler_errors(&String::from_utf8_lossy(&output.stdout), self.root);
        if found.is_empty() {
            let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(Problems::from(if said.is_empty() {
                format!("{what} failed")
            } else {
                said
            }));
        }
        Err(Problems(found))
    }
}

fn compiler_errors(messages: &str, root: &Path) -> Vec<Problem> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["reason"] == "compiler-message" && line["message"]["level"] == "error")
        .filter(|line| {
            !line["message"]["message"]
                .as_str()
                .is_some_and(|text| text.starts_with("aborting due to"))
        })
        .map(|line| {
            let message = &line["message"];
            let primary = message["spans"]
                .as_array()
                .and_then(|spans| spans.iter().find(|span| span["is_primary"] == true));
            let number = |span: &Value, key: &str| {
                span[key]
                    .as_u64()
                    .and_then(|number| u32::try_from(number).ok())
                    .unwrap_or(0)
            };
            Problem {
                message: message["message"].as_str().unwrap_or_default().to_owned(),
                at: primary.and_then(|span| {
                    Some(Location {
                        file: root.join(span["file_name"].as_str()?).display().to_string(),
                        line: number(span, "line_start"),
                        column: number(span, "column_start"),
                    })
                }),
            }
        })
        .collect()
}

fn refuse_imports(folds: &Path) -> Result<(), String> {
    let output = Command::new("wasm-tools")
        .stdin(Stdio::null())
        .args(["component", "wit"])
        .arg(folds)
        .output()
        .map_err(|error| crate::doctor::unran("wasm-tools component wit", &error))?;
    if String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.starts_with("  import "))
    {
        return Err(format!(
            "{} imports something, and a fold can't import anything (ADR 0019)",
            folds.display()
        ));
    }
    Ok(())
}

const ABOUT: &str = "ABOUT.md";
const SCREENSHOTS: &str = "screenshots";

fn copy_package(folder: &Path, into: &Path) -> Result<(), String> {
    copy(&folder.join("mozaic.toml"), &into.join("mozaic.toml"))?;
    let wit = into.join("wit");
    std::fs::create_dir_all(&wit).map_err(|error| format!("{}: {error}", wit.display()))?;
    for old in wit_files(&wit)? {
        std::fs::remove_file(&old).map_err(|error| format!("{}: {error}", old.display()))?;
    }
    for file in wit_files(&folder.join("wit"))? {
        copy(&file, &wit.join(file.file_name().unwrap_or_default()))?;
    }
    copy_description(folder, into)
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| Some(entry.ok()?.path()))
                .filter(|path| path.is_file())
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn copy_description(folder: &Path, into: &Path) -> Result<(), String> {
    let about = folder.join(ABOUT);
    let kept = into.join(ABOUT);
    if about.is_file() {
        copy(&about, &kept)?;
    } else if kept.is_file() {
        std::fs::remove_file(&kept).map_err(|error| format!("{}: {error}", kept.display()))?;
    }
    let pictures = into.join(SCREENSHOTS);
    for old in files_in(&pictures) {
        std::fs::remove_file(&old).map_err(|error| format!("{}: {error}", old.display()))?;
    }
    let shown = files_in(&folder.join(SCREENSHOTS));
    if shown.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(&pictures)
        .map_err(|error| format!("{}: {error}", pictures.display()))?;
    for file in shown {
        copy(&file, &pictures.join(file.file_name().unwrap_or_default()))?;
    }
    Ok(())
}

fn wit_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    Ok(entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "wit"))
        .collect())
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| format!("copying {} to {}: {error}", from.display(), to.display()))
}

fn run_tool(command: &mut Command, what: &str) -> Result<(), String> {
    let status = command
        .stdin(Stdio::null())
        .status()
        .map_err(|error| crate::doctor::unran(what, &error))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed"))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use super::*;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    #[test]
    fn an_extension_builds_in_its_own_folder_unless_told_where() {
        let git = repo().join("extensions/git");
        let (folder, into) = arguments(&[git.display().to_string()]).unwrap();
        assert_eq!((folder, into), (git.clone(), git.clone()));
        let (_, into) = arguments(&[
            git.display().to_string(),
            "--into".into(),
            "/tmp/out".into(),
        ])
        .unwrap();
        assert_eq!(into, PathBuf::from("/tmp/out"));
    }

    fn meeting(tell: &Sender<()>, hear: &Mutex<Receiver<()>>) -> Result<(), String> {
        tell.send(()).unwrap();
        let heard = hear.lock().unwrap().recv_timeout(Duration::from_secs(10));
        heard.map_err(|_| "the other half never started".to_owned())
    }

    #[test]
    fn preparing_compiles_the_folds_and_the_reactors_at_once() {
        let (to_reactor, from_folds) = channel();
        let (to_folds, from_reactor) = channel();
        let (from_folds, from_reactor) = (Mutex::new(from_folds), Mutex::new(from_reactor));
        let done = at_once(
            &["one"],
            |_| meeting(&to_reactor, &from_reactor),
            |_| meeting(&to_folds, &from_folds),
        );
        assert_eq!(done, Ok(()));
    }

    #[test]
    fn preparing_stops_both_halves_when_one_fails() {
        let built = Mutex::new(Vec::new());
        let done = at_once(
            &["first", "second"],
            |one| Err(format!("{one} broke")),
            |one| {
                built.lock().unwrap().push(*one);
                std::thread::sleep(Duration::from_millis(200));
                Ok(())
            },
        );
        assert_eq!(done, Err("first broke".to_owned()));
        assert!(!built.lock().unwrap().contains(&"second"));
    }

    #[test]
    fn preparing_says_what_broke_in_each_half() {
        let (to_reactor, from_folds) = channel();
        let (to_folds, from_reactor) = channel();
        let (from_folds, from_reactor) = (Mutex::new(from_folds), Mutex::new(from_reactor));
        let done = at_once(
            &["one"],
            |_| meeting(&to_reactor, &from_reactor).and(Err("folds".to_owned())),
            |_| meeting(&to_folds, &from_folds).and(Err("reactor".to_owned())),
        );
        assert_eq!(done, Err("folds; reactor".to_owned()));
    }

    #[test]
    fn folds_and_reactor_build_in_folders_of_their_own_so_cargo_never_makes_one_wait() {
        let (folds, reactor) = target_folders(Path::new("/cache/build"));
        assert_ne!(folds, reactor);
        assert!(folds.starts_with("/cache/build") && reactor.starts_with("/cache/build"));
        assert!(!folds.starts_with(&reactor) && !reactor.starts_with(&folds));
    }

    #[test]
    fn a_warm_stamp_changes_with_the_sdk_lock_the_compiler_and_the_profile() {
        let base = warm_stamp(Some((10, 5)), "rustc 1.99\n", Profile::Quick);
        assert_eq!(
            base,
            warm_stamp(Some((10, 5)), "rustc 1.99", Profile::Quick)
        );
        assert_ne!(
            base,
            warm_stamp(Some((11, 5)), "rustc 1.99", Profile::Quick)
        );
        assert_ne!(
            base,
            warm_stamp(Some((10, 6)), "rustc 1.99", Profile::Quick)
        );
        assert_ne!(base, warm_stamp(Some((10, 5)), "rustc 2.0", Profile::Quick));
        assert_ne!(
            base,
            warm_stamp(Some((10, 5)), "rustc 1.99", Profile::Release)
        );
    }

    fn extension_in(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("mozaic-guard-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&root));
        std::fs::create_dir_all(root.join("wit")).unwrap();
        std::fs::write(root.join("mozaic.toml"), "name = \"x\"\n").unwrap();
        std::fs::write(root.join("ABOUT.md"), "about").unwrap();
        std::fs::write(root.join("wit/x.wit"), "package a:b;").unwrap();
        root.canonicalize().unwrap()
    }

    fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    files.push((path.clone(), std::fs::read(path).unwrap()));
                }
            }
        }
        files.sort();
        files
    }

    fn refused(folder: &Path, into: &Path) -> String {
        let before = snapshot(folder);
        let error = arguments(&[
            folder.display().to_string(),
            "--into".into(),
            into.display().to_string(),
        ])
        .unwrap_err();
        assert_eq!(snapshot(folder), before);
        error
    }

    #[test]
    fn into_a_link_to_the_extensions_own_folder_is_refused_and_changes_nothing() {
        let folder = extension_in("link");
        let link = folder.parent().unwrap().join(format!(
            "{}-link",
            folder.file_name().unwrap().to_string_lossy()
        ));
        drop(std::fs::remove_file(&link));
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        let error = refused(&folder, &link);
        assert!(error.contains("through a link"), "{error}");
        assert!(error.contains("own folder"), "{error}");
        std::fs::remove_file(&link).unwrap();
    }

    #[test]
    fn into_the_same_folder_a_folder_inside_it_or_one_holding_it_is_refused() {
        let folder = extension_in("nested");
        assert!(refused(&folder, &folder).contains("own folder"));
        assert!(refused(&folder, &folder.join("wit/../")).contains("own folder"));
        assert!(refused(&folder, &folder.join("out/new")).contains("inside"));
        assert!(refused(&folder, folder.parent().unwrap()).contains("contains"));
    }

    #[test]
    fn into_another_folder_still_works_even_when_it_does_not_exist_yet() {
        let folder = extension_in("fine");
        let other =
            std::env::temp_dir().join(format!("mozaic-guard-other-{}/deep", std::process::id()));
        let (_, into) = arguments(&[
            folder.display().to_string(),
            "--into".into(),
            other.display().to_string(),
        ])
        .unwrap();
        assert_eq!(into, other);
    }

    #[test]
    fn compiler_errors_name_the_file_from_the_workspace_root_and_skip_warnings() {
        let messages = [
            r#"{"reason":"compiler-artifact","target":{"name":"x"}}"#,
            r#"{"reason":"compiler-message","message":{"level":"warning","message":"unused variable","spans":[]}}"#,
            r#"{"reason":"compiler-message","message":{"level":"error","message":"expected `;`","spans":[{"is_primary":false,"file_name":"git/src/menu.rs","line_start":3,"column_start":1},{"is_primary":true,"file_name":"git/src/lib.rs","line_start":12,"column_start":5}]}}"#,
            r#"{"reason":"compiler-message","message":{"level":"error","message":"aborting due to 1 previous error","spans":[]}}"#,
            r#"{"reason":"compiler-message","message":{"level":"error","message":"can't find crate for `std`","spans":[]}}"#,
            "not json",
        ]
        .join("\n");
        let found = compiler_errors(&messages, Path::new("/yours"));
        assert_eq!(
            found,
            [
                Problem {
                    message: "expected `;`".into(),
                    at: Some(Location {
                        file: "/yours/git/src/lib.rs".into(),
                        line: 12,
                        column: 5,
                    }),
                },
                Problem {
                    message: "can't find crate for `std`".into(),
                    at: None,
                },
            ]
        );
    }

    #[test]
    fn a_build_warns_of_what_a_panel_fixture_reads_badly_for_the_agent_to_see() {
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
            r#"[{ "_tag": "code", "text": "fn main() {}", "language": null }]"#,
        )
        .unwrap();
        let paths = Paths::under(&repo().join("target/lint"), &repo());
        let warned = warned(&folder, &paths);
        let [warning] = warned.as_slice() else {
            panic!("expected one design note, found {warned:?}");
        };
        assert!(warning.message.contains("(design)"), "{}", warning.message);
        assert!(
            warning
                .message
                .contains("blocks[0].code.language: a code block with no language"),
            "{}",
            warning.message
        );
        assert!(
            warning
                .at
                .as_ref()
                .is_some_and(|at| at.file.ends_with("fixtures/list.blocks.json"))
        );
    }

    #[test]
    fn a_folder_without_a_manifest_isnt_an_extension() {
        let error = arguments(&[repo().join("crates").display().to_string()]).unwrap_err();
        assert!(error.contains("has no mozaic.toml"), "{error}");
    }

    #[test]
    fn a_built_package_carries_its_description_and_screenshots_and_drops_the_ones_removed() {
        let root = std::env::temp_dir().join(format!("mozaic-describe-{}", std::process::id()));
        let (source, built) = (root.join("source"), root.join("built"));
        std::fs::create_dir_all(source.join("screenshots")).unwrap();
        std::fs::create_dir_all(built.join("screenshots")).unwrap();
        std::fs::write(source.join("ABOUT.md"), "It does a thing.").unwrap();
        std::fs::write(source.join("screenshots/new.png"), "new").unwrap();
        std::fs::write(built.join("screenshots/old.png"), "old").unwrap();
        copy_description(&source, &built).unwrap();
        assert_eq!(
            std::fs::read_to_string(built.join("ABOUT.md")).unwrap(),
            "It does a thing."
        );
        assert!(built.join("screenshots/new.png").is_file());
        assert!(!built.join("screenshots/old.png").exists());
        std::fs::remove_file(source.join("ABOUT.md")).unwrap();
        copy_description(&source, &built).unwrap();
        assert!(!built.join("ABOUT.md").exists());
        for file in [
            built.join("screenshots/new.png"),
            source.join("screenshots/new.png"),
        ] {
            std::fs::remove_file(file).unwrap();
        }
    }

    #[test]
    fn a_reactor_feature_means_two_components() {
        let git = read_crate(&repo().join("extensions/git")).unwrap();
        assert_eq!((git.name.as_str(), git.reactor), ("git-extension", true));
        let blocks = read_crate(&repo().join("fixtures/folds/blocks")).unwrap();
        assert!(!blocks.reactor);
    }
}
