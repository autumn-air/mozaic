use crate::folder;
use crate::mozaic_catalog::{Extension, ExtensionUpdate, NotedUpdates, Source, UpdateState};
use crate::page::{chip, fact};
use crate::problems::Unloaded;
use crate::store_page;
use mozaic_ui::{Badge, Banner, Block, Fact, FilterChip, Tone};

const CHECK: &str = "mozaic:devtools/check-updates";
const CHECK_LABEL: &str = "Check for updates";
pub const TAG: &str = "updates";

#[derive(Clone, Copy, Default)]
pub struct Noted<'a> {
    pub checked: &'a str,
    pub updates: &'a [ExtensionUpdate],
}

impl<'a> Noted<'a> {
    pub fn of(noted: &'a NotedUpdates) -> Self {
        Noted {
            checked: &noted.checked,
            updates: &noted.updates,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn<'a> {
    Own(&'a ExtensionUpdate),
    Under(&'a ExtensionUpdate),
}

fn in_folder<'a>(folder: &str, updates: &'a [ExtensionUpdate]) -> Option<&'a ExtensionUpdate> {
    updates
        .iter()
        .find(|update| folder::same(&update.folder, folder))
}

pub fn own<'a>(
    extension: &Extension,
    updates: &'a [ExtensionUpdate],
) -> Option<&'a ExtensionUpdate> {
    (extension.source == Source::Yours)
        .then(|| in_folder(&extension.folder, updates))
        .flatten()
}

fn under<'a>(extension: &Extension, updates: &'a [ExtensionUpdate]) -> Option<&'a ExtensionUpdate> {
    (extension.source != Source::Shipped && !folder::is_download(extension))
        .then(|| updates.iter().find(|update| update.name == extension.pkg))
        .flatten()
}

pub fn of<'a>(extension: &Extension, updates: &'a [ExtensionUpdate]) -> Option<Drawn<'a>> {
    own(extension, updates)
        .map(Drawn::Own)
        .or_else(|| under(extension, updates).map(Drawn::Under))
}

pub fn of_unloaded<'a>(
    problem: &Unloaded,
    updates: &'a [ExtensionUpdate],
) -> Option<&'a ExtensionUpdate> {
    in_folder(&problem.folder, updates)
}

pub fn is_ready(update: Option<&ExtensionUpdate>) -> bool {
    update.is_some_and(|update| update.state == UpdateState::Ready)
}

fn counted<'a>(
    updates: &'a [ExtensionUpdate],
    extensions: &[Extension],
    unloaded: &[Unloaded],
) -> Vec<&'a ExtensionUpdate> {
    updates
        .iter()
        .filter(|update| {
            extensions
                .iter()
                .any(|extension| own(extension, updates) == Some(update))
                || unloaded
                    .iter()
                    .any(|problem| of_unloaded(problem, updates) == Some(update))
        })
        .collect()
}

fn count(updates: &[&ExtensionUpdate], counts: impl Fn(&ExtensionUpdate) -> bool) -> usize {
    updates.iter().filter(|update| counts(update)).count()
}

fn summary(updates: &[&ExtensionUpdate], checked: &str) -> String {
    let all = |counted: usize| counted > 0 && counted == updates.len();
    let ready = count(updates, |update| update.state == UpdateState::Ready);
    let unchecked = count(updates, |update| update.state == UpdateState::Unchecked);
    let failed = count(updates, |update| update.state == UpdateState::Failed);
    let unknown = count(updates, |update| {
        update.problem.is_some() || update.state == UpdateState::Failed
    });
    let never = checked.is_empty() || all(unchecked);
    let found = match ready {
        0 if never => Some("not checked yet".to_owned()),
        0 if all(failed) => None,
        0 => Some("up to date".to_owned()),
        1 => Some("1 update".to_owned()),
        ready => Some(format!("{ready} updates")),
    };
    let unknown = (unknown > 0).then(|| format!("{unknown} couldn't be checked"));
    let said = [found, unknown]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
    if never {
        said
    } else {
        format!("{said} · checked {checked}")
    }
}

