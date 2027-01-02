use std::rc::Rc;

use futures::lock::Mutex;
use mozaic_catalog::{
    Extension, ExtensionUpdate, Installed, LoadProblems, NoteUpdates, NoteUpdatesReply,
    NotedUpdates, Source, UpdateNotes, UpdateState,
};
use mozaic_reactor::{Output, Process};
use mozaic_wit_json::U64;
use serde::Deserialize;

use crate::customizing::{Tools, answer};
use crate::mozaic_devtools::{CheckUpdates, Settings, UpdateChecks, UpdateMemory, UpdatesChecked};
use crate::names::folder_name;
use crate::suggesting::{DAY_MS, now};
use crate::{update_inbox, watched};

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;
const FIRST_MS: u32 = 60 * 1000;
const EVERY_MS: u32 = 10 * 60 * 1000;
const HOUR_MS: u64 = 60 * 60 * 1000;
const UNLOADED: &str = "your extension in ";
const WHY_UNLOADED: [&str; 2] = [" didn't load: ", " isn't built yet: "];
const SPEAKER: &str = "mozaic ext: ";
const NOW: &str = "just now";
const NO_REASON: &str = "it stopped before it was done";

#[derive(Clone, Default)]
pub struct Updates(Rc<Mutex<()>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    You,
    Timer,
}

#[derive(Debug, PartialEq, Eq)]
enum Asks {
    Nobody,
    Each(Vec<String>),
    Everyone,
}

#[derive(Clone, Deserialize)]
struct At {
    id: String,
    label: String,
}

#[derive(Clone, Deserialize)]
struct Looked {
    name: String,
    folder: String,
    from: String,
    have: At,
    latest: Option<At>,
    state: UpdateState,
    reached: Option<bool>,
    said: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    extensions: Vec<Looked>,
}

impl Looked {
    fn update(&self) -> ExtensionUpdate {
        ExtensionUpdate {
            name: self.name.clone(),
            folder: self.folder.clone(),
            from: self.from.clone(),
            have: self.have.label.clone(),
            have_id: self.have.id.clone(),
            latest: self.latest.as_ref().map(|latest| latest.label.clone()),
            id: self.latest.as_ref().map(|latest| latest.id.clone()),
            state: self.state,
            said: self.said.clone(),
            problem: None,
        }
    }
}

pub fn why(output: &Output) -> String {
    let last = output.tail(1);
    let said = last.trim();
    let said = said.strip_prefix(SPEAKER).unwrap_or(said);
    if said.is_empty() { NO_REASON } else { said }.to_owned()
}

fn read(output: &Output) -> Result<Vec<Looked>, String> {
    if !output.succeeded() {
        return Err(why(output));
    }
    serde_json::from_str(&output.tail(1))
        .map(|Listed { extensions }| extensions)
        .map_err(|error| format!("what it found can't be read: {error}"))
}

pub fn known<'a>(updates: &'a [ExtensionUpdate], name: &str) -> Option<&'a ExtensionUpdate> {
    updates.iter().find(|update| update.name == name)
}

fn carried(before: Option<&ExtensionUpdate>, seen: &Looked) -> ExtensionUpdate {
    let fresh = seen.update();
    let Some(before) = before
        .filter(|before| seen.state != UpdateState::Held && before.state != UpdateState::Held)
    else {
        return fresh;
    };
    if seen.have.id.is_empty() || seen.have.id == before.have_id {
        return ExtensionUpdate {
            folder: fresh.folder,
            from: fresh.from,
            ..before.clone()
        };
    }
    if before.id.as_ref() == Some(&seen.have.id) {
        return ExtensionUpdate {
            latest: Some(fresh.have.clone()),
            id: before.id.clone(),
            state: UpdateState::Current,
            said: None,
            ..fresh
        };
    }
    fresh
}

