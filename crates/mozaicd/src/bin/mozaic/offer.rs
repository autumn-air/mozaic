use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use mozaicd::Paths;

use crate::git;

const UPSTREAM: &str = "https://github.com/autumn-air/mozaic.git";
const MAIN: &str = "main";
const MAIN_REF: &str = "refs/remotes/origin/main";
const SHIPPED: &str = "Shipped ";
const FROM: &str = " at ";
const OFFERED: &str = "mozaic.offered";

pub struct Shipped {
    pub base: String,
    revision: Option<String>,
}

pub fn offer(args: &[String]) -> Result<ExitCode, String> {
    let (name, title) = match args {
        [name] => (name.as_str(), None),
        [name, flag, title] if flag == "--title" => (name.as_str(), Some(title.clone())),
        _ => return Err(crate::USAGE.to_owned()),
    };
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    let shipped = shipped(&copy, name)?;
    let changes = changes(&copy, &shipped.base, &["--binary"])?;
    if changes.is_empty() {
        return Err(format!(
            "you haven't changed {name} since you customized it, so there's nothing to offer"
        ));
    }
    let clone = upstream(&paths)?;
    let base = base(&clone, shipped.revision.as_deref());
    let branch = format!("offer/{name}-{}", stamp());
    git::run(&clone, &["checkout", "--quiet", "-B", &branch, base])?;
    apply(&clone, name, &changes).map_err(|reason| match (base, &shipped.revision) {
        (MAIN_REF, Some(revision)) => format!(
            "{reason}. Your copy started from {revision}, which upstream doesn't have, so it was tried on upstream's main"
        ),
        _ => reason,
    })?;
    let title = title.unwrap_or_else(|| first_line(&copy, &shipped.base, name));
    let body = body(&copy, &shipped.base, name);
    git::run(
        &clone,
        &["add", "--all", "--", &format!("extensions/{name}")],
    )?;
    git::run(
        &clone,
        &["commit", "--quiet", "--message", &title, "--message", &body],
    )?;
    git::run(&clone, &["push", "--quiet", "origin", &branch])?;
    let url = pull_request(&clone, &branch, &title, &body)?;
    git::run(&copy, &["config", OFFERED, &url])?;
    println!("{url}");
    Ok(ExitCode::SUCCESS)
}

