use std::path::{Path, PathBuf};

use mozaicd::{BUILDING, Paths, write_workspace_in};

use crate::build::{
    Cargo, Packing, Problems, Profile, REACTOR_BUILD, Report, alone, built, copy_description,
    mark_building,
};

pub const SOURCE: &str = "panel.wit";
pub const CODE: &str = "src/panel.rs";
const PANELS: &str = "panels";
const REACTOR_CRATE: &str = "crates/mozaic-panel-reactor";
const REACTOR_TARGET_TRIPLE: &str = "wasm32-wasip2";
const OPENING: std::time::Duration = std::time::Duration::from_secs(30);
const OPENING_POLL: std::time::Duration = std::time::Duration::from_millis(500);
const RECORD: &str = "record-";

pub fn is_panel(folder: &Path) -> bool {
    folder.join(CODE).is_file() && !folder.join("Cargo.toml").is_file()
}

#[derive(Debug, PartialEq)]
pub struct Installed {
    pub package: String,
    pub short: String,
    pub text: String,
}

#[derive(Debug, PartialEq)]
struct Fact {
    name: String,
    doc: String,
    fields: Vec<String>,
}

fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (at, letter) in text[open..].char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + at);
                }
            }
            _ => {}
        }
    }
    None
}

fn interface_body<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let header = format!("interface {name} ");
    let start = text
        .lines()
        .scan(0usize, |offset, line| {
            let at = *offset;
            *offset += line.len() + 1;
            Some((at, line))
        })
        .find(|(_, line)| line.trim().starts_with(&header) || line.trim() == header.trim_end())
        .map(|(at, _)| at)?;
    let open = start + text[start..].find('{')?;
    let close = matching_brace(text, open)?;
    Some(&text[open + 1..close])
}

fn top_level_commas(inner: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let (mut depth, mut current) = (0usize, String::new());
    for letter in inner.chars() {
        match letter {
            '<' | '(' => depth += 1,
            '>' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(letter);
    }
    parts.push(current);
    parts
        .into_iter()
        .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|part| !part.is_empty())
        .collect()
}

fn facts_in(body: &str) -> Vec<Fact> {
    let mut facts = Vec::new();
    let mut doc: Vec<String> = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let end = body[at..]
            .find('\n')
            .map_or(body.len(), |found| at + found + 1);
        let line = body[at..end].trim();
        if let Some(text) = line.strip_prefix("///") {
            doc.push(text.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("record ") {
            let name = rest.split('{').next().unwrap_or_default().trim().to_owned();
            let open = at + body[at..].find('{').unwrap_or(0);
            let close = matching_brace(body, open).unwrap_or(body.len());
            let inner: String = body[open + 1..close]
                .lines()
                .filter(|line| !line.trim().starts_with("//"))
                .collect::<Vec<_>>()
                .join(" ");
            facts.push(Fact {
                name,
                doc: doc.join(" "),
                fields: top_level_commas(&inner),
            });
            doc.clear();
            at = (close + 1).min(body.len());
            continue;
        } else if !line.is_empty() {
            doc.clear();
        }
        at = end;
    }
    facts
}

fn uses_in(body: &str) -> Vec<String> {
    body.lines()
        .map(str::trim)
        .filter(|line| line.starts_with("use "))
        .map(str::to_owned)
        .collect()
}

fn request_for(fact: &Fact) -> String {
    let doc = if fact.doc.is_empty() {
        format!("Records a `{}`.", fact.name)
    } else {
        format!("Records a `{}`: {}", fact.name, fact.doc)
    };
    format!(
        "  /// {doc}\n  {RECORD}{}: func({}) -> result<_, string>;\n",
        fact.name,
        fact.fields.join(", ")
    )
}

pub fn installed(source: &str) -> Result<Installed, String> {
    let package = crate::bump::package_of(source)
        .ok_or_else(|| format!("{SOURCE} needs a line like `package me:notes@0.1.0;`"))?;
    if interface_body(source, "requests").is_some() {
        return Err(format!(
            "{SOURCE} declares `interface requests`, but a panel's buttons are requests Mozaic makes from its facts: remove it, and a button sends `{RECORD}<fact>`"
        ));
    }
    let body = interface_body(source, "facts").unwrap_or_default();
    let facts = facts_in(body);
    let mut text = source.trim_end().to_owned();
    text.push('\n');
    if !facts.is_empty() && interface_body(source, "folds").is_none() {
        let names: Vec<&str> = facts.iter().map(|fact| fact.name.as_str()).collect();
        text.push_str(&format!(
            "\ninterface folds {{\n  use facts.{{{}}};\n}}\n",
            names.join(", ")
        ));
    }
    text.push_str("\ninterface requests {\n");
    if !facts.is_empty() {
        let names: Vec<&str> = facts.iter().map(|fact| fact.name.as_str()).collect();
        text.push_str(&format!("  use facts.{{{}}};\n", names.join(", ")));
    }
    for line in uses_in(body) {
        text.push_str(&format!("  {line}\n"));
    }
    text.push('\n');
    for fact in &facts {
        text.push_str(&request_for(fact));
    }
    text.push_str(
        "  /// Shows the panel beside the terminal `beside`, or where Mozaic puts a new panel.\n  show: func(beside: option<string>) -> result<_, string>;\n}\n",
    );
    Ok(Installed {
        short: package.short,
        package: package.name,
        text,
    })
}

pub fn wit_of(folder: &Path) -> Result<String, String> {
    if is_panel(folder) {
        let source = crate::bump::read(&folder.join(SOURCE))?;
        return installed(&source).map(|made| made.text);
    }
    crate::bump::read(&crate::bump::package_wit(folder)?)
}

pub fn write_installed(folder: &Path) -> Result<Installed, String> {
    let source = crate::bump::read(&folder.join(SOURCE))?;
    let made = installed(&source)?;
    let dir = folder.join("wit");
    std::fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = old.path();
        let is_wit = path.extension().is_some_and(|extension| extension == "wit");
        if is_wit && path.file_name() != Some(format!("{}.wit", made.short).as_ref()) {
            std::fs::remove_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        }
    }
    write_if_changed(&dir.join(format!("{}.wit", made.short)), &made.text)?;
    Ok(made)
}