fn answered(before: Option<&ExtensionUpdate>, answer: &Looked) -> ExtensionUpdate {
    if answer.state != UpdateState::Failed {
        return answer.update();
    }
    let kept = carried(before, answer);
    match kept.state {
        UpdateState::Ready | UpdateState::Waits => ExtensionUpdate {
            problem: answer.said.clone(),
            ..kept
        },
        _ => answer.update(),
    }
}

fn after_looking(before: &[ExtensionUpdate], seen: &[Looked]) -> Vec<ExtensionUpdate> {
    seen.iter()
        .map(|seen| carried(known(before, &seen.name), seen))
        .collect()
}

fn after_checking(before: &[ExtensionUpdate], answers: &[Looked]) -> Vec<ExtensionUpdate> {
    answers
        .iter()
        .map(|each| answered(known(before, &each.name), each))
        .collect()
}

fn after_checking_one(
    mut updates: Vec<ExtensionUpdate>,
    name: &str,
    answer: Result<Vec<Looked>, String>,
) -> Vec<ExtensionUpdate> {
    let Some(at) = updates.iter().position(|update| update.name == name) else {
        return updates;
    };
    match answer {
        Ok(answers) => {
            if let Some(answer) = answers.iter().find(|answer| answer.name == name) {
                updates[at] = answered(Some(&updates[at]), answer);
            }
        }
        Err(reason) => updates[at].problem = Some(reason),
    }
    updates
}

fn all_failed(mut updates: Vec<ExtensionUpdate>, reason: &str) -> Vec<ExtensionUpdate> {
    for update in &mut updates {
        update.problem = Some(reason.to_owned());
    }
    updates
}

fn reached_something(answers: &[Looked]) -> bool {
    answers.iter().any(|answer| answer.reached == Some(true))
        || answers.iter().all(|answer| answer.reached != Some(false))
}

fn after_checking_all(
    before: &NotedUpdates,
    answers: &Result<Vec<Looked>, String>,
    by: By,
    when: String,
) -> NotedUpdates {
    match answers {
        Ok(answers) if by == By::Timer && !reached_something(answers) => before.clone(),
        Ok(answers) => NotedUpdates {
            checked: when,
            updates: after_checking(&before.updates, answers),
        },
        Err(reason) => NotedUpdates {
            checked: before.checked.clone(),
            updates: all_failed(before.updates.clone(), reason),
        },
    }
}

fn unloaded_folder(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(UNLOADED)?;
    WHY_UNLOADED
        .iter()
        .find_map(|why| rest.split_once(why))
        .map(|(folder, _)| folder)
}

fn same_folder(one: &str, other: &str) -> bool {
    if watched::downloaded(one) || watched::downloaded(other) {
        one == other
    } else {
        folder_name(one) == folder_name(other)
    }
}

fn is_about(line: &str, folder: &str) -> bool {
    unloaded_folder(line).is_some_and(|unloaded| same_folder(unloaded, folder))
}

fn runs_from(extension: &Extension, folder: &str) -> bool {
    extension.source == Source::Yours && same_folder(&extension.folder, folder)
}

fn is_under_yours(update: &ExtensionUpdate, installed: &[Extension]) -> bool {
    installed.iter().any(|each| {
        each.source != Source::Shipped
            && each.pkg == update.name
            && !watched::downloaded(&each.folder)
    })
}

fn due(last: &UpdateMemory, now: u64, updates: &[ExtensionUpdate], problems: &[String]) -> bool {
    let Some(at) = &last.at else {
        return true;
    };
    let wait = if last.reached { DAY_MS } else { HOUR_MS };
    let over = now.checked_sub(at.0).is_none_or(|since| since >= wait);
    over || problems
        .iter()
        .filter(|line| !last.problems.contains(line))
        .any(|line| updates.iter().any(|update| is_about(line, &update.folder)))
}

