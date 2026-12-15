use mozaic_catalog::{
    Checkout, DropProgress, DropProgressReply, NoteCheckout, NoteCheckoutReply, NoteCoreChanges,
    NoteCoreChangesReply, NoteProgress, NoteProgressReply, Outcome, PrState, Progress, Upstream,
};

use crate::agent_only::for_the_agent_only;
use crate::mozaic_devtools::{
    BuildFinished, Building, ChangedFile, FinishedBuild, LastBuild, Problem, PullRequest,
    PullRequestState, Review, Settings, TestRun, YourExtension, Yours,
};
use crate::names::{day_of, in_days, kept_for, seconds};
use crate::suggesting::now;

const CATALOG: &str = mozaic_catalog::PACKAGE;
const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const SHOWN: usize = 10;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const DEFAULT_NUDGE_DAYS: u32 = 7;
const CORE_CHANGES_EVERY_MS: u32 = 3000;

fn inside(file: &str, folder: &str) -> String {
    file.find(&format!("{folder}/")).map_or_else(
        || file.to_owned(),
        |start| file[start + folder.len() + 1..].to_owned(),
    )
}

fn shown_to_you(build: &FinishedBuild) -> impl Iterator<Item = &Problem> {
    build
        .problems
        .iter()
        .filter(|problem| !for_the_agent_only(problem))
}

pub fn found(build: &FinishedBuild, folder: &str) -> Vec<String> {
    shown_to_you(build)
        .take(SHOWN)
        .map(|problem| match &problem.at {
            Some(at) => format!(
                "{}:{}:{}: {}",
                inside(&at.file, folder),
                at.line,
                at.column,
                problem.message
            ),
            None => problem.message.clone(),
        })
        .collect()
}

fn warnings(count: usize) -> String {
    match count {
        1 => "1 lint warning".to_owned(),
        many => format!("{many} lint warnings"),
    }
}

fn built(build: &FinishedBuild, folder: &str) -> Outcome {
    let problems = found(build, folder);
    let took = format!("Built in {}", seconds(build.ms.0));
    Outcome {
        ok: build.succeeded,
        said: match (build.succeeded, shown_to_you(build).count()) {
            (true, 0) => took,
            (true, count) => format!("{took}, {}", warnings(count)),
            (false, _) => "Its last build failed".to_owned(),
        },
        output: (!problems.is_empty()).then(|| problems.join("\n")),
    }
}

fn tested(run: &TestRun) -> Outcome {
    Outcome {
        ok: run.passed,
        said: run.summary.clone(),
        output: None,
    }
}

fn files(changed: &[ChangedFile]) -> Vec<mozaic_catalog::ChangedFile> {
    changed
        .iter()
        .map(|file| mozaic_catalog::ChangedFile {
            path: file.path.clone(),
            patch: file.patch.clone(),
            added: file.added,
            removed: file.removed,
        })
        .collect()
}

fn said(pull_request: &PullRequest) -> &'static str {
    match (&pull_request.state, &pull_request.review) {
        (PullRequestState::Merged, _) => "Merged",
        (PullRequestState::Closed, _) => "Closed without merging",
        (PullRequestState::Draft, _) => "In draft",
        (PullRequestState::Open, Review::Approved) => "Approved",
        (PullRequestState::Open, Review::ChangesRequested) => "Changes requested",
        (PullRequestState::Open, Review::Waiting) => "Waiting for review",
        (PullRequestState::Open, Review::None) => "Open, not reviewed yet",
    }
}

fn state_of(pull_request: &PullRequest) -> PrState {
    match (&pull_request.state, &pull_request.review) {
        (PullRequestState::Merged, _) => PrState::Merged,
        (PullRequestState::Closed, _) => PrState::Closed,
        (PullRequestState::Draft, _) => PrState::Draft,
        (PullRequestState::Open, Review::Approved) => PrState::Approved,
        (PullRequestState::Open, Review::ChangesRequested) => PrState::ChangesRequested,
        (PullRequestState::Open, Review::Waiting) => PrState::Waiting,
        (PullRequestState::Open, Review::None) => PrState::Open,
    }
}

fn number_of(url: &str) -> Option<u32> {
    let (_, after) = url.rsplit_once("/pull/")?;
    after
        .split(['/', '?', '#'])
        .next()
        .and_then(|number| number.parse().ok())
}

