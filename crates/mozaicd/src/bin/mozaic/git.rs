use std::path::Path;
use std::process::Command;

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
    output(folder, args, &[]).map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
}

pub fn output(folder: &Path, args: &[&str], env: &[(&str, &Path)]) -> Result<Vec<u8>, String> {
    let output = command(folder, args, env)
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
    let mut git = Command::new("git");
    for name in REPOSITORY {
        git.env_remove(name);
    }
    git.current_dir(folder).args(args).envs(env.iter().copied());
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
