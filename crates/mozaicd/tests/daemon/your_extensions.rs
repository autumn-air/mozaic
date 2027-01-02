use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use common::{
    Client, Daemon, answer_where, ask, built, copy_dir, customized, keep_apart, mozaic_command,
    repo, watch, without_git,
};
use mozaic_window::{ListContributions, OfferedSection, ToDaemon, ToWindow};
use mozaicd::installed::{self, Record};
use serde_json::json;

const BUILDING: Duration = Duration::from_secs(300);

fn shared_target() -> PathBuf {
    built("customized/target")
}

fn builtins(dir: &Path) -> PathBuf {
    let builtins = dir.join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in ["devtools", "catalog"] {
        copy_dir(&built("extensions").join(name), &builtins.join(name));
    }
    builtins
}

fn renamed_catalog(into: &Path, title: &str) {
    copy_dir(&built("extensions/catalog"), into);
    let manifest = into.join("mozaic.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        text.replace(
            "title = \"Extensions\"\n",
            &format!("title = \"{title}\"\n"),
        ),
    )
    .unwrap();
}

async fn sections(client: &mut Client, id: u32) -> Vec<OfferedSection> {
    client.send(&ToDaemon::ListSections { value: id }).await;
    client
        .until(|message| match message {
            ToWindow::Sections(listed) if listed.id == id => Some(listed.sections.clone()),
            _ => None,
        })
        .await
}

async fn titles(client: &mut Client, id: u32) -> Vec<String> {
    sections(client, id)
        .await
        .into_iter()
        .filter(|section| section.pkg == "mozaic:catalog")
        .map(|section| section.title)
        .collect()
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn your_copy_of_a_builtin_replaces_it_and_a_broken_one_of_yours_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let yours = dir.path().join("config/extensions");
    renamed_catalog(&yours.join("catalog"), "My extensions");
    std::fs::create_dir_all(yours.join("broken")).unwrap();
    std::fs::write(yours.join("broken/mozaic.toml"), "id = \"me.broken\"\n").unwrap();
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert_eq!(titles(&mut client, 1).await, vec!["My extensions"]);
}

fn broken(yours: &Path, name: &str) {
    std::fs::create_dir_all(yours.join(name)).unwrap();
    std::fs::write(yours.join(name).join("mozaic.toml"), "id = \"me.broken\"\n").unwrap();
}

async fn problems_where(client: &mut Client, id: u32, found: impl Fn(&[String]) -> bool) {
    answer_where(client, id, |value| {
        let lines: Vec<String> = value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|line| line.as_str().map(str::to_owned))
            .collect();
        found(&lines)
    })
    .await;
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn catalog_is_told_which_of_your_extensions_didnt_load_at_start_and_after_each_reload() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let yours = dir.path().join("config/extensions");
    broken(&yours, "first");
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    watch(
        &mut client,
        1,
        "mozaic:catalog",
        "mozaic:catalog/load-problems",
        json!({}),
    )
    .await;
    problems_where(&mut client, 1, |lines| {
        lines.len() == 1
            && lines[0].starts_with("your extension in ")
            && lines[0].contains("first didn't load")
    })
    .await;

    broken(&yours, "second");
    problems_where(&mut client, 1, |lines| lines.len() == 2).await;

    std::fs::remove_dir_all(yours.join("first")).unwrap();
    problems_where(&mut client, 1, |lines| {
        lines.len() == 1 && lines[0].contains("second didn't load")
    })
    .await;

    broken(&daemon.paths.installed(), "me-third");
    problems_where(&mut client, 1, |lines| {
        lines.len() == 2 && lines[1].contains("installed/me-third didn't load")
    })
    .await;
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn an_extension_linked_while_mozaic_runs_loads_and_unlinking_it_brings_the_builtin_back() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let copy = dir.path().join("checkout/catalog");
    renamed_catalog(&copy, "Linked extensions");
    let yours = dir.path().join("config/extensions");
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert_eq!(titles(&mut client, 1).await, vec!["Extensions"]);

    std::fs::create_dir_all(&yours).unwrap();
    std::os::unix::fs::symlink(&copy, yours.join("catalog")).unwrap();
    client
        .until(|message| matches!(message, ToWindow::ExtensionsChanged).then_some(()))
        .await;
    let mut id = 2;
    let deadline = Instant::now() + Duration::from_secs(10);
    while titles(&mut client, id).await != vec!["Linked extensions"] {
        assert!(Instant::now() < deadline, "the linked copy never loaded");
        tokio::time::sleep(Duration::from_millis(200)).await;
        id += 1;
    }

    std::fs::remove_file(yours.join("catalog")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while titles(&mut client, id).await != vec!["Extensions"] {
        assert!(Instant::now() < deadline, "the built-in never came back");
        tokio::time::sleep(Duration::from_millis(200)).await;
        id += 1;
    }
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn an_item_for_a_place_no_extension_offers_is_left_out_and_its_extension_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let yours = dir.path().join("config/extensions");
    renamed_catalog(&yours.join("catalog"), "My extensions");
    let manifest = yours.join("catalog/mozaic.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        format!("{text}\n[[item]]\nplace = \"mozaic:nowhere/x\"\nquery = \"section\"\n"),
    )
    .unwrap();
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert_eq!(titles(&mut client, 1).await, vec!["My extensions"]);
    client
        .send(&ToDaemon::ListContributions(
            mozaic_window::ListContributions {
                id: 2,
                kind: "item".into(),
            },
        ))
        .await;
    let offered = client
        .until(|message| match message {
            ToWindow::Contributions(listed) if listed.id == 2 => Some(listed.offered.clone()),
            _ => None,
        })
        .await;
    assert!(offered.is_empty(), "{offered:?}");
}

fn customize(config: &Path, name: &str) -> Output {
    customized(config)
        .args(["ext", "customize", name])
        .env("MOZAIC_SDK", repo())
        .env("CARGO_TARGET_DIR", shared_target())
        .output()
        .unwrap()
}

fn git_command() -> Command {
    let mut command = Command::new("git");
    without_git(&mut command);
    command
}

fn git(folder: &Path, args: &[&str]) -> String {
    let output = git_command()
        .current_dir(folder)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[test]
#[ignore = "builds git from its source, which the real tier does"]
fn customizing_a_builtin_copies_its_source_into_a_repo_of_yours_and_builds_it() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let made = customize(&config, "git");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let copy = config.join("extensions/git");
    for file in [
        "mozaic.toml",
        "Cargo.toml",
        "src/lib.rs",
        "wit/git.wit",
        ".gitignore",
        "folds.wasm",
        "reactor.wasm",
    ] {
        assert!(copy.join(file).is_file(), "{file} is missing");
    }
    assert!(!copy.join(".building").exists());
    let guide = std::fs::read_to_string(copy.join("AGENTS.md")).unwrap();
    assert!(guide.contains("add a setting for it with today's behavior as the default"));
    assert!(guide.contains("`wit/git.wit`"));
    assert!(guide.contains("Run `mozaic guide git`"));
    assert!(guide.contains("docs/extensions/walkthrough.md"));
    assert_eq!(
        std::fs::read_to_string(copy.join("CLAUDE.md")).unwrap(),
        "@AGENTS.md\n"
    );
    assert_eq!(
        git(&copy, &["log", "--format=%an: %s"]),
        "Mozaic: Shipped git"
    );
    assert_eq!(git(&copy, &["status", "--porcelain"]), "");

    let lib = copy.join("src/lib.rs");
    let source = std::fs::read_to_string(&lib).unwrap();
    std::fs::write(&lib, format!("{source}fn broken( {{}}\n")).unwrap();
    let built = customized(&config)
        .args(["build", "--json"])
        .arg(&copy)
        .env("MOZAIC_SDK", repo())
        .env("CARGO_TARGET_DIR", shared_target())
        .output()
        .unwrap();
    assert!(!built.status.success());
    let stdout = String::from_utf8_lossy(&built.stdout);
    let finished: serde_json::Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    let problem = &finished["finished"]["problems"][0];
    assert_eq!(
        problem["at"]["file"],
        lib.canonicalize().unwrap().display().to_string()
    );
    assert_eq!(problem["at"]["line"], source.lines().count() + 1);
    std::fs::write(&lib, source).unwrap();

    let again = customize(&config, "git");
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("is yours already"));
    let unknown = customize(&config, "nothing");
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("ships no extension named nothing"));
}

#[tokio::test]
#[ignore = "builds git from its source and loads the built extensions, which the real tier does"]
async fn customize_makes_your_copy_opens_its_workspace_and_rebuilds_it_as_it_changes() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in [
        "devtools",
        "catalog",
        "workspace",
        "canvas",
        "terminal",
        "file",
        "git",
    ] {
        copy_dir(&built("extensions").join(name), &builtins.join(name));
    }
    let daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
        paths.cache = built("customized/cache");
    });
    let folder = daemon.paths.config.join("extensions/git");
    let mut window = Client::connect(&daemon.paths.socket()).await.unwrap();
    watch(
        &mut window,
        1,
        "mozaic:workspace",
        "mozaic:workspace/workspaces",
        json!({}),
    )
    .await;
    answer_where(&mut window, 1, |_| true).await;
    watch(
        &mut window,
        2,
        "mozaic:devtools",
        "mozaic:devtools/yours",
        json!({}),
    )
    .await;

    let mut page = Client::connect(&daemon.paths.socket()).await.unwrap();
    page.patience = BUILDING;
    let reply = ask(
        &mut page,
        3,
        "mozaic:catalog",
        "mozaic:devtools/customize",
        json!({"name": "git"}),
    )
    .await;
    assert_eq!(reply["_tag"], "ok", "{reply}");
    assert_eq!(reply["value"], folder.display().to_string());

    let asked = window
        .until(|message| match message {
            ToWindow::Live(live) if live.typ == "mozaic:workspace/template-asked" => {
                Some(serde_json::from_str::<serde_json::Value>(&live.payload).unwrap())
            }
            _ => None,
        })
        .await;
    assert_eq!(asked["template"]["name"], "Extension: git");
    assert_eq!(
        asked["template"]["panels"][0]["cwd"],
        folder.display().to_string()
    );
    window.patience = BUILDING;
    let yours = answer_where(&mut window, 2, |yours| {
        yours[0]["last"]["succeeded"] == true
    })
    .await;
    assert_eq!(yours[0]["name"], "git");

    watch(
        &mut window,
        5,
        "mozaic:catalog",
        "mozaic:catalog/section",
        json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}}),
    )
    .await;
    let shown = ask(
        &mut page,
        6,
        "mozaic:catalog",
        "mozaic:catalog/show",
        json!({"pkg": "mozaic:git"}),
    )
    .await;
    assert_eq!(shown["_tag"], "ok", "{shown}");
    let steps = |content: &serde_json::Value| {
        let blocks = content.as_array()?;
        blocks
            .iter()
            .any(|block| block["_tag"] == "section" && block["title"] == "Your change")
            .then(|| {
                blocks
                    .iter()
                    .find(|block| block["_tag"] == "checklist")
                    .cloned()
            })
            .flatten()
    };
    let built_in = |checklist: &serde_json::Value| {
        checklist["checks"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|check| {
                check["label"] == "Built"
                    && check["detail"]
                        .as_str()
                        .is_some_and(|built| built.starts_with("Built in"))
            })
    };
    let shown = answer_where(&mut window, 5, |content| {
        steps(content).is_some_and(|checklist| built_in(&checklist))
    })
    .await;
    let checklist = steps(&shown).unwrap();
    let labels: Vec<&str> = checklist["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|check| check["label"].as_str())
        .collect();
    assert_eq!(
        labels[..3],
        ["Copy made", "Built", "Tests pass"],
        "{checklist}"
    );
    assert!(!labels.contains(&"Offered"), "{checklist}");

    let again = ask(
        &mut page,
        4,
        "mozaic:catalog",
        "mozaic:devtools/customize",
        json!({"name": "git"}),
    )
    .await;
    assert_eq!(again["_tag"], "err", "{again}");
    assert!(again["value"].as_str().unwrap().contains("yours already"));
}

fn titled(content: &serde_json::Value, title: &str) -> Option<serde_json::Value> {
    content
        .as_array()?
        .iter()
        .find(|block| block["_tag"] == "banner" && block["title"] == title)
        .cloned()
}

#[tokio::test]
#[ignore = "loads the built extensions, which the real tier builds"]
async fn changing_a_builtin_without_rust_shows_what_it_needs_until_nothing_is_missing() {
    let bare = Bare::with_git();
    for program in ["env", "xcode-select"] {
        bare.stand_in(
            &format!("bin/{program}"),
            &format!("exec /usr/bin/{program} \"$@\""),
        );
    }
    let bin = bare.root().join("bin");
    let builtins = bare.root().join("builtins");
    for name in [
        "devtools",
        "catalog",
        "workspace",
        "canvas",
        "terminal",
        "file",
        "git",
    ] {
        copy_dir(&built("extensions").join(name), &builtins.join(name));
    }
    let daemon = Daemon::start_with(tempfile::tempdir().unwrap(), |paths| {
        paths.builtins = builtins;
        written(
            &paths.home.join(".profile"),
            &format!("export PATH='{}'\n", bin.display()),
        );
    });
    let mut window = Client::connect(&daemon.paths.socket()).await.unwrap();
    window.patience = BUILDING;
    watch(
        &mut window,
        1,
        "mozaic:catalog",
        "mozaic:catalog/section",
        json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}}),
    )
    .await;

    let mut page = Client::connect(&daemon.paths.socket()).await.unwrap();
    page.patience = BUILDING;
    let opened = ask(
        &mut page,
        2,
        "mozaic:catalog",
        "mozaic:catalog/show",
        json!({"pkg": ":new"}),
    )
    .await;
    assert_eq!(opened["_tag"], "ok", "{opened}");
    answer_where(&mut window, 1, |content| {
        titled(content, "Making extensions needs Rust").is_some()
    })
    .await;
    let refused = ask(
        &mut page,
        3,
        "mozaic:catalog",
        "mozaic:devtools/customize",
        json!({"name": "git"}),
    )
    .await;
    assert_eq!(refused["_tag"], "err", "{refused}");
    assert_eq!(
        refused["value"],
        "Changing extensions needs Rust; Extensions shows how to set it up"
    );
    assert!(!daemon.paths.config.join("extensions/git").exists());
    let needs = "Changing extensions needs Rust";
    let content = answer_where(&mut window, 1, |content| titled(content, needs).is_some()).await;
    let offer = titled(&content, needs).unwrap();
    assert_eq!(
        offer["detail"],
        "Mozaic builds it on this Mac. Still missing: Rust, wasm-tools."
    );
    assert_eq!(
        offer["primary"]["request"],
        "mozaic:devtools/install-building-tools"
    );

    for (tool, version) in [
        ("cargo", "cargo 1.99.1"),
        ("rustc", "rustc 1.99.1"),
        ("wasm-tools", "wasm-tools 1.240.0"),
    ] {
        bare.stand_in(&format!("bin/{tool}"), &format!("echo '{version}'"));
    }
    let looked = ask(
        &mut page,
        4,
        "mozaic:catalog",
        "mozaic:devtools/check-building-tools",
        json!({}),
    )
    .await;
    assert_eq!(looked["_tag"], "ok", "{looked}");
    let content = answer_where(&mut window, 1, |content| {
        titled(content, "Ready to build").is_some()
    })
    .await;
    let ready = titled(&content, "Ready to build").unwrap();
    assert_eq!(ready["primary"]["request"], "mozaic:devtools/customize");
}

