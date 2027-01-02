use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use mozaic_file::{FileClosed, FileOpened, FilePreviewed, FileSaved};
use mozaic_reactor::{Command, FolderWatch, Output, Process, Restarted, Watch};
use mozaic_terminal::{BlockFinished, CurrentSession, CwdChanged, SessionEnded, SessionStarted};
use mozaic_wit_json::{Answer, Event};

use crate::following::{Following, Kind, Place};
use crate::mozaic_git::{
    Branch, BranchMenu, BranchMenuReply, BranchOrder, Branches, BranchesReply, CheckoutSeen,
    CommitFile, CommitFileReply, CurrentRepo, DefaultBranchSeen, FileCheckout, FileSeen,
    FileStatus, Followed, PACKAGE, PanelFollowed, PanelUnfollowed, Reactor, Repo, RepoOf,
    RepoOfReply, RepoSeen, Settings, StageFile, StageFileReply, SwitchBranch, SwitchBranchReply,
};
use crate::{menu, porcelain};

const MAX_BRANCHES: u32 = 500;
const MAX_REFLOG: u32 = 1000;
const WITHIN: Duration = Duration::from_secs(20);
const SETTLE_MS: u32 = 250;
const NOT_A_REPO: &str = "this terminal's folder isn't in a git repo";
const NO_GIT: &str = "git isn't installed";
const NO_FILE: &str = "this panel shows no file";

#[derive(Clone, Default)]
struct Shared {
    following: Rc<RefCell<Following<FolderWatch>>>,
    files: Rc<RefCell<HashMap<String, (String, Watch)>>>,
}

#[derive(Default)]
pub struct Git {
    shared: Shared,
}

impl Restarted for Git {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        let panels = mozaic_reactor::query(PACKAGE, &Followed {})?;
        let shared = self.shared.clone();
        for panel in &panels {
            let kind = match file_of(panel) {
                Some(_) => Kind::File,
                None => Kind::Terminal,
            };
            shared.following.borrow_mut().follow(panel, kind);
        }
        mozaic_reactor::spawn(adopt(shared, panels));
        Ok(())
    }
}

async fn adopt(shared: Shared, panels: Vec<String>) {
    for panel in panels {
        if let Some(path) = file_of(&panel) {
            look_at_file(shared.clone(), panel, path).await;
        } else if let Some(cwd) = cwd_of(&panel) {
            look(shared.clone(), panel, cwd).await;
        }
    }
}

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
    let quietly = mozaic_reactor::git::command("git \"$@\" 2>/dev/null", args, cwd);
    let output = Process::run(&quietly).await;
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

async fn place_of(folder: &str) -> Option<Place> {
    let found = git(
        folder,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--show-toplevel",
            "--git-common-dir",
        ],
    )
    .await
    .ok()?;
    let (root, common) = found.trim().split_once('\n')?;
    Some(Place {
        root: root.to_owned(),
        common: common.to_owned(),
    })
}

async fn status_of(root: &str) -> Option<Repo> {
    let status = git(
        root,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
        ],
    )
    .await
    .ok()?;
    porcelain::repo(root, &status)
}

async fn repo_in(cwd: &str) -> Option<Repo> {
    status_of(&place_of(cwd).await?.root).await
}

fn say<F: mozaic_wit_json::Fact>(stream: &str, fact: &F) {
    if let Err(reason) = mozaic_reactor::emit(stream, fact, None) {
        eprintln!("couldn't note a fact on {stream}: {reason}");
    }
}

fn follow(shared: &Shared, panel: &str, kind: Kind) {
    if shared.following.borrow_mut().follow(panel, kind) {
        let panel = panel.to_owned();
        say(PACKAGE, &PanelFollowed { panel });
    }
}

fn unfollow(shared: &Shared, panel: &str) {
    stop_watching_file(shared, panel);
    let Some(stopped) = shared.following.borrow_mut().forget(panel) else {
        return;
    };
    if let Some(watch) = stopped {
        watch.stop();
    }
    let panel = panel.to_owned();
    say(PACKAGE, &PanelUnfollowed { panel });
}

fn stand(shared: &Shared, panel: &str, place: Option<Place>) {
    let moved = shared
        .following
        .borrow_mut()
        .place(panel, place, FolderWatch::start);
    if let Some(watch) = moved.stopped {
        watch.stop();
    }
    if let Some((common, watch)) = moved.started {
        mozaic_reactor::spawn(watching(shared.clone(), common, watch));
    }
}

async fn watching(shared: Shared, common: String, watch: FolderWatch) {
    while let Some(changed) = watch.changes().await {
        if changed
            .iter()
            .any(|folder| porcelain::holds_what_git_shows(&common, folder))
        {
            mozaic_reactor::sleep(SETTLE_MS).await;
            refresh(&shared, &common).await;
        }
    }
}

