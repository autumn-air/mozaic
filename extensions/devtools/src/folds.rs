use mozaic_wit_json::{Event, U64};
use serde::{Deserialize, Serialize};

use mozaic_ui::{Mark, Tone};

use crate::agent_only::for_the_agent_only;
use crate::deploys::Deploys;
use crate::mozaic_devtools::{
    AskedCommentsReply, BuildFinished, BuildStarted, BuildingReply, CatchUpFinished, CatchUpKept,
    CatchUpStarted, CatchUpState, ChangeReviewed, ChangeWithClaude, ChangesSeen, ClaudeTerminal,
    CommentsSeen, CommitsCounted, CopyKept, CopyReset, CopyRetired, Customized, DeployAskedReply,
    DeployDropped, DeployFailed, DeployForcing, DeployHeld, DeployLanded, DeployLandedSeen,
    ExtensionBuilding, ExtensionBuilt, ExtensionMade, ExtensionTested, FeedbackAdded,
    FeedbackKeyReply, FeedbackOpened, FeedbackReply, FeedbackSent, Fold, FolderGone,
    LastBuildReply, Listed, MarksReply, OfferSuggested, Offered, PullRequestSeen, RepairFinished,
    RepairStarted, RepliesReply, Reply, ReplyDrafted, ReplyPosted, ReplySkipped, SendFeedback,
    ShippedSeen, StartFeedback, StoreChecked, StorePullRequestSeen, StoreSuggested, Upcasters,
    UpdateChecksReply, UpdateMemory, UpdateReply, UpdateStatusReply, UpdatesChecked, UpdatesTold,
    YourExtension, YoursReply, v0_1_0, v0_2_0, v0_3_0, v0_4_0, v0_5_0,
};

#[derive(Default, Serialize, Deserialize)]
pub struct Builds {
    running: Option<String>,
    last: Option<BuildFinished>,
    #[serde(default)]
    yours: Vec<YourExtension>,
    #[serde(default)]
    deploys: Deploys,
    #[serde(default)]
    asked: Vec<CommentsSeen>,
    #[serde(default)]
    replies: Vec<(String, Reply)>,
    #[serde(default)]
    updates_checked: Option<UpdatesChecked>,
    #[serde(default)]
    updates_told: Option<Vec<String>>,
}

impl Builds {
    fn reply_in(&mut self, folder: &str, comment: &str) -> &mut Reply {
        let at = self
            .replies
            .iter()
            .position(|(each, reply)| each == folder && reply.comment == comment);
        let at = at.unwrap_or_else(|| {
            let blank = Reply {
                comment: comment.to_owned(),
                draft: None,
                posted: false,
                skipped: false,
            };
            self.replies.push((folder.to_owned(), blank));
            self.replies.len() - 1
        });
        &mut self.replies[at].1
    }

    fn forget(&mut self, folder: &str) {
        self.yours.retain(|yours| yours.folder != folder);
        self.asked.retain(|seen| seen.folder != folder);
        self.replies.retain(|(each, _)| each != folder);
    }

    fn yours_in(&mut self, folder: &str) -> &mut YourExtension {
        let at = match self.yours.iter().position(|yours| yours.folder == folder) {
            Some(at) => at,
            None => {
                self.yours.push(YourExtension {
                    name: crate::names::folder_name(folder),
                    folder: folder.to_owned(),
                    building: false,
                    last: None,
                    tested: None,
                    offered: None,
                    pull_request: None,
                    changes: None,
                    newer: None,
                    kept_since: None,
                    suggested: None,
                    made: None,
                    reviewed: None,
                    store_suggested: None,
                    ready: None,
                    listed: None,
                    store_pull_request: None,
                    unpushed: None,
                    catch_up: None,
                    repair: None,
                });
                self.yours.len() - 1
            }
        };
        &mut self.yours[at]
    }
}

impl Fold for Builds {
    fn build_started(&mut self, event: Event<BuildStarted>) -> Result<(), String> {
        self.running = Some(event.payload.command);
        Ok(())
    }

    fn build_finished(&mut self, event: Event<BuildFinished>) -> Result<(), String> {
        self.running = None;
        self.last = Some(event.payload);
        Ok(())
    }

    fn customized(&mut self, event: Event<Customized>) -> Result<(), String> {
        let Customized { name, folder } = event.payload;
        let yours = self.yours_in(&folder);
        yours.name = name;
        yours.made = Some(U64(event.ts));
        Ok(())
    }

    fn extension_made(&mut self, event: Event<ExtensionMade>) -> Result<(), String> {
        let ExtensionMade { name, folder } = event.payload;
        let yours = self.yours_in(&folder);
        yours.name = name;
        yours.made = Some(U64(event.ts));
        Ok(())
    }

    fn extension_building(&mut self, event: Event<ExtensionBuilding>) -> Result<(), String> {
        let yours = self.yours_in(&event.payload.folder);
        yours.building = true;
        yours.made.get_or_insert(U64(event.ts));
        Ok(())
    }

    fn change_reviewed(&mut self, event: Event<ChangeReviewed>) -> Result<(), String> {
        self.yours_in(&event.payload.folder).reviewed = Some(U64(event.ts));
        Ok(())
    }

    fn extension_tested(&mut self, event: Event<ExtensionTested>) -> Result<(), String> {
        let ExtensionTested { folder, run } = event.payload;
        self.yours_in(&folder).tested = Some(run);
        Ok(())
    }

    fn offered(&mut self, event: Event<Offered>) -> Result<(), String> {
        let Offered { folder, url, .. } = event.payload;
        self.asked.retain(|seen| seen.folder != folder);
        self.replies.retain(|(each, _)| *each != folder);
        let yours = self.yours_in(&folder);
        yours.offered = Some(url);
        yours.pull_request = None;
        yours.reviewed = None;
        Ok(())
    }