fn committed(folder: &Path, message: &str) {
    for args in [
        vec!["add", "--all"],
        vec![
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=tester@localhost",
            "commit",
            "--quiet",
            "--message",
            message,
        ],
    ] {
        let status = git_command()
            .current_dir(folder)
            .args(&args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }
}

fn written(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn offer_with(root: &Path, name: &str, env: &[(&str, String)]) -> Output {
    let path = format!(
        "{}:{}",
        root.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    written(
        &root.join("review.md"),
        "### Found\n- nothing\n\n### Checked\n- `mozaic test`: passed\n",
    );
    mozaic_command(root)
        .args(["ext", "offer", name, "--review"])
        .arg(root.join("review.md"))
        .env(
            "MOZAIC_UPSTREAM",
            format!("file://{}", root.join("upstream.git").display()),
        )
        .env("PATH", path)
        .env("GH_ARGS", root.join("gh-args"))
        .env("GH_LOG", root.join("gh-log"))
        .env("GIT_AUTHOR_NAME", "Tester")
        .env("GIT_AUTHOR_EMAIL", "tester@localhost")
        .env("GIT_COMMITTER_NAME", "Tester")
        .env("GIT_COMMITTER_EMAIL", "tester@localhost")
        .envs(env.iter().map(|(key, value)| (key, value)))
        .output()
        .unwrap()
}

fn offer(root: &Path, name: &str) -> Output {
    offer_with(root, name, &[])
}

fn offerable(root: &Path) -> PathBuf {
    let seed = root.join("seed");
    written(&seed.join("extensions/git/src/lib.rs"), "fn shipped() {}\n");
    written(
        &seed.join("extensions/git/mozaic.toml"),
        "id = \"dev.mozaic.git\"\n",
    );
    written(
        &seed.join("extensions/ask-and-run/mozaic.toml"),
        "id = \"dev.mozaic.ask-and-run\"\n",
    );
    git(&seed, &["init", "--quiet", "--initial-branch", "main"]);
    committed(&seed, "Mozaic");
    let revision = git(&seed, &["rev-parse", "HEAD"]);
    git(
        root,
        &["clone", "--quiet", "--bare", "seed", "upstream.git"],
    );
    for name in ["git", "ask-and-run"] {
        let copy = root.join("config/extensions").join(name);
        copy_dir(&seed.join("extensions").join(name), &copy);
        git(&copy, &["init", "--quiet"]);
        committed(
            &copy,
            &format!(
                "Shipped {name}\n\nFrom {}/extensions/{name} at {revision}",
                seed.display()
            ),
        );
    }
    let copy = root.join("config/extensions/git");
    written(
        &copy.join("src/lib.rs"),
        "fn shipped() {}\nfn stashes() {}\n",
    );
    committed(&copy, "Show the stash count");
    written(&copy.join("src/menu.rs"), "fn menu() {}\n");
    written(&copy.join("AGENTS.md"), "# Your copy\n");
    written(&copy.join(".git/info/exclude"), "/AGENTS.md\n");
    written(
        &root.join("bin/gh"),
        "#!/bin/sh\ncase \"$1 $2\" in\n\"repo view\") printf '{\"viewerPermission\":\"%s\"}\\n' \"${GH_PERMISSION:-WRITE}\"; exit;;\n\"repo fork\") echo forked >> \"$GH_LOG\"; exit;;\n\"pr view\") printf '%s\\n' \"$GH_VIEW\"; exit;;\nesac\nif [ \"$1\" = api ]; then echo tester; exit; fi\nprintf '%s\\n' \"$@\" > \"$GH_ARGS\"\necho https://github.com/autumn-air/mozaic/pull/7\n",
    );
    std::fs::set_permissions(
        root.join("bin/gh"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    copy
}

#[test]
fn offering_your_change_pushes_a_branch_upstream_and_opens_a_pull_request() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let copy = offerable(root);
    let upstream = root.join("upstream.git");

    let offered = offer(root, "git");
    assert!(
        offered.status.success(),
        "{}",
        String::from_utf8_lossy(&offered.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&offered.stdout).trim(),
        "https://github.com/autumn-air/mozaic/pull/7"
    );
    let branch = git(
        &upstream,
        &[
            "branch",
            "--list",
            "offer/git-*",
            "--format=%(refname:short)",
        ],
    );
    assert!(branch.starts_with("offer/git-"), "{branch}");
    let shown = |file: &str| {
        git(
            &upstream,
            &["show", &format!("{branch}:extensions/git/{file}")],
        )
    };
    assert!(shown("src/lib.rs").contains("fn stashes"));
    assert!(shown("src/menu.rs").contains("fn menu"));
    assert_eq!(shown("AGENTS.md"), "");
    assert_eq!(
        git(&upstream, &["log", "-1", "--format=%s", &branch]),
        "Show the stash count"
    );
    assert_eq!(
        git(&copy, &["config", "--get", "mozaic.offered"]),
        "https://github.com/autumn-air/mozaic/pull/7"
    );
    let viewed = mozaic_command(root)
        .args(["ext", "offered", "git"])
        .env("PATH", format!("{}:{}", root.join("bin").display(), std::env::var("PATH").unwrap()))
        .env(
            "GH_VIEW",
            r#"{"url":"https://github.com/autumn-air/mozaic/pull/7","title":"Show the stash count","state":"OPEN","isDraft":false,"reviewDecision":"CHANGES_REQUESTED"}"#,
        )
        .output()
        .unwrap();
    assert!(
        viewed.status.success(),
        "{}",
        String::from_utf8_lossy(&viewed.stderr)
    );
    let status: serde_json::Value = serde_json::from_slice(&viewed.stdout).unwrap();
    assert_eq!(
        status,
        serde_json::json!({"url": "https://github.com/autumn-air/mozaic/pull/7", "title": "Show the stash count", "state": "open", "review": "changesRequested"})
    );
    let asked = std::fs::read_to_string(root.join("gh-args")).unwrap();
    assert!(asked.contains("--title\nShow the stash count\n"), "{asked}");
    assert!(asked.contains(&format!("--head\n{branch}\n")), "{asked}");
    assert!(asked.contains("--base\nmain\n"), "{asked}");
    let head = git(&upstream, &["rev-parse", &branch]);
    assert!(
        asked.contains(&format!(
            "## Review\n\nReviewed: {head}\n\n### Found\n- nothing"
        )),
        "{asked}"
    );
    assert!(!root.join("gh-log").exists());

    let unreviewed = mozaic_command(root)
        .args(["ext", "offer", "git"])
        .output()
        .unwrap();
    assert!(!unreviewed.status.success());
    let said = String::from_utf8_lossy(&unreviewed.stderr);
    assert!(said.contains("offering needs a review"), "{said}");

    let elsewhere = root.join("config/extensions/file");
    written(&elsewhere.join("mozaic.toml"), "id = \"old\"\n");
    git(&elsewhere, &["init", "--quiet"]);
    committed(
        &elsewhere,
        "Shipped file\n\nFrom /somewhere/extensions/file at 1111111111111111111111111111111111111111",
    );
    written(&elsewhere.join("mozaic.toml"), "id = \"new\"\n");
    let refused = offer(root, "file");
    assert!(!refused.status.success());
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(
        said.contains("GitHub doesn't have the version your copy started from"),
        "{said}"
    );
    assert!(said.contains("GitHub doesn't have 1111111"), "{said}");

    let unchanged = offer(root, "ask-and-run");
    assert!(!unchanged.status.success());
    assert!(
        String::from_utf8_lossy(&unchanged.stderr).contains("nothing to offer"),
        "{}",
        String::from_utf8_lossy(&unchanged.stderr)
    );
}

#[test]
fn an_account_that_cant_push_forks_pushes_to_its_fork_and_opens_the_pull_request_from_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let copy = offerable(root);
    git(
        root,
        &["clone", "--quiet", "--bare", "upstream.git", "fork.git"],
    );
    let instead = (
        "GIT_CONFIG_KEY_0",
        "url.file://".to_owned() + &root.join("fork.git").display().to_string() + ".insteadOf",
    );
    let offered = offer_with(
        root,
        "git",
        &[
            ("GH_PERMISSION", "READ".to_owned()),
            ("GIT_CONFIG_COUNT", "1".to_owned()),
            instead,
            (
                "GIT_CONFIG_VALUE_0",
                "https://github.com/tester/upstream.git".to_owned(),
            ),
        ],
    );
    assert!(
        offered.status.success(),
        "{}",
        String::from_utf8_lossy(&offered.stderr)
    );
    let listed = |bare: &str| {
        git(
            &root.join(bare),
            &[
                "branch",
                "--list",
                "offer/git-*",
                "--format=%(refname:short)",
            ],
        )
    };
    let branch = listed("fork.git");
    assert!(branch.starts_with("offer/git-"), "{branch}");
    assert_eq!(listed("upstream.git"), "");
    assert_eq!(
        std::fs::read_to_string(root.join("gh-log")).unwrap().trim(),
        "forked"
    );
    let asked = std::fs::read_to_string(root.join("gh-args")).unwrap();
    assert!(
        asked.contains(&format!("--head\ntester:{branch}\n")),
        "{asked}"
    );
    let head = git(&root.join("fork.git"), &["rev-parse", &branch]);
    assert!(asked.contains(&format!("Reviewed: {head}")), "{asked}");
    assert!(git(&copy, &["config", "--get", "mozaic.offered"]).ends_with("/pull/7"));
}

fn ext(root: &Path, args: &[&str]) -> Output {
    mozaic_command(root)
        .arg("ext")
        .args(args)
        .env("HOME", root.join("home"))
        .output()
        .unwrap()
}

#[test]
fn a_command_run_from_a_mozaic_terminal_keeps_to_the_tests_own_folders() {
    let dir = tempfile::tempdir().unwrap();
    let (own, other) = (dir.path().join("own"), dir.path().join("other"));
    let notes = |root: &Path| root.join("config/extensions/notes");
    for root in [&own, &other] {
        written(&notes(root).join("mozaic.toml"), "");
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_mozaic"));
    command
        .env("MOZAIC_DATA_DIR", &other)
        .env("MOZAIC_CONFIG_DIR", other.join("config"))
        .env("MOZAIC_CACHE_DIR", other.join("cache"))
        .env("MOZAIC_SOCKET", other.join("mozaicd.sock"))
        .env("MOZAIC_BIN", other.join("bin"))
        .env("MOZAIC_TERMINAL", "terminal:other");
    keep_apart(&mut command, &own);
    let passed_on: Vec<_> = command
        .get_envs()
        .filter(|(_, value)| value.is_some_and(|value| value.to_string_lossy().contains("other")))
        .collect();
    assert!(passed_on.is_empty(), "{passed_on:?}");
    let removed = command
        .args(["ext", "remove", "notes"])
        .env("HOME", dir.path())
        .output()
        .unwrap();
    assert!(
        removed.status.success(),
        "{}",
        String::from_utf8_lossy(&removed.stderr)
    );
    assert!(!notes(&own).exists());
    assert!(notes(&other).join("mozaic.toml").is_file());
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 1);
}

#[test]
fn a_download_is_listed_and_removed_by_name_and_never_changed_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("builtins")).unwrap();
    std::fs::create_dir_all(root.join("installed/.records")).unwrap();
    let folder = root.join("installed/kim-queue");
    written(&folder.join("mozaic.toml"), "");
    written(
        &folder.join("wit/queue.wit"),
        "/// Keeps a queue.\npackage kim:queue@0.3.0;\n",
    );
    let run = |args: &[&str]| {
        mozaic_command(root)
            .args(args)
            .env("HOME", root.join("home"))
            .env("MOZAIC_BUILTINS", root.join("builtins"))
            .env("MOZAIC_SDK", repo())
            .env("MOZAIC_WIT", repo().join("wit"))
            .output()
            .unwrap()
    };
    let list = || String::from_utf8(run(&["ext", "list"]).stdout).unwrap();
    let listed = "kim:queue (downloaded, 0.3.0): Keeps a queue.\n";
    assert!(list().starts_with(listed), "{}", list());
    let given = folder.display().to_string();
    for args in [
        &["ext", "diff", "queue"][..],
        &["ext", "bump", &given],
        &["ext", "link", &given],
        &["build", &given],
        &["test", &given],
    ] {
        let refused = run(args);
        assert_eq!(refused.status.code(), Some(2), "{args:?}");
        let said = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(
            said,
            format!(
                "mozaic {}: kim:queue is a download; mozaic ext fork kim:queue makes your own copy to change\n",
                args[0]
            )
        );
    }
    let removed = run(&["ext", "remove", "queue"]);
    assert_eq!(
        String::from_utf8_lossy(&removed.stdout),
        "removed kim:queue: it's in the Trash as kim-queue, and Mozaic stops running it when it next starts\n"
    );
    assert!(root.join("home/.Trash/kim-queue/mozaic.toml").is_file());
    assert!(!root.join("config").exists());
    assert_eq!(list(), "");
}

fn shipped_copy(root: &Path, name: &str) -> PathBuf {
    let copy = root.join("config/extensions").join(name);
    written(&copy.join("src/lib.rs"), "fn shipped() {}\n");
    written(&copy.join(".git/info/exclude"), "/AGENTS.md\n");
    git(&copy, &["init", "--quiet"]);
    committed(
        &copy,
        &format!("Shipped {name}\n\nFrom /mozaic/extensions/{name} at 1234"),
    );
    copy
}

#[test]
fn your_copys_changes_from_the_shipped_one_show_and_a_reset_moves_it_to_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let copy = shipped_copy(root, "git");
    written(
        &copy.join("src/lib.rs"),
        "fn shipped() {}\nfn stashes() {}\n",
    );
    committed(&copy, "Show the stash count");
    written(&copy.join("src/menu.rs"), "fn menu() {}\n");
    written(&copy.join("AGENTS.md"), "# Your copy\n");
    let diffed = ext(root, &["diff", "git"]);
    assert!(
        diffed.status.success(),
        "{}",
        String::from_utf8_lossy(&diffed.stderr)
    );
    let patch = String::from_utf8_lossy(&diffed.stdout);
    assert!(
        patch.contains("diff --git a/src/lib.rs b/src/lib.rs\n"),
        "{patch}"
    );
    assert!(patch.contains("+fn stashes() {}"), "{patch}");
    assert!(
        patch.contains("diff --git a/src/menu.rs b/src/menu.rs\n"),
        "{patch}"
    );
    assert!(!patch.contains("AGENTS.md"), "{patch}");
    assert_eq!(git(&copy, &["status", "--porcelain"]), "?? src/menu.rs");

    shipped_copy(root, "ask-and-run");
    assert_eq!(
        String::from_utf8_lossy(&ext(root, &["diff", "ask-and-run"]).stdout),
        ""
    );
    let linked = root.join("config/extensions/notes");
    written(&linked.join("mozaic.toml"), "id = \"me.notes\"\n");
    let refused = ext(root, &["diff", "notes"]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("isn't a copy Mozaic made"));
    let kept = ext(root, &["reset", "notes"]);
    assert!(!kept.status.success());
    assert!(linked.join("mozaic.toml").is_file());

    let reset = ext(root, &["reset", "git"]);
    assert!(
        reset.status.success(),
        "{}",
        String::from_utf8_lossy(&reset.stderr)
    );
    assert!(
        String::from_utf8_lossy(&reset.stdout)
            .starts_with("reset git: your copy is in the Trash as git,")
    );
    assert!(!copy.exists());
    let trashed = root.join("home/.Trash/git");
    assert!(trashed.join("src/menu.rs").is_file());
    assert_eq!(
        git(&trashed, &["log", "-1", "--format=%s"]),
        "Show the stash count"
    );
    shipped_copy(root, "git");
    let again = ext(root, &["reset", "git"]);
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    let names: Vec<String> = std::fs::read_dir(root.join("home/.Trash"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(
        names.iter().any(|name| name.starts_with("git ")),
        "{names:?}"
    );
}

#[test]
fn a_newer_shipped_version_shows_until_your_copy_merges_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sdk = root.join("sdk/extensions/git");
    written(&sdk.join("mozaic.toml"), "id = \"dev.mozaic.git\"\n");
    written(&sdk.join("src/lib.rs"), "fn shipped() {}\n");
    let copy = root.join("config/extensions/git");
    copy_dir(&sdk, &copy);
    written(
        &copy.join(".gitignore"),
        "/.building\n/folds.wasm\n/reactor.wasm\n",
    );
    written(&copy.join(".git/info/exclude"), "/AGENTS.md\n");
    git(&copy, &["init", "--quiet"]);
    committed(&copy, "Shipped git\n\nFrom /mozaic/extensions/git at 1234");
    let shipped = |root: &Path| {
        mozaic_command(root)
            .args(["ext", "shipped", "git"])
            .env("HOME", root.join("home"))
            .env("MOZAIC_SDK", root.join("sdk"))
            .output()
            .unwrap()
    };
    let same = shipped(root);
    assert!(
        same.status.success(),
        "{}",
        String::from_utf8_lossy(&same.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&same.stdout), "");
    assert_eq!(
        git(&copy, &["log", "--format=%s", "shipped"]),
        "Shipped git"
    );

    written(&sdk.join("src/lib.rs"), "fn shipped() {}\nfn newer() {}\n");
    written(&sdk.join("src/more.rs"), "fn more() {}\n");
    let newer = shipped(root);
    assert!(
        newer.status.success(),
        "{}",
        String::from_utf8_lossy(&newer.stderr)
    );
    let patch = String::from_utf8_lossy(&newer.stdout);
    assert!(patch.contains("+fn newer() {}"), "{patch}");
    assert!(
        patch.contains("diff --git a/src/more.rs b/src/more.rs"),
        "{patch}"
    );
    assert!(!patch.contains(".gitignore"), "{patch}");
    assert_eq!(
        git(&copy, &["log", "--format=%s", "shipped"]),
        "Shipped git\nShipped git"
    );
    assert_eq!(String::from_utf8_lossy(&shipped(root).stdout), patch);
    assert_eq!(
        git(&copy, &["rev-list", "--count", "shipped"]),
        "2",
        "an unchanged shipped version adds no commit"
    );

    written(&copy.join("src/mine.rs"), "fn mine() {}\n");
    committed(&copy, "Add mine");
    git(
        &copy,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@l",
            "merge",
            "--quiet",
            "--no-edit",
            "shipped",
        ],
    );
    assert!(copy.join("src/more.rs").is_file());
    assert_eq!(String::from_utf8_lossy(&shipped(root).stdout), "");
    let mine = String::from_utf8_lossy(&ext(root, &["diff", "git"]).stdout).into_owned();
    assert!(
        mine.contains("diff --git a/src/mine.rs b/src/mine.rs"),
        "{mine}"
    );
    assert!(!mine.contains("newer"), "{mine}");
}

