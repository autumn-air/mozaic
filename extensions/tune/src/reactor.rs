use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt;
use futures::future::{Either, select};
use mozaic_agent::{
    AnswerChanged, CarryOnSent, CommandsOffered, OptionsChanged, PermissionAnswered,
    PermissionAsked, QuestionAnswered, SessionStarted, Steered, SubagentStarted, TextAdded,
    ToolCalled, ToolUpdated, TurnFinished, TurnInterrupted, TurnStarted,
};
use mozaic_agent::{Prompt, PromptInNewClaude, PromptInNewClaudeReply, PromptReply, UsageLimits};
use mozaic_attention::{Action, Clear, Raise, Severity};
use mozaic_catalog::ExtensionsLoaded;
use mozaic_catalog::SavedScriptsNoted;
use mozaic_reactor::{Command, Output, Process, Restarted};
use mozaic_sketch::PicksSent;
use mozaic_terminal::{BlockStarted, SessionEnded as ShellEnded, SessionStarted as ShellStarted};
use mozaic_wit_json::{Answer, Event, U64};
use mozaic_workspace::{
    Opened, PanelAdded, PanelRenamed, SaveWorkspaceTemplate, SaveWorkspaceTemplateReply,
    WorkspaceCreated, WorkspaceRenamed, Workspaces,
};

use crate::checks::{self, Leaf, can_undo, yours};
use crate::cli;
use crate::daily::{self, Conditions};
use crate::fetch;
use crate::files::{self, Taken, Written};
use crate::habits::Typing;
use crate::ideascheck;
use crate::inventory;
use crate::ledger;
use crate::modelcheck;
use crate::mozaic_tune::{
    Accept, AcceptIn, AcceptInReply, AcceptReply, AcceptWithComments, AcceptWithCommentsReply,
    AddSite, AddSiteReply, Applied, AvailabilityNoted, Available, CancelKeeping,
    CancelKeepingReply, Change, ClosedTerminals, CommandTyped, CommandUsed, Deny, DenyReply,
    Digest, FileWritten, Finding, Held, KeepUsage, KeepUsageReply, KeepingNoted, Kept, LastReview,
    ModelSeen, Moment, MomentNoted, NotYet, NotYetReply, NoteAvailable, NoteAvailableReply,
    NoteCommand, NoteCommandReply, NotePanelTitles, NotePanelTitlesReply, NoteSetting,
    NoteSettingReply, PanelTitlesNoted, Proposal, Reactor, RemoveSite, RemoveSiteReply,
    RequestChanges, RequestChangesReply, ResearchFailed, ResearchFinished, ReviewFailed,
    ReviewFinished, ReviewNow, ReviewNowReply, ReviewStarted, SentForYou, SettingEdit,
    SettingNoted, Settings, SitesEditor, SitesEditorReply, StartKeeping, StartKeepingReply,
    ToolTrouble, TuneUp, TuneUpApplied, TuneUpDenied, TuneUpRevised, TuneUpState, TuneUpUndone,
    TuneUpWatched, Undo, UndoReply, UnkeepUsage, UnkeepUsageReply, UsageKept, UsageKind,
    UsageUnkept, WorkspaceNamed,
};
use crate::noticing::{Noticer, Said};
use crate::outcomes;
use crate::research;
use crate::review::{self, Material};
use crate::scriptfix;
use crate::shelf;
use crate::tidy;
use crate::usage;
use crate::usagecheck;
use crate::words::{
    called_title, element_name, failure_cause, fingerprint, redact, short_unit, skill_named,
};

const STREAM: &str = crate::mozaic_tune::PACKAGE;
const MOST_WORKSPACES: usize = 64;
const WITHIN: Duration = Duration::from_secs(1500);
const REVIEW_TIMEOUT_MS: u32 = 1_200_000;
const REVISION_TIMEOUT_MS: u32 = 300_000;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const WINDOW: &str = "mozaic:window";
const SHOW_APP: &str = "mozaic:window/show-app";
const TUNE_UPS: &str = "mozaic:tune/tune-ups";
const COMMENT_LIMIT: usize = 1_000;
const FILE_KIND: &str = "tune-file";
const PROMPT_KIND: &str = "tune-prompt";
const ANSWER_KIND: &str = "tune-answer";
const REMEMBERED_FOLDERS: usize = 5;
const FAILED: &str = "failed";
const AGENT_INPUT_LIMIT: u64 = 256_000;
const FAILURE_OUTPUT_LIMIT: u64 = 64_000;

#[derive(Default)]
pub struct Tuner {
    noticer: Noticer,
    typing: Typing,
    reviewing: Rc<Cell<bool>>,
    active: Rc<Cell<u64>>,
    offered: HashSet<String>,
    announced: HashMap<&'static str, String>,
    workspace_names: HashMap<String, String>,
}

impl Restarted for Tuner {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        self.active.set(daily::now());
        mozaic_reactor::spawn(follow_daily(
            Rc::clone(&self.reviewing),
            Rc::clone(&self.active),
        ));
        Ok(())
    }
}

fn enabled() -> bool {
    mozaic_reactor::settings_or(Settings::defaults).enabled
}

fn note(moments: impl IntoIterator<Item = Moment>, caused_by: &str) -> Result<(), String> {
    for moment in moments {
        mozaic_reactor::emit(STREAM, &MomentNoted { moment }, Some(caused_by))?;
    }
    Ok(())
}

fn count(trouble: Option<ToolTrouble>, caused_by: &str) -> Result<(), String> {
    trouble.map_or(Ok(()), |fact| {
        mozaic_reactor::emit(STREAM, &fact, Some(caused_by))
    })
}

fn seen(fact: Option<ModelSeen>, caused_by: &str) -> Result<(), String> {
    fact.map_or(Ok(()), |fact| {
        mozaic_reactor::emit(STREAM, &fact, Some(caused_by))
    })
}

fn announce(
    announced: &mut HashMap<&'static str, String>,
    kind: UsageKind,
    mut names: Vec<Available>,
    caused_by: &str,
) -> Result<(), String> {
    names.sort_by(|a, b| a.name.cmp(&b.name));
    names.dedup_by(|a, b| a.name == b.name);
    names.truncate(usage::ANNOUNCED_NAMES);
    if names.is_empty() {
        return Ok(());
    }
    let listed: Vec<&str> = names.iter().map(|each| each.name.as_str()).collect();
    let hash = fingerprint(&listed.join("\n"));
    let key = usage::kind_name(kind);
    if announced.get(key) == Some(&hash) {
        return Ok(());
    }
    announced.insert(key, hash);
    mozaic_reactor::emit(STREAM, &AvailabilityNoted { kind, names }, Some(caused_by))
}

fn read_agent_input(content: &mozaic_common::ContentRef) -> Option<crate::noticing::AgentInput> {
    if content.bytes.0 > AGENT_INPUT_LIMIT {
        return None;
    }
    crate::noticing::agent_input(&mozaic_reactor::content::read(content).ok()?)
}

fn read_cause(output: &mozaic_common::ContentRef) -> Option<&'static str> {
    if output.bytes.0 > FAILURE_OUTPUT_LIMIT {
        return None;
    }
    let bytes = mozaic_reactor::content::read(output).ok()?;
    failure_cause(&String::from_utf8_lossy(&bytes))
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME isn't set".to_owned())
}

fn data_folder() -> Result<PathBuf, String> {
    std::env::var_os("MOZAIC_EXTENSION_DATA")
        .map(PathBuf::from)
        .ok_or_else(|| "the daemon gave this extension no data folder".to_owned())
}