pub fn heading(
    noted: Noted,
    extensions: &[Extension],
    unloaded: &[Unloaded],
    customizable: bool,
) -> Option<Block> {
    (!noted.updates.is_empty()).then(|| {
        let counted = counted(noted.updates, extensions, unloaded);
        store_page::counted(
            summary(&counted, noted.checked),
            customizable.then(|| store_page::reading_again(CHECK_LABEL, CHECK)),
        )
    })
}

pub fn filter(noted: Noted, extensions: &[Extension], unloaded: &[Unloaded]) -> Option<FilterChip> {
    counted(noted.updates, extensions, unloaded)
        .into_iter()
        .any(|update| is_ready(Some(update)))
        .then(|| chip("Updates", TAG, Some(Tone::Info)))
}

pub fn badge() -> Badge {
    Badge {
        text: "Update".to_owned(),
        tone: Some(Tone::Info),
        color: None,
    }
}

fn newest(update: &ExtensionUpdate) -> &str {
    update.latest.as_deref().unwrap_or("A newer version")
}

pub fn banner(title: &str, update: Option<&ExtensionUpdate>) -> Option<Banner> {
    let update = update.filter(|update| is_ready(Some(update)))?;
    let ExtensionUpdate { name, have, .. } = update;
    Some(Banner {
        tone: Tone::Info,
        title: format!("{title} {} is out", newest(update)),
        detail: Some(format!(
            "You have {have}. Run mozaic ext update {name} in a terminal to take it."
        )),
        output: None,
        primary: None,
        actions: Vec::new(),
        details: None,
    })
}