    fn comments_seen(&mut self, event: Event<CommentsSeen>) -> Result<(), String> {
        let seen = event.payload;
        self.asked.retain(|each| each.folder != seen.folder);
        self.asked.push(seen);
        Ok(())
    }

    fn reply_drafted(&mut self, event: Event<ReplyDrafted>) -> Result<(), String> {
        let ReplyDrafted {
            folder,
            comment,
            text,
        } = event.payload;
        let reply = self.reply_in(&folder, &comment);
        reply.draft = Some(text);
        reply.skipped = false;
        Ok(())
    }

    fn reply_posted(&mut self, event: Event<ReplyPosted>) -> Result<(), String> {
        let ReplyPosted {
            folder,
            comment,
            text,
        } = event.payload;
        let reply = self.reply_in(&folder, &comment);
        reply.draft = Some(text);
        reply.posted = true;
        reply.skipped = false;
        Ok(())
    }

    fn reply_skipped(&mut self, event: Event<ReplySkipped>) -> Result<(), String> {
        let ReplySkipped { folder, comment } = event.payload;
        self.reply_in(&folder, &comment).skipped = true;
        Ok(())
    }

    fn pull_request_seen(&mut self, event: Event<PullRequestSeen>) -> Result<(), String> {
        let PullRequestSeen {
            folder,
            pull_request,
        } = event.payload;
        self.yours_in(&folder).pull_request = Some(pull_request);
        Ok(())
    }

    fn copy_retired(&mut self, event: Event<CopyRetired>) -> Result<(), String> {
        let folder = event.payload.folder;
        self.forget(&folder);
        Ok(())
    }

    fn folder_gone(&mut self, event: Event<FolderGone>) -> Result<(), String> {
        let folder = event.payload.folder;
        self.forget(&folder);
        Ok(())
    }

    fn changes_seen(&mut self, event: Event<ChangesSeen>) -> Result<(), String> {
        let ChangesSeen { folder, files } = event.payload;
        let yours = self.yours_in(&folder);
        if !files.is_empty() && yours.kept_since.is_none() {
            yours.kept_since = Some(U64(event.ts));
        }
        yours.changes = Some(files);
        Ok(())
    }

    fn shipped_seen(&mut self, event: Event<ShippedSeen>) -> Result<(), String> {
        let ShippedSeen { folder, files } = event.payload;
        self.yours_in(&folder).newer = Some(files);
        Ok(())
    }

    fn catch_up_started(&mut self, event: Event<CatchUpStarted>) -> Result<(), String> {
        let CatchUpStarted { folder, tip } = event.payload;
        self.yours_in(&folder).catch_up = Some(CatchUpState {
            tip,
            running: true,
            outcome: None,
            summary: None,
            branch: None,
            kept: false,
        });
        Ok(())
    }

    fn catch_up_finished(&mut self, event: Event<CatchUpFinished>) -> Result<(), String> {
        let CatchUpFinished {
            folder,
            tip,
            outcome,
            summary,
            branch,
        } = event.payload;
        self.yours_in(&folder).catch_up = Some(CatchUpState {
            tip,
            running: false,
            outcome: Some(outcome),
            summary: Some(summary),
            branch,
            kept: false,
        });
        Ok(())
    }

    fn catch_up_kept(&mut self, event: Event<CatchUpKept>) -> Result<(), String> {
        let CatchUpKept { folder, tip } = event.payload;
        if let Some(state) = self
            .yours_in(&folder)
            .catch_up
            .as_mut()
            .filter(|state| state.tip == tip)
        {
            state.kept = true;
            state.branch = None;
        }
        Ok(())
    }

    fn repair_started(&mut self, event: Event<RepairStarted>) -> Result<(), String> {
        let RepairStarted { folder, key } = event.payload;
        self.yours_in(&folder).repair = Some(CatchUpState {
            tip: key,
            running: true,
            outcome: None,
            summary: None,
            branch: None,
            kept: false,
        });
        Ok(())
    }

    fn repair_finished(&mut self, event: Event<RepairFinished>) -> Result<(), String> {
        let RepairFinished {
            folder,
            key,
            outcome,
            summary,
            branch,
        } = event.payload;
        self.yours_in(&folder).repair = Some(CatchUpState {
            tip: key,
            running: false,
            outcome: Some(outcome),
            summary: Some(summary),
            branch,
            kept: false,
        });
        Ok(())
    }

    fn offer_suggested(&mut self, event: Event<OfferSuggested>) -> Result<(), String> {
        let OfferSuggested { folder, days } = event.payload;
        self.yours_in(&folder).suggested = Some(days);
        Ok(())
    }

    fn store_suggested(&mut self, event: Event<StoreSuggested>) -> Result<(), String> {
        let StoreSuggested { folder, days } = event.payload;
        self.yours_in(&folder).store_suggested = Some(days);
        Ok(())
    }

    fn store_checked(&mut self, event: Event<StoreChecked>) -> Result<(), String> {
        let StoreChecked { folder, missing } = event.payload;
        self.yours_in(&folder).ready = Some(missing);
        Ok(())
    }

    fn commits_counted(&mut self, event: Event<CommitsCounted>) -> Result<(), String> {
        let CommitsCounted { folder, unpushed } = event.payload;
        self.yours_in(&folder).unpushed = unpushed;
        Ok(())
    }

    fn listed(&mut self, event: Event<Listed>) -> Result<(), String> {
        let Listed { folder, url } = event.payload;
        let yours = self.yours_in(&folder);
        yours.listed = Some(url);
        yours.store_pull_request = None;
        Ok(())
    }

    fn store_pull_request_seen(
        &mut self,
        event: Event<StorePullRequestSeen>,
    ) -> Result<(), String> {
        let StorePullRequestSeen {
            folder,
            pull_request,
        } = event.payload;
        self.yours_in(&folder).store_pull_request = Some(pull_request);
        Ok(())
    }

    fn copy_kept(&mut self, _event: Event<CopyKept>) -> Result<(), String> {
        Ok(())
    }

