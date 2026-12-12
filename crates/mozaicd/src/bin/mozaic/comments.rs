use std::process::ExitCode;

use mozaicd::Paths;
use serde_json::{Value, json};

use crate::git;
use crate::offer::gh_output;

const OFFERED: &str = "mozaic.offered";
const REVIEW_HEADING: &str = "## Review";
const NEEDS_REPLY: &str = "usage: mozaic ext reply <name> --to <id> --body-file <file> [--store]";

pub struct PullHead {
    pub branch: String,
    pub clone_url: String,
    pub body: String,
}

pub fn read(gh: &str, url: &str) -> Result<Value, String> {
    let (repo, number) = split_url(url)?;
    let viewed = gh_json(gh, &["pr", "view", url, "--json", "url,reviews,comments"])?;
    let path = format!("repos/{repo}/pulls/{number}/comments");
    let said = gh_output(gh, &["api", "--paginate", &path])?;
    Ok(gather(&viewed, &pages(&said)?))
}

fn gh_json(gh: &str, args: &[&str]) -> Result<Value, String> {
    let said = gh_output(gh, args)?;
    serde_json::from_str(&said)
        .map_err(|error| format!("reading gh {}: {error}", args[..2].join(" ")))
}

pub fn pages(said: &str) -> Result<Vec<Value>, String> {
    let mut all = Vec::new();
    for page in serde_json::Deserializer::from_str(said).into_iter::<Value>() {
        match page.map_err(|error| format!("reading gh api: {error}"))? {
            Value::Array(items) => all.extend(items),
            other => all.push(other),
        }
    }
    Ok(all)
}

pub fn gather(viewed: &Value, inline: &[Value]) -> Value {
    let each = |key: &str| viewed[key].as_array().map_or(&[][..], Vec::as_slice);
    let reviews: Vec<Value> = each("reviews")
        .iter()
        .map(|review| {
            json!({
                "author": review["author"]["login"],
                "state": review["state"],
                "body": review["body"],
            })
        })
        .collect();
    let comments: Vec<Value> = each("comments")
        .iter()
        .map(|comment| {
            json!({
                "id": comment["id"],
                "author": comment["author"]["login"],
                "body": comment["body"],
                "url": comment["url"],
            })
        })
        .collect();
    let inline: Vec<Value> = inline
        .iter()
        .map(|comment| {
            let line = if comment["line"].is_null() {
                &comment["original_line"]
            } else {
                &comment["line"]
            };
            json!({
                "id": comment["id"],
                "author": comment["user"]["login"],
                "path": comment["path"],
                "line": line,
                "body": comment["body"],
                "url": comment["html_url"],
            })
        })
        .collect();
    json!({
        "url": viewed["url"],
        "reviews": reviews,
        "comments": comments,
        "inline": inline,
    })
}

pub fn split_url(url: &str) -> Result<(String, String), String> {
    let bad =
        || format!("{url} isn't a pull request address like https://github.com/owner/repo/pull/12");
    let path = url
        .split_once("github.com/")
        .map(|(_, path)| path)
        .ok_or_else(bad)?;
    match path.trim_end_matches('/').split('/').collect::<Vec<_>>()[..] {
        [owner, repo, "pull", number, ..] if number.chars().all(|c| c.is_ascii_digit()) => {
            Ok((format!("{owner}/{repo}"), number.to_owned()))
        }
        _ => Err(bad()),
    }
}

pub fn pull_head(gh: &str, url: &str) -> Result<PullHead, String> {
    let viewed = gh_json(
        gh,
        &[
            "pr",
            "view",
            url,
            "--json",
            "headRefName,headRepository,headRepositoryOwner,body",
        ],
    )?;
    head_of(&viewed, url)
}

pub fn head_of(viewed: &Value, url: &str) -> Result<PullHead, String> {
    let field = |value: &Value| value.as_str().map(str::to_owned);
    let (branch, repo, owner) = (
        field(&viewed["headRefName"]),
        field(&viewed["headRepository"]["name"]),
        field(&viewed["headRepositoryOwner"]["login"]),
    );
    match (branch, repo, owner) {
        (Some(branch), Some(repo), Some(owner)) => Ok(PullHead {
            branch,
            clone_url: format!("https://github.com/{owner}/{repo}.git"),
            body: field(&viewed["body"]).unwrap_or_default(),
        }),
        _ => Err(format!(
            "{url} has no branch to update, because the repository it came from is gone"
        )),
    }
}

