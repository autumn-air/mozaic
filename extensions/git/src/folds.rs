use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use mozaic_ui::{Action, AskAction, Asked, Block, Item, Placing, Quiet};

use crate::mozaic_git::{
    CurrentBranchReply, CurrentRepoReply, DefaultBranchSeen, FileSeen, FileState, FileStatusReply,
    FileToolsReply, Fold, PACKAGE, Repo, RepoSeen, Upcasters,
};

const DEFAULTS: [&str; 2] = ["main", "master"];

#[derive(Default, Serialize, Deserialize)]
pub struct Repos {
    repo: Option<Repo>,
    #[serde(default)]
    default_branch: Option<String>,
    #[serde(default)]
    file: Option<FileState>,
}

fn add() -> Block {
    Block::Action(Action {
        label: "Add".to_owned(),
        request: format!("{PACKAGE}/stage-file"),
        payload: "{}".to_owned(),
        strm: None,
        confirm: None,
    })
}

fn commit() -> Block {
    Block::Ask(AskAction {
        label: "Commit…".to_owned(),
        asked: Asked {
            request: format!("{PACKAGE}/commit-file"),
            payload: "{}".to_owned(),
            field: "message".to_owned(),
            placeholder: "Commit message".to_owned(),
        },
        strm: None,
    })
}

impl Repos {
    fn on_default(&self, repo: &Repo) -> bool {
        match &self.default_branch {
            Some(name) => repo.branch == *name,
            None => DEFAULTS.contains(&repo.branch.as_str()),
        }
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

    fn file_seen(&mut self, event: Event<FileSeen>) -> Result<(), String> {
        self.file = event.payload.state;
        Ok(())
    }

    fn file_status(&self) -> FileStatusReply {
        self.file.clone()
    }

    fn file_tools(&self) -> FileToolsReply {
        let Some(state) = &self.file else {
            return Vec::new();
        };
        [state.unstaged.then(add), state.staged.then(commit)]
            .into_iter()
            .flatten()
            .collect()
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
            placing: Some(Placing {
                quiet: (self.on_default(repo) && repo.changed == 0).then_some(Quiet::MenuOnly),
                section: Some("Branch".to_owned()),
                inline: false,
                hover: Some(repo.root.clone()),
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

    fn tools(unstaged: bool, staged: bool) -> Vec<String> {
        let repos = Repos {
            file: Some(FileState { unstaged, staged }),
            ..Repos::default()
        };
        repos
            .file_tools()
            .into_iter()
            .map(|block| match block {
                Block::Action(action) => format!("{} {}", action.label, action.request),
                Block::Ask(ask) => format!("{} {}", ask.label, ask.asked.request),
                _ => "another block".to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_file_offers_add_while_it_has_changes_not_added_and_commit_once_some_are() {
        assert!(Repos::default().file_tools().is_empty());
        assert!(tools(false, false).is_empty());
        assert_eq!(tools(true, false), ["Add mozaic:git/stage-file"]);
        assert_eq!(tools(false, true), ["Commit… mozaic:git/commit-file"]);
        assert_eq!(
            tools(true, true),
            [
                "Add mozaic:git/stage-file",
                "Commit… mozaic:git/commit-file"
            ]
        );
    }

    #[test]
    fn the_branch_stays_out_of_the_row_only_on_the_default_branch_with_nothing_changed() {
        let mut repos = Repos {
            repo: Some(repo("main", 0)),
            ..Repos::default()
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