    fn copy_reset(&mut self, event: Event<CopyReset>) -> Result<(), String> {
        let folder = event.payload.folder;
        self.forget(&folder);
        Ok(())
    }

    fn extension_built(&mut self, event: Event<ExtensionBuilt>) -> Result<(), String> {
        let ExtensionBuilt { folder, build } = event.payload;
        let yours = self.yours_in(&folder);
        yours.building = false;
        yours.made.get_or_insert(U64(event.ts));
        yours.last = Some(build);
        Ok(())
    }

    fn feedback_opened(&mut self, _event: Event<FeedbackOpened>) -> Result<(), String> {
        Ok(())
    }

    fn feedback_added(&mut self, _event: Event<FeedbackAdded>) -> Result<(), String> {
        Ok(())
    }

    fn feedback_sent(&mut self, _event: Event<FeedbackSent>) -> Result<(), String> {
        Ok(())
    }

    fn deploy_held(&mut self, event: Event<DeployHeld>) -> Result<(), String> {
        self.deploys.held(event.payload);
        Ok(())
    }

    fn deploy_landed(&mut self, event: Event<DeployLanded>) -> Result<(), String> {
        self.deploys.landed(event.payload);
        Ok(())
    }

    fn deploy_failed(&mut self, event: Event<DeployFailed>) -> Result<(), String> {
        self.deploys.failed(event.payload);
        Ok(())
    }

    fn deploy_dropped(&mut self, _event: Event<DeployDropped>) -> Result<(), String> {
        self.deploys.dropped();
        Ok(())
    }

    fn deploy_forcing(&mut self, event: Event<DeployForcing>) -> Result<(), String> {
        self.deploys.asked(event.payload.asked);
        Ok(())
    }

    fn deploy_landed_seen(&mut self, event: Event<DeployLandedSeen>) -> Result<(), String> {
        self.deploys.seen(&event.payload.commits);
        Ok(())
    }

    fn update_status(&self) -> UpdateStatusReply {
        self.deploys.status()
    }

    fn update(&self) -> UpdateReply {
        self.deploys.blocks()
    }

    fn deploy_asked(&self) -> DeployAskedReply {
        self.deploys.wants_deploy_now()
    }

    fn feedback(&self) -> FeedbackReply {
        Vec::new()
    }

    fn feedback_key(&self) -> FeedbackKeyReply {
        None
    }

    fn building(&self) -> BuildingReply {
        self.running.is_some()
    }

    fn last_build(&self) -> LastBuildReply {
        self.last.clone()
    }

    fn updates_checked(&mut self, event: Event<UpdatesChecked>) -> Result<(), String> {
        self.updates_checked = Some(event.payload);
        Ok(())
    }

    fn updates_told(&mut self, event: Event<UpdatesTold>) -> Result<(), String> {
        self.updates_told = Some(event.payload.ids);
        Ok(())
    }

    fn update_checks(&self) -> UpdateChecksReply {
        let checked = self.updates_checked.as_ref();
        UpdateMemory {
            at: checked.map(|checked| checked.at),
            reached: checked.is_some_and(|checked| checked.reached),
            problems: checked.map_or_else(Vec::new, |checked| checked.problems.clone()),
            told: self.updates_told.clone(),
        }
    }

    fn yours(&self) -> YoursReply {
        self.yours.clone()
    }

    fn asked_comments(&self, folder: String) -> AskedCommentsReply {
        self.asked
            .iter()
            .find(|seen| seen.folder == folder)
            .map(|seen| seen.asked.clone())
    }

    fn replies(&self, folder: String) -> RepliesReply {
        self.replies
            .iter()
            .filter(|(each, _)| *each == folder)
            .map(|(_, reply)| reply.clone())
            .collect()
    }

    fn marks(&self, path: String) -> MarksReply {
        self.yours
            .iter()
            .filter_map(|yours| yours.last.as_ref())
            .flat_map(|build| {
                let tone = if build.succeeded {
                    Tone::Warn
                } else {
                    Tone::Bad
                };
                build
                    .problems
                    .iter()
                    .filter(|problem| !for_the_agent_only(problem))
                    .map(move |problem| (problem, tone))
            })
            .filter_map(|(problem, tone)| {
                let at = problem.at.as_ref().filter(|at| at.file == path)?;
                Some(Mark {
                    line: at.line,
                    column: Some(at.column),
                    tone,
                    message: problem.message.clone(),
                })
            })
            .collect()
    }
}

impl Upcasters for Builds {
    fn change_with_claude_0_1_0(old: v0_1_0::ChangeWithClaude) -> v0_2_0::ChangeWithClaude {
        v0_2_0::ChangeWithClaude {
            text: old.text,
            about: old.about,
            context: None,
        }
    }

    fn feedback_opened_0_1_0(old: v0_1_0::FeedbackOpened) -> v0_2_0::FeedbackOpened {
        v0_2_0::FeedbackOpened {
            about: old.about,
            extensions: old.extensions,
            context: None,
        }
    }

    fn send_feedback_0_1_0(old: v0_1_0::SendFeedback) -> v0_2_0::SendFeedback {
        v0_2_0::SendFeedback {
            text: old.text,
            about: old.about,
            context: None,
        }
    }

    fn start_feedback_0_1_0(old: v0_1_0::StartFeedback) -> StartFeedback {
        StartFeedback {
            about: old.about,
            here: old.here,
            context: None,
        }
    }

    fn change_with_claude_0_2_0(old: v0_2_0::ChangeWithClaude) -> ChangeWithClaude {
        ChangeWithClaude {
            text: old.text,
            about: old.about,
            context: old.context,
            terminal: None,
        }
    }

    fn feedback_opened_0_2_0(old: v0_2_0::FeedbackOpened) -> FeedbackOpened {
        FeedbackOpened {
            about: old.about,
            extensions: old.extensions,
            context: old.context,
            terminals: Vec::new(),
        }
    }