fn write_if_changed(path: &Path, text: &str) -> Result<(), String> {
    if std::fs::read_to_string(path).is_ok_and(|kept| kept == text) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

fn install(from: &Path, to: &Path) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|error| format!("{}: {error}", from.display()))?;
    if std::fs::read(to).is_ok_and(|kept| kept == bytes) {
        return Ok(());
    }
    std::fs::write(to, bytes).map_err(|error| format!("{}: {error}", to.display()))
}

fn snake(package: &str) -> String {
    package.replace([':', '-'], "_")
}

fn shim_files(folder: &Path, made: &Installed, name: &str) -> Vec<(&'static str, String)> {
    let module = snake(&made.package);
    let code = folder.join(CODE);
    vec![
        (
            "Cargo.toml",
            format!(
                "[package]\nname = \"{name}-extension\"\nversion = \"0.1.0\"\nedition.workspace = true\nrust-version.workspace = true\npublish.workspace = true\n\n[lib]\ncrate-type = [\"cdylib\"]\n\n[dependencies]\nmozaic-fold.workspace = true\nmozaic-ui.workspace = true\nmozaic-wit-json.workspace = true\nserde.workspace = true\nserde_json.workspace = true\n\n[dev-dependencies]\nmozaic-test.workspace = true\n\n[build-dependencies]\nanyhow.workspace = true\nmozaic-witgen.workspace = true\n"
            ),
        ),
        (
            "build.rs",
            format!(
                "fn main() -> anyhow::Result<()> {{\n    mozaic_witgen::repo_build_script(\"../..\", \"wit/{}.wit\")\n}}\n",
                made.short
            ),
        ),
        (
            "src/lib.rs",
            format!(
                "#[allow(dead_code)]\nmod {module} {{\n    include!(concat!(env!(\"OUT_DIR\"), \"/package.rs\"));\n}}\n\n#[path = {:?}]\nmod panel;\n\nmozaic_fold::fold!(panel::Panel, {module});\n",
                code.display().to_string()
            ),
        ),
        ("wit_file", made.text.clone()),
    ]
}

pub fn shim_folder(paths: &Paths, folder: &Path) -> PathBuf {
    let name = folder.file_name().unwrap_or_default();
    paths.cache.join(PANELS).join(name)
}

fn shim_lock(paths: &Paths, folder: &Path) -> PathBuf {
    let mut lock = shim_folder(paths, folder).into_os_string();
    lock.push(".lock");
    lock.into()
}

