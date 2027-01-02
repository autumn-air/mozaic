use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use mozaicd::Paths;

use crate::comments;
use crate::git;
use crate::upstream;

const MAIN: &str = "main";
pub const MAIN_REF: &str = "refs/remotes/origin/main";
const SHIPPED: &str = "Shipped ";
const FROM: &str = " at ";
const OFFERED: &str = "mozaic.offered";
const UPDATED: &str = "mozaic.updated";
const NEEDS_REVIEW: &str = "offering needs a review of your change: mozaic ext offer <name> --review <file> [--title <title>] [--update]. Make a PR… in Extensions asks your agent to write one";

pub struct Shipped {
    pub base: String,
    revision: Option<String>,
}

struct Asked<'a> {
    name: &'a str,
    title: Option<&'a str>,
    review: &'a str,
    update: bool,
}

fn asked(args: &[String]) -> Option<Asked<'_>> {
    let (name, mut rest) = args.split_first()?;
    let (mut title, mut review, mut update) = (None, None, false);
    while let Some((flag, after)) = rest.split_first() {
        rest = match (flag.as_str(), after) {
            ("--title", [value, after @ ..]) => {
                title = Some(value.as_str());
                after
            }
            ("--review", [value, after @ ..]) => {
                review = Some(value.as_str());
                after
            }
            ("--update", after) => {
                update = true;
                after
            }
            _ => return None,
        };
    }
    Some(Asked {
        name,
        title,
        review: review?,
        update,
    })
}

struct Staged {
    copy: PathBuf,
    clone: PathBuf,
    repo: String,
    title: String,
    described: String,
}

fn stage(name: &str, title: Option<&str>, branch: &str) -> Result<Staged, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    let shipped = shipped(&copy, name)?;
    let changes = changes(&copy, &shipped.base, &["--binary"])?;
    if changes.is_empty() {
        return Err(format!(
            "you haven't changed {name} since you customized it, so there's nothing to offer"
        ));
    }
    let configured = upstream::configured();
    let repo = upstream::repo(configured.as_deref());
    let clone = clone(&paths, &upstream::clone_url(configured.as_deref()))?;
    let base = base(&clone, shipped.revision.as_deref());
    if let (MAIN_REF, Some(revision)) = (base, &shipped.revision) {
        eprintln!("{}", missing_revision(revision));
    }
    git::run(&clone, &["checkout", "--quiet", "-B", branch, base])?;
    apply(&clone, name, &changes).map_err(|reason| match (base, &shipped.revision) {
        (MAIN_REF, Some(_)) => format!(
            "{reason}. They were tried on today's main because GitHub doesn't have the version your copy started from: ask your agent to make the change again in a fresh copy of today's {name}, then offer that"
        ),
        _ => reason,
    })?;
    let title = title.map_or_else(|| first_line(&copy, &shipped.base, name), str::to_owned);
    let described = body(&copy, &shipped.base, name);
    git::run(
        &clone,
        &["add", "--all", "--", &format!("extensions/{name}")],
    )?;
    Ok(Staged {
        copy,
        clone,
        repo,
        title,
        described,
    })
}

pub fn offer(args: &[String]) -> Result<ExitCode, String> {
    let Some(Asked {
        name,
        title,
        review,
        update,
    }) = asked(args)
    else {
        return Err(NEEDS_REVIEW.to_owned());
    };
    let review = read_review(review)?;
    let branch = format!("offer/{name}-{}", stamp());
    if update {
        return update_offer(name, title, &review, &branch);
    }
    let Staged {
        copy,
        clone,
        repo,
        title,
        described,
        ..
    } = stage(name, title, &branch)?;
    let route = route("gh", &repo)?;
    git::run(
        &clone,
        &[
            "commit",
            "--quiet",
            "--message",
            &title,
            "--message",
            &described,
        ],
    )?;
    let head = git::run(&clone, &["rev-parse", "HEAD"])?;
    let full = format!("{described}\n\n{}", review_section(&review, &head));
    let head_ref = push(&clone, &branch, &route, &repo)?;
    let url = pull_request(&clone, &repo, &head_ref, &title, &full)?;
    git::run(&copy, &["config", OFFERED, &url])?;
    println!("{url}");
    Ok(ExitCode::SUCCESS)
}