#[test]
fn a_copy_retires_only_once_the_shipped_one_has_everything_it_had() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sdk = root.join("sdk/extensions/git");
    written(&sdk.join("mozaic.toml"), "id = \"dev.mozaic.git\"\n");
    written(&sdk.join("src/lib.rs"), "fn shipped() {}\n");
    let copy = root.join("config/extensions/git");
    copy_dir(&sdk, &copy);
    written(
        &copy.join(".gitignore"),
        "/.building\n/folds.wasm\n/reactor.wasm\n",
    );
    git(&copy, &["init", "--quiet"]);
    committed(&copy, "Shipped git\n\nFrom /mozaic/extensions/git at 1234");
    written(
        &copy.join("src/lib.rs"),
        "fn shipped() {}\nfn stashes() {}\n",
    );
    committed(&copy, "Show the stash count");
    let retire = |root: &Path| {
        mozaic_command(root)
            .args(["ext", "retire", "git"])
            .env("HOME", root.join("home"))
            .env("MOZAIC_SDK", root.join("sdk"))
            .output()
            .unwrap()
    };
    let kept = retire(root);
    assert!(!kept.status.success());
    assert!(String::from_utf8_lossy(&kept.stderr).contains("still differs from the shipped one"));
    assert!(copy.is_dir());

    written(
        &sdk.join("src/lib.rs"),
        "fn shipped() {}\nfn stashes() {}\n",
    );
    let retired = retire(root);
    assert!(
        retired.status.success(),
        "{}",
        String::from_utf8_lossy(&retired.stderr)
    );
    assert!(String::from_utf8_lossy(&retired.stdout).starts_with("retired git:"));
    assert!(!copy.exists());
    assert!(root.join("home/.Trash/git/src/lib.rs").is_file());
}

const NOTES_0_1_0: &str = "package me:notes@0.1.0;\n\ninterface facts {\n  /// A note you took.\n  record note-taken {\n    text: string,\n  }\n}\n";

fn notes(root: &Path, name: &str) -> PathBuf {
    let folder = root.join(name);
    written(&folder.join("wit/notes.wit"), NOTES_0_1_0);
    written(
        &folder.join("src/folds.rs"),
        "use crate::mozaic_notes::{Upcasters};\n\nimpl Upcasters for Notes {}\n",
    );
    git(&folder, &["init", "--quiet"]);
    committed(&folder, "Start notes");
    folder
}

fn bumped(root: &Path, folder: &Path) -> String {
    bumped_to(root, folder, &[])
}

