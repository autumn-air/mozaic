use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use futures::StreamExt;
use mozaic_agent::{Prompt, PromptReply};
use mozaic_catalog::{Installed, Show, ShowReply};
use mozaic_catalog::{OpenChange, OpenChangeReply};
use mozaic_file::CloseFile;
use mozaic_reactor::{Command, Process};
use mozaic_terminal::Close;
use mozaic_wit_json::{Request, U64};
use mozaic_workspace::{
    AllPanels, CloseWorkspace, CloseWorkspaceReply, ListPanels, ListPanelsReply, ListedPanel,
    OpenTemplate, OpenTemplateReply, OpenWorkspace, OpenWorkspaceReply, Template, TemplatePanel,
    Workspaces,
};
use serde::Deserialize;

use crate::checkout;
use crate::mozaic_devtools::{
    AnswerComments, ChangeCopy, ChangeCore, ChangeReviewed, ChangedFile, ChangesSeen, CopyKept,
    CopyReset, CopyRetired, Customized, DraftReply, ExtensionBuilding, ExtensionBuilt,
    ExtensionMade, ExtensionTested, FinishedBuild, Fix, FixLoad, FixStopped, FolderGone, KeepCopy,
    Merge, OfferUpstream, Offered, PostReply, Problem, PullRequest, PullRequestSeen,
    PullRequestState, Reset, RunTests, Settings, ShippedSeen, SkipReply, TestRun, YourExtension,
    Yours,
};
use crate::names::{WINDOW, subject};
use crate::progress;
use crate::reads;
use crate::replies;
use crate::tooling::{self, Doing};
use crate::watched;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const WORKSPACES: &str = mozaic_workspace::PACKAGE;
const TERMINAL: &str = mozaic_terminal::PACKAGE;
const FILE: &str = mozaic_file::PACKAGE;
const APP: &str = "mozaic:app";
const CATALOG: &str = mozaic_catalog::PACKAGE;
const CHANGE_PANEL: &str = "mozaic:catalog/change";
const PATCH: &str = "patch";
const FOLDERS_EVERY_MS: u32 = 5000;
const CHECK_EVERY_MS: u32 = 10 * 60 * 1000;
const STARTING_TRIES: u32 = 40;
const STARTING_MS: u32 = 250;
const FIXING: &str = "This extension, {name}, {what}:\n\n{said}\n\nFix it: change what's needed, run `mozaic test`, and commit with a message that says what changed. Mozaic rebuilds it each time a file changes. Ask me when you can't tell what's wrong.";
const FIXING_LOAD: &str = "This extension, {name}, didn't load. Mozaic said:\n\n{said}\n\nFix it: change what's needed so it loads, run `mozaic test`, and commit with a message that says what changed. Mozaic reloads it each time a file changes, and clears its notice once it loads. Ask me when you can't tell what's wrong.";
const OUT_OF_RANGE: &str = " didn't load: it works with ";
const FIXING_RANGE: &str = "Read what changed in the package it names, change this extension to fit, and only then widen the range in [uses].";
const FIXING_STOPPED: &str = "This extension, {name}, stopped running. Mozaic said:\n\n{said}\n\nFix it: find why it stopped and change what's needed so it keeps running, run `mozaic test`, and commit with a message that says what changed. Mozaic reloads it each time a file changes, and clears its notice once it runs again. Ask me when you can't tell what's wrong.";
const OFFERING: &str = "I'd like to offer my change to Mozaic's {name} extension back to Mozaic, as a pull request. First review it as a careful stranger would, and don't soften what you find: commit everything first (`git status` should be clean), then read `mozaic ext diff {name}` and the files around it. Check:\n- Correctness: logic errors, unhandled cases, bad edge conditions, and tests that don't test what they claim.\n- Where it lives: the change belongs in this extension's folder; tell me when it needs the daemon, the host, or `wit/reactor.wit`, which need an issue first.\n- No code comments: flag every comment the change adds.\n- Neighboring conventions: naming, layout, error handling, test style, and imports match the files beside the change, with shared code pulled out rather than copied.\n- Shared types: a changed record shape in `wit/` has `mozaic ext bump` and upcasters.\n- Checks: run `mozaic test` yourself now, after the last change, and report whether it passed.\n- Visible design choices: layout, wording, sizes, and interactions nothing settles must be listed with 2 to 4 options and a recommendation, not picked silently.\n- Nothing stray: no secrets, personal paths or names, or build output, and no decision entries or release notes.\nFix what you can in a small commit with a message that says what changed, and run `mozaic test` again; leave design questions in Left. Then write the review to `{review}` in this shape, with no Reviewed line, since Mozaic adds the commit it offers:\n### Found\n- <finding, with file:line> (fixed in <short sha> | left)\n### Checked\n- `<command>`: passed | failed | not run (<why>)\n### Fixed\n- <what the review's own commits changed, or nothing>\n### Left\n- <open item for me, or nothing>\nThen run `mozaic ext offer {name} --review {review}` and tell me the pull request's address, or what stopped it. Ask me when you can't tell what I mean.";
const REVIEW_FILE: &str = ".git/mozaic-review.md";
const REVIEW_WRITTEN_SINCE: &str = "test -f \"$0\" && [ \"$(stat -f %m \"$0\")\" -ge \"$1\" ]";
const OFFER_EVERY_MS: u32 = 5000;
const OFFER_TRIES: u32 = 720;
const ANSWERING: &str = "The pull request for my change to Mozaic's {name} extension has comments asking for changes. Answer them in this copy:\n- Read them with `mozaic ext offered {name} --comments`: the reviews, the comments on the pull request, and the inline ones with their file and line.\n- Change the copy so each comment is answered, and commit with a message that says what changed. Where a comment is a question, or you disagree, leave the code alone and tell me why in the review.\n- Run `mozaic test` after the last change and report whether it passed.\n- Review the change as a careful stranger would, as when it was first offered, and write the review to `{review}` in this shape, with no Reviewed line, since Mozaic adds the commit it pushes:\n### Found\n- <finding, with file:line> (fixed in <short sha> | left)\n### Checked\n- `<command>`: passed | failed | not run (<why>)\n### Fixed\n- <what the review's own commits changed, or nothing>\n### Left\n- <open item for me, or nothing>\n- Then run `mozaic ext offer {name} --update --review {review}`, which adds your commit to the same pull request, and tell me its address, or what stopped it.\nFor each comment, draft a reply with the `draft-reply` tool: pass `{name}`, the comment's id as `--comments` shows it, and the words you'd say, in the first person, short and plain, saying what you changed or why you didn't. Drafting only keeps the words for me; I read each one and post it myself. Never post a reply yourself, with `mozaic ext reply`, `gh`, or anything else, and don't reply on GitHub or anywhere else. Ask me when you can't tell what a comment means.";
const MERGING: &str = "Mozaic now ships a newer {name} than the one this copy last took in; it's on the `shipped` branch. Merge it into this copy: run `git merge shipped`, resolve any conflicts so my changes still do what they did (ask me when you can't tell), run `mozaic test`, and commit the merge.";
const DIDNT_LOAD: (&str, &str) = ("your extension in ", " didn't load: ");
const FIXING_FORK: &str = "Mozaic said that about {download}, which I downloaded. This folder is my own copy of it, built here just now: check whether it still happens before you change anything, and change only this copy.";
const ADDED_OR_FORKED: &str = "git -C \"$0\" config --get-regexp '^mozaic\\.(added|forked)$'";
const SOCKET: &str = "MOZAIC_SOCKET";
const REVIEWING: &str = "exec 3>&1; warned=$(\"$0\" \"$@\" 2>&1 >&3 3>&-); code=$?; [ $code -le 1 ] || printf '%s\\n' \"$warned\"; exit $code";

#[derive(Clone)]
pub struct Tools {
    mozaic: String,
    socket: String,
    config: String,
    cache: String,
    sdk: String,
}