fn reply_later<R, T>(id: &str, result: Result<T, String>)
where
    R: mozaic_wit_json::Request,
    R::Reply: From<Result<T, String>>,
{
    if let Err(reason) = mozaic_reactor::reply::<R>(id, &R::Reply::from(result)) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

fn now(ts: u64) -> U64 {
    U64(ts)
}

macro_rules! said {
    ($event:expr, $turn:expr) => {
        Said {
            terminal: &$event.stream,
            ts: $event.ts,
            turn: $turn,
        }
    };
}

impl Reactor for Tuner {
    fn session_started(&mut self, event: Event<SessionStarted>) -> Result<(), String> {
        if !enabled() {
            return Ok(());
        }
        let fact = self.noticer.options(&event.stream, &event.payload.options);
        seen(fact, &event.id)
    }

    fn commands_offered(&mut self, event: Event<CommandsOffered>) -> Result<(), String> {
        let names: Vec<String> = event
            .payload
            .commands
            .iter()
            .filter_map(|command| element_name(command.name.trim_start_matches('/')))
            .collect();
        self.offered.extend(names.iter().cloned());
        if !enabled() {
            return Ok(());
        }
        let skills = names
            .into_iter()
            .map(|name| Available { name, unit: None })
            .collect();
        announce(&mut self.announced, UsageKind::Skill, skills, &event.id)
    }

    fn extensions_loaded(&mut self, event: Event<ExtensionsLoaded>) -> Result<(), String> {
        if !enabled() {
            return Ok(());
        }
        let mut extensions = Vec::new();
        let mut tools = Vec::new();
        for extension in &event.payload.extensions {
            let unit = short_unit(&extension.pkg);
            for function in &extension.tools {
                let named = format!("{unit}_{function}").replace('-', "_");
                if let Some(name) = element_name(&named) {
                    tools.push(Available {
                        name,
                        unit: Some(unit.clone()),
                    });
                }
            }
            if let Some(name) = element_name(&unit) {
                extensions.push(Available { name, unit: None });
            }
        }
        announce(
            &mut self.announced,
            UsageKind::Extension,
            extensions,
            &event.id,
        )?;
        announce(&mut self.announced, UsageKind::Tool, tools, &event.id)?;
        shelf::read(&mut self.announced, &event.id)
    }

    fn saved_scripts_noted(&mut self, event: Event<SavedScriptsNoted>) -> Result<(), String> {
        if !enabled() {
            return Ok(());
        }
        let names = event.payload.scripts.into_iter().map(|script| script.name);
        shelf::note(&mut self.announced, names.collect(), &event.id)
    }

    fn options_changed(&mut self, event: Event<OptionsChanged>) -> Result<(), String> {
        if !enabled() {
            return Ok(());
        }
        let fact = self.noticer.options(&event.stream, &event.payload.options);
        seen(fact, &event.id)
    }

    fn subagent_started(&mut self, event: Event<SubagentStarted>) -> Result<(), String> {
        if !enabled() {
            return Ok(());
        }
        let started = &event.payload;
        let home = home().ok();
        let fact = self.noticer.subagent_started(
            &event.stream,
            &started.session_id,
            &started.title,
            started.role.as_deref(),
            |name| inventory::definition_model(home.as_deref()?, started.cwd.as_deref(), name),
        );
        seen(fact, &event.id)
    }

    fn turn_started(&mut self, event: Event<TurnStarted>) -> Result<(), String> {
        self.active.set(event.ts);
        if !enabled() {
            return Ok(());
        }
        let started = &event.payload;
        let sources: Vec<Option<String>> = started
            .excerpts
            .iter()
            .map(|each| each.source.clone())
            .collect();
        let moments = self.noticer.turn_started(
            &said!(event, started.turn),
            &started.prompt,
            &started.cwd,
            &sources,
        );
        if let Some(skill) = skill_named(&started.prompt)
            && self.offered.contains(&skill)
        {
            self.noticer.skill_used(&event.stream, &skill);
        }
        note(moments, &event.id)
    }

    fn text_added(&mut self, event: Event<TextAdded>) -> Result<(), String> {
        self.noticer.text_added(&event.stream, &event.payload.text);
        Ok(())
    }

    fn steered(&mut self, event: Event<Steered>) -> Result<(), String> {
        self.active.set(event.ts);
        if !enabled() {
            return Ok(());
        }
        let moment = self
            .noticer
            .steered(&said!(event, event.payload.turn), &event.payload.text);
        note([moment], &event.id)
    }

    fn turn_interrupted(&mut self, event: Event<TurnInterrupted>) -> Result<(), String> {
        self.active.set(event.ts);
        let counted = self.noticer.usage_finished(&event.stream);
        if !enabled() {
            return Ok(());
        }
        if let Some(fact) = counted {
            mozaic_reactor::emit(STREAM, &fact, Some(&event.id))?;
        }
        let moment = self
            .noticer
            .interrupted(&said!(event, event.payload.turn), &event.payload.reason);
        note([moment], &event.id)
    }

    fn turn_finished(&mut self, event: Event<TurnFinished>) -> Result<(), String> {
        let counted = self.noticer.usage_finished(&event.stream);
        if !enabled() {
            return Ok(());
        }
        if let Some(fact) = counted {
            mozaic_reactor::emit(STREAM, &fact, Some(&event.id))?;
        }
        let moment = self
            .noticer
            .turn_finished(&said!(event, event.payload.turn));
        note(moment, &event.id)
    }

    fn permission_asked(&mut self, event: Event<PermissionAsked>) -> Result<(), String> {
        let ask = &event.payload.ask;
        let options = ask
            .options
            .iter()
            .map(|option| (option.id.clone(), option.kind.clone()))
            .collect();
        self.noticer
            .permission_asked(&event.stream, &ask.ask, &ask.tool, &ask.title, options);
        Ok(())
    }

    fn permission_answered(&mut self, event: Event<PermissionAnswered>) -> Result<(), String> {
        self.active.set(event.ts);
        if !enabled() {
            return Ok(());
        }
        let Some((moment, trouble)) = self.noticer.permission_answered(
            &said!(event, event.payload.turn),
            &event.payload.ask,
            event.payload.chosen.as_deref(),
        ) else {
            return Ok(());
        };
        note([moment], &event.id)?;
        count(trouble, &event.id)
    }

    fn question_answered(&mut self, event: Event<QuestionAnswered>) -> Result<(), String> {
        self.active.set(event.ts);
        if !enabled() {
            return Ok(());
        }
        let moment = self
            .noticer
            .question_answered(&said!(event, event.payload.turn), &event.payload.answer);
        note(moment, &event.id)
    }

    fn answer_changed(&mut self, event: Event<AnswerChanged>) -> Result<(), String> {
        self.active.set(event.ts);
        if !enabled() {
            return Ok(());
        }
        let moment = self
            .noticer
            .answer_changed(&said!(event, event.payload.turn), &event.payload.answer);
        note([moment], &event.id)
    }

    fn tool_called(&mut self, event: Event<ToolCalled>) -> Result<(), String> {
        let tool = &event.payload.tool;
        let title = called_title(&tool.kind, &tool.title);
        self.noticer.tool_called(&event.stream, &tool.id, &title);
        self.noticer
            .tool_used(&event.stream, &title, &tool.locations);
        self.noticer
            .agent_called(&event.stream, &tool.id, &tool.title);
        self.read_agent_call(&event.stream, &tool.id, tool.input.as_ref());
        if crate::habits::is_run_tool(&tool.title) {
            self.read_claude_run(&tool.id, tool.input.as_ref(), event.ts);
        }
        Ok(())
    }

    fn tool_updated(&mut self, event: Event<ToolUpdated>) -> Result<(), String> {
        if self.typing.awaits_run(&event.payload.id) && event.payload.input.is_some() {
            self.read_claude_run(&event.payload.id, event.payload.input.as_ref(), event.ts);
        }
        self.read_agent_call(
            &event.stream,
            &event.payload.id,
            event.payload.input.as_ref(),
        );
        if !enabled() || event.payload.status.as_deref() != Some(FAILED) {
            return Ok(());
        }
        let (moment, trouble) = self.noticer.tool_failed(
            &said!(event, event.payload.turn),
            &event.payload.id,
            event.payload.title.as_deref(),
            event.payload.output.as_ref().and_then(read_cause),
        );
        note(moment, &event.id)?;
        count(trouble, &event.id)
    }

    fn carry_on_sent(&mut self, event: Event<CarryOnSent>) -> Result<(), String> {
        self.noticer.carry_on(&event.stream);
        Ok(())
    }

    fn block_started(&mut self, event: Event<BlockStarted>) -> Result<(), String> {
        self.active.set(event.ts);
        if !enabled() {
            return Ok(());
        }
        let started = &event.payload;
        let Some(typed) = self.typing.typed(&event.stream, event.ts, &started.command) else {
            return Ok(());
        };
        let fact = CommandTyped {
            line: typed.line,
            folder: started.cwd.clone(),
            after: typed.after,
        };
        mozaic_reactor::emit(STREAM, &fact, Some(&event.id))
    }

    fn workspace_created(&mut self, event: Event<WorkspaceCreated>) -> Result<(), String> {
        let WorkspaceCreated {
            workspace, name, ..
        } = event.payload;
        self.name_workspace(workspace, name, &event.id)
    }

    fn workspace_renamed(&mut self, event: Event<WorkspaceRenamed>) -> Result<(), String> {
        let WorkspaceRenamed { workspace, name } = event.payload;
        self.name_workspace(workspace, name, &event.id)
    }

    fn panel_added(&mut self, event: Event<PanelAdded>) -> Result<(), String> {
        self.active.set(event.ts);
        if !enabled() {
            return Ok(());
        }
        self.know_workspaces(&event.payload.workspace, &event.id)?;
        let fact = crate::mozaic_tune::PanelsOpened {
            workspace: event.payload.workspace,
            kind: event.payload.panel.kind,
        };
        mozaic_reactor::emit(STREAM, &fact, Some(&event.id))
    }

    fn panel_renamed(&mut self, event: Event<PanelRenamed>) -> Result<(), String> {
        let PanelRenamed { panel, name } = event.payload;
        let fact = crate::mozaic_tune::TerminalNamed {
            terminal: panel,
            name,
        };
        mozaic_reactor::emit(STREAM, &fact, Some(&event.id))
    }

    fn shell_ended(&mut self, event: Event<ShellEnded>) -> Result<(), String> {
        let fact = crate::mozaic_tune::TerminalClosed {
            terminal: event.stream,
        };
        mozaic_reactor::emit(STREAM, &fact, Some(&event.id))
    }

    fn shell_started(&mut self, event: Event<ShellStarted>) -> Result<(), String> {
        let fact = crate::mozaic_tune::TerminalOpened {
            terminal: event.stream,
        };
        mozaic_reactor::emit(STREAM, &fact, Some(&event.id))
    }

    fn picks_sent(&mut self, event: Event<PicksSent>) -> Result<(), String> {
        if !enabled() {
            return Ok(());
        }
        let sent = SentForYou {
            terminal: event.payload.sent.terminal,
            at: now(event.ts),
        };
        mozaic_reactor::emit(STREAM, &sent, Some(&event.id))
    }

    fn review_now(&mut self, event: Event<ReviewNow>) -> Result<Answer<ReviewNowReply>, String> {
        if self.reviewing.get() {
            let value = "A review is already running".to_owned();
            return Ok(Answer::Now(ReviewNowReply::Err { value }));
        }
        self.reviewing.set(true);
        mozaic_reactor::spawn(reviewed(event.id, Rc::clone(&self.reviewing)));
        Ok(Answer::Later(WITHIN))
    }

    fn accept(&mut self, event: Event<Accept>) -> Result<Answer<AcceptReply>, String> {
        let sending = Sending {
            from: event.stream,
            terminal: None,
        };
        mozaic_reactor::spawn(accepted(event.id, event.payload.id, sending, event.ts));
        Ok(Answer::Later(WITHIN))
    }

    fn accept_in(&mut self, event: Event<AcceptIn>) -> Result<Answer<AcceptInReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ts,
            ..
        } = event;
        let sending = Sending {
            from: stream,
            terminal: Some(payload.terminal).filter(|terminal| !terminal.is_empty()),
        };
        mozaic_reactor::spawn(accepted_in(id, payload.id, sending, ts));
        Ok(Answer::Later(WITHIN))
    }

    fn accept_with_comments(
        &mut self,
        event: Event<AcceptWithComments>,
    ) -> Result<Answer<AcceptWithCommentsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ts,
            ..
        } = event;
        let sending = Sending {
            from: stream,
            terminal: None,
        };
        mozaic_reactor::spawn(accepted_with_comments(
            id,
            payload.id,
            payload.comment,
            sending,
            ts,
        ));
        Ok(Answer::Later(WITHIN))
    }

    fn not_yet(&mut self, event: Event<NotYet>) -> Result<Answer<NotYetReply>, String> {
        mozaic_reactor::spawn(watched(event.id, event.payload.id));
        Ok(Answer::Later(WITHIN))
    }

    fn request_changes(
        &mut self,
        event: Event<RequestChanges>,
    ) -> Result<Answer<RequestChangesReply>, String> {
        let Event { id, payload, .. } = event;
        mozaic_reactor::spawn(changes_requested(id, payload.id, payload.comment));
        Ok(Answer::Later(WITHIN))
    }

    fn deny(&mut self, event: Event<Deny>) -> Result<Answer<DenyReply>, String> {
        let Event { id, payload, .. } = event;
        mozaic_reactor::spawn(denied(id, payload.id, payload.reason));
        Ok(Answer::Later(WITHIN))
    }

    fn keep_usage(&mut self, event: Event<KeepUsage>) -> Result<Answer<KeepUsageReply>, String> {
        let KeepUsage { row, reason } = event.payload;
        let reason = redact(reason.trim(), usage::REASON_LIMIT);
        let reason = if reason.is_empty() {
            "Kept".to_owned()
        } else {
            reason
        };
        let result = if usage::is_row_id(&row) {
            mozaic_reactor::emit(STREAM, &UsageKept { row, reason }, Some(&event.id))
        } else {
            Err("That isn't a row Tune-ups knows".to_owned())
        };
        Ok(Answer::Now(KeepUsageReply::from(result)))
    }

    fn sites_editor(
        &mut self,
        _event: Event<SitesEditor>,
    ) -> Result<Answer<SitesEditorReply>, String> {
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        Ok(Answer::Now(SitesEditorReply::Ok {
            value: crate::sites::editor(&settings.research_sites),
        }))
    }

    fn add_site(&mut self, event: Event<AddSite>) -> Result<Answer<AddSiteReply>, String> {
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        let result = crate::sites::added(&settings.research_sites, &event.payload.host)
            .and_then(|now| mozaic_reactor::save_setting(&["research-sites"], &now));
        Ok(Answer::Now(AddSiteReply::from(result)))
    }

    fn remove_site(&mut self, event: Event<RemoveSite>) -> Result<Answer<RemoveSiteReply>, String> {
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        let now = crate::sites::removed(&settings.research_sites, &event.payload.host);
        let result = mozaic_reactor::save_setting(&["research-sites"], &now);
        Ok(Answer::Now(RemoveSiteReply::from(result)))
    }

    fn start_keeping(
        &mut self,
        event: Event<StartKeeping>,
    ) -> Result<Answer<StartKeepingReply>, String> {
        let row = event.payload.row;
        let result = if usage::is_row_id(&row) {
            let noted = KeepingNoted { row: Some(row) };
            mozaic_reactor::emit(STREAM, &noted, Some(&event.id))
        } else {
            Err("That isn't a row Tune-ups knows".to_owned())
        };
        Ok(Answer::Now(StartKeepingReply::from(result)))
    }

    fn cancel_keeping(
        &mut self,
        event: Event<CancelKeeping>,
    ) -> Result<Answer<CancelKeepingReply>, String> {
        let noted = KeepingNoted { row: None };
        let result = mozaic_reactor::emit(STREAM, &noted, Some(&event.id));
        Ok(Answer::Now(CancelKeepingReply::from(result)))
    }

    fn unkeep_usage(
        &mut self,
        event: Event<UnkeepUsage>,
    ) -> Result<Answer<UnkeepUsageReply>, String> {
        let row = event.payload.row;
        let result = if usage::is_row_id(&row) {
            mozaic_reactor::emit(STREAM, &UsageUnkept { row }, Some(&event.id))
        } else {
            Err("That isn't a row Tune-ups knows".to_owned())
        };
        Ok(Answer::Now(UnkeepUsageReply::from(result)))
    }

    fn note_command(
        &mut self,
        event: Event<NoteCommand>,
    ) -> Result<Answer<NoteCommandReply>, String> {
        if enabled() {
            let NoteCommand { pkg, id } = event.payload;
            mozaic_reactor::emit(STREAM, &CommandUsed { pkg, id }, Some(&event.id))?;
        }
        Ok(Answer::Now(NoteCommandReply::Ok { value: () }))
    }

    fn note_setting(
        &mut self,
        event: Event<NoteSetting>,
    ) -> Result<Answer<NoteSettingReply>, String> {
        if enabled() {
            let NoteSetting {
                pkg,
                key,
                value,
                label,
            } = event.payload;
            if !crate::words::secret_key(&key)
                && let Some(value) = crate::words::plain_value(&value)
            {
                let label = crate::words::shown_name(&label);
                let fact = SettingNoted {
                    pkg,
                    key,
                    value,
                    label,
                };
                mozaic_reactor::emit(STREAM, &fact, Some(&event.id))?;
            }
        }
        Ok(Answer::Now(NoteSettingReply::Ok { value: () }))
    }

    fn note_panel_titles(
        &mut self,
        event: Event<NotePanelTitles>,
    ) -> Result<Answer<NotePanelTitlesReply>, String> {
        if enabled() {
            let titles = crate::words::kept_titles(event.payload.titles);
            mozaic_reactor::emit(STREAM, &PanelTitlesNoted { titles }, Some(&event.id))?;
        }
        Ok(Answer::Now(NotePanelTitlesReply::Ok { value: () }))
    }

    fn note_available(
        &mut self,
        event: Event<NoteAvailable>,
    ) -> Result<Answer<NoteAvailableReply>, String> {
        if enabled() {
            let NoteAvailable { commands, panels } = event.payload;
            let commands = usage::offered_commands(commands);
            let panels = usage::offered_panels(panels);
            announce(&mut self.announced, UsageKind::Command, commands, &event.id)?;
            announce(&mut self.announced, UsageKind::Panel, panels, &event.id)?;
        }
        Ok(Answer::Now(NoteAvailableReply::Ok { value: () }))
    }

    fn undo(&mut self, event: Event<Undo>) -> Result<Answer<UndoReply>, String> {
        mozaic_reactor::spawn(undone(event.id, event.payload.id, event.ts));
        Ok(Answer::Later(WITHIN))
    }
}