fn bumped_to(root: &Path, folder: &Path, to: &[&str]) -> String {
    let output = mozaic_command(root)
        .args(["ext", "bump"])
        .arg(folder)
        .args(to)
        .env("HOME", root.join("home"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn bump_changes_nothing_when_a_fact_was_removed_and_says_to_commit_instead() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = notes(root, "removed");
    let without = "package me:notes@0.1.0;\n\ninterface facts {\n}\n";
    written(&folder.join("wit/notes.wit"), without);
    let output = mozaic_command(root)
        .args(["ext", "bump"])
        .arg(&folder)
        .env("HOME", root.join("home"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(said.contains("nothing was bumped"), "{said}");
    assert!(said.contains("commit the change instead"), "{said}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Bumped"));
    assert_eq!(
        std::fs::read_to_string(folder.join("wit/notes.wit")).unwrap(),
        without
    );
    assert!(!folder.join("wit/history").exists());
}

#[test]
fn bump_keeps_the_old_shape_in_history_and_stubs_its_upcasters_before_or_after_the_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let changed = NOTES_0_1_0.replace(
        "    text: string,\n",
        "    text: string,\n    pinned: bool,\n",
    );
    let stub = "    fn note_taken_0_1_0(old: v0_1_0::NoteTaken) -> NoteTaken {\n        NoteTaken {\n            text: old.text,\n        }\n    }\n";
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();

    let after = notes(root, "after");
    written(&after.join("wit/notes.wit"), &changed);
    let said = bumped(root, &after);
    assert!(
        said.contains("Bumped me:notes to 0.2.0; wit/history/notes@0.1.0.wit keeps 0.1.0."),
        "{said}"
    );
    assert!(
        said.contains("Added note_taken_0_1_0 to src/folds.rs"),
        "{said}"
    );
    assert_eq!(
        read(&after.join("wit/history/notes@0.1.0.wit")),
        NOTES_0_1_0
    );
    assert_eq!(
        read(&after.join("wit/notes.wit")),
        changed.replace("@0.1.0;", "@0.2.0;")
    );
    assert!(
        read(&after.join("src/folds.rs"))
            .contains(&format!("impl Upcasters for Notes {{\n{stub}}}"))
    );
    assert!(bumped(root, &after).contains("is already at 0.2.0"));
    assert!(read(&after.join("wit/notes.wit")).contains("@0.2.0;"));

    let starred = changed.replace(
        "    pinned: bool,\n",
        "    pinned: bool,\n    starred: bool,\n",
    );
    written(
        &after.join("wit/notes.wit"),
        &changed.replace("@0.1.0;", "@0.2.0;"),
    );
    committed(&after, "Pin notes");
    written(
        &after.join("wit/notes.wit"),
        &starred.replace("@0.1.0;", "@0.2.0;"),
    );
    let said = bumped(root, &after);
    assert!(
        said.contains("Bumped me:notes to 0.3.0; wit/history/notes@0.2.0.wit keeps 0.2.0."),
        "{said}"
    );
    assert!(said.contains("Added note_taken_0_2_0"), "{said}");
    assert!(read(&after.join("src/folds.rs")).contains("fn note_taken_0_1_0("));

    let before = notes(root, "before");
    let said = bumped(root, &before);
    assert!(said.contains("Change its records now"), "{said}");
    assert_eq!(
        read(&before.join("wit/history/notes@0.1.0.wit")),
        NOTES_0_1_0
    );
    assert!(bumped(root, &before).contains("is already at 0.2.0"));
    written(
        &before.join("wit/notes.wit"),
        &changed.replace("@0.1.0;", "@0.2.0;"),
    );
    let said = bumped(root, &before);
    assert!(said.contains("Added note_taken_0_1_0"), "{said}");
    assert!(read(&before.join("wit/notes.wit")).contains("@0.2.0;"));
    assert!(read(&before.join("src/folds.rs")).contains(stub));
}

#[test]
fn bump_makes_a_patch_when_you_only_add_and_raises_it_when_that_stops_being_so() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    let with = |version: &str, field: &str| {
        NOTES_0_1_0
            .replace("@0.1.0;", &format!("@{version};"))
            .replace(
                "    text: string,\n",
                &format!("    text: string,\n    {field},\n"),
            )
    };
    let stub = "    fn note_taken_0_1_0(old: v0_1_0::NoteTaken) -> NoteTaken {\n        NoteTaken {\n            text: old.text,\n            pinned: None,\n        }\n    }\n";
    for (name, patch, raise, raised) in [
        ("chosen", vec![], vec![], "0.2.0"),
        (
            "named",
            vec!["--to", "0.1.4"],
            vec!["--to", "0.5.0"],
            "0.5.0",
        ),
    ] {
        let folder = notes(root, name);
        let wit = folder.join("wit/notes.wit");
        let version = patch.get(1).copied().unwrap_or("0.1.1");
        written(&wit, &with("0.1.0", "pinned: option<bool>"));
        let said = bumped_to(root, &folder, &patch);
        assert!(
            said.starts_with(&format!(
                "Bumped me:notes to {version}; wit/history/notes@0.1.0.wit keeps 0.1.0.\nIt's a patch: nothing that was there changed, so extensions that use it keep loading.\nAdded note_taken_0_1_0 to src/folds.rs"
            )),
            "{said}"
        );
        assert_eq!(read(&wit), with(version, "pinned: option<bool>"));
        assert_eq!(
            read(&folder.join("wit/history/notes@0.1.0.wit")),
            NOTES_0_1_0
        );
        assert!(read(&folder.join("src/folds.rs")).contains(stub));
        assert!(bumped(root, &folder).contains(&format!("is already at {version}")));

        written(&wit, &with(version, "pinned: bool"));
        let said = bumped_to(root, &folder, &raise);
        assert!(
            said.starts_with(&format!(
                "Raised me:notes from {version} to {raised}: me:notes/note-taken changed since your last commit."
            )),
            "{said}"
        );
        assert_eq!(read(&wit), with(raised, "pinned: bool"));
        let kept: Vec<_> = std::fs::read_dir(folder.join("wit/history"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(kept, ["notes@0.1.0.wit"]);
        assert!(bumped(root, &folder).contains(&format!("is already at {raised}")));
    }
}

#[test]
fn a_patch_written_by_hand_is_raised_with_its_history_and_stubs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = notes(root, "by-hand");
    let wit = folder.join("wit/notes.wit");
    let broken = NOTES_0_1_0.replace(
        "    text: string,\n",
        "    text: string,\n    pinned: bool,\n",
    );
    written(&wit, &broken.replace("@0.1.0;", "@0.1.1;"));
    let said = bumped(root, &folder);
    assert!(
        said.starts_with("Raised me:notes from 0.1.1 to 0.2.0"),
        "{said}"
    );
    assert!(said.contains("Added note_taken_0_1_0"), "{said}");
    assert_eq!(
        std::fs::read_to_string(folder.join("wit/history/notes@0.1.0.wit")).unwrap(),
        NOTES_0_1_0
    );

    let folder = notes(root, "by-hand-too-low");
    written(
        &folder.join("wit/notes.wit"),
        &broken.replace("@0.1.0;", "@0.1.1;"),
    );
    let said = bumped_to(root, &folder, &["--to", "0.1.5"]);
    assert!(
        said.starts_with(
            "Raised me:notes from 0.1.1 to 0.1.5: me:notes/note-taken changed since your last commit.\nme:notes/note-taken changed, so this needs 0.2.0, not 0.1.5"
        ),
        "{said}"
    );

    let gone = "package me:notes@0.1.1;\n\ninterface facts {\n}\n";
    let folder = notes(root, "gone");
    written(&folder.join("wit/notes.wit"), gone);
    let output = mozaic_command(root)
        .args(["ext", "bump"])
        .arg(&folder)
        .env("HOME", root.join("home"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        std::fs::read_to_string(folder.join("wit/notes.wit")).unwrap(),
        gone
    );
    assert!(!folder.join("wit/history").exists());
}

fn new_extension(config: &Path, args: &[&str]) -> Output {
    customized(config)
        .args(["ext", "new"])
        .args(args)
        .env("MOZAIC_BUILTINS", built("extensions"))
        .env("MOZAIC_SDK", repo())
        .env("CARGO_TARGET_DIR", shared_target())
        .output()
        .unwrap()
}

#[test]
#[ignore = "builds the sidebar-app template and reads the built extensions, which the real tier does"]
fn a_new_extension_is_the_template_renamed_with_a_guide_that_points_to_mozaic_guide() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let made = new_extension(&config, &["pr-watch"]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let folder = config.join("extensions/pr-watch");
    let text = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
    assert!(text("wit/pr-watch.wit").contains("package me:pr-watch@0.1.0;"));
    assert!(text("src/lib.rs").contains("mod me_pr_watch"));
    assert!(!text("mozaic.toml").contains("id = \"me."));
    assert!(text("mozaic.toml").contains("title = \"Pr watch\""));
    assert!(text("Cargo.toml").contains("name = \"pr-watch-extension\""));
    let guide = text("AGENTS.md");
    assert!(guide.starts_with("# Your new extension: Pr watch"));
    assert!(guide.contains("## Before you build"));
    assert!(guide.contains("Run `mozaic guide` first."));
    assert!(!guide.contains("## Already installed"));
    assert!(guide.contains("docs/extensions/README.md"));
    assert!(folder.join("folds.wasm").is_file());
    assert!(folder.join("reactor.wasm").is_file());
    assert_eq!(
        git(&folder, &["log", "--format=%an: %s"]),
        "Mozaic: Started from the sidebar-app template"
    );
    assert_eq!(git(&folder, &["status", "--porcelain"]), "");

    let listed = customized(&config)
        .args(["ext", "list"])
        .env("MOZAIC_BUILTINS", built("extensions"))
        .output()
        .unwrap();
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.contains("pr-watch (yours): "), "{listed}");
    assert!(
        listed.contains("git: Follows each terminal's git repo"),
        "{listed}"
    );
    assert!(listed.contains("/git/wit/git.wit\n"), "{listed}");

    let tested = customized(&config)
        .arg("test")
        .arg(&folder)
        .env("MOZAIC_SDK", repo())
        .env("CARGO_TARGET_DIR", shared_target())
        .output()
        .unwrap();
    assert!(
        tested.status.success(),
        "{}",
        String::from_utf8_lossy(&tested.stderr)
    );
    assert!(String::from_utf8_lossy(&tested.stdout).contains("1 passed"));

    let again = new_extension(&config, &["pr-watch"]);
    assert!(String::from_utf8_lossy(&again.stderr).contains("pick another name"));
    let badly = new_extension(&config, &["PR Watch"]);
    assert!(String::from_utf8_lossy(&badly.stderr).contains("can't name an extension"));
    let unknown = new_extension(&config, &["other", "--template", "nothing"]);
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("has no template named nothing"));
}

fn scaffolded(template: &str, name: &str, adds: &str, human: &str) {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let made = new_extension(&config, &[name, "--template", template]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let folder = config.join("extensions").join(name);
    let text = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
    let snake = name.replace('-', "_");
    assert!(text(&format!("wit/{name}.wit")).contains(&format!("package me:{name}@0.1.0;")));
    assert!(text("src/lib.rs").contains(&format!("mod me_{snake}")));
    assert!(text("mozaic.toml").contains(adds));
    assert!(text("AGENTS.md").starts_with(&format!("# Your new extension: {human}")));
    assert!(folder.join("folds.wasm").is_file());
    assert!(folder.join("reactor.wasm").is_file());
    let tested = customized(&config)
        .arg("test")
        .arg(&folder)
        .env("MOZAIC_SDK", repo())
        .env("CARGO_TARGET_DIR", shared_target())
        .output()
        .unwrap();
    assert!(
        tested.status.success(),
        "{}",
        String::from_utf8_lossy(&tested.stderr)
    );
    assert!(String::from_utf8_lossy(&tested.stdout).contains("2 passed"));
}

#[test]
#[ignore = "builds the data-panel, watcher, and palette-command templates, which the real tier does"]
fn the_data_panel_watcher_and_palette_command_templates_build_and_pass_their_tests() {
    scaffolded("data-panel", "tally", "title = \"Tally\"", "Tally");
    scaffolded(
        "watcher",
        "tail-notes",
        "title = \"Tail notes\"",
        "Tail notes",
    );
    scaffolded("palette-command", "keep", "group = \"Keep\"", "Keep");
}

#[test]
#[ignore = "builds the block-action, claude-tool, and preset templates, which the real tier does"]
fn the_block_action_claude_tool_and_preset_templates_make_extensions_that_build_and_pass_their_tests()
 {
    scaffolded("block-action", "pins", "[[stream-menu]]", "Pins");
    scaffolded("claude-tool", "scribe", "function = \"scribe\"", "Scribe");
    scaffolded("preset", "shell-diary", "[[preset]]", "Shell diary");
}

#[test]
fn the_theme_template_makes_a_data_only_extension_with_nothing_to_compile() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let made = new_extension(&config, &["ocean", "--template", "theme"]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let folder = config.join("extensions/ocean");
    let text = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
    assert!(text("wit/ocean.wit").contains("package me:ocean@0.1.0;"));
    assert!(text("mozaic.toml").contains("id = \"ocean\"\nname = \"Ocean\""));
    assert!(text("AGENTS.md").starts_with("# Your new extension: Ocean"));
    assert!(!folder.join("Cargo.toml").exists());
    assert!(!folder.join("folds.wasm").exists());
    let workspace =
        std::fs::read_to_string(config.join("extensions/Cargo.toml")).unwrap_or_default();
    assert!(!workspace.contains("\"ocean\""), "{workspace}");
    let tested = customized(&config)
        .arg("test")
        .arg(&folder)
        .env("MOZAIC_SDK", repo())
        .env("CARGO_TARGET_DIR", shared_target())
        .output()
        .unwrap();
    assert!(
        tested.status.success(),
        "{}",
        String::from_utf8_lossy(&tested.stderr)
    );
    assert!(String::from_utf8_lossy(&tested.stdout).contains("is data only"));
}

fn apart(mut command: Command, root: &Path) -> Output {
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy().into_owned();
        if name.starts_with("GIT_") || name.starts_with("MOZAIC_") {
            command.env_remove(name);
        }
    }
    command
        .env("HOME", root.join("home"))
        .env("MOZAIC_CONFIG_DIR", root.join("config"))
        .env("MOZAIC_DATA_DIR", root.join("data"))
        .env("MOZAIC_BUILTINS", root.join("builtins"))
        .env("MOZAIC_SDK", repo())
        .env("MOZAIC_WIT", repo().join("wit"))
        .output()
        .unwrap()
}

fn mozaic_apart(root: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mozaic"));
    command.args(args);
    apart(command, root)
}

struct PackedTheme {
    folder: PathBuf,
    release: PathBuf,
    commit: String,
    said: String,
}

fn packed_theme(root: &Path) -> PackedTheme {
    std::fs::create_dir_all(root.join("builtins")).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    worked(&mozaic_apart(
        root,
        &["ext", "new", "ocean", "--template", "theme"],
    ));
    let folder = root.join("config/extensions/ocean");
    let shown = folder.display().to_string();
    let pack = || mozaic_apart(root, &["ext", "pack", &shown]);
    let early = pack();
    assert_eq!(early.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&early.stderr).contains("has no origin on GitHub"),
        "{}",
        String::from_utf8_lossy(&early.stderr)
    );
    let in_folder = |args: &[&str]| {
        let mut git = Command::new("git");
        git.current_dir(&folder).args(args);
        worked(&apart(git, root)).trim().to_owned()
    };
    in_folder(&["remote", "add", "origin", "git@github.com:kim/ocean.git"]);
    PackedTheme {
        commit: in_folder(&["rev-parse", "HEAD"]),
        said: worked(&pack()),
        release: root.join("data/cache/packed/me-ocean-0.1.0"),
        folder,
    }
}

fn packed_next(root: &Path, folder: &Path) -> PathBuf {
    let edited = |path: &str, from: &str, to: &str| {
        let file = folder.join(path);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(from), "{text}");
        std::fs::write(&file, text.replace(from, to)).unwrap();
    };
    edited("wit/ocean.wit", "@0.1.0", "@0.2.0");
    edited("mozaic.toml", "name = \"Ocean\"", "name = \"Deep Ocean\"");
    let mut commit = Command::new("git");
    commit.current_dir(folder).args([
        "-c",
        "user.name=T",
        "-c",
        "user.email=t@localhost",
        "commit",
        "--quiet",
        "--all",
        "--message",
        "Deeper",
    ]);
    worked(&apart(commit, root));
    let shown = folder.display().to_string();
    worked(&mozaic_apart(root, &["ext", "pack", &shown]));
    root.join("data/cache/packed/me-ocean-0.2.0")
}

fn worked(done: &Output) -> String {
    assert!(done.status.success(), "{done:?}");
    String::from_utf8_lossy(&done.stdout).into_owned()
}

fn without_tools(mut command: Command, root: &Path) -> Command {
    let empty = root.join("no-tools");
    std::fs::create_dir_all(&empty).unwrap();
    command.env("PATH", empty);
    command
}

#[test]
fn a_committed_theme_packs_into_two_files_and_installs_from_them_without_git_or_rust() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let PackedTheme {
        folder,
        release,
        commit,
        said,
    } = packed_theme(&root);
    assert!(
        said.starts_with(&format!("packed me:ocean 0.1.0 at {}\n", &commit[..12])),
        "{said}"
    );
    assert!(
        said.contains(&format!("gh release create v0.1.0 --target {commit} ")),
        "{said}"
    );
    assert!(release.join("mozaic-extension.tar.gz").is_file());
    let described: serde_json::Value =
        serde_json::from_slice(&std::fs::read(release.join("mozaic-extension.json")).unwrap())
            .unwrap();
    assert_eq!(described["repo"], "https://github.com/kim/ocean");
    assert_eq!(described["commit"], commit);
    let paths: Vec<&str> = described["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|file| file["path"].as_str())
        .collect();
    assert_eq!(paths, ["ABOUT.md", "mozaic.toml", "wit/ocean.wit"]);

    let add = |from: &Path, more: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mozaic"));
        command
            .args(["ext", "add", "--prebuilt"])
            .arg(from)
            .args(more);
        apart(without_tools(command, &root), &root)
    };
    let source = add(&folder, &[]);
    assert_eq!(source.status.code(), Some(3), "{source:?}");
    assert_eq!(
        String::from_utf8_lossy(&source.stderr),
        format!(
            "mozaic ext: {} has no prebuilt release Mozaic can install; without --prebuilt, mozaic ext add builds it from source\n",
            folder.display()
        )
    );
    let yours = add(&release, &["--yes"]);
    assert_eq!(yours.status.code(), Some(2), "{yours:?}");
    std::fs::rename(&folder, root.join("ocean")).unwrap();
    let digest = described["archive"]["sha256"].as_str().unwrap();
    let asked = add(&release, &[]);
    assert_eq!(asked.status.code(), Some(1), "{asked:?}");
    let asked = String::from_utf8_lossy(&asked.stdout).into_owned();
    assert!(
        asked.ends_with(&format!(
            "Run mozaic ext add {} --prebuilt --expect {digest} --yes to add it.\n",
            release.display()
        )),
        "{asked}"
    );
    let installed = root.join("data/installed/me-ocean");
    assert!(!installed.exists());
    let added = worked(&add(&release, &["--expect", digest, "--yes", "--json"]));
    assert_eq!(
        added.lines().last(),
        Some(&*format!(
            "{{\"result\":\"added\",\"from\":null,\"to\":\"0.1.0\",\"id\":\"{digest}\",\"link\":null}}"
        ))
    );
    for path in paths {
        assert!(installed.join(path).is_file(), "{path}");
    }
    let list = worked(&mozaic_apart(&root, &["ext", "list"]));
    assert!(list.contains("me:ocean (downloaded, 0.1.0)"), "{list}");
    let cloned = root.join("ocean").display().to_string();
    let from_source = mozaic_apart(&root, &["ext", "add", &cloned, "--yes"]);
    assert_eq!(from_source.status.code(), Some(2), "{from_source:?}");
    assert_eq!(
        String::from_utf8_lossy(&from_source.stderr),
        "mozaic ext: me:ocean is installed already; mozaic ext update me:ocean takes in its changes\n"
    );
    assert!(!folder.exists());
    updated_and_taken_back(&root, &packed_next(&root, &root.join("ocean")));
    forked_and_removed(&root);
    worked(&mozaic_apart(&root, &["ext", "remove", "ocean"]));
    assert!(!installed.exists());
    let kept = |folder: &str| {
        std::fs::read_dir(root.join("data/installed").join(folder))
            .unwrap()
            .count()
    };
    assert_eq!((kept(".records"), kept(".previous")), (0, 0));
}

