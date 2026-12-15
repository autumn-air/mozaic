use std::cell::Cell;

use futures::future::{Either, select};
use mozaic_reactor::{Command, Output, Process};
use serde::Deserialize;

use crate::catchagent;
use crate::catching::{self, Check, RepairCheck};
use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{
    CatchUpFinished, CatchUpResult, CatchUpStarted, RepairFinished, RepairStarted, Settings,
    YourExtension, Yours,
};
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const RECHECK_EVERY_MS: u32 = 10 * 60 * 1000;
const AGENT_WITHIN_MS: u32 = 15 * 60 * 1000;
const TESTS_WITHIN_MS: u32 = 20 * 60 * 1000;
const REPAIR_WINDOW_MS: u64 = 30 * 60 * 1000;
const PROMPT_FILE: &str = "prompt.txt";

thread_local! {
    static CHECKING: Cell<bool> = const { Cell::new(false) };
    static UPDATED_AT: Cell<u64> = const { Cell::new(0) };
}

#[derive(Deserialize)]
struct Began {
    state: String,
    worktree: Option<String>,
    branch: Option<String>,
}

#[derive(Deserialize)]
struct Tested {
    passed: bool,
}

pub struct Ended {
    pub outcome: CatchUpResult,
    pub summary: String,
    pub branch: Option<String>,
    pub conflicted: bool,
    pub held: Option<String>,
}

impl Ended {
    fn new(outcome: CatchUpResult, summary: &str, branch: Option<String>) -> Self {
        Ended {
            outcome,
            summary: summary.to_owned(),
            branch,
            conflicted: false,
            held: None,
        }
    }

    fn conflicted(self) -> Self {
        Ended {
            conflicted: true,
            ..self
        }
    }

    fn failed(summary: &str) -> Self {
        Ended::new(CatchUpResult::Failed, summary, None)
    }
}

pub fn tests_said(passed: bool) -> &'static str {
    if passed {
        "Tests pass."
    } else {
        "Tests don't pass yet."
    }
}

async fn catch_up_cli(tools: &Tools, name: &str, flag: &str) -> Result<String, String> {
    let output = Process::run(&tools.cli(&["ext", "catch-up", name, flag])).await;
    if output.succeeded() {
        Ok(output.text().trim().to_owned())
    } else {
        Err(output.tail(2))
    }
}

async fn tested(tools: &Tools, name: &str) -> Tested {
    let command = tools.cli(&["ext", "catch-up", name, "--test"]);
    let Ok(output) = within(&command, TESTS_WITHIN_MS).await else {
        return Tested { passed: false };
    };
    let last = output.lines.last().cloned().unwrap_or_default();
    serde_json::from_str::<Tested>(&last).unwrap_or(Tested { passed: false })
}

async fn within(command: &Command, limit_ms: u32) -> Result<Output, String> {
    let process = Process::start(command);
    let finished = Box::pin(async move {
        let lines: Vec<String> = futures::StreamExt::collect(process.lines()).await;
        let code = process.exited().await;
        Output { code, lines }
    });
    match select(finished, Box::pin(mozaic_reactor::sleep(limit_ms))).await {
        Either::Left((output, _)) => Ok(output),
        Either::Right(_) => {
            process.kill();
            Err(format!(
                "Your agent took more than {} minutes",
                limit_ms / 60_000
            ))
        }
    }
}

async fn agent_fixed(
    tools: &Tools,
    name: &str,
    worktree: &str,
    model: &str,
    prompt: &str,
) -> Result<String, String> {
    let file = format!("{}/catch-up/{name}.{PROMPT_FILE}", tools.cache());
    std::fs::write(&file, prompt).map_err(|error| format!("couldn't write the prompt: {error}"))?;
    let arguments = catchagent::arguments(&file, model, tools.bin());
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let command = tools.command_in("/bin/sh", &arguments, worktree);
    let output = within(&command, AGENT_WITHIN_MS).await?;
    drop(std::fs::remove_file(&file));
    if !output.succeeded() {
        return Err(format!("Your agent stopped: {}", output.tail(2)));
    }
    catchagent::answer(&output.text())
}

async fn proposed(tools: &Tools, name: &str, began: &Began, model: &str, prompt: &str) -> Ended {
    let (Some(worktree), Some(branch)) = (&began.worktree, &began.branch) else {
        return Ended::failed("Mozaic couldn't make a place to merge in");
    };
    let said = match agent_fixed(tools, name, worktree, model, prompt).await {
        Ok(said) => said,
        Err(reason) => return Ended::failed(&reason),
    };
    let result = tested(tools, name).await;
    if let Err(reason) = catch_up_cli(tools, name, "--ready").await {
        return Ended::failed(&format!("Your agent didn't finish the merge: {reason}"));
    }
    drop(catch_up_cli(tools, name, "--close").await);
    let summary = format!("{said} {}", tests_said(result.passed));
    Ended::new(CatchUpResult::Proposed, &summary, Some(branch.clone()))
}

