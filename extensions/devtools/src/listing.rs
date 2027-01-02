use mozaic_reactor::Process;
use serde::Deserialize;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{
    ListInStore, Listed, PullRequest, PullRequestState, StoreChecked, StorePullRequestSeen,
    YourExtension, Yours,
};
use crate::names::folder_name;
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const LISTED: &str = "mozaic.listed";
const CHECK_EVERY_MS: u64 = 10 * 60 * 1000;
const FOLLOW_EVERY_MS: u32 = 10 * 60 * 1000;
const LISTED_EVERY_MS: u32 = 5000;
const LISTED_TRIES: u32 = 720;
const LISTING: &str = "I'd like to list my {name} extension in Mozaic's store, so other people can add it.\n\nFirst check whether one that already does this job exists, before you make anything: read what {name} does (`mozaic guide {name}` and its `ABOUT.md`), then look at the extensions I already have (`mozaic ext list`, and `mozaic guide` for what each does) and at the store's list, the Extensions section of `docs/extensions/store.md` in the store's repository (`gh api repos/autumn-air/mozaic/contents/docs/extensions/store.md`, unless `MOZAIC_UPSTREAM` or devtools' Upstream setting names another repository). If one already does the job, tell me which, recommend adding what {name} does to it with Make a PR… instead, and ask me before you go on. If you find nothing, say so and go ahead.{renaming}\n\nThen get {name} ready. Run `mozaic ext list-in-store {name} --check`, which says each thing still missing, and fix each one: make it a git repository and commit it (`git init`); make a public GitHub repository for it with `gh repo create` (with `--source . --remote origin --push`) and give it a one-line description (`gh repo edit --description`); put a picture or two in `ABOUT.md` that show what it does, as screenshots saved in its folder and linked with `![what it shows](file.png)`, under a first sentence that says in plain words what it does; and push every commit. Run the check again until no line it prints has a `need`; a line with `advice` is optional.\n\nNext, unless its newest GitHub release already has this version's files, make one that does, so people can add {name} without git or Rust: run `mozaic ext pack` in its folder and follow what it prints to attach both files to a GitHub release. Skip the `mozaic ext add` it suggests trying first, since Mozaic won't add those files while I have my own copy, and leave my folder where it is. Show me the `gh release create` command it prints, and ask me before you run it, since it publishes the release. If I say no, or the files can't be made, go on without a release and tell me why.\n\nThen run `mozaic ext list-in-store {name}` and tell me the pull request's address, or what stopped it. Ask me when you can't tell what I mean.";
const RENAMING: &str = "\n\n{name}'s package name, `{package}`, starts with `mozaic:`, which is Mozaic's own. Renaming a package starts what it has recorded over (its board, if it has one, begins again), so tell me that, and ask me before you rename it.";

#[derive(Deserialize)]
struct Missing {
    need: String,
}

fn phrase(need: &str) -> String {
    match need {
        "git" => "not a git repository yet",
        "github" => "no GitHub repository yet",
        "public" => "its GitHub repository isn't public",
        "description" => "no description on GitHub",
        "picture" => "no picture in ABOUT.md",
        "package" => "a package name that starts with mozaic:",
        "pushed" => "changes not on GitHub yet",
        other => other,
    }
    .to_owned()
}

pub fn missing_in(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<Missing>(line).ok())
        .map(|missing| phrase(&missing.need))
        .collect()
}

pub fn check_due(last: Option<u64>, now_ms: u64) -> bool {
    last.is_none_or(|last| now_ms.saturating_sub(last) >= CHECK_EVERY_MS)
}

pub fn listing(name: &str, package: Option<&str>) -> String {
    let renaming = package
        .filter(|package| package.starts_with("mozaic:"))
        .map(|package| {
            RENAMING
                .replace("{name}", name)
                .replace("{package}", package)
        })
        .unwrap_or_default();
    LISTING
        .replace("{renaming}", &renaming)
        .replace("{name}", name)
}

fn own(yours: &YourExtension) -> bool {
    yours.changes.is_none()
}

fn in_the_store(yours: &YourExtension) -> bool {
    yours
        .store_pull_request
        .as_ref()
        .is_some_and(|seen| seen.state == PullRequestState::Merged)
}

fn closed(yours: &YourExtension) -> bool {
    yours.store_pull_request.as_ref().is_some_and(|seen| {
        matches!(
            seen.state,
            PullRequestState::Merged | PullRequestState::Closed
        )
    })
}

