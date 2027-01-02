use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mozaic_reactor::{Command, Process, Restarted};
use mozaic_wit_json::{Answer, Event, U64};

use crate::customizing::{self, Making, Tools, Watching};
use crate::feedback;
use crate::origin;
use crate::reports::{Report, parse};
use crate::sharing::{self, Routes};
use crate::update_page::{self, Running, Step};
use crate::updating::{self, Updates};
use mozaic_ui::Printed;

use crate::mozaic_devtools::{
    AddExtension, AddExtensionReply, AllowReads, AllowReadsReply, AnswerComments,
    AnswerCommentsReply, Build, BuildExtension, BuildExtensionReply, BuildExtensionUpdate,
    BuildExtensionUpdateReply, BuildFinished, BuildReply, BuildStarted, Building, CatchUpKeep,
    CatchUpKeepReply, CatchUpLand, CatchUpLandReply, CatchUpShow, CatchUpShowReply, ChangeCopy,
    ChangeCopyReply, ChangeCore, ChangeCoreReply, ChangeHere, ChangeHereReply, ChangeWithClaude,
    ChangeWithClaudeReply, CheckBuildingTools, CheckBuildingToolsReply, CheckUpdates,
    CheckUpdatesReply, Customize, CustomizeReply, Deploy, DeployAsked, DeployForcing,
    DeployLandedSeen, DeployNow, DeployNowReply, DeployReply, DraftReply, DraftReplyReply,
    FeedbackAbout, FeedbackAboutReply, Fix, FixLoad, FixLoadReply, FixReply, FixStopped,
    FixStoppedReply, InstallBuildingTools, InstallBuildingToolsReply, KeepCopy, KeepCopyReply,
    ListInStore, ListInStoreReply, MakeExtension, MakeExtensionReply, Merge, MergeReply,
    NewExtension, NewExtensionReply, OfferUpstream, OfferUpstreamReply, OpenFeedback,
    OpenFeedbackReply, PostReply, PostReplyReply, PreviewExtension, PreviewExtensionReply,
    PreviewExtensionUpdate, PreviewExtensionUpdateReply, PreviewFeedback, PreviewFeedbackReply,
    PushToGithub, PushToGithubReply, Reactor, Reset, ResetReply, RunTests, RunTestsReply,
    SendFeedback, SendFeedbackReply, Settings, SkipReply, SkipReplyReply, StartFeedback,
    StartFeedbackReply, UpdateExtension, UpdateExtensionReply, Yours,
};

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const UNSET: &str = "Set `checkout` under [extensions.\"mozaic:devtools\"] in settings.toml to your Mozaic checkout";
const NO_CARD: &str = "The Send feedback card is gone: use Change it with your agent… from a right-click, ⌘P, or Help";
const NO_ISSUES: &str = "Mozaic no longer files feedback as an issue: use Change it with your agent… to have your agent make the change, and make a PR from it";
const NO_TOOLS: &str =
    "The extension builder can't find the mozaic command or your settings folder";
const SLOW_WITHIN: Duration = Duration::from_secs(300);
const UPDATED_FOR_MS: u32 = 60_000;
const ASKED: u8 = 0;
const NOT_ASKED: u8 = 1;

#[derive(Default)]
pub struct Builder {
    running: Rc<Cell<bool>>,
    watching: Watching,
    routes: Routes,
    updates: Updates,
    updating: Running,
}

fn quoted(path: &str) -> String {
    let escaped = |text: &str| -> String {
        text.chars()
            .flat_map(|c| {
                let special = matches!(c, '\\' | '"' | '$' | '`');
                special.then_some('\\').into_iter().chain([c])
            })
            .collect()
    };
    match path.strip_prefix("~/") {
        Some(rest) => format!("\"$HOME/{}\"", escaped(rest)),
        None => format!("\"{}\"", escaped(path)),
    }
}

fn build_script(checkout: &str, build: &str) -> String {
    format!("cd -- {} && {build} 2>&1", quoted(checkout))
}

