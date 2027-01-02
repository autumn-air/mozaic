use std::cell::RefCell;
use std::rc::Rc;

use mozaic_catalog::{
    ExtensionUpdate, LastUpdateReview, NoteUpdateReview, NoteUpdateReviewReply, UpdateNotes,
    UpdateReview, UpdateStage,
};
use mozaic_reactor::{Output, Process};

use crate::customizing::{self, Tools};
use crate::sharing::{self, Told};
use crate::tooling;
use crate::updating::{self, Updates};

const CATALOG: &str = mozaic_catalog::PACKAGE;
const PAGE: &str = ":update:";
const WAITS: i32 = 1;
const TO_BUILD: &str = "build";
const TO_UPDATE: &str = "update";
const UPDATED: &str = "updated";
const CURRENT: &str = "current";
const SHORT: usize = 12;
const CUT_SHORT: &str = "Mozaic restarted while it was working. Try again to see where it is.";

#[derive(Clone, Default)]
pub struct Running(Rc<RefCell<Option<String>>>);

struct Busy(Running);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Look,
    Build(String),
    Update(String),
}

impl Running {
    fn start(&self, name: &str) -> Result<Busy, String> {
        customizing::checked_either(name)?;
        let mut running = self.0.borrow_mut();
        if let Some(other) = running.as_deref() {
            let other = other.rsplit(':').next().unwrap_or(other);
            return Err(format!(
                "Mozaic is still updating {other}; try again when it's done"
            ));
        }
        *running = Some(name.to_owned());
        Ok(Busy(self.clone()))
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.0.take();
    }
}

impl Step {
    fn id(&self) -> Option<&String> {
        match self {
            Step::Look => None,
            Step::Build(id) | Step::Update(id) => Some(id),
        }
    }

    fn args<'a>(&'a self, name: &'a str) -> Vec<&'a str> {
        let agreed = match self {
            Step::Look => None,
            Step::Build(_) => Some("--build"),
            Step::Update(_) => Some("--yes"),
        };
        let only = self.id().map(|id| ["--expect", id.as_str()]);
        ["ext", "update", name]
            .into_iter()
            .chain(agreed)
            .chain(["--json"])
            .chain(only.into_iter().flatten())
            .collect()
    }

    fn working(&self) -> UpdateStage {
        match self {
            Step::Look => UpdateStage::Looking,
            Step::Build(_) => UpdateStage::Building,
            Step::Update(_) => UpdateStage::Updating,
        }
    }

    fn asked_at(&self) -> UpdateStage {
        match self {
            Step::Look => UpdateStage::Failed,
            Step::Build(_) => UpdateStage::AsksToBuild,
            Step::Update(_) => UpdateStage::AsksToUpdate,
        }
    }
}

fn going(
    step: &Step,
    name: &str,
    before: Option<UpdateReview>,
    known: Option<&ExtensionUpdate>,
) -> UpdateReview {
    let stage = step.working();
    let reviewed = before.filter(|before| {
        before.name == name && step.id().is_some() && before.id.as_ref() == step.id()
    });
    if let Some(before) = reviewed {
        return UpdateReview {
            stage,
            needs_tools: false,
            ..before
        };
    }
    UpdateReview {
        name: name.to_owned(),
        have: known.map(|known| known.have.clone()).unwrap_or_default(),
        latest: known.and_then(|known| known.latest.clone()),
        id: step.id().cloned(),
        link: None,
        stage,
        said: String::new(),
        needs_tools: false,
    }
}

fn reached(code: Option<i32>, result: &str) -> Option<UpdateStage> {
    match (code, result) {
        (Some(WAITS), TO_BUILD) => Some(UpdateStage::AsksToBuild),
        (Some(WAITS), TO_UPDATE) => Some(UpdateStage::AsksToUpdate),
        (Some(0), UPDATED) => Some(UpdateStage::Updated),
        (Some(0), CURRENT) => Some(UpdateStage::Current),
        _ => None,
    }
}

fn versions(stage: UpdateStage, told: &Told, have: String) -> (String, Option<String>) {
    match &told.from {
        _ if stage == UpdateStage::Current => (told.to.clone(), None),
        Some(from) if *from == told.to => (have, Some(told.id.chars().take(SHORT).collect())),
        Some(from) => (from.clone(), Some(told.to.clone())),
        None => (have, Some(told.to.clone())),
    }
}