    fn feedback_sent_0_2_0(old: v0_2_0::FeedbackSent) -> v0_3_0::FeedbackSent {
        v0_3_0::FeedbackSent {
            url: old.url,
            title: old.title,
            changing: old.changing,
            terminal: old.terminal,
            picked: None,
        }
    }

    fn send_feedback_0_2_0(old: v0_2_0::SendFeedback) -> SendFeedback {
        SendFeedback {
            text: old.text,
            about: old.about,
            context: old.context,
            terminal: None,
        }
    }

    fn feedback_sent_0_3_0(old: v0_3_0::FeedbackSent) -> v0_4_0::FeedbackSent {
        v0_4_0::FeedbackSent {
            url: old.url,
            title: old.title,
            changing: old.changing,
            terminal: old.terminal,
            picked: old.picked.map(|picked| v0_4_0::ClaudeTerminal {
                terminal: picked.terminal,
                name: picked.name,
                workspace: picked.workspace,
            }),
            in_checkout: None,
        }
    }

    fn feedback_sent_0_5_0(old: v0_5_0::FeedbackSent) -> FeedbackSent {
        FeedbackSent {
            title: old.title,
            changing: old.changing,
            terminal: old.terminal,
            picked: old.picked.map(|picked| ClaudeTerminal {
                terminal: picked.terminal,
                name: picked.name,
                workspace: picked.workspace,
            }),
            in_checkout: old.in_checkout,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    use mozaic_fold::testing::Folded;

    fn folded() -> Folded<Builds> {
        mozaic_fold::folded!(Builds, crate::mozaic_devtools)
    }

    #[test]
    fn the_commits_counted_are_kept_for_the_extension_and_none_clears_them() {
        let mut folded = folded();
        let folder = "/me/extensions/queue";
        folded.fold("extension-made", json!({"name": "queue", "folder": folder}));
        assert_eq!(folded.ask("yours", json!({}))[0]["unpushed"], Value::Null);
        folded.fold("commits-counted", json!({"folder": folder, "unpushed": 2}));
        assert_eq!(folded.ask("yours", json!({}))[0]["unpushed"], 2);
        folded.fold(
            "commits-counted",
            json!({"folder": folder, "unpushed": null}),
        );
        assert_eq!(folded.ask("yours", json!({}))[0]["unpushed"], Value::Null);
    }

    #[test]
    fn the_last_check_for_updates_reads_back_after_a_restart() {
        let mut folded = folded();
        assert_eq!(
            folded.ask("update-checks", json!({})),
            json!({"reached": false, "problems": []})
        );
        folded.fold(
            "updates-checked",
            json!({"at": "5", "reached": false, "problems": []}),
        );
        let last = json!({"at": "9", "reached": true, "problems": ["your extension in /x didn't load: y"]});
        folded.fold("updates-checked", last.clone());
        assert_eq!(folded.ask("update-checks", json!({})), last);
    }

    #[test]
    fn the_updates_the_inbox_told_you_about_read_back_and_each_list_replaces_the_last() {
        let mut folded = folded();
        for ids in [
            json!(["kim:git aa", "jar bb"]),
            json!(["jar bb"]),
            json!([]),
        ] {
            folded.fold("updates-told", json!({ "ids": ids }));
            assert_eq!(folded.ask("update-checks", json!({}))["told"], ids);
        }
        folded.fold(
            "updates-checked",
            json!({"at": "9", "reached": true, "problems": []}),
        );
        assert_eq!(folded.ask("update-checks", json!({}))["told"], json!([]));
    }

    #[test]
    fn the_stores_check_and_its_pull_request_are_kept_for_the_extension() {
        let mut folded = folded();
        let folder = "/me/extensions/queue";
        folded.fold("extension-made", json!({"name": "queue", "folder": folder}));
        folded.fold(
            "store-checked",
            json!({"folder": folder, "missing": ["no picture in ABOUT.md"]}),
        );
        let yours = folded.ask("yours", json!({}));
        assert_eq!(yours[0]["ready"], json!(["no picture in ABOUT.md"]));
        assert_eq!(yours[0]["listed"], Value::Null);
        folded.fold(
            "listed",
            json!({"folder": folder, "url": "https://github.com/autumn-air/mozaic/pull/9"}),
        );
        folded.fold(
            "store-pull-request-seen",
            json!({"folder": folder, "pullRequest": {"url": "https://github.com/autumn-air/mozaic/pull/9", "title": "List queue in the store", "state": "open", "review": "waiting"}}),
        );
        let yours = folded.ask("yours", json!({}));
        assert_eq!(
            yours[0]["listed"],
            "https://github.com/autumn-air/mozaic/pull/9"
        );
        assert_eq!(yours[0]["storePullRequest"]["state"], "open");
        folded.fold(
            "listed",
            json!({"folder": folder, "url": "https://github.com/autumn-air/mozaic/pull/12"}),
        );
        let yours = folded.ask("yours", json!({}));
        assert_eq!(yours[0]["storePullRequest"], Value::Null);
    }

    #[test]
    fn the_send_feedback_card_is_gone_even_for_facts_that_opened_one() {
        let mut folded = folded();
        folded.fold(
            "feedback-opened",
            json!({"about": "git", "extensions": ["git"], "terminals": []}),
        );
        assert_eq!(folded.ask("feedback-key", json!({})), Value::Null);
        assert_eq!(folded.ask("feedback", json!({})), json!([]));
    }

    #[test]
    fn an_answer_sent_before_the_card_went_still_reads() {
        let mut folded = folded();
        folded.fold_at(
            "feedback-sent",
            "0.3.0",
            json!({"url": "https://github.com/autumn-air/mozaic/issues/42", "title": "Show ahead counts",
                "changing": "git", "terminal": "terminal:3", "picked": {"terminal": "terminal:3", "name": "mozaic", "workspace": "Main"}}),
        );
        folded.fold_at(
            "feedback-sent",
            "0.5.0",
            json!({"url": "https://github.com/autumn-air/mozaic/issues/42", "title": "Show ahead counts",
                "changing": "git", "terminal": "terminal:1", "inCheckout": "/Users/me/source/mozaic/extensions/git"}),
        );
        folded.fold(
            "feedback-sent",
            json!({"title": "Show ahead counts", "changing": "git", "terminal": "terminal:1"}),
        );
    }

    #[test]
    fn your_extensions_follow_each_build_test_and_offer() {
        let mut folded = folded();
        assert!(folded.state.yours().is_empty());
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        folded.fold("extension-building", json!({"folder": "/yours/git"}));
        assert!(folded.state.yours()[0].building);
        folded.fold(
            "extension-built",
            json!({"folder": "/yours/git", "build": {"succeeded": false, "ms": "180", "problems": [
                {"message": "expected `;`", "at": {"file": "/yours/git/src/lib.rs", "line": 20, "column": 15}},
                {"message": "linking failed", "at": null},
            ]}}),
        );
        let git = &folded.state.yours()[0];
        assert!(!git.building);
        let last = git.last.as_ref().unwrap();
        assert_eq!((last.succeeded, last.problems.len()), (false, 2));
        folded.fold(
            "extension-tested",
            json!({"folder": "/yours/git", "run": {"passed": false, "summary": "test result: FAILED. 3 passed; 1 failed"}}),
        );
        let url = "https://github.com/autumn-air/mozaic/pull/7";
        folded.fold(
            "offered",
            json!({"name": "git", "folder": "/yours/git", "url": url}),
        );
        let git = &folded.state.yours()[0];
        assert_eq!(git.tested.as_ref().map(|run| run.passed), Some(false));
        assert_eq!(git.offered.as_deref(), Some(url));
        assert_eq!(folded.state.yours().len(), 1);
    }

    #[test]
    fn a_copy_keeps_how_it_differs_from_the_shipped_one_until_it_is_reset() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        folded.fold(
            "extension-made",
            json!({"name": "notes", "folder": "/yours/notes"}),
        );
        let patch = |hash: &str| json!({"hash": hash, "bytes": "120"});
        folded.fold(
            "changes-seen",
            json!({"folder": "/yours/git", "files": [
                {"path": "src/folds.rs", "patch": patch("aa"), "added": 3, "removed": 1},
            ]}),
        );
        folded.fold(
            "shipped-seen",
            json!({"folder": "/yours/git", "files": [
                {"path": "src/reactor.rs", "patch": patch("cc"), "added": 7, "removed": 2},
            ]}),
        );
        let git = &folded.state.yours()[0];
        assert_eq!(git.changes.as_ref().unwrap()[0].patch.hash, "aa");
        assert_eq!(git.newer.as_ref().unwrap()[0].added, 7);
        assert_eq!(folded.state.yours()[1].changes, None);
        folded.fold("copy-reset", json!({"name": "git", "folder": "/yours/git"}));
        let names: Vec<String> = folded
            .state
            .yours()
            .into_iter()
            .map(|yours| yours.name)
            .collect();
        assert_eq!(names, ["notes"]);
    }

    #[test]
    fn a_catch_up_is_remembered_for_the_shipped_tip_it_was_tried_for() {
        let mut folded = folded();
        let folder = "/yours/git";
        folded.fold("customized", json!({"name": "git", "folder": folder}));
        let state =
            |folded: &mut Folded<Builds>| folded.ask("yours", json!({}))[0]["catchUp"].clone();
        assert_eq!(state(&mut folded), Value::Null);
        folded.fold("catch-up-started", json!({"folder": folder, "tip": "abc"}));
        assert_eq!(state(&mut folded)["running"], true);
        assert_eq!(state(&mut folded)["outcome"], Value::Null);
        folded.fold(
            "catch-up-finished",
            json!({"folder": folder, "tip": "abc", "outcome": "proposed", "summary": "Fixed 2 files; tests pass", "branch": "catch-up/abc"}),
        );
        let finished = state(&mut folded);
        assert_eq!(finished["running"], false);
        assert_eq!(finished["outcome"], "proposed");
        assert_eq!(finished["branch"], "catch-up/abc");
        assert_eq!(finished["kept"], false);
        folded.fold("catch-up-kept", json!({"folder": folder, "tip": "old"}));
        assert_eq!(state(&mut folded)["kept"], false);
        folded.fold("catch-up-kept", json!({"folder": folder, "tip": "abc"}));
        let kept = state(&mut folded);
        assert_eq!(kept["kept"], true);
        assert_eq!(kept["branch"], Value::Null);
        folded.fold("catch-up-started", json!({"folder": folder, "tip": "def"}));
        assert_eq!(state(&mut folded)["tip"], "def");
        assert_eq!(state(&mut folded)["kept"], false);
    }

    #[test]
    fn a_repair_is_remembered_for_the_failure_it_was_tried_for_apart_from_a_catch_up() {
        let mut folded = folded();
        let folder = "/yours/queue";
        folded.fold("extension-made", json!({"name": "queue", "folder": folder}));
        folded.fold("repair-started", json!({"folder": folder, "key": "k1"}));
        let yours = folded.ask("yours", json!({}));
        assert_eq!(yours[0]["repair"]["running"], true);
        assert_eq!(yours[0]["catchUp"], Value::Null);
        folded.fold(
            "repair-finished",
            json!({"folder": folder, "key": "k1", "outcome": "proposed", "summary": "Fixed 1 file. Tests pass.", "branch": "repair/k1"}),
        );
        let yours = folded.ask("yours", json!({}));
        assert_eq!(yours[0]["repair"]["running"], false);
        assert_eq!(yours[0]["repair"]["outcome"], "proposed");
        assert_eq!(yours[0]["repair"]["branch"], "repair/k1");
        assert_eq!(yours[0]["repair"]["tip"], "k1");
    }

    #[test]
    fn a_folder_that_is_gone_leaves_the_list_and_the_others_stay() {
        let mut folded = folded();
        folded.fold(
            "extension-made",
            json!({"name": "queue", "folder": "/yours/queue"}),
        );
        folded.fold(
            "extension-made",
            json!({"name": "notes", "folder": "/yours/notes"}),
        );
        folded.fold("folder-gone", json!({"folder": "/yours/queue"}));
        let names: Vec<String> = folded
            .state
            .yours()
            .into_iter()
            .map(|yours| yours.name)
            .collect();
        assert_eq!(names, ["notes"]);
    }

    #[test]
    fn a_copy_remembers_when_its_changes_were_first_seen_and_that_a_suggestion_was_made() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        folded.fold("changes-seen", json!({"folder": "/yours/git", "files": []}));
        assert_eq!(folded.state.yours()[0].kept_since, None);
        let patch = json!({"hash": "aa", "bytes": "120"});
        let changed = json!({"folder": "/yours/git", "files": [
            {"path": "src/folds.rs", "patch": patch, "added": 3, "removed": 1},
        ]});
        folded.fold("changes-seen", changed.clone());
        let first = folded.state.yours()[0].kept_since;
        assert!(first.is_some());
        folded.fold("changes-seen", changed);
        folded.fold("changes-seen", json!({"folder": "/yours/git", "files": []}));
        assert_eq!(folded.state.yours()[0].kept_since, first);
        assert_eq!(folded.state.yours()[0].suggested, None);
        folded.fold(
            "offer-suggested",
            json!({"folder": "/yours/git", "days": 8}),
        );
        assert_eq!(folded.state.yours()[0].suggested, Some(8));
    }