fn capitalized(said: &str) -> String {
    let mut letters = said.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn status(drawn: Drawn, checked: &str) -> String {
    let (update, whose) = match drawn {
        Drawn::Own(update) => (update, ""),
        Drawn::Under(update) => (update, " of the download under it"),
    };
    let said = update.said.as_deref().unwrap_or_default();
    let is_out = format!("{}{whose} is out", newest(update));
    let status = match update.state {
        UpdateState::Unchecked => "Not checked yet".to_owned(),
        UpdateState::Current => format!("Up to date, checked {checked}"),
        UpdateState::Ready => is_out,
        UpdateState::Waits => format!("{is_out}, but {said}"),
        UpdateState::Held => capitalized(said),
        UpdateState::Failed => format!("Couldn't check: {said}"),
    };
    match &update.problem {
        Some(problem) => format!("{status}. The last look failed: {problem}"),
        None => status,
    }
}

pub fn about(drawn: Option<Drawn>, checked: &str) -> Vec<Fact> {
    let Some(drawn) = drawn else {
        return Vec::new();
    };
    let (Drawn::Own(update) | Drawn::Under(update)) = drawn;
    (!update.from.is_empty())
        .then(|| fact("From", update.from.clone(), None))
        .into_iter()
        .chain([fact("Updates", status(drawn, checked), None)])
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const CHECKED: &str = "Jan 1, 09:12";

    pub fn update(name: &str, folder: &str, state: UpdateState) -> ExtensionUpdate {
        ExtensionUpdate {
            name: name.to_owned(),
            folder: folder.to_owned(),
            from: "https://github.com/kim/github-prs".to_owned(),
            have: "0.3.0".to_owned(),
            have_id: "aa".to_owned(),
            latest: Some("0.4.0".to_owned()),
            id: Some("bb".to_owned()),
            state,
            said: None,
            problem: None,
        }
    }

    fn prs(state: UpdateState) -> ExtensionUpdate {
        update("kim:github-prs", "/data/installed/kim-github-prs", state)
    }

    fn with_problem(state: UpdateState) -> ExtensionUpdate {
        ExtensionUpdate {
            problem: Some("timed out".to_owned()),
            ..prs(state)
        }
    }

    #[test]
    fn the_heading_counts_updates_says_when_it_looked_and_what_couldnt_be_checked() {
        use UpdateState::{Current, Failed, Held, Ready, Unchecked, Waits};
        let cases = [
            (vec![prs(Ready), prs(Ready), prs(Current)], "2 updates"),
            (vec![prs(Ready), prs(Held)], "1 update"),
            (vec![prs(Current), prs(Waits), prs(Unchecked)], "up to date"),
            (Vec::new(), "up to date"),
            (
                vec![prs(Ready), with_problem(Ready)],
                "2 updates, 1 couldn't be checked",
            ),
            (
                vec![prs(Current), prs(Failed)],
                "up to date, 1 couldn't be checked",
            ),
            (vec![prs(Failed), prs(Failed)], "2 couldn't be checked"),
        ];
        for (updates, said) in cases {
            let counted: Vec<&ExtensionUpdate> = updates.iter().collect();
            assert_eq!(
                summary(&counted, CHECKED),
                format!("{said} · checked {CHECKED}")
            );
        }
        let new = prs(Unchecked);
        assert_eq!(summary(&[&new], ""), "not checked yet");
        assert_eq!(summary(&[&new], CHECKED), "not checked yet");
        assert_eq!(
            summary(&[&with_problem(Unchecked)], ""),
            "not checked yet, 1 couldn't be checked"
        );
    }

    #[test]
    fn about_says_where_it_came_from_and_why_there_is_no_update_to_take() {
        let waits = "it works with Mozaic >=0.3, and this is Mozaic 0.2.0";
        let pinned = "it's pinned at v0.3.0; mozaic ext update kim:github-prs --rev <tag> moves it";
        let cases = [
            (UpdateState::Unchecked, None, "Not checked yet".to_owned()),
            (
                UpdateState::Current,
                None,
                format!("Up to date, checked {CHECKED}"),
            ),
            (UpdateState::Ready, None, "0.4.0 is out".to_owned()),
            (
                UpdateState::Waits,
                Some(waits),
                format!("0.4.0 is out, but {waits}"),
            ),
            (
                UpdateState::Held,
                Some(pinned),
                "It's pinned at v0.3.0; mozaic ext update kim:github-prs --rev <tag> moves it"
                    .to_owned(),
            ),
            (
                UpdateState::Failed,
                Some("timed out"),
                "Couldn't check: timed out".to_owned(),
            ),
        ];
        for (state, said, shown) in cases {
            let update = ExtensionUpdate {
                said: said.map(str::to_owned),
                ..prs(state)
            };
            let facts = about(Some(Drawn::Own(&update)), CHECKED);
            let facts: Vec<(&str, &str)> = facts
                .iter()
                .map(|fact| (fact.label.as_str(), fact.value.as_str()))
                .collect();
            assert_eq!(
                facts,
                [
                    ("From", "https://github.com/kim/github-prs"),
                    ("Updates", shown.as_str()),
                ]
            );
        }
        assert_eq!(
            status(Drawn::Own(&with_problem(UpdateState::Ready)), CHECKED),
            "0.4.0 is out. The last look failed: timed out"
        );
        assert_eq!(
            status(Drawn::Under(&prs(UpdateState::Ready)), CHECKED),
            "0.4.0 of the download under it is out"
        );
        assert!(about(None, CHECKED).is_empty());
    }

    #[test]
    fn a_banner_says_what_is_out_and_the_command_that_takes_it_only_when_one_is_ready() {
        let shown = banner("github-prs", Some(&prs(UpdateState::Ready))).unwrap();
        assert_eq!(shown.title, "github-prs 0.4.0 is out");
        assert_eq!(
            shown.detail.as_deref(),
            Some("You have 0.3.0. Run mozaic ext update kim:github-prs in a terminal to take it.")
        );
        for state in [
            UpdateState::Unchecked,
            UpdateState::Current,
            UpdateState::Waits,
            UpdateState::Held,
            UpdateState::Failed,
        ] {
            assert!(banner("github-prs", Some(&prs(state))).is_none());
        }
        assert!(banner("github-prs", None).is_none());
    }
}
