use std::path::Path;
use std::process::Command;

#[test]
#[ignore = "downloads the adapter from npm, so it runs in the real tier"]
fn the_lockfile_installs_the_adapter_without_running_any_script() {
    let adapter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/agent");
    let dir = tempfile::tempdir().unwrap();
    for name in ["package.json", "package-lock.json"] {
        std::fs::copy(adapter.join(name), dir.path().join(name)).unwrap();
    }
    let output = Command::new("npm")
        .args([
            "ci",
            "--ignore-scripts",
            "--omit=optional",
            "--no-audit",
            "--no-fund",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        dir.path()
            .join("node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js")
            .exists()
    );
}