fn upstream(url: &str, pull_request: Option<&PullRequest>) -> Upstream {
    Upstream {
        url: url.to_owned(),
        said: pull_request.map(|seen| said(seen).to_owned()),
        number: number_of(url),
        state: pull_request.map(state_of),
    }
}

fn kept_while_made(made: u64, now: u64, nudge_after: u32) -> String {
    let days = now.saturating_sub(made) / DAY_MS;
    match u32::try_from(days) {
        Ok(days) if days < nudge_after => format!("{days} of {nudge_after} days"),
        _ => kept_for(made, now),
    }
}

fn kept_since(yours: &YourExtension, now: u64, nudge_after: u32) -> Option<String> {
    if yours.changes.is_none() {
        return yours
            .made
            .as_ref()
            .map(|made| kept_while_made(made.0, now, nudge_after));
    }
    let changed = yours
        .changes
        .as_ref()
        .is_some_and(|files| !files.is_empty());
    let since = yours.kept_since.as_ref()?.0;
    changed.then(|| kept_for(since, now))
}

fn in_store(yours: &YourExtension) -> bool {
    yours
        .store_pull_request
        .as_ref()
        .is_some_and(|seen| seen.state == PullRequestState::Merged)
}

#[cfg(test)]
pub fn of(yours: &YourExtension, now: u64) -> Progress {
    nudging(yours, now, DEFAULT_NUDGE_DAYS)
}

pub fn nudging(yours: &YourExtension, now: u64, nudge_after: u32) -> Progress {
    Progress {
        folder: yours.folder.clone(),
        building: yours.building,
        built: yours.last.as_ref().map(|build| built(build, &yours.folder)),
        tested: yours.tested.as_ref().map(tested),
        changes: yours.changes.as_deref().map(files),
        newer: yours.newer.as_deref().map(files),
        upstream: yours
            .offered
            .as_ref()
            .map(|url| upstream(url, yours.pull_request.as_ref())),
        kept: yours.suggested.map(in_days),
        made: yours.made.as_ref().map(|made| day_of(made.0)),
        kept_for: kept_since(yours, now, nudge_after),
        reviewed: yours.reviewed.is_some(),
        ready: yours.ready.clone().filter(|_| yours.changes.is_none()),
        listed: yours
            .listed
            .as_ref()
            .map(|url| upstream(url, yours.store_pull_request.as_ref())),
        in_store: in_store(yours),
        unpushed: yours.unpushed.filter(|_| yours.changes.is_none()),
    }
}

fn nudge_days() -> u32 {
    mozaic_reactor::settings::<Settings>()
        .map_or(DEFAULT_NUDGE_DAYS, |settings| settings.days_before_a_nudge)
}

async fn noted(progress: Progress) -> Result<(), String> {
    match mozaic_reactor::request(CATALOG, &NoteProgress { progress }).await? {
        NoteProgressReply::Ok { .. } => Ok(()),
        NoteProgressReply::Err { value } => Err(value),
    }
}

async fn dropped(folder: &str) -> Result<(), String> {
    let folder = folder.to_owned();
    match mozaic_reactor::request(CATALOG, &DropProgress { folder }).await? {
        DropProgressReply::Ok { .. } => Ok(()),
        DropProgressReply::Err { value } => Err(value),
    }
}

pub async fn reported(folder: &str) {
    let told = match mozaic_reactor::query(STREAM, &Yours {}) {
        Ok(yours) => match yours.iter().find(|each| each.folder == folder) {
            Some(yours) => noted(nudging(yours, now(), nudge_days())).await,
            None => dropped(folder).await,
        },
        Err(reason) => Err(reason),
    };
    if let Err(reason) = told {
        eprintln!("couldn't tell the catalog how {folder} is doing: {reason}");
    }
    crate::reads::reported(folder).await;
}

fn checked(build: &BuildFinished) -> Outcome {
    Outcome {
        ok: build.succeeded,
        said: if build.succeeded {
            format!("Built in {}", seconds(build.ms.0))
        } else {
            build.summary.clone()
        },
        output: None,
    }
}

