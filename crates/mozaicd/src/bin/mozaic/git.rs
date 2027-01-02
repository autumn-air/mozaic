use std::path::Path;
use std::process::Command;

pub fn run(folder: &Path, args: &[&str]) -> Result<String, String> {
    output(folder, args, &[]).map(trimmed)
}

pub fn output(folder: &Path, args: &[&str], env: &[(&str, &Path)]) -> Result<Vec<u8>, String> {
    let mut git = Command::new("git");
    git.envs(env.iter().copied());
    finished(git, folder, args)
}

pub fn run_outside_hooks(folder: &Path, args: &[&str]) -> Result<String, String> {
    let mut git = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            git.env_remove(name);
        }
    }
    finished(git, folder, args).map(trimmed)
}

fn trimmed(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

fn finished(mut git: Command, folder: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = git
        .current_dir(folder)
        .args(args)
        .output()
        .map_err(|error| crate::doctor::unran(&format!("git {}", args.join(" ")), &error))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "git {} in {}: {}",
            args.join(" "),
            folder.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}