    #[test]
    fn an_extension_remembers_that_listing_it_in_the_store_was_suggested() {
        let mut folded = folded();
        folded.fold(
            "extension-made",
            json!({"name": "queue", "folder": "/yours/queue"}),
        );
        assert_eq!(folded.state.yours()[0].store_suggested, None);
        folded.fold(
            "store-suggested",
            json!({"folder": "/yours/queue", "days": 7}),
        );
        assert_eq!(folded.state.yours()[0].store_suggested, Some(7));
    }

    #[test]
    fn a_copy_is_made_when_it_was_copied_and_a_linked_one_when_its_first_build_was_seen() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        let made = folded.state.yours()[0].made;
        assert!(made.is_some());
        folded.fold("extension-building", json!({"folder": "/yours/git"}));
        assert_eq!(folded.state.yours()[0].made, made);
        folded.fold("extension-building", json!({"folder": "/linked/queue"}));
        let linked = folded
            .state
            .yours()
            .into_iter()
            .find(|yours| yours.folder == "/linked/queue");
        assert!(linked.unwrap().made.is_some());
    }

    #[test]
    fn a_review_is_kept_for_its_round_and_ends_when_the_pull_request_is_made() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        assert_eq!(folded.state.yours()[0].reviewed, None);
        folded.fold("change-reviewed", json!({"folder": "/yours/git"}));
        assert!(folded.state.yours()[0].reviewed.is_some());
        let url = "https://github.com/autumn-air/mozaic/pull/7";
        folded.fold(
            "offered",
            json!({"name": "git", "folder": "/yours/git", "url": url}),
        );
        assert_eq!(folded.state.yours()[0].reviewed, None);
    }

    #[test]
    fn what_was_asked_of_a_pull_request_is_kept_until_it_is_offered_again() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        let url = "https://github.com/autumn-air/mozaic/pull/7";
        folded.fold(
            "offered",
            json!({"name": "git", "folder": "/yours/git", "url": url}),
        );
        folded.fold(
            "comments-seen",
            json!({"folder": "/yours/git", "asked": {"comments": 2, "updated": null, "asking": true}}),
        );
        let asked =
            |folded: &Folded<Builds>| folded.ask("asked-comments", json!({"folder": "/yours/git"}));
        assert_eq!(asked(&folded)["comments"], 2);
        assert_eq!(asked(&folded)["asking"], true);
        folded.fold(
            "offered",
            json!({"name": "git", "folder": "/yours/git", "url": url}),
        );
        assert_eq!(asked(&folded), json!(null));
    }

    #[test]
    fn a_drafted_reply_is_kept_by_comment_until_posted_or_skipped_and_forgotten_with_the_copy() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        let said = |folded: &Folded<Builds>| folded.ask("replies", json!({"folder": "/yours/git"}));
        folded.fold(
            "reply-drafted",
            json!({"folder": "/yours/git", "comment": "7", "text": "Fixed."}),
        );
        folded.fold(
            "reply-drafted",
            json!({"folder": "/yours/git", "comment": "8", "text": "Because."}),
        );
        folded.fold(
            "reply-drafted",
            json!({"folder": "/yours/other", "comment": "7", "text": "Not yours."}),
        );
        let replies = said(&folded);
        assert_eq!(replies.as_array().unwrap().len(), 2);
        assert_eq!(replies[0]["draft"], "Fixed.");
        assert_eq!(replies[0]["posted"], false);
        folded.fold(
            "reply-posted",
            json!({"folder": "/yours/git", "comment": "7", "text": "Fixed, thanks."}),
        );
        folded.fold(
            "reply-skipped",
            json!({"folder": "/yours/git", "comment": "8"}),
        );
        let replies = said(&folded);
        assert_eq!(replies[0]["draft"], "Fixed, thanks.");
        assert_eq!(replies[0]["posted"], true);
        assert_eq!(replies[1]["skipped"], true);
        folded.fold(
            "reply-drafted",
            json!({"folder": "/yours/git", "comment": "8", "text": "On second thought."}),
        );
        assert_eq!(said(&folded)[1]["skipped"], false);
        folded.fold("copy-reset", json!({"name": "git", "folder": "/yours/git"}));
        assert_eq!(said(&folded), json!([]));
    }

    #[test]
    fn keeping_a_copy_after_its_pull_request_closed_leaves_it_listed() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        folded.fold("copy-kept", json!({"name": "git", "folder": "/yours/git"}));
        assert_eq!(folded.state.yours().len(), 1);
    }

    #[test]
    fn an_offered_copy_keeps_what_github_said_until_it_is_offered_again_or_retires() {
        let mut folded = folded();
        folded.fold("customized", json!({"name": "git", "folder": "/yours/git"}));
        let url = "https://github.com/autumn-air/mozaic/pull/7";
        folded.fold(
            "offered",
            json!({"name": "git", "folder": "/yours/git", "url": url}),
        );
        folded.fold(
            "pull-request-seen",
            json!({"folder": "/yours/git", "pullRequest": {"url": url, "title": "Show the stash count", "state": "open", "review": "changesRequested"}}),
        );
        let seen = folded.state.yours()[0].pull_request.clone().unwrap();
        assert_eq!(
            seen.review,
            crate::mozaic_devtools::Review::ChangesRequested
        );
        folded.fold(
            "offered",
            json!({"name": "git", "folder": "/yours/git", "url": url}),
        );
        assert_eq!(folded.state.yours()[0].pull_request, None);
        folded.fold(
            "copy-retired",
            json!({"name": "git", "folder": "/yours/git"}),
        );
        assert!(folded.state.yours().is_empty());
    }

    #[test]
    fn the_last_build_of_mozaic_is_kept_and_a_running_one_is_known() {
        let mut folded = folded();
        assert_eq!(folded.state.last_build(), None);
        folded.fold("build-started", json!({"command": "scripts/build-wasm"}));
        assert!(folded.state.building());
        folded.fold(
            "build-finished",
            json!({"succeeded": false, "summary": "Failed: error[E0425]: cannot find value", "ms": "900"}),
        );
        assert!(!folded.state.building());
        let last = folded.state.last_build().unwrap();
        assert_eq!(
            (last.succeeded, last.summary.as_str()),
            (false, "Failed: error[E0425]: cannot find value")
        );
    }

    #[test]
    fn a_design_note_is_no_mark_but_the_build_keeps_it_for_the_agent() {
        let mut folded = folded();
        folded.fold(
            "extension-built",
            json!({"folder": "/yours/git", "build": {"succeeded": true, "problems": [
                {"message": "blocks[0].code.language: a code block with no language (design)", "at": {"file": "/yours/git/fixtures/list.blocks.json", "line": 1, "column": 1}},
            ], "ms": "800"}}),
        );
        assert_eq!(
            folded.ask(
                "marks",
                json!({"path": "/yours/git/fixtures/list.blocks.json"})
            ),
            json!([])
        );
        let [yours]: [Value; 1] = serde_json::from_value(folded.ask("yours", json!({}))).unwrap();
        assert_eq!(yours["last"]["problems"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn a_file_is_marked_where_the_last_build_of_its_extension_found_problems() {
        let mut folded = folded();
        let problem = |file: &str, line: u32| json!({"message": "expected `;`", "at": {"file": file, "line": line, "column": 15}});
        folded
            .try_fold(
                "extension-built",
                json!({"folder": "/yours/git", "build": {"succeeded": false, "problems": [
                    problem("/yours/git/src/lib.rs", 20),
                    problem("/yours/git/src/other.rs", 4),
                    {"message": "linking failed", "at": null},
                ], "ms": "900"}}),
            )
            .unwrap();
        let marks = folded.ask("marks", json!({"path": "/yours/git/src/lib.rs"}));
        assert_eq!(
            marks,
            json!([{"line": 20, "column": 15, "tone": "bad", "message": "expected `;`"}])
        );
        folded
            .try_fold(
                "extension-built",
                json!({"folder": "/yours/git", "build": {"succeeded": true, "problems": [], "ms": "800"}}),
            )
            .unwrap();
        assert_eq!(
            folded.ask("marks", json!({"path": "/yours/git/src/lib.rs"})),
            json!([])
        );
        folded
            .try_fold(
                "extension-built",
                json!({"folder": "/yours/git", "build": {"succeeded": true, "problems": [
                    {"message": "`me:git/seen` has no doc comment (docs)", "at": {"file": "/yours/git/wit/git.wit", "line": 9, "column": 3}},
                ], "ms": "800"}}),
            )
            .unwrap();
        assert_eq!(
            folded.ask("marks", json!({"path": "/yours/git/wit/git.wit"})),
            json!([{"line": 9, "column": 3, "tone": "warn", "message": "`me:git/seen` has no doc comment (docs)"}])
        );
    }

    fn held(folded: &mut Folded<Builds>, held: &[&str], why: &str) {
        folded.fold("deploy-held", json!({"held": held, "why": why}));
    }

    fn landed(folded: &mut Folded<Builds>, landed: &[&str], merged: Value) {
        folded.fold("deploy-landed", json!({"landed": landed, "merged": merged}));
    }

    fn update_blocks(folded: &Folded<Builds>) -> Vec<Value> {
        folded.ask("update", json!({})).as_array().unwrap().clone()
    }

    fn banner(blocks: &[Value]) -> &Value {
        blocks
            .iter()
            .find(|block| block["_tag"] == "banner")
            .expect("a banner")
    }

    #[test]
    fn the_update_chip_says_nothing_until_a_deploy_holds_something_or_lands() {
        let folded = folded();
        assert_eq!(folded.ask("update-status", json!({})), Value::Null);
        assert_eq!(folded.ask("deploy-asked", json!({})), json!(false));
        let blocks = update_blocks(&folded);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0]["_tag"], "empty");
        assert_eq!(blocks[0]["title"], "Up to date");
        assert_eq!(blocks[0]["icon"], "update");
        assert_eq!(
            blocks[0]["detail"],
            "Nothing is waiting. A merge to main deploys itself."
        );
    }

    #[test]
    fn a_held_update_says_what_waits_and_why_and_offers_deploy_now() {
        let mut folded = folded();
        held(
            &mut folded,
            &["extension agent", "the window"],
            "mozaic · mozaic: 2 subagents working",
        );
        let status = folded.ask("update-status", json!({}));
        assert_eq!(status["text"], "Update waiting");
        assert_eq!(status["tone"], "warn");
        assert_eq!(
            status["detail"],
            "Mozaic update waiting: installs extension agent, the window once no Claude is mid-work"
        );
        let blocks = update_blocks(&folded);
        let waiting = banner(&blocks);
        assert_eq!(waiting["title"], "Update waiting");
        assert_eq!(waiting["output"], "mozaic · mozaic: 2 subagents working");
        assert_eq!(waiting["primary"]["label"], "Deploy now");
        assert_eq!(waiting["primary"]["request"], "mozaic:devtools/deploy-now");
        assert_eq!(
            waiting["primary"]["confirm"],
            "Install it now? Every Claude restarts and the helpers they started stop."
        );
    }

    #[test]
    fn deploy_now_is_asked_once_and_the_banner_stops_offering_it() {
        let mut folded = folded();
        held(&mut folded, &["extension agent"], "");
        folded.fold("deploy-forcing", json!({"asked": true}));
        assert_eq!(folded.ask("deploy-asked", json!({})), json!(true));
        let blocks = update_blocks(&folded);
        let waiting = banner(&blocks);
        assert_eq!(waiting["primary"], Value::Null);
        assert_eq!(waiting["output"], Value::Null);
        assert_eq!(
            waiting["detail"],
            "Deploy now was asked for: it installs at the next check."
        );
        folded.fold("deploy-forcing", json!({"asked": false}));
        assert_eq!(folded.ask("deploy-asked", json!({})), json!(false));
    }

    #[test]
    fn a_landing_clears_the_hold_says_updated_and_lists_the_merges_with_their_decisions() {
        let mut folded = folded();
        held(&mut folded, &["extension agent"], "x");
        landed(
            &mut folded,
            &["extension agent", "the window"],
            json!([
                {"commit": "abc1234", "title": "Fewer reloads", "decision": "D332"},
                {"commit": "def5678", "title": "A quick fix"},
            ]),
        );
        let status = folded.ask("update-status", json!({}));
        assert_eq!(status["text"], "Updated");
        assert_eq!(status["tone"], "ok");
        assert_eq!(status["detail"], "Updated: extension agent, the window");
        assert_eq!(folded.ask("deploy-asked", json!({})), json!(false));
        let blocks = update_blocks(&folded);
        let tags: Vec<&Value> = blocks.iter().map(|block| &block["_tag"]).collect();
        assert_eq!(tags, ["section", "listing", "section", "listing"]);
        assert_eq!(blocks[0]["title"], "Landed");
        assert_eq!(blocks[0]["count"], "2");
        assert_eq!(blocks[0]["folds"], Value::Null);
        assert_eq!(blocks[2]["title"], "Merged");
        assert_eq!(blocks[2]["count"], "2");
        assert_eq!(blocks[2]["folds"], 1);
        assert_eq!(blocks[2]["closed"], true);
        let landed = blocks[1]["entries"].as_array().unwrap();
        assert_eq!(landed[0]["row"]["label"], "extension agent");
        assert_eq!(landed[1]["row"]["label"], "the window");
        let merged = blocks[3]["entries"].as_array().unwrap();
        assert_eq!(merged[0]["row"]["label"], "Fewer reloads");
        assert_eq!(merged[0]["row"]["detail"], "abc1234");
        assert_eq!(merged[0]["badges"][0]["text"], "D332");
        assert_eq!(merged[1]["row"]["label"], "A quick fix");
        assert_eq!(merged[1]["row"]["detail"], "def5678");
        assert_eq!(merged[1]["badges"], json!([]));
    }

    #[test]
    fn updated_goes_after_its_minute_and_the_list_stays() {
        let mut folded = folded();
        landed(
            &mut folded,
            &["the window"],
            json!([{"commit": "abc1234", "title": "A change", "decision": "D340"}]),
        );
        folded.fold("deploy-landed-seen", json!({"commits": ["zzz9999"]}));
        assert_eq!(folded.ask("update-status", json!({}))["text"], "Updated");
        folded.fold("deploy-landed-seen", json!({"commits": ["abc1234"]}));
        assert_eq!(folded.ask("update-status", json!({})), Value::Null);
        assert_eq!(update_blocks(&folded).len(), 4);
    }

    #[test]
    fn a_landing_of_nothing_clears_a_hold_without_saying_updated() {
        let mut folded = folded();
        held(&mut folded, &["the window"], "");
        landed(&mut folded, &[], json!([]));
        assert_eq!(folded.ask("update-status", json!({})), Value::Null);
        assert_eq!(update_blocks(&folded)[0]["title"], "Up to date");
    }

    #[test]
    fn a_failed_update_says_so_until_the_next_one_and_a_dropped_hold_clears() {
        let mut folded = folded();
        folded.fold("deploy-failed", json!({"problem": "window build failed"}));
        let status = folded.ask("update-status", json!({}));
        assert_eq!(status["text"], "Update failed");
        assert_eq!(status["tone"], "bad");
        let blocks = update_blocks(&folded);
        let failed = banner(&blocks);
        assert_eq!(failed["title"], "The last update failed");
        assert_eq!(failed["output"], "window build failed");
        assert_eq!(failed["actions"][0]["label"], "Try again");
        assert_eq!(
            failed["actions"][0]["request"],
            "mozaic:devtools/deploy-now"
        );
        held(&mut folded, &["the window"], "");
        assert_eq!(
            folded.ask("update-status", json!({}))["text"],
            "Update waiting"
        );
        folded.fold("deploy-dropped", json!({"reason": "the watcher stopped"}));
        assert_eq!(folded.ask("update-status", json!({})), Value::Null);
    }
}