async fn noted_checkout() -> Result<(), String> {
    let settings: Settings = mozaic_reactor::settings()?;
    let folder = settings.checkout.trim();
    let checkout = if folder.is_empty() {
        None
    } else {
        Some(Checkout {
            folder: folder.to_owned(),
            building: mozaic_reactor::query(STREAM, &Building {})?,
            built: mozaic_reactor::query(STREAM, &LastBuild {})?
                .as_ref()
                .map(checked),
        })
    };
    match mozaic_reactor::request(CATALOG, &NoteCheckout { checkout }).await? {
        NoteCheckoutReply::Ok { .. } => Ok(()),
        NoteCheckoutReply::Err { value } => Err(value),
    }
}

pub async fn checkout() {
    if let Err(reason) = noted_checkout().await {
        eprintln!("couldn't tell the catalog about the checkout: {reason}");
    }
}

async fn noted_core_changes(checkout: Option<String>) -> Result<(), String> {
    match mozaic_reactor::request(CATALOG, &NoteCoreChanges { checkout }).await? {
        NoteCoreChangesReply::Ok { .. } => Ok(()),
        NoteCoreChangesReply::Err { value } => Err(value),
    }
}

pub async fn follow_core_changes(sdk: String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut told: Option<Option<String>> = None;
    loop {
        match mozaic_reactor::settings::<Settings>() {
            Ok(settings) => {
                let now = crate::checkout::core_root(&settings, &sdk, &home);
                if told.as_ref() != Some(&now) {
                    match noted_core_changes(now.clone()).await {
                        Ok(()) => told = Some(now),
                        Err(reason) => {
                            eprintln!("couldn't tell the catalog where core changes go: {reason}");
                        }
                    }
                }
            }
            Err(reason) => eprintln!("reading Core changes: {reason}"),
        }
        mozaic_reactor::sleep(CORE_CHANGES_EVERY_MS).await;
    }
}