async fn attempt(tools: &Tools, name: &str, model: &str) -> Ended {
    drop(catch_up_cli(tools, name, "--drop").await);
    let began = match catch_up_cli(tools, name, "--start").await {
        Ok(said) => match serde_json::from_str::<Began>(&said) {
            Ok(began) => began,
            Err(_) => return Ended::failed("Mozaic couldn't read what the merge said"),
        },
        Err(reason) => return Ended::failed(&reason),
    };
    match began.state.as_str() {
        "current" => Ended::new(CatchUpResult::Skipped, "Already up to date", None),
        "conflict" => {
            let prompt = catchagent::prompt(name, true);
            proposed(tools, name, &began, model, &prompt)
                .await
                .conflicted()
        }
        _ => merged(tools, name, &began, model).await,
    }
}

async fn merged(tools: &Tools, name: &str, began: &Began, model: &str) -> Ended {
    let result = tested(tools, name).await;
    if !result.passed {
        let prompt = catchagent::prompt(name, false);
        return proposed(tools, name, began, model, &prompt)
            .await
            .conflicted();
    }
    let refusal = match catch_up_cli(tools, name, "--land").await {
        Ok(_) => return Ended::new(CatchUpResult::Landed, "Merged cleanly. Tests pass.", None),
        Err(refusal) => refusal,
    };
    drop(catch_up_cli(tools, name, "--close").await);
    Ended {
        held: Some(refusal),
        ..Ended::new(
            CatchUpResult::Proposed,
            "Merged cleanly. Tests pass.",
            began.branch.clone(),
        )
    }
}

async fn run(tools: &Tools, yours: &YourExtension, tip: &str, model: &str) -> Result<(), String> {
    let started = CatchUpStarted {
        folder: yours.folder.clone(),
        tip: tip.to_owned(),
    };
    mozaic_reactor::emit(STREAM, &started, None)?;
    progress::reported(&yours.folder).await;
    let ended = attempt(tools, &yours.name, model).await;
    let finished = CatchUpFinished {
        folder: yours.folder.clone(),
        tip: tip.to_owned(),
        outcome: ended.outcome,
        summary: ended.summary.clone(),
        branch: ended.branch.clone(),
    };
    mozaic_reactor::emit(STREAM, &finished, None)?;
    progress::reported(&yours.folder).await;
    crate::catchinbox::tell(&yours.name, &ended).await;
    Ok(())
}

async fn tip_of(tools: &Tools, name: &str) -> Option<String> {
    let output = Process::run(&tools.cli(&["ext", "shipped", name, "--tip"])).await;
    output.succeeded().then(|| output.text().trim().to_owned())
}

async fn check_one(tools: &Tools, folder: &str, settings: &Settings) -> Result<(), String> {
    if !customizing::shipped_checked(tools, folder).await? {
        return Ok(());
    }
    let Some(yours) = customizing::yours_at(folder)? else {
        return Ok(());
    };
    let Some(tip) = tip_of(tools, &yours.name).await else {
        return Ok(());
    };
    let another_running = mozaic_reactor::query(STREAM, &Yours {})?
        .iter()
        .any(|each| {
            each.folder != folder && each.catch_up.as_ref().is_some_and(|state| state.running)
        });
    let check = Check {
        on: settings.catch_up,
        tip: &tip,
        another_running,
    };
    if !catching::due(&yours, &check) {
        return Ok(());
    }
    run(tools, &yours, &tip, &settings.catch_up_model).await
}

pub async fn check_all(tools: Tools) {
    if CHECKING.with(|checking| checking.replace(true)) {
        return;
    }
    let settings: Result<Settings, String> = mozaic_reactor::settings();
    let copies = mozaic_reactor::query(STREAM, &Yours {});
    if let (Ok(settings), Ok(copies)) = (settings, copies)
        && settings.catch_up
    {
        for copy in copies.iter().filter(|each| each.changes.is_some()) {
            if let Err(reason) = check_one(&tools, &copy.folder, &settings).await {
                eprintln!("catching {} up: {reason}", copy.name);
            }
        }
    }
    CHECKING.with(|checking| checking.set(false));
}

pub async fn follow(tools: Tools) {
    loop {
        check_all(tools.clone()).await;
        mozaic_reactor::sleep(RECHECK_EVERY_MS).await;
    }
}

pub fn note_update() {
    UPDATED_AT.with(|at| at.set(crate::suggesting::now()));
}

pub fn within_window(updated_at: u64, now: u64) -> bool {
    updated_at > 0 && now.saturating_sub(updated_at) <= REPAIR_WINDOW_MS
}

