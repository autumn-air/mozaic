use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use mozaicd::Paths;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::git;

const STATE_FILE: &str = ".git/mozaic-catch-up.json";
const BRANCH_PREFIX: &str = "catch-up/";
const TIP_LENGTH: usize = 12;
const SUMMARY_LINES: usize = 3;
const MERGER: [&str; 4] = [
    "-c",
    "user.name=Mozaic",
    "-c",
    "user.email=mozaic@localhost",
];

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct State {
    pub tip: String,
    pub branch: String,
    pub base: String,
    pub her_branch: String,
    pub worktree: PathBuf,
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    match args {
        [name, flag] if flag == "--start" => start(&paths, name),
        [name, flag] if flag == "--test" => test(&paths, name),
        [name, flag] if flag == "--land" => land(&paths, name).map(printed),
        [name, flag] if flag == "--ready" => ready(&paths, name).map(printed),
        [name, flag] if flag == "--show" => show(&paths, name),
        [name, flag] if flag == "--close" => close(&paths, name).map(printed),
        [name, flag] if flag == "--drop" => drop_it(&paths, name).map(printed),
        _ => Err(crate::USAGE.to_owned()),
    }
}

fn printed(said: String) -> ExitCode {
    println!("{said}");
    ExitCode::SUCCESS
}

fn copy_of(paths: &Paths, name: &str) -> Result<PathBuf, String> {
    let copy = paths.your_extensions().join(name);
    crate::offer::shipped(&copy, name)?;
    Ok(copy)
}

fn state_path(copy: &Path) -> PathBuf {
    copy.join(STATE_FILE)
}

pub fn read_state(copy: &Path) -> Result<Option<State>, String> {
    let path = state_path(copy);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn waiting(copy: &Path, name: &str) -> Result<State, String> {
    read_state(copy)?.ok_or_else(|| format!("no catch-up of {name} is waiting"))
}

fn write_state(copy: &Path, state: &State) -> Result<(), String> {
    let path = state_path(copy);
    let text = serde_json::to_string(state).map_err(|error| error.to_string())?;
    std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
}

fn branch_for(tip: &str) -> String {
    format!("{BRANCH_PREFIX}{}", &tip[..tip.len().min(TIP_LENGTH)])
}

fn is_ancestor(copy: &Path, older: &str, newer: &str) -> bool {
    git::run(copy, &["merge-base", "--is-ancestor", older, newer]).is_ok()
}

fn conflicted(worktree: &Path) -> bool {
    git::run(worktree, &["diff", "--name-only", "--diff-filter=U"])
        .is_ok_and(|files| !files.is_empty())
}

fn merge_in(worktree: &Path) -> Result<bool, String> {
    let merged = git::run(
        worktree,
        &[&MERGER[..], &["merge", "--no-edit", crate::shipped::BRANCH]].concat(),
    );
    match merged {
        Ok(_) => Ok(true),
        Err(_) if conflicted(worktree) => Ok(false),
        Err(reason) => Err(reason),
    }
}

fn start(paths: &Paths, name: &str) -> Result<ExitCode, String> {
    let copy = copy_of(paths, name)?;
    if read_state(&copy)?.is_some() {
        return Err(format!(
            "a catch-up of {name} is already under way: run mozaic ext catch-up {name} --drop first"
        ));
    }
    crate::shipped::take_in(paths, &copy, name)?;
    let tip = git::run(&copy, &["rev-parse", crate::shipped::BRANCH])?;
    let base = git::run(&copy, &["rev-parse", "HEAD"])?;
    if is_ancestor(&copy, &tip, &base) {
        println!("{}", json!({"state": "current", "tip": tip}));
        return Ok(ExitCode::SUCCESS);
    }
    let her_branch = git::run(&copy, &["symbolic-ref", "--short", "HEAD"]).map_err(|_| {
        format!(
            "your copy of {name} isn't on a branch, so Mozaic can't tell where to land an update"
        )
    })?;
    let state = State {
        branch: branch_for(&tip),
        worktree: paths.cache.join("catch-up").join(name),
        tip,
        base,
        her_branch,
    };
    let worktree = state.worktree.display().to_string();
    git::run(&copy, &["worktree", "prune"])?;
    git::run(
        &copy,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            &state.branch,
            &worktree,
            &state.base,
        ],
    )?;
    write_state(&copy, &state)?;
    let merged = merge_in(&state.worktree).inspect_err(|_| {
        drop(drop_it(paths, name));
    })?;
    println!(
        "{}",
        json!({
            "state": if merged { "merged" } else { "conflict" },
            "tip": state.tip,
            "branch": state.branch,
            "worktree": worktree,
        })
    );
    Ok(ExitCode::SUCCESS)
}

