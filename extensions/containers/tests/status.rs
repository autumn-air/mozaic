use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn fake(bin: &Path, name: &str, body: &str) {
    let path = bin.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn status(fakes: &[(&str, &str)]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    for (name, body) in fakes {
        fake(&bin, name, body);
    }
    let output = Command::new("/bin/sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/status.sh"))
        .env_clear()
        .env("MOZAIC_ONLY_PATH", "1")
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("MOZAIC_DOCKER_APP", dir.path().join("none"))
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

const MAC: [(&str, &str); 2] = [("uname", "echo arm64"), ("sw_vers", "echo 26.1")];

#[test]
fn each_runtime_is_running_stopped_or_missing() {
    let ready = [&MAC[..], &[("docker", "exit 0"), ("container", "exit 0")]].concat();
    assert_eq!(status(&ready), "docker=running\napple=running\n");
    let stopped = [&MAC[..], &[("docker", "exit 1"), ("container", "exit 1")]].concat();
    assert_eq!(status(&stopped), "docker=stopped\napple=stopped\n");
    assert_eq!(status(&MAC), "docker=missing\napple=missing\n");
}

#[test]
fn apples_container_is_unsupported_without_apple_silicon_and_macos_26() {
    let intel = [("uname", "echo x86_64"), ("sw_vers", "echo 26.1")];
    assert!(status(&intel).ends_with("apple=unsupported\n"));
    let old = [("uname", "echo arm64"), ("sw_vers", "echo 15.5")];
    assert!(status(&old).ends_with("apple=unsupported\n"));
}
