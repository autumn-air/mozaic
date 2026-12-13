use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use mozaic_ui::{Item, Placing, Quiet};

use crate::mozaic_git::{
    CurrentBranchReply, CurrentRepoReply, DefaultBranchSeen, Fold, Repo, RepoSeen, Upcasters,
};

const DEFAULTS: [&str; 2] = ["main", "master"];

#[derive(Default, Serialize, Deserialize)]
pub struct Repos {
    repo: Option<Repo>,
    #[serde(default)]
    default_branch: Option<String>,
}

impl Repos {
    fn on_default(&self, repo: &Repo) -> bool {
        match &self.default_branch {
            Some(name) => repo.branch == *name,
            None => DEFAULTS.contains(&repo.branch.as_str()),
        }
    }
}

fn plural(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn in_words(repo: &Repo) -> Option<String> {
    let parts: Vec<String> = [
        (repo.ahead > 0).then(|| format!("{} to push", plural(repo.ahead, "commit", "commits"))),
        (repo.behind > 0).then(|| format!("{} to pull", repo.behind)),
        (repo.changed > 0).then(|| plural(repo.changed, "file changed", "files changed")),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn hover_of(repo: &Repo) -> String {
    match in_words(repo) {
        Some(words) => format!("{words}\n{}", repo.root),
        None => repo.root.clone(),
    }
}

impl Fold for Repos {
    fn repo_seen(&mut self, event: Event<RepoSeen>) -> Result<(), String> {
        self.repo = event.payload.repo;
        Ok(())
    }

    fn default_branch_seen(&mut self, event: Event<DefaultBranchSeen>) -> Result<(), String> {
        self.default_branch = event.payload.name;
        Ok(())
    }

    fn current_repo(&self) -> CurrentRepoReply {
        self.repo.clone()
    }

    fn current_branch(&self) -> CurrentBranchReply {
        let repo = self.repo.as_ref()?;
        let state: Vec<String> = [
            (repo.ahead > 0).then(|| format!("↑{}", repo.ahead)),
            (repo.behind > 0).then(|| format!("↓{}", repo.behind)),
            (repo.changed > 0).then(|| format!("{} changed", repo.changed)),
        ]
        .into_iter()
        .flatten()
        .collect();
        Some(Item {
            text: format!("⎇ {}", repo.branch),
            detail: (!state.is_empty()).then(|| state.join(" · ")),
            tone: None,
            menu: Vec::new(),
            more: Some("branch-menu".to_owned()),
            popover: None,
            placing: Some(Placing {
                quiet: (self.on_default(repo) && repo.changed == 0).then_some(Quiet::MenuOnly),
                section: Some("Branch".to_owned()),
                inline: false,
                hover: Some(hover_of(repo)),
            }),
        })
    }
}

impl Upcasters for Repos {}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(branch: &str, changed: u32) -> Repo {
        Repo {
            root: "/repo".into(),
            branch: branch.into(),
            ahead: 0,
            behind: 0,
            changed,
        }
    }

    fn quiet(repos: &Repos) -> Option<Quiet> {
        repos.current_branch().unwrap().placing.unwrap().quiet
    }

    #[test]
    fn pointing_at_the_branch_says_in_words_what_the_arrows_and_count_mean() {
        let mut ahead = repo("feature", 3);
        ahead.ahead = 2;
        ahead.behind = 1;
        let repos = Repos {
            repo: Some(ahead),
            default_branch: None,
        };
        let item = repos.current_branch().unwrap();
        assert_eq!(item.detail.as_deref(), Some("↑2 · ↓1 · 3 changed"));
        assert_eq!(
            item.placing.unwrap().hover.as_deref(),
            Some("2 commits to push, 1 to pull, 3 files changed\n/repo")
        );
        let clean = Repos {
            repo: Some(repo("feature", 0)),
            default_branch: None,
        };
        assert_eq!(
            clean
                .current_branch()
                .unwrap()
                .placing
                .unwrap()
                .hover
                .as_deref(),
            Some("/repo")
        );
    }

    #[test]
    fn the_branch_stays_out_of_the_row_only_on_the_default_branch_with_nothing_changed() {
        let mut repos = Repos {
            repo: Some(repo("main", 0)),
            default_branch: None,
        };
        assert_eq!(quiet(&repos), Some(Quiet::MenuOnly));
        repos.repo = Some(repo("main", 2));
        assert_eq!(quiet(&repos), None);
        repos.repo = Some(repo("feature", 0));
        assert_eq!(quiet(&repos), None);
        repos.default_branch = Some("develop".into());
        repos.repo = Some(repo("develop", 0));
        assert_eq!(quiet(&repos), Some(Quiet::MenuOnly));
        repos.repo = Some(repo("main", 0));
        assert_eq!(quiet(&repos), None);
    }
}