async fn refresh(shared: &Shared, common: &str) {
    let showing = shared.following.borrow().showing(common);
    let mut repos: HashMap<String, Option<Repo>> = HashMap::new();
    for shown in showing {
        if !repos.contains_key(&shown.root) {
            let repo = status_of(&shown.root).await;
            repos.insert(shown.root.clone(), repo);
        }
        let repo = repos.get(&shown.root).cloned().flatten();
        if !shared
            .following
            .borrow()
            .stands_in(&shown.panel, &shown.root)
        {
            continue;
        }
        match shown.kind {
            Kind::Terminal => record_repo(&shown.panel, &shown.root, repo).await,
            Kind::File => {
                record_checkout(&shown.panel, repo);
                if let Some(path) = file_of(&shown.panel) {
                    record_file(&shown.panel, &path).await;
                }
            }
        }
    }
}

async fn look(shared: Shared, stream: String, cwd: String) {
    let place = place_of(&cwd).await;
    stand(&shared, &stream, place.clone());
    let repo = match place {
        Some(place) => status_of(&place.root).await,
        None => None,
    };
    record_repo(&stream, &cwd, repo).await;
}

async fn record_repo(stream: &str, cwd: &str, repo: Option<Repo>) {
    let known = mozaic_reactor::query(stream, &CurrentRepo {})
        .ok()
        .flatten();
    if known == repo {
        return;
    }
    let switched = porcelain::switched(known.as_ref(), repo.as_ref());
    if known.as_ref().map(|known| &known.root) != repo.as_ref().map(|repo| &repo.root) {
        let name = default_branch(cwd).await;
        say(stream, &DefaultBranchSeen { name });
    }
    say(stream, &RepoSeen { repo });
    if let Some(switched) = switched {
        say(stream, &switched);
    }
}

fn record_checkout(stream: &str, repo: Option<Repo>) {
    let known = mozaic_reactor::query(stream, &FileCheckout {})
        .ok()
        .flatten();
    let checked_out = |repo: &Option<Repo>| {
        repo.as_ref()
            .map(|repo| (repo.root.clone(), repo.branch.clone()))
    };
    if checked_out(&known) != checked_out(&repo) {
        say(stream, &CheckoutSeen { repo });
    }
}

fn file_of(stream: &str) -> Option<String> {
    mozaic_reactor::query(stream, &mozaic_file::Path {})
        .ok()
        .flatten()
}

async fn record_file(stream: &str, path: &str) {
    let state = git(
        &porcelain::folder_of(path),
        &["--no-optional-locks", "status", "--porcelain", "--", path],
    )
    .await
    .ok()
    .map(|status| porcelain::file_state(&status));
    let known = mozaic_reactor::query(stream, &FileStatus {}).ok().flatten();
    if known != state {
        say(stream, &FileSeen { state });
    }
}

fn stop_watching_file(shared: &Shared, stream: &str) {
    if let Some((_, watch)) = shared.files.borrow_mut().remove(stream) {
        watch.stop();
    }
}

fn watch_file(shared: &Shared, stream: &str, path: &str) {
    if shared
        .files
        .borrow()
        .get(stream)
        .is_some_and(|(watched, _)| watched == path)
    {
        return;
    }
    stop_watching_file(shared, stream);
    let watch = Watch::start(path);
    let watched = (path.to_owned(), watch);
    shared.files.borrow_mut().insert(stream.to_owned(), watched);
    mozaic_reactor::spawn(watching_file(stream.to_owned(), path.to_owned(), watch));
}

async fn watching_file(stream: String, path: String, watch: Watch) {
    while watch.changed().await {
        mozaic_reactor::sleep(SETTLE_MS).await;
        record_file(&stream, &path).await;
    }
}

async fn look_at_file(shared: Shared, stream: String, path: String) {
    let place = place_of(&porcelain::folder_of(&path)).await;
    stand(&shared, &stream, place.clone());
    let repo = match place {
        Some(place) => {
            if shared.following.borrow().stands_in(&stream, &place.root) {
                watch_file(&shared, &stream, &path);
            }
            status_of(&place.root).await
        }
        None => {
            stop_watching_file(&shared, &stream);
            None
        }
    };
    record_checkout(&stream, repo);
    record_file(&stream, &path).await;
}

impl Git {
    fn looking(&self, stream: String, cwd: Option<String>) {
        follow(&self.shared, &stream, Kind::Terminal);
        if let Some(cwd) = cwd {
            mozaic_reactor::spawn(look(self.shared.clone(), stream, cwd));
        }
    }

    fn looking_at_file(&self, stream: String, path: Option<String>) {
        if let Some(path) = path {
            follow(&self.shared, &stream, Kind::File);
            mozaic_reactor::spawn(look_at_file(self.shared.clone(), stream, path));
        }
    }
}

fn loudly(folder: &str, args: &[&str]) -> Command {
    mozaic_reactor::git::command("git \"$@\" 2>&1", args, folder)
}