async fn finish(command: Command, stream: String, running: Rc<Cell<bool>>, started: Instant) {
    let output = Process::run(&command).await;
    let last = output.tail(1);
    let succeeded = output.succeeded();
    let finished = BuildFinished {
        succeeded,
        summary: if succeeded {
            last
        } else {
            format!("Failed: {last}")
        },
        ms: U64(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)),
    };
    if let Err(reason) = mozaic_reactor::emit(&stream, &finished, None) {
        eprintln!("couldn't record the finished build: {reason}");
    }
    running.set(false);
    crate::progress::checkout().await;
}

async fn updated_for_a_minute(commits: Vec<String>) {
    mozaic_reactor::sleep(UPDATED_FOR_MS).await;
    if let Err(reason) = mozaic_reactor::emit(STREAM, &DeployLandedSeen { commits }, None) {
        eprintln!("couldn't record that the update is no longer new: {reason}");
    }
}

fn answered(code: u8) -> Printed {
    Printed {
        text: String::new(),
        code,
    }
}

fn take_deploy_now(caused_by: &str) -> Result<Printed, String> {
    if !mozaic_reactor::query(STREAM, &DeployAsked {})? {
        return Ok(answered(NOT_ASKED));
    }
    mozaic_reactor::emit(STREAM, &DeployForcing { asked: false }, Some(caused_by))?;
    Ok(answered(ASKED))
}

fn record_report(report: Report, caused_by: &str) -> Result<Printed, String> {
    match report {
        Report::Held(held) => mozaic_reactor::emit(STREAM, &held, Some(caused_by))?,
        Report::Landed(landed) => {
            let commits = landed
                .merged
                .iter()
                .map(|merged| merged.commit.clone())
                .collect();
            let landed_something = !landed.landed.is_empty();
            mozaic_reactor::emit(STREAM, &landed, Some(caused_by))?;
            if landed_something {
                mozaic_reactor::spawn(updated_for_a_minute(commits));
                crate::catchingup::note_update();
                if let Some(tools) = Tools::from_env() {
                    mozaic_reactor::spawn(crate::catchingup::check_all(tools));
                }
            }
        }
        Report::Failed(failed) => mozaic_reactor::emit(STREAM, &failed, Some(caused_by))?,
        Report::Dropped(dropped) => mozaic_reactor::emit(STREAM, &dropped, Some(caused_by))?,
        Report::Asked => return take_deploy_now(caused_by),
        Report::Behind(title) => mozaic_reactor::spawn(origin::behind(title)),
        Report::CaughtUp => mozaic_reactor::spawn(origin::caught_up()),
    }
    Ok(answered(0))
}

impl Builder {
    fn update_step(&self, name: &str, step: Step) -> Result<(), String> {
        let tools = Tools::from_env().ok_or_else(|| NO_TOOLS.to_owned())?;
        update_page::start(tools, self.updates.clone(), &self.updating, name, step)
    }
}

impl Reactor for Builder {
    fn deploy_now(&mut self, event: Event<DeployNow>) -> Result<Answer<DeployNowReply>, String> {
        let asked = DeployForcing { asked: true };
        mozaic_reactor::emit(STREAM, &asked, Some(&event.id))?;
        Ok(Answer::Now(DeployNowReply::Ok { value: () }))
    }

    fn deploy(&mut self, event: Event<Deploy>) -> Result<Answer<DeployReply>, String> {
        let reply = parse(&event.payload.args).and_then(|report| record_report(report, &event.id));
        Ok(Answer::Now(reply.into()))
    }

