use crate::mozaic_git::{Branch, BranchChanged, FileState, Repo};

pub fn repo(root: &str, status: &str) -> Option<Repo> {
    let root = root.trim();
    if root.is_empty() {
        return None;
    }
    let mut repo = Repo {
        root: root.to_owned(),
        branch: String::new(),
        ahead: 0,
        behind: 0,
        changed: 0,
    };
    for line in status.lines() {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            head.clone_into(&mut repo.branch);
        } else if let Some(counts) = line.strip_prefix("# branch.ab ") {
            let mut counts = counts.split_whitespace();
            let count = |text: Option<&str>| {
                text.map(|text| text.trim_start_matches(['+', '-']))
                    .and_then(|text| text.parse().ok())
                    .unwrap_or(0)
            };
            repo.ahead = count(counts.next());
            repo.behind = count(counts.next());
        } else if !line.starts_with('#') && !line.trim().is_empty() {
            repo.changed += 1;
        }
    }
    Some(repo)
}

pub fn folder_of(path: &str) -> String {
    match path.rsplit_once('/') {
        Some(("", _)) | None => "/".to_owned(),
        Some((folder, _)) => folder.to_owned(),
    }
}

const REFS: [&str; 3] = ["refs", "worktrees", "reftable"];

pub fn holds_what_git_shows(common: &str, changed: &str) -> bool {
    let Some(inside) = changed.strip_prefix(common) else {
        return false;
    };
    inside.is_empty()
        || inside
            .strip_prefix('/')
            .and_then(|inside| inside.split('/').next())
            .is_some_and(|first| REFS.contains(&first))
}

pub fn file_state(status: &str) -> FileState {
    let mut marks = status.lines().next().unwrap_or_default().chars();
    let (index, tree) = (marks.next().unwrap_or(' '), marks.next().unwrap_or(' '));
    FileState {
        unstaged: tree != ' ',
        staged: index != ' ' && index != '?',
    }
}

pub fn default_branch(head: &str) -> Option<String> {
    let name = head
        .trim()
        .split_once('/')
        .map_or(head.trim(), |(_, name)| name);
    (!name.is_empty()).then(|| name.to_owned())
}

pub fn branches(listed: &str) -> Vec<Branch> {
    listed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (name, head) = line.split_once('\t').unwrap_or((line, ""));
            Branch {
                name: name.trim().to_owned(),
                current: head.trim() == "*",
            }
        })
        .collect()
}

pub fn checked_out(reflog: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for line in reflog.lines() {
        let Some(rest) = line.trim().strip_prefix("checkout: moving from ") else {
            continue;
        };
        let Some((_, to)) = rest.rsplit_once(" to ") else {
            continue;
        };
        let to = to.trim();
        if !to.is_empty() && !seen.iter().any(|known| known == to) {
            seen.push(to.to_owned());
        }
    }
    seen
}

pub fn by_checkout(mut branches: Vec<Branch>, checked_out: &[String]) -> Vec<Branch> {
    let rank = |branch: &Branch| {
        checked_out
            .iter()
            .position(|name| *name == branch.name)
            .unwrap_or(usize::MAX)
    };
    branches.sort_by_key(rank);
    branches
}

