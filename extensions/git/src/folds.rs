use std::collections::BTreeSet;

use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use mozaic_ui::{Action, AskAction, Asked, Block, Item, Placing, Quiet};

use crate::mozaic_git::{
    CheckoutSeen, CurrentBranchReply, CurrentRepoReply, DefaultBranchSeen, FileCheckoutReply,
    FileSeen, FileState, FileStatusReply, FileToolsReply, Fold, FollowedReply, PACKAGE,
    PanelFollowed, PanelUnfollowed, Repo, RepoSeen, Upcasters,
};

const DEFAULTS: [&str; 2] = ["main", "master"];

#[derive(Default, Serialize, Deserialize)]
pub struct Repos {
    repo: Option<Repo>,
    #[serde(default)]
    default_branch: Option<String>,
    #[serde(default)]
    file: Option<FileState>,
    #[serde(default)]
    checkout: Option<Repo>,
    #[serde(default)]
    followed: BTreeSet<String>,
}

fn add() -> Block {
    Block::Action(Action {
        label: "Add".to_owned(),
        request: format!("{PACKAGE}/stage-file"),
        payload: "{}".to_owned(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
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
        emphasis: None,
        open_lines: None,
        open_text: None,
        draft: None,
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

    fn file_seen(&mut self, event: Event<FileSeen>) -> Result<(), String> {
        self.file = event.payload.state;
        Ok(())
    }

    fn checkout_seen(&mut self, event: Event<CheckoutSeen>) -> Result<(), String> {
        self.checkout = event.payload.repo;
        Ok(())
    }

    fn panel_followed(&mut self, event: Event<PanelFollowed>) -> Result<(), String> {
        self.followed.insert(event.payload.panel);
        Ok(())
    }

    fn panel_unfollowed(&mut self, event: Event<PanelUnfollowed>) -> Result<(), String> {
        self.followed.remove(&event.payload.panel);
        Ok(())
    }

    fn file_checkout(&self) -> FileCheckoutReply {
        self.checkout.clone()
    }

    fn followed(&self) -> FollowedReply {
        self.followed.iter().cloned().collect()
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

    fn manifest_table(header: &str) -> String {
        let manifest = include_str!("../mozaic.toml");
        let from = manifest.find(header).expect("the table is in the manifest");
        let rest = &manifest[from + header.len()..];
        rest.split("\n[").next().unwrap_or(rest).to_owned()
    }

    #[test]
    fn the_file_buttons_are_off_until_the_setting_is_turned_on() {
        assert!(!crate::mozaic_git::Settings::defaults().file_buttons);
        let item = manifest_table("[[item]]\nplace = \"mozaic:file/tools\"");
        assert!(item.contains("query = \"file-tools\""));
        assert!(item.contains("shown-while = \"file-buttons\""));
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
    fn pointing_at_the_branch_says_in_words_what_the_arrows_and_count_mean() {
        let mut ahead = repo("feature", 3);
        ahead.ahead = 2;
        ahead.behind = 1;
        let repos = Repos {
            repo: Some(ahead),
            ..Repos::default()
        };
        let item = repos.current_branch().unwrap();
        assert_eq!(item.detail.as_deref(), Some("↑2 · ↓1 · 3 changed"));
        assert_eq!(
            item.placing.unwrap().hover.as_deref(),
            Some("2 commits to push, 1 to pull, 3 files changed\n/repo")
        );
        let clean = Repos {
            repo: Some(repo("feature", 0)),
            ..Repos::default()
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
