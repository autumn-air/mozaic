use std::cell::{Cell, RefCell};

use mozaic_catalog::{NoteBuildingTools, NoteBuildingToolsReply};
use mozaic_reactor::Process;
use mozaic_wit_json::Request;
use mozaic_workspace::{OpenTemplate, OpenTemplateReply, Template, TemplatePanel};
use serde::Deserialize;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{
    CheckBuildingTools, CheckBuildingToolsReply, InstallBuildingTools, InstallBuildingToolsReply,
    Settings,
};

pub const LACKING: i32 = 4;

const CATALOG: &str = mozaic_catalog::PACKAGE;
const WORKSPACES: &str = mozaic_workspace::PACKAGE;
const TERMINAL: &str = mozaic_terminal::PACKAGE;
const RUST: &str = "Rust";
const TARGET: &str = " target";
const SETTING_UP: &str = "Set up Rust";
const LOOK_EVERY_MS: u32 = 10_000;
const LOOKS: u32 = 360;

thread_local! {
    static TOLD: RefCell<Option<NoteBuildingTools>> = const { RefCell::new(None) };
    static ROUND: Cell<u32> = const { Cell::new(0) };
}

#[derive(Deserialize)]
struct Check {
    name: String,
    problem: Option<String>,
    optional: bool,
}

fn said(name: &str) -> String {
    if name.ends_with(TARGET) {
        format!("the {name}")
    } else if name.starts_with("Rust ") {
        "a newer Rust".to_owned()
    } else {
        name.to_owned()
    }
}

fn missing(listed: &str) -> Result<Vec<String>, String> {
    let checks: Vec<Check> = serde_json::from_str(listed)
        .map_err(|error| format!("mozaic doctor said {listed:?}: {error}"))?;
    let missing: Vec<String> = checks
        .into_iter()
        .filter(|check| check.problem.is_some() && !check.optional)
        .map(|check| check.name)
        .collect();
    let no_rust = missing.iter().any(|name| name == RUST);
    Ok(missing
        .iter()
        .filter(|name| !(no_rust && name.ends_with(TARGET)))
        .map(|name| said(name))
        .collect())
}

#[derive(Clone, Copy)]
pub enum Doing {
    Making,
    Changing,
    Adding,
}

impl Doing {
    pub fn page(self, package: &str) -> Option<String> {
        matches!(self, Doing::Changing).then(|| format!(":tools:{package}"))
    }