fn reviewed(going: UpdateReview, stage: UpdateStage, told: Told, said: &[String]) -> UpdateReview {
    let (have, latest) = versions(stage, &told, going.have);
    UpdateReview {
        name: going.name,
        have,
        latest,
        id: Some(told.id),
        link: told.link,
        stage,
        said: said.join("\n").trim().to_owned(),
        needs_tools: stage == UpdateStage::AsksToBuild && sharing::compiles(said),
    }
}

fn failed(going: UpdateReview, output: &Output) -> UpdateReview {
    let why = updating::why(output);
    let said = if going.have.is_empty() {
        why
    } else {
        format!("{} is still the one you have. {why}", going.have)
    };
    UpdateReview {
        stage: UpdateStage::Failed,
        said,
        ..going
    }
}

fn after(step: &Step, going: UpdateReview, output: &Output, lacks_tools: bool) -> UpdateReview {
    if lacks_tools {
        let asked = match step {
            Step::Look => failed(going, output),
            Step::Build(_) | Step::Update(_) => going,
        };
        return UpdateReview {
            stage: step.asked_at(),
            needs_tools: true,
            ..asked
        };
    }
    let ended = sharing::ended(output)
        .and_then(|(told, said)| Some((reached(output.code, &told.result)?, told, said)));
    match ended {
        Some((stage, told, said)) => reviewed(going, stage, told, said),
        None => failed(going, output),
    }
}

fn cut_short(review: UpdateReview) -> Option<UpdateReview> {
    matches!(
        review.stage,
        UpdateStage::Looking | UpdateStage::Building | UpdateStage::Updating
    )
    .then(|| UpdateReview {
        stage: UpdateStage::Failed,
        said: CUT_SHORT.to_owned(),
        ..review
    })
}

async fn noted(review: UpdateReview) -> Result<(), String> {
    match mozaic_reactor::request(CATALOG, &NoteUpdateReview { review }).await? {
        NoteUpdateReviewReply::Ok { .. } => Ok(()),
        NoteUpdateReviewReply::Err { value } => Err(value),
    }
}

async fn taken(
    tools: &Tools,
    updates: Updates,
    busy: Busy,
    step: &Step,
    going: UpdateReview,
) -> Result<(), String> {
    noted(going.clone()).await?;
    let name = going.name.clone();
    if *step == Step::Look
        && let Err(reason) = customizing::show(Some(format!("{PAGE}{name}"))).await
    {
        eprintln!("couldn't show the update of {name} in Extensions: {reason}");
    }
    let output = Process::run(&tools.reviewing(&step.args(&name))).await;
    let lacks_tools = output.code == Some(tooling::LACKING) && tooling::lacks_any(tools).await;
    let after = after(step, going, &output, lacks_tools);
    let nothing_newer = after.stage == UpdateStage::Current;
    drop(busy);
    noted(after).await?;
    if nothing_newer {
        updating::check_one(tools, &updates, &name).await?;
    } else if matches!(step, Step::Update(_)) {
        updating::look(tools.clone(), updates).await;
    }
    Ok(())
}

pub fn start(
    tools: Tools,
    updates: Updates,
    running: &Running,
    name: &str,
    step: Step,
) -> Result<(), String> {
    let busy = running.start(name)?;
    let before = mozaic_reactor::query(CATALOG, &LastUpdateReview {})?;
    let notes = mozaic_reactor::query(CATALOG, &UpdateNotes {})?;
    let going = going(&step, name, before, updating::known(&notes.updates, name));
    mozaic_reactor::spawn(async move {
        let name = going.name.clone();
        if let Err(reason) = taken(&tools, updates, busy, &step, going).await {
            eprintln!("updating {name}: {reason}");
        }
    });
    Ok(())
}

async fn ended_what_was_cut_short() -> Result<(), String> {
    let review = mozaic_reactor::query(CATALOG, &LastUpdateReview {})?;
    match review.and_then(cut_short) {
        Some(review) => noted(review).await,
        None => Ok(()),
    }
}

pub async fn after_restart() {
    if let Err(reason) = ended_what_was_cut_short().await {
        eprintln!("saying an update was cut short: {reason}");
    }
}

#[cfg(test)]
mod tests {
    use mozaic_catalog::{ExtensionUpdate, UpdateReview, UpdateStage, UpdateState};
    use mozaic_reactor::Output;

    use super::*;

