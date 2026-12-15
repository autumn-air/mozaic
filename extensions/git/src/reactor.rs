use std::time::Duration;

use mozaic_file::{FileOpened, FilePreviewed, FileSaved};
use mozaic_reactor::{Command, Process, Restarted};
use mozaic_terminal::{BlockFinished, CurrentSession, CwdChanged, SessionStarted};
use mozaic_wit_json::{Answer, Event};

use crate::mozaic_git::{
    Branch, BranchMenu, BranchMenuReply, BranchOrder, Branches, BranchesReply, CommitFile,
    CommitFileReply, CurrentRepo, DefaultBranchSeen, FileSeen, FileStatus, Reactor, Repo, RepoOf,
    RepoOfReply, RepoSeen, Settings, StageFile, StageFileReply, SwitchBranch, SwitchBranchReply,
};
use crate::{menu, porcelain};

const MAX_BRANCHES: u32 = 500;
const MAX_REFLOG: u32 = 1000;
const WITHIN: Duration = Duration::from_secs(20);
const NOT_A_REPO: &str = "this terminal's folder isn't in a git repo";
const NO_FILE: &str = "this panel shows no file";

#[derive(Default)]
pub struct Git;

impl Restarted for Git {}

async fn list_branches(cwd: &str) -> Result<Vec<Branch>, String> {
    let order = settings().sort_branches;
    let sort = match order {
        BranchOrder::Name => "refname",
        BranchOrder::RecentCommit | BranchOrder::RecentCheckout => "-committerdate",
    };
    let sort_arg = format!("--sort={sort}");
    let count_arg = format!("--count={MAX_BRANCHES}");
    let listed = git(
        cwd,
        &[
            "for-each-ref",
            &sort_arg,
            &count_arg,
            "--format=%(refname:short)\t%(HEAD)",
            "refs/heads",
        ],
    )
    .await
    .map(|listed| porcelain::branches(&listed))
    .map_err(|_| NOT_A_REPO.to_owned())?;
    if order != BranchOrder::RecentCheckout {
        return Ok(listed);
    }
    let reflog_arg = format!("-n{MAX_REFLOG}");
    let reflog = git(
        cwd,
        &["reflog", "show", "--format=%gs", &reflog_arg, "HEAD"],
    )
    .await
    .unwrap_or_default();
    Ok(porcelain::by_checkout(
        listed,
        &porcelain::checked_out(&reflog),
    ))
}

fn settings() -> Settings {
    mozaic_reactor::settings_or(Settings::defaults)
}

async fn git(cwd: &str, args: &[&str]) -> Result<String, String> {
    let quietly = [&["-c", "git \"$@\" 2>/dev/null", "sh"], args].concat();
    let output = Process::run(&Command::new("/bin/sh", &quietly, cwd)).await;
    if output.succeeded() {
        Ok(output.text())
    } else {
        Err(output.text())
    }
}

async fn default_branch(cwd: &str) -> Option<String> {
    let head = git(
        cwd,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    )
    .await
    .ok()?;
    porcelain::default_branch(&head)
}

fn cwd_of(stream: &str) -> Option<String> {
    mozaic_reactor::query(stream, &CurrentSession {})
        .ok()
        .flatten()
        .map(|session| session.cwd)
}

async fn repo_in(cwd: &str) -> Option<Repo> {
    let root = git(cwd, &["rev-parse", "--show-toplevel"]).await.ok()?;
    let status = git(
        cwd,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
        ],
    )
    .await
    .ok()?;
    porcelain::repo(&root, &status)
}

async fn look(stream: String, cwd: String) {
    let repo = repo_in(&cwd).await;
    let known = mozaic_reactor::query(&stream, &CurrentRepo {})
        .ok()
        .flatten();
    if known == repo {
        return;
    }
    let switched = porcelain::switched(known.as_ref(), repo.as_ref());
    if known.as_ref().map(|known| &known.root) != repo.as_ref().map(|repo| &repo.root) {
        let name = default_branch(&cwd).await;
        if let Err(reason) = mozaic_reactor::emit(&stream, &DefaultBranchSeen { name }, None) {
            eprintln!("couldn't note {stream}'s default branch: {reason}");
        }
    }
    if let Err(reason) = mozaic_reactor::emit(&stream, &RepoSeen { repo }, None) {
        eprintln!("couldn't note {stream}'s repo: {reason}");
    }
    if let Some(switched) = switched
        && let Err(reason) = mozaic_reactor::emit(&stream, &switched, None)
    {
        eprintln!("couldn't note {stream}'s branch change: {reason}");
    }
}

fn file_of(stream: &str) -> Option<String> {
    mozaic_reactor::query(stream, &mozaic_file::Path {})
        .ok()
        .flatten()
}

async fn look_at_file(stream: String, path: String) {
    let state = git(
        &porcelain::folder_of(&path),
        &["status", "--porcelain", "--", &path],
    )
    .await
    .ok()
    .map(|status| porcelain::file_state(&status));
    let known = mozaic_reactor::query(&stream, &FileStatus {})
        .ok()
        .flatten();
    if known == state {
        return;
    }
    if let Err(reason) = mozaic_reactor::emit(&stream, &FileSeen { state }, None) {
        eprintln!("couldn't note how {stream}'s file stands: {reason}");
    }
}

fn looking_at_file(stream: String, path: Option<String>) {
    if let Some(path) = path {
        mozaic_reactor::spawn(look_at_file(stream, path));
    }
}

async fn said(folder: &str, args: &[&str], otherwise: &str) -> Result<(), String> {
    let loudly = [&["-c", "git \"$@\" 2>&1", "sh"], args].concat();
    let output = Process::run(&Command::new("/bin/sh", &loudly, folder)).await;
    if output.succeeded() {
        return Ok(());
    }
    let said = output.tail(1);
    Err(if said.is_empty() {
        otherwise.to_owned()
    } else {
        said
    })
}

