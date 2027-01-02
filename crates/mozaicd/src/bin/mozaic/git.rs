use std::path::Path;
use std::process::Command;

pub const GIT: &str = "git";
const ASKING_NOBODY: [(&str, &str); 6] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_ASKPASS", "/usr/bin/false"),
    ("SSH_ASKPASS", "/usr/bin/false"),
    ("SSH_ASKPASS_REQUIRE", "force"),
    ("GCM_INTERACTIVE", "never"),
    ("LC_ALL", "C"),
];
const REPOSITORY: [&str; 7] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_PREFIX",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
];

pub fn run(folder: &Path, args: &[&str]) -> Result<String, String> {
    output(folder, args, &[]).map(trimmed)
}

pub fn output(folder: &Path, args: &[&str], env: &[(&str, &Path)]) -> Result<Vec<u8>, String> {
    finished(command(folder, args, env), folder, args)
}

pub fn run_outside_hooks(folder: &Path, args: &[&str]) -> Result<String, String> {
    let mut git = command(folder, args, &[]);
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

fn command(folder: &Path, args: &[&str], env: &[(&str, &Path)]) -> Command {
    let mut git = command_of(Path::new(GIT), folder, args);
    git.envs(env.iter().copied());
    git
}

fn command_of(program: &Path, folder: &Path, args: &[&str]) -> Command {
    let mut git = Command::new(program);
    for name in REPOSITORY {
        git.env_remove(name);
    }
    git.current_dir(folder).args(args);
    git
}

pub fn asking_nobody(program: &Path, folder: &Path, args: &[&str]) -> Command {
    let mut git = command_of(program, folder, args);
    git.envs(ASKING_NOBODY);
    git
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn git_works_in_the_folder_its_given_and_not_the_repository_a_hook_names() {
        let index = Path::new("/tmp/index");
        let git = command(Path::new("/"), &["status"], &[("GIT_INDEX_FILE", index)]);
        let env: Vec<_> = git.get_envs().collect();
        for name in REPOSITORY {
            let value = (name == "GIT_INDEX_FILE").then_some(index.as_os_str());
            assert!(env.contains(&(OsStr::new(name), value)), "{name}");
        }
    }
}