impl Tuner {
    fn name_workspace(
        &mut self,
        workspace: String,
        name: String,
        cause: &str,
    ) -> Result<(), String> {
        let name = crate::words::shown_name(&name);
        if !enabled() || name.is_empty() || self.workspace_names.get(&workspace) == Some(&name) {
            return Ok(());
        }
        if self.workspace_names.len() >= MOST_WORKSPACES {
            self.workspace_names.clear();
        }
        self.workspace_names.insert(workspace.clone(), name.clone());
        mozaic_reactor::emit(STREAM, &WorkspaceNamed { workspace, name }, Some(cause))
    }

    fn know_workspaces(&mut self, workspace: &str, cause: &str) -> Result<(), String> {
        if self.workspace_names.contains_key(workspace) {
            return Ok(());
        }
        let listed =
            mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {}).unwrap_or_default();
        for each in listed.into_iter().take(MOST_WORKSPACES) {
            self.name_workspace(each.workspace, each.name, cause)?;
        }
        Ok(())
    }

    fn read_claude_run(&mut self, call: &str, input: Option<&mozaic_common::ContentRef>, ts: u64) {
        let Some(content) = input else {
            self.typing.await_run(call);
            return;
        };
        if content.bytes.0 > AGENT_INPUT_LIMIT {
            return;
        }
        let command = mozaic_reactor::content::read(content)
            .ok()
            .and_then(|json| crate::habits::claude_command(&json));
        if let Some(command) = command {
            self.typing.claude_ran(call, ts, command);
        }
    }

    fn read_agent_call(
        &mut self,
        terminal: &str,
        id: &str,
        input: Option<&mozaic_common::ContentRef>,
    ) {
        let Some(content) = input else {
            return;
        };
        if !self.noticer.awaits_agent_input(terminal, id) {
            return;
        }
        if let Some(read) = read_agent_input(content) {
            self.noticer.agent_input(terminal, id, read);
        }
    }
}