fn asks(by: By, on: bool, due: bool, updates: &[ExtensionUpdate]) -> Asks {
    if by == By::You {
        return Asks::Everyone;
    }
    if !on {
        return Asks::Nobody;
    }
    if due {
        return Asks::Everyone;
    }
    let unchecked: Vec<String> = updates
        .iter()
        .filter(|update| update.state == UpdateState::Unchecked)
        .map(|update| update.name.clone())
        .collect();
    if unchecked.is_empty() {
        Asks::Nobody
    } else {
        Asks::Each(unchecked)
    }
}

struct Placed<'a> {
    running: Vec<&'a ExtensionUpdate>,
    counted: Vec<&'a ExtensionUpdate>,
}

fn placed<'a>(
    updates: &'a [ExtensionUpdate],
    installed: &[Extension],
    problems: &[String],
) -> Placed<'a> {
    let is_off =
        |update: &ExtensionUpdate| problems.iter().any(|line| is_about(line, &update.folder));
    let runs =
        |update: &ExtensionUpdate| installed.iter().any(|each| runs_from(each, &update.folder));
    Placed {
        running: updates
            .iter()
            .filter(|update| runs(update) && !is_off(update))
            .collect(),
        counted: updates
            .iter()
            .filter(|update| is_off(update) || !is_under_yours(update, installed))
            .collect(),
    }
}

fn found(updates: &[&ExtensionUpdate]) -> String {
    let ready = updates
        .iter()
        .filter(|update| update.state == UpdateState::Ready)
        .count();
    let unknown = updates
        .iter()
        .filter(|update| update.problem.is_some() || update.state == UpdateState::Failed)
        .count();
    let out = match ready {
        0 => "No updates are out".to_owned(),
        1 => "1 update is out".to_owned(),
        ready => format!("{ready} updates are out"),
    };
    if unknown == 0 {
        out
    } else {
        format!("{out}; {unknown} couldn't be checked")
    }
}

async fn outdated(tools: &Tools, which: &[&str]) -> Result<Vec<Looked>, String> {
    let args = [&["ext", "outdated", "--json"], which].concat();
    read(&Process::run(&tools.cli(&args)).await)
}

async fn in_words(tools: &Tools) -> String {
    let output = Process::run(&tools.command("date", &["+%b %-d, %H:%M"])).await;
    if output.succeeded() {
        output.tail(1)
    } else {
        NOW.to_owned()
    }
}

async fn noted(before: &mut NotedUpdates, after: NotedUpdates) -> Result<(), String> {
    if *before == after {
        return Ok(());
    }
    let note = NoteUpdates {
        checked: after.checked.clone(),
        updates: after.updates.clone(),
    };
    match mozaic_reactor::request(CATALOG, &note).await? {
        NoteUpdatesReply::Ok { .. } => {
            *before = after;
            Ok(())
        }
        NoteUpdatesReply::Err { value } => Err(value),
    }
}

async fn looked_locally(tools: &Tools, notes: &mut NotedUpdates) -> Result<(), String> {
    let seen = outdated(tools, &["--local"]).await?;
    let after = NotedUpdates {
        checked: notes.checked.clone(),
        updates: after_looking(&notes.updates, &seen),
    };
    noted(notes, after).await
}

async fn checked_each(
    tools: &Tools,
    notes: &mut NotedUpdates,
    names: &[String],
) -> Result<(), String> {
    let mut updates = notes.updates.clone();
    for name in names {
        let answer = outdated(tools, &[name]).await;
        updates = after_checking_one(updates, name, answer);
    }
    let after = NotedUpdates {
        checked: notes.checked.clone(),
        updates,
    };
    noted(notes, after).await
}

async fn checked_all(
    tools: &Tools,
    notes: &mut NotedUpdates,
    problems: Vec<String>,
    by: By,
) -> Result<(), String> {
    let answers = outdated(tools, &[]).await;
    let checked = UpdatesChecked {
        at: U64(now()),
        reached: answers.as_deref().is_ok_and(reached_something),
        problems,
    };
    mozaic_reactor::emit(STREAM, &checked, None)?;
    let after = after_checking_all(notes, &answers, by, in_words(tools).await);
    noted(notes, after).await?;
    answers.map(drop)
}