fn updated_and_taken_back(root: &Path, next: &Path) {
    let update = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mozaic"));
        command.args(["ext", "update"]).args(args);
        apart(without_tools(command, root), root)
    };
    let version = || {
        let list = worked(&mozaic_apart(root, &["ext", "list"]));
        let (_, after) = list.split_once("me:ocean (downloaded, ").unwrap();
        after.split_once(')').unwrap().0.to_owned()
    };
    let current = worked(&update(&["ocean"]));
    assert_eq!(current, "me:ocean is up to date at 0.1.0\n");
    let next = next.display().to_string();
    let asked = update(&["me:ocean", "--from", &next]);
    assert_eq!(asked.status.code(), Some(1), "{asked:?}");
    let asked = String::from_utf8_lossy(&asked.stdout).into_owned();
    assert!(
        asked.starts_with("me:ocean would go from 0.1.0 to 0.2.0\nWhat changed in its source: https://github.com/kim/ocean/compare/"),
        "{asked}"
    );
    let run = asked.lines().last().unwrap();
    let run = run
        .strip_prefix("Run mozaic ext update ")
        .and_then(|run| run.strip_suffix(" to update it."))
        .unwrap();
    assert_eq!(version(), "0.1.0");
    worked(&update(&run.split(' ').collect::<Vec<_>>()));
    assert_eq!(version(), "0.2.0");
    for expected in ["0.1.0", "0.2.0"] {
        assert_eq!(update(&["ocean", "--back"]).status.code(), Some(1));
        worked(&update(&["ocean", "--back", "--yes"]));
        assert_eq!(version(), expected);
    }
}

#[test]
fn a_newer_pack_where_a_theme_came_from_shows_without_git_or_rust_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let PackedTheme {
        folder, release, ..
    } = packed_theme(&root);
    std::fs::rename(&folder, root.join("ocean")).unwrap();
    let ext = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mozaic"));
        command.arg("ext").args(args);
        let done = apart(without_tools(command, &root), &root);
        assert_eq!(String::from_utf8_lossy(&done.stderr), "");
        worked(&done)
    };
    assert_eq!(
        ext(&["outdated"]),
        "you haven't added anyone's extensions\n"
    );
    assert_eq!(
        ext(&["outdated", "--json"]),
        "{\"format\":1,\"extensions\":[]}\n"
    );
    let left = root.join("data/cache/checking/left");
    std::fs::create_dir_all(&left).unwrap();
    let hours_ago = std::time::SystemTime::now() - Duration::from_secs(2 * 60 * 60);
    let opened = std::fs::File::open(&left).unwrap();
    opened.set_modified(hours_ago).unwrap();
    ext(&["outdated"]);
    assert!(!left.exists());
    let from = release.display().to_string();
    ext(&["add", "--prebuilt", &from, "--yes"]);
    assert_eq!(ext(&["outdated"]), "me:ocean 0.1.0: up to date\n");

    let next = packed_next(&root, &root.join("ocean"));
    for file in ["mozaic-extension.json", "mozaic-extension.tar.gz"] {
        std::fs::copy(next.join(file), release.join(file)).unwrap();
    }
    let digest = |folder: &Path| {
        let text = std::fs::read(folder.join("mozaic-extension.json")).unwrap();
        let described: serde_json::Value = serde_json::from_slice(&text).unwrap();
        described["archive"]["sha256"].as_str().unwrap().to_owned()
    };
    let installed = root.join("data/installed");
    let record = || std::fs::read_to_string(installed.join(".records/me-ocean.json")).unwrap();
    let before = record();
    let said = ext(&["outdated", "me:ocean", "--json"]);
    assert_eq!(said.lines().count(), 1, "{said}");
    let said: serde_json::Value = serde_json::from_str(&said).unwrap();
    let had: serde_json::Value = serde_json::from_str(&before).unwrap();
    assert_eq!(
        said["extensions"],
        serde_json::json!([{
            "name": "me:ocean",
            "folder": installed.join("me-ocean"),
            "from": release,
            "have": {"id": had["archive"]["sha256"], "label": "0.1.0"},
            "latest": {"id": digest(&release), "label": "0.2.0"},
            "state": "ready",
            "reached": null,
            "said": null,
        }])
    );
    assert_eq!(
        ext(&["outdated"]),
        "me:ocean 0.1.0 → 0.2.0: mozaic ext update me:ocean\n"
    );
    assert_eq!(
        ext(&["outdated", "--local"]),
        "me:ocean 0.1.0: not checked\n"
    );
    assert_eq!(record(), before);
    ext(&["update", "me:ocean", "--yes"]);
    assert_eq!(ext(&["outdated"]), "me:ocean 0.2.0: up to date\n");
}

fn published_at(home: &Path, repo: &Path) {
    written(
        &home.join(".gitconfig"),
        &format!(
            "[url \"{}\"]\n\tinsteadOf = https://github.com/kim/ocean\n",
            repo.display()
        ),
    );
}