async fn checkout_tip(tools: &Tools) -> String {
    let script = "git -C \"$0\" rev-parse HEAD";
    let output = Process::run(&tools.command("/bin/sh", &["-c", script, tools.sdk()])).await;
    output.text().trim().to_owned()
}

async fn repair_attempt(
    tools: &Tools,
    name: &str,
    key: &str,
    problems: &[String],
    model: &str,
) -> Ended {
    drop(catch_up_cli(tools, name, "--drop").await);
    let began = match Process::run(&tools.cli(&["ext", "catch-up", name, "--repair", key])).await {
        output if output.succeeded() => match serde_json::from_str::<Began>(output.text().trim()) {
            Ok(began) => began,
            Err(_) => return Ended::failed("Mozaic couldn't read what the repair said"),
        },
        output if output.text().contains("aren't committed") => {
            return Ended::new(
                CatchUpResult::Skipped,
                "Your folder has changes you haven't committed",
                None,
            );
        }
        output => return Ended::failed(&output.tail(2)),
    };
    let prompt = catchagent::repair_prompt(name, problems);
    proposed(tools, name, &began, model, &prompt).await
}

async fn repair_run(
    tools: &Tools,
    yours: &YourExtension,
    key: &str,
    problems: &[String],
    model: &str,
) -> Result<(), String> {
    let started = RepairStarted {
        folder: yours.folder.clone(),
        key: key.to_owned(),
    };
    mozaic_reactor::emit(STREAM, &started, None)?;
    progress::reported(&yours.folder).await;
    let ended = repair_attempt(tools, &yours.name, key, problems, model).await;
    let finished = RepairFinished {
        folder: yours.folder.clone(),
        key: key.to_owned(),
        outcome: ended.outcome,
        summary: ended.summary.clone(),
        branch: ended.branch.clone(),
    };
    mozaic_reactor::emit(STREAM, &finished, None)?;
    progress::reported(&yours.folder).await;
    crate::catchinbox::tell_repair(&yours.name, &ended).await;
    Ok(())
}

pub async fn after_build(tools: Tools, folder: String, built_before: bool) {
    let settings: Result<Settings, String> = mozaic_reactor::settings();
    let (Ok(settings), Ok(Some(yours))) = (settings, customizing::yours_at(&folder)) else {
        return;
    };
    let Some(first) = catching::first_problem(&yours) else {
        return;
    };
    let key = catching::failure_key(&checkout_tip(&tools).await, first);
    let another_running = mozaic_reactor::query(STREAM, &Yours {})
        .map(|all| {
            all.iter().any(|each| {
                each.folder != folder
                    && [&each.catch_up, &each.repair]
                        .iter()
                        .any(|state| state.as_ref().is_some_and(|state| state.running))
            })
        })
        .unwrap_or(true);
    let check = RepairCheck {
        on: settings.repair,
        key: &key,
        another_running,
        in_window: within_window(UPDATED_AT.with(Cell::get), crate::suggesting::now()),
        built_before,
    };
    if !catching::repair_due(&yours, &check) {
        return;
    }
    if CHECKING.with(|checking| checking.replace(true)) {
        return;
    }
    let problems: Vec<String> = yours
        .last
        .iter()
        .flat_map(|build| &build.problems)
        .map(|problem| match &problem.at {
            Some(at) => format!("{}:{}: {}", at.file, at.line, problem.message),
            None => problem.message.clone(),
        })
        .collect();
    if let Err(reason) = repair_run(&tools, &yours, &key, &problems, &settings.catch_up_model).await
    {
        eprintln!("repairing {}: {reason}", yours.name);
    }
    CHECKING.with(|checking| checking.set(false));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repair_waits_for_a_recent_update_and_not_for_one_that_never_came() {
        assert!(!within_window(0, 5_000));
        assert!(within_window(1_000, 1_000 + REPAIR_WINDOW_MS));
        assert!(!within_window(1_000, 1_001 + REPAIR_WINDOW_MS));
    }

    #[test]
    fn the_tests_are_said_in_plain_words() {
        assert_eq!(tests_said(true), "Tests pass.");
        assert_eq!(tests_said(false), "Tests don't pass yet.");
    }

    #[test]
    fn what_the_cli_prints_for_a_merge_and_a_test_run_is_read() {
        let began: Began = serde_json::from_str(
            r#"{"state":"conflict","tip":"abc","branch":"catch-up/abc","worktree":"/cache/catch-up/git"}"#,
        )
        .unwrap();
        assert_eq!(began.state, "conflict");
        assert_eq!(began.branch.as_deref(), Some("catch-up/abc"));
        let current: Began = serde_json::from_str(r#"{"state":"current","tip":"abc"}"#).unwrap();
        assert!(current.worktree.is_none());
        let tested: Tested =
            serde_json::from_str(r#"{"passed":false,"summary":"1 failed"}"#).unwrap();
        assert!(!tested.passed);
    }
}
