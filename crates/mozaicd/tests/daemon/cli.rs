use crate::common;

use std::process::Command;

use common::Daemon;

fn mozaic(daemon: &Daemon, command: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .arg(command)
        .env("MOZAIC_DATA_DIR", &daemon.paths.data)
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
    let output = Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .arg("stop")
        .env("MOZAIC_DATA_DIR", dir.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("isn't running"));
}

#[test]
fn mozaic_doctor_says_what_to_install_without_running_it_when_no_one_can_answer() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mozaic"))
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
    let called = Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .args(["http", "GET", &format!("127.0.0.1:{port}/health")])
        .env("MOZAIC_DATA_DIR", &daemon.paths.data)
        .output()
        .unwrap();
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
    assert!(
        printed.chars().count() < 30_000,
        "{}",
        printed.chars().count()
    );
    let git = Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .args(["guide", "git"])
        .env("MOZAIC_DATA_DIR", &daemon.paths.data)
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&git.stdout);
    assert!(git.status.success(), "{git:?}");
    assert!(printed.starts_with("## git (mozaic:git@"), "{printed}");
    assert!(
        printed.contains("### Requests: what it does when asked"),
        "{printed}"
    );
    let unknown = Command::new(env!("CARGO_BIN_EXE_mozaic"))
        .args(["guide", "nope"])
        .env("MOZAIC_DATA_DIR", &daemon.paths.data)
        .output()
        .unwrap();
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("no installed extension is called nope"),
        "{unknown:?}"
    );
}