impl Tools {
    pub fn from_env() -> Option<Self> {
        let bin = std::env::var("MOZAIC_BIN").ok()?;
        Some(Tools {
            mozaic: format!("{bin}/mozaic"),
            socket: std::env::var(SOCKET).ok()?,
            config: std::env::var("MOZAIC_CONFIG_DIR").ok()?,
            cache: std::env::var("MOZAIC_CACHE_DIR").ok()?,
            sdk: std::env::var("MOZAIC_SDK").ok()?,
        })
    }

    pub fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut command = Command::new(program, args, "/");
        command.env = vec![
            (SOCKET.to_owned(), self.socket.clone()),
            ("MOZAIC_CONFIG_DIR".to_owned(), self.config.clone()),
            ("MOZAIC_CACHE_DIR".to_owned(), self.cache.clone()),
            ("MOZAIC_SDK".to_owned(), self.sdk.clone()),
        ];
        command
    }

    pub fn agent_in(&self, program: &str, args: &[&str], cwd: &str) -> Command {
        let mut command = self.command(program, args);
        command.env.retain(|(name, _)| name != SOCKET);
        command.cwd = cwd.to_owned();
        command
    }

    pub fn cli(&self, args: &[&str]) -> Command {
        let script = ["-c", "\"$0\" \"$@\" 2>&1", &self.mozaic];
        self.command("/bin/sh", &[&script[..], args].concat())
    }

    pub fn reviewing(&self, args: &[&str]) -> Command {
        self.command(
            "/bin/sh",
            &[&["-c", REVIEWING, &self.mozaic], args].concat(),
        )
    }

    pub fn warm(&self, on: bool) -> Option<Command> {
        if !on {
            return None;
        }
        let script = [
            "-c",
            "exec nice -n 19 \"$0\" build --warm >/dev/null 2>&1",
            &self.mozaic,
        ];
        Some(self.command("/bin/sh", &script))
    }

    fn ext(&self, command: &str, name: &str) -> Command {
        self.cli(&["ext", command, name])
    }

    pub fn folder(&self, name: &str) -> String {
        format!("{}/extensions/{name}", self.config)
    }

    pub fn mozaic(&self) -> &str {
        &self.mozaic
    }

    pub fn sdk(&self) -> &str {
        &self.sdk
    }

    pub fn bin(&self) -> &str {
        self.mozaic.trim_end_matches("/mozaic")
    }

    pub fn cache(&self) -> &str {
        &self.cache
    }
}

pub fn checked(name: &str) -> Result<(), String> {
    if named(name) {
        Ok(())
    } else {
        Err(format!(
            "“{name}” can't name an extension: use lowercase letters, digits, and dashes, starting with a letter, like pr-watch"
        ))
    }
}

pub fn names_a_download(name: &str) -> bool {
    name.split_once(':')
        .is_some_and(|(namespace, short)| named(namespace) && named(short))
}

pub fn checked_either(name: &str) -> Result<(), String> {
    if names_a_download(name) {
        Ok(())
    } else {
        checked(name)
    }
}

