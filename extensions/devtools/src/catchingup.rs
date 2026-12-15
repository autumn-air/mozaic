use std::cell::Cell;

use futures::future::{Either, select};
use mozaic_reactor::{Command, Output, Process};
use serde::Deserialize;

use crate::catchagent;
use crate::catching::{self, Check};
use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{
    CatchUpFinished, CatchUpResult, CatchUpStarted, Settings, YourExtension, Yours,
};
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const RECHECK_EVERY_MS: u32 = 10 * 60 * 1000;
const AGENT_WITHIN_MS: u32 = 15 * 60 * 1000;
const PROMPT_FILE: &str = "prompt.txt";

thread_local! {
    static CHECKING: Cell<bool> = const { Cell::new(false) };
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
}

impl Ended {
    fn new(outcome: CatchUpResult, summary: &str, branch: Option<String>) -> Self {
        Ended {
            outcome,
            summary: summary.to_owned(),
            branch,
            conflicted: false,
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
    let output = Process::run(&tools.cli(&["ext", "catch-up", name, "--test"])).await;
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
    conflicted: bool,
) -> Result<String, String> {
    let file = format!("{}/catch-up/{name}.{PROMPT_FILE}", tools.cache());
    std::fs::write(&file, catchagent::prompt(name, conflicted))
        .map_err(|error| format!("couldn't write the prompt: {error}"))?;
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

async fn proposed(
    tools: &Tools,
    name: &str,
    began: &Began,
    model: &str,
    conflicted: bool,
) -> Ended {
    let (Some(worktree), Some(branch)) = (&began.worktree, &began.branch) else {
        return Ended::failed("Mozaic couldn't make a place to merge in");
    };
    let said = match agent_fixed(tools, name, worktree, model, conflicted).await {
        Ok(said) => said,
        Err(reason) => return Ended::failed(&reason),
    };
    let result = tested(tools, name).await;
    if let Err(reason) = catch_up_cli(tools, name, "--ready").await {
        return Ended::failed(&format!("Your agent didn't finish the merge: {reason}"));
    }
    drop(catch_up_cli(tools, name, "--close").await);
    let summary = format!("{said} {}", tests_said(result.passed));
    Ended::new(CatchUpResult::Proposed, &summary, Some(branch.clone())).conflicted()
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
        "conflict" => proposed(tools, name, &began, model, true).await,
        _ => merged(tools, name, &began, model).await,
    }
}

async fn merged(tools: &Tools, name: &str, began: &Began, model: &str) -> Ended {
    let result = tested(tools, name).await;
    if !result.passed {
        return proposed(tools, name, began, model, false).await;
    }
    if catch_up_cli(tools, name, "--land").await.is_ok() {
        return Ended::new(CatchUpResult::Landed, "Merged cleanly. Tests pass.", None);
    }
    drop(catch_up_cli(tools, name, "--close").await);
    Ended::new(
        CatchUpResult::Proposed,
        "Merged cleanly. Tests pass.",
        began.branch.clone(),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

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