fn looking(stream: String, cwd: Option<String>) {
    if let Some(cwd) = cwd {
        mozaic_reactor::spawn(look(stream, cwd));
    }
}

impl Reactor for Git {
    fn session_started(&mut self, event: Event<SessionStarted>) -> Result<(), String> {
        looking(event.stream, Some(event.payload.cwd));
        Ok(())
    }

    fn cwd_changed(&mut self, event: Event<CwdChanged>) -> Result<(), String> {
        looking(event.stream, Some(event.payload.cwd));
        Ok(())
    }

    fn block_finished(&mut self, event: Event<BlockFinished>) -> Result<(), String> {
        let cwd = cwd_of(&event.stream);
        looking(event.stream, cwd);
        Ok(())
    }

    fn file_opened(&mut self, event: Event<FileOpened>) -> Result<(), String> {
        looking_at_file(event.stream, Some(event.payload.file.path));
        Ok(())
    }

    fn file_previewed(&mut self, event: Event<FilePreviewed>) -> Result<(), String> {
        looking_at_file(event.stream, Some(event.payload.file.path));
        Ok(())
    }

    fn file_saved(&mut self, event: Event<FileSaved>) -> Result<(), String> {
        let path = file_of(&event.stream);
        looking_at_file(event.stream, path);
        Ok(())
    }

    fn stage_file(&mut self, event: Event<StageFile>) -> Result<Answer<StageFileReply>, String> {
        let Event { id, stream, .. } = event;
        let Some(path) = file_of(&stream) else {
            let value = NO_FILE.to_owned();
            return Ok(Answer::Now(StageFileReply::Err { value }));
        };
        mozaic_reactor::spawn(async move {
            let added = said(
                &porcelain::folder_of(&path),
                &["add", "--", &path],
                "git add failed",
            )
            .await;
            look_at_file(stream, path).await;
            if let Err(reason) = mozaic_reactor::reply::<StageFile>(&id, &added.into()) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn commit_file(&mut self, event: Event<CommitFile>) -> Result<Answer<CommitFileReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let message = payload.message.trim().to_owned();
        if message.is_empty() {
            let value = "a commit needs a message".to_owned();
            return Ok(Answer::Now(CommitFileReply::Err { value }));
        }
        let Some(path) = file_of(&stream) else {
            let value = NO_FILE.to_owned();
            return Ok(Answer::Now(CommitFileReply::Err { value }));
        };
        mozaic_reactor::spawn(async move {
            let args = ["commit", "-m", &message, "--", &path];
            let committed = said(&porcelain::folder_of(&path), &args, "git commit failed").await;
            look_at_file(stream, path).await;
            if let Err(reason) = mozaic_reactor::reply::<CommitFile>(&id, &committed.into()) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn branches(&mut self, event: Event<Branches>) -> Result<Answer<BranchesReply>, String> {
        let Event { id, stream, .. } = event;
        let Some(cwd) = cwd_of(&stream) else {
            let value = NOT_A_REPO.to_owned();
            return Ok(Answer::Now(BranchesReply::Err { value }));
        };
        mozaic_reactor::spawn(async move {
            let reply: BranchesReply = list_branches(&cwd).await.into();
            if let Err(reason) = mozaic_reactor::reply::<Branches>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn repo_of(&mut self, event: Event<RepoOf>) -> Result<Answer<RepoOfReply>, String> {
        let Event { id, payload, .. } = event;
        let folder = porcelain::folder_of(&payload.path);
        mozaic_reactor::spawn(async move {
            let reply = RepoOfReply::Ok {
                value: repo_in(&folder).await,
            };
            if let Err(reason) = mozaic_reactor::reply::<RepoOf>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn branch_menu(&mut self, event: Event<BranchMenu>) -> Result<Answer<BranchMenuReply>, String> {
        let Event { id, stream, .. } = event;
        let Some(cwd) = cwd_of(&stream) else {
            let value = NOT_A_REPO.to_owned();
            return Ok(Answer::Now(BranchMenuReply::Err { value }));
        };
        mozaic_reactor::spawn(async move {
            let reply: BranchMenuReply = list_branches(&cwd)
                .await
                .map(|branches| menu::branch_entries(&branches))
                .into();
            if let Err(reason) = mozaic_reactor::reply::<BranchMenu>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn switch_branch(
        &mut self,
        event: Event<SwitchBranch>,
    ) -> Result<Answer<SwitchBranchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let name = payload.name.trim().to_owned();
        if name.is_empty() {
            let value = "a branch needs a name".to_owned();
            return Ok(Answer::Now(SwitchBranchReply::Err { value }));
        }
        let Some(cwd) = cwd_of(&stream) else {
            let value = NOT_A_REPO.to_owned();
            return Ok(Answer::Now(SwitchBranchReply::Err { value }));
        };
        let mut args = vec!["-c", "git switch \"$@\" 2>&1", "sh"];
        if payload.create {
            args.push("-c");
        }
        args.push(&name);
        let switching = Command::new("/bin/sh", &args, &cwd);
        mozaic_reactor::spawn(async move {
            let output = Process::run(&switching).await;
            let reply = if output.succeeded() {
                SwitchBranchReply::Ok { value: () }
            } else {
                let said = output.tail(1);
                SwitchBranchReply::Err {
                    value: if said.is_empty() {
                        "git switch failed".to_owned()
                    } else {
                        said
                    },
                }
            };
            look(stream, cwd).await;
            if let Err(reason) = mozaic_reactor::reply::<SwitchBranch>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }
}
