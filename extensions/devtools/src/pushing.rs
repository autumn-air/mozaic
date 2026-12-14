use mozaic_reactor::Process;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{CommitsCounted, PushToGithub};
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const HELPER: &str = "credential.https://github.com.helper";
const SHOWN: usize = 5;

fn in_folder(folder: &str, rest: &[&str]) -> Vec<String> {
    ["-C", folder]
        .into_iter()
        .chain(rest.iter().copied())
        .map(str::to_owned)
        .collect()
}

pub fn count_args(folder: &str) -> Vec<String> {
    in_folder(folder, &["rev-list", "--count", "@{u}..HEAD"])
}

pub fn titles_args(folder: &str) -> Vec<String> {
    in_folder(folder, &["log", "--format=%s", "@{u}..HEAD"])
}

pub fn push_args(folder: &str) -> Vec<String> {
    let signed = format!("{HELPER}=!gh auth git-credential");
    let cleared = format!("{HELPER}=");
    in_folder(folder, &["-c", &cleared, "-c", &signed, "push", "--quiet"])
}

pub fn count_in(said: &str) -> Option<u32> {
    said.lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .and_then(|line| line.parse().ok())
}

pub fn pushed_said(titles: &[String]) -> String {
    let count = titles.len();
    let noun = if count == 1 { "commit" } else { "commits" };
    let shown: Vec<&str> = titles.iter().take(SHOWN).map(String::as_str).collect();
    let more = count.saturating_sub(SHOWN);
    let rest = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!(
        "Pushed {count} {noun} to GitHub: {}{rest}",
        shown.join("; ")
    )
}

async fn git(tools: &Tools, args: &[String]) -> mozaic_reactor::Output {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    Process::run(&tools.command("git", &args)).await
}

async fn count_of(tools: &Tools, folder: &str) -> Option<u32> {
    let output = git(tools, &count_args(folder)).await;
    output
        .succeeded()
        .then(|| count_in(&output.text()))
        .flatten()
}

async fn titles_of(tools: &Tools, folder: &str) -> Vec<String> {
    let output = git(tools, &titles_args(folder)).await;
    if !output.succeeded() {
        return Vec::new();
    }
    output
        .text()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

pub async fn counted(tools: &Tools, folder: &str) -> Result<(), String> {
    let Some(yours) = customizing::yours_at(folder)? else {
        return Ok(());
    };
    if yours.changes.is_some() {
        return Ok(());
    }
    let unpushed = count_of(tools, folder).await;
    if yours.unpushed != unpushed {
        let counted = CommitsCounted {
            folder: folder.to_owned(),
            unpushed,
        };
        mozaic_reactor::emit(STREAM, &counted, None)?;
        progress::reported(folder).await;
    }
    Ok(())
}

pub async fn counting(tools: Tools, folder: String) {
    if let Err(reason) = counted(&tools, &folder).await {
        eprintln!("counting the commits of {folder} that aren't on GitHub: {reason}");
    }
}

pub async fn push(tools: Tools, name: String, id: String) {
    customizing::answer::<PushToGithub>(&id, pushed(&tools, &name).await);
}

async fn pushed(tools: &Tools, name: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let yours = customizing::yours_at(&folder)?
        .ok_or_else(|| format!("{name} isn't one of your extensions"))?;
    if yours.changes.is_some() {
        return Err(format!(
            "{name} is your copy of one of Mozaic's extensions: Make a PR… offers its change back"
        ));
    }
    let titles = titles_of(tools, &folder).await;
    if titles.is_empty() {
        counted(tools, &folder).await?;
        return Ok(format!("{name} has nothing to push"));
    }
    let output = git(tools, &push_args(&folder)).await;
    if !output.succeeded() {
        return Err(output.tail(2));
    }
    counted(tools, &folder).await?;
    Ok(pushed_said(&titles))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_are_counted_against_the_branch_it_follows() {
        assert_eq!(
            count_args("/me/queue"),
            ["-C", "/me/queue", "rev-list", "--count", "@{u}..HEAD"]
        );
        assert_eq!(
            titles_args("/me/queue"),
            ["-C", "/me/queue", "log", "--format=%s", "@{u}..HEAD"]
        );
    }

    #[test]
    fn the_count_is_the_last_line_and_nothing_when_it_is_not_a_number() {
        assert_eq!(count_in("2\n"), Some(2));
        assert_eq!(count_in("warning: x\n0\n"), Some(0));
        assert_eq!(count_in("fatal: no upstream configured"), None);
        assert_eq!(count_in(""), None);
    }

    #[test]
    fn pushing_uses_the_github_cli_credential_helper_like_offering_does() {
        let args = push_args("/me/queue");
        assert_eq!(
            args,
            [
                "-C",
                "/me/queue",
                "-c",
                "credential.https://github.com.helper=",
                "-c",
                "credential.https://github.com.helper=!gh auth git-credential",
                "push",
                "--quiet"
            ]
        );
        assert!(!args.iter().any(|arg| arg.contains("force")));
    }

    #[test]
    fn what_was_pushed_names_the_commits_by_title() {
        let titles: Vec<String> = ["Add a board", "Fix the sort"].map(str::to_owned).into();
        assert_eq!(
            pushed_said(&titles),
            "Pushed 2 commits to GitHub: Add a board; Fix the sort"
        );
        assert_eq!(
            pushed_said(&titles[..1]),
            "Pushed 1 commit to GitHub: Add a board"
        );
        let many: Vec<String> = (1..=7).map(|n| format!("c{n}")).collect();
        assert!(pushed_said(&many).ends_with("c1; c2; c3; c4; c5 and 2 more"));
    }
}