pub async fn checked(tools: Tools, folder: String) {
    if let Err(reason) = store_checked(&tools, &folder).await {
        eprintln!("checking whether {folder} is ready for the store: {reason}");
    }
}

async fn store_checked(tools: &Tools, folder: &str) -> Result<(), String> {
    let name = folder_name(folder);
    let output = Process::run(&tools.cli(&["ext", "list-in-store", &name, "--check"])).await;
    if !output.succeeded() {
        return Err(output.tail(1));
    }
    let missing = missing_in(&output.text());
    let unchanged =
        customizing::yours_at(folder)?.is_some_and(|yours| yours.ready.as_ref() == Some(&missing));
    if !unchanged {
        let checked = StoreChecked {
            folder: folder.to_owned(),
            missing,
        };
        mozaic_reactor::emit(STREAM, &checked, None)?;
        progress::reported(folder).await;
    }
    Ok(())
}

async fn seen_store_pull_request(
    tools: &Tools,
    yours: &YourExtension,
    url: &str,
) -> Result<(), String> {
    let output = Process::run(&tools.cli(&["ext", "listed", &yours.name, "--url", url])).await;
    if !output.succeeded() {
        return Err(output.tail(1));
    }
    let seen: PullRequest =
        serde_json::from_str(&output.text()).map_err(|error| format!("{error}"))?;
    if yours.store_pull_request.as_ref() != Some(&seen) {
        let recorded = StorePullRequestSeen {
            folder: yours.folder.clone(),
            pull_request: seen,
        };
        mozaic_reactor::emit(STREAM, &recorded, None)?;
        progress::reported(&yours.folder).await;
    }
    Ok(())
}

async fn listed_followed(tools: &Tools, folder: &str) -> Result<(), String> {
    let Some(yours) = customizing::yours_at(folder)? else {
        return Ok(());
    };
    let Some(url) = customizing::config_url(tools, &yours.name, LISTED).await else {
        return Ok(());
    };
    if yours.listed.as_ref() != Some(&url) {
        let listed = Listed {
            folder: folder.to_owned(),
            url: url.clone(),
        };
        mozaic_reactor::emit(STREAM, &listed, None)?;
        progress::reported(folder).await;
    }
    let Some(yours) = customizing::yours_at(folder)? else {
        return Ok(());
    };
    if closed(&yours) {
        return Ok(());
    }
    seen_store_pull_request(tools, &yours, &url).await
}

async fn followed(tools: &Tools, yours: &YourExtension) -> Result<(), String> {
    crate::pushing::counted(tools, &yours.folder).await?;
    if !in_the_store(yours) {
        store_checked(tools, &yours.folder).await?;
    }
    listed_followed(tools, &yours.folder).await
}

pub async fn follow_listed(tools: Tools) {
    loop {
        match mozaic_reactor::query(STREAM, &Yours {}) {
            Ok(yours) => {
                for each in yours.iter().filter(|each| own(each)) {
                    if let Err(reason) = followed(&tools, each).await {
                        eprintln!("following {}'s listing: {reason}", each.name);
                    }
                }
            }
            Err(reason) => eprintln!("listing your extensions for the store: {reason}"),
        }
        mozaic_reactor::sleep(FOLLOW_EVERY_MS).await;
    }
}

async fn listing_followed(tools: Tools, name: String, before: Option<String>) {
    let folder = tools.folder(&name);
    for _ in 0..LISTED_TRIES {
        mozaic_reactor::sleep(LISTED_EVERY_MS).await;
        let found = customizing::config_url(&tools, &name, LISTED)
            .await
            .filter(|url| before.as_ref() != Some(url));
        if found.is_none() {
            continue;
        }
        if let Err(reason) = listed_followed(&tools, &folder).await {
            eprintln!("recording {name}'s store pull request: {reason}");
        }
        return;
    }
}

pub async fn list(tools: Tools, name: String, id: String) {
    customizing::answer::<ListInStore>(&id, asked(&tools, &name).await);
}

