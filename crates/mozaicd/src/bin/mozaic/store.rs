use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::git;
use crate::offer::{self, gh_output};
use crate::package;
use crate::upstream;

pub const LISTED: &str = "mozaic.listed";
const STORE_PAGE: &str = "docs/extensions/store.md";
const HEADING: &str = "## Extensions";
const PLACEHOLDER: &str = "No extensions are listed yet";
const PUBLIC: &str = "PUBLIC";
const ATTACHING: &str = "Attach the two files `mozaic ext pack` makes to a release, and people can add it without git or Rust";
const USAGE: &str = "usage: mozaic ext list-in-store <name> [--check]";

#[derive(Debug, PartialEq)]
pub enum Pushed {
    Yes,
    Uncommitted,
    Unpushed(u32),
    NoUpstream,
}

#[derive(Debug, PartialEq)]
pub enum Newest {
    Unknown,
    NoRelease,
    Tagged(String),
}

#[derive(Debug)]
pub struct Facts {
    pub git: bool,
    pub repo: Option<String>,
    pub visibility: Option<String>,
    pub description: String,
    pub about: String,
    pub package: Option<String>,
    pub pushed: Pushed,
    pub newest: Newest,
}

impl Facts {
    fn public(&self) -> bool {
        self.visibility.as_deref() == Some(PUBLIC)
    }
}

#[derive(Debug, PartialEq)]
pub struct Missing {
    pub need: &'static str,
    pub said: String,
}