async fn looked(tools: &Tools, updates: &Updates, by: By) -> Result<String, String> {
    let _alone = updates.0.lock().await;
    let mut notes = mozaic_reactor::query(CATALOG, &UpdateNotes {})?;
    if let Err(reason) = looked_locally(tools, &mut notes).await {
        eprintln!("looking at the extensions you added: {reason}");
    }
    let problems = mozaic_reactor::query(CATALOG, &LoadProblems {})?;
    let last = mozaic_reactor::query(STREAM, &UpdateChecks {})?;
    let settings: Settings = mozaic_reactor::settings()?;
    let due = due(&last, now(), &notes.updates, &problems);
    let asked = match asks(by, settings.check_for_updates, due, &notes.updates) {
        Asks::Nobody => Ok(()),
        Asks::Each(names) => checked_each(tools, &mut notes, &names).await,
        Asks::Everyone => checked_all(tools, &mut notes, problems, by).await,
    };
    let found = told(&notes.updates).await?;
    asked.map(|()| found)
}

async fn told(updates: &[ExtensionUpdate]) -> Result<String, String> {
    let installed = mozaic_reactor::query(CATALOG, &Installed {})?;
    let problems = mozaic_reactor::query(CATALOG, &LoadProblems {})?;
    let placed = placed(updates, &installed, &problems);
    update_inbox::tell(updates, &placed.running).await;
    Ok(found(&placed.counted))
}

pub async fn look(tools: Tools, updates: Updates) {
    if let Err(reason) = looked(&tools, &updates, By::Timer).await {
        eprintln!("checking the extensions you added for updates: {reason}");
    }
}

pub async fn check(tools: Tools, updates: Updates, id: String) {
    answer::<CheckUpdates>(&id, looked(&tools, &updates, By::You).await);
}

pub async fn check_one(tools: &Tools, updates: &Updates, name: &str) -> Result<(), String> {
    let _alone = updates.0.lock().await;
    let mut notes = mozaic_reactor::query(CATALOG, &UpdateNotes {})?;
    let asked = checked_each(tools, &mut notes, &[name.to_owned()]).await;
    told(&notes.updates).await?;
    asked
}