fn forked_and_removed(root: &Path) {
    published_at(&root.join("home"), &root.join("ocean"));
    let ext = |args: &[&str]| mozaic_apart(root, &[&["ext"], args].concat());
    let fork = root.join("config/extensions/ocean");
    let asked = ext(&["fork", "me:ocean"]);
    assert_eq!(asked.status.code(), Some(1), "{asked:?}");
    let asked = String::from_utf8_lossy(&asked.stdout).into_owned();
    assert!(
        asked.ends_with("Run mozaic ext fork me:ocean --yes to do it.\n"),
        "{asked}"
    );
    assert!(!fork.exists());
    let made = worked(&ext(&["fork", "ocean", "--yes", "--json"]));
    let told: serde_json::Value = serde_json::from_str(made.lines().last().unwrap()).unwrap();
    assert_eq!(told, json!({"name": "ocean", "folder": fork}));
    assert!(!fork.join(".building").exists());
    let list = worked(&ext(&["list"]));
    for line in [
        "me:ocean (downloaded, 0.2.0; your fork runs in its place): ",
        "ocean (yours): ",
    ] {
        assert!(list.contains(line), "{list}");
    }
    let again = ext(&["fork", "me:ocean"]);
    assert_eq!(
        String::from_utf8_lossy(&again.stderr),
        format!(
            "mozaic ext: ocean is yours already, in {}\n",
            fork.display()
        )
    );
    let removed = worked(&ext(&["remove", "ocean", "--yours"]));
    assert_eq!(
        removed,
        "removed ocean: it's in the Trash as ocean, and the downloaded me:ocean 0.2.0 loads again within a few seconds\n"
    );
    let kept = ext(&["remove", "ocean", "--yours"]);
    assert_eq!(
        String::from_utf8_lossy(&kept.stderr),
        "mozaic ext: you have no folder of your own named ocean; me:ocean is a download, so it stays\n"
    );
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn a_prebuilt_theme_is_added_updated_taken_back_and_forked_while_mozaic_runs() {
    let packing = tempfile::tempdir().unwrap();
    let packing = packing.path().canonicalize().unwrap();
    let PackedTheme {
        release, folder, ..
    } = packed_theme(&packing);
    let release = release.display().to_string();
    let next = packed_next(&packing, &folder).display().to_string();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let builtins = builtins(&root);
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert_eq!(ocean(&mut client, 1).await, None);
    published_at(&root.join("home"), &folder);
    let fork = root.join("config/extensions/ocean/mozaic.toml");
    let steps: [(&[&str], &str); 5] = [
        (&["add", "--prebuilt", "--yes", &release], "Ocean"),
        (
            &["update", "me:ocean", "--yes", "--from", &next],
            "Deep Ocean",
        ),
        (&["update", "me:ocean", "--back", "--yes"], "Ocean"),
        (&["fork", "me:ocean", "--yes"], "My Ocean"),
        (&["remove", "ocean"], "Ocean"),
    ];
    let mut id = 2;
    for (args, name) in steps {
        let mut ext = mozaic_command(&root);
        ext.arg("ext")
            .args(args)
            .env("HOME", root.join("home"))
            .env("MOZAIC_BUILTINS", root.join("builtins"))
            .env("MOZAIC_SDK", repo())
            .env("MOZAIC_WIT", repo().join("wit"));
        if args[0] == "fork" {
            worked(&ext.output().unwrap());
            let text = std::fs::read_to_string(&fork).unwrap();
            std::fs::write(&fork, text.replace("\"Ocean\"", "\"My Ocean\"")).unwrap();
        } else {
            worked(&without_tools(ext, &root).output().unwrap());
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while ocean(&mut client, id).await.as_deref() != Some(name) {
            assert!(Instant::now() < deadline, "{name} never loaded");
            tokio::time::sleep(Duration::from_millis(200)).await;
            id += 1;
        }
        id += 1;
    }
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn the_add_page_adds_the_release_it_checked_into_its_own_mozaics_data_folder() {
    let packing = tempfile::tempdir().unwrap();
    let packing = packing.path().canonicalize().unwrap();
    let PackedTheme {
        release, folder, ..
    } = packed_theme(&packing);
    let next = packed_next(&packing, &folder);
    let offered = packing.join("offered");
    copy_dir(&release, &offered);
    let offer = |from: &Path, file: &str| {
        std::fs::copy(from.join(file), offered.join(file)).unwrap();
    };
    let [described, archive] = ["mozaic-extension.json", "mozaic-extension.tar.gz"];
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let installed = daemon.paths.data.join("installed/me-ocean");

    let unchecked = sharing(&mut client, 1, "add-extension", &offered).await;
    assert_eq!(unchecked, check_again());
    let checked = sharing(&mut client, 2, "preview-extension", &offered).await;
    assert_eq!(checked["_tag"], "ok", "{checked}");

    offer(&next, described);
    offer(&next, archive);
    let changed = sharing(&mut client, 3, "add-extension", &offered).await;
    assert_eq!(changed["_tag"], "err", "{changed}");
    let changed = changed["value"].as_str().unwrap();
    assert!(
        changed.contains("ocean changed after you looked at it"),
        "{changed}"
    );

    offer(&release, described);
    let refused = sharing(&mut client, 4, "preview-extension", &offered).await;
    assert_eq!(refused["_tag"], "ok", "{refused}");
    offer(&release, archive);
    let forgotten = sharing(&mut client, 5, "add-extension", &offered).await;
    assert_eq!(forgotten, check_again());
    assert!(!installed.exists());

    sharing(&mut client, 6, "preview-extension", &folder).await;
    sharing(&mut client, 7, "preview-extension", &offered).await;
    let added = sharing(&mut client, 8, "add-extension", &offered).await;
    assert_eq!(
        added,
        json!({ "_tag": "ok", "value": "added me:ocean 0.1.0; Mozaic loads it within a few seconds" })
    );
    assert!(installed.join("mozaic.toml").is_file());
    let from_source = sharing(&mut client, 9, "add-extension", &folder).await;
    assert_eq!(
        from_source,
        json!({ "_tag": "err", "value": "mozaic ext: me:ocean is installed already; mozaic ext update me:ocean takes in its changes" })
    );
    assert!(!daemon.paths.your_extensions().join("ocean").exists());
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn changing_a_download_by_its_package_makes_a_fork_of_yours() {
    let packing = tempfile::tempdir().unwrap();
    let packing = packing.path().canonicalize().unwrap();
    let PackedTheme {
        release, folder, ..
    } = packed_theme(&packing);
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    sharing(&mut client, 1, "preview-extension", &release).await;
    let added = sharing(&mut client, 2, "add-extension", &release).await;
    assert_eq!(added["_tag"], "ok", "{added}");
    let record = daemon.paths.data.join("installed/.records/me-ocean.json");
    let text = std::fs::read_to_string(&record).unwrap();
    let author = folder.display().to_string();
    std::fs::write(
        &record,
        text.replace("https://github.com/kim/ocean", &author),
    )
    .unwrap();

    let fork = daemon.paths.your_extensions().join("ocean");
    let mut change = async |id: u32, request: &str, name: &str| {
        let request = format!("mozaic:devtools/{request}");
        let name = json!({ "name": name });
        ask(&mut client, id, "mozaic:devtools", &request, name).await
    };
    let refused = change(3, "change-copy", "me:ocean").await;
    let refused = refused["value"].as_str().unwrap();
    assert!(refused.contains("can't name an extension"), "{refused}");
    assert!(!fork.exists());

    change(4, "customize", "me:ocean").await;
    let config = git(&fork, &["config", "--get", "mozaic.forked"]);
    assert_eq!(config.trim(), author);
    assert!(daemon.paths.data.join("installed/me-ocean").is_dir());

    let again = change(5, "customize", "me:ocean").await;
    let again = again["value"].as_str().unwrap();
    assert!(again.contains("ocean is yours already, in "), "{again}");
    watch(
        &mut client,
        6,
        "mozaic:devtools",
        "mozaic:devtools/yours",
        json!({}),
    )
    .await;
    answer_where(&mut client, 6, |yours| {
        yours.as_array().is_some_and(|yours| {
            yours
                .iter()
                .any(|each| each["name"] == "ocean" && each["folder"] == json!(fork))
        })
    })
    .await;
}

const BEFORE_THE_FIRST_LOOK: Duration = Duration::from_secs(30);

fn with_nothing_of_yours(root: &Path) -> PathBuf {
    let bin = root.join("bin");
    let home = root.join("home");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let mozaic = bin.join("mozaic");
    written(
        &mozaic,
        &format!(
            "#!/bin/sh\nexec /usr/bin/env -i HOME='{}' PATH='{}' MOZAIC_SOCKET=\"$MOZAIC_SOCKET\" MOZAIC_CONFIG_DIR=\"$MOZAIC_CONFIG_DIR\" MOZAIC_CACHE_DIR=\"$MOZAIC_CACHE_DIR\" MOZAIC_SDK=\"$MOZAIC_SDK\" MOZAIC_BUILTINS='{}' MOZAIC_WIT='{}' '{}' \"$@\"\n",
            home.display(),
            bin.display(),
            root.join("builtins").display(),
            repo().join("wit").display(),
            env!("CARGO_BIN_EXE_mozaic"),
        ),
    );
    std::fs::set_permissions(&mozaic, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    bin
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn checking_for_updates_notes_what_is_out_for_a_download_in_its_own_mozaics_data_folder() {
    let packing = tempfile::tempdir().unwrap();
    let packing = packing.path().canonicalize().unwrap();
    let PackedTheme {
        release, folder, ..
    } = packed_theme(&packing);
    let next = packed_next(&packing, &folder);
    let offered = packing.join("offered");
    copy_dir(&release, &offered);
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let bin = with_nothing_of_yours(dir.path());
    let daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
        paths.bin = bin;
    });
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    sharing(&mut client, 1, "preview-extension", &offered).await;
    let added = sharing(&mut client, 2, "add-extension", &offered).await;
    assert_eq!(added["_tag"], "ok", "{added}");
    watch(
        &mut client,
        3,
        "mozaic:catalog",
        "mozaic:catalog/update-notes",
        json!({}),
    )
    .await;
    let current = answer_where(&mut client, 3, |notes| {
        notes["updates"][0]["state"] == "current"
    })
    .await;
    let installed = daemon.paths.data.join("installed/me-ocean");
    assert_eq!(current["updates"][0]["name"], "me:ocean");
    assert_eq!(current["updates"][0]["folder"], json!(installed));
    assert_eq!(current["updates"][0]["have"], "0.1.0");

    let offer = |release: &Path| {
        for file in ["mozaic-extension.json", "mozaic-extension.tar.gz"] {
            std::fs::copy(release.join(file), offered.join(file)).unwrap();
        }
    };
    offer(&next);
    let mut check = async |id: u32| {
        let request = "mozaic:devtools/check-updates";
        ask(&mut client, id, "mozaic:devtools", request, json!({})).await
    };
    let out = json!({ "_tag": "ok", "value": "1 update is out" });
    assert_eq!(check(4).await, out);
    let unreadable = daemon.paths.your_extensions().join("closed/wit");
    std::fs::create_dir_all(&unreadable).unwrap();
    let open_to = |mode| {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        std::fs::set_permissions(&unreadable, mode).unwrap();
    };
    open_to(0o000);
    let failed = check(5).await;
    open_to(0o755);
    assert_eq!(failed["_tag"], "err", "{failed}");

    let ready = answer_where(&mut client, 3, |notes| {
        notes["updates"][0]["problem"].is_string()
    })
    .await;
    assert_eq!(ready["updates"][0]["state"], "ready", "{ready}");
    assert_eq!(ready["updates"][0]["latest"], "0.2.0");
    assert_ne!(ready["checked"], "");

    offer(&release);
    let look = json!({ "name": "me:ocean" });
    let request = "mozaic:devtools/preview-extension-update";
    let withdrawn = ask(&mut client, 6, "mozaic:devtools", request, look).await;
    assert_eq!(withdrawn, json!({ "_tag": "ok", "value": null }));
    let nothing = answer_where(&mut client, 3, |notes| {
        notes["updates"][0]["state"] == "current"
    })
    .await;
    assert_eq!(nothing["updates"][0]["have"], "0.1.0");
    offer(&next);

    let id = ready["updates"][0]["id"].as_str().unwrap();
    updated_from_its_page(&mut client, id, &installed).await;
    client.patience = BEFORE_THE_FIRST_LOOK;
    let taken = answer_where(&mut client, 3, |notes| {
        notes["updates"][0]["state"] == "current" && notes["updates"][0]["have"] == "0.2.0"
    })
    .await;
    assert_eq!(taken["updates"][0]["name"], "me:ocean");
    let forked = json!({ "name": "me:ocean" });
    let forked = ask(
        &mut client,
        20,
        "mozaic:devtools",
        "mozaic:devtools/customize",
        forked,
    )
    .await;
    assert_eq!(
        forked,
        json!({ "_tag": "err", "value": "Changing extensions needs Rust; Extensions shows how to set it up" })
    );
}

async fn updated_from_its_page(client: &mut Client, id: &str, folder: &Path) {
    watch(
        client,
        10,
        "mozaic:catalog",
        "mozaic:catalog/last-update-review",
        json!({}),
    )
    .await;
    let here = json!({"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"});
    watch(
        client,
        30,
        "mozaic:catalog",
        "mozaic:catalog/section",
        json!({ "here": here }),
    )
    .await;
    let name = "me:ocean";
    let steps = [
        (
            "preview-extension-update",
            json!({ "name": name }),
            "asksToUpdate",
        ),
        (
            "update-extension",
            json!({ "name": name, "id": "00ff".repeat(16) }),
            "failed",
        ),
        (
            "preview-extension-update",
            json!({ "name": name }),
            "asksToUpdate",
        ),
        (
            "update-extension",
            json!({ "name": name, "id": id }),
            "updated",
        ),
    ];
    for (at, (request, args, stage)) in (11..).zip(steps) {
        let request = format!("mozaic:devtools/{request}");
        let answered = ask(client, at, "mozaic:devtools", &request, args).await;
        assert_eq!(answered, json!({ "_tag": "ok", "value": null }));
        let review = answer_where(client, 10, |review| review["stage"] == stage).await;
        assert_eq!(review["name"], name);
        assert_eq!(review["needsTools"], false);
        assert_eq!(review["have"], "0.1.0");
        let have = installed::record(folder).unwrap().version;
        let had = if stage == "updated" { "0.2.0" } else { "0.1.0" };
        assert_eq!(have, had, "{stage}");
        if stage == "failed" {
            let said = review["said"].as_str().unwrap();
            assert!(
                said.starts_with("0.1.0 is still the one you have. ")
                    && said.contains("ocean changed after you looked at it"),
                "{said}"
            );
        } else {
            assert_eq!(review["latest"], "0.2.0");
            assert_eq!(review["id"], id);
            let title = match stage {
                "updated" => "Updated to 0.2.0",
                _ => "Ready to update to 0.2.0",
            };
            answer_where(client, 30, |page| titled(page, title).is_some()).await;
        }
    }
}

#[tokio::test]
#[ignore = "loads the built attention, devtools, and catalog extensions, which the real tier builds"]
async fn the_inbox_tells_you_once_about_an_update_until_you_take_it() {
    let packing = tempfile::tempdir().unwrap();
    let packing = packing.path().canonicalize().unwrap();
    let PackedTheme {
        release, folder, ..
    } = packed_theme(&packing);
    let next = packed_next(&packing, &folder);
    let offered = packing.join("offered");
    copy_dir(&release, &offered);
    let offer = |release: &Path| {
        for file in ["mozaic-extension.json", "mozaic-extension.tar.gz"] {
            std::fs::copy(release.join(file), offered.join(file)).unwrap();
        }
    };
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    copy_dir(&built("extensions/attention"), &builtins.join("attention"));
    let bin = with_nothing_of_yours(dir.path());
    let mut daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
        paths.bin = bin;
    });
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    sharing(&mut client, 1, "preview-extension", &offered).await;
    let added = sharing(&mut client, 2, "add-extension", &offered).await;
    assert_eq!(added["_tag"], "ok", "{added}");
    watch(
        &mut client,
        20,
        "mozaic:catalog",
        "mozaic:catalog/installed",
        json!({}),
    )
    .await;
    answer_where(&mut client, 20, |installed| {
        let installed = installed.as_array().unwrap();
        installed.iter().any(|each| each["pkg"] == "me:ocean")
    })
    .await;
    let out = json!({ "_tag": "ok", "value": "1 update is out" });
    offer(&next);

    assert_eq!(checked_for_updates(&mut client, 3).await, out);
    watch_signals(&mut client, 4).await;
    let told = answer_where(&mut client, 4, |signals| signals[0].is_object()).await;
    assert_eq!(told.as_array().unwrap().len(), 1, "{told}");
    assert_eq!(told[0]["source"], "mozaic:devtools");
    assert_eq!(told[0]["key"], "extension-updates");
    assert_eq!(told[0]["severity"], "info");
    assert_eq!(told[0]["title"], "ocean has an update: 0.2.0");
    assert_eq!(told[0]["actions"][0]["label"], "Update…");

    daemon.restart();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert_eq!(checked_for_updates(&mut client, 1).await, out);
    watch_signals(&mut client, 2).await;
    let still = answer_where(&mut client, 2, |_| true).await;
    assert_eq!(still, told);

    let row = json!({ "source": "mozaic:devtools", "key": "extension-updates" });
    let dismiss = "mozaic:attention/dismiss";
    let dismissed = ask(&mut client, 3, "mozaic:attention", dismiss, row).await;
    assert_eq!(dismissed["_tag"], "ok", "{dismissed}");
    daemon.restart();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert_eq!(checked_for_updates(&mut client, 1).await, out);
    watch_signals(&mut client, 2).await;
    assert_eq!(answer_where(&mut client, 2, |_| true).await, json!([]));

    offer(&release);
    let none = checked_for_updates(&mut client, 3).await;
    assert_eq!(none["_tag"], "ok", "{none}");
    offer(&next);
    assert_eq!(checked_for_updates(&mut client, 4).await, out);
    answer_where(&mut client, 2, |signals| signals[0].is_object()).await;
    let look = json!({ "name": "me:ocean" });
    let request = "mozaic:devtools/preview-extension-update";
    let looked = ask(&mut client, 5, "mozaic:devtools", request, look).await;
    assert_eq!(looked, json!({ "_tag": "ok", "value": null }));
    watch(
        &mut client,
        6,
        "mozaic:catalog",
        "mozaic:catalog/last-update-review",
        json!({}),
    )
    .await;
    let review = answer_where(&mut client, 6, |review| review["stage"] == "asksToUpdate").await;
    let update = json!({ "name": "me:ocean", "id": review["id"] });
    let request = "mozaic:devtools/update-extension";
    let taken = ask(&mut client, 7, "mozaic:devtools", request, update).await;
    assert_eq!(taken, json!({ "_tag": "ok", "value": null }));
    client.patience = BEFORE_THE_FIRST_LOOK;
    answer_where(&mut client, 2, |signals| *signals == json!([])).await;
}

async fn checked_for_updates(client: &mut Client, id: u32) -> serde_json::Value {
    let request = "mozaic:devtools/check-updates";
    ask(client, id, "mozaic:devtools", request, json!({})).await
}

async fn watch_signals(client: &mut Client, id: u32) {
    let signals = "mozaic:attention/signals";
    watch(client, id, "mozaic:attention", signals, json!({})).await;
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn an_update_a_restart_cut_short_says_so_on_its_page() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let bin = dir.path().join("bin");
    let working = dir.path().join("working");
    written(&working, "");
    let mozaic = bin.join("mozaic");
    written(
        &mozaic,
        &format!(
            "#!/bin/sh\nwhile [ -e '{}' ]; do /bin/sleep 0.1; done\nexit 2\n",
            working.display()
        ),
    );
    std::fs::set_permissions(&mozaic, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let mut daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
        paths.bin = bin;
    });
    let reviews = async |paths: &mozaicd::Paths| {
        let mut client = Client::connect(&paths.socket()).await.unwrap();
        watch(
            &mut client,
            1,
            "mozaic:catalog",
            "mozaic:catalog/last-update-review",
            json!({}),
        )
        .await;
        client
    };
    let mut client = reviews(&daemon.paths).await;
    let update = json!({ "name": "me:ocean", "id": "aa11" });
    let building = "mozaic:devtools/build-extension-update";
    let started = ask(&mut client, 2, "mozaic:devtools", building, update.clone()).await;
    assert_eq!(started, json!({ "_tag": "ok", "value": null }));
    answer_where(&mut client, 1, |review| review["stage"] == "building").await;
    let second = ask(&mut client, 3, "mozaic:devtools", building, update).await;
    assert_eq!(
        second,
        json!({ "_tag": "err", "value": "Mozaic is still updating ocean; try again when it's done" })
    );

    daemon.restart();
    let mut client = reviews(&daemon.paths).await;
    let review = answer_where(&mut client, 1, |review| review["stage"] == "failed").await;
    assert_eq!(
        review["said"],
        "Mozaic restarted while it was working. Try again to see where it is."
    );
    assert_eq!(review["name"], "me:ocean");
}

async fn sharing(client: &mut Client, id: u32, request: &str, from: &Path) -> serde_json::Value {
    let request = format!("mozaic:devtools/{request}");
    ask(
        client,
        id,
        "mozaic:devtools",
        &request,
        json!({ "url": from }),
    )
    .await
}

fn check_again() -> serde_json::Value {
    json!({ "_tag": "err", "value": "Check it again first" })
}

async fn ocean(client: &mut Client, id: u32) -> Option<String> {
    listed(client, id, "theme")
        .await
        .iter()
        .find(|theme| theme["id"] == "ocean")
        .map(|theme| theme["name"].as_str().unwrap().to_owned())
}

#[test]
fn a_data_only_extension_that_answers_requests_is_told_it_needs_rust() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("asker");
    written(&folder.join("mozaic.toml"), "");
    written(
        &folder.join("wit/asker.wit"),
        "/// Asks.\npackage me:asker@0.1.0;\n\ninterface requests {\n  /// Asks.\n  ask: func() -> result<_, string>;\n}\n",
    );
    let built = mozaic_command(dir.path())
        .arg("build")
        .arg(&folder)
        .env("MOZAIC_SDK", repo())
        .output()
        .unwrap();
    assert!(!built.status.success());
    assert!(
        String::from_utf8_lossy(&built.stderr).contains("`me:asker/ask`, which needs Rust"),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
}

struct Bare {
    dir: tempfile::TempDir,
}

impl Bare {
    fn new() -> Bare {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["home", "bin", "config/extensions"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        Bare { dir }
    }

    fn with_git() -> Bare {
        let bare = Bare::new();
        bare.stand_in("bin/git", "exec /usr/bin/git \"$@\"");
        bare
    }

    fn stand_in(&self, file: &str, script: &str) {
        let path = self.root().join(file);
        written(&path, &format!("#!/bin/sh\n{script}\n"));
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn yours(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.root().join("config/extensions"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn ext(&self, args: &[&str]) -> Output {
        self.mozaic(&[&["ext"], args].concat()).output().unwrap()
    }

    fn mozaic(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mozaic"));
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy().into_owned();
            if name.starts_with("GIT_") || name.starts_with("MOZAIC_") {
                command.env_remove(name);
            }
        }
        command
            .args(args)
            .env("HOME", self.root().join("home"))
            .env("MOZAIC_CONFIG_DIR", self.root().join("config"))
            .env("MOZAIC_DATA_DIR", self.root().join("data"))
            .env("MOZAIC_CACHE_DIR", self.root().join("cache"))
            .env("MOZAIC_BUILTINS", self.root().join("builtins"))
            .env("MOZAIC_SDK", repo())
            .env("MOZAIC_WIT", repo().join("wit"))
            .env("PATH", self.root().join("bin"))
            .stdin(std::process::Stdio::null());
        command
    }

    fn refused(&self, args: &[&str], needs: &str) {
        let before = self.yours();
        let output = self.ext(args);
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(4), "{args:?}: {said}");
        assert_eq!(
            said,
            format!("mozaic ext: this needs {needs} installed; run mozaic doctor --building\n"),
            "{args:?}"
        );
        assert_eq!(self.yours(), before, "{args:?}");
    }
}

fn clean_git(folder: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let output = command
        .current_dir(folder)
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=tester@localhost",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn saved(folder: &Path, message: &str) -> String {
    clean_git(folder, &["add", "--all"]);
    clean_git(folder, &["commit", "--quiet", "--message", message]);
    clean_git(folder, &["rev-parse", "HEAD"])
}

fn theirs(root: &Path, krate: bool) -> PathBuf {
    let folder = root.join("theirs/jar");
    written(&folder.join("mozaic.toml"), "");
    written(
        &folder.join("wit/jar.wit"),
        "/// Keeps snippets.\npackage kim:jar@0.1.0;\n",
    );
    if krate {
        written(
            &folder.join("Cargo.toml"),
            "[package]\nname = \"jar-extension\"\nversion = \"0.1.0\"\n",
        );
    }
    clean_git(&folder, &["init", "--quiet"]);
    saved(&folder, "First");
    folder
}

fn taken_in(bare: &Bare, source: &Path) -> PathBuf {
    let folder = bare.root().join("config/extensions/jar");
    clean_git(
        bare.root(),
        &[
            "clone",
            "--quiet",
            &source.display().to_string(),
            &folder.display().to_string(),
        ],
    );
    folder
}

const TOOLS: &str = "Apple's command line tools, Rust, and wasm-tools, which aren't";

#[test]
fn without_git_or_rust_nothing_is_made_and_each_command_says_what_it_needs() {
    let bare = Bare::new();
    let source = theirs(bare.root(), false);
    taken_in(&bare, &source);
    let all = "Apple's command line tools, Rust, wasm-tools, and git, which aren't";
    bare.refused(&["customize", "git"], all);
    bare.refused(&["new", "pr-watch"], all);
    bare.refused(&["new", "tally", "--template", "panel"], all);
    let git = "git, which isn't";
    bare.refused(&["new", "ocean", "--template", "theme"], git);
    bare.refused(&["add", &source.display().to_string(), "--yes"], git);
    bare.refused(&["update", "jar", "--yes"], git);
    assert!(!bare.root().join("cache/adding").exists());
}

#[test]
fn with_git_alone_only_an_extension_with_nothing_to_compile_is_made() {
    let bare = Bare::with_git();
    bare.refused(&["new", "pr-watch"], TOOLS);
    bare.refused(&["customize", "git"], TOOLS);
    let made = bare.ext(&["new", "ocean", "--template", "theme"]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    assert!(bare.yours().contains(&"ocean".to_owned()));
}

#[test]
fn a_fork_makes_nothing_without_git_or_what_its_crate_needs() {
    let packing = tempfile::tempdir().unwrap();
    let packing = packing.path().canonicalize().unwrap();
    let PackedTheme {
        folder, release, ..
    } = packed_theme(&packing);
    let offered = release.display().to_string();
    let with_ocean = |bare: Bare| {
        std::fs::create_dir_all(bare.root().join("builtins")).unwrap();
        worked(&bare.ext(&["add", "--prebuilt", &offered, "--yes"]));
        bare
    };
    let fork = ["fork", "me:ocean", "--yes"];

    let bare = with_ocean(Bare::new());
    bare.refused(&fork, "git, which isn't");
    assert!(!bare.root().join("cache/forking").exists());

    let bare = with_ocean(Bare::with_git());
    written(
        &folder.join("Cargo.toml"),
        "[package]\nname = \"ocean-extension\"\n",
    );
    let download = bare.root().join("data/installed/me-ocean");
    let record = Record {
        repo: folder.display().to_string(),
        commit: saved(&folder, "Add a crate"),
        ..installed::record(&download).unwrap()
    };
    installed::keep(&download, &record).unwrap();
    bare.refused(&fork, TOOLS);
    let left = std::fs::read_dir(bare.root().join("cache/forking")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn a_build_runs_the_rust_in_your_home_that_mozaics_path_lacks() {
    let bare = Bare::with_git();
    let asked = bare.root().join("asked");
    bare.stand_in("bin/xcode-select", "exit 0");
    bare.stand_in("home/.cargo/bin/rustc", "echo rustc 1.99.1");
    bare.stand_in("home/.cargo/bin/wasm-tools", "echo wasm-tools 1.240.0");
    bare.stand_in(
        "home/.cargo/bin/cargo",
        &format!(
            "echo \"$1\" >> '{}'\necho cargo 1.99.1\n[ \"$1\" = --version ]",
            asked.display()
        ),
    );
    let made = bare.ext(&["new", "pr-watch"]);
    let said = String::from_utf8_lossy(&made.stderr);
    assert_eq!(made.status.code(), Some(1), "{said}");
    assert_eq!(
        std::fs::read_to_string(&asked).unwrap(),
        "--version\nmetadata\n",
        "{said}"
    );
}

const SLOW_CARGO: &str = r#"PATH=/usr/bin:/bin
verb=$1
while [ $# -gt 0 ]; do
  case $1 in
    --target) triple=$2 ;;
    --target-dir) target=$2 ;;
    --profile) profile=$2 ;;
    --manifest-path) from=${2%/Cargo.toml} ;;
  esac
  shift
done
if [ "$verb" = metadata ]; then
  echo "{\"target_directory\":\"$HOME/target\",\"workspace_root\":\"$from\"}"
  exit
fi
sleep 0.2
name=$(sed -n 's/^name = "\(.*\)"/\1/p' "$from/Cargo.toml" | head -n 1 | tr - _)
mkdir -p "$target/$triple/$profile"
cp "$from/src/lib.rs" "$target/$triple/$profile/$name.wasm""#;
const SLOW_WASM_TOOLS: &str = r#"[ "$2" = new ] || exit 0
/bin/sleep 0.2
/bin/cp "$3" "$5""#;

#[test]
fn two_builds_of_one_name_at_once_each_keep_what_they_made() {
    let bare = Bare::new();
    bare.stand_in("bin/cargo", SLOW_CARGO);
    bare.stand_in("bin/wasm-tools", SLOW_WASM_TOOLS);
    let wit = std::fs::read_to_string(repo().join("templates/panel/panel.wit")).unwrap();
    let folder = |side: &str, kind: &str| bare.root().join(side).join(kind);
    for side in ["one", "two"] {
        let krate = folder(side, "crate");
        written(&krate.join("mozaic.toml"), "");
        written(
            &krate.join("Cargo.toml"),
            "[package]\nname = \"jar-extension\"\n",
        );
        written(
            &krate.join("src/lib.rs"),
            &format!("// {}", krate.display()),
        );
        let panel = folder(side, "panel");
        written(&panel.join("mozaic.toml"), "");
        written(&panel.join("panel.wit"), &wit);
        written(&panel.join("src/panel.rs"), "");
    }
    for kind in ["crate", "panel"] {
        let builds = ["one", "two"].map(|side| {
            let folder = folder(side, kind);
            let build = bare
                .mozaic(&["build", &folder.display().to_string()])
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            (folder, build)
        });
        for (folder, build) in builds {
            let output = build.wait_with_output().unwrap();
            assert!(output.status.success(), "{output:?}");
            let made = std::fs::read_to_string(folder.join("folds.wasm")).unwrap();
            assert!(made.contains(&folder.display().to_string()), "{made}");
        }
    }
}

#[test]
fn an_added_or_updated_crate_stops_before_it_builds_without_rust() {
    let bare = Bare::with_git();
    let source = theirs(bare.root(), true);
    let url = source.display().to_string();
    bare.refused(&["add", &url, "--yes"], TOOLS);
    let unanswered = bare.ext(&["add", &url]);
    assert_eq!(unanswered.status.code(), Some(1));

    let folder = taken_in(&bare, &source);
    let had = clean_git(&folder, &["rev-parse", "HEAD"]);
    written(&source.join("ABOUT.md"), "Keeps snippets.");
    saved(&source, "Second");
    bare.refused(&["update", "jar", "--yes"], TOOLS);
    assert_eq!(clean_git(&folder, &["rev-parse", "HEAD"]), had);
    assert_eq!(clean_git(&folder, &["status", "--porcelain"]), "");
}

#[test]
fn a_newer_commit_of_an_added_extension_shows_only_where_git_runs() {
    let bare = Bare::with_git();
    let source = theirs(bare.root(), false);
    let url = source.display().to_string();
    let added = bare.ext(&["add", &url, "--yes"]);
    assert!(added.status.success(), "{added:?}");
    let current = bare.ext(&["outdated"]);
    assert_eq!(
        String::from_utf8_lossy(&current.stdout),
        "jar 0.1.0: up to date\n"
    );
    written(&source.join("wit/jar.wit"), "package kim:jar@0.2.0;\n");
    saved(&source, "Second");
    let newer = bare.ext(&["outdated"]);
    assert_eq!(
        String::from_utf8_lossy(&newer.stdout),
        "jar 0.1.0 → 0.2.0: mozaic ext update jar\n"
    );

    std::fs::remove_file(bare.root().join("bin/git")).unwrap();
    let plain = bare.ext(&["outdated"]);
    assert!(plain.status.success(), "{plain:?}");
    assert_eq!(String::from_utf8_lossy(&plain.stdout), "");
    assert_eq!(
        String::from_utf8_lossy(&plain.stderr),
        "mozaic ext: git isn't installed, so any you added from source weren't checked; run mozaic doctor --building\n"
    );
    let json = bare.ext(&["outdated", "--json"]);
    assert_eq!(String::from_utf8_lossy(&json.stderr), "");
    assert_eq!(
        String::from_utf8_lossy(&json.stdout),
        "{\"format\":1,\"extensions\":[]}\n"
    );
}

fn last_line(output: &Output) -> serde_json::Value {
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    let last = said.lines().last().unwrap_or_default();
    serde_json::from_str(last).unwrap_or_else(|_| panic!("{output:?}"))
}

#[test]
fn a_source_install_says_each_result_as_json_and_takes_in_only_the_commit_expected() {
    let bare = Bare::with_git();
    std::fs::create_dir(bare.root().join("builtins")).unwrap();
    let source = theirs(bare.root(), false);
    let url = source.display().to_string();
    let first = clean_git(&source, &["rev-parse", "HEAD"]);
    let says = |args: &[&str], code: i32, result: &str, from: Option<&str>, id: &str| {
        let output = bare.ext(args);
        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        assert_eq!(
            last_line(&output),
            json!({"result": result, "from": from, "to": "0.1.0", "id": id, "link": null}),
            "{args:?}"
        );
        assert!(
            !String::from_utf8_lossy(&output.stdout).contains("Run mozaic ext"),
            "{output:?}"
        );
    };
    says(&["add", &url, "--json"], 1, "build", None, &first);
    says(&["add", &url, "--build", "--json"], 1, "add", None, &first);

    written(&source.join("ABOUT.md"), "Keeps snippets.");
    let second = saved(&source, "Second");
    let taking = ["--yes", "--json", "--expect"];
    let refused = bare.ext(&[&["add", &url], &taking[..], &[&first]].concat());
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    assert_eq!(
        String::from_utf8_lossy(&refused.stderr),
        format!(
            "mozaic ext: jar changed after you looked at it: it's at {second} now, not {first}; look at it again\n"
        )
    );
    assert!(!bare.yours().contains(&"jar".to_owned()));
    let add = [&["add", &url], &taking[..], &[&second]].concat();
    says(&add, 0, "added", None, &second);

    let had = Some("0.1.0");
    says(&["update", "jar", "--json"], 0, "current", had, &second);
    written(&source.join("ABOUT.md"), "Keeps your snippets.");
    let third = saved(&source, "Third");
    says(&["update", "jar", "--json"], 1, "build", had, &third);
    let build = ["update", "jar", "--build", "--json"];
    says(&build, 1, "update", had, &third);
    let update = [&["update", "jar"], &taking[..], &[&third]].concat();
    says(&update, 0, "updated", had, &third);
    let folder = bare.root().join("config/extensions/jar");
    assert_eq!(clean_git(&folder, &["rev-parse", "HEAD"]), third);
    let config = clean_git(&folder, &["config", "--list", "--local"]);
    assert!(!config.contains("mozaic.rev"), "{config}");
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn the_add_page_builds_and_adds_only_the_commit_it_showed() {
    let dir = tempfile::tempdir().unwrap();
    let source = theirs(dir.path(), false);
    let builtins = builtins(dir.path());
    let daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
        written(
            &paths.home.join(".profile"),
            "for name in $(env | sed -n 's/^\\(GIT_[A-Za-z0-9_]*\\)=.*/\\1/p'); do unset \"$name\"; done\n",
        );
    });
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let folder = daemon.paths.your_extensions().join("jar");
    let commit = |about: &str| {
        written(&source.join("ABOUT.md"), about);
        saved(&source, about)
    };
    let ok = json!({ "_tag": "ok", "value": null });

    let unchecked = sharing(&mut client, 1, "build-extension", &source).await;
    assert_eq!(unchecked, check_again());

    let checked = sharing(&mut client, 2, "preview-extension", &source).await;
    assert_eq!(checked, ok);
    commit("Keeps snippets.");
    let stale = sharing(&mut client, 3, "build-extension", &source).await;
    assert_eq!(stale, ok);
    let forgotten = sharing(&mut client, 4, "add-extension", &source).await;
    assert_eq!(forgotten, check_again());

    sharing(&mut client, 5, "preview-extension", &source).await;
    sharing(&mut client, 6, "build-extension", &source).await;
    let shown = commit("Keeps your snippets.");
    let changed = sharing(&mut client, 7, "add-extension", &source).await;
    assert_eq!(changed["_tag"], "err", "{changed}");
    let changed = changed["value"].as_str().unwrap();
    assert!(
        changed.contains("jar changed after you looked at it"),
        "{changed}"
    );
    assert!(!folder.exists());

    sharing(&mut client, 8, "preview-extension", &source).await;
    sharing(&mut client, 9, "build-extension", &source).await;
    let added = sharing(&mut client, 10, "add-extension", &source).await;
    let said = format!(
        "added jar at {}; Mozaic loads it within a few seconds",
        &shown[..12]
    );
    assert_eq!(added, json!({ "_tag": "ok", "value": said }));
    assert_eq!(clean_git(&folder, &["rev-parse", "HEAD"]), shown);
    let config = clean_git(&folder, &["config", "--list", "--local"]);
    assert!(!config.contains("mozaic.rev"), "{config}");
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn a_data_only_extension_of_yours_loads_its_theme_without_a_fold() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    copy_dir(
        &repo().join("templates/theme"),
        &dir.path().join("config/extensions/dusk"),
    );
    let daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
    });
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let themes = listed(&mut client, 1, "theme").await;
    assert!(
        themes.iter().any(|theme| theme["id"] == "dusk"),
        "{themes:?}"
    );
}