pub fn offered(args: &[String]) -> Result<ExitCode, String> {
    let (name, given) = match args {
        [name] => (name.as_str(), None),
        [name, flag, url] if flag == "--url" => (name.as_str(), Some(url.clone())),
        _ => return Err(crate::USAGE.to_owned()),
    };
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    let url = match given {
        Some(url) => url,
        None => git::run(&copy, &["config", "--get", OFFERED])
            .map_err(|_| format!("your copy of {name} hasn't been offered upstream"))?,
    };
    let output = Command::new("gh")
        .args([
            "pr",
            "view",
            &url,
            "--json",
            "url,title,state,isDraft,reviewDecision",
        ])
        .output()
        .map_err(|error| crate::doctor::unran("gh pr view", &error))?;
    if !output.status.success() {
        return Err(format!(
            "gh pr view: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let viewed: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("reading gh pr view: {error}"))?;
    println!("{}", status(&viewed));
    Ok(ExitCode::SUCCESS)
}

pub fn status(viewed: &serde_json::Value) -> serde_json::Value {
    let state = match (viewed["state"].as_str(), viewed["isDraft"].as_bool()) {
        (Some("MERGED"), _) => "merged",
        (Some("CLOSED"), _) => "closed",
        (_, Some(true)) => "draft",
        _ => "open",
    };
    let review = match viewed["reviewDecision"].as_str() {
        Some("APPROVED") => "approved",
        Some("CHANGES_REQUESTED") => "changesRequested",
        Some("REVIEW_REQUIRED") => "waiting",
        _ => "none",
    };
    serde_json::json!({
        "url": viewed["url"],
        "title": viewed["title"],
        "state": state,
        "review": review,
    })
}

pub fn shipped(copy: &Path, name: &str) -> Result<Shipped, String> {
    let made = || {
        format!(
            "{} wasn't made by Customize…, so Mozaic doesn't know what was shipped",
            copy.display()
        )
    };
    let roots = git::run(copy, &["rev-list", "--max-parents=0", "HEAD"]).map_err(|_| made())?;
    let root = roots.lines().last().ok_or_else(made)?.to_owned();
    let base = git::run(copy, &["merge-base", "HEAD", crate::shipped::BRANCH]).unwrap_or(root);
    let message = git::run(copy, &["log", "-1", "--format=%B", &base])?;
    if !message.starts_with(&format!("{SHIPPED}{name}")) {
        return Err(made());
    }
    let revision = message
        .lines()
        .last()
        .and_then(|line| line.rsplit_once(FROM))
        .map(|(_, revision)| revision.trim().to_owned());
    Ok(Shipped { base, revision })
}

pub fn changes(copy: &Path, base: &str, options: &[&str]) -> Result<Vec<u8>, String> {
    let index = copy.join(".git/mozaic-offer-index");
    let env = [("GIT_INDEX_FILE", index.as_path())];
    let diff = [&["diff", "--cached"], options, &[base]].concat();
    let diffed = git::output(copy, &["read-tree", "HEAD"], &env)
        .and_then(|_| git::output(copy, &["add", "--all"], &env))
        .and_then(|_| git::output(copy, &diff, &env));
    drop(std::fs::remove_file(&index));
    diffed
}

fn upstream(paths: &Paths) -> Result<PathBuf, String> {
    let url = std::env::var("MOZAIC_UPSTREAM").unwrap_or_else(|_| UPSTREAM.to_owned());
    let clone = paths.cache.join("upstream");
    if clone.join(".git").is_dir() {
        git::run(&clone, &["remote", "set-url", "origin", &url])?;
        git::run(&clone, &["reset", "--quiet", "--hard"])?;
        git::run(&clone, &["clean", "--quiet", "-fd"])?;
    } else {
        std::fs::create_dir_all(&paths.cache)
            .map_err(|error| format!("{}: {error}", paths.cache.display()))?;
        let into = clone.display().to_string();
        git::run(
            &paths.cache,
            &[
                "clone", "--quiet", "--depth", "1", "--branch", MAIN, &url, &into,
            ],
        )?;
    }
    git::run(
        &clone,
        &[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            "origin",
            &format!("{MAIN}:{MAIN_REF}"),
        ],
    )?;
    Ok(clone)
}

fn base<'a>(clone: &Path, revision: Option<&'a str>) -> &'a str {
    revision
        .filter(|revision| {
            git::run(
                clone,
                &["fetch", "--quiet", "--depth", "1", "origin", revision],
            )
            .is_ok()
        })
        .unwrap_or(MAIN_REF)
}

fn apply(clone: &Path, name: &str, changes: &[u8]) -> Result<(), String> {
    let patch = clone.join(".git/mozaic-offer.patch");
    std::fs::write(&patch, changes).map_err(|error| format!("{}: {error}", patch.display()))?;
    let into = format!("--directory=extensions/{name}");
    let patch_path = patch.display().to_string();
    let applied = git::run(clone, &["apply", "--binary", &into, &patch_path]);
    drop(std::fs::remove_file(&patch));
    applied.map(drop).map_err(|reason| {
        format!("your changes don't apply to upstream's extensions/{name}: {reason}")
    })
}

fn first_line(copy: &Path, base: &str, name: &str) -> String {
    let changed = || format!("Change the {name} extension");
    let range = format!("{base}..HEAD");
    git::run(copy, &["log", "-1", "--no-merges", "--format=%s", &range])
        .ok()
        .filter(|line| !line.is_empty())
        .unwrap_or_else(changed)
}

fn body(copy: &Path, base: &str, name: &str) -> String {
    let commits = git::run(
        copy,
        &[
            "log",
            "--reverse",
            "--no-merges",
            "--format=- %s",
            &format!("{base}..HEAD"),
        ],
    )
    .unwrap_or_default();
    let offered = format!(
        "Offered from Mozaic: a change to the {name} extension, made in its Customize… copy."
    );
    let issues =
        git::run(copy, &["config", "--get-all", crate::feedback::FEEDBACK]).unwrap_or_default();
    [offered, commits, fixes(&issues)]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn fixes(issues: &str) -> String {
    let fixed = |url: &str| {
        let issue = url
            .strip_prefix("https://github.com/")
            .and_then(|path| path.split_once("/issues/"))
            .map(|(repo, number)| format!("{repo}#{number}"));
        format!("Fixes {}", issue.unwrap_or_else(|| url.to_owned()))
    };
    let lines: Vec<String> = issues
        .lines()
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(fixed)
        .collect();
    lines.join("\n")
}

fn pull_request(clone: &Path, branch: &str, title: &str, body: &str) -> Result<String, String> {
    let output = Command::new("gh")
        .current_dir(clone)
        .args([
            "pr", "create", "--head", branch, "--base", MAIN, "--title", title, "--body", body,
        ])
        .output()
        .map_err(|error| crate::doctor::unran("gh pr create", &error))?;
    let said = String::from_utf8_lossy(&output.stdout);
    match said.lines().last() {
        Some(url) if output.status.success() => Ok(url.trim().to_owned()),
        _ => Err(format!(
            "gh pr create: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{fixes, status};

    #[test]
    fn an_offer_fixes_the_feedback_its_copy_was_changed_for() {
        assert_eq!(
            fixes("https://github.com/autumn-air/mozaic/issues/42\nhttps://example.com/7\n"),
            "Fixes autumn-air/mozaic#42\nFixes https://example.com/7"
        );
        assert_eq!(fixes(""), "");
    }

    #[test]
    fn a_pull_requests_state_and_review_read_in_mozaics_words() {
        let read = |state: &str, draft: bool, review: &str| {
            let viewed = json!({"url": "u", "title": "t", "state": state, "isDraft": draft, "reviewDecision": review});
            let said = status(&viewed);
            (said["state"].clone(), said["review"].clone())
        };
        assert_eq!(
            read("OPEN", false, "APPROVED"),
            (json!("open"), json!("approved"))
        );
        assert_eq!(
            read("OPEN", true, "REVIEW_REQUIRED"),
            (json!("draft"), json!("waiting"))
        );
        assert_eq!(
            read("MERGED", false, "APPROVED"),
            (json!("merged"), json!("approved"))
        );
        assert_eq!(read("CLOSED", true, ""), (json!("closed"), json!("none")));
    }
}
