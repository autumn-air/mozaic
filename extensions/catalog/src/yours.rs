use std::path::Path;

use mozaic_ui::{
    Action, Banner, Block, Check, Checklist, Diff, Does, Emphasis, Entry, Group, GroupArrangement,
    SectionHeading, Sent, Tone,
};
use serde_json::json;

use crate::mozaic_catalog::{
    ChangedFile, Extension, PrState, Progress, ReviewComment, Source, Upstream,
};
use crate::page::{Part, part_pkg};

const TEST: &str = "mozaic:devtools/run-tests";
const OFFER: &str = "mozaic:devtools/offer-upstream";
pub const SHOW_WEB: &str = "mozaic:web/show";
const FIX: &str = "mozaic:devtools/fix";
const MERGE: &str = "mozaic:devtools/merge";
const RESET: &str = "mozaic:devtools/reset";
const CHANGE: &str = "mozaic:devtools/change-copy";
const SHOW: &str = "show";
const SHOW_REQUEST: &str = "mozaic:catalog/show";
const OPEN_AT: &str = "mozaic:file/open-at";
const SPOTS: usize = 5;
const UNDER_A_DAY: &str = "under a day";
const LIST: &str = "mozaic:devtools/list-in-store";
const ON_ITS_WAY: &str = "On its way to the store";
const LIST_LABEL: &str = "List it in the store…";
const PUSH: &str = "mozaic:devtools/push-to-github";
const PUSH_LABEL: &str = "Push to GitHub…";
const IN_THE_STORE: &str = "In the store";
const STORE_PR_MADE: &str = "Store PR made";
const OTHERS_COULD_USE_IT: &str = "Others could use it";
const BESIDE: &str = "Open beside your agent ›";
const PR_MADE: &str = "PR made";
const PR_OPEN: &str = "PR open";
const PR_APPROVED: &str = "PR approved";
const PR_MERGED: &str = "PR merged";
const PR_CLOSED: &str = "PR closed";
const CHANGES_ASKED: &str = "Changes asked";
const ANSWER: &str = "mozaic:devtools/answer-comments";
const ANSWER_LABEL: &str = "Ask your agent to answer them";

use crate::folder;
pub use crate::folder::name as folder_name;

pub fn of<'a>(extension: &Extension, progress: &'a [Progress]) -> Option<&'a Progress> {
    if extension.source == Source::Shipped {
        return None;
    }
    progress
        .iter()
        .find(|each| folder::same(&each.folder, &extension.folder))
}

pub fn needs(progress: &Progress) -> Option<(Tone, &'static str)> {
    if progress.built.as_ref().is_some_and(|built| !built.ok) {
        return Some((Tone::Bad, "Its last build failed"));
    }
    if progress.tested.as_ref().is_some_and(|tested| !tested.ok) {
        return Some((Tone::Bad, "Tests failed"));
    }
    if progress
        .newer
        .as_ref()
        .is_some_and(|newer| !newer.is_empty())
    {
        return Some((Tone::Warn, "Mozaic's update to merge"));
    }
    None
}