fn update_offer(
    name: &str,
    title: Option<&str>,
    review: &str,
    branch: &str,
) -> Result<ExitCode, String> {
    let title = title.map_or_else(|| format!("Update {name} after review"), str::to_owned);
    let Staged { copy, clone, .. } = stage(name, Some(&title), branch)?;
    let url = git::run(&copy, &["config", "--get", OFFERED])
        .map_err(|_| format!("your copy of {name} hasn't been offered upstream"))?;
    let head = comments::pull_head("gh", &url)?;
    git::run(
        &clone,
        &[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            &head.clone_url,
            &head.branch,
        ],
    )?;
    let tree = git::run(&clone, &["write-tree"])?;
    let parent = git::run(&clone, &["rev-parse", "FETCH_HEAD"])?;
    let commit = git::run(&clone, &["commit-tree", &tree, "-p", &parent, "-m", &title])?;
    push_to(
        &clone,
        &head.clone_url,
        &format!("{commit}:refs/heads/{}", head.branch),
    )?;
    let body = comments::with_review(&head.body, &review_section(review, &commit));
    comments::edit_body("gh", &url, &body)?;
    mark_updated(&copy, &commit)?;
    println!("{url}");
    Ok(ExitCode::SUCCESS)
}

fn mark_updated(copy: &Path, commit: &str) -> Result<(), String> {
    git::run(copy, &["config", UPDATED, commit]).map(|_| ())
}

fn read_review(file: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    let review = clean_review(&text);
    if review.is_empty() {
        return Err(format!("{file} is empty: {NEEDS_REVIEW}"));
    }
    Ok(review)
}

pub fn clean_review(text: &str) -> String {
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let line = line.trim().trim_start_matches('#').trim();
            !line.eq_ignore_ascii_case("review") && !line.starts_with("Reviewed:")
        })
        .collect();
    kept.join("\n").trim().to_owned()
}

pub fn review_section(review: &str, head: &str) -> String {
    format!("## Review\n\nReviewed: {head}\n\n{review}")
}

fn missing_revision(revision: &str) -> String {
    let short: String = revision.chars().take(7).collect();
    format!(
        "GitHub doesn't have {short}, the version your copy started from (copies made before Mozaic went public started from a version only the private archive has), so your changes are being put on top of today's main instead"
    )
}

pub enum Route {
    Direct,
    Fork,
}

fn can_push(viewed: &serde_json::Value) -> bool {
    matches!(
        viewed["viewerPermission"].as_str(),
        Some("ADMIN" | "MAINTAIN" | "WRITE")
    )
}

