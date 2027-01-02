use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use mozaic_witgen::{Catalog, WitPackage};
use mozaicd::{BUILDING, Paths, write_extensions_workspace};
use serde::Serialize;
use serde_json::Value;

use crate::tools;

const CARGO: &str = "Cargo.toml";
const BUILT: [&str; 2] = ["folds.wasm", "reactor.wasm"];
const FOLDS_BUILD: &str = "folds/build";
pub(crate) const REACTOR_BUILD: &str = "reactor/build";
const FOLDS_TARGET: &str = "wasm32-unknown-unknown";
const REACTOR_TARGET: &str = "wasm32-wasip2";
const FOLDS_STACK: &str = "-C link-arg=-zstack-size=65536";
const ALONE: &str = ".mozaic-build.lock";
const FLAGS_APART: &str = "\u{1f}";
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

pub struct Folders(Vec<(PathBuf, &'static str)>);

impl Folders {
    pub fn new(named: Vec<(PathBuf, &'static str)>) -> Self {
        let mut folders: Vec<(PathBuf, &'static str)> = named
            .into_iter()
            .flat_map(|(folder, name)| {
                let real = folder.canonicalize().ok();
                [Some(folder), real]
                    .into_iter()
                    .flatten()
                    .map(move |folder| (folder, name))
            })
            .filter(|(folder, _)| folder.is_absolute() && folder.parent().is_some())
            .collect();
        folders.sort_by_key(|(folder, _)| folder.as_os_str().len());
        folders.dedup();
        Folders(folders)
    }

    pub fn iter(&self) -> impl Iterator<Item = &(PathBuf, &'static str)> {
        self.0.iter()
    }
}

pub struct Packing {
    pub target: PathBuf,
    pub folders: Folders,
}

impl Packing {
    fn rustflags(&self, more: Option<&str>) -> String {
        more.into_iter()
            .flat_map(str::split_whitespace)
            .map(str::to_owned)
            .chain(
                self.folders.iter().map(|(folder, name)| {
                    format!("--remap-path-prefix={}={name}", folder.display())
                }),
            )
            .collect::<Vec<_>>()
            .join(FLAGS_APART)
    }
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
    pub fn summary(&self) -> String {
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

pub fn given(args: &[String]) -> Result<(PathBuf, Option<PathBuf>), String> {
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
    crate::ext::refuse_download(&folder)?;
    let into = into.map(PathBuf::from);
    if let Some(into) = &into {
        crate::ext::refuse_download(into)?;
    }
    Ok((folder, into))
}

fn arguments(args: &[String]) -> Result<(PathBuf, PathBuf), String> {
    let (folder, into) = given(args)?;
    let Some(into) = into else {
        return Ok((folder.clone(), folder));
    };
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

pub fn build_unopened(folder: &Path) -> Result<(), String> {
    let (report, profile) = (Report::Human, Profile::Quick);
    if crate::panel::is_panel(folder) {
        crate::panel::built_unopened(folder, folder, report, profile, None).map(drop)
    } else {
        built(folder, folder, report, profile, None)
    }
    .map_err(|problems| problems.summary())
}

pub fn build_reporting(
    folder: &Path,
    into: &Path,
    report: Report,
    profile: Profile,
) -> Result<Vec<Problem>, Problems> {
    built(folder, into, report, profile, None)?;
    Ok(warnings(folder))
}

pub fn built(
    folder: &Path,
    into: &Path,
    report: Report,
    profile: Profile,
    packing: Option<&Packing>,
) -> Result<(), Problems> {
    if crate::panel::is_panel(folder) {
        return crate::panel::built_panel(folder, into, report, profile, packing);
    }
    if !folder.join(CARGO).is_file() {
        return data_only(folder, into);
    }
    write_workspace_if_yours(folder)?;
    std::fs::create_dir_all(into).map_err(|error| format!("{}: {error}", into.display()))?;
    mark_building(into)?;
    let _building = Building(into.join(BUILDING));
    let krate = read_crate(folder)?;
    let (usual, root) = metadata(folder)?;
    let target = packing.map_or(usual, |packing| packing.target.clone());
    let artifact = krate.name.replace('-', "_");
    let cargo = |dir: &Path| Cargo {
        folder,
        root: &root,
        target_dir: dir.to_owned(),
        report,
        profile,
        packing,
    };
    let (folds_dir, reactor_dir) = target_folders(&target);
    let folds = || -> Result<(), Problems> {
        let _alone = alone(&folds_dir.join(ALONE))?;
        let cargo = cargo(&folds_dir);
        cargo.build_folds(&krate)?;
        let folds = into.join("folds.wasm");
        run_tool(
            tools::command("wasm-tools")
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
        let _alone = alone(&reactor_dir.join(ALONE))?;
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

pub(crate) fn alone(lock: &Path) -> Result<File, String> {
    let failed = |error: std::io::Error| format!("{}: {error}", lock.display());
    if let Some(folder) = lock.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let file = File::create(lock).map_err(failed)?;
    file.lock().map_err(failed)?;
    Ok(file)
}

fn prepare(folders: &[&String], profile: Profile) -> Result<(), String> {
    for given in folders {
        let folder = Path::new(given.as_str())
            .canonicalize()
            .map_err(|error| format!("{given}: {error}"))?;
        if !folder.join(CARGO).is_file() {
            continue;
        }
        let krate = read_crate(&folder)?;
        let (target, root) = metadata(&folder)?;
        let (folds_dir, reactor_dir) = target_folders(&target);
        let _folds = alone(&folds_dir.join(ALONE))?;
        let _reactor = alone(&reactor_dir.join(ALONE))?;
        let cargo = |dir: PathBuf| Cargo {
            folder: &folder,
            root: &root,
            target_dir: dir,
            report: Report::Human,
            profile,
            packing: None,
        };
        cargo(folds_dir)
            .build_folds(&krate)
            .and_then(|()| cargo(reactor_dir).build_reactor(&krate))
            .map_err(|problems| problems.summary())?;
    }
    Ok(())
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
    tools::command("rustc")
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
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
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
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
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
    match crate::folders::paths().map_err(|error| format!("{error:#}")) {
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
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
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

pub fn crate_name(folder: &Path) -> Option<String> {
    read_crate(folder).ok().map(|krate| krate.name)
}

fn metadata(folder: &Path) -> Result<(PathBuf, PathBuf), String> {
    let output = tools::command("cargo")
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
    packing: Option<&'a Packing>,
}

impl<'a> Cargo<'a> {
    pub(crate) fn new(
        folder: &'a Path,
        root: &'a Path,
        target_dir: PathBuf,
        report: Report,
        profile: Profile,
        packing: Option<&'a Packing>,
    ) -> Self {
        Cargo {
            folder,
            root,
            target_dir,
            report,
            profile,
            packing,
        }
    }

    fn folds(&self, krate: &Crate) -> Command {
        let features: &[&str] = if krate.reactor { &FOLDS_FEATURES } else { &[] };
        self.command(FOLDS_TARGET, features, Some(FOLDS_STACK))
    }

    fn reactor(&self) -> Command {
        self.command(REACTOR_TARGET, &REACTOR_FEATURES, None)
    }

    fn build_folds(&self, krate: &Crate) -> Result<(), Problems> {
        self.build(self.folds(krate), FOLDS_TARGET)
    }

    fn build_reactor(&self, krate: &Crate) -> Result<(), Problems> {
        if !krate.reactor {
            return Ok(());
        }
        self.build(self.reactor(), REACTOR_TARGET)
    }

    pub(crate) fn command(
        &self,
        target: &str,
        features: &[&str],
        rustflags: Option<&str>,
    ) -> Command {
        let mut command = tools::command("cargo");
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
        if let Some(packing) = self.packing {
            command.env("CARGO_ENCODED_RUSTFLAGS", packing.rustflags(rustflags));
        } else if let Some(flags) = rustflags {
            command.env("RUSTFLAGS", flags);
        }
        command
    }

    pub(crate) fn build(&self, mut command: Command, target: &str) -> Result<(), Problems> {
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
    let output = tools::command("wasm-tools")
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
    use super::*;
    use crate::downloads;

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

    #[test]
    fn a_build_waits_until_another_has_taken_what_it_made() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("folds/build").join(ALONE);
        let first = alone(&lock).unwrap();
        std::thread::scope(|scope| {
            let second = scope.spawn(|| alone(&lock).map(drop));
            std::thread::sleep(std::time::Duration::from_millis(80));
            assert!(!second.is_finished());
            drop(first);
            second.join().unwrap().unwrap();
        });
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
    fn a_download_is_neither_built_nor_built_into_and_keeps_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let folder = downloads::installed(&root, "kim:queue", "0.3.0");
        let mine = downloads::holding(&root.join("mine"), "me:queue", "0.1.0");
        let before = downloads::snapshot(&root);
        let (folder, mine) = (folder.display().to_string(), mine.display().to_string());
        for given in [
            vec![folder.clone()],
            vec![folder.clone(), "--into".into(), mine.clone()],
            vec![mine, "--into".into(), folder],
        ] {
            assert_eq!(
                arguments(&given).unwrap_err(),
                "kim:queue is a download; mozaic ext fork kim:queue makes your own copy to change"
            );
        }
        assert_eq!(downloads::snapshot(&root), before);
    }

    #[test]
    fn a_folder_of_yours_whose_parent_is_named_installed_still_builds() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let folder = downloads::holding(&root.join("installed/queue"), "me:queue", "0.1.0");
        let found = arguments(&[folder.display().to_string()]).unwrap();
        assert_eq!(found, (folder.clone(), folder));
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

    fn flags(command: &Command) -> Vec<String> {
        command
            .get_envs()
            .find(|(name, _)| *name == "CARGO_ENCODED_RUSTFLAGS")
            .map(|(_, flags)| {
                let flags = flags.unwrap().to_str().unwrap();
                flags.split('\u{1f}').map(str::to_owned).collect()
            })
            .unwrap_or_default()
    }

    fn rustflags(command: &Command) -> Option<&str> {
        command
            .get_envs()
            .find(|(name, _)| *name == "RUSTFLAGS")
            .and_then(|(_, flags)| flags?.to_str())
    }

    #[test]
    fn packing_replaces_the_folders_of_this_mac_in_a_crates_build_and_keeps_its_stack_size() {
        let packing = Packing {
            target: PathBuf::from("/cache/packing"),
            folders: Folders::new(vec![
                (PathBuf::from("/Users/kim lee/code/x"), "/extension"),
                (PathBuf::from("/Users/kim lee"), "/home"),
            ]),
        };
        let krate = Crate {
            name: "x-extension".to_owned(),
            reactor: true,
        };
        let cargo = |packing| {
            Cargo::new(
                Path::new("/Users/kim lee/code/x"),
                Path::new("/Users/kim lee/code"),
                PathBuf::from("/cache/packing/folds/build"),
                Report::Human,
                Profile::Release,
                packing,
            )
        };
        let remapped = [
            "--remap-path-prefix=/Users/kim lee=/home",
            "--remap-path-prefix=/Users/kim lee/code/x=/extension",
        ];
        let folds = cargo(Some(&packing)).folds(&krate);
        assert_eq!(
            flags(&folds),
            [
                &["-C", "link-arg=-zstack-size=65536"][..],
                remapped.as_slice()
            ]
            .concat()
        );
        assert_eq!(flags(&cargo(Some(&packing)).reactor()), remapped);

        let folds = cargo(None).folds(&krate);
        assert_eq!(rustflags(&folds), Some(FOLDS_STACK));
        assert!(flags(&folds).is_empty());
        let reactor = cargo(None).reactor();
        let set: Vec<_> = reactor.get_envs().map(|(name, _)| name).collect();
        assert_eq!(set, ["PATH"]);
    }

    #[test]
    fn a_reactor_feature_means_two_components() {
        let git = read_crate(&repo().join("extensions/git")).unwrap();
        assert_eq!((git.name.as_str(), git.reactor), ("git-extension", true));
        let blocks = read_crate(&repo().join("fixtures/folds/blocks")).unwrap();
        assert!(!blocks.reactor);
    }
}