    fn build(&mut self, event: Event<Build>) -> Result<Answer<BuildReply>, String> {
        let Event { id, stream, .. } = event;
        let settings: Settings = mozaic_reactor::settings()?;
        if settings.checkout.trim().is_empty() {
            let value = UNSET.to_owned();
            return Ok(Answer::Now(BuildReply::Err { value }));
        }
        if self.running.get() {
            let value = "A build is already running".to_owned();
            return Ok(Answer::Now(BuildReply::Err { value }));
        }
        self.running.set(true);
        let started = BuildStarted {
            command: settings.build.clone(),
        };
        mozaic_reactor::emit(&stream, &started, Some(&id))?;
        mozaic_reactor::spawn(crate::progress::checkout());
        let script = build_script(settings.checkout.trim(), &settings.build);
        mozaic_reactor::spawn(finish(
            Command::new("/bin/sh", &["-c", &script], "/"),
            stream,
            Rc::clone(&self.running),
            Instant::now(),
        ));
        Ok(Answer::Now(BuildReply::Ok { value: () }))
    }

    fn customize(&mut self, event: Event<Customize>) -> Result<Answer<CustomizeReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for_either(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(CustomizeReply::Err { value })),
        };
        let watching = self.watching.clone();
        let making = if customizing::names_a_download(&payload.name) {
            Making::Fork
        } else {
            Making::Copy
        };
        mozaic_reactor::spawn(customizing::make::<Customize>(
            tools,
            payload.name,
            id,
            watching,
            making,
        ));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn new_extension(
        &mut self,
        event: Event<NewExtension>,
    ) -> Result<Answer<NewExtensionReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(NewExtensionReply::Err { value })),
        };
        let watching = self.watching.clone();
        mozaic_reactor::spawn(customizing::make::<NewExtension>(
            tools,
            payload.name,
            id,
            watching,
            Making::New { template: None },
        ));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn make_extension(
        &mut self,
        event: Event<MakeExtension>,
    ) -> Result<Answer<MakeExtensionReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(MakeExtensionReply::Err { value })),
        };
        let watching = self.watching.clone();
        mozaic_reactor::spawn(customizing::make::<MakeExtension>(
            tools,
            payload.name,
            id,
            watching,
            Making::New {
                template: Some(payload.template),
            },
        ));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn preview_extension(
        &mut self,
        event: Event<PreviewExtension>,
    ) -> Result<Answer<PreviewExtensionReply>, String> {
        let Event { id, payload, .. } = event;
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(PreviewExtensionReply::Err { value }));
        };
        let routes = self.routes.clone();
        mozaic_reactor::spawn(sharing::preview(tools, routes, payload.url, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn build_extension(
        &mut self,
        event: Event<BuildExtension>,
    ) -> Result<Answer<BuildExtensionReply>, String> {
        let Event { id, payload, .. } = event;
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(BuildExtensionReply::Err { value }));
        };
        let routes = self.routes.clone();
        mozaic_reactor::spawn(sharing::build(tools, routes, payload.url, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn add_extension(
        &mut self,
        event: Event<AddExtension>,
    ) -> Result<Answer<AddExtensionReply>, String> {
        let Event { id, payload, .. } = event;
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(AddExtensionReply::Err { value }));
        };
        let routes = self.routes.clone();
        let updates = self.updates.clone();
        mozaic_reactor::spawn(sharing::add(tools, routes, updates, payload.url, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn check_updates(
        &mut self,
        event: Event<CheckUpdates>,
    ) -> Result<Answer<CheckUpdatesReply>, String> {
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(CheckUpdatesReply::Err { value }));
        };
        mozaic_reactor::spawn(updating::check(tools, self.updates.clone(), event.id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn preview_extension_update(
        &mut self,
        event: Event<PreviewExtensionUpdate>,
    ) -> Result<Answer<PreviewExtensionUpdateReply>, String> {
        let PreviewExtensionUpdate { name } = event.payload;
        Ok(Answer::Now(match self.update_step(&name, Step::Look) {
            Ok(()) => PreviewExtensionUpdateReply::Ok { value: () },
            Err(value) => PreviewExtensionUpdateReply::Err { value },
        }))
    }

    fn build_extension_update(
        &mut self,
        event: Event<BuildExtensionUpdate>,
    ) -> Result<Answer<BuildExtensionUpdateReply>, String> {
        let BuildExtensionUpdate { name, id } = event.payload;
        Ok(Answer::Now(
            match self.update_step(&name, Step::Build(id)) {
                Ok(()) => BuildExtensionUpdateReply::Ok { value: () },
                Err(value) => BuildExtensionUpdateReply::Err { value },
            },
        ))
    }

    fn update_extension(
        &mut self,
        event: Event<UpdateExtension>,
    ) -> Result<Answer<UpdateExtensionReply>, String> {
        let UpdateExtension { name, id } = event.payload;
        Ok(Answer::Now(
            match self.update_step(&name, Step::Update(id)) {
                Ok(()) => UpdateExtensionReply::Ok { value: () },
                Err(value) => UpdateExtensionReply::Err { value },
            },
        ))
    }

    fn check_building_tools(
        &mut self,
        event: Event<CheckBuildingTools>,
    ) -> Result<Answer<CheckBuildingToolsReply>, String> {
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(CheckBuildingToolsReply::Err { value }));
        };
        mozaic_reactor::spawn(crate::tooling::check(tools, event.id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn install_building_tools(
        &mut self,
        event: Event<InstallBuildingTools>,
    ) -> Result<Answer<InstallBuildingToolsReply>, String> {
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(InstallBuildingToolsReply::Err { value }));
        };
        mozaic_reactor::spawn(crate::tooling::install(tools, event.id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn run_tests(&mut self, event: Event<RunTests>) -> Result<Answer<RunTestsReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(RunTestsReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::test(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn offer_upstream(
        &mut self,
        event: Event<OfferUpstream>,
    ) -> Result<Answer<OfferUpstreamReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(OfferUpstreamReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::offer(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn list_in_store(
        &mut self,
        event: Event<ListInStore>,
    ) -> Result<Answer<ListInStoreReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(ListInStoreReply::Err { value })),
        };
        mozaic_reactor::spawn(crate::listing::list(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn push_to_github(
        &mut self,
        event: Event<PushToGithub>,
    ) -> Result<Answer<PushToGithubReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(PushToGithubReply::Err { value })),
        };
        mozaic_reactor::spawn(crate::pushing::push(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn allow_reads(&mut self, event: Event<AllowReads>) -> Result<Answer<AllowReadsReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for_either(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(AllowReadsReply::Err { value })),
        };
        mozaic_reactor::spawn(crate::reads::allow(tools, payload.name, payload.on, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn reset(&mut self, event: Event<Reset>) -> Result<Answer<ResetReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(ResetReply::Err { value })),
        };
        let watching = self.watching.clone();
        mozaic_reactor::spawn(customizing::reset(tools, payload.name, id, watching));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn draft_reply(&mut self, event: Event<DraftReply>) -> Result<Answer<DraftReplyReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(DraftReplyReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::draft_reply(tools, payload, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn post_reply(&mut self, event: Event<PostReply>) -> Result<Answer<PostReplyReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(PostReplyReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::post_reply(tools, payload, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn skip_reply(&mut self, event: Event<SkipReply>) -> Result<Answer<SkipReplyReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(SkipReplyReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::skip_reply(tools, payload, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn answer_comments(
        &mut self,
        event: Event<AnswerComments>,
    ) -> Result<Answer<AnswerCommentsReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(AnswerCommentsReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::answer_comments(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn keep_copy(&mut self, event: Event<KeepCopy>) -> Result<Answer<KeepCopyReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(KeepCopyReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::keep_copy(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn merge(&mut self, event: Event<Merge>) -> Result<Answer<MergeReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(MergeReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::merge(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn catch_up_land(
        &mut self,
        event: Event<CatchUpLand>,
    ) -> Result<Answer<CatchUpLandReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(CatchUpLandReply::Err { value })),
        };
        mozaic_reactor::spawn(crate::catchrun::land(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn catch_up_keep(
        &mut self,
        event: Event<CatchUpKeep>,
    ) -> Result<Answer<CatchUpKeepReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(CatchUpKeepReply::Err { value })),
        };
        mozaic_reactor::spawn(crate::catchrun::keep(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn catch_up_show(
        &mut self,
        event: Event<CatchUpShow>,
    ) -> Result<Answer<CatchUpShowReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(CatchUpShowReply::Err { value })),
        };
        mozaic_reactor::spawn(crate::catchrun::show(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn change_copy(&mut self, event: Event<ChangeCopy>) -> Result<Answer<ChangeCopyReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(ChangeCopyReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::change(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn change_core(&mut self, event: Event<ChangeCore>) -> Result<Answer<ChangeCoreReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(ChangeCoreReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::change_core(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn fix(&mut self, event: Event<Fix>) -> Result<Answer<FixReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(FixReply::Err { value })),
        };
        mozaic_reactor::spawn(customizing::fix(tools, payload.name, id));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn fix_load(&mut self, event: Event<FixLoad>) -> Result<Answer<FixLoadReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(FixLoadReply::Err { value })),
        };
        let watching = self.watching.clone();
        mozaic_reactor::spawn(customizing::fix_load(tools, payload, id, watching));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn fix_stopped(&mut self, event: Event<FixStopped>) -> Result<Answer<FixStoppedReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for_either(&payload.name) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(FixStoppedReply::Err { value })),
        };
        let watching = self.watching.clone();
        mozaic_reactor::spawn(customizing::fix_stopped(tools, payload, id, watching));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn open_feedback(
        &mut self,
        _event: Event<OpenFeedback>,
    ) -> Result<Answer<OpenFeedbackReply>, String> {
        let value = NO_CARD.to_owned();
        Ok(Answer::Now(OpenFeedbackReply::Err { value }))
    }

    fn start_feedback(
        &mut self,
        _event: Event<StartFeedback>,
    ) -> Result<Answer<StartFeedbackReply>, String> {
        let value = NO_CARD.to_owned();
        Ok(Answer::Now(StartFeedbackReply::Err { value }))
    }

    fn feedback_about(
        &mut self,
        event: Event<FeedbackAbout>,
    ) -> Result<Answer<FeedbackAboutReply>, String> {
        let Event { id, payload, .. } = event;
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(FeedbackAboutReply::Err { value }));
        };
        mozaic_reactor::spawn(feedback::about(tools, id, self.watching.clone(), payload));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn change_here(&mut self, event: Event<ChangeHere>) -> Result<Answer<ChangeHereReply>, String> {
        let Event { id, payload, .. } = event;
        let Some(tools) = Tools::from_env() else {
            let value = NO_TOOLS.to_owned();
            return Ok(Answer::Now(ChangeHereReply::Err { value }));
        };
        mozaic_reactor::spawn(feedback::here(tools, id, self.watching.clone(), payload));
        Ok(Answer::Later(SLOW_WITHIN))
    }

    fn send_feedback(
        &mut self,
        _event: Event<SendFeedback>,
    ) -> Result<Answer<SendFeedbackReply>, String> {
        let value = NO_ISSUES.to_owned();
        Ok(Answer::Now(SendFeedbackReply::Err { value }))
    }

    fn preview_feedback(
        &mut self,
        _event: Event<PreviewFeedback>,
    ) -> Result<Answer<PreviewFeedbackReply>, String> {
        let value = NO_ISSUES.to_owned();
        Ok(Answer::Now(PreviewFeedbackReply::Err { value }))
    }

    fn change_with_claude(
        &mut self,
        event: Event<ChangeWithClaude>,
    ) -> Result<Answer<ChangeWithClaudeReply>, String> {
        let Event { id, payload, .. } = event;
        let tools = match tools_for(&payload.about) {
            Ok(tools) => tools,
            Err(value) => return Ok(Answer::Now(ChangeWithClaudeReply::Err { value })),
        };
        let watching = self.watching.clone();
        mozaic_reactor::spawn(feedback::change(tools, id, watching, payload));
        Ok(Answer::Later(SLOW_WITHIN))
    }
}

fn tools_for(name: &str) -> Result<Tools, String> {
    let tools = Tools::from_env().ok_or_else(|| NO_TOOLS.to_owned())?;
    customizing::checked(name)?;
    Ok(tools)
}

fn tools_for_either(name: &str) -> Result<Tools, String> {
    let tools = Tools::from_env().ok_or_else(|| NO_TOOLS.to_owned())?;
    customizing::checked_either(name)?;
    Ok(tools)
}

impl Restarted for Builder {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        if let Some(tools) = Tools::from_env() {
            for yours in mozaic_reactor::query(STREAM, &Yours {})? {
                self.watching.start(&tools, &yours.folder);
            }
            let settings: Settings = mozaic_reactor::settings()?;
            if let Some(warm) = tools.warm(settings.warm_builds) {
                Process::start(&warm);
            }
            mozaic_reactor::spawn(crate::tooling::first_look(tools.clone()));
            mozaic_reactor::spawn(update_page::after_restart());
            mozaic_reactor::spawn(crate::progress::follow_core_changes(tools.sdk().to_owned()));
            mozaic_reactor::spawn(customizing::follow_folders(
                tools.clone(),
                self.watching.clone(),
            ));
            mozaic_reactor::spawn(crate::suggesting::follow_kept(tools.clone()));
            mozaic_reactor::spawn(crate::listing::follow_listed(tools.clone()));
            mozaic_reactor::spawn(updating::follow(tools.clone(), self.updates.clone()));
            crate::catchingup::note_update();
            mozaic_reactor::spawn(crate::catchingup::follow(tools.clone()));
            mozaic_reactor::spawn(customizing::follow_offers(tools, self.watching.clone()));
            mozaic_reactor::spawn(crate::progress::all());
            mozaic_reactor::spawn(crate::progress::checkout());
        }
        if !mozaic_reactor::query(STREAM, &Building {})? {
            return Ok(());
        }
        let stopped = BuildFinished {
            succeeded: false,
            summary: "Stopped when the extension builder restarted".to_owned(),
            ms: U64(0),
        };
        mozaic_reactor::emit(STREAM, &stopped, None)
    }
}

#[cfg(test)]
mod tests {
    use super::{build_script, quoted};

    fn built_in(home: &std::path::Path, checkout: &str) -> String {
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", &build_script(checkout, "pwd -P")])
            .current_dir(home)
            .env("HOME", home)
            .output()
            .expect("running /bin/sh");
        String::from_utf8(output.stdout).expect("utf-8 from pwd")
    }

    #[test]
    fn a_build_runs_in_the_checkout_whatever_its_folder_is_called() {
        let temporary = tempfile::tempdir().expect("a temporary folder");
        let home = temporary.path().canonicalize().expect("its real path");
        let names = [
            "a b",
            "it's",
            "my \"odd\" one",
            "$HOME",
            "$(echo no)",
            "`echo no`",
            "back\\slash",
            "two\nlines",
            "-P",
            "-x",
        ];
        for name in names {
            let folder = home.join(name);
            std::fs::create_dir(&folder).expect("making the checkout");
            let there = format!("{}\n", folder.display());
            assert_eq!(built_in(&home, name), there, "{name:?}");
            assert_eq!(built_in(&home, &format!("~/{name}")), there, "~/{name:?}");
        }
    }

    #[test]
    fn a_checkout_is_quoted_for_the_shell_with_home_spelled_out() {
        assert_eq!(quoted("~/source/mozaic"), "\"$HOME/source/mozaic\"");
        assert_eq!(
            quoted("/tmp/my \"odd\" $dir"),
            "\"/tmp/my \\\"odd\\\" \\$dir\""
        );
    }
}
