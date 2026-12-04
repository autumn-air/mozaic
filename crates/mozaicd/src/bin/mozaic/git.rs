use std::path::Path;
use std::process::Command;

pub fn run(folder: &Path, args: &[&str]) -> Result<String, String> {
    output(folder, args, &[]).map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
}

pub fn output(folder: &Path, args: &[&str], env: &[(&str, &Path)]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .current_dir(folder)
        .args(args)
        .envs(env.iter().copied())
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