#[tokio::test]
#[ignore = "builds the sidebar-app template and loads the built extensions, which the real tier does"]
async fn a_new_extension_opens_its_workspace_builds_and_offers_its_app() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in [
        "devtools",
        "catalog",
        "workspace",
        "canvas",
        "terminal",
        "file",
        "git",
    ] {
        copy_dir(&built("extensions").join(name), &builtins.join(name));
    }
    let daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
        paths.cache = built("customized/cache");
    });
    let mut window = Client::connect(&daemon.paths.socket()).await.unwrap();
    watch(
        &mut window,
        1,
        "mozaic:workspace",
        "mozaic:workspace/workspaces",
        json!({}),
    )
    .await;
    answer_where(&mut window, 1, |_| true).await;

    let mut page = Client::connect(&daemon.paths.socket()).await.unwrap();
    page.patience = BUILDING;
    let reply = ask(
        &mut page,
        2,
        "mozaic:devtools",
        "mozaic:devtools/new-extension",
        json!({"name": "pr-watch"}),
    )
    .await;
    assert_eq!(reply["_tag"], "ok", "{reply}");
    let asked = window
        .until(|message| match message {
            ToWindow::Live(live) if live.typ == "mozaic:workspace/template-asked" => {
                Some(serde_json::from_str::<serde_json::Value>(&live.payload).unwrap())
            }
            _ => None,
        })
        .await;
    assert_eq!(asked["template"]["name"], "Extension: pr-watch");

    let deadline = Instant::now() + BUILDING;
    let mut id = 3;
    while !sections(&mut window, id)
        .await
        .iter()
        .any(|section| section.pkg == "me:pr-watch" && section.title == "Pr watch")
    {
        assert!(
            Instant::now() < deadline,
            "the new extension's app never appeared"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
        id += 1;
    }

    let tested = ask(
        &mut page,
        id + 1,
        "mozaic:devtools",
        "mozaic:devtools/run-tests",
        json!({"name": "pr-watch"}),
    )
    .await;
    assert_eq!(tested["_tag"], "ok", "{tested}");
    assert!(
        tested["value"].as_str().unwrap().contains("1 passed"),
        "{tested}"
    );
}