    const PRS: &str = "kim:github-prs";
    const NEW: &str = "bb22bb22bb22bb22";
    const LINK: &str = "https://github.com/kim/github-prs/compare/aa...bb";
    const STAGES: [UpdateStage; 8] = [
        UpdateStage::Looking,
        UpdateStage::AsksToBuild,
        UpdateStage::Building,
        UpdateStage::AsksToUpdate,
        UpdateStage::Updating,
        UpdateStage::Updated,
        UpdateStage::Current,
        UpdateStage::Failed,
    ];

    fn output(code: i32, text: &str) -> Output {
        Output {
            code: Some(code),
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    fn told(result: &str) -> String {
        format!(
            r#"{{"result":"{result}","from":"0.3.0","to":"0.4.0","id":"{NEW}","link":"{LINK}"}}"#
        )
    }

    fn entry() -> ExtensionUpdate {
        ExtensionUpdate {
            name: PRS.to_owned(),
            folder: "/data/installed/kim-github-prs".to_owned(),
            from: "https://github.com/kim/github-prs".to_owned(),
            have: "0.3.0".to_owned(),
            have_id: "aa11aa11aa11aa11".to_owned(),
            latest: Some("0.4.0".to_owned()),
            id: Some(NEW.to_owned()),
            state: UpdateState::Ready,
            said: None,
            problem: None,
        }
    }

    fn at(stage: UpdateStage) -> UpdateReview {
        UpdateReview {
            name: PRS.to_owned(),
            have: "0.3.0".to_owned(),
            latest: Some("0.4.0".to_owned()),
            id: Some(NEW.to_owned()),
            link: Some(LINK.to_owned()),
            stage,
            said: "It can\n  new: notify".to_owned(),
            needs_tools: false,
        }
    }

    fn build() -> Step {
        Step::Build(NEW.to_owned())
    }

    fn update() -> Step {
        Step::Update(NEW.to_owned())
    }

    fn looked(code: i32, text: &str) -> UpdateReview {
        let going = going(&Step::Look, PRS, None, Some(&entry()));
        after(&Step::Look, going, &output(code, text), false)
    }

    #[test]
    fn each_step_names_the_extension_and_all_but_the_first_only_what_was_reviewed() {
        for name in [PRS, "github-prs"] {
            assert_eq!(Step::Look.args(name), ["ext", "update", name, "--json"]);
            assert_eq!(
                build().args(name),
                ["ext", "update", name, "--build", "--json", "--expect", NEW]
            );
            assert_eq!(
                update().args(name),
                ["ext", "update", name, "--yes", "--json", "--expect", NEW]
            );
        }
    }

    #[test]
    fn a_name_is_a_download_or_a_folder_of_yours_and_nothing_else() {
        let running = Running::default();
        for name in [PRS, "github-prs"] {
            assert!(running.start(name).is_ok(), "{name}");
        }
        for name in ["../x", "a:b:c", "", "--yes", "kim:", "a/b"] {
            let refused = running.start(name).err().unwrap();
            assert!(refused.contains("can't name an extension"), "{refused}");
        }
    }

    #[test]
    fn a_second_update_waits_until_the_first_is_done() {
        let running = Running::default();
        let first = running.start(PRS).unwrap();
        for name in ["jar", PRS] {
            assert_eq!(
                running.start(name).err().unwrap(),
                "Mozaic is still updating github-prs; try again when it's done"
            );
        }
        drop(first);
        assert!(running.start("jar").is_ok());
    }

    #[test]
    fn it_starts_from_what_is_known_and_later_steps_from_the_review_they_were_asked_on() {
        let looking = going(
            &Step::Look,
            PRS,
            Some(at(UpdateStage::Failed)),
            Some(&entry()),
        );
        assert_eq!(
            looking,
            UpdateReview {
                link: None,
                said: String::new(),
                id: None,
                ..at(UpdateStage::Looking)
            }
        );
        let building = going(
            &build(),
            PRS,
            Some(UpdateReview {
                needs_tools: true,
                ..at(UpdateStage::AsksToBuild)
            }),
            Some(&entry()),
        );
        assert_eq!(building, at(UpdateStage::Building));
        let others = UpdateReview {
            name: "jar".to_owned(),
            ..at(UpdateStage::AsksToUpdate)
        };
        let updating = going(&update(), PRS, Some(others), Some(&entry()));
        assert_eq!(
            updating,
            UpdateReview {
                link: None,
                said: String::new(),
                ..at(UpdateStage::Updating)
            }
        );
        let unknown = going(&Step::Look, "jar", None, None);
        assert_eq!((unknown.have.as_str(), unknown.latest), ("", None));
    }

    #[test]
    fn each_result_leads_to_its_stage_with_what_the_command_said() {
        let review = "It can\n  new: notify";
        for (code, result, stage) in [
            (1, "build", UpdateStage::AsksToBuild),
            (1, "update", UpdateStage::AsksToUpdate),
            (0, "updated", UpdateStage::Updated),
        ] {
            let after = looked(code, &format!("{review}\n{}", told(result)));
            let needs_tools = stage == UpdateStage::AsksToBuild;
            assert_eq!(
                after,
                UpdateReview {
                    needs_tools,
                    ..at(stage)
                },
                "{result}"
            );
        }
        let theme = format!("It has nothing to compile\n{}", told("build"));
        assert!(!looked(1, &theme).needs_tools);
    }

    #[test]
    fn nothing_newer_says_only_the_version_you_have() {
        let current = r#"{"result":"current","from":"0.4.0","to":"0.4.0","id":"bb22","link":null}"#;
        let after = looked(0, &format!("github-prs is up to date at bb22\n{current}"));
        assert_eq!(after.stage, UpdateStage::Current);
        assert_eq!((after.have.as_str(), after.latest), ("0.4.0", None));
    }

    #[test]
    fn two_commits_of_one_version_are_told_apart_by_their_ids() {
        let known = ExtensionUpdate {
            have: "aa11aa11aa11".to_owned(),
            latest: Some("bb22bb22bb22".to_owned()),
            ..entry()
        };
        let same = told("build").replace("0.4.0", "0.3.0");
        let going = going(&Step::Look, "github-prs", None, Some(&known));
        let after = after(&Step::Look, going, &output(1, &same), false);
        assert_eq!(after.have, "aa11aa11aa11");
        assert_eq!(after.latest.as_deref(), Some("bb22bb22bb22"));
    }

    #[test]
    fn anything_else_failed_and_says_which_version_you_still_have_and_why() {
        let changed =
            "github-prs changed after you looked at it: it's at 2b now, not 1a; look at it again";
        let said = |why: &str| format!("0.3.0 is still the one you have. {why}");
        for (code, text, why) in [
            (2, format!("It can\nmozaic ext: {changed}"), changed),
            (
                3,
                "mozaic ext: it has no release".to_owned(),
                "it has no release",
            ),
            (137, String::new(), "it stopped before it was done"),
            (2, told("updated"), &told("updated")),
            (0, told("update"), &told("update")),
            (1, told("added"), &told("added")),
        ] {
            let after = looked(code, &text);
            assert_eq!(after.stage, UpdateStage::Failed, "{text}");
            assert_eq!(after.said, said(why));
            assert!(!after.needs_tools);
        }
        let unknown = going(&Step::Look, "jar", None, None);
        let gone = output(2, "mozaic ext: you have no extension named jar");
        assert_eq!(
            after(&Step::Look, unknown, &gone, false).said,
            "you have no extension named jar"
        );
    }

    #[test]
    fn without_the_tools_it_goes_back_to_the_step_that_needs_them() {
        let stopped = "a review\nmozaic ext: this needs Rust, which isn't installed; run mozaic doctor --building";
        for (step, asked) in [
            (build(), UpdateStage::AsksToBuild),
            (update(), UpdateStage::AsksToUpdate),
        ] {
            let going = going(&step, PRS, Some(at(asked)), None);
            assert_eq!(
                after(&step, going.clone(), &output(4, stopped), true),
                UpdateReview {
                    needs_tools: true,
                    ..at(asked)
                }
            );
            let there = after(&step, going, &output(4, stopped), false);
            assert_eq!(there.stage, UpdateStage::Failed);
            assert!(!there.needs_tools);
        }
        let looking = going(&Step::Look, PRS, None, Some(&entry()));
        let cloning = after(&Step::Look, looking, &output(4, stopped), true);
        assert_eq!(cloning.stage, UpdateStage::Failed);
        assert!(cloning.needs_tools);
    }

    #[test]
    fn a_restart_ends_what_was_working_and_leaves_what_waits_for_you() {
        for stage in STAGES {
            let working = matches!(
                stage,
                UpdateStage::Looking | UpdateStage::Building | UpdateStage::Updating
            );
            let expected = working.then(|| UpdateReview {
                said: "Mozaic restarted while it was working. Try again to see where it is."
                    .to_owned(),
                ..at(UpdateStage::Failed)
            });
            assert_eq!(cut_short(at(stage)), expected, "{stage:?}");
        }
    }
}