fn write_shim(paths: &Paths, folder: &Path, made: &Installed) -> Result<PathBuf, String> {
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let shim = shim_folder(paths, folder);
    for (file, text) in shim_files(folder, made, &name) {
        let target = if file == "wit_file" {
            shim.join("wit").join(format!("{}.wit", made.short))
        } else {
            shim.join(file)
        };
        write_if_changed(&target, &text)?;
    }
    for old in std::fs::read_dir(shim.join("wit"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = old.path();
        if path.file_name() != Some(format!("{}.wit", made.short).as_ref()) {
            drop(std::fs::remove_file(path));
        }
    }
    let manifest = crate::bump::read(&folder.join("mozaic.toml"))?;
    write_if_changed(&shim.join("mozaic.toml"), &manifest)?;
    copy_description(folder, &shim)?;
    write_workspace_in(paths, &paths.cache.join(PANELS)).map_err(|error| format!("{error:#}"))?;
    Ok(shim)
}

fn reactor_cargo<'a>(
    paths: &'a Paths,
    krate: &'a Path,
    report: Report,
    profile: Profile,
    packing: Option<&'a Packing>,
) -> Cargo<'a> {
    Cargo::new(
        krate,
        &paths.sdk,
        reactor_target(paths, packing),
        report,
        profile,
        packing,
    )
}

fn reactor_target(paths: &Paths, packing: Option<&Packing>) -> PathBuf {
    packing
        .map_or_else(
            || paths.cache.join("build"),
            |packing| packing.target.clone(),
        )
        .join(REACTOR_BUILD)
}

fn prebuilt_reactor(
    paths: &Paths,
    report: Report,
    profile: Profile,
    packing: Option<&Packing>,
) -> Result<PathBuf, Problems> {
    let krate = paths.sdk.join(REACTOR_CRATE);
    let cargo = reactor_cargo(paths, &krate, report, profile, packing);
    cargo.build(
        cargo.command(REACTOR_TARGET_TRIPLE, &[], None),
        REACTOR_TARGET_TRIPLE,
    )?;
    Ok(reactor_target(paths, packing)
        .join(REACTOR_TARGET_TRIPLE)
        .join(profile.name())
        .join("mozaic_panel_reactor.wasm"))
}

fn working_in(paths: Paths, packing: Option<&Packing>) -> Paths {
    match packing {
        Some(packing) => Paths {
            cache: packing.target.clone(),
            ..paths
        },
        None => paths,
    }
}

fn opens(first: bool, packing: Option<&Packing>) -> bool {
    first && packing.is_none()
}

pub fn built_panel(
    folder: &Path,
    into: &Path,
    report: Report,
    profile: Profile,
    packing: Option<&Packing>,
) -> Result<(), Problems> {
    let first = !into.join("folds.wasm").is_file();
    let made = built_unopened(folder, into, report, profile, packing)?;
    if opens(first, packing) {
        open_beside_terminal(&made.package);
    }
    Ok(())
}

pub fn built_unopened(
    folder: &Path,
    into: &Path,
    report: Report,
    profile: Profile,
    packing: Option<&Packing>,
) -> Result<Installed, Problems> {
    let paths = working_in(
        crate::folders::paths().map_err(|error| format!("{error:#}"))?,
        packing,
    );
    let made = write_installed(folder)?;
    let _alone = alone(&shim_lock(&paths, folder))?;
    let shim = write_shim(&paths, folder, &made)?;
    std::fs::create_dir_all(into).map_err(|error| format!("{}: {error}", into.display()))?;
    mark_building(into)?;
    let marker = Marker(into.join(BUILDING));
    let reactor = prebuilt_reactor(&paths, report, profile, packing)?;
    built(&shim, &shim, report, profile, packing)?;
    let wit = into.join("wit");
    std::fs::create_dir_all(&wit).map_err(|error| format!("{}: {error}", wit.display()))?;
    let name = format!("{}.wit", made.short);
    install(&shim.join("wit").join(&name), &wit.join(&name))?;
    install(&shim.join("folds.wasm"), &into.join("folds.wasm"))?;
    install(&reactor, &into.join("reactor.wasm"))?;
    if into != folder {
        install(&folder.join("mozaic.toml"), &into.join("mozaic.toml"))?;
        copy_description(folder, into)?;
    }
    drop(marker);
    Ok(made)
}