pub fn with_review(body: &str, section: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let is_heading = |line: &&str| line.trim_end() == REVIEW_HEADING;
    let Some(start) = lines.iter().position(is_heading) else {
        return format!("{}\n\n{section}", body.trim_end());
    };
    let end = lines[start + 1..]
        .iter()
        .position(|line| line.starts_with("## "))
        .map_or(lines.len(), |next| start + 1 + next);
    let before = lines[..start].join("\n");
    let after = lines[end..].join("\n");
    [before.trim_end(), section, after.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn edit_body(gh: &str, url: &str, body: &str) -> Result<(), String> {
    let file = tempfile::NamedTempFile::new().map_err(|error| format!("a body file: {error}"))?;
    std::fs::write(file.path(), body).map_err(|error| format!("a body file: {error}"))?;
    let path = file.path().display().to_string();
    gh_output(gh, &["pr", "edit", url, "--body-file", &path]).map(drop)
}

pub fn reply(args: &[String]) -> Result<ExitCode, String> {
    let store = args.iter().any(|arg| arg == "--store");
    let args: Vec<String> = args
        .iter()
        .filter(|arg| *arg != "--store")
        .cloned()
        .collect();
    let [name, to_flag, to, file_flag, file] = &args[..] else {
        return Err(NEEDS_REPLY.to_owned());
    };
    if to_flag != "--to" || file_flag != "--body-file" {
        return Err(NEEDS_REPLY.to_owned());
    }
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let copy = paths.your_extensions().join(name);
    let (key, hasnt) = if store {
        (
            crate::store::LISTED,
            format!("{name} hasn't been listed in the store"),
        )
    } else {
        (
            OFFERED,
            format!("your copy of {name} hasn't been offered upstream"),
        )
    };
    let url = git::run(&copy, &["config", "--get", key]).map_err(|_| hasnt)?;
    let said = reply_with("gh", &url, to, file)?;
    println!("{said}");
    Ok(ExitCode::SUCCESS)
}

pub fn reply_args(url: &str, to: &str, file: &str) -> Result<Vec<String>, String> {
    let words = |args: &[&str]| args.iter().map(|arg| (*arg).to_owned()).collect();
    if to.chars().all(|c| c.is_ascii_digit()) && !to.is_empty() {
        let (repo, number) = split_url(url)?;
        let path = format!("repos/{repo}/pulls/{number}/comments/{to}/replies");
        let body = format!("body=@{file}");
        Ok(words(&[
            "api",
            "--method",
            "POST",
            &path,
            "-F",
            &body,
            "--jq",
            ".html_url",
        ]))
    } else {
        Ok(words(&["pr", "comment", url, "--body-file", file]))
    }
}

pub fn reply_with(gh: &str, url: &str, to: &str, file: &str) -> Result<String, String> {
    if !std::path::Path::new(file).is_file() {
        return Err(format!("{file}: no such file"));
    }
    let args = reply_args(url, to, file)?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = gh_output(gh, &args)?;
    Ok(said.lines().last().unwrap_or(url).to_owned())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use serde_json::json;

    use super::{
        edit_body, gather, head_of, pages, read, reply_args, reply_with, split_url, with_review,
    };

    const URL: &str = "https://github.com/autumn-air/mozaic/pull/12";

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

    fn logged(folder: &Path) -> String {
        std::fs::read_to_string(folder.join("log")).unwrap()
    }

    #[test]
    fn gh_s_reviews_comments_and_inline_comments_read_as_one_json() {
        let viewed = json!({
            "url": URL,
            "reviews": [{"author": {"login": "maintainer"}, "state": "CHANGES_REQUESTED", "body": "Two things", "id": "R1"}],
            "comments": [{"id": "IC_1", "author": {"login": "maintainer"}, "body": "Thanks", "url": "https://github.com/x#issuecomment-1"}],
        });
        let inline = [
            json!({"id": 7, "user": {"login": "maintainer"}, "path": "mozaic.toml", "line": 72, "body": "Why?", "html_url": "https://github.com/x#r7"}),
            json!({"id": 8, "user": {"login": "maintainer"}, "path": "src/a.rs", "line": null, "original_line": 3, "body": "Old", "html_url": "u"}),
        ];
        assert_eq!(
            gather(&viewed, &inline),
            json!({
                "url": URL,
                "reviews": [{"author": "maintainer", "state": "CHANGES_REQUESTED", "body": "Two things"}],
                "comments": [{"id": "IC_1", "author": "maintainer", "body": "Thanks", "url": "https://github.com/x#issuecomment-1"}],
                "inline": [
                    {"id": 7, "author": "maintainer", "path": "mozaic.toml", "line": 72, "body": "Why?", "url": "https://github.com/x#r7"},
                    {"id": 8, "author": "maintainer", "path": "src/a.rs", "line": 3, "body": "Old", "url": "u"},
                ],
            })
        );
        assert_eq!(gather(&json!({}), &[])["reviews"], json!([]));
    }

    #[test]
    fn paginated_pages_of_inline_comments_join_into_one_list() {
        assert_eq!(
            pages("[{\"id\":1}][{\"id\":2}]").unwrap(),
            vec![json!({"id": 1}), json!({"id": 2})]
        );
        assert_eq!(pages("[[{\"id\":1}],[{\"id\":2}]]").unwrap().len(), 2);
        assert!(pages("").unwrap().is_empty());
        assert!(pages("nope").is_err());
    }

    #[test]
    fn offered_comments_asks_gh_for_the_review_comments_of_the_same_pull_request() {
        let folder = tempfile::tempdir().unwrap();
        let gh = stand_in(
            folder.path(),
            "case \"$1\" in\npr) echo '{\"url\":\"u\",\"reviews\":[],\"comments\":[]}';;\napi) echo '[{\"id\":7,\"user\":{\"login\":\"m\"},\"path\":\"p\",\"line\":1,\"body\":\"b\",\"html_url\":\"h\"}]';;\nesac\n",
        );
        let read = read(&gh, URL).unwrap();
        assert_eq!(read["inline"][0]["id"], 7);
        let log = logged(folder.path());
        assert!(log.contains(&format!("pr view {URL} --json url,reviews,comments")));
        assert!(log.contains("api --paginate repos/autumn-air/mozaic/pulls/12/comments"));
    }

    #[test]
    fn the_repository_and_number_come_from_the_pull_request_address() {
        assert_eq!(
            split_url(URL).unwrap(),
            ("autumn-air/mozaic".to_owned(), "12".to_owned())
        );
        assert_eq!(
            split_url("https://github.com/a/b/pull/3/files").unwrap(),
            ("a/b".to_owned(), "3".to_owned())
        );
        assert!(split_url("https://github.com/a/b/issues/3").is_err());
        assert!(split_url("elsewhere").is_err());
    }

    #[test]
    fn the_branch_and_repository_to_update_come_from_the_pull_request() {
        let viewed = json!({
            "headRefName": "offer/git-170",
            "headRepository": {"name": "mozaic"},
            "headRepositoryOwner": {"login": "someone"},
            "body": "Offered",
        });
        let head = head_of(&viewed, URL).unwrap();
        assert_eq!(head.branch, "offer/git-170");
        assert_eq!(head.clone_url, "https://github.com/someone/mozaic.git");
        assert_eq!(head.body, "Offered");
        assert!(head_of(&json!({"headRefName": "x", "headRepository": null}), URL).is_err());
    }

    #[test]
    fn a_new_review_replaces_only_the_review_section_of_the_description() {
        let section = "## Review\n\nReviewed: new\n\nAll fine";
        let old = "Offered from Mozaic.\n\n- a change\n\n## Review\n\nReviewed: old\n\n### Found\n- nothing\n\n## Notes\n\nKeep me";
        assert_eq!(
            with_review(old, section),
            "Offered from Mozaic.\n\n- a change\n\n## Review\n\nReviewed: new\n\nAll fine\n\n## Notes\n\nKeep me"
        );
        assert_eq!(
            with_review("Offered\n\n## Review\n\nReviewed: old\n\nx", section),
            "Offered\n\n## Review\n\nReviewed: new\n\nAll fine"
        );
        assert_eq!(
            with_review("Offered", section),
            "Offered\n\n## Review\n\nReviewed: new\n\nAll fine"
        );
    }

    #[test]
    fn the_description_is_sent_back_through_a_body_file() {
        let folder = tempfile::tempdir().unwrap();
        let gh = stand_in(folder.path(), "cp \"$5\" \"$(dirname \"$0\")/sent\"\n");
        edit_body(&gh, URL, "the body").unwrap();
        assert!(logged(folder.path()).starts_with(&format!("pr edit {URL} --body-file ")));
        assert_eq!(
            std::fs::read_to_string(folder.path().join("sent")).unwrap(),
            "the body"
        );
    }

    #[test]
    fn a_reply_to_an_inline_comment_goes_to_its_thread_and_anything_else_comments_on_the_pull_request()
     {
        let inline = reply_args(URL, "77", "r.md").unwrap();
        assert_eq!(
            inline,
            [
                "api",
                "--method",
                "POST",
                "repos/autumn-air/mozaic/pulls/12/comments/77/replies",
                "-F",
                "body=@r.md",
                "--jq",
                ".html_url"
            ]
        );
        assert_eq!(
            reply_args(URL, "IC_kwDO", "r.md").unwrap(),
            ["pr", "comment", URL, "--body-file", "r.md"]
        );

        let folder = tempfile::tempdir().unwrap();
        let gh = stand_in(folder.path(), "echo https://github.com/x#posted\n");
        let file = folder.path().join("reply.md");
        std::fs::write(&file, "Done").unwrap();
        let file = file.display().to_string();
        assert_eq!(
            reply_with(&gh, URL, "77", &file).unwrap(),
            "https://github.com/x#posted"
        );
        reply_with(&gh, URL, "IC_kwDO", &file).unwrap();
        let log = logged(folder.path());
        assert!(
            log.contains("api --method POST repos/autumn-air/mozaic/pulls/12/comments/77/replies")
        );
        assert!(log.contains(&format!("pr comment {URL} --body-file {file}")));
        assert!(reply_with(&gh, URL, "77", "/nonexistent/x").is_err());
    }
}