    fn answer(self, missing: &[String]) -> String {
        let doing = match self {
            Doing::Making => "Making extensions",
            Doing::Changing => "Changing extensions",
            Doing::Adding => "Building this extension",
        };
        let (needed, them) = if missing.iter().any(|name| name == RUST) {
            (RUST, "it")
        } else {
            ("more tools", "them")
        };
        format!("{doing} needs {needed}; Extensions shows how to set {them} up")
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Next {
    Look,
    Ready,
    GiveUp,
}

fn next(looks: u32, missing: &[String]) -> Next {
    if missing.is_empty() {
        Next::Ready
    } else if looks < LOOKS {
        Next::Look
    } else {
        Next::GiveUp
    }
}

fn quoted(path: &str) -> String {
    format!("'{}'", path.replace('\'', r"'\''"))
}

fn workspace(mozaic: &str) -> Template {
    Template {
        name: SETTING_UP.to_owned(),
        glyph: None,
        color: None,
        panels: vec![TemplatePanel {
            id: "terminal".to_owned(),
            kind: TERMINAL.to_owned(),
            cwd: None,
            run: Some(format!("{} doctor --building", quoted(mozaic))),
            path: None,
            view: None,
        }],
        groups: Vec::new(),
        places: Vec::new(),
        collapsed: Vec::new(),
        collapsed_groups: Vec::new(),
        view: None,
    }
}

async fn looked(tools: &Tools) -> Result<Vec<String>, String> {
    let output = Process::run(&tools.cli(&["doctor", "--building", "--json"])).await;
    let last = output.tail(1);
    if output.succeeded() {
        missing(&last)
    } else {
        Err(last)
    }
}

fn told() -> Option<NoteBuildingTools> {
    TOLD.with_borrow(Clone::clone)
}

fn warmed(tools: &Tools) {
    let on = mozaic_reactor::settings_or(Settings::defaults).warm_builds;
    if let Some(warm) = tools.warm(on) {
        Process::start(&warm);
    }
}

async fn noted(tools: &Tools, missing: Vec<String>, setting_up: bool) -> Result<(), String> {
    let note = NoteBuildingTools {
        setting_up: setting_up && !missing.is_empty(),
        missing,
    };
    let before = told();
    if before.as_ref() == Some(&note) {
        return Ok(());
    }
    if let NoteBuildingToolsReply::Err { value } = mozaic_reactor::request(CATALOG, &note).await? {
        return Err(value);
    }
    let now_ready = note.missing.is_empty();
    TOLD.set(Some(note));
    if now_ready && before.is_some_and(|before| !before.missing.is_empty()) {
        warmed(tools);
    }
    Ok(())
}

async fn looked_again(tools: &Tools) -> Result<Vec<String>, String> {
    let missing = looked(tools).await?;
    let setting_up = told().is_some_and(|told| told.setting_up);
    noted(tools, missing.clone(), setting_up).await?;
    Ok(missing)
}

pub async fn first_look(tools: Tools) {
    if let Err(reason) = looked_again(&tools).await {
        eprintln!("looking for the tools extensions are built with: {reason}");
    }
}

async fn follow(tools: Tools, round: u32) {
    for looks in 1..=LOOKS {
        mozaic_reactor::sleep(LOOK_EVERY_MS).await;
        if ROUND.get() != round {
            return;
        }
        let missing = match looked_again(&tools).await {
            Ok(missing) => missing,
            Err(reason) => {
                eprintln!("looking again for the tools extensions are built with: {reason}");
                told().map(|told| told.missing).unwrap_or_default()
            }
        };
        match next(looks, &missing) {
            Next::Look => {}
            Next::Ready => return,
            Next::GiveUp => {
                if let Err(reason) = noted(&tools, missing, false).await {
                    eprintln!("couldn't tell the catalog setting up took too long: {reason}");
                }
            }
        }
    }
}

async fn checked(tools: &Tools) -> Result<(), String> {
    let missing = looked(tools).await?;
    noted(tools, missing, false).await
}

pub async fn check(tools: Tools, id: String) {
    let reply = match checked(&tools).await {
        Ok(()) => CheckBuildingToolsReply::Ok { value: () },
        Err(value) => CheckBuildingToolsReply::Err { value },
    };
    replied::<CheckBuildingTools>(&id, &reply);
}

async fn opened(tools: &Tools) -> Result<(), String> {
    let template = workspace(tools.mozaic());
    match mozaic_reactor::request(WORKSPACES, &OpenTemplate { template }).await? {
        OpenTemplateReply::Ok { .. } => {}
        OpenTemplateReply::Err { value } => return Err(value),
    }
    let missing = match told() {
        Some(told) => told.missing,
        None => looked(tools).await?,
    };
    noted(tools, missing, true).await?;
    let round = ROUND.get().wrapping_add(1);
    ROUND.set(round);
    mozaic_reactor::spawn(follow(tools.clone(), round));
    Ok(())
}

pub async fn install(tools: Tools, id: String) {
    let reply = match opened(&tools).await {
        Ok(()) => InstallBuildingToolsReply::Ok { value: () },
        Err(value) => InstallBuildingToolsReply::Err { value },
    };
    replied::<InstallBuildingTools>(&id, &reply);
}

pub async fn lacks_any(tools: &Tools) -> bool {
    match looked_again(tools).await {
        Ok(missing) => !missing.is_empty(),
        Err(reason) => {
            eprintln!("looking for the tools extensions are built with: {reason}");
            false
        }
    }
}

pub async fn stopped(tools: &Tools, doing: Doing, name: &str, said: String) -> String {
    let missing = match looked_again(tools).await {
        Ok(missing) if !missing.is_empty() => missing,
        Ok(_) => return said,
        Err(reason) => {
            eprintln!("looking for the tools extensions are built with: {reason}");
            return said;
        }
    };
    if let Err(reason) = offered(tools, doing, name).await {
        eprintln!("couldn't show what {name} needs in Extensions: {reason}");
    }
    doing.answer(&missing)
}

fn package_named(sdk: &str, name: &str) -> Result<String, String> {
    if customizing::names_a_download(name) {
        return Ok(name.to_owned());
    }
    customizing::package_of(&format!("{sdk}/extensions/{name}"))
}

async fn offered(tools: &Tools, doing: Doing, name: &str) -> Result<(), String> {
    if !matches!(doing, Doing::Changing) {
        return Ok(());
    }
    customizing::show(doing.page(&package_named(tools.sdk(), name)?)).await
}

fn replied<R: Request>(id: &str, reply: &R::Reply) {
    if let Err(reason) = mozaic_reactor::reply::<R>(id, reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(checks: &[(&str, Option<&str>, bool)]) -> String {
        let checks: Vec<serde_json::Value> = checks
            .iter()
            .map(|(name, problem, optional)| {
                serde_json::json!({
                    "name": name, "problem": problem, "fix": null, "optional": optional,
                })
            })
            .collect();
        serde_json::Value::Array(checks).to_string()
    }

    const ISNT: Option<&str> = Some("isn't installed");
    const UNADDED: Option<&str> = Some("isn't added");

    #[test]
    fn what_is_missing_is_said_in_a_few_words_from_what_doctor_lists() {
        let none = listed(&[
            (
                "Apple's command line tools",
                Some("aren't installed"),
                false,
            ),
            ("Rust", ISNT, false),
            ("wasm32-unknown-unknown target", UNADDED, false),
            ("wasm32-wasip2 target", UNADDED, false),
            ("wasm-tools", ISNT, false),
            ("git", ISNT, false),
        ]);
        assert_eq!(
            missing(&none).unwrap(),
            ["Apple's command line tools", "Rust", "wasm-tools", "git"]
        );
        let old = listed(&[
            (
                "Rust 1.80.0",
                Some("is older than the 1.99 extensions need"),
                false,
            ),
            ("wasm32-unknown-unknown target", None, false),
            ("wasm32-wasip2 target", UNADDED, false),
            ("wasm-tools 1.240.0", None, false),
        ]);
        assert_eq!(
            missing(&old).unwrap(),
            ["a newer Rust", "the wasm32-wasip2 target"]
        );
    }

    #[test]
    fn nothing_is_missing_when_all_is_there_or_only_what_a_build_can_do_without_isnt() {
        let ready = listed(&[("Rust 1.99.1", None, false), ("git 2.50.1", None, false)]);
        assert!(missing(&ready).unwrap().is_empty());
        let homebrews = listed(&[
            ("Rust", ISNT, true),
            ("wasm32-wasip2 target", UNADDED, true),
            ("wasm-tools 1.240.0", None, false),
        ]);
        assert!(missing(&homebrews).unwrap().is_empty());
        assert!(missing("mozaic: no such command").is_err());
    }

    #[test]
    fn a_command_that_lacked_the_tools_says_so_and_where_to_set_them_up() {
        let rust = ["Rust".to_owned(), "wasm-tools".to_owned()];
        assert_eq!(
            Doing::Changing.answer(&rust),
            "Changing extensions needs Rust; Extensions shows how to set it up"
        );
        assert_eq!(
            Doing::Making.answer(&rust),
            "Making extensions needs Rust; Extensions shows how to set it up"
        );
        assert_eq!(
            Doing::Adding.answer(&rust[1..]),
            "Building this extension needs more tools; Extensions shows how to set them up"
        );
    }

    #[test]
    fn only_changing_an_extension_opens_a_page_since_the_others_have_theirs_open() {
        assert_eq!(
            Doing::Changing.page("mozaic:git").as_deref(),
            Some(":tools:mozaic:git")
        );
        assert_eq!(Doing::Making.page("me:queue"), None);
        assert_eq!(Doing::Adding.page("kim:jar"), None);
    }

    #[test]
    fn a_download_is_its_own_page_and_a_shipped_ones_package_is_read_from_its_wit() {
        let sdk = tempfile::tempdir().unwrap();
        let wit = sdk.path().join("extensions/git/wit");
        std::fs::create_dir_all(&wit).unwrap();
        std::fs::write(wit.join("git.wit"), "package mozaic:git@0.1.0;\n").unwrap();
        let sdk = sdk.path().display().to_string();
        assert_eq!(package_named(&sdk, "git").unwrap(), "mozaic:git");
        assert_eq!(package_named(&sdk, "kim:jar").unwrap(), "kim:jar");
        assert!(package_named(&sdk, "jar").is_err());
    }

    #[test]
    fn it_looks_again_until_nothing_is_missing_or_an_hour_has_passed() {
        let rust = ["Rust".to_owned()];
        assert_eq!(next(1, &rust), Next::Look);
        assert_eq!(next(359, &rust), Next::Look);
        assert_eq!(next(360, &rust), Next::GiveUp);
        assert_eq!(next(1, &[]), Next::Ready);
        assert_eq!(next(360, &[]), Next::Ready);
        assert_eq!(u64::from(LOOKS) * u64::from(LOOK_EVERY_MS), 60 * 60 * 1000);
    }

    #[test]
    fn the_workspace_has_one_terminal_that_runs_doctor_from_any_folder() {
        let template = workspace("/Applications/My Mozaic's.app/bin/mozaic");
        assert_eq!(template.name, "Set up Rust");
        assert_eq!(template.panels.len(), 1);
        assert_eq!(template.panels[0].kind, "mozaic:terminal");
        let run = template.panels[0].run.as_deref().unwrap();
        assert_eq!(
            run,
            r"'/Applications/My Mozaic'\''s.app/bin/mozaic' doctor --building"
        );
        let said = std::process::Command::new("/bin/sh")
            .args(["-c", &format!("printf '%s|' {run}")])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8(said.stdout).unwrap(),
            "/Applications/My Mozaic's.app/bin/mozaic|doctor|--building|"
        );
    }
}