async fn listed(client: &mut Client, id: u32, kind: &str) -> Vec<serde_json::Value> {
    client
        .send(&ToDaemon::ListContributions(ListContributions {
            id,
            kind: kind.into(),
        }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Contributions(listed) if listed.id == id => Some(
                listed
                    .offered
                    .iter()
                    .map(|offered| serde_json::from_str(&offered.table).unwrap())
                    .collect(),
            ),
            _ => None,
        })
        .await
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn a_table_new_to_the_kit_loads_once_ui_wit_names_it_without_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let wit = dir.path().join("wit");
    std::fs::create_dir_all(&wit).unwrap();
    for entry in std::fs::read_dir(repo().join("wit")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "wit") {
            std::fs::copy(&path, wit.join(path.file_name().unwrap())).unwrap();
        }
    }
    let builtins = builtins(dir.path());
    let yours = dir.path().join("config/extensions/devtools");
    copy_dir(&built("extensions/devtools"), &yours);
    let manifest = yours.join("mozaic.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, format!("{text}\n[[toy]]\nname = \"spinner\"\n")).unwrap();
    let kit = wit.clone();
    let daemon = Daemon::start_with(dir, |paths| {
        paths.builtins = builtins;
        paths.wit = kit;
    });
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert!(listed(&mut client, 1, "toy").await.is_empty());

    let ui = wit.join("ui.wit");
    let text = std::fs::read_to_string(&ui).unwrap().replace(
        "interface tables {\n",
        "interface tables {\n  use toy.{toy};\n",
    );
    std::fs::write(
        &ui,
        format!("{text}\ninterface toy {{\n  record toy {{\n    name: string,\n  }}\n}}\n"),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    for id in 2.. {
        let toys = listed(&mut client, id, "toy").await;
        if !toys.is_empty() {
            assert_eq!(toys, [json!({"name": "spinner"})]);
            break;
        }
        assert!(Instant::now() < deadline, "the new table never loaded");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn share(config: &Path, args: &[&str]) -> Output {
    customized(config)
        .arg("ext")
        .args(args)
        .env("MOZAIC_BUILTINS", built("extensions"))
        .env("MOZAIC_SDK", repo())
        .env("MOZAIC_WIT", repo().join("wit"))
        .env("CARGO_TARGET_DIR", shared_target())
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

#[test]
#[ignore = "builds an extension from the sidebar-app template three times, which the real tier does"]
fn an_extension_added_from_git_shows_what_it_can_do_and_what_an_update_newly_asks() {
    let dir = tempfile::tempdir().unwrap();
    let theirs = dir.path().join("theirs");
    let made = new_extension(&theirs, &["pr-watch"]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let source = theirs.join("extensions/pr-watch");
    let url = source.display().to_string();
    let mine = dir.path().join("mine");
    let manifest = source.join("mozaic.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    written(
        &manifest,
        &format!("{text}\n[[tool]]\nfunction = \"section\"\n"),
    );
    committed(&source, "Offer the section as a tool");
    let said = |output: &Output| {
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    };

    let unanswered = share(&mine, &["add", &url]);
    assert_eq!(unanswered.status.code(), Some(1), "{}", said(&unanswered));
    let asked = said(&unanswered);
    assert!(asked.contains("Run mozaic ext add"), "{asked}");
    assert!(asked.contains("to build and add it."), "{asked}");
    assert!(asked.contains("runs a build.rs"), "{asked}");
    assert!(
        asked.contains(&format!(
            "commit   {}",
            git(&source, &["rev-parse", "HEAD"])
        )),
        "{asked}"
    );
    assert!(!asked.contains("It can"), "{asked}");
    assert!(!mine.join("extensions/pr-watch").exists());
    let first = git(&source, &["rev-parse", "HEAD"]);
    let reviewed = share(&mine, &["add", &url, "--build"]);
    assert_eq!(reviewed.status.code(), Some(1), "{}", said(&reviewed));
    assert!(
        said(&reviewed).contains("\nIt can\n"),
        "{}",
        said(&reviewed)
    );
    assert!(
        said(&reviewed).contains("--yes to add it."),
        "{}",
        said(&reviewed)
    );
    assert!(!mine.join("extensions/pr-watch").exists());

    let added = share(&mine, &["add", &url, "--yes"]);
    assert!(added.status.success(), "{}", said(&added));
    let review = said(&added);
    assert!(review.contains("\nme:pr-watch 0.1.0\n"), "{review}");
    assert!(
        review.contains("It listens to\n  mozaic:git/branch-changed"),
        "{review}"
    );
    assert!(
        review.contains(&format!("from {url} at {}", &first[..12])),
        "{review}"
    );
    let folder = mine.join("extensions/pr-watch");
    assert_eq!(git(&folder, &["config", "--get", "mozaic.commit"]), first);
    assert!(folder.join("reactor.wasm").is_file());
    assert!(
        std::fs::read_to_string(mine.join("extensions/Cargo.toml"))
            .unwrap()
            .contains("\"pr-watch\"")
    );
    assert!(said(&share(&mine, &["add", &url, "--yes"])).contains("is yours already"));
    assert!(said(&share(&mine, &["update", "pr-watch"])).contains("pr-watch is up to date"));

    assert!(review.contains("it asks before every call"), "{review}");
    let tools = share(&mine, &["tools", "pr-watch"]);
    assert!(
        said(&tools).contains("pr-watch's tools are as you confirmed them"),
        "{}",
        said(&tools)
    );
    let theirs_now = folder.join("mozaic.toml");
    let confirmed = std::fs::read_to_string(&theirs_now).unwrap();
    written(
        &theirs_now,
        &confirmed.replace(
            "function = \"section\"",
            "function = \"section\"\nreads = true",
        ),
    );
    let tools = share(&mine, &["tools", "pr-watch"]);
    assert_eq!(tools.status.code(), Some(1), "{}", said(&tools));
    assert!(
        said(&tools).contains("The tool section changed"),
        "{}",
        said(&tools)
    );
    written(&theirs_now, &confirmed);

    let wit = source.join("wit/pr-watch.wit");
    let text = std::fs::read_to_string(&wit).unwrap();
    written(
        &wit,
        &format!("{text}\nworld uses {{\n  import mozaic:terminal/queries@0.6.0;\n}}\n"),
    );
    committed(&source, "Ask the terminal where it is");
    let now = git(&source, &["rev-parse", "HEAD"]);
    let update = ["update", "pr-watch", "--yes", "--json", "--expect"];
    let refused = share(&mine, &[&update[..], &[&first]].concat());
    assert_eq!(refused.status.code(), Some(2), "{}", said(&refused));
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]), first);
    let updated = share(&mine, &[&update[..], &[&now]].concat());
    assert!(updated.status.success(), "{}", said(&updated));
    assert_eq!(last_line(&updated)["result"], "updated");
    assert_eq!(last_line(&updated)["id"], now);
    assert!(
        said(&updated).contains("It asks\n  new: mozaic:terminal\n"),
        "{}",
        said(&updated)
    );
    assert!(
        said(&updated).contains(&format!("would go from {} to {}", &first[..12], &now[..12])),
        "{}",
        said(&updated)
    );
    assert!(
        said(&updated).contains("wit/pr-watch.wit"),
        "{}",
        said(&updated)
    );
    assert_eq!(
        git(&folder, &["rev-parse", "HEAD"]),
        git(&source, &["rev-parse", "HEAD"])
    );
    assert!(
        std::fs::read_to_string(folder.join("wit/pr-watch.wit"))
            .unwrap()
            .contains("world uses")
    );

    let home = dir.path().join("home");
    let removed = customized(&mine)
        .args(["ext", "remove", "pr-watch"])
        .env("HOME", &home)
        .env("MOZAIC_SDK", repo())
        .output()
        .unwrap();
    assert!(removed.status.success(), "{}", said(&removed));
    assert!(!folder.exists());
    assert!(home.join(".Trash/pr-watch/wit/pr-watch.wit").is_file());
}

#[tokio::test]
#[ignore = "loads the built devtools and catalog extensions, which the real tier builds"]
async fn a_manifest_alone_adds_a_reading_view_and_not_a_command() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = builtins(dir.path());
    let yours = dir.path().join("config/extensions");
    for (name, manifest) in [
        ("notes", "[[viewer]]\ntitle = \"Read\"\ntypes = [\"mdx\"]\n"),
        (
            "hello",
            "[[command]]\nid = \"hello\"\nlabel = \"Say hello\"\ngroup = \"Hello\"\nrequest = \"hello\"\n",
        ),
    ] {
        written(&yours.join(name).join("mozaic.toml"), manifest);
        written(
            &yours.join(name).join(format!("wit/{name}.wit")),
            &format!("/// Has no code.\npackage me:{name}@0.1.0;\n"),
        );
    }
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    watch(
        &mut client,
        1,
        "mozaic:catalog",
        "mozaic:catalog/load-problems",
        json!({}),
    )
    .await;
    problems_where(&mut client, 1, |lines| {
        lines.len() == 1 && lines[0].contains("`hello` isn't a request")
    })
    .await;
    let viewers = listed(&mut client, 2, "viewer").await;
    assert!(
        viewers
            .iter()
            .any(|viewer| viewer["types"] == json!(["mdx"]) && viewer["request"].is_null()),
        "{viewers:?}"
    );
}