pub fn summary_of(output: &str) -> String {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines[lines.len().saturating_sub(SUMMARY_LINES)..].join("\n")
}

fn test(paths: &Paths, name: &str) -> Result<ExitCode, String> {
    let copy = copy_of(paths, name)?;
    let state = waiting(&copy, name)?;
    let exe = std::env::current_exe().map_err(|error| format!("finding mozaic: {error}"))?;
    let output = Command::new(exe)
        .arg("test")
        .arg(&state.worktree)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| crate::doctor::unran("mozaic test", &error))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let passed = output.status.success();
    println!(
        "{}",
        json!({"passed": passed, "summary": summary_of(&text)})
    );
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn holds_both(copy: &Path, state: &State) -> Result<(), String> {
    let fix = git::run(copy, &["rev-parse", "--verify", &state.branch])
        .map_err(|_| format!("the fix on {} is gone", state.branch))?;
    if is_ancestor(copy, &state.base, &fix) && is_ancestor(copy, &state.tip, &fix) {
        Ok(())
    } else {
        Err(format!(
            "{} doesn't hold your branch and Mozaic's update together yet",
            state.branch
        ))
    }
}

fn ready(paths: &Paths, name: &str) -> Result<String, String> {
    let copy = copy_of(paths, name)?;
    let state = waiting(&copy, name)?;
    holds_both(&copy, &state)?;
    if state.worktree.exists() && !git::run(&state.worktree, &["status", "--porcelain"])?.is_empty()
    {
        return Err(format!(
            "the fix on {} has changes that aren't committed",
            state.branch
        ));
    }
    Ok(format!("{} is ready", state.branch))
}

pub fn check_landable(copy: &Path, state: &State) -> Result<(), String> {
    let unsaved = git::run(copy, &["status", "--porcelain"])?;
    if !unsaved.is_empty() {
        return Err("your copy has changes that aren't committed".to_owned());
    }
    let now = git::run(copy, &["symbolic-ref", "--short", "HEAD"]).unwrap_or_default();
    let head = git::run(copy, &["rev-parse", "HEAD"])?;
    if now != state.her_branch || head != state.base {
        return Err(format!(
            "your branch {} moved since the catch-up began",
            state.her_branch
        ));
    }
    holds_both(copy, state)?;
    Ok(())
}

fn land(paths: &Paths, name: &str) -> Result<String, String> {
    let copy = copy_of(paths, name)?;
    let state = waiting(&copy, name)?;
    check_landable(&copy, &state)?;
    git::run(&copy, &["merge", "--ff-only", "--quiet", &state.branch])?;
    drop_it(paths, name)?;
    Ok(format!(
        "landed: your copy of {name} is up to date with Mozaic's update"
    ))
}

fn show(paths: &Paths, name: &str) -> Result<ExitCode, String> {
    let copy = copy_of(paths, name)?;
    let state = waiting(&copy, name)?;
    let range = format!("{}..{}", state.base, state.branch);
    let changes = git::output(&copy, &["diff", &range], &[])?;
    std::io::Write::write_all(&mut std::io::stdout(), &changes)
        .map_err(|error| format!("printing the changes: {error}"))?;
    Ok(ExitCode::SUCCESS)
}

fn remove_worktree(copy: &Path, state: &State) {
    let worktree = state.worktree.display().to_string();
    drop(git::run(
        copy,
        &["worktree", "remove", "--force", &worktree],
    ));
    drop(git::run(copy, &["worktree", "prune"]));
}

fn close(paths: &Paths, name: &str) -> Result<String, String> {
    let copy = copy_of(paths, name)?;
    let state = waiting(&copy, name)?;
    remove_worktree(&copy, &state);
    Ok(format!("closed the worktree, keeping {}", state.branch))
}