pub async fn all() {
    let yours = match mozaic_reactor::query(STREAM, &Yours {}) {
        Ok(yours) => yours,
        Err(reason) => return eprintln!("couldn't list your extensions for the catalog: {reason}"),
    };
    for each in &yours {
        if let Err(reason) = noted(nudging(each, now(), nudge_days())).await {
            eprintln!(
                "couldn't tell the catalog how {} is doing: {reason}",
                each.folder
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use mozaic_common::ContentRef;
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_devtools::Location;

    const NOW: u64 = 1_796_731_200_000;
    const DAY: u64 = 24 * 60 * 60 * 1000;

    fn yours() -> YourExtension {
        YourExtension {
            name: "git".into(),
            folder: "/me/extensions/git".into(),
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
        }
    }

    #[test]
    fn how_long_a_change_was_kept_is_told_once_mozaic_suggested_offering_it() {
        assert_eq!(of(&yours(), NOW).kept, None);
        let suggested = YourExtension {
            suggested: Some(8),
            ..yours()
        };
        assert_eq!(of(&suggested, NOW).kept.as_deref(), Some("8 days"));
    }

    #[test]
    fn a_failed_build_says_where_and_a_pull_request_says_what_github_said() {
        let failing = YourExtension {
            last: Some(FinishedBuild {
                succeeded: false,
                problems: vec![Problem {
                    message: "expected `Row`, found `Action`".into(),
                    at: Some(Location {
                        file: "/me/extensions/git/src/page.rs".into(),
                        line: 146,
                        column: 9,
                    }),
                }],
                ms: U64(1200),
            }),
            tested: Some(TestRun {
                passed: true,
                summary: "test result: ok. 5 passed".into(),
            }),
            offered: Some("https://github.com/autumn-air/mozaic/pull/142".into()),
            pull_request: Some(PullRequest {
                url: "https://github.com/autumn-air/mozaic/pull/142".into(),
                title: "git: say the remote".into(),
                state: PullRequestState::Open,
                review: Review::Waiting,
            }),
            changes: Some(vec![ChangedFile {
                path: "src/prompt.rs".into(),
                patch: ContentRef {
                    hash: "abc".into(),
                    bytes: U64(10),
                },
                added: 9,
                removed: 3,
            }]),
            ..yours()
        };
        let progress = of(&failing, NOW);
        let built = progress.built.unwrap();
        assert!(!built.ok);
        assert_eq!(built.said, "Its last build failed");
        assert_eq!(
            built.output.as_deref(),
            Some("src/page.rs:146:9: expected `Row`, found `Action`")
        );
        let symlinked = FinishedBuild {
            succeeded: true,
            problems: vec![Problem {
                message: "`me:git/seen` has no doc comment (docs)".into(),
                at: Some(Location {
                    file: "/private/me/extensions/git/wit/git.wit".into(),
                    line: 9,
                    column: 3,
                }),
            }],
            ms: U64(4200),
        };
        let warned = of(
            &YourExtension {
                last: Some(symlinked),
                ..yours()
            },
            NOW,
        )
        .built
        .unwrap();
        assert_eq!(warned.said, "Built in 4.2 s, 1 lint warning");
        assert_eq!(
            warned.output.as_deref(),
            Some("wit/git.wit:9:3: `me:git/seen` has no doc comment (docs)")
        );
        let noted = FinishedBuild {
            succeeded: true,
            problems: vec![Problem {
                message: "blocks[1].code.language: a code block with no language (design)".into(),
                at: Some(Location {
                    file: "/private/me/extensions/git/fixtures/list.blocks.json".into(),
                    line: 1,
                    column: 1,
                }),
            }],
            ms: U64(4200),
        };
        let quiet = of(
            &YourExtension {
                last: Some(noted),
                ..yours()
            },
            NOW,
        )
        .built
        .unwrap();
        assert_eq!(quiet.said, "Built in 4.2 s");
        assert_eq!(quiet.output, None);
        assert_eq!(progress.tested.unwrap().said, "test result: ok. 5 passed");
        assert_eq!(progress.changes.unwrap()[0].added, 9);
        assert_eq!(progress.newer, None);
        assert_eq!(
            progress.upstream.unwrap().said.as_deref(),
            Some("Waiting for review")
        );
    }

    #[test]
    fn a_build_that_worked_says_how_long_it_took() {
        let built = of(
            &YourExtension {
                last: Some(FinishedBuild {
                    succeeded: true,
                    problems: Vec::new(),
                    ms: U64(219),
                }),
                ..yours()
            },
            NOW,
        )
        .built
        .unwrap();
        assert_eq!(
            (built.ok, built.said.as_str(), built.output),
            (true, "Built in 219 ms", None)
        );
    }

    fn pull_request(state: PullRequestState, review: Review) -> PullRequest {
        PullRequest {
            url: "https://github.com/autumn-air/mozaic/pull/142".into(),
            title: "git: say the remote".into(),
            state,
            review,
        }
    }

    fn offered_with(pull_request: Option<PullRequest>) -> Progress {
        of(
            &YourExtension {
                offered: Some("https://github.com/autumn-air/mozaic/pull/142".into()),
                pull_request,
                ..yours()
            },
            NOW,
        )
    }

    #[test]
    fn the_pull_requests_number_and_state_come_with_what_github_said() {
        let waiting = offered_with(Some(pull_request(PullRequestState::Open, Review::Waiting)))
            .upstream
            .unwrap();
        assert_eq!(waiting.number, Some(142));
        assert_eq!(waiting.state, Some(PrState::Waiting));
        let unchecked = offered_with(None).upstream.unwrap();
        assert_eq!((unchecked.number, unchecked.state), (Some(142), None));
        assert_eq!(unchecked.said, None);
        let states = [
            (PullRequestState::Open, Review::None, PrState::Open),
            (PullRequestState::Open, Review::Approved, PrState::Approved),
            (
                PullRequestState::Open,
                Review::ChangesRequested,
                PrState::ChangesRequested,
            ),
            (PullRequestState::Draft, Review::Waiting, PrState::Draft),
            (PullRequestState::Merged, Review::Approved, PrState::Merged),
            (PullRequestState::Closed, Review::None, PrState::Closed),
        ];
        for (state, review, expected) in states {
            let upstream = offered_with(Some(pull_request(state, review)))
                .upstream
                .unwrap();
            assert_eq!(upstream.state, Some(expected));
        }
        assert_eq!(number_of("https://example.com/not-a-pull-request"), None);
        assert_eq!(number_of("https://github.com/a/b/pull/7/files"), Some(7));
    }

    #[test]
    fn when_it_was_made_and_how_long_its_changes_were_kept_come_before_any_nudge() {
        let changed = ChangedFile {
            path: "src/prompt.rs".into(),
            patch: ContentRef {
                hash: "abc".into(),
                bytes: U64(10),
            },
            added: 1,
            removed: 0,
        };
        let copy = YourExtension {
            made: Some(U64(NOW - 3 * DAY)),
            kept_since: Some(U64(NOW - 3 * DAY - 5)),
            changes: Some(vec![changed]),
            ..yours()
        };
        let progress = of(&copy, NOW);
        assert_eq!(progress.made.as_deref(), Some("Dec 5"));
        assert_eq!(progress.kept_for.as_deref(), Some("3 days"));
        assert_eq!(progress.kept, None);
        let reverted = YourExtension {
            changes: Some(Vec::new()),
            ..copy
        };
        assert_eq!(of(&reverted, NOW).kept_for, None);
        assert_eq!(of(&yours(), NOW).made, None);
    }

    #[test]
    fn what_you_made_has_been_kept_since_it_was_made_and_a_copy_since_its_changes() {
        let own = YourExtension {
            made: Some(U64(NOW - 3 * DAY)),
            ..yours()
        };
        assert_eq!(of(&own, NOW).kept_for.as_deref(), Some("3 of 7 days"));
        assert_eq!(nudging(&own, NOW, 3).kept_for.as_deref(), Some("3 days"));
        let later = YourExtension {
            made: Some(U64(NOW - 9 * DAY)),
            ..yours()
        };
        assert_eq!(of(&later, NOW).kept_for.as_deref(), Some("9 days"));
        let today = YourExtension {
            made: Some(U64(NOW - 5)),
            ..yours()
        };
        assert_eq!(of(&today, NOW).kept_for.as_deref(), Some("0 of 7 days"));
        assert_eq!(of(&yours(), NOW).kept_for, None);
    }

    #[test]
    fn the_stores_check_and_pull_request_fill_ready_and_listed_for_what_you_made() {
        let own = of(&yours(), NOW);
        assert_eq!((own.ready, own.listed, own.in_store), (None, None, false));
        let checked = YourExtension {
            ready: Some(vec!["no picture in ABOUT.md".into()]),
            ..yours()
        };
        assert_eq!(
            of(&checked, NOW).ready,
            Some(vec!["no picture in ABOUT.md".to_owned()])
        );
        let proposed = YourExtension {
            ready: Some(Vec::new()),
            listed: Some("https://github.com/autumn-air/mozaic/pull/9".into()),
            ..yours()
        };
        let progress = of(&proposed, NOW);
        assert_eq!(progress.ready, Some(Vec::new()));
        let listed = progress.listed.unwrap();
        assert_eq!((listed.number, listed.state), (Some(9), None));
        assert!(!progress.in_store);
        let merged = YourExtension {
            store_pull_request: Some(PullRequest {
                url: "https://github.com/autumn-air/mozaic/pull/9".into(),
                title: "List queue in the store".into(),
                state: PullRequestState::Merged,
                review: Review::Approved,
            }),
            ..proposed
        };
        let progress = of(&merged, NOW);
        assert!(progress.in_store);
        assert_eq!(progress.listed.unwrap().state, Some(PrState::Merged));
    }

    #[test]
    fn the_commits_waiting_are_told_for_what_you_made_and_never_for_a_copy() {
        let waiting = YourExtension {
            unpushed: Some(2),
            ..yours()
        };
        assert_eq!(of(&waiting, NOW).unpushed, Some(2));
        let copy = YourExtension {
            changes: Some(Vec::new()),
            ..waiting
        };
        assert_eq!(of(&copy, NOW).unpushed, None);
    }

    #[test]
    fn a_copy_is_never_ready_to_share() {
        let copy = YourExtension {
            changes: Some(Vec::new()),
            ready: Some(Vec::new()),
            ..yours()
        };
        assert_eq!(of(&copy, NOW).ready, None);
    }

    #[test]
    fn a_review_counts_for_the_round_until_the_pull_request_is_made() {
        assert!(!of(&yours(), NOW).reviewed);
        let reviewed = YourExtension {
            reviewed: Some(U64(NOW)),
            ..yours()
        };
        assert!(of(&reviewed, NOW).reviewed);
    }
}
