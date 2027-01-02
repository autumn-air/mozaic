use std::process::Command;

use serde_json::{Value, json};

use crate::common;

use common::{Daemon, keep_apart, mozaic_command};

fn mozaic(daemon: &Daemon, command: &str) -> std::process::Output {
    mozaic_with(daemon, &[command])
}

fn mozaic_with(daemon: &Daemon, args: &[&str]) -> std::process::Output {
    mozaic_command(&daemon.paths.data)
        .args(args)
        .output()
        .unwrap()
}

#[test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
fn mozaic_health_reports_the_daemon_and_mozaic_stop_ends_it() {
    let mut daemon = Daemon::start();
    let health = mozaic(&daemon, "health");
    assert!(health.status.success(), "{health:?}");
    assert!(String::from_utf8_lossy(&health.stdout).starts_with("writer ok"));
    let stop = mozaic(&daemon, "stop");
    assert!(stop.status.success(), "{stop:?}");
    daemon.join().unwrap();
    assert!(!daemon.paths.socket().exists());
}

#[test]
fn mozaic_says_when_no_daemon_is_running() {
    let dir = tempfile::tempdir().unwrap();
    let output = mozaic_command(dir.path()).arg("stop").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("isn't running"));
}

#[test]
fn only_a_checkouts_mozaic_follows_your_choice_file() {
    let home = tempfile::tempdir().unwrap();
    let at = |path: &str| home.path().join(path);
    let installed = at("Mozaic.app/Contents/Resources/sdk/target/release/mozaic");
    let choice = at(".config/mozaic/checkout-folders");
    for file in [&installed, &choice] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    std::fs::copy(env!("CARGO_BIN_EXE_mozaic"), &installed).unwrap();
    for (name, config) in [("Mozaic", "mozaic"), ("Mozaic Dev", "mozaic-dev")] {
        let folds = at("Library/Caches").join(name).join("folds");
        std::fs::create_dir_all(&folds).unwrap();
        std::fs::write(folds.join("aa-older.cwasm"), name).unwrap();
        let config = at(".config").join(config);
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("settings.toml"), "unreadable").unwrap();
    }
    let uses = |mut command: Command, name: &str, config: &str| {
        keep_apart(&mut command, home.path());
        let output = command
            .args(["storage", "--json"])
            .env("HOME", home.path())
            .env_remove("MOZAIC_DATA_DIR")
            .env_remove("MOZAIC_CONFIG_DIR")
            .env_remove("MOZAIC_CACHE_DIR")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let said: Value = serde_json::from_slice(&output.stdout).unwrap();
        let folder = |path: &str| json!(at(path).join(name));
        assert_eq!(said["data"]["path"], folder("Library/Application Support"));
        assert_eq!(said["caches"]["path"], folder("Library/Caches"));
        assert_eq!(said["caches"]["folds_stale"]["bytes"], name.len());
        let settings = at(".config").join(config).join("settings.toml");
        let problem = said["problems"][0].as_str().unwrap();
        assert!(
            problem.contains(&settings.display().to_string()),
            "{problem}"
        );
    };
    let checkouts = || Command::new(env!("CARGO_BIN_EXE_mozaic"));
    uses(checkouts(), "Mozaic", "mozaic");
    std::fs::write(&choice, "separate\n").unwrap();
    uses(checkouts(), "Mozaic Dev", "mozaic-dev");
    uses(Command::new(&installed), "Mozaic", "mozaic");
}

#[test]
fn mozaic_doctor_says_what_to_install_without_running_it_when_no_one_can_answer() {
    let dir = tempfile::tempdir().unwrap();
    let output = mozaic_command(dir.path())
        .arg("doctor")
        .env("HOME", dir.path())
        .env("PATH", "/usr/bin:/bin")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(
        said.contains("✗ wasm32-wasip2 target isn't added: rustup target add wasm32-wasip2"),
        "{said}"
    );
    assert!(
        said.contains("✗ Docker isn't installed: get it from https://www.docker.com"),
        "{said}"
    );
    assert!(said.ends_with("Building extensions still needs: Rust, wasm32-unknown-unknown target, wasm32-wasip2 target, wasm-tools.\n"), "{said}");
    assert!(!dir.path().join(".cargo").exists());
}