fn blocking<T>(future: impl std::future::Future<Output = T>) -> Result<T, String> {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => Ok(tokio::task::block_in_place(|| handle.block_on(future))),
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|runtime| runtime.block_on(future))
            .map_err(|error| error.to_string()),
    }
}

async fn shown_beside(package: &str, terminal: &str) -> Result<(), String> {
    let deadline = std::time::Instant::now() + OPENING;
    loop {
        let tried: Result<(), String> = async {
            let socket = crate::daemon::socket().map_err(|error| format!("{error:#}"))?;
            let mut daemon = crate::daemon::Daemon::connect(&socket)
                .await
                .map_err(|error| format!("{error:#}"))?;
            daemon
                .request(
                    package,
                    &format!("{package}/show"),
                    &serde_json::json!({ "beside": terminal }),
                )
                .await
                .map(drop)
                .map_err(|error| format!("{error:#}"))
        }
        .await;
        match tried {
            Ok(()) => return Ok(()),
            Err(reason) if std::time::Instant::now() > deadline => return Err(reason),
            Err(_) => tokio::time::sleep(OPENING_POLL).await,
        }
    }
}

fn open_beside_terminal(package: &str) {
    let Ok(terminal) = std::env::var("MOZAIC_TERMINAL") else {
        return;
    };
    match blocking(shown_beside(package, &terminal)).and_then(|shown| shown) {
        Ok(()) => println!("opened {package} beside this terminal"),
        Err(reason) => eprintln!(
            "mozaic build: built {package}, but couldn't open it beside this terminal: {reason}"
        ),
    }
}

struct Marker(PathBuf);

impl Drop for Marker {
    fn drop(&mut self) {
        drop(std::fs::remove_file(&self.0));
    }
}

pub fn tested(folder: &Path) -> Result<bool, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let made = write_installed(folder)?;
    let alone = alone(&shim_lock(&paths, folder))?;
    let shim = write_shim(&paths, folder, &made)?;
    drop(alone);
    crate::tools::command("cargo")
        .stdin(std::process::Stdio::null())
        .current_dir(&shim)
        .args(["test", "--quiet", "--manifest-path"])
        .arg(shim.join("Cargo.toml"))
        .args(["--", "--include-ignored"])
        .status()
        .map(|status| status.success())
        .map_err(|error| crate::doctor::unran("cargo test", &error))
}

#[cfg(test)]
mod tests {
    use mozaic_witgen::{Catalog, WitPackage};

    use super::*;
    use crate::build::Folders;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    fn template() -> String {
        std::fs::read_to_string(repo().join("templates/panel").join(SOURCE)).unwrap()
    }

    fn catalog_of(text: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("panel.wit");
        std::fs::write(&file, text).unwrap();
        let wit = repo().join("wit");
        let beside = mozaic_witgen::repo_wit_dirs(&repo()).unwrap();
        let mut dirs: Vec<&Path> = beside.iter().map(PathBuf::as_path).collect();
        dirs.push(&wit);
        let loaded = WitPackage::load_beside(&file, &dirs).unwrap();
        let catalog = Catalog::new(&loaded.resolve, loaded.package).unwrap();
        (
            catalog.folds().to_vec(),
            catalog.requests().to_vec(),
            catalog.entries().keys().cloned().collect(),
        )
    }

    #[test]
    fn a_panels_facts_become_folds_and_a_record_request_each_beside_show() {
        let made = installed(&template()).unwrap();
        assert_eq!(
            (made.package.as_str(), made.short.as_str()),
            ("me:tally", "tally")
        );
        let (folds, requests, entries) = catalog_of(&made.text);
        assert_eq!(folds, ["me:tally/line-added"]);
        assert_eq!(requests, ["me:tally/record-line-added", "me:tally/show"]);
        assert!(entries.contains(&"me:tally/view".to_owned()));
    }

    #[test]
    fn a_request_keeps_its_fact_fields_in_order_and_its_doc() {
        let source = "/// Notes.\npackage me:notes@0.1.0;\n\ninterface facts {\n  /// A note was added.\n  record note-added {\n    text: string,\n    tags: list<string>,\n    pair: tuple<u32, u32>,\n  }\n}\n\ninterface queries {\n  use mozaic:ui/section@0.1.0.{block};\n  /// The panel.\n  view: func() -> list<block>;\n}\n";
        let made = installed(source).unwrap();
        assert!(made.text.contains(
            "  /// Records a `note-added`: A note was added.\n  record-note-added: func(text: string, tags: list<string>, pair: tuple<u32, u32>) -> result<_, string>;\n"
        ), "{}", made.text);
        let (folds, requests, _) = catalog_of(&made.text);
        assert_eq!((folds.len(), requests.len()), (1, 2));
    }