fn open_held(id: &str) -> Result<Held, String> {
    let found = held(id)?;
    match found.state {
        TuneUpState::Open => Ok(found),
        _ => Err("That tune-up was already decided".to_owned()),
    }
}

async fn denied(request: String, id: String, reason: String) {
    let reason = Some(reason.trim().to_owned()).filter(|reason| !reason.is_empty());
    let result = open_held(&id).and_then(|found| {
        mozaic_reactor::emit(
            STREAM,
            &TuneUpDenied {
                id: id.clone(),
                reason,
            },
            Some(&request),
        )?;
        Ok(found)
    });
    if let Ok(found) = &result {
        settle(&found.proposal).await;
    }
    reply_later::<Deny, ()>(&request, result.map(|_| ()));
}

async fn watched(request: String, id: String) {
    let result = open_held(&id).and_then(|found| {
        mozaic_reactor::emit(STREAM, &TuneUpWatched { id: id.clone() }, Some(&request))?;
        Ok(found)
    });
    if let Ok(found) = &result {
        settle(&found.proposal).await;
    }
    reply_later::<NotYet, ()>(&request, result.map(|_| ()));
}

async fn changes_requested(request: String, id: String, comment: String) {
    let result = request_changes_run(&request, &id, &comment).await;
    reply_later::<RequestChanges, _>(&request, result);
}

async fn request_changes_run(request: &str, id: &str, comment: &str) -> Result<String, String> {
    let held = open_held(id)?;
    let (revised, said) = revise(&held.proposal, comment).await?;
    let revision = TuneUpRevised {
        id: id.to_owned(),
        comment: redact(comment, COMMENT_LIMIT),
        proposal: revised,
        said: said.clone(),
    };
    mozaic_reactor::emit(STREAM, &revision, Some(request))?;
    Ok(if said.is_empty() {
        "Revised. The card shows the new change.".to_owned()
    } else {
        format!("Revised: {said}")
    })
}

fn review_key(review: u32) -> String {
    format!("review-{review}")
}

fn review_signal(review: u32, found: usize) -> Raise {
    let title = match found {
        1 => "1 tune-up from today's review".to_owned(),
        found => format!("{found} tune-ups from today's review"),
    };
    Raise {
        key: review_key(review),
        severity: Severity::Info,
        title,
        detail: None,
        panel: None,
        workspace: None,
        actions: vec![Action {
            label: "Open".to_owned(),
            strm: WINDOW.to_owned(),
            request: SHOW_APP.to_owned(),
            payload: serde_json::json!({ "app": TUNE_UPS }).to_string(),
            emphasis: None,
        }],
    }
}

async fn raise_for(review: u32, found: usize) {
    let raise = review_signal(review, found);
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &raise).await {
        eprintln!("couldn't raise the review's Inbox line: {reason}");
    }
}

async fn settle(decided: &Proposal) {
    let Ok(reading) = mozaic_reactor::query(STREAM, &Digest {}) else {
        return;
    };
    let prefix = format!("r{}-", decided.review);
    let waiting = reading.known.iter().any(|known| {
        known.id != decided.id
            && known.id.starts_with(&prefix)
            && matches!(known.state, TuneUpState::Open)
    });
    if !waiting {
        let clear = Clear {
            key: review_key(decided.review),
        };
        drop(mozaic_reactor::request(ATTENTION, &clear).await);
    }
}

fn held(id: &str) -> Result<Held, String> {
    mozaic_reactor::query(STREAM, &TuneUp { id: id.to_owned() })?
        .ok_or_else(|| format!("There's no tune-up {id}"))
}

async fn cli_output(args: &[&str]) -> Result<Output, String> {
    let command = cli::command(args)?;
    Ok(Process::run(&command).await)
}

async fn setting_value(extension: &str, key: &[String]) -> Result<String, String> {
    let key = key.join(".");
    let output = cli_output(&["setting", extension, &key]).await?;
    if output.succeeded() {
        Ok(output.text().trim().to_owned())
    } else {
        Err(format!(
            "couldn't read {extension} {key}: {}",
            output.tail(1)
        ))
    }
}

async fn all_settings() -> Vec<Leaf> {
    match cli_output(&["setting"]).await {
        Ok(output) if output.succeeded() => cli::leaves(&output.text()),
        _ => Vec::new(),
    }
}

async fn reviewed(id: String, reviewing: Rc<Cell<bool>>) {
    let result = review_run(false).await;
    reviewing.set(false);
    reply_later::<ReviewNow, _>(&id, result);
}

fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

async fn material(reading: &crate::mozaic_tune::Reading, home: &Path) -> Material {
    let mut folders: Vec<String> = Vec::new();
    for kept in reading.moments.iter().rev() {
        if let Some(folder) = &kept.moment.folder
            && !folders.contains(folder)
            && folders.len() < REMEMBERED_FOLDERS
        {
            folders.push(folder.clone());
        }
    }
    Material {
        rules: read_text(&checks::rules_path(home)),
        memories: folders
            .into_iter()
            .map(|folder| {
                let index = read_text(&checks::memory_dir(home, &folder).join("MEMORY.md"));
                (folder, index)
            })
            .collect(),
        settings: all_settings().await,
    }
}

async fn run_claude(command: &Command, timeout_ms: u32) -> Result<Output, String> {
    let process = Process::start(command);
    let finished = Box::pin(async move {
        let lines: Vec<String> = process.lines().collect().await;
        let code = process.exited().await;
        Output { code, lines }
    });
    match select(finished, Box::pin(mozaic_reactor::sleep(timeout_ms))).await {
        Either::Left((output, _)) => Ok(output),
        Either::Right(_) => {
            process.kill();
            Err(format!(
                "Claude took more than {} minutes",
                timeout_ms / 60_000
            ))
        }
    }
}

