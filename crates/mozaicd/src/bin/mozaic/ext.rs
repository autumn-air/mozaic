use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaicd::Paths;

use crate::{git, scaffold};

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    match args {
        [command, folder] if command == "link" => link(Path::new(folder)),
        [command, name] if command == "unlink" => unlink(name),
        [command, name] if command == "customize" => customize(name),
        [command, name] if command == "diff" => diff(name),
        [command, name] if command == "shipped" => crate::shipped::newer(name),
        [command, name, flag] if command == "shipped" && flag == "--tip" => {
            crate::shipped::tip_of(name)
        }
        [command, rest @ ..] if command == "catch-up" => crate::catchup::run(rest),
        [command, name] if command == "reset" => reset(name),
        [command, name] if command == "retire" => retire(name),
        [command, rest @ ..] if command == "offered" => crate::offer::offered(rest),
        [command, rest @ ..] if command == "list-in-store" => crate::store::list_in_store(rest),
        [command, rest @ ..] if command == "listed" => crate::store::listed(rest),
        [command, rest @ ..] if command == "reply" => crate::comments::reply(rest),
        [command, rest @ ..] if command == "offer" => crate::offer::offer(rest),
        [command, rest @ ..] if command == "new" => scaffold::new(rest),
        [command, rest @ ..] if command == "bump" => crate::bump::bump(rest),
        [command, rest @ ..] if command == "add" => crate::share::add(rest),
        [command, rest @ ..] if command == "update" => crate::share::update(rest),
        [command, rest @ ..] if command == "reads" => crate::reads::run(rest),
        [command, rest @ ..] if command == "remove" => crate::share::remove(rest),
        [command] if command == "list" => crate::scaffold::list(),
        _ => Err(crate::USAGE.to_owned()),
    }
}

fn link(given: &Path) -> Result<ExitCode, String> {
    let folder = given
        .canonicalize()
        .map_err(|error| format!("{}: {error}", given.display()))?;
    if !folder.join("mozaic.toml").is_file() {
        return Err(format!(
            "{} has no mozaic.toml, so it isn't an extension",
            folder.display()
        ));
    }
    if let Err(problem) = crate::build::build(&folder, &folder) {
        eprintln!("mozaic ext link: {problem}");
        return Ok(ExitCode::from(1));
    }
    let yours = your_extensions()?;
    std::fs::create_dir_all(&yours).map_err(|error| format!("{}: {error}", yours.display()))?;
    let name = folder
        .file_name()
        .ok_or_else(|| format!("{} has no name", folder.display()))?;
    let link = yours.join(name);
    match std::fs::read_link(&link) {
        Ok(target) if target == folder => {
            println!("{} is already linked", name.to_string_lossy());
            return Ok(ExitCode::SUCCESS);
        }
        Ok(target) => {
            return Err(format!(
                "{} already links to {}; unlink it first",
                link.display(),
                target.display()
            ));
        }
        Err(_) if link.exists() => {
            return Err(format!(
                "{} already holds an extension of yours",
                link.display()
            ));
        }
        Err(_) => {}
    }
    std::os::unix::fs::symlink(&folder, &link)
        .map_err(|error| format!("linking {}: {error}", link.display()))?;
    println!(
        "linked {} to {}; Mozaic loads it within a few seconds, and again after each mozaic build",
        name.to_string_lossy(),
        folder.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn unlink(name: &str) -> Result<ExitCode, String> {
    let link = your_extensions()?.join(name);
    match std::fs::symlink_metadata(&link) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            std::fs::remove_file(&link)
                .map_err(|error| format!("unlinking {}: {error}", link.display()))?;
            println!(
                "unlinked {name}; a built-in it replaced comes back within a few seconds, and anything else unloads when Mozaic restarts"
            );
            Ok(ExitCode::SUCCESS)
        }
        Ok(_) => Err(format!(
            "{} is an extension folder, not a link, so unlink leaves it alone",
            link.display()
        )),
        Err(_) => Err(format!("nothing named {name} is linked")),
    }
}

const CUSTOMIZED: &str = include_str!("customized.md");

fn customized_guide(name: &str, more: &str) -> String {
    CUSTOMIZED.replace("{name}", name) + more
}

fn customize(name: &str) -> Result<ExitCode, String> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let shipped = paths.sdk.join("extensions").join(name);
    if !shipped.join("mozaic.toml").is_file() {
        return Err(format!(
            "Mozaic ships no extension named {name} (looked in {})",
            shipped.display()
        ));
    }
    let folder = scaffold::fresh_folder(&paths, name, &format!("{name} is yours already"))?;
    scaffold::copy_tree(&shipped, &folder, &str::to_owned)?;
    let revision = git::run(&shipped, &["rev-parse", "HEAD"])
        .map(|revision| format!("\n\nFrom {} at {revision}", shipped.display()))
        .unwrap_or_default();
    scaffold::seed(
        &folder,
        &customized_guide(name, &scaffold::more(&paths)),
        &format!("Shipped {name}{revision}"),
    )?;
    crate::shipped::start(&folder)?;
    if let Err(problem) = crate::build::build(&folder, &folder) {
        eprintln!("mozaic ext customize: {problem}");
        return Ok(ExitCode::from(1));
    }
    println!(
        "customized {name}: your copy is {}, and Mozaic loads it in place of the shipped one within a few seconds",
        folder.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn diff(name: &str) -> Result<ExitCode, String> {
    let copy = your_extensions()?.join(name);
    let shipped = crate::offer::shipped(&copy, name)?;
    let changes = crate::offer::changes(&copy, &shipped.base, &[])?;
    std::io::stdout()
        .write_all(&changes)
        .map_err(|error| format!("printing the changes: {error}"))?;
    Ok(ExitCode::SUCCESS)
}

fn reset(name: &str) -> Result<ExitCode, String> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    crate::offer::shipped(&copy, name)?;
    let into = mozaicd::trashed(&paths, &copy, name)?;
    println!(
        "reset {name}: your copy is in the Trash as {into}, and Mozaic loads the shipped {name} again within a few seconds"
    );
    Ok(ExitCode::SUCCESS)
}

fn retire(name: &str) -> Result<ExitCode, String> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    crate::offer::shipped(&copy, name)?;
    crate::shipped::take_in(&paths, &copy, name)?;
    let different = crate::offer::changes(&copy, crate::shipped::BRANCH, &[])?;
    if !different.is_empty() {
        return Err(format!(
            "your copy of {name} still differs from the shipped one, so it stays"
        ));
    }
    let into = mozaicd::trashed(&paths, &copy, name)?;
    println!(
        "retired {name}: Mozaic ships everything your copy had, so it's in the Trash as {into} and the shipped {name} loads again within a few seconds"
    );
    Ok(ExitCode::SUCCESS)
}

fn your_extensions() -> Result<PathBuf, String> {
    Paths::from_env()
        .map(|paths| paths.your_extensions())
        .map_err(|error| format!("{error:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copys_guide_sends_its_agent_to_mozaic_guide_for_what_it_offers_now() {
        let guide = customized_guide("git", "\n## More\n");
        assert!(guide.starts_with("# Your copy of the built-in git extension"));
        assert!(
            guide.contains(
                "\n## What git offers now\n\nRun `mozaic guide git` for what git records"
            )
        );
        assert!(guide.contains("and `mozaic guide` for every other extension."));
        assert!(guide.ends_with("\n## More\n"));
        assert!(!guide.contains("{name}"));
    }
}
