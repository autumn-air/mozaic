use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mozaicd::Paths;
use mozaicd::installed::{self, Download, Found};

use crate::doctor::Needs;
use crate::review::shown_for_link;
use crate::{doctor, git, scaffold};

const FOR_YOURS: [&str; 11] = [
    "customize",
    "diff",
    "shipped",
    "catch-up",
    "reset",
    "retire",
    "offer",
    "offered",
    "reply",
    "list-in-store",
    "listed",
];

fn for_yours(args: &[String]) -> Option<&String> {
    let (command, rest) = args.split_first()?;
    FOR_YOURS
        .contains(&command.as_str())
        .then(|| rest.iter().find(|arg| !arg.starts_with("--")))?
}

fn checked(paths: &Paths, name: &str) -> Result<(), String> {
    if crate::shipped::ships(paths, name) {
        return Ok(());
    }
    match installed::find(paths, name)? {
        Some(Found::Download(download)) => Err(to_change(&download)),
        _ => Ok(()),
    }
}

fn to_change(Download { name, .. }: &Download) -> String {
    format!("{name} is a download; mozaic ext fork {name} makes your own copy to change")
}

pub fn refuse_download(folder: &Path) -> Result<(), String> {
    Download::at(folder).map_or(Ok(()), |download| Err(to_change(&download)))
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    if let Some(name) = for_yours(args) {
        let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
        checked(&paths, name)?;
    }
    match args {
        [command, rest @ ..] if command == "link" => link(rest),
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
        [command, rest @ ..] if command == "fork" => crate::fork::run(rest),
        [command, rest @ ..] if command == "pack" => crate::pack::run(rest),
        [command, rest @ ..] if command == "add" => crate::share::add(rest),
        [command, rest @ ..] if command == "update" => crate::share::update(rest),
        [command, rest @ ..] if command == "outdated" => crate::outdated::run(rest),
        [command, rest @ ..] if command == "reads" => crate::reads::run(rest),
        [command, name] if command == "tools" => crate::share::tools(name),
        [command, rest @ ..] if command == "remove" => crate::share::remove(rest),
        [command] if command == "list" => crate::scaffold::list(),
        _ => Err(crate::USAGE.to_owned()),
    }
}

const YES: &str = "--yes";

#[derive(Debug, PartialEq, Eq)]
struct Linking<'a> {
    folder: &'a Path,
    yes: bool,
}

fn linking(args: &[String]) -> Result<Linking<'_>, String> {
    let mut folder = None;
    let mut yes = false;
    for arg in args {
        if arg == YES {
            yes = true;
        } else if folder.is_none() && !arg.starts_with("--") {
            folder = Some(Path::new(arg));
        } else {
            return Err(crate::USAGE.to_owned());
        }
    }
    folder
        .map(|folder| Linking { folder, yes })
        .ok_or_else(|| crate::USAGE.to_owned())
}

fn link(args: &[String]) -> Result<ExitCode, String> {
    let Linking { folder: given, yes } = linking(args)?;
    let folder = given
        .canonicalize()
        .map_err(|error| format!("{}: {error}", given.display()))?;
    if !folder.join("mozaic.toml").is_file() {
        return Err(format!(
            "{} has no mozaic.toml, so it isn't an extension",
            folder.display()
        ));
    }
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    link_in(
        &paths,
        &folder,
        |folder| crate::build::build(folder, folder),
        |question, otherwise| crate::share::agreed(yes, question, otherwise),
    )
}