async fn review_run(daily: bool) -> Result<String, String> {
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    if !settings.enabled {
        return Err("Tune-ups is switched off in Settings".to_owned());
    }
    let reading = mozaic_reactor::query(STREAM, &Digest {})?;
    if !reading.moments.iter().any(|kept| yours(kept.moment.kind)) {
        return Err("Nothing noted yet: work with Claude for a while, then review".to_owned());
    }
    let review = reading.next_review;
    let started = ReviewStarted {
        review,
        model: settings.model.clone(),
        read: reading.moments.len() as u32,
        kind: None,
    };
    mozaic_reactor::emit(STREAM, &started, None)?;
    mozaic_reactor::emit(
        STREAM,
        &inventory::review_seen(&settings.model, &settings.effort),
        None,
    )?;
    match run_review(&reading, &settings).await {
        Ok(finished) => {
            let found = finished.proposals.len();
            let said = finished.note.clone();
            mozaic_reactor::emit(STREAM, &finished, None)?;
            if daily && found > 0 {
                raise_for(review, found).await;
            }
            Ok(match found {
                0 => format!("Nothing to change. {said}").trim().to_owned(),
                1 => "Found 1 tune-up".to_owned(),
                found => format!("Found {found} tune-ups"),
            })
        }
        Err(reason) => {
            mozaic_reactor::emit(
                STREAM,
                &ReviewFailed {
                    review,
                    reason: reason.clone(),
                    kind: None,
                },
                None,
            )?;
            Err(reason)
        }
    }
}

fn research_folder() -> Result<PathBuf, String> {
    let folder = data_folder()?.join("research");
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("couldn't make {}: {error}", folder.display()))?;
    Ok(folder)
}

struct Reader<'a> {
    folder: &'a Path,
    settings: &'a Settings,
}

impl research::Asker for Reader<'_> {
    async fn ask(&self, prompt: &str) -> Result<String, String> {
        let settings = Settings {
            model: self.settings.research_model.clone(),
            effort: research::EFFORT.to_owned(),
            ..self.settings.clone()
        };
        let arguments = |file: &str, model: &str, _effort: &str| research::arguments(file, model);
        let output = confined(
            self.folder,
            "pages.txt",
            prompt,
            &arguments,
            &settings,
            research::TIMEOUT_MS,
        )
        .await?;
        if !output.succeeded() {
            return Err(format!(
                "Claude didn't finish reading (exit {}): {}",
                output
                    .code
                    .map_or("none".to_owned(), |code| code.to_string()),
                output.tail(2)
            ));
        }
        Ok(output.text())
    }
}

async fn research_run(settings: &Settings, checked: Option<u64>) -> Result<(), String> {
    let folder = research_folder()?;
    let getter = fetch::Curl { folder: &folder };
    let reader = Reader {
        folder: &folder,
        settings,
    };
    let run = research::Run {
        on: settings.research,
        sites: &settings.research_sites,
        folder: &folder,
        now: daily::now(),
        checked,
    };
    match research::weekly(&getter, &reader, &run).await {
        research::Outcome::Skipped => Ok(()),
        research::Outcome::Failed(reason) => {
            mozaic_reactor::emit(
                STREAM,
                &ResearchFailed {
                    reason: reason.clone(),
                },
                None,
            )?;
            Err(reason)
        }
        research::Outcome::Done(done) => {
            let finished = ResearchFinished {
                read: done.read,
                findings: done.findings,
                dropped: done.dropped,
                prompt: mozaic_reactor::content::put(PROMPT_KIND, done.prompt.as_bytes())?,
                answer: mozaic_reactor::content::put(ANSWER_KIND, done.answer.as_bytes())?,
            };
            mozaic_reactor::emit(
                STREAM,
                &inventory::research_seen(&settings.research_model),
                None,
            )?;
            mozaic_reactor::emit(STREAM, &finished, None)
        }
    }
}

fn review_folder() -> Result<PathBuf, String> {
    let folder = data_folder()?.join("review");
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("couldn't make {}: {error}", folder.display()))?;
    Ok(folder)
}

type Arguments<'a> = &'a dyn Fn(&str, &str, &str) -> Vec<String>;

async fn confined(
    folder: &Path,
    file: &str,
    prompt: &str,
    arguments: Arguments<'_>,
    settings: &Settings,
    timeout_ms: u32,
) -> Result<Output, String> {
    let prompt_file = folder.join(file);
    std::fs::write(&prompt_file, prompt)
        .map_err(|error| format!("couldn't write the prompt: {error}"))?;
    let arguments = arguments(
        &prompt_file.display().to_string(),
        &settings.model,
        &settings.effort,
    );
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let command = Command::new("/bin/sh", &arguments, &folder.display().to_string());
    run_claude(&command, timeout_ms).await
}

fn note_memory_notes(reading: &crate::mozaic_tune::Reading, home: &Path) {
    let mut listed: Vec<Available> = Vec::new();
    let mut folders: Vec<&String> = Vec::new();
    for kept in reading.moments.iter().rev() {
        if let Some(folder) = &kept.moment.folder
            && !folders.contains(&folder)
            && folders.len() < REMEMBERED_FOLDERS
        {
            folders.push(folder);
            listed.extend(usagecheck::memory_listing(&checks::memory_dir(
                home, folder,
            )));
        }
    }
    listed.sort_by(|a, b| a.name.cmp(&b.name));
    listed.dedup_by(|a, b| a.name == b.name);
    if listed.is_empty() {
        return;
    }
    let noted = AvailabilityNoted {
        kind: UsageKind::Memory,
        names: listed,
    };
    if let Err(reason) = mozaic_reactor::emit(STREAM, &noted, None) {
        eprintln!("couldn't note the memory notes: {reason}");
    }
}

