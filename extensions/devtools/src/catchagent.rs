use serde_json::Value;

pub const SCRIPT: &str = "PATH=\"$7:$PATH\"; export PATH; exec claude -p --strict-mcp-config --disable-slash-commands --no-session-persistence --setting-sources \"\" --settings '{\"autoMemoryEnabled\":false}' --permission-mode acceptEdits --tools \"$1\" --allowedTools \"$2\" --disallowedTools \"$3\" --max-turns \"$4\" --output-format json --system-prompt \"$5\" --model \"$6\" < \"$0\"";

pub const TOOLS: &str = "Read,Edit,Write,Glob,Grep,Bash";

pub const ALLOWED: &str = "Read,Edit,Write,Glob,Grep,Bash(git status:*),Bash(git diff:*),Bash(git log:*),Bash(git show:*),Bash(git add:*),Bash(git commit:*),Bash(git merge --continue:*),Bash(git rm:*),Bash(mozaic build:*),Bash(mozaic test:*),Bash(cargo test:*),Bash(cargo check:*)";

pub const DENIED: &str = "Bash(git push:*),Bash(git remote:*),Bash(git fetch:*),Bash(git pull:*),Bash(git clone:*),Bash(git config:*),Bash(git branch:*),Bash(git worktree:*),Bash(git reset:*),Bash(git rebase:*),Bash(gh:*),Bash(curl:*),Bash(wget:*),Bash(ssh:*),WebFetch,WebSearch";

pub const TURNS: &str = "60";

pub const SYSTEM: &str = "You are bringing a person's copy of one of Mozaic's extensions up to date with a newer shipped version. You work only in the current folder, a git worktree on a branch made for this. Never push, and never change git's remotes, configuration, other branches, or any folder outside this one. Your final answer is the summary and nothing else.";

pub const CATCHING_UP: &str = "This folder is a copy of Mozaic's {name} extension that I changed. Mozaic now ships a newer {name}, on the `shipped` branch. {state}\n\nThe aim: my changes keep doing what they did, and Mozaic's update is in too. Resolve every conflict that way; when you can't tell what one of my changes meant, keep mine and say so. Then run `mozaic test` and fix what the merge broke, changing as little as you can. When it is done, commit everything on this branch with a message that says what changed (`git commit`, with no amend and no other branch). Don't push.\n\nYour whole final answer is at most three short lines, in plain words: what you changed to make my work and Mozaic's update fit, whether `mozaic test` passed, and anything I should check.";

pub const REPAIRING: &str = "This folder is my extension {name}. Mozaic was just updated, and now its build fails:\n\n{problems}\n\nThe aim: it builds again and does what it did. Mozaic's shared code is what changed, so change this extension to fit it, as little as you can, and don't change what it does. Then run `mozaic build` and `mozaic test` and fix what they report. When it is done, commit everything on this branch with a message that says what changed (`git commit`, with no amend and no other branch). Don't push.\n\nYour whole final answer is at most three short lines, in plain words: what you changed, whether `mozaic test` passed, and anything I should check.";

pub const PROBLEMS_SHOWN: usize = 5;

pub const CONFLICTED: &str = "`git merge shipped` is already started here and stopped on conflicts: `git status` lists them.";
pub const FAILING: &str =
    "`git merge shipped` is already done here and committed, but `mozaic test` fails after it.";

pub fn prompt(name: &str, conflicted: bool) -> String {
    CATCHING_UP
        .replace("{name}", name)
        .replace("{state}", if conflicted { CONFLICTED } else { FAILING })
}

pub fn repair_prompt(name: &str, problems: &[String]) -> String {
    let listed: Vec<String> = problems
        .iter()
        .take(PROBLEMS_SHOWN)
        .map(|problem| format!("- {problem}"))
        .collect();
    REPAIRING
        .replace("{name}", name)
        .replace("{problems}", &listed.join("\n"))
}

pub fn arguments(prompt_file: &str, model: &str, bin: &str) -> Vec<String> {
    [
        "-c",
        SCRIPT,
        prompt_file,
        TOOLS,
        ALLOWED,
        DENIED,
        TURNS,
        SYSTEM,
        model,
        bin,
    ]
    .iter()
    .map(|argument| (*argument).to_owned())
    .collect()
}