pub fn named(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[derive(Clone, Default)]
pub struct Watching {
    registry: Rc<RefCell<watched::Registry<Process>>>,
    now: Rc<Cell<u64>>,
    store_checks: Rc<RefCell<HashMap<String, u64>>>,
    reads: Rc<RefCell<reads::Noted>>,
}

impl Watching {
    pub fn start(&self, tools: &Tools, folder: &str) {
        let key = self
            .registry
            .borrow()
            .key(folder)
            .unwrap_or_else(|| watched::key_of(folder));
        let watch = tools.command(&tools.mozaic, &["build", "--watch", "--json", &key]);
        let process = Process::start(&watch);
        let old = self
            .registry
            .borrow_mut()
            .started(folder, &key, process, self.now.get());
        if let Some(old) = old {
            old.kill();
        }
        mozaic_reactor::spawn(report(
            tools.clone(),
            self.clone(),
            process,
            folder.to_owned(),
        ));
    }

    async fn real_key(&self, tools: &Tools, folder: &str) -> Option<String> {
        if let Some(key) = self.registry.borrow().key(folder) {
            return Some(key);
        }
        let real = real_folder(tools, folder).await?;
        let loser = self.registry.borrow_mut().learned(folder, &real);
        if let Some(loser) = loser {
            loser.kill();
        }
        Some(real)
    }

    pub async fn keep(&self, tools: &Tools, folder: &str) {
        let Some(key) = self.real_key(tools, folder).await else {
            return;
        };
        let due = self
            .registry
            .borrow_mut()
            .due(&key, self.now.get(), |process| {
                process.exit_code().is_none()
            });
        if due {
            self.start(tools, folder);
        }
    }

    pub fn store_check_due(&self, folder: &str, now_ms: u64) -> bool {
        let mut checks = self.store_checks.borrow_mut();
        let due = crate::listing::check_due(checks.get(folder).copied(), now_ms);
        if due {
            checks.insert(folder.to_owned(), now_ms);
        }
        due
    }

    pub fn passed(&self, ms: u32) {
        self.now.set(self.now.get() + u64::from(ms));
    }

    fn stop(&self, folder: &str) {
        let stopped = self.registry.borrow_mut().stopped(folder);
        if let Some(process) = stopped {
            process.kill();
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Said {
    Started {},
    Finished {
        succeeded: bool,
        problems: Vec<Problem>,
        ms: u64,
    },
}

fn name_of(folder: &str) -> String {
    std::path::Path::new(folder).file_name().map_or_else(
        || folder.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

async fn patched(
    tools: &Tools,
    command: &str,
    name: &str,
) -> Result<Option<Vec<ChangedFile>>, String> {
    let output = Process::run(&tools.ext(command, name)).await;
    if !output.succeeded() {
        return Ok(None);
    }
    crate::changes::split(&output.text())
        .into_iter()
        .map(|file| {
            Ok(ChangedFile {
                path: file.path,
                patch: mozaic_reactor::content::put(PATCH, file.patch.as_bytes())?,
                added: file.added,
                removed: file.removed,
            })
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

fn pull_request_merged(yours: &YourExtension) -> bool {
    yours
        .pull_request
        .as_ref()
        .is_some_and(|seen| seen.state == PullRequestState::Merged)
}

fn final_state(yours: &YourExtension) -> bool {
    yours.pull_request.as_ref().is_some_and(|seen| {
        matches!(
            seen.state,
            PullRequestState::Merged | PullRequestState::Closed
        )
    })
}

fn shipped_notice(name: &str) -> (String, String) {
    (
        format!("Your change to {name} shipped"),
        format!(
            "The built-in {name} now has everything yours had, so your copy went to the Trash and the built-in one runs again."
        ),
    )
}

async fn retired(tools: &Tools, watching: &Watching, folder: &str) -> Result<(), String> {
    let name = name_of(folder);
    let output = Process::run(&tools.ext("retire", &name)).await;
    if !output.succeeded() {
        return Ok(());
    }
    watching.stop(folder);
    let retired = CopyRetired {
        name: name.clone(),
        folder: folder.to_owned(),
    };
    mozaic_reactor::emit(STREAM, &retired, None)?;
    progress::reported(folder).await;
    let (title, detail) = shipped_notice(&name);
    mozaic_reactor::notify(&title, &detail, false);
    Ok(())
}

async fn seen_pull_request(
    tools: &Tools,
    yours: &YourExtension,
    url: &str,
) -> Result<PullRequest, String> {
    let output = Process::run(&tools.cli(&["ext", "offered", &yours.name, "--url", url])).await;
    if !output.succeeded() {
        return Err(output.tail(1));
    }
    let seen: PullRequest =
        serde_json::from_str(&output.text()).map_err(|error| format!("{error}"))?;
    if yours.pull_request.as_ref() != Some(&seen) {
        let recorded = PullRequestSeen {
            folder: yours.folder.clone(),
            pull_request: seen.clone(),
        };
        mozaic_reactor::emit(STREAM, &recorded, None)?;
        progress::reported(&yours.folder).await;
        if crate::closedpr::due(yours.pull_request.as_ref(), &seen) {
            crate::closedpr::ask(&yours.name).await;
        }
    }
    if let Err(reason) = crate::asked::follow(tools, yours, &seen).await {
        eprintln!(
            "reading the comments on {}'s pull request: {reason}",
            yours.name
        );
    }
    Ok(seen)
}

async fn checked_offer(
    tools: &Tools,
    watching: &Watching,
    yours: &YourExtension,
) -> Result<(), String> {
    let Some(url) = &yours.offered else {
        return Ok(());
    };
    let seen = seen_pull_request(tools, yours, url).await?;
    if seen.state == PullRequestState::Merged {
        retired(tools, watching, &yours.folder).await?;
    }
    Ok(())
}

pub async fn follow_offers(tools: Tools, watching: Watching) {
    loop {
        match mozaic_reactor::query(STREAM, &Yours {}) {
            Ok(yours) => {
                for each in yours.iter().filter(|each| !final_state(each)) {
                    if let Err(reason) = checked_offer(&tools, &watching, each).await {
                        eprintln!("checking {}'s pull request: {reason}", each.name);
                    }
                }
            }
            Err(reason) => eprintln!("listing your extensions: {reason}"),
        }
        mozaic_reactor::sleep(CHECK_EVERY_MS).await;
    }
}

async fn real_folder(tools: &Tools, folder: &str) -> Option<String> {
    let output =
        Process::run(&tools.command("/bin/sh", &["-c", "cd \"$0\" && pwd -P", folder])).await;
    output.succeeded().then(|| output.text().trim().to_owned())
}

pub async fn was_added(tools: &Tools, folder: &str) -> bool {
    if watched::downloaded(folder) {
        return true;
    }
    Process::run(&tools.command("/bin/sh", &["-c", ADDED_OR_FORKED, folder]))
        .await
        .succeeded()
}

async fn is_gone(tools: &Tools, folder: &str) -> bool {
    let output = Process::run(&tools.command("/bin/sh", &["-c", "test -d \"$0\"", folder])).await;
    output.code == Some(1)
}

async fn dropped_when_gone(watching: &Watching, folder: &str) -> Result<(), String> {
    watching.stop(folder);
    mozaic_reactor::emit(
        STREAM,
        &FolderGone {
            folder: folder.to_owned(),
        },
        None,
    )?;
    progress::reported(folder).await;
    Ok(())
}

async fn follow_folders_once(tools: &Tools, watching: &Watching) -> Result<(), String> {
    let installed = mozaic_reactor::query(CATALOG, &Installed {})?;
    for folder in watched::to_rebuild(&installed) {
        watching.keep(tools, &folder).await;
    }
    reads::follow(&watching.reads, &watched::downloads(&installed)).await;
    let listed: Vec<String> = mozaic_reactor::query(STREAM, &Yours {})?
        .into_iter()
        .map(|yours| yours.folder)
        .collect();
    for folder in listed {
        if is_gone(tools, &folder).await {
            dropped_when_gone(watching, &folder).await?;
        }
    }
    Ok(())
}

pub async fn follow_folders(tools: Tools, watching: Watching) {
    loop {
        if let Err(reason) = follow_folders_once(&tools, &watching).await {
            eprintln!("watching your extensions' folders: {reason}");
        }
        mozaic_reactor::sleep(FOLDERS_EVERY_MS).await;
        watching.passed(FOLDERS_EVERY_MS);
    }
}

fn copy_at(folder: &str) -> bool {
    yours_at(folder)
        .ok()
        .flatten()
        .is_some_and(|yours| yours.changes.is_some())
}

pub fn yours_at(folder: &str) -> Result<Option<YourExtension>, String> {
    let yours = mozaic_reactor::query(STREAM, &Yours {})?;
    Ok(yours.into_iter().find(|each| each.folder == folder))
}

pub async fn shipped_checked(tools: &Tools, folder: &str) -> Result<bool, String> {
    let Some(files) = patched(tools, "shipped", &name_of(folder)).await? else {
        return Ok(false);
    };
    let newer = ShippedSeen {
        folder: folder.to_owned(),
        files,
    };
    mozaic_reactor::emit(STREAM, &newer, None)?;
    Ok(true)
}

async fn compared(tools: &Tools, watching: &Watching, folder: &str) -> Result<(), String> {
    let name = name_of(folder);
    let Some(files) = patched(tools, "diff", &name).await? else {
        if watching.store_check_due(folder, crate::suggesting::now()) {
            mozaic_reactor::spawn(crate::listing::checked(tools.clone(), folder.to_owned()));
        }
        mozaic_reactor::spawn(crate::pushing::counting(tools.clone(), folder.to_owned()));
        return Ok(());
    };
    let changed = ChangesSeen {
        folder: folder.to_owned(),
        files,
    };
    mozaic_reactor::emit(STREAM, &changed, None)?;
    if !shipped_checked(tools, folder).await? {
        return Ok(());
    }
    match yours_at(folder)? {
        Some(yours) if pull_request_merged(&yours) => retired(tools, watching, folder).await,
        _ => Ok(()),
    }
}

async fn report(tools: Tools, watching: Watching, process: Process, folder: String) {
    let mut lines = Box::pin(process.lines());
    while let Some(line) = lines.next().await {
        let recorded = match serde_json::from_str::<Said>(&line) {
            Ok(Said::Started {}) => {
                let building = ExtensionBuilding {
                    folder: folder.clone(),
                };
                let emitted = mozaic_reactor::emit(STREAM, &building, None);
                progress::reported(&folder).await;
                emitted
            }
            Ok(Said::Finished {
                succeeded,
                problems,
                ms,
            }) => {
                let built = ExtensionBuilt {
                    folder: folder.clone(),
                    build: FinishedBuild {
                        succeeded,
                        problems,
                        ms: U64(ms),
                    },
                };
                let built_before = yours_at(&folder)
                    .ok()
                    .flatten()
                    .and_then(|yours| yours.last)
                    .is_some_and(|last| last.succeeded);
                let recorded = match mozaic_reactor::emit(STREAM, &built, None) {
                    Ok(()) => compared(&tools, &watching, &folder).await,
                    Err(reason) => Err(reason),
                };
                if !succeeded {
                    mozaic_reactor::spawn(crate::catchingup::after_build(
                        tools.clone(),
                        folder.clone(),
                        built_before,
                    ));
                }
                progress::reported(&folder).await;
                recorded
            }
            Err(_) => {
                eprintln!("mozaic build said: {line}");
                Ok(())
            }
        };
        if let Err(reason) = recorded {
            eprintln!("couldn't record a build of {folder}: {reason}");
        }
    }
}

#[derive(Clone)]
pub enum Making {
    Copy,
    Fork,
    New { template: Option<String> },
}

impl Making {
    fn doing(&self) -> Doing {
        match self {
            Making::Copy | Making::Fork => Doing::Changing,
            Making::New { .. } => Doing::Making,
        }
    }
}

#[derive(Debug, PartialEq, Deserialize)]
struct Forked {
    name: String,
    folder: String,
}

fn forked(last: &str) -> Result<Forked, String> {
    serde_json::from_str(last).map_err(|_| last.to_owned())
}

pub fn answer<R>(id: &str, result: Result<String, String>)
where
    R: Request,
    R::Reply: From<Result<String, String>>,
{
    if let Err(reason) = mozaic_reactor::reply::<R>(id, &R::Reply::from(result)) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn make<R>(tools: Tools, name: String, id: String, watching: Watching, making: Making)
where
    R: Request,
    R::Reply: From<Result<String, String>>,
{
    answer::<R>(&id, made(&tools, &name, &id, &watching, making).await);
}

pub async fn made(
    tools: &Tools,
    name: &str,
    id: &str,
    watching: &Watching,
    making: Making,
) -> Result<String, String> {
    let command = match &making {
        Making::Copy => tools.ext("customize", name),
        Making::Fork => tools.cli(&["ext", "fork", name, "--yes", "--json"]),
        Making::New {
            template: Some(template),
        } => tools.cli(&["ext", "new", name, "--template", template]),
        Making::New { template: None } => tools.ext("new", name),
    };
    let output = Process::run(&command).await;
    if output.code == Some(tooling::LACKING) {
        return Err(tooling::stopped(tools, making.doing(), name, output.tail(1)).await);
    }
    let Forked { name, folder } = match making {
        Making::Fork => forked(&output.tail(1))?,
        _ if output.succeeded() => Forked {
            name: name.to_owned(),
            folder: tools.folder(name),
        },
        _ => return Err(output.tail(1)),
    };
    let (named, recorded) = (name.clone(), folder.clone());
    match making {
        Making::Copy => {
            let customized = Customized {
                name: named,
                folder: recorded,
            };
            mozaic_reactor::emit(STREAM, &customized, Some(id))?;
        }
        Making::Fork | Making::New { .. } => {
            let made = ExtensionMade {
                name: named,
                folder: recorded,
            };
            mozaic_reactor::emit(STREAM, &made, Some(id))?;
        }
    }
    progress::reported(&folder).await;
    watching.start(tools, &folder);
    if let Err(reason) = shown(&folder).await {
        eprintln!("couldn't show {name} in Extensions: {reason}");
    }
    let template = workspace(&name, &folder, matches!(making, Making::Copy));
    match mozaic_reactor::request(WORKSPACES, &OpenTemplate { template }).await? {
        OpenTemplateReply::Ok { .. } => {
            change_beside_agent(&name, &folder);
            Ok(folder)
        }
        OpenTemplateReply::Err { value } => Err(value),
    }
}

pub fn package_in(wit: &str) -> Option<String> {
    let line = wit
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("package "))?;
    let named = line.strip_prefix("package ")?.trim_end_matches(';');
    Some(named.split('@').next()?.trim().to_owned())
}

pub fn package_of(folder: &str) -> Result<String, String> {
    let wit = Path::new(folder).join("wit");
    let listed = std::fs::read_dir(&wit).map_err(|error| format!("{}: {error}", wit.display()))?;
    listed
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "wit"))
        .find_map(|path| package_in(&std::fs::read_to_string(path).ok()?))
        .ok_or_else(|| format!("{} names no package", wit.display()))
}

async fn shown(folder: &str) -> Result<(), String> {
    show(Some(package_of(folder)?)).await
}

pub async fn show(pkg: Option<String>) -> Result<(), String> {
    match mozaic_reactor::request(CATALOG, &Show { pkg }).await? {
        ShowReply::Ok { .. } => Ok(()),
        ShowReply::Err { value } => Err(value),
    }
}

pub async fn test(tools: Tools, name: String, id: String) {
    answer::<RunTests>(&id, tested(&tools, &name, &id).await);
}

async fn tested(tools: &Tools, name: &str, id: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let output = Process::run(&tools.cli(&["test", &folder])).await;
    let summary = output
        .lines
        .iter()
        .rev()
        .find(|line| line.starts_with("test result:"))
        .cloned()
        .unwrap_or_else(|| output.tail(1));
    let run = TestRun {
        passed: output.succeeded(),
        summary: summary.clone(),
    };
    mozaic_reactor::emit(
        STREAM,
        &ExtensionTested {
            folder: folder.clone(),
            run,
        },
        Some(id),
    )?;
    progress::reported(&folder).await;
    Ok(summary)
}

pub async fn offer(tools: Tools, name: String, id: String) {
    answer::<OfferUpstream>(&id, offered(&tools, &name).await);
}

fn offering(name: &str, review: &str) -> String {
    OFFERING.replace("{name}", name).replace("{review}", review)
}

async fn offered(tools: &Tools, name: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let before = yours_at(&folder)?.and_then(|yours| yours.offered);
    let terminal = started_terminal(name, &folder).await?;
    change_beside_agent(name, &folder);
    let review = format!("{folder}/{REVIEW_FILE}");
    prompted(&terminal, &folder, offering(name, &review)).await?;
    let asked_at = crate::suggesting::now() / 1000;
    mozaic_reactor::spawn(offer_followed(
        tools.clone(),
        name.to_owned(),
        before,
        asked_at,
    ));
    Ok(format!(
        "Asked your agent to review your {name} change and offer it, in the terminal in your copy's folder"
    ))
}

pub async fn draft_reply(tools: Tools, asked: DraftReply, id: String) {
    let DraftReply {
        name,
        comment,
        text,
    } = asked;
    answer::<DraftReply>(
        &id,
        replies::drafted(&tools, &name, &comment, &text, &id).await,
    );
}

pub async fn post_reply(tools: Tools, asked: PostReply, id: String) {
    let PostReply {
        name,
        comment,
        text,
    } = asked;
    answer::<PostReply>(
        &id,
        replies::posted(&tools, &name, &comment, text, &id).await,
    );
}

pub async fn skip_reply(tools: Tools, asked: SkipReply, id: String) {
    let SkipReply { name, comment } = asked;
    answer::<SkipReply>(&id, replies::skipped(&tools, &name, &comment, &id).await);
}

pub async fn answer_comments(tools: Tools, name: String, id: String) {
    answer::<AnswerComments>(&id, answered(&tools, &name).await);
}

fn answering(name: &str, review: &str) -> String {
    ANSWERING
        .replace("{name}", name)
        .replace("{review}", review)
}

async fn answered(tools: &Tools, name: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let yours = yours_at(&folder)?.ok_or_else(|| format!("{name} isn't one of your extensions"))?;
    if yours.offered.is_none() {
        return Err(format!("your copy of {name} hasn't been offered upstream"));
    }
    let terminal = started_terminal(name, &folder).await?;
    change_beside_agent(name, &folder);
    let review = format!("{folder}/{REVIEW_FILE}");
    prompted(&terminal, &folder, answering(name, &review)).await?;
    Ok(format!(
        "Asked your agent to answer the comments on {name}'s pull request, in the terminal in your copy's folder"
    ))
}

async fn offer_recorded(tools: &Tools, name: &str, url: &str) -> Result<(), String> {
    let folder = tools.folder(name);
    let offered = Offered {
        name: name.to_owned(),
        folder: folder.clone(),
        url: url.to_owned(),
    };
    mozaic_reactor::emit(STREAM, &offered, None)?;
    progress::reported(&folder).await;
    if let Some(yours) = yours_at(&folder)?
        && let Err(reason) = seen_pull_request(tools, &yours, url).await
    {
        eprintln!("checking {name}'s new pull request: {reason}");
    }
    Ok(())
}

async fn offered_url(tools: &Tools, name: &str) -> Option<String> {
    config_url(tools, name, "mozaic.offered").await
}

pub async fn config_url(tools: &Tools, name: &str, key: &str) -> Option<String> {
    let folder = tools.folder(name);
    let asked = tools.command("git", &["-C", &folder, "config", "--get", key]);
    let output = Process::run(&asked).await;
    output
        .succeeded()
        .then(|| output.tail(1))
        .filter(|url| !url.is_empty())
}

async fn review_written(tools: &Tools, folder: &str, since_seconds: u64) -> bool {
    let file = format!("{folder}/{REVIEW_FILE}");
    let since = since_seconds.to_string();
    let asked = tools.command("/bin/sh", &["-c", REVIEW_WRITTEN_SINCE, &file, &since]);
    Process::run(&asked).await.succeeded()
}

async fn review_recorded(folder: &str) -> Result<(), String> {
    let reviewed = ChangeReviewed {
        folder: folder.to_owned(),
    };
    mozaic_reactor::emit(STREAM, &reviewed, None)?;
    progress::reported(folder).await;
    Ok(())
}

async fn offer_followed(tools: Tools, name: String, before: Option<String>, asked_at: u64) {
    let folder = tools.folder(&name);
    let mut reviewed = false;
    for _ in 0..OFFER_TRIES {
        mozaic_reactor::sleep(OFFER_EVERY_MS).await;
        if !reviewed && review_written(&tools, &folder, asked_at).await {
            reviewed = true;
            if let Err(reason) = review_recorded(&folder).await {
                eprintln!("recording {name}'s review: {reason}");
            }
        }
        let Some(url) = offered_url(&tools, &name)
            .await
            .filter(|url| before.as_ref() != Some(url))
        else {
            continue;
        };
        if let Err(reason) = offer_recorded(&tools, &name, &url).await {
            eprintln!("recording {name}'s pull request: {reason}");
        }
        return;
    }
}

pub async fn reset(tools: Tools, name: String, id: String, watching: Watching) {
    answer::<Reset>(&id, put_back(&tools, &name, &id, &watching).await);
}

async fn put_back(
    tools: &Tools,
    name: &str,
    id: &str,
    watching: &Watching,
) -> Result<String, String> {
    let output = Process::run(&tools.ext("reset", name)).await;
    let said = output.tail(1);
    if !output.succeeded() {
        return Err(said);
    }
    let folder = tools.folder(name);
    watching.stop(&folder);
    let reset = CopyReset {
        name: name.to_owned(),
        folder,
    };
    mozaic_reactor::emit(STREAM, &reset, Some(id))?;
    progress::reported(&reset.folder).await;
    crate::closedpr::clear(name).await;
    crate::asked::clear(name).await;
    if let Err(reason) = closed_workspace(name, &reset.folder).await {
        eprintln!("couldn't close the workspace of {name}'s copy: {reason}");
    }
    Ok(said)
}

pub async fn keep_copy(tools: Tools, name: String, id: String) {
    answer::<KeepCopy>(&id, kept(&tools, &name, &id).await);
}

async fn kept(tools: &Tools, name: &str, id: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let yours = yours_at(&folder)?.ok_or_else(|| format!("{name} isn't one of your extensions"))?;
    if yours.changes.is_none() {
        return Err(format!("{name} isn't a copy of one of Mozaic's extensions"));
    }
    let kept = CopyKept {
        name: name.to_owned(),
        folder,
    };
    mozaic_reactor::emit(STREAM, &kept, Some(id))?;
    crate::closedpr::clear(name).await;
    Ok(format!("Your copy of {name} stays as it is"))
}

fn made_here(panel: &ListedPanel, folder: &str) -> bool {
    let inside = |path: &Option<String>| {
        path.as_deref()
            .is_some_and(|path| Path::new(path).starts_with(folder))
    };
    match panel.kind.as_str() {
        TERMINAL => inside(&panel.folder),
        FILE => inside(&panel.path),
        APP | CHANGE_PANEL => true,
        _ => false,
    }
}

async fn closed_workspace(name: &str, folder: &str) -> Result<(), String> {
    let ListPanelsReply::Ok { value: listed } =
        mozaic_reactor::request(WORKSPACES, &ListPanels {}).await?
    else {
        return Ok(());
    };
    let named = workspace_name(name);
    let Some(made) = listed
        .workspaces
        .iter()
        .find(|workspace| workspace.name == named)
    else {
        return Ok(());
    };
    if !made.panels.iter().all(|panel| made_here(panel, folder)) {
        return Ok(());
    }
    for panel in &made.panels {
        let ended = match panel.kind.as_str() {
            TERMINAL => mozaic_reactor::request(&panel.panel, &Close {})
                .await
                .map(drop),
            FILE => mozaic_reactor::request(&panel.panel, &CloseFile {})
                .await
                .map(drop),
            _ => Ok(()),
        };
        if let Err(reason) = ended {
            eprintln!("couldn't close {}: {reason}", panel.panel);
        }
    }
    let workspaces = mozaic_reactor::query(WORKSPACES, &Workspaces {})?;
    let Some(workspace) = workspaces
        .into_iter()
        .find(|workspace| workspace.name == named)
    else {
        return Ok(());
    };
    let closing = CloseWorkspace {
        workspace: workspace.workspace,
    };
    match mozaic_reactor::request(WORKSPACES, &closing).await? {
        CloseWorkspaceReply::Ok { .. } => Ok(()),
        CloseWorkspaceReply::Err { value } => Err(value),
    }
}

fn same_folder(one: &str, other: &str) -> bool {
    let real = |folder: &str| std::fs::canonicalize(folder).ok();
    one == other || real(one).is_some_and(|real_one| Some(real_one) == real(other))
}

fn workspace_name(name: &str) -> String {
    if name == WINDOW {
        subject(name)
    } else {
        format!("Extension: {name}")
    }
}

enum Found {
    Terminal(String),
    Workspace,
    Nothing,
}

fn found(listed: AllPanels, name: &str, folder: &str) -> Found {
    let terminal = listed
        .workspaces
        .iter()
        .flat_map(|workspace| &workspace.panels)
        .find(|panel| {
            panel.kind == TERMINAL
                && panel
                    .folder
                    .as_deref()
                    .is_some_and(|its| same_folder(its, folder))
        });
    match terminal {
        Some(panel) => Found::Terminal(panel.panel.clone()),
        None if listed
            .workspaces
            .iter()
            .any(|workspace| workspace.name == workspace_name(name)) =>
        {
            Found::Workspace
        }
        None => Found::Nothing,
    }
}

async fn looked(name: &str, folder: &str) -> Result<Found, String> {
    match mozaic_reactor::request(WORKSPACES, &ListPanels {}).await? {
        ListPanelsReply::Ok { value } => Ok(found(value, name, folder)),
        ListPanelsReply::Err { value } => Err(value),
    }
}

pub async fn started_terminal(name: &str, folder: &str) -> Result<String, String> {
    match looked(name, folder).await? {
        Found::Terminal(terminal) => return Ok(terminal),
        Found::Workspace => {
            return Err(format!(
                "Open a terminal in {folder} in your {} workspace, then try again",
                workspace_name(name)
            ));
        }
        Found::Nothing => {}
    }
    let template = workspace(name, folder, copy_at(folder));
    if let OpenTemplateReply::Err { value } =
        mozaic_reactor::request(WORKSPACES, &OpenTemplate { template }).await?
    {
        return Err(value);
    }
    waited_terminal(name, folder).await
}

async fn change_opened_beside(terminal: &str, name: &str) -> Result<(), String> {
    let opening = OpenChange {
        name: name.to_owned(),
    };
    match mozaic_reactor::request(terminal, &opening).await? {
        OpenChangeReply::Ok { .. } => Ok(()),
        OpenChangeReply::Err { value } => Err(value),
    }
}

pub fn change_beside_agent(name: &str, folder: &str) {
    let (name, folder) = (name.to_owned(), folder.to_owned());
    mozaic_reactor::spawn(async move {
        let shown = match waited_terminal(&name, &folder).await {
            Ok(terminal) => change_opened_beside(&terminal, &name).await,
            Err(reason) => Err(reason),
        };
        if let Err(reason) = shown {
            eprintln!("couldn't show {name}'s Your change beside its agent: {reason}");
        }
    });
}

pub async fn waited_terminal(name: &str, folder: &str) -> Result<String, String> {
    for _ in 0..STARTING_TRIES {
        mozaic_reactor::sleep(STARTING_MS).await;
        if let Found::Terminal(terminal) = looked(name, folder).await? {
            return Ok(terminal);
        }
    }
    Err(format!(
        "Opened {name}'s workspace, but its terminal hasn't started yet; try again once it has"
    ))
}

pub async fn merge(tools: Tools, name: String, id: String) {
    answer::<Merge>(&id, merged(&tools, &name).await);
}

pub async fn prompted(terminal: &str, folder: &str, text: String) -> Result<(), String> {
    let prompt = Prompt {
        text,
        cwd: folder.to_owned(),
        attachment: None,
        excerpts: Vec::new(),
    };
    match mozaic_reactor::request(terminal, &prompt).await? {
        PromptReply::Ok { .. } => Ok(()),
        PromptReply::Err { value } => Err(value),
    }
}

async fn merged(tools: &Tools, name: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let terminal = started_terminal(name, &folder).await?;
    prompted(&terminal, &folder, MERGING.replace("{name}", name)).await?;
    Ok(format!(
        "Asked your agent to merge the built-in {name}, in the terminal in your copy's folder"
    ))
}

pub async fn change(tools: Tools, name: String, id: String) {
    answer::<ChangeCopy>(&id, changed(&tools, &name).await);
}

async fn changed(tools: &Tools, name: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    yours_at(&folder)?.ok_or_else(|| format!("{name} isn't one of your extensions"))?;
    let named = workspace_name(name);
    let workspaces = mozaic_reactor::query(WORKSPACES, &Workspaces {})?;
    match workspaces
        .into_iter()
        .find(|workspace| workspace.name == named)
    {
        Some(workspace) => {
            let opening = OpenWorkspace {
                workspace: workspace.workspace,
            };
            match mozaic_reactor::request(WORKSPACES, &opening).await? {
                OpenWorkspaceReply::Ok { .. } => {}
                OpenWorkspaceReply::Err { value } => return Err(value),
            }
        }
        None => {
            let template = workspace(name, &folder, copy_at(&folder));
            if let OpenTemplateReply::Err { value } =
                mozaic_reactor::request(WORKSPACES, &OpenTemplate { template }).await?
            {
                return Err(value);
            }
        }
    }
    change_beside_agent(name, &folder);
    Ok(format!("Opened {named}, where your agent changes {name}"))
}

pub async fn change_core(tools: Tools, name: String, id: String) {
    answer::<ChangeCore>(&id, changed_in_checkout(&tools, &name).await);
}

async fn changed_in_checkout(tools: &Tools, name: &str) -> Result<String, String> {
    let settings: Settings = mozaic_reactor::settings()?;
    let home = std::env::var("HOME").unwrap_or_default();
    let checkout = checkout::core_checkout(&settings, tools.sdk(), &home, name)?
        .ok_or_else(|| {
            format!(
                "Core changes says your own copy, or Mozaic's checkout has no {name} extension to change"
            )
        })?;
    let terminal = started_terminal(name, &checkout.folder).await?;
    let prompt = checkout::changing_from_page(name, &checkout, &settings.build);
    prompted(&terminal, &checkout.folder, prompt).await?;
    Ok(format!(
        "Asked your agent to change {name} in {}, on a branch of Mozaic's checkout",
        checkout.folder
    ))
}

pub async fn fix(tools: Tools, name: String, id: String) {
    answer::<Fix>(&id, fixed(&tools, &name).await);
}

struct Fixing<'a> {
    name: &'a str,
    said: &'a str,
    prompt: &'a str,
    what: &'a str,
}

fn downloaded_folder(said: &str) -> Option<&str> {
    let (folder, _) = said.strip_prefix(DIDNT_LOAD.0)?.split_once(DIDNT_LOAD.1)?;
    watched::downloaded(folder).then_some(folder)
}

fn unloaded_name(name: &str, said: &str) -> Result<String, String> {
    let Some(folder) = downloaded_folder(said) else {
        return Ok(name.to_owned());
    };
    let package = package_of(folder)?;
    if names_a_download(&package) {
        Ok(package)
    } else {
        Err(format!("{folder} doesn't say which package it holds"))
    }
}

pub async fn fix_load(tools: Tools, asked: FixLoad, id: String, watching: Watching) {
    answer::<FixLoad>(&id, fixed_load(&tools, &asked, &id, &watching).await);
}

fn fixing_load(said: &str) -> String {
    if said.contains(OUT_OF_RANGE) {
        format!("{FIXING_LOAD} {FIXING_RANGE}")
    } else {
        FIXING_LOAD.to_owned()
    }
}

async fn fixed_load(
    tools: &Tools,
    asked: &FixLoad,
    id: &str,
    watching: &Watching,
) -> Result<String, String> {
    let fixing = Fixing {
        name: &unloaded_name(&asked.name, &asked.said)?,
        said: &asked.said,
        prompt: &fixing_load(&asked.said),
        what: "why {name} didn't load",
    };
    asked_to_fix(tools, &fixing, id, watching).await
}

pub async fn fix_stopped(tools: Tools, asked: FixStopped, id: String, watching: Watching) {
    let fixing = Fixing {
        name: &asked.name,
        said: &asked.said,
        prompt: FIXING_STOPPED,
        what: "why {name} stopped",
    };
    answer::<FixStopped>(&id, asked_to_fix(&tools, &fixing, &id, &watching).await);
}

async fn asked_to_fix(
    tools: &Tools,
    fixing: &Fixing<'_>,
    id: &str,
    watching: &Watching,
) -> Result<String, String> {
    let Fixing { name, what, .. } = fixing;
    if names_a_download(name) {
        let folder = made(tools, name, id, watching, Making::Fork).await?;
        let copy = name_of(&folder);
        let terminal = waited_terminal(&copy, &folder).await?;
        prompted(&terminal, &folder, fixing_text(fixing, &copy)).await?;
        return Ok(format!(
            "Asked your agent to fix {}, in the terminal in your own copy's folder",
            what.replace("{name}", name)
        ));
    }
    let folder = tools.folder(name);
    if !Path::new(&folder).is_dir() {
        return Err(format!("{name} isn't one of your extensions"));
    }
    let terminal = started_terminal(name, &folder).await?;
    prompted(&terminal, &folder, fixing_text(fixing, name)).await?;
    Ok(format!(
        "Asked your agent to fix {}, in the terminal in its folder",
        what.replace("{name}", name)
    ))
}

fn fixing_text(fixing: &Fixing, copy: &str) -> String {
    let text = fixing
        .prompt
        .replace("{name}", copy)
        .replace("{said}", fixing.said);
    if names_a_download(fixing.name) {
        let about = FIXING_FORK.replace("{download}", fixing.name);
        format!("{text} {about}")
    } else {
        text
    }
}

fn failure(yours: &YourExtension) -> Option<(&'static str, String)> {
    if let Some(build) = yours.last.as_ref().filter(|build| !build.succeeded) {
        return Some((
            "failed its last build",
            progress::found(build, &yours.folder).join("\n"),
        ));
    }
    let run = yours.tested.as_ref().filter(|run| !run.passed)?;
    Some(("failed its tests", run.summary.clone()))
}

async fn fixed(tools: &Tools, name: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let yours = yours_at(&folder)?.ok_or_else(|| format!("{name} isn't one of your extensions"))?;
    let (what, said) = failure(&yours).ok_or_else(|| {
        format!("{name}'s last build and tests passed, so there's nothing to fix")
    })?;
    let terminal = started_terminal(name, &folder).await?;
    let text = FIXING
        .replace("{name}", name)
        .replace("{what}", what)
        .replace("{said}", &said);
    prompted(&terminal, &folder, text).await?;
    Ok(format!(
        "Asked your agent to fix {name}, in the terminal in its folder"
    ))
}

fn workspace(name: &str, folder: &str, copy: bool) -> Template {
    let panel = |id: &str, kind: &str| TemplatePanel {
        id: id.to_owned(),
        kind: kind.to_owned(),
        cwd: None,
        run: None,
        path: None,
        view: None,
    };
    let guide = format!("{folder}/AGENTS.md");
    let guided = Path::new(&guide).is_file().then(|| TemplatePanel {
        path: Some(guide),
        view: Some("read".to_owned()),
        ..panel("guide", FILE)
    });
    let terminal = TemplatePanel {
        cwd: Some(folder.to_owned()),
        ..panel("terminal", TERMINAL)
    };
    let changes = copy.then(|| TemplatePanel {
        path: Some(name.to_owned()),
        ..panel("change", CHANGE_PANEL)
    });
    Template {
        name: workspace_name(name),
        glyph: None,
        color: None,
        panels: [Some(terminal), changes, guided]
            .into_iter()
            .flatten()
            .collect(),
        groups: Vec::new(),
        places: Vec::new(),
        collapsed: Vec::new(),
        collapsed_groups: Vec::new(),
        view: None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_review_file_counts_only_when_it_was_written_after_the_agent_was_asked() {
        let file = std::env::temp_dir().join(format!("mozaic-review-{}.md", std::process::id()));
        let at = |path: &Path, since: &str| {
            std::process::Command::new("/bin/sh")
                .args(["-c", REVIEW_WRITTEN_SINCE])
                .arg(path)
                .arg(since)
                .status()
                .unwrap()
                .success()
        };
        assert!(!at(&file, "0"));
        std::fs::write(&file, "### Found\n").unwrap();
        assert!(at(&file, "0"));
        assert!(!at(&file, "99999999999"));
        std::fs::remove_file(&file).unwrap();
    }

    use mozaic_workspace::{ListedPanel, ListedWorkspace};

    use super::*;
    use crate::outside_hooks;

    fn tools() -> Tools {
        Tools {
            mozaic: "/bin/mozaic".to_owned(),
            socket: "/data/mozaicd.sock".to_owned(),
            config: "/config".to_owned(),
            cache: "/cache".to_owned(),
            sdk: "/sdk".to_owned(),
        }
    }

    #[test]
    fn a_review_leaves_out_what_the_build_warned_of_unless_the_command_failed() {
        let said = |code: i32| {
            let tools = Tools {
                mozaic: "/bin/sh".to_owned(),
                ..tools()
            };
            let script = format!("echo 'It can'; echo 'unused import' >&2; exit {code}");
            let command = tools.reviewing(&["-c", &script]);
            let output = std::process::Command::new(&command.program)
                .args(&command.args)
                .output()
                .unwrap();
            (
                output.status.code(),
                String::from_utf8(output.stdout).unwrap(),
            )
        };
        for code in [0, 1] {
            assert_eq!(said(code), (Some(code), "It can\n".to_owned()));
        }
        for code in [2, 4] {
            let all = "It can\nunused import\n".to_owned();
            assert_eq!(said(code), (Some(code), all));
        }
    }

    #[test]
    fn what_a_review_leaves_running_does_not_hold_its_output_open() {
        let tools = Tools {
            mozaic: "/bin/sh".to_owned(),
            ..tools()
        };
        let command = tools.reviewing(&["-c", "echo done; echo held 2>/dev/null >&3"]);
        let output = std::process::Command::new(&command.program)
            .args(&command.args)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "done\n");
    }

    #[test]
    fn a_command_it_runs_is_told_which_mozaic_it_belongs_to() {
        let env = tools().command("git", &["status"]).env;
        for (name, value) in [
            ("MOZAIC_SOCKET", "/data/mozaicd.sock"),
            ("MOZAIC_CONFIG_DIR", "/config"),
            ("MOZAIC_CACHE_DIR", "/cache"),
            ("MOZAIC_SDK", "/sdk"),
        ] {
            assert!(
                env.contains(&(name.to_owned(), value.to_owned())),
                "{name} is missing from {env:?}"
            );
        }
    }

    #[test]
    fn an_agent_it_runs_is_not_given_the_socket() {
        let command = tools().agent_in("/bin/sh", &["-c", "claude"], "/merging");
        assert_eq!(command.cwd, "/merging");
        let names: Vec<&str> = command.env.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["MOZAIC_CONFIG_DIR", "MOZAIC_CACHE_DIR", "MOZAIC_SDK"]
        );
    }

    #[test]
    fn a_fork_that_lacked_the_tools_offers_them_as_a_copy_does() {
        for (making, page) in [
            (Making::Copy, Some(":tools:kim:jar")),
            (Making::Fork, Some(":tools:kim:jar")),
            (Making::New { template: None }, None),
        ] {
            assert_eq!(making.doing().page("kim:jar").as_deref(), page);
        }
    }

    #[test]
    fn warming_builds_only_when_the_setting_is_on() {
        let tools = tools();
        assert!(tools.warm(true).is_some());
        assert!(tools.warm(false).is_none());
    }

    #[test]
    fn once_mozaic_ships_your_change_the_notice_says_whose_git_runs_again() {
        assert_eq!(
            shipped_notice("git"),
            (
                "Your change to git shipped".to_owned(),
                "The built-in git now has everything yours had, so your copy went to the Trash and the built-in one runs again.".to_owned()
            )
        );
    }

    #[test]
    fn the_agent_is_told_which_extension_didnt_load_and_what_mozaic_said() {
        let asked = FIXING_LOAD.replace("{name}", "queue").replace(
            "{said}",
            "your extension in /yours/queue didn't load: no wit",
        );
        assert!(asked.starts_with("This extension, queue, didn't load."));
        assert!(asked.contains("your extension in /yours/queue didn't load: no wit"));
        assert!(asked.contains("run `mozaic test`"));
        assert!(!asked.contains("{"));
    }

    #[test]
    fn the_agent_is_told_to_read_what_changed_only_when_a_range_turned_the_extension_off() {
        let added = "Read what changed in the package it names, change this extension to fit, and only then widen the range in [uses].";
        let off = "your extension in /yours/queue didn't load: it works with mozaic:agent <0.15, and 0.15.0 is running";
        for said in [
            off.to_owned(),
            format!("{off}; the one that came with Mozaic runs instead"),
            format!("{off}; the download under it runs instead"),
            format!("{off}; it keeps running as it was until Mozaic restarts"),
        ] {
            assert_eq!(fixing_load(&said), format!("{FIXING_LOAD} {added}"));
        }
        for said in [
            "your extension in /yours/queue didn't load: no wit",
            "your extension in /yours/queue didn't load: mozaic.toml's [uses]: \"mozaic:agent\" = \"0.13+\" isn't a range of versions, such as \">=0.13, <0.15\"",
        ] {
            assert_eq!(fixing_load(said), FIXING_LOAD);
        }
    }

    #[test]
    fn the_agent_is_told_which_extension_stopped_and_what_mozaic_said() {
        let asked = FIXING_STOPPED
            .replace("{name}", "queue")
            .replace("{said}", "mozaic:queue stopped: out of fuel");
        assert!(asked.starts_with("This extension, queue, stopped running."));
        assert!(asked.contains("mozaic:queue stopped: out of fuel"));
        assert!(!asked.contains("{"));
    }

    #[test]
    fn claude_reviews_the_change_and_offers_it_with_the_review_it_wrote() {
        let asked = offering("git", "/yours/git/.git/mozaic-review.md");
        assert!(asked.contains("read `mozaic ext diff git`"));
        assert!(asked.contains("write the review to `/yours/git/.git/mozaic-review.md`"));
        assert!(
            asked.contains("run `mozaic ext offer git --review /yours/git/.git/mozaic-review.md`")
        );
        for checked in [
            "Correctness",
            "No code comments",
            "Shared types",
            "Visible design choices",
        ] {
            assert!(asked.contains(checked), "{checked}");
        }
        assert!(!asked.contains("{"));
    }

    #[test]
    fn claude_answers_the_comments_drafts_each_reply_and_pushes_an_update_without_posting() {
        let asked = answering("git", "/yours/git/.git/mozaic-review.md");
        assert!(asked.contains("`mozaic ext offered git --comments`"));
        assert!(asked.contains("Run `mozaic test`"));
        assert!(asked.contains("write the review to `/yours/git/.git/mozaic-review.md`"));
        assert!(asked.contains(
            "run `mozaic ext offer git --update --review /yours/git/.git/mozaic-review.md`"
        ));
        assert!(asked.contains("draft a reply with the `draft-reply` tool: pass `git`"));
        assert!(asked.contains("I read each one and post it myself"));
        assert!(asked.contains("Never post a reply yourself"));
        assert!(!asked.contains("{"));
    }

    #[test]
    fn a_resets_workspace_closes_only_when_it_holds_what_customize_put_there() {
        let panel = |kind: &str, folder: Option<&str>, path: Option<&str>| ListedPanel {
            panel: "p".to_owned(),
            kind: kind.to_owned(),
            folder: folder.map(str::to_owned),
            running: false,
            path: path.map(str::to_owned),
            yours: false,
        };
        let copy = "/yours/git";
        assert!(made_here(
            &panel(TERMINAL, Some("/yours/git/src"), None),
            copy
        ));
        assert!(made_here(
            &panel(FILE, None, Some("/yours/git/AGENTS.md")),
            copy
        ));
        assert!(made_here(&panel(APP, None, None), copy));
        assert!(made_here(&panel(CHANGE_PANEL, None, None), copy));
        assert!(!made_here(
            &panel(TERMINAL, Some("/source/app"), None),
            copy
        ));
        assert!(!made_here(
            &panel(TERMINAL, Some("/yours/github"), None),
            copy
        ));
        assert!(!made_here(&panel("me:notes", None, None), copy));
    }

    #[test]
    fn the_status_mozaic_ext_offered_prints_reads_as_a_pull_request() {
        let printed = r#"{"url":"https://github.com/autumn-air/mozaic/pull/7","title":"Show the stash count","state":"merged","review":"changesRequested"}"#;
        let seen: PullRequest = serde_json::from_str(printed).unwrap();
        assert_eq!(seen.state, PullRequestState::Merged);
        assert_eq!(seen.title, "Show the stash count");
    }

    #[test]
    fn only_a_plain_folder_name_can_be_customized() {
        assert!(named("git"));
        assert!(named("my-thing_2"));
        assert!(!named(""));
        assert!(!named("../git"));
        assert!(!named("git; rm"));
    }

    #[test]
    fn a_name_with_a_colon_is_a_download_and_only_some_requests_take_one() {
        assert!(names_a_download("kim:git-stats"));
        for name in [
            "git",
            "kim:",
            ":git",
            "kim:git:x",
            "kim:../git",
            "kim:git; rm",
        ] {
            assert!(!names_a_download(name), "{name}");
        }
        assert!(checked("kim:git").is_err());
        assert!(checked_either("kim:git").is_ok());
        assert!(checked_either("git").is_ok());
        assert!(checked_either("kim:../git").is_err());
        let asking = include_str!("reactor.rs");
        let takes_one: Vec<&str> = asking
            .split("\n    fn ")
            .filter(|function| function.contains("tools_for_either(&payload"))
            .filter_map(|function| function.split('(').next())
            .collect();
        assert_eq!(takes_one, ["customize", "allow_reads", "fix_stopped"]);
    }

    #[test]
    fn a_forks_name_and_folder_are_the_last_line_it_printed_or_else_that_line_says_why_not() {
        let told = r#"{"name":"kim-git-fork","folder":"/config/extensions/kim-git-fork"}"#;
        assert_eq!(
            forked(told),
            Ok(Forked {
                name: "kim-git-fork".to_owned(),
                folder: "/config/extensions/kim-git-fork".to_owned(),
            })
        );
        let why = "kim-git is yours already, in /config/extensions/kim-git";
        assert_eq!(forked(why), Err(why.to_owned()));
    }

    #[test]
    fn what_to_fix_is_the_download_the_daemon_named_or_else_your_folder_with_that_name() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("installed/kim-git");
        std::fs::create_dir_all(folder.join("wit")).unwrap();
        let wit = folder.join("wit/git.wit");
        std::fs::write(&wit, "package kim:git@0.3.0;\n").unwrap();
        let said = |folder: &str| format!("your extension in {folder} didn't load: bad key");
        let download = said(folder.to_str().unwrap());
        assert_eq!(
            unloaded_name("kim-git", &download).as_deref(),
            Ok("kim:git")
        );
        assert_eq!(
            unloaded_name("kim-git", &said("/config/extensions/kim-git")).as_deref(),
            Ok("kim-git")
        );
        assert_eq!(unloaded_name("kim-git", "no wit").as_deref(), Ok("kim-git"));
        std::fs::write(&wit, "package kim:../git;\n").unwrap();
        assert!(unloaded_name("kim-git", &download).is_err());
        std::fs::remove_file(&wit).unwrap();
        assert!(unloaded_name("kim-git", &download).is_err());
    }

    #[test]
    fn the_agent_is_told_a_fork_is_your_own_copy_of_the_download_it_fixes() {
        let fixing = |name| Fixing {
            name,
            said: "kim:git stopped: out of fuel",
            prompt: FIXING_STOPPED,
            what: "why {name} stopped",
        };
        let yours = fixing_text(&fixing("git"), "git");
        assert!(!yours.contains("download"));
        let fork = fixing_text(&fixing("kim:git"), "kim-git-fork");
        assert!(fork.starts_with("This extension, kim-git-fork, stopped running."));
        assert!(fork.ends_with("Mozaic said that about kim:git, which I downloaded. This folder is my own copy of it, built here just now: check whether it still happens before you change anything, and change only this copy."));
        assert!(!fork.contains('{'));
    }

    #[test]
    fn an_extension_added_from_its_source_or_forked_is_someone_elses() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_str().unwrap();
        let git = |args: &[&str]| {
            let ran = outside_hooks::command("git")
                .args(["-C", folder])
                .args(args)
                .status()
                .unwrap();
            assert!(ran.success(), "{args:?}");
        };
        let someone_elses = || {
            outside_hooks::command("/bin/sh")
                .args(["-c", ADDED_OR_FORKED, folder])
                .output()
                .unwrap()
                .status
                .success()
        };
        git(&["init", "--quiet"]);
        git(&["config", "mozaic.offered", "https://example.com/added"]);
        assert!(!someone_elses());
        for key in ["mozaic.added", "mozaic.forked"] {
            git(&["config", key, "https://example.com/x"]);
            assert!(someone_elses(), "{key}");
            git(&["config", "--unset", key]);
        }
        assert!(!someone_elses());
    }

    type Listed<'a> = (&'a str, &'a str, Option<&'a str>);

    fn listed(workspaces: Vec<(&str, Vec<Listed>)>) -> AllPanels {
        AllPanels {
            you: "mozaic:workspace".to_owned(),
            workspaces: workspaces
                .into_iter()
                .map(|(name, panels)| ListedWorkspace {
                    name: name.to_owned(),
                    open: false,
                    panels: panels
                        .into_iter()
                        .map(|(panel, kind, folder)| ListedPanel {
                            panel: panel.to_owned(),
                            kind: kind.to_owned(),
                            folder: folder.map(str::to_owned),
                            running: false,
                            path: None,
                            yours: false,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    #[test]
    fn merging_goes_to_a_terminal_in_the_copys_folder_wherever_it_is() {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let real = dir.display().to_string();
        let terminal = |folder| ("panel:1", TERMINAL, Some(folder));
        let elsewhere = listed(vec![("Main", vec![terminal(real.as_str())])]);
        assert!(matches!(
            found(elsewhere, "git", &format!("{real}/git")),
            Found::Nothing
        ));
        let linked = std::env::temp_dir().join("mozaic-linked-tmp");
        drop(std::fs::remove_file(&linked));
        std::os::unix::fs::symlink(&dir, &linked).unwrap();
        let through_link = linked.display().to_string();
        let here = listed(vec![("Main", vec![terminal(through_link.as_str())])]);
        assert!(matches!(found(here, "git", &real), Found::Terminal(panel) if panel == "panel:1"));
        drop(std::fs::remove_file(&linked));
        let without_one = listed(vec![(
            "Extension: git",
            vec![("app:builder", "mozaic:app", None)],
        )]);
        assert!(matches!(found(without_one, "git", &real), Found::Workspace));
    }

    #[test]
    fn an_extensions_package_is_read_from_its_wit_without_its_version() {
        assert_eq!(
            package_in("/// Your pull requests.\npackage me:pr-watch@0.1.0;\n\ninterface facts {}")
                .as_deref(),
            Some("me:pr-watch")
        );
        assert_eq!(
            package_in("package mozaic:git;").as_deref(),
            Some("mozaic:git")
        );
        assert_eq!(package_in("interface facts {}"), None);
    }

    #[test]
    fn an_extensions_workspace_has_a_terminal_in_its_folder_the_change_panel_and_its_guide() {
        let folder = std::env::temp_dir().join("mozaic-guided-git");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("AGENTS.md"), "# git").unwrap();
        let folder = folder.to_str().unwrap();
        let template = workspace("git", folder, true);
        assert_eq!(template.name, "Extension: git");
        assert_eq!(template.panels[0].cwd.as_deref(), Some(folder));
        assert_eq!(template.panels[1].kind, "mozaic:catalog/change");
        assert_eq!(template.panels[1].path.as_deref(), Some("git"));
        assert_eq!(template.panels[2].path, Some(format!("{folder}/AGENTS.md")));
        assert_eq!(template.panels.len(), 3);
        let unguided = workspace("git", "/checkout/extensions/git", true);
        assert!(
            workspace("git", "/checkout/extensions/git", false)
                .panels
                .iter()
                .all(|panel| panel.kind != CHANGE_PANEL)
        );
        let kinds: Vec<&str> = unguided
            .panels
            .iter()
            .map(|panel| panel.id.as_str())
            .collect();
        assert_eq!(kinds, ["terminal", "change"]);
    }
}