pub async fn follow(tools: Tools, updates: Updates) {
    mozaic_reactor::sleep(FIRST_MS).await;
    loop {
        look(tools.clone(), updates.clone()).await;
        mozaic_reactor::sleep(EVERY_MS).await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PRS: &str = "kim:github-prs";
    const FOLDER: &str = "/data/installed/kim-github-prs";
    const AT: u64 = 1_700_000_000_000;

    fn output(code: i32, lines: &[&str]) -> Output {
        Output {
            code: Some(code),
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        }
    }

    fn at(version: &str) -> At {
        At {
            id: format!("id-of-{version}"),
            label: version.to_owned(),
        }
    }

    fn look(name: &str, have: &str, state: UpdateState) -> Looked {
        Looked {
            name: name.to_owned(),
            folder: format!("/data/installed/{}", name.replace(':', "-")),
            from: "https://github.com/kim/github-prs".to_owned(),
            have: at(have),
            latest: None,
            state,
            reached: None,
            said: None,
        }
    }

    fn locally(have: &str) -> Looked {
        look(PRS, have, UpdateState::Unchecked)
    }

    fn held(have: &str) -> Looked {
        Looked {
            said: Some("it's pinned at v0.3.0".to_owned()),
            ..look(PRS, have, UpdateState::Held)
        }
    }

    fn out(have: &str, latest: &str, state: UpdateState) -> Looked {
        Looked {
            latest: Some(at(latest)),
            reached: Some(true),
            ..look(PRS, have, state)
        }
    }

    fn failed(have: &str) -> Looked {
        Looked {
            reached: Some(false),
            said: Some("curl: (28) timed out".to_owned()),
            ..look(PRS, have, UpdateState::Failed)
        }
    }

    fn known_as(answer: &Looked) -> Vec<ExtensionUpdate> {
        after_checking(&[], std::slice::from_ref(answer))
    }

    fn states(updates: &[ExtensionUpdate]) -> Vec<(&str, UpdateState)> {
        updates
            .iter()
            .map(|update| (update.name.as_str(), update.state))
            .collect()
    }

    #[test]
    fn what_outdated_found_is_read_from_its_last_line_and_a_run_that_fails_says_why() {
        let found = json!({ "format": 1, "extensions": [{
            "name": PRS,
            "folder": FOLDER,
            "from": "https://github.com/kim/github-prs",
            "have": { "id": "aa", "label": "0.3.0" },
            "latest": { "id": "bb", "label": "0.4.0" },
            "state": "ready",
            "reached": true,
            "said": null,
        }] })
        .to_string();
        let looked = read(&output(0, &["warning: something else", &found]))
            .ok()
            .unwrap();
        assert_eq!(
            looked[0].update(),
            ExtensionUpdate {
                name: PRS.into(),
                folder: FOLDER.into(),
                from: "https://github.com/kim/github-prs".into(),
                have: "0.3.0".into(),
                have_id: "aa".into(),
                latest: Some("0.4.0".into()),
                id: Some("bb".into()),
                state: UpdateState::Ready,
                said: None,
                problem: None,
            }
        );
        let why = |code, lines: &[&str]| read(&output(code, lines)).err().unwrap();
        assert_eq!(
            why(2, &["mozaic ext: jar isn't an extension you added"]),
            "jar isn't an extension you added"
        );
        assert_eq!(why(2, &[&found]), found);
        assert_eq!(why(137, &[]), "it stopped before it was done");
        assert!(why(0, &["nothing"]).starts_with("what it found can't be read: "));
    }

    fn last(ago: u64, reached: bool, problems: &[String]) -> UpdateMemory {
        UpdateMemory {
            at: Some(U64(AT - ago)),
            reached,
            problems: problems.to_vec(),
            told: None,
        }
    }

    #[test]
    fn a_check_is_due_first_then_a_day_after_one_that_reached_something_or_an_hour_after_none() {
        let due = |last: &UpdateMemory| due(last, AT, &[], &[]);
        assert!(due(&UpdateMemory {
            at: None,
            reached: false,
            problems: Vec::new(),
            told: None,
        }));
        assert!(!due(&last(DAY_MS - 1, true, &[])));
        assert!(due(&last(DAY_MS, true, &[])));
        assert!(!due(&last(HOUR_MS - 1, false, &[])));
        assert!(due(&last(HOUR_MS, false, &[])));
        let later = UpdateMemory {
            at: Some(U64(AT + 1)),
            ..last(0, true, &[])
        };
        assert!(due(&later));
    }

    #[test]
    fn a_new_problem_with_an_extension_you_added_makes_a_check_due_once() {
        let updates = known_as(&out("0.3.0", "0.3.0", UpdateState::Current));
        let line = |folder: &str, why: &str| vec![format!("your extension in {folder} {why}")];
        let off = line(FOLDER, "didn't load: it works with mozaic:agent <0.15");
        let due =
            |before: &[String], now: &[String]| due(&last(0, true, before), AT, &updates, now);
        assert!(due(&[], &off));
        assert!(!due(&off, &off));
        assert!(due(
            &off,
            &line(FOLDER, "didn't load: its reactor couldn't start")
        ));
        assert!(!due(&off, &[]));
        let yours = line("/config/extensions/queue", "didn't load: bad key");
        assert!(!due(&[], &yours));
        let longer = line(&format!("{FOLDER}-fork"), "didn't load: bad key");
        assert!(!due(&[], &longer));
    }

    #[test]
    fn the_setting_stops_every_automatic_request_and_never_yours() {
        let new = known_as(&locally("0.3.0"));
        for due in [true, false] {
            assert_eq!(asks(By::Timer, false, due, &new), Asks::Nobody);
            assert_eq!(asks(By::You, false, due, &new), Asks::Everyone);
            assert_eq!(asks(By::You, true, due, &new), Asks::Everyone);
        }
        assert_eq!(asks(By::Timer, true, true, &new), Asks::Everyone);
        assert_eq!(
            asks(By::Timer, true, false, &new),
            Asks::Each(vec![PRS.to_owned()])
        );
        let checked = known_as(&out("0.3.0", "0.4.0", UpdateState::Ready));
        assert_eq!(asks(By::Timer, true, false, &checked), Asks::Nobody);
    }

    #[test]
    fn a_check_reached_something_unless_every_place_it_asked_was_out_of_reach() {
        let asked = |reached| Looked {
            reached,
            ..locally("0.3.0")
        };
        assert!(reached_something(&[]));
        assert!(reached_something(&[asked(None)]));
        assert!(reached_something(&[asked(Some(false)), asked(Some(true))]));
        assert!(!reached_something(&[asked(Some(false)), asked(None)]));
    }

    #[test]
    fn a_failed_check_keeps_an_update_that_is_out_and_says_so_until_another_answer() {
        for state in [UpdateState::Ready, UpdateState::Waits] {
            let before = known_as(&Looked {
                said: Some("it works with Mozaic >=0.3".to_owned()),
                ..out("0.3.0", "0.4.0", state)
            });
            let after = after_checking(&before, &[failed("0.3.0")]);
            assert_eq!(
                after,
                [ExtensionUpdate {
                    problem: Some("curl: (28) timed out".to_owned()),
                    ..before[0].clone()
                }]
            );
            assert_eq!(after_checking(&after, &[failed("0.3.0")]), after);
            let again = after_checking(&after, &[out("0.3.0", "0.4.0", state)]);
            assert_eq!(again[0].problem, None);
            let changed = after_checking(&after, &[failed("0.3.5")]);
            assert_eq!(states(&changed), [(PRS, UpdateState::Failed)]);
        }
        let current = known_as(&out("0.3.0", "0.3.0", UpdateState::Current));
        let after = after_checking(&current, &[failed("0.3.0")]);
        assert_eq!(states(&after), [(PRS, UpdateState::Failed)]);
        assert_eq!(after[0].said.as_deref(), Some("curl: (28) timed out"));
    }

    #[test]
    fn a_folder_that_cant_be_read_for_a_moment_keeps_what_is_known() {
        let before = known_as(&out("0.3.0", "0.4.0", UpdateState::Ready));
        let unread = |looked: Looked| Looked {
            have: At {
                id: String::new(),
                label: String::new(),
            },
            ..looked
        };
        assert_eq!(after_looking(&before, &[unread(locally(""))]), before);
        let after = after_checking(&before, &[unread(failed(""))]);
        assert_eq!(states(&after), [(PRS, UpdateState::Ready)]);
        assert_eq!(after[0].have, "0.3.0");
    }

    #[test]
    fn an_update_on_the_command_line_is_current_at_once_and_another_version_is_checked() {
        let ready = known_as(&out("0.3.0", "0.4.0", UpdateState::Ready));
        assert_eq!(after_looking(&ready, &[locally("0.3.0")]), ready);
        let updated = after_looking(&ready, &[locally("0.4.0")]);
        assert_eq!(states(&updated), [(PRS, UpdateState::Current)]);
        assert_eq!(updated[0].have, "0.4.0");
        assert_eq!(updated[0].latest.as_deref(), Some("0.4.0"));
        assert_eq!(updated[0].problem, None);
        assert_eq!(asks(By::Timer, true, false, &updated), Asks::Nobody);
        let other = after_looking(&ready, &[locally("0.3.5")]);
        assert_eq!(states(&other), [(PRS, UpdateState::Unchecked)]);
        assert_eq!(other[0].latest, None);
    }

    #[test]
    fn one_added_is_checked_one_removed_is_gone_and_git_coming_back_brings_its_own_back() {
        let ready = known_as(&out("0.3.0", "0.4.0", UpdateState::Ready));
        let jar = look("jar", "0.1.0", UpdateState::Unchecked);
        let both = after_looking(&ready, &[locally("0.3.0"), jar.clone()]);
        assert_eq!(
            states(&both),
            [(PRS, UpdateState::Ready), ("jar", UpdateState::Unchecked)]
        );
        let each = Asks::Each(vec!["jar".to_owned()]);
        assert_eq!(asks(By::Timer, true, false, &both), each);
        let without_git = after_looking(&both, &[locally("0.3.0")]);
        assert_eq!(without_git, ready);
        let back = after_looking(&without_git, &[locally("0.3.0"), jar]);
        assert_eq!(asks(By::Timer, true, false, &back), each);
        assert_eq!(after_looking(&back, &[]), []);
    }

    #[test]
    fn a_pin_made_on_the_command_line_holds_it_and_taking_it_off_checks_it() {
        let ready = known_as(&out("0.3.0", "0.4.0", UpdateState::Ready));
        let pinned = after_looking(&ready, &[held("0.3.0")]);
        assert_eq!(pinned, [held("0.3.0").update()]);
        assert_eq!(asks(By::Timer, true, false, &pinned), Asks::Nobody);
        let free = after_looking(&pinned, &[locally("0.3.0")]);
        assert_eq!(states(&free), [(PRS, UpdateState::Unchecked)]);
    }

    #[test]
    fn checking_one_changes_only_that_one_and_a_run_that_fails_leaves_it_as_it_was() {
        let jar = look("jar", "0.1.0", UpdateState::Unchecked);
        let before = after_looking(
            &known_as(&out("0.3.0", "0.4.0", UpdateState::Ready)),
            &[locally("0.3.0"), jar.clone()],
        );
        let answer = Looked {
            latest: Some(at("0.2.0")),
            ..look("jar", "0.1.0", UpdateState::Ready)
        };
        let after = after_checking_one(before.clone(), "jar", Ok(vec![answer]));
        assert_eq!(
            states(&after),
            [(PRS, UpdateState::Ready), ("jar", UpdateState::Ready)]
        );
        let gone = "jar isn't an extension you added from someone else";
        let after = after_checking_one(before.clone(), "jar", Err(gone.to_owned()));
        assert_eq!(after[0], before[0]);
        assert_eq!(after[1].state, UpdateState::Unchecked);
        assert_eq!(after[1].problem.as_deref(), Some(gone));
        assert_eq!(
            asks(By::Timer, true, false, &after),
            Asks::Each(vec!["jar".to_owned()])
        );
        assert_eq!(
            after_checking_one(before.clone(), "jar", Ok(Vec::new())),
            before
        );
    }

    #[test]
    fn a_whole_run_that_fails_leaves_what_is_known_and_says_so_on_each() {
        let before = known_as(&out("0.3.0", "0.3.0", UpdateState::Current));
        let after = all_failed(before.clone(), "parsing /me/extensions/queue/wit");
        assert_eq!(
            after,
            [ExtensionUpdate {
                problem: Some("parsing /me/extensions/queue/wit".to_owned()),
                ..before[0].clone()
            }]
        );
    }

    #[test]
    fn an_automatic_check_that_reached_nothing_changes_nothing_and_yours_notes_each_failure() {
        let before = NotedUpdates {
            checked: "Jan 1, 09:12".to_owned(),
            updates: known_as(&out("0.3.0", "0.3.0", UpdateState::Current)),
        };
        let after = |by, answers: Result<Vec<Looked>, String>| {
            after_checking_all(&before, &answers, by, "Jan 2, 09:12".to_owned())
        };
        assert_eq!(after(By::Timer, Ok(vec![failed("0.3.0")])), before);
        let yours = after(By::You, Ok(vec![failed("0.3.0")]));
        assert_eq!(yours.checked, "Jan 2, 09:12");
        assert_eq!(states(&yours.updates), [(PRS, UpdateState::Failed)]);
        let reached = after(
            By::Timer,
            Ok(vec![out("0.3.0", "0.4.0", UpdateState::Ready)]),
        );
        assert_eq!(reached.checked, "Jan 2, 09:12");
        assert_eq!(states(&reached.updates), [(PRS, UpdateState::Ready)]);
        for by in [By::Timer, By::You] {
            let stopped = after(by, Err("bad wit".to_owned()));
            assert_eq!(stopped.checked, before.checked);
            assert_eq!(states(&stopped.updates), [(PRS, UpdateState::Current)]);
            assert_eq!(stopped.updates[0].problem.as_deref(), Some("bad wit"));
        }
    }

    fn installed(pkg: &str, source: &str, folder: &str) -> Extension {
        serde_json::from_value(json!({
            "pkg": pkg, "version": "0.3.0", "description": null, "source": source,
            "replacesShipped": false, "folder": folder, "reactor": true, "facts": [],
            "requests": [], "queries": [], "hears": [], "settings": false, "apps": [],
            "scratches": [], "tools": [], "uses": []
        }))
        .unwrap()
    }

    #[test]
    fn the_inbox_is_told_of_what_runs_and_your_check_counts_all_but_a_download_under_your_fork() {
        let download = known_as(&out("0.3.0", "0.4.0", UpdateState::Ready));
        let yours = [ExtensionUpdate {
            name: "jar".to_owned(),
            folder: "/me/extensions/jar".to_owned(),
            ..download[0].clone()
        }];
        let off = |folder: &str| vec![format!("your extension in {folder} didn't load: bad key")];
        let unbuilt = |folder: &str| {
            vec![format!(
                "your extension in {folder} isn't built yet: run mozaic build {folder}"
            )]
        };
        let fork = installed(PRS, "yours", "/me/extensions/github-prs");
        let itself = installed(PRS, "yours", FOLDER);
        let elsewhere = installed("kim:jar", "yours", "/private/me/extensions/jar");
        let cases = [
            (&download, vec![itself.clone()], Vec::new(), (1, 1)),
            (&download, Vec::new(), off(FOLDER), (0, 1)),
            (&download, vec![itself.clone()], off(FOLDER), (0, 1)),
            (&download, vec![itself], off("/me/x"), (1, 1)),
            (&download, vec![fork.clone()], Vec::new(), (0, 0)),
            (&download, vec![fork], off(FOLDER), (0, 1)),
            (&download, Vec::new(), Vec::new(), (0, 1)),
        ];
        for (updates, installed, problems, expected) in cases {
            let Placed { running, counted } = placed(updates, &installed, &problems);
            assert_eq!(
                (running.len(), counted.len()),
                expected,
                "{installed:?} {problems:?}"
            );
        }
        let count = |installed: &[Extension], problems: &[String]| {
            let Placed { running, counted } = placed(&yours, installed, problems);
            (running.len(), counted.len())
        };
        assert_eq!(count(std::slice::from_ref(&elsewhere), &[]), (1, 1));
        assert_eq!(
            count(&[elsewhere], &unbuilt("/private/me/extensions/jar")),
            (0, 1)
        );
        for source in ["shipped", "linked"] {
            let other = installed("mozaic:jar", source, "/app/extensions/jar");
            assert_eq!(count(&[other], &[]), (0, 1), "{source}");
        }
    }

    #[test]
    fn what_your_own_check_found_is_counted() {
        assert_eq!(found(&[]), "No updates are out");
        let ready = known_as(&out("0.3.0", "0.4.0", UpdateState::Ready));
        assert_eq!(found(&[&ready[0]]), "1 update is out");
        let failed = known_as(&failed("0.3.0"));
        assert_eq!(
            found(&[&ready[0], &failed[0]]),
            "1 update is out; 1 couldn't be checked"
        );
        assert_eq!(found(&[&ready[0], &ready[0]]), "2 updates are out");
    }
}