pub fn answer(output: &str) -> Result<String, String> {
    let said: Value = serde_json::from_str(output.trim())
        .map_err(|_| "Claude's answer wasn't JSON".to_owned())?;
    let text = said["result"].as_str().unwrap_or_default().trim();
    if said["is_error"].as_bool().unwrap_or(false) {
        return Err(format!("Claude stopped: {text}"));
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};

    use super::*;

    #[test]
    fn the_prompt_names_the_extension_and_where_the_merge_stands() {
        let conflicted = prompt("git", true);
        assert!(conflicted.contains("Mozaic's git extension"));
        assert!(conflicted.contains("stopped on conflicts"));
        assert!(!conflicted.contains("{name}") && !conflicted.contains("{state}"));
        assert!(prompt("git", false).contains("`mozaic test` fails"));
        for each in [&conflicted, &prompt("git", false)] {
            assert!(each.contains("keep mine"));
            assert!(each.contains("Don't push"));
            assert!(each.contains("three short lines"));
        }
    }

    #[test]
    fn the_repair_prompt_lists_the_first_problems_and_keeps_the_same_rules() {
        let problems: Vec<String> = (1..=7).map(|at| format!("error {at}")).collect();
        let text = repair_prompt("queue", &problems);
        assert!(text.contains("my extension queue"));
        assert!(text.contains("- error 1\n- error 2"));
        assert!(text.contains("- error 5") && !text.contains("error 6"));
        assert!(!text.contains("{name}") && !text.contains("{problems}"));
        assert!(text.contains("Don't push") && text.contains("three short lines"));
    }

    #[test]
    fn the_answer_is_the_result_text_unless_claude_stopped_on_an_error() {
        let said =
            serde_json::json!({"is_error": false, "result": " Fixed two files.\nTests pass. "});
        assert_eq!(
            answer(&said.to_string()).unwrap(),
            "Fixed two files.\nTests pass."
        );
        let failed = serde_json::json!({"is_error": true, "result": "Not signed in"});
        assert!(
            answer(&failed.to_string())
                .unwrap_err()
                .contains("Not signed in")
        );
        assert!(answer("not json").unwrap_err().contains("wasn't JSON"));
    }

    #[test]
    fn the_run_gets_only_the_listed_tools_and_keeps_the_prompt_on_stdin() {
        let folder = tempfile::tempdir().unwrap();
        let bin = folder.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let fake = bin.join("claude");
        std::fs::write(
            &fake,
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$FAKE_ARGS\"\ncat > \"$FAKE_STDIN\"\nprintf '%s' '{\"is_error\":false,\"result\":\"done\"}'\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let prompt_file = folder.path().join("prompt.txt");
        std::fs::write(&prompt_file, "the whole prompt\nover two lines").unwrap();
        let output = Command::new("/bin/sh")
            .args(arguments(
                prompt_file.to_str().unwrap(),
                "sonnet",
                "/mozaic/bin",
            ))
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("FAKE_ARGS", folder.path().join("args"))
            .env("FAKE_STDIN", folder.path().join("stdin"))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            answer(&String::from_utf8_lossy(&output.stdout)).unwrap(),
            "done"
        );
        assert_eq!(
            std::fs::read_to_string(folder.path().join("stdin")).unwrap(),
            "the whole prompt\nover two lines"
        );
        let seen = std::fs::read_to_string(folder.path().join("args")).unwrap();
        let seen: Vec<&str> = seen.lines().collect();
        for flag in [
            "-p",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--setting-sources",
            "--settings",
            "--permission-mode",
            "--tools",
            "--allowedTools",
            "--disallowedTools",
            "--max-turns",
            "--output-format",
            "--system-prompt",
            "--model",
        ] {
            assert!(seen.contains(&flag), "{flag} in {seen:?}");
        }
        let after = |flag: &str| seen[seen.iter().position(|each| *each == flag).unwrap() + 1];
        assert_eq!(after("--tools"), TOOLS);
        assert_eq!(after("--allowedTools"), ALLOWED);
        assert_eq!(after("--disallowedTools"), DENIED);
        assert_eq!(after("--setting-sources"), "");
        assert_eq!(after("--permission-mode"), "acceptEdits");
        assert_eq!(after("--max-turns"), TURNS);
        assert_eq!(after("--model"), "sonnet");
        assert!(!seen.iter().any(|each| each.contains("the whole prompt")));
        assert!(!seen.contains(&"--bare") && !seen.contains(&"--dangerously-skip-permissions"));
    }

    #[test]
    fn nothing_that_pushes_or_reaches_out_is_allowed_and_each_is_denied() {
        for risky in [
            "git push",
            "git remote",
            "git fetch",
            "git config",
            "gh",
            "curl",
        ] {
            assert!(!ALLOWED.contains(&format!("Bash({risky}")), "{risky}");
            assert!(DENIED.contains(&format!("Bash({risky}:*)")), "{risky}");
        }
        assert!(!ALLOWED.contains("Bash(git:*)") && !ALLOWED.contains("Bash(*"));
        assert!(!TOOLS.contains("Web"));
        for needed in ["mozaic build", "mozaic test", "git commit", "git status"] {
            assert!(ALLOWED.contains(&format!("Bash({needed}:*)")), "{needed}");
        }
    }
}