async fn run_review(
    reading: &crate::mozaic_tune::Reading,
    settings: &Settings,
) -> Result<ReviewFinished, String> {
    let home = home()?;
    let folder = review_folder()?;
    let material = material(reading, &home).await;
    let checking = settings.model_check
        && !reading.models.is_empty()
        && modelcheck::due(daily::now(), reading.models_checked.map(|at| at.0));
    let found = checking.then(|| inventory::read(&home));
    let section = found
        .as_ref()
        .map(|found| modelcheck::section(reading, found));
    let now = daily::now();
    let counting = settings.usage_check
        && !usagecheck::candidates(reading).is_empty()
        && usagecheck::due(now, reading.usage_checked.map(|at| at.0));
    let usage_section = counting.then(|| usagecheck::section(reading, now));
    if counting {
        note_memory_notes(reading, &home);
    }
    let findings: Vec<Finding> = if settings.research {
        reading.findings.clone()
    } else {
        Vec::new()
    };
    let research_section = review::research_section(&findings);
    let rules_text = material.rules.clone().unwrap_or_default();
    let month = tidy::due_month(now, reading.tidied.as_deref()).filter(|_| {
        tidy::covered(
            reading.tracking_since.map(|at| at.0),
            reading.tracking_last.map(|at| at.0),
            now,
        )
    });
    let uncited = month
        .as_ref()
        .map(|_| tidy::uncited(&rules_text, &reading.rule_lines, now))
        .unwrap_or_default();
    let tidy_section = month
        .as_ref()
        .and_then(|month| tidy::section(&uncited, month, now));
    let outcomes_section = outcomes::section(&reading.judging);
    let more: Vec<String> = outcomes_section
        .iter()
        .chain(tidy_section.iter())
        .cloned()
        .collect();
    let prompt = review::prompt_with(
        reading,
        &material,
        section.as_deref(),
        usage_section.as_deref(),
        research_section.as_deref(),
        &more,
    );
    let checks = review::Checks {
        models: checking,
        usage: counting,
        research: research_section.is_some(),
        outcomes: outcomes_section.is_some(),
        citing: !tidy::rules_of(&rules_text).is_empty(),
        tidy: tidy_section.is_some(),
    };
    let arguments = |file: &str, model: &str, effort: &str| {
        review::checking_arguments(checks, file, model, effort)
    };
    let output = confined(
        &folder,
        "prompt.txt",
        &prompt,
        &arguments,
        settings,
        REVIEW_TIMEOUT_MS,
    )
    .await?;
    let text = output.text();
    let answer_ref = mozaic_reactor::content::put(ANSWER_KIND, text.as_bytes())?;
    if !output.succeeded() {
        return Err(format!(
            "Claude didn't finish the review (exit {}): {}",
            output
                .code
                .map_or("none".to_owned(), |code| code.to_string()),
            output.tail(2)
        ));
    }
    let answer = review::parse(&text)?;
    let prompt_ref = mozaic_reactor::content::put(PROMPT_KIND, prompt.as_bytes())?;
    let review = reading.next_review;
    let context = checks::Context {
        home: &home,
        moments: &reading.moments,
        known: &reading.known,
        settings: &material.settings,
        counters: &reading.counters,
        observations: &reading.observations,
        findings: &findings,
        judging: &reading.judging,
    };
    let (mut proposals, mut dropped) = checks::checked(&answer, review, &context);
    let latest = reading
        .moments
        .iter()
        .map(|kept| kept.moment.at.0)
        .max()
        .unwrap_or_default();
    let (observations, unseen) =
        ledger::observed(&answer.observations, review, latest, &reading.moments);
    dropped.extend(unseen);
    let model_verdicts = found.as_ref().map(|found| {
        let (verdicts, unchecked) = modelcheck::checked(&answer.model_verdicts, reading, found);
        dropped.extend(unchecked);
        let (suggested, unsuggested) =
            modelcheck::suggestions(&verdicts, reading, review, &context);
        proposals.extend(suggested);
        dropped.extend(unsuggested);
        verdicts
    });
    let usage_verdicts = counting.then(|| {
        let (verdicts, unchecked) = usagecheck::checked(&answer.usage_verdicts, reading, now);
        dropped.extend(unchecked);
        proposals.extend(usagecheck::suggestions(
            &verdicts,
            reading,
            review,
            &reading.known,
            now,
        ));
        verdicts
    });
    proposals.extend(scriptfix::suggestions(
        &reading.troubles,
        review,
        &reading.known,
    ));
    let judged = (!reading.judging.is_empty()).then(|| {
        let (made, unjudged) = outcomes::checked(
            &answer.outcomes,
            &reading.judging,
            &reading.moments,
            review,
            now,
        );
        dropped.extend(unjudged);
        made
    });
    let (cited, uncounted) = tidy::cited(&answer.citations, &rules_text, &reading.moments);
    dropped.extend(uncounted);
    if tidy_section.is_some()
        && let Some(month) = &month
    {
        let planning = tidy::Planning {
            home: &home,
            text: &rules_text,
            uncited: &uncited,
            month,
            review,
            first_index: proposals.len(),
        };
        let (items, unplanned) = tidy::items(&answer.tidy, &planning);
        proposals.extend(items);
        dropped.extend(unplanned);
    }
    Ok(ReviewFinished {
        review,
        read: reading.moments.len() as u32,
        proposals,
        note: answer.note,
        dropped,
        prompt: prompt_ref,
        answer: answer_ref,
        observations: Some(observations),
        model_verdicts,
        usage_verdicts,
        kind: None,
        outcomes: judged,
        rules: Some(tidy::read_of(&rules_text, cited, month)),
    })
}

async fn run_ideas(
    reading: &crate::mozaic_tune::Reading,
    settings: &Settings,
) -> Result<ReviewFinished, String> {
    let home = home()?;
    let folder = review_folder()?;
    let leaves = all_settings().await;
    let made = ideascheck::sections(reading, &leaves, daily::now());
    let prompt = ideascheck::prompt(&made);
    let output = confined(
        &folder,
        "ideas.txt",
        &prompt,
        &ideascheck::arguments,
        settings,
        REVIEW_TIMEOUT_MS,
    )
    .await?;
    let text = output.text();
    let answer_ref = mozaic_reactor::content::put(ANSWER_KIND, text.as_bytes())?;
    if !output.succeeded() {
        return Err(format!(
            "Claude didn't finish the ideas check (exit {}): {}",
            output
                .code
                .map_or("none".to_owned(), |code| code.to_string()),
            output.tail(2)
        ));
    }
    let answer = ideascheck::parse(&text)?;
    let prompt_ref = mozaic_reactor::content::put(PROMPT_KIND, prompt.as_bytes())?;
    let listed: Vec<Leaf> = ideascheck::offered_settings(&leaves)
        .into_iter()
        .cloned()
        .collect();
    let review = reading.next_review;
    let context = checks::Context {
        home: &home,
        moments: &[],
        known: &reading.known,
        settings: &listed,
        counters: &[],
        observations: &[],
        findings: &[],
        judging: &[],
    };
    let (proposals, dropped) = ideascheck::checked(&answer, &made, review, &context);
    let note = match (proposals.is_empty(), answer.note.trim()) {
        (true, "") => "No ideas this week.".to_owned(),
        (_, said) => said.to_owned(),
    };
    Ok(ReviewFinished {
        review,
        read: 0,
        proposals,
        note,
        dropped,
        prompt: prompt_ref,
        answer: answer_ref,
        observations: None,
        model_verdicts: None,
        usage_verdicts: None,
        kind: Some(crate::ideas::KIND.to_owned()),
        outcomes: None,
        rules: None,
    })
}

async fn ideas_run() -> Result<usize, String> {
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    let reading = mozaic_reactor::query(STREAM, &Digest {})?;
    let review = reading.next_review;
    let kind = Some(crate::ideas::KIND.to_owned());
    let started = ReviewStarted {
        review,
        model: settings.model.clone(),
        read: 0,
        kind: kind.clone(),
    };
    mozaic_reactor::emit(STREAM, &started, None)?;
    mozaic_reactor::emit(
        STREAM,
        &inventory::review_seen(&settings.model, &settings.effort),
        None,
    )?;
    match run_ideas(&reading, &settings).await {
        Ok(finished) => {
            let found = finished.proposals.len();
            mozaic_reactor::emit(STREAM, &finished, None)?;
            Ok(found)
        }
        Err(reason) => {
            let failed = ReviewFailed {
                review,
                reason: reason.clone(),
                kind,
            };
            mozaic_reactor::emit(STREAM, &failed, None)?;
            Err(reason)
        }
    }
}

fn kept(written: &Written) -> Result<FileWritten, String> {
    let before = written
        .before
        .as_ref()
        .map(|text| mozaic_reactor::content::put(FILE_KIND, text.as_bytes()))
        .transpose()?;
    Ok(FileWritten {
        path: written.path.display().to_string(),
        before,
        after: mozaic_reactor::content::put(FILE_KIND, written.after.as_bytes())?,
        after_hash: fingerprint(&written.after),
    })
}

const ALREADY_IN_PLACE: &str = "Already in place";
const NOWHERE_TO_START: &str = "No Claude is open. Open a panel in this workspace and Accept again, so one can start beside it";

struct Sending {
    from: String,
    terminal: Option<String>,
}

async fn accepted(request: String, id: String, sending: Sending, ts: u64) {
    reply_later::<Accept, _>(&request, accept_run(&request, &id, sending, ts).await);
}

async fn accepted_in(request: String, id: String, sending: Sending, ts: u64) {
    reply_later::<AcceptIn, _>(&request, accept_run(&request, &id, sending, ts).await);
}

async fn accept_run(request: &str, id: &str, sending: Sending, ts: u64) -> Result<String, String> {
    let held = held(id)?;
    if !matches!(held.state, TuneUpState::Open) {
        return Err("That tune-up was already decided".to_owned());
    }
    let proposal = &held.proposal;
    if files::already_in_place(&home()?, proposal)? {
        let cleared = TuneUpDenied {
            id: id.to_owned(),
            reason: Some(ALREADY_IN_PLACE.to_owned()),
        };
        mozaic_reactor::emit(STREAM, &cleared, Some(request))?;
        return Ok("That's already in place, so this card is cleared.".to_owned());
    }
    let applied = write_change(proposal, ts, sending).await?;
    let said = record_applied(request, proposal, applied)?;
    settle(proposal).await;
    Ok(said)
}

fn open_claude<'a>(
    moments: &'a [Kept],
    closed: &[String],
    wanted: Option<&str>,
) -> Option<&'a Moment> {
    moments
        .iter()
        .rev()
        .map(|kept| &kept.moment)
        .find(|moment| {
            yours(moment.kind)
                && moment.folder.is_some()
                && !closed.contains(&moment.terminal)
                && wanted.is_none_or(|wanted| wanted == moment.terminal)
        })
}