pub fn gh_output(gh: &str, args: &[&str]) -> Result<String, String> {
    let what = format!("gh {}", args.join(" "));
    let output = Command::new(gh)
        .args(args)
        .output()
        .map_err(|error| crate::doctor::unran(&what, &error))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!(
            "{what}: {}. Sign in with `gh auth login` if gh isn't",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub fn route(gh: &str, repo: &str) -> Result<Route, String> {
    let said = gh_output(gh, &["repo", "view", repo, "--json", "viewerPermission"])?;
    let viewed: serde_json::Value =
        serde_json::from_str(&said).map_err(|error| format!("reading gh repo view: {error}"))?;
    Ok(if can_push(&viewed) {
        Route::Direct
    } else {
        Route::Fork
    })
}

fn fork_url(gh: &str, repo: &str) -> Result<(String, String), String> {
    gh_output(
        gh,
        &["repo", "fork", repo, "--clone=false", "--remote=false"],
    )?;
    let login = gh_output(gh, &["api", "user", "--jq", ".login"])?;
    let name = repo.rsplit('/').next().unwrap_or(repo);
    Ok((format!("https://github.com/{login}/{name}.git"), login))
}

fn push_to(clone: &Path, to: &str, refspec: &str) -> Result<(), String> {
    let helper = "credential.https://github.com.helper";
    let signed = format!("{helper}=!gh auth git-credential");
    let cleared = format!("{helper}=");
    git::run(
        clone,
        &[
            "-c", &cleared, "-c", &signed, "push", "--quiet", to, refspec,
        ],
    )
    .map(drop)
}

pub fn push(clone: &Path, branch: &str, route: &Route, repo: &str) -> Result<String, String> {
    match route {
        Route::Direct => {
            push_to(clone, "origin", branch)?;
            Ok(branch.to_owned())
        }
        Route::Fork => {
            let (url, login) = fork_url("gh", repo)?;
            push_to(clone, &url, branch)?;
            Ok(format!("{login}:{branch}"))
        }
    }
}

pub fn offered(args: &[String]) -> Result<ExitCode, String> {
    let (name, rest) = args.split_first().ok_or_else(|| crate::USAGE.to_owned())?;
    let (mut given, mut wants_comments, mut key) = (None, false, OFFERED);
    let mut rest = rest;
    while let Some((flag, after)) = rest.split_first() {
        rest = match (flag.as_str(), after) {
            ("--url", [url, after @ ..]) => {
                given = Some(url.clone());
                after
            }
            ("--comments", after) => {
                wants_comments = true;
                after
            }
            ("--store", after) => {
                key = crate::store::LISTED;
                after
            }
            _ => return Err(crate::USAGE.to_owned()),
        };
    }
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    let url = match given {
        Some(url) => url,
        None => git::run(&copy, &["config", "--get", key]).map_err(|_| {
            if key == OFFERED {
                format!("your copy of {name} hasn't been offered upstream")
            } else {
                format!("{name} hasn't been listed in the store")
            }
        })?,
    };
    if wants_comments {
        println!("{}", comments::read("gh", &url)?);
        return Ok(ExitCode::SUCCESS);
    }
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
            "{} isn't a copy Mozaic made of one of its extensions, so Mozaic doesn't know where it started",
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

pub fn clone(paths: &Paths, url: &str) -> Result<PathBuf, String> {
    let clone = paths.cache.join("upstream");
    if clone.join(".git").is_dir() {
        git::run(&clone, &["remote", "set-url", "origin", url])?;
        git::run(&clone, &["reset", "--quiet", "--hard"])?;
        git::run(&clone, &["clean", "--quiet", "-fd"])?;
    } else {
        std::fs::create_dir_all(&paths.cache)
            .map_err(|error| format!("{}: {error}", paths.cache.display()))?;
        let into = clone.display().to_string();
        git::run(
            &paths.cache,
            &[
                "clone", "--quiet", "--depth", "1", "--branch", MAIN, url, &into,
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
    let offered =
        format!("Offered from Mozaic: a change to the {name} extension, made in your copy of it.");
    [offered, commits]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn pull_request(
    clone: &Path,
    repo: &str,
    head: &str,
    title: &str,
    body: &str,
) -> Result<String, String> {
    let output = Command::new("gh")
        .current_dir(clone)
        .args(["pr", "create", "--repo", repo, "--head", head])
        .args(["--base", MAIN, "--title", title, "--body", body])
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

    use super::{UPDATED, can_push, clean_review, mark_updated, review_section, status};

    #[test]
    fn an_update_leaves_the_commit_it_pushed_in_the_copys_git_config() {
        let copy = tempfile::tempdir().unwrap();
        crate::git::run(copy.path(), &["init", "--quiet"]).unwrap();
        mark_updated(copy.path(), "abc123").unwrap();
        let said = crate::git::run(copy.path(), &["config", "--get", UPDATED]).unwrap();
        assert_eq!(said, "abc123");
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

    #[test]
    fn only_an_account_that_can_write_to_the_repo_pushes_there_and_everyone_else_forks() {
        let permission = |name: &str| can_push(&json!({"viewerPermission": name}));
        assert!(permission("ADMIN") && permission("MAINTAIN") && permission("WRITE"));
        assert!(!permission("READ") && !permission("TRIAGE"));
        assert!(!can_push(&json!({})));
    }

    #[test]
    fn the_review_in_a_pull_request_names_the_commit_it_was_offered_as() {
        let head = "0123456789abcdef0123456789abcdef01234567";
        let written = "## Review\n\nReviewed: abc\n\n### Found\n- nothing\n\n### Checked\n- `mozaic test`: passed\n";
        assert_eq!(
            review_section(&clean_review(written), head),
            format!(
                "## Review\n\nReviewed: {head}\n\n### Found\n- nothing\n\n### Checked\n- `mozaic test`: passed"
            )
        );
        assert_eq!(clean_review("  \n## review\n\n"), "");
    }
}