fn asking(label: &str, request: &str, name: &str, confirm: Option<String>) -> Action {
    Action {
        label: label.to_owned(),
        request: request.to_owned(),
        payload: json!({ "name": name }).to_string(),
        strm: None,
        confirm,
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn open_on_github(upstream: &Upstream) -> Action {
    Action {
        payload: json!({ "url": upstream.url }).to_string(),
        ..asking("Open on GitHub", SHOW_WEB, "", None)
    }
}

pub fn changed(progress: &Progress) -> bool {
    progress
        .changes
        .as_ref()
        .is_some_and(|files| !files.is_empty())
}

pub fn change_it(extension: &Extension) -> Action {
    asking(
        "Change it with your agent…",
        CHANGE,
        folder_name(&extension.folder),
        None,
    )
}

pub fn pr_word(upstream: &Upstream) -> &'static str {
    match upstream.state {
        Some(PrState::ChangesRequested) => CHANGES_ASKED,
        Some(PrState::Approved) => PR_APPROVED,
        Some(PrState::Merged) => PR_MERGED,
        Some(PrState::Closed) => PR_CLOSED,
        Some(PrState::Draft | PrState::Open | PrState::Waiting) | None => PR_OPEN,
    }
}

pub fn asked(progress: &Progress) -> bool {
    progress
        .upstream
        .as_ref()
        .is_some_and(|upstream| upstream.state == Some(PrState::ChangesRequested))
}

pub fn edge(progress: &Progress) -> Option<Tone> {
    asked(progress).then_some(Tone::Warn)
}

pub fn pr_tone(upstream: &Upstream) -> Tone {
    match upstream.state {
        Some(PrState::ChangesRequested | PrState::Closed) => Tone::Warn,
        Some(PrState::Approved | PrState::Merged) => Tone::Ok,
        Some(PrState::Draft | PrState::Open | PrState::Waiting) | None => Tone::Info,
    }
}

fn merged(progress: &Progress) -> bool {
    progress
        .upstream
        .as_ref()
        .is_some_and(|upstream| upstream.state == Some(PrState::Merged))
}

pub fn row_word(progress: &Progress) -> Option<(Tone, String)> {
    if progress.building {
        return Some((Tone::Info, "Building".to_owned()));
    }
    if let Some(upstream) = &progress.upstream {
        return Some((pr_tone(upstream), pr_word(upstream).to_owned()));
    }
    if !changed(progress) {
        return None;
    }
    let word = match progress.kept_for.as_deref() {
        Some(kept) if kept != UNDER_A_DAY => format!("Kept {kept}"),
        _ => "Changed".to_owned(),
    };
    Some((Tone::Info, word))
}

pub fn own_row_word(progress: &Progress) -> Option<(Tone, String)> {
    if let Some(count) = progress.unpushed.filter(|count| *count > 0) {
        return Some((Tone::Info, format!("{count} to push")));
    }
    progress
        .in_store
        .then(|| (Tone::Ok, IN_THE_STORE.to_owned()))
}

pub fn menu(extension: &Extension, progress: &Progress) -> Vec<Entry> {
    let pull_request = progress.upstream.iter().map(|upstream| Entry {
        label: "View pull request".to_owned(),
        description: upstream.said.clone(),
        current: false,
        does: Does::Link {
            value: upstream.url.clone(),
        },
        fold: None,
        shortcut: None,
    });
    let undo = extension.replaces_shipped.then(|| Entry {
        label: "Undo your changes…".to_owned(),
        description: None,
        current: false,
        does: Does::Request(Sent {
            request: SHOW.to_owned(),
            payload: json!({ "pkg": part_pkg(Part::Undo, &extension.pkg) }).to_string(),
        }),
        fold: None,
        shortcut: None,
    });
    pull_request.chain(undo).collect()
}

fn summary(files: &[ChangedFile]) -> String {
    let added: u32 = files.iter().map(|file| file.added).sum();
    let removed: u32 = files.iter().map(|file| file.removed).sum();
    let count = match files.len() {
        1 => "1 file".to_owned(),
        many => format!("{many} files"),
    };
    format!("{count}, +{added} −{removed}")
}

fn spots(output: &str, folder: &str) -> Vec<Action> {
    output
        .lines()
        .filter_map(|line| {
            let (place, _) = line.split_once(": ")?;
            let mut parts = place.rsplitn(3, ':');
            parts.next()?.parse::<u32>().ok()?;
            let line: u32 = parts.next()?.parse().ok()?;
            let path = Path::new(folder).join(parts.next()?);
            Some(Action {
                label: format!("Open {place}"),
                request: OPEN_AT.to_owned(),
                payload: json!({ "path": path, "line": line }).to_string(),
                strm: None,
                confirm: None,
                emphasis: None,
                icon: None,
                hint: None,
            })
        })
        .take(SPOTS)
        .collect()
}

pub fn banners(extension: &Extension, title: &str, progress: &Progress) -> Vec<Block> {
    let name = folder_name(&extension.folder);
    let fix = || Some(asking("Fix it with your agent", FIX, name, None));
    let opening = |output: &Option<String>| {
        output
            .as_deref()
            .map_or_else(Vec::new, |output| spots(output, &extension.folder))
    };
    let failed = match (&progress.built, &progress.tested) {
        (Some(built), _) if !built.ok => Some(Banner {
            details: None,
            tone: Tone::Bad,
            title: built.said.clone(),
            detail: None,
            output: built.output.clone(),
            primary: fix(),
            actions: opening(&built.output),
        }),
        (_, Some(tested)) if !tested.ok => Some(Banner {
            details: None,
            tone: Tone::Bad,
            title: "Tests failed".to_owned(),
            detail: Some(tested.said.clone()),
            output: tested.output.clone(),
            primary: fix(),
            actions: Vec::new(),
        }),
        (Some(built), _) if built.output.is_some() => Some(Banner {
            details: None,
            tone: Tone::Warn,
            title: built.said.clone(),
            detail: None,
            output: built.output.clone(),
            primary: None,
            actions: opening(&built.output),
        }),
        _ => None,
    };
    let newer = progress
        .newer
        .as_ref()
        .filter(|newer| !newer.is_empty())
        .map(|newer| Banner {
            details: None,
            tone: Tone::Warn,
            title: format!("The built-in {title} has an update"),
            detail: Some(format!(
                "{}. Your agent can merge it into your copy, keeping your changes.",
                summary(newer)
            )),
            output: None,
            primary: Some(asking("Merge with your agent", MERGE, name, None)),
            actions: Vec::new(),
        });
    failed.into_iter().chain(newer).map(Block::Banner).collect()
}

fn commits(count: u32) -> String {
    match count {
        1 => "1 commit isn't".to_owned(),
        many => format!("{many} commits aren't"),
    }
}

fn pushing_detail(name: &str, progress: &Progress) -> String {
    if progress.in_store || progress.listed.is_some() {
        format!("People who added {name} get them once they're pushed.")
    } else {
        "They are only on this computer until you push them.".to_owned()
    }
}

fn unpushed_banner(extension: &Extension, progress: &Progress) -> Option<Block> {
    let count = progress.unpushed.filter(|count| *count > 0)?;
    let name = folder_name(&extension.folder);
    let noun = if count == 1 { "commit" } else { "commits" };
    Some(Block::Banner(Banner {
        tone: Tone::Info,
        title: format!("{} on GitHub yet", commits(count)),
        detail: Some(pushing_detail(name, progress)),
        details: None,
        output: None,
        primary: Some(asking(
            PUSH_LABEL,
            PUSH,
            name,
            Some(format!("Push {count} {noun} to GitHub?")),
        )),
        actions: Vec::new(),
    }))
}

fn check(tone: Tone, label: &str, detail: Option<String>) -> Check {
    Check {
        tone,
        label: label.to_owned(),
        detail,
        chips: Vec::new(),
    }
}

fn built_step(progress: &Progress) -> Check {
    match (&progress.built, progress.building) {
        (_, true) => check(Tone::Info, "Built", Some("Building…".to_owned())),
        (Some(built), false) => {
            let tone = if built.ok { Tone::Ok } else { Tone::Bad };
            check(tone, "Built", Some(built.said.clone()))
        }
        (None, false) => check(Tone::Idle, "Built", Some("Not built yet".to_owned())),
    }
}

fn count_before(said: &str, word: &str) -> Option<u32> {
    let (before, _) = said.split_once(&format!(" {word}"))?;
    before.rsplit([' ', ':']).next()?.parse().ok()
}

fn test_count(said: &str) -> String {
    match (count_before(said, "passed"), count_before(said, "failed")) {
        (Some(passed), Some(failed)) if failed > 0 => format!("{passed} passed, {failed} failed"),
        (Some(passed), _) => format!("{passed} passed"),
        _ => said.to_owned(),
    }
}

fn tested_step(progress: &Progress) -> Check {
    match &progress.tested {
        Some(tested) if tested.ok => check(Tone::Ok, "Tests pass", Some(test_count(&tested.said))),
        Some(_) => check(Tone::Bad, "Tests pass", Some("Failed".to_owned())),
        None => check(Tone::Idle, "Tests pass", Some("Not run yet".to_owned())),
    }
}

fn kept_step(progress: &Progress) -> Check {
    match &progress.kept_for {
        Some(kept) => check(Tone::Ok, &format!("Kept {kept}"), None),
        None => check(
            Tone::Idle,
            "Kept",
            (!changed(progress)).then(|| "No changes yet".to_owned()),
        ),
    }
}

fn comment_count(comments: &[ReviewComment]) -> Option<String> {
    match comments.len() {
        0 => None,
        1 => Some("1 comment".to_owned()),
        count => Some(format!("{count} comments")),
    }
}

fn pr_check(upstream: Option<&Upstream>, label: &str, comments: &[ReviewComment]) -> Check {
    match upstream {
        Some(upstream) => Check {
            tone: pr_tone(upstream),
            label: label.to_owned(),
            detail: Some(
                [match upstream.number {
                    Some(number) => format!("#{number} on GitHub"),
                    None => "on GitHub".to_owned(),
                }]
                .into_iter()
                .chain(
                    (upstream.state == Some(PrState::ChangesRequested))
                        .then(|| comment_count(comments))
                        .flatten(),
                )
                .collect::<Vec<_>>()
                .join(" · "),
            ),
            chips: vec![pr_word(upstream).to_owned()],
        },
        None => check(Tone::Idle, label, None),
    }
}

fn pr_step(progress: &Progress, comments: &[ReviewComment]) -> Check {
    pr_check(progress.upstream.as_ref(), PR_MADE, comments)
}

fn step_checks(progress: &Progress, comments: &[ReviewComment]) -> Vec<Check> {
    let reviewed = if progress.reviewed || progress.upstream.is_some() {
        Tone::Ok
    } else {
        Tone::Idle
    };
    let in_mozaic = if merged(progress) {
        Tone::Ok
    } else {
        Tone::Idle
    };
    vec![
        check(Tone::Ok, "Copy made", progress.made.clone()),
        built_step(progress),
        tested_step(progress),
        kept_step(progress),
        check(reviewed, "Reviewed by your agent", None),
        pr_step(progress, comments),
        check(in_mozaic, "Merged into Mozaic", None),
    ]
}

fn current_step(mut checks: Vec<Check>) -> (Vec<Check>, Option<usize>) {
    let current = checks.iter().position(|each| each.tone != Tone::Ok);
    if let Some(each) = current.and_then(|at| checks.get_mut(at))
        && each.tone == Tone::Idle
    {
        each.tone = Tone::Info;
    }
    (checks, current)
}

pub fn steps(progress: &Progress, comments: &[ReviewComment]) -> (Vec<Check>, Option<usize>) {
    current_step(step_checks(progress, comments))
}

fn kept_for_others(progress: &Progress) -> Check {
    match &progress.kept_for {
        Some(kept) => {
            let tone = if kept.contains(" of ") {
                Tone::Info
            } else {
                Tone::Ok
            };
            check(
                tone,
                "Kept",
                Some(format!("Kept {kept} · {OTHERS_COULD_USE_IT}")),
            )
        }
        None => check(Tone::Idle, "Kept", Some(OTHERS_COULD_USE_IT.to_owned())),
    }
}

fn ready_step(progress: &Progress) -> Check {
    match progress.ready.as_deref() {
        None => check(
            Tone::Idle,
            "Ready to share",
            Some("Not checked yet".to_owned()),
        ),
        Some([]) => check(Tone::Ok, "Ready to share", None),
        Some(missing) => check(
            Tone::Idle,
            "Ready to share",
            Some(format!("Missing: {}", missing.join(", "))),
        ),
    }
}

fn in_the_store(progress: &Progress) -> Check {
    let tone = if progress.in_store {
        Tone::Ok
    } else {
        Tone::Idle
    };
    check(tone, IN_THE_STORE, None)
}

fn store_checks(progress: &Progress) -> Vec<Check> {
    vec![
        check(Tone::Ok, "Made", progress.made.clone()),
        built_step(progress),
        tested_step(progress),
        kept_for_others(progress),
        ready_step(progress),
        pr_check(progress.listed.as_ref(), STORE_PR_MADE, &[]),
        in_the_store(progress),
    ]
}

fn next_step(extension: &Extension, progress: &Progress) -> Option<Block> {
    let name = folder_name(&extension.folder);
    let failing = needs(progress).is_some_and(|(tone, _)| tone == Tone::Bad);
    if failing {
        return Some(Block::Action(asking(
            "Fix it with your agent",
            FIX,
            name,
            None,
        )));
    }
    if progress.tested.is_none() && !progress.building {
        return Some(Block::Action(asking("Test", TEST, name, None)));
    }
    if asked(progress) {
        return Some(Block::Action(asking(ANSWER_LABEL, ANSWER, name, None)));
    }
    if let Some(upstream) = &progress.upstream {
        return Some(Block::Action(open_on_github(upstream)));
    }
    changed(progress).then(|| Block::Action(asking("Make a PR…", OFFER, name, None)))
}

fn open_beside(extension: &Extension) -> Vec<Block> {
    quietly(asking(BESIDE, CHANGE, folder_name(&extension.folder), None))
}

fn quietly(link: Action) -> Vec<Block> {
    let link = Action {
        emphasis: Some(Emphasis::Quiet),
        ..link
    };
    vec![
        Block::Group(Group {
            holds: 1,
            arrangement: GroupArrangement::Stack,
        }),
        Block::Action(link),
    ]
}

fn steps_section(
    heading: String,
    (checks, current): (Vec<Check>, Option<usize>),
    next: Option<Block>,
    closing: Vec<Block>,
    closed: bool,
    finished: &str,
) -> Vec<Block> {
    let count = match current {
        Some(at) => format!("step {} of {}", at + 1, checks.len()),
        None => finished.to_owned(),
    };
    let held = 1 + usize::from(next.is_some()) + closing.len();
    let heading = Block::Section(SectionHeading {
        rename: None,
        title: heading,
        count: Some(count),
        folds: u32::try_from(held).ok(),
        closed: closed.then_some(true),
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: Some(true),
        check: None,
    });
    let list = Block::Checklist(Checklist {
        checks,
        numbered: Some(true),
    });
    [heading, list]
        .into_iter()
        .chain(next)
        .chain(closing)
        .collect()
}

fn open_asked(progress: &Progress) -> Vec<Block> {
    progress
        .upstream
        .iter()
        .filter(|_| asked(progress))
        .flat_map(|upstream| quietly(open_on_github(upstream)))
        .collect()
}

fn your_change(
    progress: &Progress,
    extension: &Extension,
    heading: String,
    beside: bool,
    comments: &[ReviewComment],
) -> Vec<Block> {
    let beside = if beside {
        open_beside(extension)
    } else {
        Vec::new()
    };
    let closing = open_asked(progress).into_iter().chain(beside).collect();
    steps_section(
        heading,
        steps(progress, comments),
        next_step(extension, progress),
        closing,
        false,
        "done",
    )
}

fn see_changes(extension: &Extension, progress: &Progress) -> Option<Block> {
    changed(progress).then(|| {
        Block::Action(Action {
            label: "See your changes".to_owned(),
            request: SHOW_REQUEST.to_owned(),
            payload: json!({ "pkg": part_pkg(Part::Changes, &extension.pkg) }).to_string(),
            strm: None,
            confirm: None,
            emphasis: None,
            icon: None,
            hint: None,
        })
    })
}

fn own_next(extension: &Extension, progress: &Progress) -> Option<Block> {
    let name = folder_name(&extension.folder);
    let failing = needs(progress).is_some_and(|(tone, _)| tone == Tone::Bad);
    if failing {
        return Some(Block::Action(asking(
            "Fix it with your agent",
            FIX,
            name,
            None,
        )));
    }
    if progress.tested.is_none() && !progress.building {
        return Some(Block::Action(asking("Test", TEST, name, None)));
    }
    match (&progress.listed, progress.in_store) {
        (Some(upstream), _) => Some(Block::Action(open_on_github(upstream))),
        (None, false) => Some(Block::Action(asking(LIST_LABEL, LIST, name, None))),
        (None, true) => None,
    }
}

fn test_again(extension: &Extension, progress: &Progress) -> Vec<Block> {
    let name = folder_name(&extension.folder);
    if progress.tested.is_none() {
        return Vec::new();
    }
    quietly(asking("Test", TEST, name, None))
}

fn all_done(checks: Vec<Check>) -> Vec<Check> {
    checks
        .into_iter()
        .map(|each| Check {
            tone: Tone::Ok,
            ..each
        })
        .collect()
}

fn own_steps(extension: &Extension, progress: &Progress) -> Vec<Block> {
    let (heading, checks, finished) = if progress.in_store {
        let checks = all_done(store_checks(progress));
        let finished = format!("{0} of {0} steps", checks.len());
        (IN_THE_STORE, checks, finished)
    } else {
        (ON_ITS_WAY, store_checks(progress), "done".to_owned())
    };
    steps_section(
        heading.to_owned(),
        current_step(checks),
        own_next(extension, progress),
        test_again(extension, progress),
        progress.in_store,
        &finished,
    )
}

fn own_card(extension: &Extension, title: &str, progress: &Progress) -> Vec<Block> {
    banners(extension, title, progress)
        .into_iter()
        .chain(unpushed_banner(extension, progress))
        .chain(own_steps(extension, progress))
        .collect()
}

pub fn copy(
    extension: &Extension,
    title: &str,
    progress: &Progress,
    comments: &[ReviewComment],
) -> Vec<Block> {
    if !extension.replaces_shipped {
        return own_card(extension, title, progress);
    }
    banners(extension, title, progress)
        .into_iter()
        .chain(your_change(
            progress,
            extension,
            "Your change".to_owned(),
            true,
            comments,
        ))
        .chain(see_changes(extension, progress))
        .collect()
}

pub fn panel(
    extension: &Extension,
    title: &str,
    progress: &Progress,
    comments: &[ReviewComment],
) -> Vec<Block> {
    if !extension.replaces_shipped {
        return own_steps(extension, progress);
    }
    your_change(
        progress,
        extension,
        format!("Your change to {title}"),
        false,
        comments,
    )
    .into_iter()
    .chain(crate::replies::cards(
        folder_name(&extension.folder),
        comments,
    ))
    .chain(see_changes(extension, progress))
    .collect()
}

fn diff(file: &ChangedFile, folder: &str) -> Block {
    Block::Diff(Diff {
        path: file.path.clone(),
        patch: file.patch.hash.clone(),
        added: file.added,
        removed: file.removed,
        exact: true,
        folder: Some(folder.to_owned()),
    })
}

fn heading(value: String) -> Block {
    Block::Heading { value }
}

fn section(title: String, files: &[ChangedFile]) -> Block {
    Block::Section(SectionHeading {
        rename: None,
        title,
        count: Some(summary(files)),
        folds: u32::try_from(files.len()).ok(),
        closed: None,
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    })
}

pub fn changes(extension: &Extension, title: &str, progress: &Progress) -> Vec<Block> {
    let mut blocks = match progress.changes.as_deref() {
        Some(files) if !files.is_empty() => {
            std::iter::once(section("Your changes".to_owned(), files))
                .chain(files.iter().map(|file| diff(file, &extension.folder)))
                .collect()
        }
        _ => vec![Block::Text {
            value: format!("Your copy is the same as the built-in {title} so far."),
        }],
    };
    if let Some(newer) = progress.newer.as_deref().filter(|newer| !newer.is_empty()) {
        blocks.push(section(
            format!("What the built-in {title} changed since you copied it"),
            newer,
        ));
        blocks.extend(newer.iter().map(|file| diff(file, &extension.folder)));
    }
    blocks
}

pub fn undo(extension: &Extension, title: &str) -> Vec<Block> {
    let name = folder_name(&extension.folder);
    vec![
        heading(format!("Undo your changes to {title}")),
        Block::Text {
            value: format!(
                "Your copy of {title}, with the changes you made, moves to the Trash, and the built-in {title} runs again. You can take it back out of the Trash."
            ),
        },
        Block::Action(asking("Move my copy to the Trash", RESET, name, None)),
    ]
}

#[cfg(test)]
mod tests {
    use mozaic_common::ContentRef;
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_catalog::{Outcome, Upstream};

    fn copy() -> Extension {
        Extension {
            pkg: "mozaic:git".into(),
            version: "0.1.0".into(),
            description: None,
            source: Source::Yours,
            replaces_shipped: true,
            folder: "/me/extensions/git".into(),
            reactor: true,
            facts: Vec::new(),
            requests: Vec::new(),
            queries: Vec::new(),
            hears: Vec::new(),
            settings: false,
            apps: Vec::new(),
            scratches: Vec::new(),
            tools: Vec::new(),
            uses: Vec::new(),
            icon: None,
            color: None,
        }
    }

    fn outcome(ok: bool, said: &str) -> Option<Outcome> {
        Some(Outcome {
            ok,
            said: said.into(),
            output: None,
        })
    }

    fn file(path: &str, added: u32, removed: u32) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            patch: ContentRef {
                hash: format!("{path}-patch"),
                bytes: U64(1),
            },
            added,
            removed,
        }
    }

    fn progress() -> Progress {
        Progress {
            folder: "/Users/me/.config/mozaic/extensions/git".into(),
            building: false,
            built: outcome(true, "Built in 219 ms"),
            tested: outcome(true, "test result: ok. 5 passed"),
            changes: Some(vec![file("src/prompt.rs", 9, 3)]),
            newer: Some(Vec::new()),
            upstream: None,
            kept: None,
            made: None,
            kept_for: None,
            reviewed: false,
            ready: None,
            listed: None,
            in_store: false,
            unpushed: None,
        }
    }

    fn pr(state: Option<PrState>) -> Option<Upstream> {
        Some(Upstream {
            url: "https://github.com/autumn-air/mozaic/pull/142".into(),
            said: None,
            number: Some(142),
            state,
        })
    }

    fn step_lines(progress: &Progress) -> Vec<(Tone, String)> {
        steps(progress, &[])
            .0
            .into_iter()
            .map(|each| {
                let detail = each
                    .detail
                    .map(|said| format!(" ({said})"))
                    .unwrap_or_default();
                let chips = each.chips.join(", ");
                let chips = if chips.is_empty() {
                    chips
                } else {
                    format!(" [{chips}]")
                };
                (each.tone, format!("{}{detail}{chips}", each.label))
            })
            .collect()
    }

    fn next_label(progress: &Progress) -> Option<String> {
        match next_step(&copy(), progress)? {
            Block::Action(action) => Some(action.label),
            _ => None,
        }
    }

    fn row(progress: &Progress) -> Option<(Tone, String)> {
        row_word(progress)
    }

    fn banner_titles(blocks: &[Block]) -> Vec<(Tone, String, Option<String>)> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Banner(banner) => Some((
                    banner.tone,
                    banner.title.clone(),
                    banner.primary.as_ref().map(|primary| primary.label.clone()),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn progress_is_found_by_its_folder_name_and_only_for_yours() {
        let progress = [progress()];
        assert!(of(&copy(), &progress).is_some());
        let shipped = Extension {
            source: Source::Shipped,
            ..copy()
        };
        assert!(of(&shipped, &progress).is_none());
        let other = Extension {
            folder: "/me/extensions/web".into(),
            ..copy()
        };
        assert!(of(&other, &progress).is_none());
    }

    #[test]
    fn a_copy_has_one_main_button_and_a_pull_request_links_from_its_menu() {
        assert_eq!(needs(&progress()), None);
        assert_eq!(change_it(&copy()).label, "Change it with your agent…");
        assert!(banners(&copy(), "git", &progress()).is_empty());
        let offered = Progress {
            upstream: Some(Upstream {
                said: Some("Waiting for review".into()),
                ..pr(None).unwrap()
            }),
            ..progress()
        };
        let entries = menu(&copy(), &offered);
        assert_eq!(entries[0].label, "View pull request");
        assert_eq!(
            entries[0].description.as_deref(),
            Some("Waiting for review")
        );
    }

    #[test]
    fn open_on_github_is_a_button_that_shows_the_pull_request_in_a_web_panel() {
        let offered = Progress {
            upstream: pr(None),
            tested: outcome(true, "test result: ok. 5 passed"),
            ..progress()
        };
        let Some(Block::Action(action)) = next_step(&copy(), &offered) else {
            panic!("a button")
        };
        let url = offered.upstream.as_ref().unwrap().url.clone();
        assert_eq!(action.label, "Open on GitHub");
        assert_eq!(action.request, "mozaic:web/show");
        assert_eq!(action.payload, json!({ "url": url }).to_string());
    }

    #[test]
    fn tests_pass_says_its_count_and_falls_back_to_the_line() {
        assert_eq!(
            test_count(
                "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s"
            ),
            "1 passed"
        );
        assert_eq!(
            test_count("test result: FAILED. 3 passed; 1 failed; 0 ignored"),
            "3 passed, 1 failed"
        );
        assert_eq!(test_count("test result: ok. 5 passed"), "5 passed");
        assert_eq!(test_count("all good"), "all good");
    }

    #[test]
    fn a_clean_build_has_no_banner_and_a_warned_or_failed_one_does() {
        let clean = Progress {
            built: Some(Outcome {
                ok: true,
                said: "Built in 2 s".into(),
                output: None,
            }),
            ..progress()
        };
        assert!(banners(&copy(), "git", &clean).is_empty());
        let warned = Progress {
            built: Some(Outcome {
                ok: true,
                said: "Built in 2 s, 1 lint warning".into(),
                output: Some("src/lib.rs:3:1: a warning".into()),
            }),
            ..progress()
        };
        assert_eq!(banners(&copy(), "git", &warned).len(), 1);
        let failed = Progress {
            built: Some(Outcome {
                ok: false,
                said: "Build failed".into(),
                output: Some("src/lib.rs:3:1: error".into()),
            }),
            ..progress()
        };
        assert_eq!(banners(&copy(), "git", &failed).len(), 1);
    }

    #[test]
    fn an_open_pull_request_marks_review_done_and_counts_its_own_step() {
        let offered = Progress {
            reviewed: false,
            tested: outcome(true, "test result: ok. 5 passed"),
            kept_for: Some("3 days".into()),
            upstream: pr(None),
            ..progress()
        };
        let lines = step_lines(&offered);
        assert_eq!(lines[4], (Tone::Ok, "Reviewed by your agent".to_owned()));
        assert_eq!(steps(&offered, &[]).1, Some(5));
    }

    #[test]
    fn a_failure_needs_you_first_with_your_agent_to_fix_it_and_holds_back_the_offer() {
        let failing = Progress {
            tested: outcome(false, "mozaic test: cargo build for wasm32 failed"),
            newer: Some(vec![file("src/lib.rs", 30, 8)]),
            ..progress()
        };
        assert_eq!(needs(&failing), Some((Tone::Bad, "Tests failed")));
        assert_eq!(
            next_label(&failing).as_deref(),
            Some("Fix it with your agent")
        );
        assert_eq!(
            banner_titles(&banners(&copy(), "git", &failing)),
            [
                (
                    Tone::Bad,
                    "Tests failed".into(),
                    Some("Fix it with your agent".into())
                ),
                (
                    Tone::Warn,
                    "The built-in git has an update".into(),
                    Some("Merge with your agent".into())
                ),
            ]
        );
        let broken = Progress {
            built: Some(Outcome {
                ok: false,
                said: "Its last build failed".into(),
                output: Some("src/page.rs:146:9: expected `Row`".into()),
            }),
            ..failing
        };
        assert_eq!(needs(&broken), Some((Tone::Bad, "Its last build failed")));
        let Block::Banner(first) = &banners(&copy(), "git", &broken)[0] else {
            panic!("a banner")
        };
        assert_eq!(
            first.output.as_deref(),
            Some("src/page.rs:146:9: expected `Row`")
        );
        assert_eq!(
            first
                .actions
                .iter()
                .map(|open| (open.label.as_str(), open.payload.as_str()))
                .collect::<Vec<_>>(),
            [(
                "Open src/page.rs:146:9",
                r#"{"line":146,"path":"/me/extensions/git/src/page.rs"}"#
            )]
        );
        let warned = Progress {
            built: Some(Outcome {
                ok: true,
                said: "Built in 4.2 s, 1 lint warning".into(),
                output: Some("wit/git.wit:9:3: `me:git/seen` has no doc comment (docs)".into()),
            }),
            ..progress()
        };
        assert_eq!(needs(&warned), None);
        assert_eq!(
            banner_titles(&banners(&copy(), "git", &warned)),
            [(Tone::Warn, "Built in 4.2 s, 1 lint warning".into(), None)]
        );
        let merging = Progress {
            newer: Some(vec![file("src/lib.rs", 30, 8)]),
            ..progress()
        };
        assert_eq!(
            needs(&merging),
            Some((Tone::Warn, "Mozaic's update to merge"))
        );
    }

    #[test]
    fn changes_show_both_diffs_and_undo_waits_for_its_page() {
        let building = Progress {
            building: true,
            newer: Some(vec![file("src/lib.rs", 30, 8)]),
            ..progress()
        };
        let shown: Vec<String> = changes(&copy(), "git", &building)
            .iter()
            .map(|block| match block {
                Block::Heading { value } => value.clone(),
                Block::Section(section) => format!(
                    "[section {}: {} folding {:?}]",
                    section.title,
                    section.count.clone().unwrap_or_default(),
                    section.folds
                ),
                Block::Diff(diff) => format!("[diff {}]", diff.path),
                _ => "?".into(),
            })
            .collect();
        assert_eq!(
            shown,
            [
                "[section Your changes: 1 file, +9 −3 folding Some(1)]",
                "[diff src/prompt.rs]",
                "[section What the built-in git changed since you copied it: 1 file, +30 −8 folding Some(1)]",
                "[diff src/lib.rs]",
            ]
        );
        let menu: Vec<(String, Option<String>)> = menu(&copy(), &progress())
            .into_iter()
            .map(|entry| match entry.does {
                Does::Request(sent) => (entry.label, Some(sent.payload)),
                _ => (entry.label, None),
            })
            .collect();
        assert_eq!(
            menu,
            [(
                "Undo your changes…".to_owned(),
                Some(r#"{"pkg":":undo:mozaic:git"}"#.to_owned())
            )]
        );
    }

    fn fresh() -> Progress {
        Progress {
            changes: Some(Vec::new()),
            built: None,
            tested: None,
            made: Some("Dec 8".into()),
            ..progress()
        }
    }

    #[test]
    fn a_fresh_copy_is_made_and_waits_to_be_built() {
        assert_eq!(
            step_lines(&fresh()),
            [
                (Tone::Ok, "Copy made (Dec 8)".to_owned()),
                (Tone::Info, "Built (Not built yet)".to_owned()),
                (Tone::Idle, "Tests pass (Not run yet)".to_owned()),
                (Tone::Idle, "Kept (No changes yet)".to_owned()),
                (Tone::Idle, "Reviewed by your agent".to_owned()),
                (Tone::Idle, "PR made".to_owned()),
                (Tone::Idle, "Merged into Mozaic".to_owned()),
            ]
        );
        assert_eq!(steps(&fresh(), &[]).1, Some(1));
        assert_eq!(row(&fresh()), None);
    }

    #[test]
    fn a_build_under_way_is_the_step_under_way_and_the_row_says_building() {
        let building = Progress {
            building: true,
            ..fresh()
        };
        assert_eq!(
            step_lines(&building)[1],
            (Tone::Info, "Built (Building…)".to_owned())
        );
        assert_eq!(row(&building), Some((Tone::Info, "Building".to_owned())));
    }

    #[test]
    fn a_failed_build_or_failed_tests_is_bad_and_the_button_under_the_steps_fixes_it() {
        let broken = Progress {
            built: outcome(false, "Its last build failed"),
            ..fresh()
        };
        assert_eq!(
            step_lines(&broken)[1],
            (Tone::Bad, "Built (Its last build failed)".to_owned())
        );
        assert_eq!(
            next_label(&broken).as_deref(),
            Some("Fix it with your agent")
        );
        let failing = Progress {
            tested: outcome(false, "1 failed"),
            ..progress()
        };
        assert_eq!(
            step_lines(&failing)[2],
            (Tone::Bad, "Tests pass (Failed)".to_owned())
        );
        assert_eq!(steps(&failing, &[]).1, Some(2));
        assert_eq!(
            next_label(&failing).as_deref(),
            Some("Fix it with your agent")
        );
    }

    #[test]
    fn tests_that_have_not_run_are_next_and_the_button_under_the_steps_is_test() {
        let untested = Progress {
            tested: None,
            ..progress()
        };
        assert_eq!(next_label(&untested).as_deref(), Some("Test"));
        assert_eq!(
            step_lines(&untested)[2],
            (Tone::Info, "Tests pass (Not run yet)".to_owned())
        );
    }

    #[test]
    fn a_change_kept_three_days_reads_kept_and_is_ready_for_a_pr() {
        let kept = Progress {
            kept_for: Some("3 days".into()),
            made: Some("Dec 8".into()),
            ..progress()
        };
        let lines = step_lines(&kept);
        assert_eq!(lines[0], (Tone::Ok, "Copy made (Dec 8)".to_owned()));
        assert_eq!(lines[1], (Tone::Ok, "Built (Built in 219 ms)".to_owned()));
        assert_eq!(lines[3], (Tone::Ok, "Kept 3 days".to_owned()));
        assert_eq!(lines[4], (Tone::Info, "Reviewed by your agent".to_owned()));
        assert_eq!(steps(&kept, &[]).1, Some(4));
        assert_eq!(next_label(&kept).as_deref(), Some("Make a PR…"));
        assert_eq!(row(&kept), Some((Tone::Info, "Kept 3 days".to_owned())));
        let today = Progress {
            kept_for: Some("under a day".into()),
            ..progress()
        };
        assert_eq!(row(&today), Some((Tone::Info, "Changed".to_owned())));
        assert_eq!(row(&progress()), Some((Tone::Info, "Changed".to_owned())));
    }

    #[test]
    fn a_review_by_your_agent_is_ok() {
        let reviewed = Progress {
            reviewed: true,
            kept_for: Some("3 days".into()),
            ..progress()
        };
        assert_eq!(
            step_lines(&reviewed)[4],
            (Tone::Ok, "Reviewed by your agent".to_owned())
        );
        assert_eq!(steps(&reviewed, &[]).1, Some(5));
    }

    #[test]
    fn a_pr_says_its_number_and_its_state_in_the_agreed_words() {
        let with = |state| Progress {
            upstream: pr(state),
            reviewed: true,
            kept_for: Some("3 days".into()),
            ..progress()
        };
        let words = |state| {
            let progress = with(state);
            (
                step_lines(&progress)[5].clone(),
                steps(&progress, &[]).1,
                row(&progress),
                next_label(&progress),
            )
        };
        assert_eq!(
            words(Some(PrState::Waiting)),
            (
                (Tone::Info, "PR made (#142 on GitHub) [PR open]".to_owned()),
                Some(5),
                Some((Tone::Info, "PR open".to_owned())),
                Some("Open on GitHub".to_owned()),
            )
        );
        assert_eq!(words(None).2, Some((Tone::Info, "PR open".to_owned())));
        assert_eq!(
            words(Some(PrState::ChangesRequested)).2,
            Some((Tone::Warn, "Changes asked".to_owned()))
        );
        assert_eq!(
            words(Some(PrState::Approved)).2,
            Some((Tone::Ok, "PR approved".to_owned()))
        );
        assert_eq!(
            words(Some(PrState::Closed)).2,
            Some((Tone::Warn, "PR closed".to_owned()))
        );
    }

    fn comment(id: &str) -> ReviewComment {
        ReviewComment {
            id: id.to_owned(),
            author: "maintainer".to_owned(),
            body: "Why?".to_owned(),
            path: Some("mozaic.toml".to_owned()),
            line: Some(72),
            url: "https://github.com/autumn-air/mozaic/pull/142#r1".to_owned(),
            draft: None,
            posted: false,
            skipped: false,
        }
    }

    fn asked_for_changes() -> Progress {
        Progress {
            upstream: pr(Some(PrState::ChangesRequested)),
            reviewed: true,
            kept_for: Some("3 days".into()),
            changes: Some(vec![file("mozaic.toml", 3, 1)]),
            ..progress()
        }
    }

    fn buttons_of(blocks: &[Block]) -> Vec<(String, Option<Emphasis>)> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Action(action) => Some((action.label.clone(), action.emphasis)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn changes_asked_turn_the_pr_step_amber_with_what_was_asked() {
        let asked = asked_for_changes();
        let comments = [comment("1"), comment("2")];
        let (checks, current) = steps(&asked, &comments);
        assert_eq!(current, Some(5));
        assert_eq!(checks[5].tone, Tone::Warn);
        assert_eq!(
            checks[5].detail.as_deref(),
            Some("#142 on GitHub · 2 comments")
        );
        let one = steps(&asked, &comments[..1]).0;
        assert_eq!(one[5].detail.as_deref(), Some("#142 on GitHub · 1 comment"));
        let unread = steps(&asked, &[]).0;
        assert_eq!(unread[5].detail.as_deref(), Some("#142 on GitHub"));
        let waiting = Progress {
            upstream: pr(Some(PrState::Waiting)),
            ..asked
        };
        assert_eq!(
            steps(&waiting, &comments).0[5].detail.as_deref(),
            Some("#142 on GitHub")
        );
    }

    #[test]
    fn changes_asked_say_so_on_the_row_with_a_warn_edge_and_nothing_else_does() {
        let asked = asked_for_changes();
        assert_eq!(row(&asked), Some((Tone::Warn, "Changes asked".to_owned())));
        assert_eq!(edge(&asked), Some(Tone::Warn));
        for state in [PrState::Open, PrState::Waiting, PrState::Approved] {
            let other = Progress {
                upstream: pr(Some(state)),
                ..asked_for_changes()
            };
            assert_eq!(edge(&other), None);
        }
        assert_eq!(edge(&progress()), None);
    }

    #[test]
    fn under_the_step_your_agent_is_asked_to_answer_and_github_opens_quietly() {
        let blocks = super::copy(&copy(), "git", &asked_for_changes(), &[comment("1")]);
        let buttons = buttons_of(&blocks);
        assert_eq!(
            buttons[..2],
            [
                ("Ask your agent to answer them".to_owned(), None),
                ("Open on GitHub".to_owned(), Some(Emphasis::Quiet)),
            ]
        );
        let Some(Block::Action(answer)) = blocks.iter().find(|block| {
            matches!(block, Block::Action(action) if action.label == "Ask your agent to answer them")
        }) else {
            panic!("no answer button");
        };
        assert_eq!(answer.request, "mozaic:devtools/answer-comments");
        assert_eq!(answer.payload, r#"{"name":"git"}"#);
        let panel = super::panel(&copy(), "git", &asked_for_changes(), &[comment("1")]);
        assert_eq!(buttons_of(&panel)[0].0, "Ask your agent to answer them");
    }

    #[test]
    fn the_panel_draws_each_comment_and_its_draft_but_the_extension_page_only_counts_them() {
        let drafted = ReviewComment {
            draft: Some("Fixed.".to_owned()),
            ..comment("1")
        };
        let has_card = |blocks: &[Block]| {
            blocks
                .iter()
                .any(|block| matches!(block, Block::Card(card) if card.title.as_deref() == Some("Your agent's draft")))
        };
        let progress = asked_for_changes();
        assert!(has_card(&super::panel(
            &copy(),
            "git",
            &progress,
            std::slice::from_ref(&drafted)
        )));
        assert!(!has_card(&super::copy(
            &copy(),
            "git",
            &progress,
            &[drafted]
        )));
    }

    #[test]
    fn a_pr_nobody_asked_changes_of_has_neither_button() {
        let waiting = Progress {
            upstream: pr(Some(PrState::Waiting)),
            ..asked_for_changes()
        };
        let labels: Vec<_> = buttons_of(&super::copy(&copy(), "git", &waiting, &[]))
            .into_iter()
            .map(|(label, _)| label)
            .collect();
        assert!(!labels.contains(&"Ask your agent to answer them".to_owned()));
        assert_eq!(
            labels
                .iter()
                .filter(|label| *label == "Open on GitHub")
                .count(),
            1
        );
    }

    #[test]
    fn a_merged_pr_finishes_every_step() {
        let merged = Progress {
            upstream: pr(Some(PrState::Merged)),
            reviewed: true,
            kept_for: Some("9 days".into()),
            ..progress()
        };
        let lines = step_lines(&merged);
        assert!(lines.iter().all(|(tone, _)| *tone == Tone::Ok));
        assert_eq!(lines[5].1, "PR made (#142 on GitHub) [PR merged]");
        assert_eq!(steps(&merged, &[]).1, None);
        assert_eq!(row(&merged), Some((Tone::Ok, "PR merged".to_owned())));
    }

    #[test]
    fn a_copys_blocks_are_banners_then_its_steps_then_see_your_changes() {
        let kept = Progress {
            kept_for: Some("3 days".into()),
            ..progress()
        };
        let blocks = copy_blocks(&kept);
        let Block::Section(heading) = &blocks[0] else {
            panic!("the section")
        };
        assert_eq!(heading.title, "Your change");
        assert_eq!(heading.count.as_deref(), Some("step 5 of 7"));
        assert_eq!(heading.folds, Some(4));
        assert_eq!(heading.closed, None);
        let Block::Checklist(list) = &blocks[1] else {
            panic!("the steps")
        };
        assert_eq!(list.numbered, Some(true));
        assert_eq!(list.checks.len(), 7);
        assert!(matches!(&blocks[2], Block::Action(action) if action.label == "Make a PR…"));
        assert!(
            matches!(&blocks[3], Block::Group(group) if group.holds == 1 && group.arrangement == GroupArrangement::Stack)
        );
        assert!(
            matches!(&blocks[4], Block::Action(action) if action.label == "Open beside your agent ›" && action.request == "mozaic:devtools/change-copy" && action.payload == r#"{"name":"git"}"# && action.emphasis == Some(Emphasis::Quiet))
        );
        assert!(matches!(&blocks[5], Block::Action(action) if action.label == "See your changes"));
        assert_eq!(blocks.len(), 6);
    }

    #[test]
    fn the_panel_is_one_folding_section_holding_the_steps_and_the_next_button_then_see_your_changes()
     {
        let kept = Progress {
            kept_for: Some("3 days".into()),
            ..progress()
        };
        let blocks = super::panel(&copy(), "git", &kept, &[]);
        let Block::Section(heading) = &blocks[0] else {
            panic!("the section")
        };
        assert_eq!(heading.title, "Your change to git");
        assert_eq!(heading.count.as_deref(), Some("step 5 of 7"));
        assert_eq!(heading.folds, Some(2));
        assert!(matches!(&blocks[1], Block::Checklist(list) if list.checks.len() == 7));
        assert!(matches!(&blocks[2], Block::Action(action) if action.label == "Make a PR…"));
        assert!(matches!(&blocks[3], Block::Action(action) if action.label == "See your changes"));
        assert_eq!(blocks.len(), 4);
    }

    #[test]
    fn the_panel_leaves_out_the_link_that_opens_it_and_see_your_changes_when_nothing_changed() {
        let unchanged = Progress {
            changes: Some(Vec::new()),
            ..progress()
        };
        let blocks = super::panel(&copy(), "git", &unchanged, &[]);
        assert!(!blocks.iter().any(|block| matches!(block, Block::Action(action) if action.label.starts_with("Open beside") || action.label == "See your changes")));
    }

    fn own() -> Extension {
        Extension {
            pkg: "me:queue".into(),
            source: Source::Yours,
            replaces_shipped: false,
            folder: "/me/extensions/queue".into(),
            ..copy()
        }
    }

    #[test]
    fn a_download_takes_nothing_from_a_folder_of_yours_with_its_name() {
        let noted = [Progress {
            folder: "/me/extensions/kim-queue".into(),
            ..progress()
        }];
        let at = |folder: &str| Extension {
            folder: folder.into(),
            ..own()
        };
        assert!(super::of(&at("/data/installed/kim-queue"), &noted).is_none());
        assert!(super::of(&at("/me/extensions/kim-queue"), &noted).is_some());
    }

    fn own_progress() -> Progress {
        Progress {
            folder: "/Users/me/.config/mozaic/extensions/queue".into(),
            made: Some("Dec 8".into()),
            kept_for: Some("3 days".into()),
            changes: None,
            newer: None,
            ..progress()
        }
    }

    fn own_lines(progress: &Progress) -> Vec<(Tone, String)> {
        let blocks = super::copy(&own(), "queue", progress, &[]);
        let Some(Block::Checklist(list)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Checklist(_)))
        else {
            panic!("the steps")
        };
        list.checks
            .iter()
            .map(|each| {
                let detail = each
                    .detail
                    .as_ref()
                    .map(|said| format!(" ({said})"))
                    .unwrap_or_default();
                let chips = each.chips.join(", ");
                let chips = if chips.is_empty() {
                    chips
                } else {
                    format!(" [{chips}]")
                };
                (each.tone, format!("{}{detail}{chips}", each.label))
            })
            .collect()
    }

    fn own_buttons(progress: &Progress) -> Vec<(String, Option<Emphasis>)> {
        super::copy(&own(), "queue", progress, &[])
            .into_iter()
            .filter_map(|block| match block {
                Block::Action(action) => Some((action.label, action.emphasis)),
                _ => None,
            })
            .collect()
    }

    fn listed(state: Option<PrState>) -> Option<Upstream> {
        Some(Upstream {
            url: "https://github.com/autumn-air/mozaic/pull/9".into(),
            said: None,
            number: Some(9),
            state,
        })
    }

    #[test]
    fn one_of_yours_has_the_steps_on_its_way_to_the_store_and_list_it_under_them() {
        let ready = Progress {
            ready: Some(Vec::new()),
            ..own_progress()
        };
        let blocks = super::copy(&own(), "queue", &ready, &[]);
        let Block::Section(heading) = &blocks[0] else {
            panic!("the section")
        };
        assert_eq!(heading.title, "On its way to the store");
        assert_eq!(heading.count.as_deref(), Some("step 6 of 7"));
        assert_eq!(heading.folds, Some(4));
        assert!(
            matches!(&blocks[1], Block::Checklist(list) if list.numbered == Some(true) && list.checks.len() == 7)
        );
        assert!(
            matches!(&blocks[2], Block::Action(action) if action.label == "List it in the store…" && action.request == "mozaic:devtools/list-in-store" && action.payload == r#"{"name":"queue"}"#)
        );
        assert!(
            matches!(&blocks[3], Block::Group(group) if group.holds == 1 && group.arrangement == GroupArrangement::Stack)
        );
        assert!(
            matches!(&blocks[4], Block::Action(action) if action.label == "Test" && action.emphasis == Some(Emphasis::Quiet))
        );
        assert_eq!(blocks.len(), 5);
    }

    #[test]
    fn kept_is_under_way_until_the_days_before_a_nudge_have_passed() {
        let under_way = Progress {
            kept_for: Some("2 of 7 days".into()),
            ..own_progress()
        };
        assert_eq!(
            own_lines(&under_way)[3],
            (
                Tone::Info,
                "Kept (Kept 2 of 7 days · Others could use it)".to_owned()
            )
        );
        let ticked = Progress {
            kept_for: Some("9 days".into()),
            ..own_progress()
        };
        assert_eq!(
            own_lines(&ticked)[3],
            (
                Tone::Ok,
                "Kept (Kept 9 days · Others could use it)".to_owned()
            )
        );
    }

    #[test]
    fn the_panel_for_one_you_made_is_the_steps_under_one_folding_heading_and_a_copy_keeps_your_change()
     {
        let ready = Progress {
            ready: Some(Vec::new()),
            ..own_progress()
        };
        let blocks = super::panel(&own(), "queue", &ready, &[]);
        let Block::Section(heading) = &blocks[0] else {
            panic!("the section")
        };
        assert_eq!(heading.title, "On its way to the store");
        assert_eq!(heading.count.as_deref(), Some("step 6 of 7"));
        assert_eq!(heading.folds, Some(4));
        assert!(matches!(&blocks[1], Block::Checklist(list) if list.checks.len() == 7));
        assert!(
            matches!(&blocks[2], Block::Action(action) if action.label == "List it in the store…")
        );
        assert_eq!(blocks.len(), 5);
        let page = super::copy(&own(), "queue", &ready, &[]);
        assert_eq!(page.len(), blocks.len());
        let kept = Progress {
            kept_for: Some("3 days".into()),
            ..progress()
        };
        let panel = super::panel(&copy(), "git", &kept, &[]);
        assert!(
            matches!(&panel[0], Block::Section(heading) if heading.title == "Your change to git")
        );
    }

    #[test]
    fn the_steps_headings_remember_their_fold_on_the_page_and_in_the_panel() {
        let remembers = |blocks: &[Block]| matches!(&blocks[0], Block::Section(heading) if heading.remember == Some(true));
        assert!(remembers(&super::copy(&copy(), "git", &progress(), &[])));
        assert!(remembers(&super::panel(&copy(), "git", &progress(), &[])));
        assert!(remembers(&super::copy(&own(), "queue", &progress(), &[])));
        assert!(remembers(&super::panel(&own(), "queue", &progress(), &[])));
    }

    #[test]
    fn your_change_stays_out_of_new_panel_and_the_palette() {
        let toml: toml::Table = include_str!("../mozaic.toml").parse().unwrap();
        let panels = toml["panel"].as_array().unwrap();
        let change = panels
            .iter()
            .find(|panel| panel["title"].as_str() == Some("Your change"))
            .unwrap();
        assert_eq!(change["unlisted"].as_bool(), Some(true));
    }

    #[test]
    fn the_steps_for_what_you_made_run_from_made_to_in_the_store() {
        let lines = own_lines(&Progress {
            kept_for: None,
            ready: None,
            ..own_progress()
        });
        assert_eq!(
            lines,
            [
                (Tone::Ok, "Made (Dec 8)".to_owned()),
                (Tone::Ok, "Built (Built in 219 ms)".to_owned()),
                (Tone::Ok, "Tests pass (5 passed)".to_owned()),
                (Tone::Info, "Kept (Others could use it)".to_owned()),
                (Tone::Idle, "Ready to share (Not checked yet)".to_owned()),
                (Tone::Idle, "Store PR made".to_owned()),
                (Tone::Idle, "In the store".to_owned()),
            ]
        );
        let kept = own_lines(&own_progress());
        assert_eq!(
            kept[3],
            (
                Tone::Ok,
                "Kept (Kept 3 days · Others could use it)".to_owned()
            )
        );
        assert_eq!(kept[4].0, Tone::Info);
    }

    #[test]
    fn ready_to_share_lists_what_the_check_says_is_missing() {
        let missing = Progress {
            ready: Some(vec![
                "no picture in ABOUT.md".into(),
                "not pushed to GitHub".into(),
            ]),
            ..own_progress()
        };
        assert_eq!(
            own_lines(&missing)[4],
            (
                Tone::Info,
                "Ready to share (Missing: no picture in ABOUT.md, not pushed to GitHub)".to_owned()
            )
        );
        let ready = Progress {
            ready: Some(Vec::new()),
            ..own_progress()
        };
        assert_eq!(
            own_lines(&ready)[4],
            (Tone::Ok, "Ready to share".to_owned())
        );
    }

    #[test]
    fn the_store_pr_and_the_store_finish_the_steps_and_the_button_follows_the_pr() {
        let opened = Progress {
            ready: Some(Vec::new()),
            listed: listed(Some(PrState::Open)),
            ..own_progress()
        };
        let lines = own_lines(&opened);
        assert_eq!(
            lines[5],
            (
                Tone::Info,
                "Store PR made (#9 on GitHub) [PR open]".to_owned()
            )
        );
        assert_eq!(own_buttons(&opened)[0].0, "Open on GitHub");
        let merged = Progress {
            listed: listed(Some(PrState::Merged)),
            in_store: true,
            ..opened
        };
        let lines = own_lines(&merged);
        assert!(lines.iter().all(|(tone, _)| *tone == Tone::Ok));
        let blocks = super::copy(&own(), "queue", &merged, &[]);
        assert!(
            matches!(&blocks[0], Block::Section(heading) if heading.title == "In the store" && heading.count.as_deref() == Some("7 of 7 steps") && heading.closed == Some(true))
        );
    }

    #[test]
    fn commits_not_on_github_make_a_banner_with_push_to_github_and_a_word_on_the_row() {
        let waiting = Progress {
            unpushed: Some(2),
            ..own_progress()
        };
        let blocks = super::copy(&own(), "queue", &waiting, &[]);
        let Block::Banner(banner) = &blocks[0] else {
            panic!("the banner")
        };
        assert_eq!(banner.title, "2 commits aren't on GitHub yet");
        assert_eq!(
            banner.detail.as_deref(),
            Some("They are only on this computer until you push them.")
        );
        let push = banner.primary.as_ref().expect("the button");
        assert_eq!(push.label, "Push to GitHub…");
        assert_eq!(push.request, "mozaic:devtools/push-to-github");
        assert_eq!(push.payload, "{\"name\":\"queue\"}");
        assert_eq!(push.confirm.as_deref(), Some("Push 2 commits to GitHub?"));
        assert_eq!(
            own_row_word(&waiting),
            Some((Tone::Info, "2 to push".to_owned()))
        );
        let listed = Progress {
            unpushed: Some(1),
            listed: listed(Some(PrState::Open)),
            ..own_progress()
        };
        let blocks = super::copy(&own(), "queue", &listed, &[]);
        assert!(matches!(&blocks[0], Block::Banner(banner)
            if banner.title == "1 commit isn't on GitHub yet"
                && banner.detail.as_deref() == Some("People who added queue get them once they're pushed.")));
        assert_eq!(
            own_row_word(&listed),
            Some((Tone::Info, "1 to push".to_owned()))
        );
        for none in [None, Some(0)] {
            let pushed = Progress {
                unpushed: none,
                ..own_progress()
            };
            let blocks = super::copy(&own(), "queue", &pushed, &[]);
            assert!(
                blocks
                    .iter()
                    .all(|block| !matches!(block, Block::Banner(_)))
            );
            assert_eq!(own_row_word(&pushed), None);
        }
    }

    #[test]
    fn in_the_store_closes_the_steps_and_wears_in_the_store_on_the_row() {
        let live = Progress {
            ready: Some(Vec::new()),
            listed: listed(Some(PrState::Merged)),
            in_store: true,
            ..own_progress()
        };
        let blocks = super::copy(&own(), "queue", &live, &[]);
        let Block::Section(heading) = &blocks[0] else {
            panic!("the section")
        };
        assert_eq!(heading.closed, Some(true));
        assert_eq!(
            own_row_word(&live),
            Some((Tone::Ok, "In the store".to_owned()))
        );
        let waiting = Progress {
            in_store: false,
            listed: listed(Some(PrState::Open)),
            ..live
        };
        let blocks = super::copy(&own(), "queue", &waiting, &[]);
        assert!(matches!(&blocks[0], Block::Section(heading) if heading.closed.is_none()));
        assert_eq!(own_row_word(&waiting), None);
        let pushing = Progress {
            unpushed: Some(2),
            in_store: true,
            ..waiting
        };
        assert_eq!(
            own_row_word(&pushing),
            Some((Tone::Info, "2 to push".to_owned()))
        );
    }

    #[test]
    fn a_failed_build_or_untested_code_comes_before_listing_it() {
        let failed = Progress {
            tested: outcome(false, "1 failed"),
            ..own_progress()
        };
        assert_eq!(own_buttons(&failed)[0].0, "Fix it with your agent");
        let untested = Progress {
            tested: None,
            ..own_progress()
        };
        let buttons = own_buttons(&untested);
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0].0, "Test");
    }

    fn copy_blocks(progress: &Progress) -> Vec<Block> {
        super::copy(&copy(), "git", progress, &[])
    }
}