async fn asked(tools: &Tools, name: &str) -> Result<String, String> {
    let folder = tools.folder(name);
    let yours = customizing::yours_at(&folder)?
        .ok_or_else(|| format!("{name} isn't one of your extensions"))?;
    if !own(&yours) {
        return Err(format!(
            "{name} is your copy of one of Mozaic's extensions: Make a PR… offers its change back"
        ));
    }
    let before = customizing::config_url(tools, name, LISTED).await;
    let terminal = customizing::started_terminal(name, &folder).await?;
    let package = customizing::package_of(&folder).ok();
    customizing::prompted(&terminal, &folder, listing(name, package.as_deref())).await?;
    mozaic_reactor::spawn(listing_followed(tools.clone(), name.to_owned(), before));
    Ok(format!(
        "Asked your agent to check the store, then get {name} ready and list it, in the terminal in its folder"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_checks_the_store_and_your_extensions_first_then_says_what_to_ready() {
        let asked = listing("pr-board", Some("me:pr-board"));
        let check = asked.find("check whether one that already does this job exists");
        let ready = asked.find("Then get pr-board ready");
        assert!(check.is_some() && ready.is_some() && check < ready);
        assert!(asked.contains("`mozaic ext list`,"));
        assert!(asked.contains("docs/extensions/store.md"));
        assert!(asked.contains("recommend adding what pr-board does to it with Make a PR…"));
        assert!(asked.contains("ask me before you go on"));
        for step in [
            "`git init`",
            "`gh repo create`",
            "`gh repo edit --description`",
            "`ABOUT.md`",
            "push every commit",
            "`mozaic ext list-in-store pr-board --check`",
        ] {
            assert!(asked.contains(step), "{step}");
        }
        assert!(asked.contains(
            "Then run `mozaic ext list-in-store pr-board` and tell me the pull request's address, or what stopped it."
        ));
        assert!(asked.contains("Run the check again until no line it prints has a `need`"));
        assert!(!asked.contains('{'));
    }

    #[test]
    fn the_prompt_attaches_a_release_after_the_fixes_and_asks_before_publishing_it() {
        let asked = listing("pr-board", Some("me:pr-board"));
        let steps = [
            "push every commit",
            "Run the check again",
            "without git or Rust",
            "run `mozaic ext pack` in its folder and follow what it prints",
            "`gh release create`",
            "ask me before you run it",
            "If I say no",
            "Then run `mozaic ext list-in-store pr-board`",
        ]
        .map(|step| asked.find(step).unwrap_or_else(|| panic!("{step}")));
        assert!(steps.is_sorted(), "{steps:?}");
        assert!(asked.contains("attach both files to a GitHub release"));
        assert!(asked.contains("Skip the `mozaic ext add` it suggests trying first"));
        assert!(asked.contains("leave my folder where it is"));
    }

    #[test]
    fn a_mozaic_name_says_renaming_starts_its_board_over_and_asks() {
        let queue = listing("queue", Some("mozaic:queue"));
        assert!(queue.contains("starts with `mozaic:`"));
        assert!(queue.contains("Renaming a package starts what it has recorded over"));
        assert!(queue.contains("ask me before you rename it"));
        assert!(!queue.contains('{'));
        for other in [Some("me:queue"), None] {
            assert!(!listing("queue", other).contains("Renaming"));
        }
    }

    #[test]
    fn the_checks_lines_become_short_words_for_ready_to_share() {
        let said = "{\"need\":\"picture\",\"said\":\"ABOUT.md has no picture yet\"}\nnoise from gh\n{\"need\":\"pushed\",\"said\":\"1 commit isn't on GitHub yet\"}\n";
        assert_eq!(
            missing_in(said),
            ["no picture in ABOUT.md", "changes not on GitHub yet"]
        );
        let advised =
            "{\"advice\":\"release\",\"said\":\"optional: it has no GitHub release yet\"}\n";
        assert!(missing_in(advised).is_empty());
        assert_eq!(missing_in(&format!("{said}{advised}")), missing_in(said));
        assert!(missing_in("").is_empty());
        assert_eq!(phrase("something-new"), "something-new");
    }

    #[test]
    fn the_check_runs_after_a_build_at_most_every_ten_minutes() {
        let minute = 60 * 1000;
        assert!(check_due(None, 5));
        assert!(!check_due(Some(0), 9 * minute));
        assert!(check_due(Some(0), 10 * minute));
    }

    #[test]
    fn only_what_isnt_a_copy_is_listed_and_a_merged_store_pull_request_puts_it_in_the_store() {
        let mut yours = YourExtension {
            name: "queue".into(),
            folder: "/yours/queue".into(),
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
        };
        assert!(own(&yours));
        assert!(!in_the_store(&yours) && !closed(&yours));
        yours.changes = Some(Vec::new());
        assert!(!own(&yours));
    }
}