fn stand_in(bin: &std::path::Path, name: &str, script: &str) {
    let path = bin.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

fn doctor_with(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .arg("doctor")
        .args(args)
        .env("HOME", root)
        .env("MOZAIC_CONFIG_DIR", root.join("config"))
        .env("MOZAIC_DATA_DIR", root.join("data"))
        .env("MOZAIC_CACHE_DIR", root.join("cache"))
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .env_remove("RUSTUP_AUTO_INSTALL")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn mozaic_doctor_building_lists_only_what_building_needs_and_never_runs_apples_git_without_its_tools()
 {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    stand_in(&bin, "xcode-select", "exit 2");
    stand_in(
        &bin,
        "node",
        &format!("touch {}", dir.path().join("looked").display()),
    );
    let listed = doctor_with(dir.path(), &["--building", "--json"]);
    assert!(listed.status.success(), "{listed:?}");
    let checks: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    let missing: Vec<&str> = checks
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| !check["problem"].is_null())
        .map(|check| check["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        missing,
        [
            "Apple's command line tools",
            "Rust",
            "wasm32-unknown-unknown target",
            "wasm32-wasip2 target",
            "wasm-tools",
            "git"
        ]
    );
    assert_eq!(
        checks[0],
        serde_json::json!({
            "name": "Apple's command line tools",
            "problem": "aren't installed",
            "fix": { "run": "xcode-select --install" },
            "optional": false
        })
    );

    let shown = doctor_with(dir.path(), &["--building"]);
    let said = String::from_utf8_lossy(&shown.stdout);
    assert_eq!(shown.status.code(), Some(1), "{said}");
    assert!(
        said.starts_with("Building extensions\n  ✗ Apple's command line tools aren't installed: xcode-select --install\n"),
        "{said}"
    );
    assert!(!said.contains("Claude"), "{said}");
    assert!(!dir.path().join("looked").exists());
}

#[test]
fn mozaic_doctor_looks_for_rust_without_letting_rustup_download_one() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let downloaded = dir.path().join("downloaded");
    for proxy in ["cargo", "rustc", "rustup"] {
        stand_in(
            &bin,
            proxy,
            &format!(
                "[ \"$RUSTUP_AUTO_INSTALL\" = 0 ] || touch {}\necho {proxy} 1.99.1",
                downloaded.display()
            ),
        );
    }
    let listed = doctor_with(dir.path(), &["--building", "--json"]);
    assert!(String::from_utf8_lossy(&listed.stdout).contains("Rust 1.99.1"));
    assert!(!downloaded.exists());
}

#[test]
#[ignore = "loads the built extensions, which the real tier builds"]
fn mozaic_http_is_ask_and_runs_command_and_an_unknown_one_is_refused() {
    let daemon = Daemon::start();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let served = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut asked = [0_u8; 1024];
        let _ = std::io::Read::read(&mut stream, &mut asked).unwrap();
        let body = r#"{"ok":true}"#;
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        std::io::Write::write_all(&mut stream, reply.as_bytes()).unwrap();
    });
    let called = mozaic_with(
        &daemon,
        &["http", "GET", &format!("127.0.0.1:{port}/health")],
    );
    served.join().unwrap();
    let printed = String::from_utf8_lossy(&called.stdout);
    assert!(called.status.success(), "{called:?}");
    assert!(printed.starts_with("200 OK · "), "{printed}");
    assert!(printed.ends_with("\n\n{\n  \"ok\": true\n}\n"), "{printed}");
    let unknown = mozaic(&daemon, "nope");
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("no extension adds `mozaic nope`"),
        "{unknown:?}"
    );
}

#[test]
#[ignore = "loads the built extensions, which the real tier builds"]
fn mozaic_guide_lists_the_loaded_extensions_and_prints_one_in_full() {
    let daemon = Daemon::start();
    let index = mozaic(&daemon, "guide");
    let printed = String::from_utf8_lossy(&index.stdout);
    assert!(index.status.success(), "{index:?}");
    assert!(
        printed.starts_with("# Building Mozaic extensions"),
        "{printed}"
    );
    assert!(printed.contains("- **git** (mozaic:git@"), "{printed}");
    let yours = daemon.paths.your_extensions();
    assert!(
        printed.contains(&format!("makes it in {}/<name>/", yours.display())),
        "{printed}"
    );
    assert!(
        printed.chars().count() < 30_000,
        "{}",
        printed.chars().count()
    );
    let git = mozaic_with(&daemon, &["guide", "git"]);
    let printed = String::from_utf8_lossy(&git.stdout);
    assert!(git.status.success(), "{git:?}");
    assert!(printed.starts_with("## git (mozaic:git@"), "{printed}");
    assert!(
        printed.contains("### Requests: what it does when asked"),
        "{printed}"
    );
    let unknown = mozaic_with(&daemon, &["guide", "nope"]);
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("no installed extension is called nope"),
        "{unknown:?}"
    );
}

#[test]
#[ignore = "loads the built extensions, which the real tier builds"]
fn mozaic_guide_prints_mozaics_own_tables_and_blocks_from_ui_wit() {
    let daemon = Daemon::start();
    let printed = |args: &[&str]| {
        let output = mozaic_with(&daemon, args);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let tables = printed(&["guide", "tables"]);
    assert!(
        tables.starts_with("# Tables a mozaic.toml can hold"),
        "{tables}"
    );
    assert!(
        tables.chars().count() < 30_000,
        "{}",
        tables.chars().count()
    );
    let some = printed(&["guide", "tables", "item", "shell-command"]);
    assert!(some.starts_with("## [[item]]\n"), "{some}");
    assert!(some.contains("Places installed now: `mozaic:"), "{some}");
    assert!(some.contains("`mozaic guide` (catalog)"), "{some}");
    let blocks = printed(&["guide", "blocks"]);
    assert!(blocks.starts_with("# Blocks an app can draw"), "{blocks}");
    assert!(
        blocks.chars().count() < 30_000,
        "{}",
        blocks.chars().count()
    );
    let code = printed(&["guide", "blocks", "code"]);
    assert!(code.starts_with("### `code`\n"), "{code}");
    let unknown = mozaic_with(&daemon, &["guide", "tables", "nope"]);
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("no table is called nope"),
        "{unknown:?}"
    );
}