fn last_folder(moments: &[Kept], wanted: Option<&str>) -> Option<String> {
    let folders = || {
        moments
            .iter()
            .rev()
            .map(|kept| &kept.moment)
            .filter(|moment| yours(moment.kind) && moment.folder.is_some())
    };
    folders()
        .find(|moment| wanted == Some(moment.terminal.as_str()))
        .or_else(|| folders().next())
        .and_then(|moment| moment.folder.clone())
}

fn panel_beside(from: &str) -> Result<String, String> {
    let workspaces = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {})?;
    let held = |panel: &str| {
        workspaces
            .iter()
            .any(|workspace| workspace.panels.iter().any(|each| each.panel == panel))
    };
    if held(from) {
        return Ok(from.to_owned());
    }
    let front = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Opened {})?;
    workspaces
        .iter()
        .find(|workspace| Some(&workspace.workspace) == front.as_ref())
        .and_then(|workspace| workspace.panels.first())
        .map(|panel| panel.panel.clone())
        .ok_or_else(|| NOWHERE_TO_START.to_owned())
}

async fn started_new(from: &str, text: String, cwd: String) -> Result<(), String> {
    let prompt = PromptInNewClaude {
        text,
        cwd,
        attachment: None,
        excerpts: Vec::new(),
    };
    match mozaic_reactor::request(&panel_beside(from)?, &prompt).await? {
        PromptInNewClaudeReply::Ok { .. } => Ok(()),
        PromptInNewClaudeReply::Err { value } => Err(value),
    }
}

async fn prompted(terminal: &str, text: String, cwd: String) -> Result<(), String> {
    let prompt = Prompt {
        text,
        cwd,
        attachment: None,
        excerpts: Vec::new(),
    };
    match mozaic_reactor::request(terminal, &prompt).await? {
        PromptReply::Ok { .. } => Ok(()),
        PromptReply::Err { value } => Err(value),
    }
}

async fn send_task(
    task: &crate::mozaic_tune::Task,
    ts: u64,
    sending: Sending,
) -> Result<Applied, String> {
    let reading = mozaic_reactor::query(STREAM, &Digest {})?;
    let closed = mozaic_reactor::query(STREAM, &ClosedTerminals {})?;
    let wanted = sending.terminal.as_deref();
    let text = checks::sent(task);
    match open_claude(&reading.moments, &closed, wanted) {
        Some(moment) => {
            let cwd = moment.folder.clone().unwrap_or_default();
            prompted(&moment.terminal, text, cwd).await?;
        }
        None => {
            let cwd = last_folder(&reading.moments, wanted)
                .or_else(|| std::env::var("HOME").ok())
                .unwrap_or_default();
            started_new(&sending.from, text, cwd).await?;
        }
    }
    Ok(Applied {
        at: now(ts),
        files: Vec::new(),
        setting: None,
        archive: None,
    })
}

fn template_path(file: &str) -> Result<PathBuf, String> {
    std::env::var_os("MOZAIC_CONFIG_DIR")
        .map(|config| {
            PathBuf::from(config)
                .join("workspaces")
                .join(format!("{file}.toml"))
        })
        .ok_or_else(|| "Mozaic didn't say where your settings are (MOZAIC_CONFIG_DIR)".to_owned())
}

async fn save_template(
    note: &crate::mozaic_tune::TemplateNote,
    ts: u64,
) -> Result<Applied, String> {
    let file = checks::unique_file(&note.file, |each| {
        template_path(each).is_ok_and(|path| path.exists())
    });
    let path = template_path(&file)?;
    let saving = SaveWorkspaceTemplate {
        workspace: note.workspace.clone(),
        file,
    };
    match mozaic_reactor::request(mozaic_workspace::PACKAGE, &saving).await? {
        SaveWorkspaceTemplateReply::Ok { .. } => {}
        SaveWorkspaceTemplateReply::Err { value } => return Err(value),
    }
    let after = read_text(&path).ok_or_else(|| {
        format!(
            "saved it, but couldn't read {} to keep for Undo",
            path.display()
        )
    })?;
    let written = Written {
        path,
        before: None,
        after,
    };
    Ok(Applied {
        at: now(ts),
        files: vec![kept(&written)?],
        setting: None,
        archive: None,
    })
}

async fn write_change(proposal: &Proposal, ts: u64, sending: Sending) -> Result<Applied, String> {
    match &proposal.change {
        Change::Setting(setting) => apply_setting(setting, ts).await,
        Change::Task(task) => send_task(task, ts, sending).await,
        Change::Template(note) => save_template(note, ts).await,
        _ => {
            let written = files::plan(&home()?, proposal)?;
            let archive = archive_tidy(proposal, &written, ts)?;
            files::write_all(&written)?;
            let files = written.iter().map(kept).collect::<Result<Vec<_>, _>>()?;
            Ok(Applied {
                at: now(ts),
                files,
                setting: None,
                archive,
            })
        }
    }
}

fn archive_folder() -> Result<PathBuf, String> {
    let folder = data_folder()?.join("tidy-ups");
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("couldn't make {}: {error}", folder.display()))?;
    Ok(folder)
}