pub fn list_in_store(args: &[String]) -> Result<ExitCode, String> {
    let (name, check) = match args {
        [name] => (name, false),
        [name, flag] if flag == "--check" => (name, true),
        _ => return Err(USAGE.to_owned()),
    };
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let folder = paths.your_extensions().join(name);
    if !folder.join("mozaic.toml").is_file() {
        return Err(format!("{name} isn't one of your extensions"));
    }
    let facts = gather("gh", &folder);
    if check {
        for line in checked("gh", &facts) {
            println!("{line}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let missing = missing(&facts);
    if let Some(first) = missing.first() {
        let more = missing.len() - 1;
        let and = match more {
            0 => String::new(),
            1 => " (and 1 more thing)".to_owned(),
            _ => format!(" (and {more} more things)"),
        };
        return Err(format!(
            "{name} isn't ready to list: {}{and}. `mozaic ext list-in-store {name} --check` says everything",
            first.said
        ));
    }
    let repo = facts.repo.clone().unwrap_or_default();
    let line = store_line(name, &repo, &sentence(&facts));
    let url = open(name, &repo, &line)?;
    git::run(&folder, &["config", LISTED, &url])?;
    println!("{url}");
    Ok(ExitCode::SUCCESS)
}

fn checked(gh: &str, facts: &Facts) -> Vec<String> {
    let needs = missing(facts)
        .into_iter()
        .map(|each| json!({"need": each.need, "said": each.said}));
    let advice = advice(gh, facts).map(|said| json!({"advice": "release", "said": said}));
    needs.chain(advice).map(|line| line.to_string()).collect()
}

pub fn gather(gh: &str, folder: &Path) -> Facts {
    let git_repo = git::run(folder, &["rev-parse", "--git-dir"]).is_ok();
    let repo = git_repo.then(|| remote_repo(folder)).flatten();
    let viewed = repo.as_deref().and_then(|repo| {
        let said = gh_output(
            gh,
            &[
                "repo",
                "view",
                repo,
                "--json",
                "visibility,description,latestRelease",
            ],
        )
        .ok()?;
        serde_json::from_str::<Value>(&said).ok()
    });
    let text = |value: &Value| value.as_str().map(str::to_owned);
    Facts {
        git: git_repo,
        repo,
        visibility: viewed
            .as_ref()
            .and_then(|viewed| text(&viewed["visibility"])),
        description: viewed
            .as_ref()
            .and_then(|viewed| text(&viewed["description"]))
            .unwrap_or_default(),
        about: std::fs::read_to_string(folder.join("ABOUT.md")).unwrap_or_default(),
        package: package(folder),
        pushed: if git_repo {
            pushed(folder)
        } else {
            Pushed::NoUpstream
        },
        newest: viewed.as_ref().map_or(Newest::Unknown, newest),
    }
}

fn newest(viewed: &Value) -> Newest {
    match viewed.get("latestRelease") {
        Some(Value::Null) => Newest::NoRelease,
        Some(release) => release["tagName"]
            .as_str()
            .map_or(Newest::Unknown, |tag| Newest::Tagged(tag.to_owned())),
        None => Newest::Unknown,
    }
}

fn advice(gh: &str, facts: &Facts) -> Option<String> {
    if !facts.public() {
        return None;
    }
    match &facts.newest {
        Newest::Unknown => None,
        Newest::NoRelease => Some(no_release()),
        Newest::Tagged(tag) => lacking(tag, &attached(gh, facts.repo.as_deref()?, tag)?),
    }
}

fn attached(gh: &str, repo: &str, tag: &str) -> Option<Vec<String>> {
    let said = gh_output(
        gh,
        &["release", "view", tag, "--repo", repo, "--json", "assets"],
    )
    .ok()?;
    let viewed: Value = serde_json::from_str(&said).ok()?;
    let names = viewed["assets"]
        .as_array()?
        .iter()
        .filter_map(|asset| asset["name"].as_str().map(str::to_owned));
    Some(names.collect())
}

fn no_release() -> String {
    format!("optional: it has no GitHub release yet. {ATTACHING}")
}

fn lacking(tag: &str, attached: &[String]) -> Option<String> {
    let lacks: Vec<&str> = [package::ARCHIVE, package::DESCRIPTION]
        .into_iter()
        .filter(|file| !attached.iter().any(|name| name == file))
        .collect();
    (!lacks.is_empty()).then(|| {
        format!(
            "optional: its newest release, {tag}, doesn't have {}. {ATTACHING}",
            lacks.join(" or ")
        )
    })
}

fn remote_repo(folder: &Path) -> Option<String> {
    let url = git::run(folder, &["remote", "get-url", "origin"]).ok()?;
    let repo = upstream::repo(Some(&url));
    match repo.split_once('/') {
        Some((owner, name))
            if !owner.is_empty()
                && !name.is_empty()
                && !repo.contains(':')
                && !name.contains('/') =>
        {
            Some(repo)
        }
        _ => None,
    }
}

fn package(folder: &Path) -> Option<String> {
    let mut files: Vec<_> = std::fs::read_dir(folder.join("wit"))
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "wit"))
        .collect();
    files.sort();
    files.iter().find_map(|file| {
        let text = std::fs::read_to_string(file).ok()?;
        text.lines().find_map(|line| {
            let line = line.trim().strip_prefix("package ")?;
            let id = line.split(['@', ';']).next()?.trim();
            Some(id.to_owned())
        })
    })
}

fn pushed(folder: &Path) -> Pushed {
    let dirty = git::run(folder, &["status", "--porcelain"]).is_ok_and(|said| !said.is_empty());
    if dirty {
        return Pushed::Uncommitted;
    }
    match git::run(folder, &["rev-list", "--count", "@{u}..HEAD"]) {
        Ok(count) => match count.parse::<u32>() {
            Ok(0) => Pushed::Yes,
            Ok(count) => Pushed::Unpushed(count),
            Err(_) => Pushed::NoUpstream,
        },
        Err(_) => Pushed::NoUpstream,
    }
}

pub fn has_picture(about: &str) -> bool {
    about.contains("![") || about.contains("<img")
}

pub fn missing(facts: &Facts) -> Vec<Missing> {
    let mut found = Vec::new();
    let mut need = |need, said: &str| {
        found.push(Missing {
            need,
            said: said.to_owned(),
        });
    };
    if !facts.git {
        need(
            "git",
            "it isn't a git repository yet (`git init`, then commit it)",
        );
    } else if facts.repo.is_none() {
        need(
            "github",
            "it has no GitHub repository yet (`gh repo create` makes one and adds it as origin)",
        );
    } else if facts.visibility.is_none() {
        need(
            "github",
            "GitHub has no repository at its origin that you can see (check that it exists and `gh auth status`)",
        );
    } else if !facts.public() {
        need(
            "public",
            "its GitHub repository isn't public, so nobody else could add it",
        );
    } else if facts.description.trim().is_empty() {
        need(
            "description",
            "its GitHub repository has no description (`gh repo edit --description`)",
        );
    }
    if !has_picture(&facts.about) {
        need(
            "picture",
            "ABOUT.md has no picture yet, so people can't see what it does",
        );
    }
    if facts
        .package
        .as_deref()
        .is_some_and(|id| id.starts_with("mozaic:"))
    {
        need(
            "package",
            "its package name starts with `mozaic:`, which is Mozaic's own. Renaming a package starts what it has recorded over, so ask before renaming",
        );
    }
    if facts.git {
        match facts.pushed {
            Pushed::Yes => {}
            Pushed::Uncommitted => need("pushed", "it has changes that aren't committed"),
            Pushed::Unpushed(1) => need("pushed", "1 commit isn't on GitHub yet"),
            Pushed::Unpushed(count) => {
                need("pushed", &format!("{count} commits aren't on GitHub yet"));
            }
            Pushed::NoUpstream => need("pushed", "it hasn't been pushed to GitHub yet"),
        }
    }
    found
}

pub fn sentence(facts: &Facts) -> String {
    first_sentence(&facts.about)
        .or_else(|| first_sentence(&facts.description))
        .unwrap_or_default()
}

pub fn first_sentence(text: &str) -> Option<String> {
    let paragraph: Vec<&str> = text
        .lines()
        .map(str::trim)
        .skip_while(|line| line.is_empty() || line.starts_with('#') || line.starts_with("!["))
        .take_while(|line| !line.is_empty())
        .collect();
    let joined = paragraph.join(" ");
    let words: Vec<&str> = joined.split_whitespace().collect();
    let flat = words.join(" ");
    if flat.is_empty() {
        return None;
    }
    let end = flat
        .match_indices(['.', '!', '?'])
        .map(|(at, _)| at)
        .find(|at| {
            flat[at + 1..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace)
        })
        .unwrap_or(flat.len().saturating_sub(1));
    let first = flat[..=end.min(flat.len() - 1)].trim_end().to_owned();
    Some(if first.ends_with(['.', '!', '?']) {
        first
    } else {
        format!("{first}.")
    })
}

pub fn store_line(name: &str, repo: &str, sentence: &str) -> String {
    format!("- [{name}](https://github.com/{repo}): {sentence}")
}

fn entry_name(line: &str) -> Option<&str> {
    line.strip_prefix("- [")?
        .split_once(']')
        .map(|(name, _)| name)
}

pub fn with_listed(page: &str, name: &str, repo: &str, line: &str) -> Result<String, String> {
    let lines: Vec<&str> = page.lines().collect();
    let start = lines
        .iter()
        .position(|each| each.trim_end() == HEADING)
        .ok_or_else(|| format!("the store page has no `{HEADING}` section"))?;
    let end = lines[start + 1..]
        .iter()
        .position(|each| each.starts_with("## "))
        .map_or(lines.len(), |next| start + 1 + next);
    let section = &lines[start + 1..end];
    let mut entries: Vec<&str> = section
        .iter()
        .copied()
        .filter(|each| entry_name(each).is_some())
        .collect();
    let url = format!("(https://github.com/{repo})");
    if entries
        .iter()
        .any(|each| entry_name(each) == Some(name) || each.contains(&url))
    {
        return Err(format!("{name} is already in the store's list"));
    }
    let lower = name.to_lowercase();
    let at = entries
        .iter()
        .position(|each| entry_name(each).is_some_and(|other| other.to_lowercase() > lower))
        .unwrap_or(entries.len());
    entries.insert(at, line);
    let others: Vec<&str> = section
        .iter()
        .copied()
        .filter(|each| {
            !each.trim().is_empty() && entry_name(each).is_none() && !each.starts_with(PLACEHOLDER)
        })
        .collect();
    let mut out: Vec<&str> = lines[..=start].to_vec();
    out.push("");
    if !others.is_empty() {
        out.extend(others);
        out.push("");
    }
    out.extend(entries);
    if end < lines.len() {
        out.push("");
        out.extend(&lines[end..]);
    }
    let mut written = out.join("\n");
    if page.ends_with('\n') {
        written.push('\n');
    }
    Ok(written)
}

fn open(name: &str, repo: &str, line: &str) -> Result<String, String> {
    let store = upstream::configured();
    let target = upstream::repo(store.as_deref());
    let route = offer::route("gh", &target)?;
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let clone = offer::clone(&paths, &upstream::clone_url(store.as_deref()))?;
    let branch = format!("list/{name}-{}", stamp());
    git::run(
        &clone,
        &["checkout", "--quiet", "-B", &branch, offer::MAIN_REF],
    )?;
    let page_path = clone.join(STORE_PAGE);
    let page = std::fs::read_to_string(&page_path)
        .map_err(|error| format!("{}: {error}", page_path.display()))?;
    let written = with_listed(&page, name, repo, line)?;
    std::fs::write(&page_path, written)
        .map_err(|error| format!("{}: {error}", page_path.display()))?;
    git::run(&clone, &["add", "--", STORE_PAGE])?;
    let title = format!("List {name} in the store");
    let body = format!(
        "Listed from Mozaic: adds {name} (https://github.com/{repo}) to the extension store.\n\n{line}"
    );
    git::run(
        &clone,
        &["commit", "--quiet", "--message", &title, "--message", &body],
    )?;
    let head = offer::push(&clone, &branch, &route, &target)?;
    let url = offer::pull_request(&clone, &target, &head, &title, &body)?;
    Ok(url)
}

fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub fn listed(args: &[String]) -> Result<ExitCode, String> {
    let mut with_store = args.to_vec();
    with_store.push("--store".to_owned());
    offer::offered(&with_store)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use super::*;

    const PAGE: &str = "# Extension store\n\n## Extensions\n\nNo extensions are listed yet. Yours could be the first.\n\n## Get yours listed\n\n1. Put it.\n";

    fn ready() -> Facts {
        Facts {
            git: true,
            repo: Some("me/pr-board".to_owned()),
            visibility: Some("PUBLIC".to_owned()),
            description: "Pull requests as a board".to_owned(),
            about: "Shows your pull requests.\n\n![board](board.png)\n".to_owned(),
            package: Some("me:pr-board".to_owned()),
            pushed: Pushed::Yes,
            newest: Newest::NoRelease,
        }
    }

    fn needs(facts: &Facts) -> Vec<&'static str> {
        missing(facts).iter().map(|each| each.need).collect()
    }

    #[test]
    fn a_ready_extension_is_missing_nothing() {
        assert!(missing(&ready()).is_empty());
    }

    #[test]
    fn each_gap_is_named_on_its_own() {
        let mut facts = ready();
        facts.git = false;
        facts.repo = None;
        assert_eq!(needs(&facts), ["git"]);
        let mut facts = ready();
        facts.repo = None;
        assert_eq!(needs(&facts), ["github", "pushed"][..1]);
        let mut facts = ready();
        facts.visibility = Some("PRIVATE".to_owned());
        assert_eq!(needs(&facts), ["public"]);
        let mut facts = ready();
        facts.description = " ".to_owned();
        assert_eq!(needs(&facts), ["description"]);
        let mut facts = ready();
        facts.about = "Only words.".to_owned();
        assert_eq!(needs(&facts), ["picture"]);
        let mut facts = ready();
        facts.package = Some("mozaic:queue".to_owned());
        assert_eq!(needs(&facts), ["package"]);
        assert!(
            missing(&facts)[0]
                .said
                .contains("starts what it has recorded over")
        );
        let mut facts = ready();
        facts.pushed = Pushed::Unpushed(2);
        assert_eq!(missing(&facts)[0].said, "2 commits aren't on GitHub yet");
        facts.pushed = Pushed::Uncommitted;
        assert_eq!(needs(&facts), ["pushed"]);
        facts.pushed = Pushed::NoUpstream;
        assert_eq!(needs(&facts), ["pushed"]);
    }

    #[test]
    fn the_first_listing_replaces_the_no_extensions_line() {
        let line = store_line("pr-board", "me/pr-board", "Your pull requests as a board.");
        assert_eq!(
            line,
            "- [pr-board](https://github.com/me/pr-board): Your pull requests as a board."
        );
        assert_eq!(
            with_listed(PAGE, "pr-board", "me/pr-board", &line).unwrap(),
            format!(
                "# Extension store\n\n## Extensions\n\n{line}\n\n## Get yours listed\n\n1. Put it.\n"
            )
        );
    }

    #[test]
    fn a_listing_goes_in_alphabetical_order_and_never_twice() {
        let a = store_line("alpha", "x/alpha", "A.");
        let z = store_line("zed", "x/zed", "Z.");
        let page = format!("## Extensions\n\n{a}\n{z}\n\n## Next\n");
        let m = store_line("Mid", "x/mid", "M.");
        assert_eq!(
            with_listed(&page, "Mid", "x/mid", &m).unwrap(),
            format!("## Extensions\n\n{a}\n{m}\n{z}\n\n## Next\n")
        );
        let last = store_line("zzz", "x/zzz", "Z.");
        assert!(
            with_listed(&page, "zzz", "x/zzz", &last)
                .unwrap()
                .contains(&format!("{z}\n{last}\n"))
        );
        assert!(with_listed(&page, "alpha", "x/other", &a).is_err());
        assert!(with_listed(&page, "other", "x/zed", &a).is_err());
        assert!(with_listed("# nothing\n", "a", "x/a", &a).is_err());
    }

    #[test]
    fn the_sentence_is_the_first_one_of_about() {
        assert_eq!(
            first_sentence(
                "# pr-board\n\nShows your pull requests\nas a board. More here.\n\nNext"
            ),
            Some("Shows your pull requests as a board.".to_owned())
        );
        assert_eq!(
            first_sentence("![x](x.png)\n\nNo full stop"),
            Some("No full stop.".to_owned())
        );
        assert_eq!(first_sentence("# only a title\n"), None);
    }

    fn stand_in(folder: &Path, script: &str) -> String {
        let path = folder.join("gh");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\necho \"$@\" >> \"{}/log\"\n{script}",
                folder.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    #[test]
    fn the_facts_come_from_git_the_files_and_gh_repo_view() {
        let tools = tempfile::tempdir().unwrap();
        let gh = stand_in(
            tools.path(),
            "echo '{\"visibility\":\"PUBLIC\",\"description\":\"A board\",\"latestRelease\":{\"tagName\":\"v0.1.0\"}}'\n",
        );
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path();
        assert!(!gather(&gh, at).git);
        let run = |args: &[&str]| {
            git::run_outside_hooks(at, args).unwrap();
        };
        run(&["init", "--quiet"]);
        std::fs::create_dir(at.join("wit")).unwrap();
        std::fs::write(at.join("wit/board.wit"), "package me:pr-board@0.1.0;\n").unwrap();
        std::fs::write(at.join("ABOUT.md"), "Boards.\n\n![a](a.png)\n").unwrap();
        let facts = gather(&gh, at);
        assert!(facts.git && facts.repo.is_none());
        assert_eq!(facts.package.as_deref(), Some("me:pr-board"));
        assert_eq!(facts.pushed, Pushed::Uncommitted);
        run(&["remote", "add", "origin", "git@github.com:me/pr-board.git"]);
        run(&["-c", "user.name=a", "-c", "user.email=a@b", "add", "--all"]);
        run(&[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@b",
            "commit",
            "--quiet",
            "-m",
            "x",
        ]);
        let facts = gather(&gh, at);
        assert_eq!(facts.repo.as_deref(), Some("me/pr-board"));
        assert_eq!(facts.visibility.as_deref(), Some("PUBLIC"));
        assert_eq!(facts.description, "A board");
        assert_eq!(facts.pushed, Pushed::NoUpstream);
        assert_eq!(facts.newest, Newest::Tagged("v0.1.0".to_owned()));
        assert_eq!(needs(&facts), ["pushed"]);
        assert_eq!(
            asked(tools.path()),
            "repo view me/pr-board --json visibility,description,latestRelease\n"
        );
    }

    fn asked(tools: &Path) -> String {
        std::fs::read_to_string(tools.join("log")).unwrap_or_default()
    }

    #[test]
    fn the_newest_release_is_what_github_calls_the_latest() {
        let tagged = json!({"latestRelease": {"tagName": "v0.2.0", "name": "Two"}});
        assert_eq!(newest(&tagged), Newest::Tagged("v0.2.0".to_owned()));
        assert_eq!(newest(&json!({"latestRelease": null})), Newest::NoRelease);
        assert_eq!(newest(&json!({})), Newest::Unknown);
        assert_eq!(newest(&json!({"latestRelease": {}})), Newest::Unknown);
    }

    #[test]
    fn the_advice_names_what_the_newest_release_lacks() {
        let both = [package::ARCHIVE, "notes.txt", package::DESCRIPTION].map(str::to_owned);
        assert_eq!(lacking("v0.2.0", &both), None);
        let said = lacking("v0.2.0", &both[..1]).unwrap();
        assert!(
            said.starts_with(
                "optional: its newest release, v0.2.0, doesn't have mozaic-extension.json."
            ),
            "{said}"
        );
        let said = lacking("v0.2.0", &both[1..]).unwrap();
        assert!(
            said.contains("doesn't have mozaic-extension.tar.gz."),
            "{said}"
        );
        let said = lacking("v0.2.0", &[]).unwrap();
        assert!(
            said.contains("doesn't have mozaic-extension.tar.gz or mozaic-extension.json."),
            "{said}"
        );
        for said in [said, no_release()] {
            assert!(said.starts_with("optional: "), "{said}");
            assert!(said.contains("`mozaic ext pack`"), "{said}");
            assert!(said.contains("without git or Rust"), "{said}");
        }
    }

    fn advised(facts: &Facts, script: &str) -> (Option<String>, String) {
        let tools = tempfile::tempdir().unwrap();
        let gh = stand_in(tools.path(), script);
        (advice(&gh, facts), asked(tools.path()))
    }

    #[test]
    fn the_newest_releases_files_are_asked_for_only_when_there_is_one() {
        let mut facts = ready();
        assert_eq!(
            advised(&facts, "exit 1\n"),
            (Some(no_release()), String::new())
        );
        facts.newest = Newest::Tagged("v0.2.0".to_owned());
        let files = |names: &[&str]| {
            let assets: Vec<Value> = names.iter().map(|name| json!({"name": name})).collect();
            format!("echo '{}'\n", json!({"assets": assets}))
        };
        assert_eq!(
            advised(&facts, &files(&[package::ARCHIVE, package::DESCRIPTION])),
            (
                None,
                "release view v0.2.0 --repo me/pr-board --json assets\n".to_owned()
            )
        );
        assert_eq!(
            advised(&facts, &files(&[package::ARCHIVE])).0,
            lacking("v0.2.0", &[package::ARCHIVE.to_owned()])
        );
        assert_eq!(advised(&facts, &files(&[])).0, lacking("v0.2.0", &[]));
    }

    #[test]
    fn no_answer_from_github_or_a_repository_others_cant_see_gets_no_advice() {
        let mut facts = ready();
        facts.newest = Newest::Tagged("v0.2.0".to_owned());
        for script in ["exit 1\n", "echo nonsense\n", "echo '{}'\n"] {
            assert_eq!(advised(&facts, script).0, None, "{script}");
        }
        facts.newest = Newest::Unknown;
        assert_eq!(advised(&facts, "exit 1\n"), (None, String::new()));
        for newest in [Newest::NoRelease, Newest::Tagged("v0.2.0".to_owned())] {
            facts.newest = newest;
            for visibility in [Some("PRIVATE"), None] {
                facts.visibility = visibility.map(str::to_owned);
                assert_eq!(advised(&facts, "exit 1\n"), (None, String::new()));
            }
        }
    }

    #[test]
    fn a_release_never_changes_what_counts_as_ready() {
        for newest in [
            Newest::Unknown,
            Newest::NoRelease,
            Newest::Tagged("v0.2.0".to_owned()),
        ] {
            let mut facts = ready();
            facts.newest = newest;
            assert!(missing(&facts).is_empty());
            facts.description = String::new();
            assert_eq!(needs(&facts), ["description"]);
        }
    }

    #[test]
    fn the_check_prints_needs_and_then_advice_without_a_need() {
        let mut facts = ready();
        facts.description = String::new();
        let tools = tempfile::tempdir().unwrap();
        let gh = stand_in(tools.path(), "exit 1\n");
        let lines: Vec<Value> = checked(&gh, &facts)
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["need"], "description");
        assert_eq!(lines[1], json!({"advice": "release", "said": no_release()}));
        facts = ready();
        facts.newest = Newest::Unknown;
        assert!(checked(&gh, &facts).is_empty());
    }

    #[test]
    fn a_theme_with_nothing_to_compile_is_advised_too() {
        let tools = tempfile::tempdir().unwrap();
        let gh = stand_in(
            tools.path(),
            "echo '{\"visibility\":\"PUBLIC\",\"latestRelease\":null}'\n",
        );
        let theme = tempfile::tempdir().unwrap();
        for args in [
            &["init", "--quiet"][..],
            &["remote", "add", "origin", "https://github.com/me/dusk"],
        ] {
            git::run_outside_hooks(theme.path(), args).unwrap();
        }
        std::fs::write(theme.path().join("mozaic.toml"), "[[theme]]\n").unwrap();
        assert_eq!(advice(&gh, &gather(&gh, theme.path())), Some(no_release()));
    }
}
