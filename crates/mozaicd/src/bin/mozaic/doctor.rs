use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use mozaicd::Paths;

use crate::clashes::listed;

const YES: &str = "--yes";
const TARGETS: [&str; 2] = ["wasm32-unknown-unknown", "wasm32-wasip2"];
const RUST: &str = "1.99";
const BUN: &str = "1.4.0";
const BUILDING: &str = "Building extensions";
const SHARING: &str = "Make a PR…";
const YOUR_AGENT: &str = "Claude in Mozaic";
const OLDEST_CLAUDE: &str = "2.1.83";
const SETUP: &str = "--setup";
const JSON: &str = "--json";
const ONLY_BUILDING: &str = "--building";
const APPLES_TOOLS: &str = "Apple's command line tools";
const INSTALL_APPLES_TOOLS: &str = "xcode-select --install";
const APPLES_GIT: &str = "/usr/bin/git";
const LOOK_EVERY: Duration = Duration::from_secs(5);
const LOOKS: u32 = 360;
const LACKING: u8 = 4;
const NO_DOWNLOADS: &str = "RUSTUP_AUTO_INSTALL";

#[derive(Debug, Default)]
pub struct Found {
    pub apples_tools: bool,
    pub rustc: Option<String>,
    pub rustup: bool,
    pub targets: Vec<String>,
    pub wasm_tools: Option<String>,
    pub git: Option<String>,
    pub node: Option<String>,
    pub npm: Option<String>,
    pub claude: Option<String>,
    pub claude_signed_in: bool,
    pub gh: Option<String>,
    pub gh_signed_in: bool,
    pub docker: Option<String>,
    pub container: Option<String>,
    pub bun: Option<String>,
    pub brew: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fix {
    Run(String),
    Visit(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Check {
    pub group: &'static str,
    pub name: String,
    pub problem: Option<String>,
    pub fix: Option<Fix>,
}

impl Check {
    fn found(group: &'static str, name: &str, version: Option<&String>, fix: Fix) -> Check {
        match version {
            Some(version) => Check {
                group,
                name: format!("{name} {version}"),
                problem: None,
                fix: None,
            },
            None => Check {
                group,
                name: name.to_owned(),
                problem: Some("isn't installed".to_owned()),
                fix: Some(fix),
            },
        }
    }

    fn required(&self) -> bool {
        self.group == BUILDING
    }
}

pub fn unran(what: &str, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        format!("couldn't run {what}: it isn't installed, and mozaic doctor can set it up")
    } else {
        format!("running {what}: {error}")
    }
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .split(['.', '-', ' '])
        .map_while(|part| part.parse().ok())
        .collect()
}

fn at_least(version: &str, wanted: &str) -> bool {
    let (have, wanted) = (numbers(version), numbers(wanted));
    (0..3)
        .map(|at| {
            (
                have.get(at).copied().unwrap_or(0),
                wanted.get(at).copied().unwrap_or(0),
            )
        })
        .find(|(have, wanted)| have != wanted)
        .is_none_or(|(have, wanted)| have > wanted)
}

fn installed(brew: bool, formula: &str, otherwise: Fix) -> Fix {
    if brew {
        Fix::Run(format!("brew install {formula}"))
    } else {
        otherwise
    }
}

fn rust(found: &Found, wanted: &str) -> Check {
    let install = "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y";
    let (name, problem, fix) = match (&found.rustc, found.rustup) {
        (None, _) | (_, false) => (
            "Rust".to_owned(),
            Some("isn't installed".to_owned()),
            Some(Fix::Run(install.to_owned())),
        ),
        (Some(version), true) if !at_least(version, wanted) => (
            format!("Rust {version}"),
            Some(format!("is older than the {wanted} extensions need")),
            Some(Fix::Run(
                "rustup default stable && rustup update stable".to_owned(),
            )),
        ),
        (Some(version), true) => (format!("Rust {version}"), None, None),
    };
    Check {
        group: BUILDING,
        name,
        problem,
        fix,
    }
}

fn apples_tools(found: &Found) -> Check {
    let missing = !found.apples_tools;
    Check {
        group: BUILDING,
        name: APPLES_TOOLS.to_owned(),
        problem: missing.then(|| "aren't installed".to_owned()),
        fix: missing.then(|| Fix::Run(INSTALL_APPLES_TOOLS.to_owned())),
    }
}

fn targets(found: &Found) -> impl Iterator<Item = Check> + '_ {
    TARGETS.into_iter().map(|target| {
        let added = found.targets.iter().any(|have| have == target);
        Check {
            group: BUILDING,
            name: format!("{target} target"),
            problem: (!added).then(|| "isn't added".to_owned()),
            fix: (!added).then(|| Fix::Run(format!("rustup target add {target}"))),
        }
    })
}

pub fn checks(found: &Found, wanted: &str) -> Vec<Check> {
    let brew = found.brew;
    let mut checks = vec![apples_tools(found), rust(found, wanted)];
    checks.extend(targets(found));
    checks.extend([
        Check::found(
            BUILDING,
            "wasm-tools",
            found.wasm_tools.as_ref(),
            installed(
                brew,
                "wasm-tools",
                Fix::Run("cargo install wasm-tools --locked".to_owned()),
            ),
        ),
        Check::found(
            BUILDING,
            "git",
            found.git.as_ref(),
            Fix::Run(INSTALL_APPLES_TOOLS.to_owned()),
        ),
        Check::found(
            YOUR_AGENT,
            "node",
            found.node.as_ref(),
            installed(brew, "node", Fix::Visit("https://nodejs.org".to_owned())),
        ),
        Check::found(
            YOUR_AGENT,
            "npm",
            found.npm.as_ref(),
            installed(brew, "node", Fix::Visit("https://nodejs.org".to_owned())),
        ),
        claude(found),
        Check::found(
            SHARING,
            "gh",
            found.gh.as_ref(),
            installed(brew, "gh", Fix::Visit("https://cli.github.com".to_owned())),
        ),
    ]);
    checks.extend(signed_in(found));
    checks.extend([
        Check::found(
            "Terminals in containers",
            "Docker",
            found.docker.as_ref(),
            Fix::Visit("https://www.docker.com/products/docker-desktop/".to_owned()),
        ),
        Check::found(
            "Terminals in containers",
            "Apple container",
            found.container.as_ref(),
            Fix::Visit("https://github.com/apple/container/releases".to_owned()),
        ),
        bun(found),
    ]);
    checks
}

fn bun(found: &Found) -> Check {
    let group = "Working on Mozaic itself";
    match &found.bun {
        Some(version) if !at_least(version, BUN) => Check {
            group,
            name: format!("bun {version}"),
            problem: Some(format!(
                "is older than {BUN}, and an older bun rewrites bun.lock"
            )),
            fix: Some(Fix::Run("bun upgrade".to_owned())),
        },
        version => Check::found(
            group,
            "bun",
            version.as_ref(),
            Fix::Run("curl -fsSL https://bun.sh/install | bash".to_owned()),
        ),
    }
}

fn claude(found: &Found) -> Check {
    let install = Fix::Run("curl -fsSL https://claude.ai/install.sh | bash".to_owned());
    let Some(version) = found.claude.as_ref() else {
        return Check::found(YOUR_AGENT, "Claude Code", None, install);
    };
    let name = format!("Claude Code {version}");
    let (problem, fix) = if !at_least(version, OLDEST_CLAUDE) {
        (
            Some(format!(
                "is older than the {OLDEST_CLAUDE} your agent needs"
            )),
            Some(Fix::Run("claude update".to_owned())),
        )
    } else if !found.claude_signed_in {
        (
            Some("isn't signed in".to_owned()),
            Some(Fix::Run("claude auth login".to_owned())),
        )
    } else {
        (None, None)
    };
    Check {
        group: YOUR_AGENT,
        name,
        problem,
        fix,
    }
}

fn signed_in(found: &Found) -> Option<Check> {
    found.gh.as_ref()?;
    Some(Check {
        group: SHARING,
        name: "gh signed in".to_owned(),
        problem: (!found.gh_signed_in).then(|| "isn't signed in".to_owned()),
        fix: (!found.gh_signed_in).then(|| Fix::Run("gh auth login".to_owned())),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Needs {
    git: bool,
    tools: bool,
}

impl Needs {
    pub const GIT: Needs = Needs {
        git: true,
        tools: false,
    };

    pub fn to_build(source: &Path) -> Needs {
        Needs {
            git: false,
            tools: crate::source::compiles(source),
        }
    }

    pub fn to_make(source: &Path) -> Needs {
        Needs {
            git: true,
            ..Needs::to_build(source)
        }
    }
}

fn missing(needs: Needs, found: &Found, wanted: &str) -> Vec<String> {
    let mut missing = Vec::new();
    if needs.tools {
        if !found.apples_tools {
            missing.push(APPLES_TOOLS.to_owned());
        }
        missing.extend(missing_rust(found, wanted));
        if found.wasm_tools.is_none() {
            missing.push("wasm-tools".to_owned());
        }
    }
    if needs.git && found.git.is_none() {
        missing.push("git".to_owned());
    }
    missing
}

fn missing_rust(found: &Found, wanted: &str) -> Vec<String> {
    let Some(version) = &found.rustc else {
        return vec!["Rust".to_owned()];
    };
    if !found.rustup {
        return Vec::new();
    }
    let old = (!at_least(version, wanted)).then(|| format!("Rust {wanted} or newer"));
    let could_list = !found.targets.is_empty();
    let targets = TARGETS
        .into_iter()
        .filter(|target| could_list && !found.targets.iter().any(|have| have == target))
        .map(|target| format!("the {target} target"));
    old.into_iter().chain(targets).collect()
}

fn lacking(missing: &[String]) -> String {
    let arent = missing.len() > 1 || missing.iter().any(|name| name == APPLES_TOOLS);
    format!(
        "this needs {}, which {} installed; run mozaic doctor {ONLY_BUILDING}",
        listed(missing),
        if arent { "aren't" } else { "isn't" }
    )
}

pub fn refused(paths: &Paths, needs: Needs) -> Option<ExitCode> {
    let found = Shell::beside_yours(paths).look_needed(needs);
    let missing = missing(needs, &found, &wanted_rust(&paths.sdk));
    if missing.is_empty() {
        return None;
    }
    eprintln!("mozaic ext: {}", lacking(&missing));
    Some(ExitCode::from(LACKING))
}

pub fn git_runs(paths: &Paths) -> bool {
    let found = Shell::beside_yours(paths).look_needed(Needs::GIT);
    found.git.is_some()
}

fn git_on(path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|folder| folder.join("git"))
        .find(|git| {
            std::fs::metadata(git)
                .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
        })
}

fn may_run(git: &Path, apples_tools: bool) -> bool {
    apples_tools || git != Path::new(APPLES_GIT)
}

fn waited(mut look: impl FnMut() -> bool, mut sleep: impl FnMut(Duration)) -> bool {
    for _ in 0..LOOKS {
        if look() {
            return true;
        }
        sleep(LOOK_EVERY);
    }
    look()
}

struct Shell {
    path: OsString,
    dir: PathBuf,
}

impl Shell {
    fn new(home: &Path, dir: PathBuf) -> Shell {
        let path = std::env::var_os("PATH").unwrap_or_default();
        Shell {
            path: crate::tools::path(home, &path),
            dir,
        }
    }

    fn beside_yours(paths: &Paths) -> Shell {
        let yours = paths.your_extensions();
        let dir = if yours.is_dir() {
            yours
        } else {
            paths.home.clone()
        };
        Shell::new(&paths.home, dir)
    }

    fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        command.env("PATH", &self.path).current_dir(&self.dir);
        command
    }

    fn said(&self, program: impl AsRef<OsStr>, args: &[&str]) -> Option<String> {
        let output = self
            .command(program)
            .args(args)
            .env(NO_DOWNLOADS, "0")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|output| output.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    fn version(&self, program: impl AsRef<OsStr>) -> Option<String> {
        let said = self.said(program, &["--version"])?;
        let line = said.lines().next().unwrap_or_default();
        Some(
            line.split_whitespace()
                .find(|word| {
                    word.trim_start_matches('v')
                        .starts_with(|first: char| first.is_ascii_digit())
                })
                .unwrap_or(line)
                .trim_end_matches(',')
                .to_owned(),
        )
    }

    fn git(&self, apples_tools: bool) -> Option<String> {
        let git = git_on(&std::env::var_os("PATH")?)?;
        let real = git.canonicalize().unwrap_or_else(|_| git.clone());
        may_run(&real, apples_tools)
            .then(|| self.version(&git))
            .flatten()
    }

    fn look_tools(&self) -> Found {
        Found {
            apples_tools: self.apples_tools(),
            rustc: self.version("cargo").and_then(|_| self.version("rustc")),
            rustup: self.said("rustup", &["--version"]).is_some(),
            targets: self
                .said("rustup", &["target", "list", "--installed"])
                .map(|listed| listed.lines().map(str::to_owned).collect())
                .unwrap_or_default(),
            wasm_tools: self.version("wasm-tools"),
            ..Found::default()
        }
    }

    fn look_needed(&self, needs: Needs) -> Found {
        let found = if needs.tools {
            self.look_tools()
        } else {
            Found {
                apples_tools: self.apples_tools(),
                ..Found::default()
            }
        };
        Found {
            git: needs.git.then(|| self.git(found.apples_tools)).flatten(),
            ..found
        }
    }

    fn look_building(&self) -> Found {
        let found = self.look_tools();
        Found {
            git: self.git(found.apples_tools),
            brew: self.said("brew", &["--version"]).is_some(),
            ..found
        }
    }

    fn look(&self) -> Found {
        Found {
            node: self.version("node"),
            npm: self.version("npm"),
            claude: self.version("claude"),
            claude_signed_in: self.said("claude", &["auth", "status"]).is_some(),
            gh: self.version("gh"),
            gh_signed_in: self.said("gh", &["auth", "status"]).is_some(),
            docker: self.version("docker"),
            container: self.version("container"),
            bun: self.version("bun"),
            ..self.look_building()
        }
    }

    fn look_setup(&self) -> Found {
        let gh = self.version("gh");
        let claude = self.version("claude");
        Found {
            node: self.version("node"),
            npm: self.version("npm"),
            claude_signed_in: claude.is_some()
                && self.said("claude", &["auth", "status"]).is_some(),
            claude,
            gh_signed_in: gh.is_some() && self.said("gh", &["auth", "status"]).is_some(),
            gh,
            brew: self.said("brew", &["--version"]).is_some(),
            ..Found::default()
        }
    }

    fn apples_tools(&self) -> bool {
        self.said("xcode-select", &["-p"]).is_some()
    }

    fn run(&self, line: &str) -> bool {
        self.command("sh")
            .args(["-c", line])
            .status()
            .is_ok_and(|status| status.success())
    }
}

fn wanted_rust(sdk: &Path) -> String {
    std::fs::read_to_string(sdk.join("Cargo.toml"))
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|manifest| {
            manifest
                .get("workspace")?
                .get("package")?
                .get("rust-version")?
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| RUST.to_owned())
}

fn json_of(check: &Check, optional: bool) -> serde_json::Value {
    let fix = match &check.fix {
        Some(Fix::Run(line)) => serde_json::json!({ "run": line }),
        Some(Fix::Visit(url)) => serde_json::json!({ "visit": url }),
        None => serde_json::Value::Null,
    };
    serde_json::json!({
        "name": check.name,
        "problem": check.problem,
        "fix": fix,
        "optional": optional,
    })
}

pub fn setup_json(found: &Found) -> String {
    let setup: Vec<serde_json::Value> = checks(found, RUST)
        .iter()
        .filter(|check| check.group == YOUR_AGENT || check.group == SHARING)
        .map(|check| json_of(check, check.group == SHARING))
        .collect();
    serde_json::Value::Array(setup).to_string()
}

fn building(found: &Found, wanted: &str) -> Vec<Check> {
    checks(found, wanted)
        .into_iter()
        .filter(Check::required)
        .collect()
}

fn is_unmet_by_rustup(check: &Check) -> bool {
    check.problem.is_some() && (check.name.starts_with("Rust") || check.name.ends_with(" target"))
}

fn building_json(found: &Found, wanted: &str) -> String {
    let builds_as_it_is = missing_rust(found, wanted).is_empty();
    let building = building(found, wanted)
        .iter()
        .map(|check| json_of(check, builds_as_it_is && is_unmet_by_rustup(check)))
        .collect();
    serde_json::Value::Array(building).to_string()
}

fn shown(checks: &[Check]) {
    let mut group = "";
    for check in checks {
        if check.group != group {
            group = check.group;
            println!("{group}");
        }
        match (&check.problem, &check.fix) {
            (None, _) => println!("  ✓ {}", check.name),
            (Some(problem), Some(Fix::Run(line))) => {
                println!("  ✗ {} {problem}: {line}", check.name)
            }
            (Some(problem), Some(Fix::Visit(url))) => {
                println!("  ✗ {} {problem}: get it from {url}", check.name)
            }
            (Some(problem), None) => println!("  ✗ {} {problem}", check.name),
        }
    }
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let shell = Shell::beside_yours(&paths);
    let wanted = wanted_rust(&paths.sdk);
    let (only_building, yes) = match args {
        [] => (false, false),
        [flag] if flag == YES => (false, true),
        [flag] if flag == ONLY_BUILDING => (true, false),
        [only, json] if only == ONLY_BUILDING && json == JSON => {
            println!("{}", building_json(&shell.look_building(), &wanted));
            return Ok(ExitCode::SUCCESS);
        }
        [setup, json] if setup == SETUP && json == JSON => {
            let shell = Shell::new(&paths.home, paths.home.clone());
            println!("{}", setup_json(&shell.look_setup()));
            return Ok(ExitCode::SUCCESS);
        }
        _ => return Err(crate::USAGE.to_owned()),
    };
    let look = || {
        if only_building {
            building(&shell.look_building(), &wanted)
        } else {
            checks(&shell.look(), &wanted)
        }
    };
    let first = look();
    shown(&first);
    let offered: Vec<&String> = first
        .iter()
        .filter_map(|check| match &check.fix {
            Some(Fix::Run(line)) => Some(line),
            _ => None,
        })
        .fold(Vec::new(), |mut lines, line| {
            if !lines.contains(&line) {
                lines.push(line);
            }
            lines
        });
    let asking = !yes && crate::prompt::answerable();
    let mut ran = false;
    for line in offered {
        if yes || (asking && crate::prompt::confirmed(&format!("Run `{line}`?"), true)) {
            ran = true;
            if !shell.run(line) {
                println!("`{line}` didn't finish; its output above says why.");
            } else if line == INSTALL_APPLES_TOOLS {
                println!("Waiting for Apple's installer to finish. Press Ctrl-C to stop.");
                if !waited(|| shell.apples_tools(), std::thread::sleep) {
                    println!("Apple's installer hasn't finished after 30 minutes.");
                }
            }
        }
    }
    let last = if ran {
        println!();
        let again = look();
        shown(&again);
        again
    } else {
        first
    };
    let missing: Vec<&str> = last
        .iter()
        .filter(|check| check.required() && check.problem.is_some())
        .map(|check| check.name.as_str())
        .collect();
    if missing.is_empty() {
        println!("You can build extensions.");
        return Ok(ExitCode::SUCCESS);
    }
    println!("Building extensions still needs: {}.", missing.join(", "));
    Ok(ExitCode::from(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Found {
        let have = |version: &str| Some(version.to_owned());
        Found {
            apples_tools: true,
            rustc: have("1.99.1"),
            rustup: true,
            targets: TARGETS.map(str::to_owned).to_vec(),
            wasm_tools: have("1.240.0"),
            git: have("2.50.1"),
            node: have("v24.1.0"),
            npm: have("11.3.0"),
            claude: have("2.1.308"),
            claude_signed_in: true,
            gh: have("2.80.0"),
            gh_signed_in: true,
            docker: have("28.3.2"),
            container: have("1.7.1"),
            bun: have("1.4.0"),
            brew: true,
        }
    }

    fn problems(found: &Found) -> Vec<(String, Option<Fix>)> {
        checks(found, "1.99")
            .into_iter()
            .filter(|check| check.problem.is_some())
            .map(|check| (check.name, check.fix))
            .collect()
    }

    #[test]
    fn a_tool_that_isnt_installed_points_to_doctor() {
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert_eq!(
            unran("wasm-tools component new", &missing),
            "couldn't run wasm-tools component new: it isn't installed, and mozaic doctor can set it up"
        );
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert!(unran("cargo test", &denied).starts_with("running cargo test: "));
    }

    #[test]
    fn apples_container_is_listed_beside_docker_and_neither_is_required() {
        let found = Found {
            docker: None,
            container: None,
            ..ready()
        };
        let all = checks(&found, "1.99");
        let missing: Vec<&str> = all
            .iter()
            .filter(|check| check.group == "Terminals in containers")
            .map(|check| check.name.as_str())
            .collect();
        assert_eq!(missing, ["Docker", "Apple container"]);
        assert!(
            all.iter()
                .filter(|check| check.problem.is_some())
                .all(|check| !check.required())
        );
    }

    #[test]
    fn apples_tools_come_first_since_rusts_linker_needs_them() {
        let found = Found {
            apples_tools: false,
            git: None,
            ..ready()
        };
        let install = || Some(Fix::Run("xcode-select --install".to_owned()));
        assert_eq!(
            problems(&found),
            [
                ("Apple's command line tools".to_owned(), install()),
                ("git".to_owned(), install()),
            ]
        );
        assert_eq!(checks(&found, "1.99")[0].name, "Apple's command line tools");
    }

    #[test]
    fn apples_git_runs_only_once_its_tools_are_there_and_another_git_always_does() {
        assert!(!may_run(Path::new("/usr/bin/git"), false));
        assert!(may_run(Path::new("/usr/bin/git"), true));
        assert!(may_run(Path::new("/opt/homebrew/bin/git"), false));
    }

    #[test]
    fn git_is_the_first_one_on_the_path_that_can_run() {
        let dir = tempfile::tempdir().unwrap();
        let git = |folder: &str, mode: u32| {
            let git = dir.path().join(folder).join("git");
            std::fs::create_dir_all(git.parent().unwrap()).unwrap();
            std::fs::write(&git, "").unwrap();
            std::fs::set_permissions(&git, PermissionsExt::from_mode(mode)).unwrap();
            git
        };
        git("plain", 0o644);
        let first = git("first", 0o755);
        git("second", 0o755);
        let path = |folders: &[&str]| {
            std::env::join_paths(folders.iter().map(|folder| dir.path().join(folder))).unwrap()
        };
        assert_eq!(
            git_on(&path(&["missing", "plain", "first", "second"])),
            Some(first)
        );
        assert_eq!(git_on(&path(&["missing", "plain"])), None);
    }

    #[test]
    fn the_wait_for_apples_installer_looks_every_five_seconds_and_gives_up_after_half_an_hour() {
        let mut looks = 0;
        let mut slept = Duration::ZERO;
        assert!(waited(
            || {
                looks += 1;
                looks == 4
            },
            |time| slept += time
        ));
        assert_eq!(slept, Duration::from_secs(15));
        let mut slept = Duration::ZERO;
        assert!(!waited(|| false, |time| slept += time));
        assert_eq!(slept, Duration::from_secs(30 * 60));
    }

    fn source(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        for file in files {
            std::fs::write(dir.path().join(file), "").unwrap();
        }
        dir
    }

    #[test]
    fn a_crate_and_a_panel_need_the_tools_and_data_alone_needs_only_git() {
        let krate = source(&["mozaic.toml", "Cargo.toml", "src/lib.rs"]);
        let panel = source(&["mozaic.toml", "panel.wit", "src/panel.rs"]);
        let data = source(&["mozaic.toml"]);
        let nothing = Found::default();
        let all = ["Apple's command line tools", "Rust", "wasm-tools", "git"];
        for compiled in [&krate, &panel] {
            assert_eq!(
                missing(Needs::to_make(compiled.path()), &nothing, "1.99"),
                all
            );
            assert_eq!(
                missing(Needs::to_build(compiled.path()), &nothing, "1.99"),
                all[..3]
            );
            assert!(missing(Needs::to_make(compiled.path()), &ready(), "1.99").is_empty());
        }
        assert_eq!(
            missing(Needs::to_make(data.path()), &nothing, "1.99"),
            ["git"]
        );
        assert!(missing(Needs::to_build(data.path()), &nothing, "1.99").is_empty());
        assert_eq!(missing(Needs::GIT, &nothing, "1.99"), ["git"]);
    }

    #[test]
    fn rust_without_rustup_is_trusted_and_with_it_has_to_be_new_and_have_its_targets() {
        let tools = Needs {
            git: false,
            tools: true,
        };
        let old = Found {
            rustc: Some("1.85.0".to_owned()),
            targets: vec!["wasm32-unknown-unknown".to_owned()],
            ..ready()
        };
        assert_eq!(
            missing(tools, &old, "1.99"),
            ["Rust 1.99 or newer", "the wasm32-wasip2 target"]
        );
        let without_rustup = Found {
            rustup: false,
            targets: Vec::new(),
            ..old
        };
        assert!(missing(tools, &without_rustup, "1.99").is_empty());
        let unlisted = Found {
            targets: Vec::new(),
            ..ready()
        };
        assert!(missing(tools, &unlisted, "1.99").is_empty());
    }

    #[test]
    fn what_a_command_lacks_is_one_sentence_that_points_to_doctor() {
        let said = |names: &[&str]| {
            lacking(
                &names
                    .iter()
                    .map(|name| (*name).to_owned())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            said(&["Rust", "wasm-tools"]),
            "this needs Rust and wasm-tools, which aren't installed; run mozaic doctor --building"
        );
        assert_eq!(
            said(&["git"]),
            "this needs git, which isn't installed; run mozaic doctor --building"
        );
        assert_eq!(
            said(&["Apple's command line tools"]),
            "this needs Apple's command line tools, which aren't installed; run mozaic doctor --building"
        );
    }

    #[test]
    fn the_building_list_is_json_of_that_group_alone() {
        let found = Found {
            wasm_tools: None,
            node: None,
            ..ready()
        };
        let listed: serde_json::Value =
            serde_json::from_str(&building_json(&found, "1.99")).unwrap();
        let names: Vec<&str> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|check| check["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "Apple's command line tools",
                "Rust 1.99.1",
                "wasm32-unknown-unknown target",
                "wasm32-wasip2 target",
                "wasm-tools",
                "git 2.50.1"
            ]
        );
        assert_eq!(
            listed[4],
            serde_json::json!({
                "name": "wasm-tools",
                "problem": "isn't installed",
                "fix": { "run": "brew install wasm-tools" },
                "optional": false
            })
        );
    }

    #[test]
    fn rust_that_builds_without_rustup_is_optional_in_the_building_list() {
        let needed = |found: &Found| -> Vec<String> {
            let listed: Vec<serde_json::Value> =
                serde_json::from_str(&building_json(found, "1.99")).unwrap();
            listed
                .iter()
                .filter(|check| !check["problem"].is_null() && check["optional"] == false)
                .map(|check| check["name"].as_str().unwrap().to_owned())
                .collect()
        };
        let homebrews = Found {
            rustup: false,
            targets: Vec::new(),
            wasm_tools: None,
            ..ready()
        };
        assert_eq!(needed(&homebrews), ["wasm-tools"]);
        let none = Found {
            rustc: None,
            ..homebrews
        };
        assert_eq!(
            needed(&none),
            [
                "Rust",
                "wasm32-unknown-unknown target",
                "wasm32-wasip2 target",
                "wasm-tools"
            ]
        );
    }

    #[test]
    fn everything_installed_has_nothing_to_fix() {
        assert_eq!(problems(&ready()), []);
    }

    #[test]
    fn a_missing_target_is_added_and_only_the_missing_one() {
        let found = Found {
            targets: vec![
                "wasm32-unknown-unknown".to_owned(),
                "aarch64-apple-darwin".to_owned(),
            ],
            ..ready()
        };
        assert_eq!(
            problems(&found),
            [(
                "wasm32-wasip2 target".to_owned(),
                Some(Fix::Run("rustup target add wasm32-wasip2".to_owned()))
            )]
        );
    }

    #[test]
    fn rust_older_than_the_sdk_wants_is_updated() {
        let found = Found {
            rustc: Some("1.85.0".to_owned()),
            ..ready()
        };
        assert_eq!(
            problems(&found),
            [(
                "Rust 1.85.0".to_owned(),
                Some(Fix::Run(
                    "rustup default stable && rustup update stable".to_owned()
                ))
            )]
        );
        assert!(at_least("1.99.1", "1.99"));
        assert!(at_least("1.100.0", "1.99"));
        assert!(!at_least("1.98.9", "1.99"));
    }

    #[test]
    fn bun_older_than_the_lockfile_needs_is_upgraded() {
        let found = Found {
            bun: Some("1.3.11".to_owned()),
            ..ready()
        };
        assert_eq!(
            problems(&found),
            [(
                "bun 1.3.11".to_owned(),
                Some(Fix::Run("bun upgrade".to_owned()))
            )]
        );
    }

    #[test]
    fn without_homebrew_tools_come_from_cargo_or_their_sites() {
        let found = Found {
            wasm_tools: None,
            node: None,
            gh: None,
            brew: false,
            ..ready()
        };
        assert_eq!(
            problems(&found),
            [
                (
                    "wasm-tools".to_owned(),
                    Some(Fix::Run("cargo install wasm-tools --locked".to_owned()))
                ),
                (
                    "node".to_owned(),
                    Some(Fix::Visit("https://nodejs.org".to_owned()))
                ),
                (
                    "gh".to_owned(),
                    Some(Fix::Visit("https://cli.github.com".to_owned()))
                ),
            ]
        );
        let brewed = Found {
            brew: true,
            ..found
        };
        assert_eq!(
            problems(&brewed)[0].1,
            Some(Fix::Run("brew install wasm-tools".to_owned()))
        );
    }

    #[test]
    fn gh_has_to_be_signed_in_to_offer_changes() {
        let signed_out = Found {
            gh_signed_in: false,
            ..ready()
        };
        assert_eq!(
            problems(&signed_out),
            [(
                "gh signed in".to_owned(),
                Some(Fix::Run("gh auth login".to_owned()))
            )]
        );
        let uninstalled = Found {
            gh: None,
            gh_signed_in: false,
            ..ready()
        };
        assert_eq!(problems(&uninstalled).len(), 1);
        assert!(
            checks(&signed_out, "1.99")
                .iter()
                .filter(|check| check.problem.is_some())
                .all(|check| !check.required())
        );
    }

    #[test]
    fn only_what_building_needs_is_required() {
        let found = Found {
            docker: None,
            container: None,
            bun: None,
            claude: None,
            ..ready()
        };
        assert!(
            checks(&found, "1.99")
                .iter()
                .filter(|check| check.problem.is_some())
                .all(|check| !check.required())
        );
        let unbuildable = Found {
            git: None,
            ..ready()
        };
        assert!(
            checks(&unbuildable, "1.99")
                .iter()
                .any(|check| check.required() && check.problem.is_some())
        );
    }

    #[test]
    fn claude_code_has_to_be_new_enough_and_signed_in() {
        let old = Found {
            claude: Some("2.0.9".to_owned()),
            ..ready()
        };
        assert_eq!(
            problems(&old),
            [(
                "Claude Code 2.0.9".to_owned(),
                Some(Fix::Run("claude update".to_owned()))
            )]
        );
        let signed_out = Found {
            claude_signed_in: false,
            ..ready()
        };
        assert_eq!(
            problems(&signed_out),
            [(
                "Claude Code 2.1.308".to_owned(),
                Some(Fix::Run("claude auth login".to_owned()))
            )]
        );
        let missing = Found {
            claude: None,
            ..ready()
        };
        assert_eq!(
            problems(&missing),
            [(
                "Claude Code".to_owned(),
                Some(Fix::Run(
                    "curl -fsSL https://claude.ai/install.sh | bash".to_owned()
                ))
            )]
        );
    }

    #[test]
    fn the_setup_list_is_json_of_what_your_agent_and_make_a_pr_need() {
        let found = Found {
            gh_signed_in: false,
            node: None,
            brew: false,
            ..ready()
        };
        let listed: serde_json::Value = serde_json::from_str(&setup_json(&found)).unwrap();
        let names: Vec<&str> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|check| check["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "node",
                "npm 11.3.0",
                "Claude Code 2.1.308",
                "gh 2.80.0",
                "gh signed in"
            ]
        );
        assert_eq!(
            listed[0]["fix"],
            serde_json::json!({ "visit": "https://nodejs.org" })
        );
        assert_eq!(listed[0]["optional"], false);
        assert_eq!(
            listed[4],
            serde_json::json!({
                "name": "gh signed in",
                "problem": "isn't signed in",
                "fix": { "run": "gh auth login" },
                "optional": true
            })
        );
    }
}