async fn said(folder: &str, args: &[&str], otherwise: &str) -> Result<(), String> {
    told(&Process::run(&loudly(folder, args)).await, otherwise)
}

fn told(output: &Output, otherwise: &str) -> Result<(), String> {
    if output.succeeded() {
        return Ok(());
    }
    if mozaic_reactor::git::missing(output) {
        return Err(NO_GIT.to_owned());
    }
    let said = output.tail(1);
    Err(if said.is_empty() {
        otherwise.to_owned()
    } else {
        said
    })
}

impl Reactor for Git {
    fn session_started(&mut self, event: Event<SessionStarted>) -> Result<(), String> {
        self.looking(event.stream, Some(event.payload.cwd));
        Ok(())
    }

    fn cwd_changed(&mut self, event: Event<CwdChanged>) -> Result<(), String> {
        self.looking(event.stream, Some(event.payload.cwd));
        Ok(())
    }

    fn block_finished(&mut self, event: Event<BlockFinished>) -> Result<(), String> {
        let cwd = cwd_of(&event.stream);
        self.looking(event.stream, cwd);
        Ok(())
    }

    fn session_ended(&mut self, event: Event<SessionEnded>) -> Result<(), String> {
        unfollow(&self.shared, &event.stream);
        Ok(())
    }

    fn file_closed(&mut self, event: Event<FileClosed>) -> Result<(), String> {
        unfollow(&self.shared, &event.stream);
        Ok(())
    }

    fn file_opened(&mut self, event: Event<FileOpened>) -> Result<(), String> {
        self.looking_at_file(event.stream, Some(event.payload.file.path));
        Ok(())
    }

    fn file_previewed(&mut self, event: Event<FilePreviewed>) -> Result<(), String> {
        self.looking_at_file(event.stream, Some(event.payload.file.path));
        Ok(())
    }

    fn file_saved(&mut self, event: Event<FileSaved>) -> Result<(), String> {
        let path = file_of(&event.stream);
        self.looking_at_file(event.stream, path);
        Ok(())
    }

    fn stage_file(&mut self, event: Event<StageFile>) -> Result<Answer<StageFileReply>, String> {
        let Event { id, stream, .. } = event;
        let Some(path) = file_of(&stream) else {
            let value = NO_FILE.to_owned();
            return Ok(Answer::Now(StageFileReply::Err { value }));
        };
        follow(&self.shared, &stream, Kind::File);
        let shared = self.shared.clone();
        mozaic_reactor::spawn(async move {
            let added = said(
                &porcelain::folder_of(&path),
                &["add", "--", &path],
                "git add failed",
            )
            .await;
            look_at_file(shared, stream, path).await;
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
        follow(&self.shared, &stream, Kind::File);
        let shared = self.shared.clone();
        mozaic_reactor::spawn(async move {
            let args = ["commit", "-m", &message, "--", &path];
            let committed = said(&porcelain::folder_of(&path), &args, "git commit failed").await;
            look_at_file(shared, stream, path).await;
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
        follow(&self.shared, &stream, Kind::Terminal);
        let shared = self.shared.clone();
        mozaic_reactor::spawn(async move {
            let args: &[&str] = if payload.create {
                &["switch", "-c", &name]
            } else {
                &["switch", &name]
            };
            let switched = said(&cwd, args, "git switch failed").await;
            look(shared, stream, cwd).await;
            if let Err(reason) = mozaic_reactor::reply::<SwitchBranch>(&id, &switched.into()) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn switched(path: &str) -> Result<(), String> {
        let command = loudly("/", &["switch", "side"]);
        let output = std::process::Command::new(&command.program)
            .args(&command.args)
            .current_dir(&command.cwd)
            .env_clear()
            .env("PATH", path)
            .output()
            .unwrap();
        let output = Output {
            code: output.status.code(),
            lines: String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_owned)
                .collect(),
        };
        told(&output, "git switch failed")
    }

    #[test]
    fn what_you_ask_of_git_says_when_git_is_not_installed() {
        let programs = tempfile::tempdir().unwrap();
        let none = Err("git isn't installed".to_owned());
        assert_eq!(
            switched(&mozaic_testing::path_without_git(programs.path())),
            none
        );
        assert_eq!(
            switched(&mozaic_testing::path_without_apples_tools(programs.path())),
            none
        );
    }

    #[test]
    fn what_git_says_last_is_why_it_failed() {
        let failed = |code: i32, lines: &[&str]| {
            let output = Output {
                code: Some(code),
                lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            };
            told(&output, "git switch failed")
        };
        assert_eq!(
            failed(1, &["hint: try", "fatal: no such branch"]),
            Err("fatal: no such branch".to_owned())
        );
        assert_eq!(failed(1, &[]), Err("git switch failed".to_owned()));
        let hook = "post-checkout: line 2: husky: command not found";
        assert_eq!(
            failed(127, &["Switched to branch 'side'", hook]),
            Err(hook.to_owned())
        );
    }
}