pub fn switched(known: Option<&Repo>, now: Option<&Repo>) -> Option<BranchChanged> {
    let (known, now) = (known?, now?);
    (known.root == now.root && known.branch != now.branch).then(|| BranchChanged {
        root: now.root.clone(),
        previous: known.branch.clone(),
        current: now.branch.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_asked_about_from_the_folder_holding_it() {
        assert_eq!(folder_of("/repo/src/lib.rs"), "/repo/src");
        assert_eq!(folder_of("/lib.rs"), "/");
        assert_eq!(folder_of("lib.rs"), "/");
    }

    #[test]
    fn only_refs_and_the_git_folder_itself_say_something_changed() {
        let holds = |changed| holds_what_git_shows("/repo/.git", changed);
        assert!(holds("/repo/.git"));
        assert!(holds("/repo/.git/refs/heads"));
        assert!(holds("/repo/.git/refs/remotes/origin"));
        assert!(holds("/repo/.git/worktrees/side"));
        assert!(!holds("/repo/.git/objects/ab"));
        assert!(!holds("/repo/.git/logs/refs/heads"));
        assert!(!holds("/repo/.git-other"));
        assert!(!holds("/elsewhere"));
    }

    #[test]
    fn a_branch_changes_only_when_the_same_repo_names_another_branch() {
        let at = |root: &str, branch: &str| Repo {
            root: root.into(),
            branch: branch.into(),
            ahead: 0,
            behind: 0,
            changed: 0,
        };
        let main = at("/repo", "main");
        let switched_to = switched(Some(&main), Some(&at("/repo", "notes"))).unwrap();
        assert_eq!(
            (
                switched_to.root.as_str(),
                switched_to.previous.as_str(),
                switched_to.current.as_str()
            ),
            ("/repo", "main", "notes")
        );
        assert!(switched(Some(&main), Some(&main)).is_none());
        assert!(switched(Some(&main), Some(&at("/other", "notes"))).is_none());
        assert!(switched(None, Some(&main)).is_none());
        assert!(switched(Some(&main), None).is_none());
    }

    #[test]
    fn a_status_reads_as_the_branch_how_far_it_is_and_what_changed() {
        let status = "# branch.oid 1a2b\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b src/app.rs\n? notes.md\n";
        let seen = repo("/repo\n", status).unwrap();
        assert_eq!(
            (
                seen.root.as_str(),
                seen.branch.as_str(),
                seen.ahead,
                seen.behind,
                seen.changed
            ),
            ("/repo", "main", 2, 1, 2)
        );
        assert_eq!(repo("", status), None);
        let clean = repo("/repo", "# branch.head (detached)\n").unwrap();
        assert_eq!(
            (clean.branch.as_str(), clean.ahead, clean.changed),
            ("(detached)", 0, 0)
        );
    }

    #[test]
    fn a_files_status_says_what_is_added_and_what_is_not() {
        let seen = |status| {
            let state = file_state(status);
            (state.unstaged, state.staged)
        };
        assert_eq!(seen(""), (false, false));
        assert_eq!(seen(" M src/app.rs\n"), (true, false));
        assert_eq!(seen("M  src/app.rs\n"), (false, true));
        assert_eq!(seen("MM src/app.rs\n"), (true, true));
        assert_eq!(seen("A  notes.md\n"), (false, true));
        assert_eq!(seen("?? notes.md\n"), (true, false));
    }

    #[test]
    fn the_default_branch_is_what_the_remotes_head_names() {
        assert_eq!(default_branch("origin/main\n").as_deref(), Some("main"));
        assert_eq!(
            default_branch("origin/release/1\n").as_deref(),
            Some("release/1")
        );
        assert_eq!(default_branch(""), None);
    }

    #[test]
    fn the_reflog_lists_branches_by_their_latest_checkout_once_each() {
        let reflog = "checkout: moving from main to feature\ncommit: more\ncheckout: moving from notes to main\ncheckout: moving from main to notes\ncheckout: moving from feature to main\n";
        assert_eq!(checked_out(reflog), ["feature", "main", "notes"]);
    }

    #[test]
    fn branches_never_checked_out_keep_their_order_after_those_that_were() {
        let branch = |name: &str| Branch {
            name: name.into(),
            current: false,
        };
        let sorted = by_checkout(
            vec![branch("a"), branch("b"), branch("c"), branch("d")],
            &["c".to_owned(), "b".to_owned()],
        );
        let names: Vec<&str> = sorted.iter().map(|branch| branch.name.as_str()).collect();
        assert_eq!(names, ["c", "b", "a", "d"]);
    }

    #[test]
    fn branches_mark_the_current_one() {
        let listed = branches("main\t*\n123-write-checks\t \n");
        assert_eq!(
            listed
                .iter()
                .map(|branch| (branch.name.as_str(), branch.current))
                .collect::<Vec<_>>(),
            [("main", true), ("123-write-checks", false)]
        );
    }
}