fn read_archive(path: &Path) -> tidy::Archive {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn archive_tidy(
    proposal: &Proposal,
    written: &[Written],
    ts: u64,
) -> Result<Option<String>, String> {
    let (Some(note), Change::Edit(edit), Some(first)) =
        (&proposal.tidy, &proposal.change, written.first())
    else {
        return Ok(None);
    };
    let before = first.before.clone().unwrap_or_default();
    let item = tidy::archive_item(&before, edit, &proposal.id, ts)
        .ok_or("the lines to retire aren't in your rules any more")?;
    let path = archive_folder()?.join(format!("{}.json", note.month));
    let mut archive = read_archive(&path);
    archive.month.clone_from(&note.month);
    archive.items.retain(|each| each.id != item.id);
    archive.items.push(item);
    let text = serde_json::to_string_pretty(&archive).map_err(|error| error.to_string())?;
    std::fs::write(&path, text)
        .map_err(|error| format!("couldn't write {}: {error}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

fn record_applied(request: &str, proposal: &Proposal, applied: Applied) -> Result<String, String> {
    let said = match &proposal.change {
        Change::Setting(_) => format!("Changed {}", proposal.scope),
        Change::Task(_) => "Asked your agent to make it".to_owned(),
        Change::Template(note) => {
            let saved = applied
                .files
                .first()
                .and_then(|file| Path::new(&file.path).file_stem())
                .map_or_else(
                    || note.file.clone(),
                    |stem| stem.to_string_lossy().into_owned(),
                );
            format!("Saved the template {saved}")
        }
        _ => format!("Wrote {}", proposal.scope),
    };
    mozaic_reactor::emit(
        STREAM,
        &TuneUpApplied {
            id: proposal.id.clone(),
            applied,
        },
        Some(request),
    )?;
    Ok(match &proposal.change {
        Change::Task(_) => said,
        _ => format!("{said}. Undo is on the card for 30 days."),
    })
}

async fn accepted_with_comments(
    request: String,
    id: String,
    comment: String,
    sending: Sending,
    ts: u64,
) {
    reply_later::<AcceptWithComments, _>(
        &request,
        accept_with_comments_run(&request, &id, &comment, sending, ts).await,
    );
}

async fn accept_with_comments_run(
    request: &str,
    id: &str,
    comment: &str,
    sending: Sending,
    ts: u64,
) -> Result<String, String> {
    let held = held(id)?;
    if !matches!(held.state, TuneUpState::Open) {
        return Err("That tune-up was already decided".to_owned());
    }
    let (revised, said) = revise(&held.proposal, comment).await?;
    let applied = write_change(&revised, ts, sending).await?;
    let revision = TuneUpRevised {
        id: id.to_owned(),
        comment: redact(comment, COMMENT_LIMIT),
        proposal: revised.clone(),
        said,
    };
    mozaic_reactor::emit(STREAM, &revision, Some(request))?;
    let said = record_applied(request, &revised, applied)?;
    settle(&revised).await;
    Ok(said)
}

async fn revise(proposal: &Proposal, comment: &str) -> Result<(Proposal, String), String> {
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    if !settings.enabled {
        return Err("Tune-ups is switched off in Settings".to_owned());
    }
    let comment = redact(comment, COMMENT_LIMIT);
    if comment.trim().is_empty() {
        return Err("Write what should change, or press Accept".to_owned());
    }
    let reading = mozaic_reactor::query(STREAM, &Digest {})?;
    let home = home()?;
    let material = material(&reading, &home).await;
    let prompt = review::revision_prompt(proposal, &comment, &reading, &material);
    let output = confined(
        &review_folder()?,
        "revision.txt",
        &prompt,
        &review::revision_arguments,
        &settings,
        REVISION_TIMEOUT_MS,
    )
    .await?;
    if !output.succeeded() {
        return Err(format!(
            "Claude didn't finish the revision (exit {}): {}",
            output
                .code
                .map_or("none".to_owned(), |code| code.to_string()),
            output.tail(2)
        ));
    }
    let answer = review::parse(&output.text())?;
    let context = checks::Context {
        home: &home,
        moments: &reading.moments,
        known: &reading.known,
        settings: &material.settings,
        counters: &reading.counters,
        observations: &reading.observations,
        findings: &reading.findings,
        judging: &[],
    };
    checks::revised(&answer, proposal, &context)
}

async fn apply_setting(setting: &SettingEdit, ts: u64) -> Result<Applied, String> {
    let current = setting_value(&setting.extension, &setting.key).await?;
    if json_of(&current) != json_of(&setting.was) {
        return Err(format!(
            "{} is {current} now, not {} as when this was proposed, so it's out of date",
            setting.key.join("."),
            setting.was
        ));
    }
    set_setting(&setting.extension, &setting.key, &setting.becomes).await?;
    Ok(Applied {
        at: now(ts),
        files: Vec::new(),
        setting: Some(setting.clone()),
        archive: None,
    })
}

fn json_of(text: &str) -> Option<serde_json::Value> {
    serde_json::from_str(text.trim()).ok()
}

async fn set_setting(extension: &str, key: &[String], value: &str) -> Result<(), String> {
    let joined = key.join(".");
    let output = cli_output(&["setting", extension, &joined, value]).await?;
    if output.succeeded() {
        Ok(())
    } else {
        Err(format!(
            "couldn't change {extension} {joined}: {}",
            output.tail(1)
        ))
    }
}

async fn undone(request: String, id: String, ts: u64) {
    reply_later::<Undo, _>(&request, undo_run(&request, &id, ts).await);
}

async fn undo_run(request: &str, id: &str, ts: u64) -> Result<String, String> {
    let held = held(id)?;
    let TuneUpState::Applied(applied) = &held.state else {
        return Err("That tune-up isn't applied".to_owned());
    };
    if !can_undo(applied, ts) {
        return Err("Undo lasts 30 days, and they're up".to_owned());
    }
    if applied.files.is_empty() && applied.setting.is_none() {
        return Err("This was sent to your agent, so there's nothing here to undo".to_owned());
    }
    if held.proposal.tidy.is_some() {
        let said = undo_tidy(&held.proposal, applied)?;
        mozaic_reactor::emit(STREAM, &TuneUpUndone { id: id.to_owned() }, Some(request))?;
        return Ok(said);
    }
    if let Some(setting) = &applied.setting {
        let current = setting_value(&setting.extension, &setting.key).await?;
        if json_of(&current) != json_of(&setting.becomes) {
            return Err(format!(
                "{} has changed since, so nothing was undone",
                setting.key.join(".")
            ));
        }
        set_setting(&setting.extension, &setting.key, &setting.was).await?;
    } else {
        let taken = applied
            .files
            .iter()
            .map(|file| {
                let before = file.before.as_ref().map(text_of).transpose()?;
                Ok(Taken {
                    path: PathBuf::from(&file.path),
                    before,
                    after_hash: file.after_hash.clone(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        files::undo_all(&taken)?;
    }
    mozaic_reactor::emit(STREAM, &TuneUpUndone { id: id.to_owned() }, Some(request))?;
    Ok(format!("Put {} back", held.proposal.scope))
}

fn undo_tidy(proposal: &Proposal, applied: &Applied) -> Result<String, String> {
    let path = applied
        .archive
        .as_deref()
        .ok_or("this tidy-up kept no archive, so take the rule back by hand")?;
    let archive = read_archive(Path::new(path));
    let item = archive
        .items
        .iter()
        .find(|each| each.id == proposal.id)
        .ok_or("the archive no longer holds this item, so nothing was put back")?;
    let home = home()?;
    let rules = checks::rules_path(&home);
    if Path::new(&item.path) != rules {
        return Err("this item isn't from your rules".to_owned());
    }
    let text = read_text(&rules).unwrap_or_default();
    let (restored, count) = tidy::put_back(&text, item);
    let file = rules.file_name().map_or("your rules".to_owned(), |name| {
        name.to_string_lossy().into_owned()
    });
    if count > 0 {
        files::write_all(&[Written {
            path: rules,
            before: Some(text),
            after: restored,
        }])?;
    }
    Ok(tidy::put_back_said(item.removed.len(), &file))
}

fn text_of(content: &mozaic_common::ContentRef) -> Result<String, String> {
    let bytes = mozaic_reactor::content::read(content)?;
    String::from_utf8(bytes).map_err(|_| "a file it kept isn't text".to_owned())
}

fn usage_now() -> Option<u8> {
    mozaic_reactor::query(mozaic_agent::PACKAGE, &UsageLimits {})
        .ok()
        .and_then(|limits| daily::peak_usage(&limits))
}

fn last_success(last_review: Option<u64>) -> Option<u64> {
    match mozaic_reactor::query(STREAM, &LastReview {}) {
        Ok(Some(note)) if note.failed.is_none() => Some(note.at.0),
        _ => last_review,
    }
}

async fn follow_daily(reviewing: Rc<Cell<bool>>, active: Rc<Cell<u64>>) {
    let mut last_review = None;
    let mut last_attempt = None;
    let mut failures = 0;
    let mut ideas_attempt = None;
    let mut ideas_failures = 0;
    let mut research_attempt = None;
    let mut research_failures = 0;
    loop {
        mozaic_reactor::sleep(daily::CHECK_EVERY_MS).await;
        if !enabled() {
            continue;
        }
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        if settings.research
            && let Ok(reading) = mozaic_reactor::query(STREAM, &Digest {})
        {
            let gate = research::Gate {
                on: true,
                now: daily::now(),
                last_active: active.get(),
                usage: usage_now(),
                busy: reviewing.get(),
                last_attempt: research_attempt,
                failures: research_failures,
                checked: reading.research_checked.map(|at| at.0),
            };
            if research::go(&gate) {
                reviewing.set(true);
                research_attempt = Some(gate.now);
                match research_run(&settings, gate.checked).await {
                    Ok(()) => research_failures = 0,
                    Err(reason) => {
                        research_failures += 1;
                        eprintln!("reading the web didn't finish: {reason}");
                    }
                }
                reviewing.set(false);
            }
        }
        if settings.daily_review {
            last_review = last_success(last_review);
            if let Ok(reading) = mozaic_reactor::query(STREAM, &Digest {}) {
                let now = daily::now();
                let conditions = Conditions {
                    now,
                    last_active: active.get(),
                    last_review,
                    last_attempt,
                    failures,
                    new_moments: daily::new_moments(&reading, last_review),
                    usage: usage_now(),
                    busy: reviewing.get(),
                };
                if daily::due(&conditions) {
                    reviewing.set(true);
                    last_attempt = Some(now);
                    match review_run(true).await {
                        Ok(_) => failures = 0,
                        Err(reason) => {
                            failures += 1;
                            eprintln!("the daily review didn't finish: {reason}");
                        }
                    }
                    reviewing.set(false);
                }
            }
        }
        let Ok(reading) = mozaic_reactor::query(STREAM, &Digest {}) else {
            continue;
        };
        let now = daily::now();
        let gate = ideascheck::Gate {
            on: settings.ideas_check,
            now,
            last_active: active.get(),
            usage: usage_now(),
            busy: reviewing.get(),
            last_attempt: ideas_attempt,
            failures: ideas_failures,
        };
        if !ideascheck::go(&gate, &reading) {
            continue;
        }
        reviewing.set(true);
        ideas_attempt = Some(now);
        match ideas_run().await {
            Ok(_) => ideas_failures = 0,
            Err(reason) => {
                ideas_failures += 1;
                eprintln!("the ideas check didn't finish: {reason}");
            }
        }
        reviewing.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reviews_inbox_line_opens_the_tune_ups_page() {
        let signal = review_signal(3, 2);
        assert_eq!(signal.key, "review-3");
        assert_eq!(signal.title, "2 tune-ups from today's review");
        let [open] = signal.actions.as_slice() else {
            panic!("one action opens the page");
        };
        assert_eq!(open.label, "Open");
        assert_eq!(open.request, "mozaic:window/show-app");
        assert_eq!(open.payload, r#"{"app":"mozaic:tune/tune-ups"}"#);
    }
}