fn drop_it(paths: &Paths, name: &str) -> Result<String, String> {
    let copy = copy_of(paths, name)?;
    let Some(state) = read_state(&copy)? else {
        return Ok(format!("no catch-up of {name} was waiting"));
    };
    remove_worktree(&copy, &state);
    if state.branch.starts_with(BRANCH_PREFIX) {
        drop(git::run(&copy, &["branch", "-D", "--quiet", &state.branch]));
    }
    drop(std::fs::remove_file(state_path(&copy)));
    Ok(format!("dropped the catch-up of {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_git(folder: &Path, args: &[&str]) -> String {
        let all = [
            &["-c", "user.name=Sam", "-c", "user.email=sam@example.com"][..],
            args,
        ]
        .concat();
        git::run(folder, &all).unwrap()
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        paths: Paths,
        copy: PathBuf,
        source: PathBuf,
    }

    fn write(folder: &Path, file: &str, text: &str) {
        std::fs::write(folder.join(file), text).unwrap();
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let paths = Paths::under(&root, &root.join("repo"));
        let source = paths.sdk.join("extensions/git");
        std::fs::create_dir_all(&source).unwrap();
        write(&source, "mozaic.toml", "x = 1\n");
        write(&source, "lib.txt", "one\ntwo\nthree\nfour\nfive\n");
        let copy = paths.your_extensions().join("git");
        std::fs::create_dir_all(&copy).unwrap();
        crate::scaffold::copy_tree(&source, &copy, &str::to_owned).unwrap();
        crate::scaffold::seed(&copy, "guide", "Shipped git").unwrap();
        crate::shipped::start(&copy).unwrap();
        Fixture {
            _dir: dir,
            paths,
            copy,
            source,
        }
    }

    fn state_of(fixture: &Fixture) -> State {
        read_state(&fixture.copy).unwrap().unwrap()
    }

    fn mozaic_updates(fixture: &Fixture, file: &str, text: &str) {
        write(&fixture.source, file, text);
    }

    fn you_change(fixture: &Fixture, file: &str, text: &str) {
        write(&fixture.copy, file, text);
        run_git(&fixture.copy, &["add", "--all"]);
        run_git(&fixture.copy, &["commit", "--quiet", "-m", "Mine"]);
    }

    #[test]
    fn the_branch_is_named_for_the_start_of_the_shipped_tip() {
        assert_eq!(branch_for("0123456789abcdef0123"), "catch-up/0123456789ab");
        assert_eq!(branch_for("abc"), "catch-up/abc");
    }

    #[test]
    fn the_tests_summary_is_the_last_three_lines() {
        assert_eq!(summary_of("a\n\nb\nc\nd\n"), "b\nc\nd");
        assert_eq!(summary_of(""), "");
    }

    #[test]
    fn a_copy_that_is_current_has_nothing_to_catch_up_on() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nfive\nsix\n");
        start(&fixture.paths, "git").unwrap();
        assert!(!state_path(&fixture.copy).exists());
    }

    #[test]
    fn a_clean_merge_is_made_on_its_own_branch_and_lands_on_yours_when_nothing_moved() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "ONE\ntwo\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        start(&fixture.paths, "git").unwrap();
        let state = state_of(&fixture);
        assert!(state.worktree.join("lib.txt").is_file());
        assert_eq!(
            std::fs::read_to_string(state.worktree.join("lib.txt")).unwrap(),
            "ONE\ntwo\nthree\nfour\nFIVE\n"
        );
        let mine = run_git(&fixture.copy, &["rev-parse", "HEAD"]);
        assert_eq!(mine, state.base);
        land(&fixture.paths, "git").unwrap();
        assert_eq!(
            std::fs::read_to_string(fixture.copy.join("lib.txt")).unwrap(),
            "ONE\ntwo\nthree\nfour\nFIVE\n"
        );
        assert_eq!(run_git(&fixture.copy, &["status", "--porcelain"]), "");
        assert!(read_state(&fixture.copy).unwrap().is_none());
        assert!(!state.worktree.exists());
        assert!(run_git(&fixture.copy, &["branch", "--list", "catch-up/*"]).is_empty());
    }

    #[test]
    fn a_conflict_is_left_in_the_worktree_and_never_lands_until_it_is_committed() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "one\nmine\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntheirs\nthree\nfour\nfive\n");
        start(&fixture.paths, "git").unwrap();
        let state = state_of(&fixture);
        assert!(conflicted(&state.worktree));
        let refused = land(&fixture.paths, "git").unwrap_err();
        assert!(refused.contains("doesn't hold your branch and Mozaic's update"));
        assert_eq!(
            std::fs::read_to_string(fixture.copy.join("lib.txt")).unwrap(),
            "one\nmine\nthree\nfour\nfive\n"
        );
        write(
            &state.worktree,
            "lib.txt",
            "one\nmine and theirs\nthree\nfour\nfive\n",
        );
        run_git(&state.worktree, &["add", "--all"]);
        assert!(ready(&fixture.paths, "git").is_err());
        run_git(&state.worktree, &["commit", "--quiet", "--no-edit"]);
        assert!(ready(&fixture.paths, "git").is_ok());
        land(&fixture.paths, "git").unwrap();
        assert_eq!(
            std::fs::read_to_string(fixture.copy.join("lib.txt")).unwrap(),
            "one\nmine and theirs\nthree\nfour\nfive\n"
        );
    }

    #[test]
    fn nothing_lands_while_your_folder_has_unsaved_changes() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "ONE\ntwo\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        start(&fixture.paths, "git").unwrap();
        write(
            &fixture.copy,
            "lib.txt",
            "ONE\ntwo\nthree\nfour\nfive\nunsaved\n",
        );
        let refused = land(&fixture.paths, "git").unwrap_err();
        assert!(refused.contains("aren't committed"));
        assert!(state_path(&fixture.copy).exists());
        assert_eq!(
            std::fs::read_to_string(fixture.copy.join("lib.txt")).unwrap(),
            "ONE\ntwo\nthree\nfour\nfive\nunsaved\n"
        );
    }

    #[test]
    fn nothing_lands_when_your_branch_moved_since_the_catch_up_began() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "ONE\ntwo\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        start(&fixture.paths, "git").unwrap();
        let before = run_git(&fixture.copy, &["rev-parse", "HEAD"]);
        you_change(&fixture, "other.txt", "new\n");
        let refused = land(&fixture.paths, "git").unwrap_err();
        assert!(refused.contains("moved since the catch-up began"));
        assert_ne!(run_git(&fixture.copy, &["rev-parse", "HEAD"]), before);
        assert!(fixture.copy.join("other.txt").is_file());
    }

    #[test]
    fn dropping_removes_the_worktree_the_branch_and_the_record_and_leaves_your_branch() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "ONE\ntwo\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        start(&fixture.paths, "git").unwrap();
        let state = state_of(&fixture);
        let mine = run_git(&fixture.copy, &["rev-parse", "HEAD"]);
        drop_it(&fixture.paths, "git").unwrap();
        assert!(!state.worktree.exists());
        assert!(read_state(&fixture.copy).unwrap().is_none());
        assert!(run_git(&fixture.copy, &["branch", "--list", "catch-up/*"]).is_empty());
        assert_eq!(run_git(&fixture.copy, &["rev-parse", "HEAD"]), mine);
        assert_eq!(
            drop_it(&fixture.paths, "git").unwrap(),
            "no catch-up of git was waiting"
        );
    }

    #[test]
    fn closing_removes_only_the_worktree_so_the_fix_stays_on_its_branch() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "ONE\ntwo\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        start(&fixture.paths, "git").unwrap();
        let state = state_of(&fixture);
        close(&fixture.paths, "git").unwrap();
        assert!(!state.worktree.exists());
        assert!(read_state(&fixture.copy).unwrap().is_some());
        assert!(!run_git(&fixture.copy, &["branch", "--list", "catch-up/*"]).is_empty());
        land(&fixture.paths, "git").unwrap();
        assert_eq!(
            std::fs::read_to_string(fixture.copy.join("lib.txt")).unwrap(),
            "ONE\ntwo\nthree\nfour\nFIVE\n"
        );
    }

    #[test]
    fn a_second_start_is_refused_until_the_first_is_dropped() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "ONE\ntwo\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        start(&fixture.paths, "git").unwrap();
        let refused = start(&fixture.paths, "git").unwrap_err();
        assert!(refused.contains("already under way"));
    }

    #[test]
    fn showing_prints_what_the_fix_changes_since_your_branch() {
        let fixture = fixture();
        you_change(&fixture, "lib.txt", "ONE\ntwo\nthree\nfour\nfive\n");
        mozaic_updates(&fixture, "lib.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        start(&fixture.paths, "git").unwrap();
        let state = state_of(&fixture);
        let range = format!("{}..{}", state.base, state.branch);
        let diff = run_git(&fixture.copy, &["diff", &range]);
        assert!(diff.contains("+FIVE"));
        assert!(!diff.contains("+ONE"));
    }
}