fn link_in(
    paths: &Paths,
    folder: &Path,
    build: impl FnOnce(&Path) -> Result<(), String>,
    mut agree: impl FnMut(&str, &str) -> bool,
) -> Result<ExitCode, String> {
    refuse_download(folder)?;
    let name = folder
        .file_name()
        .ok_or_else(|| format!("{} has no name", folder.display()))?;
    let link = paths.your_extensions().join(name);
    let name = name.to_string_lossy();
    let already = linked_already(&link, folder)?;
    let again = again(folder);
    if !already {
        println!(
            "Building it runs code from {} on your Mac",
            folder.display()
        );
        if !agree(
            &format!("Build {name}?"),
            &format!("Run {again} to build and link it."),
        ) {
            return Ok(ExitCode::from(1));
        }
    }
    if let Err(problem) = build(folder) {
        eprintln!("mozaic ext link: {problem}");
        return Ok(ExitCode::from(1));
    }
    if already {
        println!("{name} is already linked");
        return Ok(ExitCode::SUCCESS);
    }
    let review = crate::share::reviewed(paths, folder)?;
    print!(
        "{}",
        shown_for_link(&review, &name, crate::reads::held_back(folder))
    );
    println!("from {}", folder.display());
    if !agree(
        &format!("Link {name}?"),
        &format!("Run {again} to link it."),
    ) {
        return Ok(ExitCode::from(1));
    }
    let yours = paths.your_extensions();
    std::fs::create_dir_all(&yours).map_err(|error| format!("{}: {error}", yours.display()))?;
    std::os::unix::fs::symlink(folder, &link)
        .map_err(|error| format!("linking {}: {error}", link.display()))?;
    println!(
        "linked {name} to {}; Mozaic loads it within a few seconds, and again after each mozaic build",
        folder.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn linked_already(link: &Path, folder: &Path) -> Result<bool, String> {
    match std::fs::read_link(link) {
        Ok(target) if target == folder => Ok(true),
        Ok(target) => Err(format!(
            "{} already links to {}; unlink it first",
            link.display(),
            target.display()
        )),
        Err(_) if link.exists() => Err(format!(
            "{} already holds an extension of yours",
            link.display()
        )),
        Err(_) => Ok(false),
    }
}

fn again(folder: &Path) -> String {
    format!("mozaic ext link {} {YES}", shell_word(folder))
}

pub fn shell_word(path: &Path) -> String {
    let text = path.display().to_string();
    let plain = |letter: char| letter.is_alphanumeric() || "/._-+".contains(letter);
    if text.chars().all(plain) {
        text
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

fn unlink(name: &str) -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    unlink_in(&paths, name)
}

fn unlink_in(paths: &Paths, name: &str) -> Result<ExitCode, String> {
    if let Some(Found::Download(Download { name, .. })) = installed::find(paths, name)? {
        return Err(format!(
            "{name} is a download, not a link; mozaic ext remove {name} takes it away"
        ));
    }
    let link = paths.your_extensions().join(name);
    match std::fs::symlink_metadata(&link) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            std::fs::remove_file(&link)
                .map_err(|error| format!("unlinking {}: {error}", link.display()))?;
            println!(
                "unlinked {name}; a built-in or a download it replaced comes back within a few seconds, and anything else unloads when Mozaic restarts"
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
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let shipped = crate::shipped::source(&paths, name);
    if !crate::shipped::ships(&paths, name) {
        return Err(format!(
            "Mozaic ships no extension named {name} (looked in {})",
            shipped.display()
        ));
    }
    if let Some(stopped) = doctor::refused(&paths, Needs::to_make(&shipped)) {
        return Ok(stopped);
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
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    crate::offer::shipped(&copy, name)?;
    let into = mozaicd::trashed(&paths, &copy, name)?;
    println!(
        "reset {name}: your copy is in the Trash as {into}, and Mozaic loads the shipped {name} again within a few seconds"
    );
    Ok(ExitCode::SUCCESS)
}

fn retire(name: &str) -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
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
    crate::folders::paths()
        .map(|paths| paths.your_extensions())
        .map_err(|error| format!("{error:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads;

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

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn link_takes_its_folder_and_yes_in_either_order() {
        for list in [["some/folder", "--yes"], ["--yes", "some/folder"]] {
            assert_eq!(
                linking(&args(&list)).unwrap(),
                Linking {
                    folder: Path::new("some/folder"),
                    yes: true
                }
            );
        }
        assert!(!linking(&args(&["some/folder"])).unwrap().yes);
        assert!(linking(&args(&["--yes"])).is_err());
        assert!(linking(&args(&["a", "b"])).is_err());
        assert!(linking(&args(&["a", "--other"])).is_err());
    }

    #[test]
    fn the_command_to_run_again_quotes_a_folder_a_shell_would_split() {
        assert_eq!(
            again(Path::new("/code/pr-watch")),
            "mozaic ext link /code/pr-watch --yes"
        );
        assert_eq!(
            again(Path::new("/my code/it's")),
            "mozaic ext link '/my code/it'\\''s' --yes"
        );
    }

    fn refusal(paths: &Paths, list: &[&str]) -> Result<(), String> {
        for_yours(&args(list)).map_or(Ok(()), |name| checked(paths, name))
    }

    #[test]
    fn what_changes_a_copy_of_yours_refuses_a_download_and_names_a_fork() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        downloads::installed(&paths.data, "kim:queue", "0.3.0");
        let said =
            "kim:queue is a download; mozaic ext fork kim:queue makes your own copy to change";
        let refused = [
            &["customize", "queue"][..],
            &["diff", "queue"],
            &["shipped", "queue", "--tip"],
            &["catch-up", "queue", "--start"],
            &["reset", "kim-queue"],
            &["retire", "kim:queue"],
            &["offer", "queue", "--review", "notes"],
            &["offered", "queue"],
            &["reply", "--store", "queue", "--to", "1"],
            &["list-in-store", "queue", "--check"],
            &["listed", "queue"],
        ];
        for list in refused {
            assert_eq!(refusal(&paths, list), Err(said.to_owned()), "{list:?}");
        }
        for list in [
            &["new", "queue"][..],
            &["add", "queue"],
            &["remove", "queue"],
            &["diff"],
            &["diff", "notes"],
        ] {
            assert_eq!(refusal(&paths, list), Ok(()), "{list:?}");
        }
        downloads::holding(&paths.your_extensions().join("queue"), "me:queue", "0.1.0");
        assert_eq!(refusal(&paths, &["diff", "queue"]), Ok(()));
        assert!(refusal(&paths, &["diff", "kim:queue"]).is_err());
    }

    #[test]
    fn a_shipped_extension_is_customized_beside_a_download_with_its_short_name() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), dir.path());
        downloads::holding(&paths.sdk.join("extensions/git"), "mozaic:git", "0.1.0");
        downloads::installed(&paths.data, "kim:git", "0.3.0");
        downloads::installed(&paths.data, "lee:git", "0.3.0");
        assert_eq!(refusal(&paths, &["customize", "git"]), Ok(()));
        assert!(refusal(&paths, &["customize", "kim:git"]).is_err());
    }

    #[test]
    fn link_refuses_a_download_before_it_asks_or_builds_and_writes_nothing() {
        let mut home = home();
        home.folder = downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        let before = downloads::snapshot(&home.paths.data);
        let run = linked_with(&home, &[]);
        assert_eq!(
            run.code.unwrap_err(),
            "kim:queue is a download; mozaic ext fork kim:queue makes your own copy to change"
        );
        assert_eq!(run.built, 0);
        assert_eq!(downloads::snapshot(&home.paths.data), before);
    }

    #[test]
    fn unlink_says_a_download_isnt_a_link() {
        let home = home();
        let folder = downloads::installed(&home.paths.data, "kim:queue", "0.3.0");
        assert_eq!(
            unlink_in(&home.paths, "queue").unwrap_err(),
            "kim:queue is a download, not a link; mozaic ext remove kim:queue takes it away"
        );
        assert!(folder.is_dir());
        assert_eq!(
            unlink_in(&home.paths, "nothing").unwrap_err(),
            "nothing named nothing is linked"
        );
        std::fs::create_dir_all(home.paths.your_extensions()).unwrap();
        std::os::unix::fs::symlink(&home.folder, link_of(&home)).unwrap();
        unlink_in(&home.paths, "pr-watch").unwrap();
        assert!(std::fs::symlink_metadata(link_of(&home)).is_err());
    }

    struct Home {
        _dir: tempfile::TempDir,
        paths: Paths,
        folder: PathBuf,
    }

    fn home() -> Home {
        let dir = tempfile::tempdir().unwrap();
        let sdk = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let paths = Paths::under(dir.path(), &sdk);
        let folder = dir.path().canonicalize().unwrap().join("pr-watch");
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        std::fs::write(folder.join("mozaic.toml"), "").unwrap();
        std::fs::write(
            folder.join("wit/pr-watch.wit"),
            "package acme:pr-watch@0.1.0;\n",
        )
        .unwrap();
        Home {
            _dir: dir,
            paths,
            folder,
        }
    }

    struct Run {
        code: Result<ExitCode, String>,
        asked: Vec<(String, String)>,
        built: usize,
    }

    fn linked_with(home: &Home, answers: &[bool]) -> Run {
        let mut asked = Vec::new();
        let mut built = 0;
        let mut answers = answers.iter();
        let code = link_in(
            &home.paths,
            &home.folder,
            |_| {
                built += 1;
                Ok(())
            },
            |question, otherwise| {
                asked.push((question.to_owned(), otherwise.to_owned()));
                *answers.next().unwrap()
            },
        );
        Run { code, asked, built }
    }

    fn link_of(home: &Home) -> PathBuf {
        home.paths.your_extensions().join("pr-watch")
    }

    #[test]
    fn a_link_is_asked_about_before_it_builds_and_again_after_the_review() {
        let home = home();
        let run = linked_with(&home, &[true, true]);
        assert_eq!(run.code.unwrap(), ExitCode::SUCCESS);
        assert_eq!(run.built, 1);
        let command = again(&home.folder);
        assert_eq!(
            run.asked,
            [
                (
                    "Build pr-watch?".to_owned(),
                    format!("Run {command} to build and link it.")
                ),
                (
                    "Link pr-watch?".to_owned(),
                    format!("Run {command} to link it.")
                ),
            ]
        );
        assert_eq!(std::fs::read_link(link_of(&home)).unwrap(), home.folder);
    }

    #[test]
    fn a_declined_build_builds_and_links_nothing() {
        let home = home();
        let run = linked_with(&home, &[false]);
        assert_eq!(run.code.unwrap(), ExitCode::from(1));
        assert_eq!(run.built, 0);
        assert!(std::fs::symlink_metadata(link_of(&home)).is_err());
    }

    #[test]
    fn a_declined_link_links_nothing() {
        let home = home();
        let run = linked_with(&home, &[true, false]);
        assert_eq!(run.code.unwrap(), ExitCode::from(1));
        assert_eq!(run.built, 1);
        assert!(std::fs::symlink_metadata(link_of(&home)).is_err());
    }

    #[test]
    fn a_folder_already_linked_builds_without_a_question() {
        let home = home();
        std::fs::create_dir_all(home.paths.your_extensions()).unwrap();
        std::os::unix::fs::symlink(&home.folder, link_of(&home)).unwrap();
        let run = linked_with(&home, &[]);
        assert_eq!(run.code.unwrap(), ExitCode::SUCCESS);
        assert_eq!(run.built, 1);
        assert!(run.asked.is_empty());
    }

    #[test]
    fn a_name_that_is_taken_is_refused_before_anything_is_asked_or_built() {
        let elsewhere = home();
        std::fs::create_dir_all(elsewhere.paths.your_extensions()).unwrap();
        std::os::unix::fs::symlink("/somewhere/else", link_of(&elsewhere)).unwrap();
        let held = home();
        std::fs::create_dir_all(link_of(&held)).unwrap();
        for (home, said) in [
            (
                elsewhere,
                "already links to /somewhere/else; unlink it first",
            ),
            (held, "already holds an extension of yours"),
        ] {
            let run = linked_with(&home, &[]);
            assert!(run.code.unwrap_err().ends_with(said));
            assert_eq!(run.built, 0);
            assert!(run.asked.is_empty());
        }
    }
}