    #[test]
    fn a_panel_of_its_own_folds_is_left_as_written_and_one_with_requests_is_refused() {
        let source = "/// Notes.\npackage me:notes@0.1.0;\n\ninterface facts {\n  /// A note.\n  record note-added {\n    text: string,\n  }\n}\n\ninterface folds {\n  use facts.{note-added};\n}\n";
        assert_eq!(
            installed(source)
                .unwrap()
                .text
                .matches("interface folds")
                .count(),
            1
        );
        let asking = format!(
            "{source}\ninterface requests {{\n  /// Add.\n  add: func() -> result<_, string>;\n}}\n"
        );
        assert!(installed(&asking).unwrap_err().contains("remove it"));
    }

    #[test]
    fn a_panels_wit_is_read_from_its_source_before_anything_is_built() {
        let panel = repo().join("templates/panel");
        assert!(!panel.join("wit").exists());
        assert_eq!(
            wit_of(&panel).unwrap(),
            installed(&template()).unwrap().text
        );
        let theme = repo().join("templates/theme");
        assert!(wit_of(&theme).unwrap().contains("package me:dusk@"));
    }

    #[test]
    fn a_folder_is_a_panel_when_it_has_panel_code_and_no_crate() {
        assert!(is_panel(&repo().join("templates/panel")));
        assert!(!is_panel(&repo().join("templates/data-panel")));
        assert!(!is_panel(&repo().join("templates/theme")));
    }

    #[test]
    fn the_shim_crate_points_at_the_panels_own_code_under_the_packages_module() {
        let made = installed(&template()).unwrap();
        let files = shim_files(Path::new("/yours/tally"), &made, "tally");
        let lib = &files
            .iter()
            .find(|(file, _)| *file == "src/lib.rs")
            .unwrap()
            .1;
        assert!(
            lib.contains("#[path = \"/yours/tally/src/panel.rs\"]"),
            "{lib}"
        );
        assert!(lib.contains("mod me_tally {"), "{lib}");
        assert!(
            lib.contains("mozaic_fold::fold!(panel::Panel, me_tally);"),
            "{lib}"
        );
        let build = &files
            .iter()
            .find(|(file, _)| *file == "build.rs")
            .unwrap()
            .1;
        assert!(build.contains("\"wit/tally.wit\""), "{build}");
    }

    #[test]
    fn packing_a_panel_replaces_this_macs_folders_in_its_reactor_and_builds_apart() {
        let paths = Paths::under(Path::new("/Users/kim"), Path::new("/Apps/sdk"));
        let packing = Packing {
            target: PathBuf::from("/Users/kim/cache/packing"),
            folders: Folders::new(vec![(PathBuf::from("/Users/kim"), "/home")]),
        };
        let krate = paths.sdk.join(REACTOR_CRATE);
        let command = reactor_cargo(
            &paths,
            &krate,
            Report::Human,
            Profile::Release,
            Some(&packing),
        )
        .command(REACTOR_TARGET_TRIPLE, &[], None);
        let flags = command
            .get_envs()
            .find(|(name, _)| *name == "CARGO_ENCODED_RUSTFLAGS")
            .and_then(|(_, flags)| flags?.to_str());
        assert_eq!(flags, Some("--remap-path-prefix=/Users/kim=/home"));
        let into = "/Users/kim/cache/packing/reactor/build";
        assert!(command.get_args().any(|arg| arg == into), "{command:?}");

        let shims = working_in(paths.clone(), Some(&packing));
        assert_eq!(
            shim_folder(&shims, Path::new("/yours/tally")),
            Path::new("/Users/kim/cache/packing/panels/tally")
        );
        let usual = working_in(paths, None);
        assert_eq!(
            shim_folder(&usual, Path::new("/yours/tally")),
            Path::new("/Users/kim/cache/panels/tally")
        );
    }

    #[test]
    fn a_panel_opens_after_its_first_build_and_never_when_its_packed() {
        let packing = Packing {
            target: PathBuf::from("/cache/packing"),
            folders: Folders::new(Vec::new()),
        };
        assert!(opens(true, None));
        assert!(!opens(false, None));
        assert!(!opens(true, Some(&packing)));
    }
}
