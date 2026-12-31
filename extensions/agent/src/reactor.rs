use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::mozaic_agent::{
    AddToPrompt, AddToPromptReply, AgentListed, AgentWanted, AgentWantedReply, Agents, AgentsReply,
    AnswerAsk, AnswerAskReply, AnswerChanged, AnswerHeard, AnswerMidTurn, AnswerQuestion,
    AnswerQuestionReply, AnswersDue, AskAbout, AskAboutCommand, AskAboutCommandReply,
    AskAboutReply, AskInThread, AskInThreadReply, AskLater, AskLaterAll, AskLaterAllReply,
    AskLaterReply, AskToChange, AskToChangeReply, AskToSave, AskToSaveReply, AskToSend,
    AskToSendReply, AskedQuestion, AsksFirst, AsksFirstReply, Attach, AttachCapture,
    AttachCaptureReply, AttachPicture, AttachPictureReply, AttachReply, AttachedExcerpt,
    AttachedExcerpts, AttachedPicture, AttachedPictures, Attachment, AttachmentsSent, AutoMode,
    Cancel, CancelCarryOn, CancelCarryOnReply, CancelReply, CarryOnCancelled, CarryOnDismissed,
    CarryOnNow, CarryOnNowReply, CarryingOn, ChangeAnswer, ChangeAnswerReply, ChangesRan,
    ClaudeOpened, ClaudeOpenedReply, ClaudeState, ClaudeTarget, ClaudeTargetReply, ClaudeWanted,
    Claudes, ClaudesReply, ClearOpened, ClearOpenedReply, CommandClaimed, CommandFinished,
    CommandMenu, CommandMenuReply, CommandStarted, CommandsRunning, ConfigSet, CopyAsContext,
    CopyAsContextReply, CurrentProvider, CurrentSession, Detach, DetachReply, DropSend,
    DropSendReply, Excerpt, ExcerptAttached, ExcerptDetached, LatestSaid, LinkTerminal,
    LinkTerminalReply, ListedChange, LongSkillAnswers, MessageAnswered, MessageSent, NoteOpened,
    NoteOpenedReply, NoteRan, NoteRanReply, NoteReads, NoteReadsReply, OfferedCommands, OpenSendTo,
    OpenSendToReply, OpenedSeen, OwedAnswer, PACKAGE, PanelOpened, Pause, PauseAll, PauseAllReply,
    PauseReply, PickSendTo, PickSendToReply, Picture, PictureAttached, Prompt, PromptInNewClaude,
    PromptInNewClaudeReply, PromptReply, Prompted, Prompts, Provider, ProviderChanged,
    ProviderChoices, ProviderChoicesReply, ProviderReady, ProviderStatuses, ProviderWanted,
    Providers, Question, QuestionAnswer, QuestionAnswered, Reactor, ReadsNoted, RecentPrompts,
    RecentPromptsReply, RemoveScript, RemoveScriptReply, ResolvePath, ResolvePathReply, Resume,
    ResumeAll, ResumeAllReply, ResumeReply, ResumeWanted, ResumeWantedReply, SaidAt, SaveOffer,
    SavedScripts, ScriptEngine, ScriptRemoved, SendAnswers, SendAnswersReply, SendDone,
    SendFromCard, SendFromCardReply, SendOpened, SendPicked, SendState, SendTo, SendToAbout,
    SendToAboutReply, SendToReply, SendVerdict, SendVerdictReply, SentPart, SessionEnded,
    SessionOptions, SessionOptionsReply, SessionTitle, SetOption, SetOptionReply, Settings,
    SkillMenu, SkillMenuReply, StartFresh, StartFreshReply, StartSendTo, StartSendToReply,
    SubagentPart, SubagentText, SubagentTextReply, TellClaude, TellClaudeReply, TerminalGoes,
    ThreadAgent, ThreadAnswered, ThreadQuestion, ThreadTarget, ThreadTargetReply, ToolLines,
    ToolText, ToolTextReply, TurnFinished, TurnInterrupted, TurnQuestion, Verdict,
    WhenNoClaudeIsOpen, WhenShellMoves, WouldCutOff,
};
use futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures::channel::oneshot;
use mozaic_catalog::About;
use mozaic_language_servers::Diagnostics;
use mozaic_pty::{ContentRef, InputSent, InputWanted, OutputPiped};
use mozaic_reactor::{Restarted, Showing};
use mozaic_terminal::excerpt::{excerpt, page_lines};
use mozaic_terminal::{BlockFinished, BlockStarted, FindBlock, SessionReason};
use mozaic_ui::{Does, Entry, Item, Selection, Sent};
use mozaic_wit_json::{Answer, Event, Request, U64, WitResult};
use mozaic_workspace::{LinkPanel, Links, PanelName, PanelNames, Workspace, Workspaces};
use serde_json::json;

use crate::account::Account;
use crate::agents::{self, Terminal, Titled, given_name, titles};
use crate::attaching;
use crate::auto;
use crate::claudes::{Holding, Standing, printed};
use crate::excerpt::excerpt_label;
use crate::looking;
use crate::names::{CARD_KEY, claude_in, is_thread};
use crate::pause::PAUSED;
use crate::problems::with_problems;
use crate::questions::turn_of;
use crate::restart::STARTED;
use crate::saving;
use crate::session;
use crate::shelf;
use crate::skills::{self, Places};
use crate::starting::{self, Starting, Waiting};
use crate::tools;
use crate::turn::{
    MOST_TOGETHER, Pointed, Run, TERMINAL, again, asked_terminal, attached_key, changed_note,
    chosen, claimed, copied, failed_key, folder_name, holding, looking_at, offered_options,
    parked_note, parked_notes, parked_question, parked_questions, pointed_at, prompted,
    provider_choices, renews, replied, reply_source, reply_text, selected, selected_from,
    signal_key, steerable, subagent_said, thread_went, told, tool_text, typed_key, typed_not_sent,
    unavailable,
};
use mozaic_attention::{Clear, Raise, RaiseAs, SignalCleared};

const ATTENTION: &str = mozaic_attention::PACKAGE;
pub const PROVIDERS: &str = crate::mozaic_agent::PACKAGE;
const CLEARED: &str = "the terminal was cleared";
const WORKSPACES: &str = mozaic_workspace::PACKAGE;
const LANGUAGE_SERVERS: &str = mozaic_language_servers::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;
const EXCERPT: &str = "excerpt";
const CLOSED_TERMINAL: &str = "That terminal isn't open any more";
const NO_TERMINAL: &str = "There's no terminal in this workspace to ask";
const CLOSED: &str = "the terminal closed";
const SET_WITHIN: Duration = Duration::from_secs(10);
const HOLD_WITHIN: Duration = Duration::from_secs(60);
const ENDED: &str = "this terminal's agent session has ended";
const PREFIX: &str = "@";
const UNNAMED: &str = "your agent";
const PIPED: &str = "piped-output";
const ASKED_ABOUT: &str = "command-output";
const GONE: &str = "that command is gone from this terminal";
const NO_REPLY: &str = "that reply is gone from this terminal";
const NOTHING: &str = "There's nothing here to point at";
const TOOL_LINES: u32 = 500;

pub enum Command {
    Prompt {
        request: String,
        text: String,
        cwd: String,
        attachment: Option<Attachment>,
        excerpts: Vec<Excerpt>,
        pictures: Vec<Picture>,
        from_agent: Option<Sender>,
        waits: bool,
        settled: oneshot::Sender<Prompted>,
    },
    Cancel,
    Outbound(String),
    Withdrawn(String),
    Pause,
    Resume,
    CarryOn(u32),
    StopSubagent(String),
    Answer {
        request: String,
        ask: String,
        chosen: Option<String>,
    },
    AnswerQuestion {
        request: String,
        question: String,
        answer: QuestionAnswer,
    },
    SetOption {
        request: String,
        id: String,
        value: ConfigSet,
    },
    Park {
        request: String,
        questions: Vec<Question>,
        together: bool,
        gather: bool,
    },
}

fn settings() -> Settings {
    mozaic_reactor::settings_or(Settings::defaults)
}

pub fn chosen_provider() -> String {
    settings().provider
}

pub fn when_shell_moves() -> WhenShellMoves {
    settings().when_shell_moves
}

pub fn inside_containers() -> bool {
    settings().inside_containers
}

fn check_provider_before_starting() -> bool {
    settings().check_provider_before_starting
}

pub fn auto_mode() -> AutoMode {
    settings().auto_mode
}

pub fn quiet_reads() -> bool {
    settings().quiet_reads
}

pub fn mozaic_tools() -> bool {
    settings().mozaic_tools
}

pub fn name_opened_panels() -> bool {
    settings().name_opened_panels
}

pub fn add_asks_to_queue() -> bool {
    settings().add_asks_to_queue && queue_takes_asks()
}

fn queue_takes_asks() -> bool {
    let about = About {
        name: tools::QUEUE.to_owned(),
    };
    mozaic_reactor::query(CATALOG, &about)
        .ok()
        .flatten()
        .is_some_and(|queue| tools::takes_asks(&queue.tools))
}

pub fn open_excerpts() -> bool {
    settings().open_excerpts
}

pub fn carry_on() -> bool {
    settings().carry_on_a_cut_off_turn
}

pub fn carry_on_after() -> Duration {
    Duration::from_secs(u64::from(settings().carry_on_after))
}

fn tell_when_commands_finish() -> bool {
    settings().tell_when_commands_finish
}

fn starts_claude_when_none() -> bool {
    settings().when_no_claude == WhenNoClaudeIsOpen::StartOne
}

fn new_claude_goes() -> TerminalGoes {
    settings().new_claude_terminal
}

fn terminal_busy(terminal: &str) -> bool {
    mozaic_reactor::query(terminal, &mozaic_terminal::Busy {}).unwrap_or(true)
}

fn gathers_questions() -> bool {
    settings().gather_questions
}

fn skips_on_dismiss() -> bool {
    settings().skip_on_inbox_dismiss
}

fn parked_answers_wait() -> bool {
    settings().answer_mid_turn == AnswerMidTurn::WaitForTheTurn
}

pub fn long_answers_in_panels() -> bool {
    settings().long_skill_answers == LongSkillAnswers::InAPanel
}

pub fn answers_folder(stream: &str, turn: u32) -> Option<std::path::PathBuf> {
    let cache = std::env::var("MOZAIC_EXTENSION_CACHE").ok()?;
    let terminal: String = stream
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Some(
        Path::new(&cache)
            .join("answers")
            .join(format!("{terminal}-{turn}")),
    )
}

pub fn announce_after() -> Duration {
    Duration::from_secs(u64::from(settings().announce_after))
}

#[derive(Default)]
pub enum Phase {
    #[default]
    Starting,
    Ready {
        steering: bool,
    },
    Failed {
        commands: UnboundedReceiver<Command>,
    },
    Ended,
}

struct Handed {
    text: String,
    cwd: String,
    attachment: Option<Attachment>,
    excerpts: Vec<Excerpt>,
    pictures: Vec<Picture>,
    from_agent: Option<Sender>,
    waits: bool,
}

pub struct Sender {
    pub preface: Option<String>,
    pub terminal: String,
    pub name: String,
    pub reply: bool,
    pub may_steer: bool,
}

#[derive(Default)]
pub struct Shared {
    pub cwd: String,
    pub phase: Phase,
    pub running: bool,
    pub asks: HashMap<String, Vec<String>>,
    pub questions: HashMap<String, Question>,
    pub ending: Option<String>,
    pub images: Option<bool>,
    pub gone: Option<oneshot::Sender<()>>,
    pub runs: Vec<Run>,
    pub subagents: HashMap<String, String>,
    pub restart: Option<String>,
    pub sends: HashMap<String, Outbound>,
    pub going: HashMap<String, Running>,
    pub saving: HashMap<String, SaveOffer>,
}

#[derive(Clone)]
pub enum Outbound {
    Unseen {
        call: Option<String>,
        wanted: Wanted,
        looked: u8,
    },
    Asked(String),
    Go,
    Refused(String),
}

#[derive(Clone)]
pub enum Wanted {
    Send {
        says: String,
        parts: Vec<SentPart>,
    },
    Changes {
        changes: Vec<ListedChange>,
        script: String,
        read: Vec<String>,
        engine: Option<ScriptEngine>,
    },
    Save(Box<SaveOffer>),
}

pub struct Running {
    pub asked: bool,
    pub turn: u32,
    pub by: String,
    pub changes: Vec<ListedChange>,
    pub engine: Option<ScriptEngine>,
}

const WHY: usize = 300;

struct Stream {
    commands: UnboundedSender<Command>,
    waiting: Option<UnboundedReceiver<Command>>,
    shared: Rc<RefCell<Shared>>,
}

impl Stream {
    fn alive(&self) -> bool {
        !matches!(self.shared.borrow().phase, Phase::Ended)
    }

    fn send(&self, command: Command) -> Result<(), String> {
        self.commands
            .unbounded_send(command)
            .map_err(|_| ENDED.to_owned())
    }
}

fn held_for(
    entry: &Stream,
    ticket: &str,
    call: Option<String>,
    wanted: Wanted,
) -> Result<(), String> {
    let outbound = Outbound::Unseen {
        call,
        wanted,
        looked: 0,
    };
    entry
        .shared
        .borrow_mut()
        .sends
        .insert(ticket.to_owned(), outbound);
    entry.send(Command::Outbound(ticket.to_owned()))
}

struct Watched {
    claude: String,
    command: String,
    cwd: String,
    block: U64,
    started: Instant,
}

fn ended(watched: &Watched, exit_code: Option<i32>, duration_ms: U64, caused_by: Option<&str>) {
    let finished = CommandFinished {
        block: watched.block,
        exit_code,
        duration_ms,
    };
    if let Err(reason) = mozaic_reactor::emit(&watched.claude, &finished, caused_by) {
        eprintln!("couldn't log a command finishing: {reason}");
    }
}

fn unseen(watched: &Watched, caused_by: &str) {
    let took = u64::try_from(watched.started.elapsed().as_millis()).unwrap_or(u64::MAX);
    ended(watched, None, U64(took), Some(caused_by));
}

struct Held {
    stream: String,
    request: String,
    asked: Prompt,
    since: Instant,
    typed: bool,
}

#[derive(Default)]
pub struct Agent {
    provider: Option<Provider>,
    held: Rc<RefCell<Vec<Held>>>,
    streams: HashMap<String, Stream>,
    retiring: HashMap<String, oneshot::Receiver<()>>,
    last_asked: Option<String>,
    messages: HashMap<String, (u32, u32)>,
    watching: HashMap<String, Watched>,
    account: Option<Account>,
    starting: Starting,
    checks: Vec<oneshot::Sender<Provider>>,
}

pub(crate) fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn terminal_cwd(terminal: &str) -> Option<String> {
    mozaic_reactor::query(terminal, &mozaic_terminal::CurrentSession {})
        .ok()
        .flatten()
        .map(|session| session.cwd)
}

fn shell_running(terminal: &str) -> bool {
    mozaic_reactor::query(terminal, &mozaic_terminal::CurrentSession {})
        .ok()
        .flatten()
        .is_some_and(|session| !session.ended)
}

fn gone_from_the_workspaces(panel: &str) -> bool {
    mozaic_reactor::query(WORKSPACES, &Workspaces {})
        .is_ok_and(|workspaces| !workspaces.is_empty() && holding(workspaces, panel).is_none())
}

fn panel_names() -> Vec<PanelName> {
    mozaic_reactor::query(WORKSPACES, &PanelNames {}).unwrap_or_default()
}

fn terminal_name(terminal: &str) -> String {
    let given = panel_names();
    let workspaces = mozaic_reactor::query(WORKSPACES, &Workspaces {}).unwrap_or_default();
    let folders: Vec<(String, String, Option<String>)> = workspaces
        .iter()
        .flat_map(|workspace| &workspace.panels)
        .filter(|panel| panel.kind == TERMINAL)
        .filter_map(|panel| {
            let cwd = terminal_cwd(&panel.panel)?;
            Some((
                panel.panel.clone(),
                folder_name(&cwd, &home()),
                session_title(&panel.panel),
            ))
        })
        .collect();
    let mut titled = titles(
        &folders
            .iter()
            .map(|(panel, folder, auto)| Titled {
                panel,
                given: given_name(&given, panel),
                auto: auto.as_deref(),
                folder,
            })
            .collect::<Vec<_>>(),
    );
    titled.remove(terminal).unwrap_or_else(|| {
        given_name(&given, terminal).map_or_else(|| "terminal".to_owned(), ToOwned::to_owned)
    })
}

fn session_title(terminal: &str) -> Option<String> {
    mozaic_reactor::query(terminal, &SessionTitle {})
        .ok()
        .flatten()
}

fn agent_details(terminal: &str) -> Option<Terminal> {
    let folder = terminal_cwd(terminal)?;
    let state = mozaic_reactor::query(terminal, &ClaudeState {})
        .ok()
        .flatten()
        .map(|progress| progress.label);
    let title = session_title(terminal);
    Some(Terminal {
        folder,
        state,
        title,
    })
}

fn agents_near(near: Option<&str>) -> Result<Vec<AgentListed>, String> {
    let workspaces = mozaic_reactor::query(WORKSPACES, &Workspaces {})?;
    Ok(agents::listed(
        &workspaces,
        near,
        &home(),
        &panel_names(),
        agent_details,
    ))
}

fn quoted_text(stream: &str, quote: &str) -> Result<Excerpt, String> {
    let name = agents_near(Some(stream))?
        .into_iter()
        .find(|agent| agent.terminal == stream)
        .map_or_else(
            || "another agent".to_owned(),
            |agent| claude_in(&agent.name),
        );
    Ok(Excerpt {
        path: String::new(),
        first_line: None,
        last_line: None,
        text: Some(mozaic_reactor::content::put(EXCERPT, quote.as_bytes())?),
        source: Some(format!("{name}'s quote")),
    })
}

fn workspace_of(panel: &str) -> Result<Workspace, String> {
    holding(mozaic_reactor::query(WORKSPACES, &Workspaces {})?, panel)
        .ok_or_else(|| NO_TERMINAL.to_owned())
}

fn attach_to(stream: &str, excerpt: Excerpt, caused_by: &str) -> Result<(), String> {
    let attached = ExcerptAttached {
        attached: AttachedExcerpt {
            key: attached_key(&excerpt),
            excerpt,
        },
    };
    mozaic_reactor::emit(stream, &attached, Some(caused_by))
}

fn kept_picture(path: &str, name: Option<&str>) -> Result<Picture, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("Couldn't read {path}: {error}"))?;
    let mime = attaching::vetted(&bytes)?;
    Ok(Picture {
        name: attaching::name_of(path, name),
        mime: mime.to_owned(),
        image: mozaic_reactor::content::put(attaching::KIND, &bytes)?,
    })
}

fn attach_picture_to(stream: &str, picture: Picture, caused_by: &str) -> Result<(), String> {
    let held = mozaic_reactor::query(stream, &AttachedPictures {})?;
    let key = attaching::key_of(&picture);
    if held.iter().any(|each| each.key == key) {
        return Ok(());
    }
    attaching::room_for(
        &held,
        usize::try_from(picture.image.bytes.0).unwrap_or(usize::MAX),
    )?;
    let attached = PictureAttached {
        attached: AttachedPicture { key, picture },
    };
    mozaic_reactor::emit(stream, &attached, Some(caused_by))
}

fn with_problems_on_lines(selection: &Selection, text: String) -> String {
    let (Some(path), Some(first_line), Some(last_line)) = (
        selection.path.clone(),
        selection.first_line,
        selection.last_line,
    ) else {
        return text;
    };
    if text.is_empty() {
        return text;
    }
    let asked = Diagnostics {
        path: Some(path),
        first_line: Some(first_line),
        last_line: Some(last_line),
    };
    match mozaic_reactor::query(LANGUAGE_SERVERS, &asked) {
        Ok(report) => with_problems(text, &report),
        Err(_) => text,
    }
}

impl Agent {
    fn account(&mut self) -> Account {
        self.account.get_or_insert_with(Account::start).clone()
    }

    fn shown(&mut self, selection: &Selection) -> Result<(Option<String>, String), String> {
        if let Some(source) = selected_from(selection, &self.name("the agent")) {
            return Ok((Some(source), selection.text.clone()));
        }
        match pointed_at(selection) {
            Pointed::Here(source) => Ok((source, selection.text.clone())),
            Pointed::Clicked(source) => Ok((Some(source), String::new())),
            Pointed::Nothing => Err(NOTHING.to_owned()),
            Pointed::Command(block) => {
                let found = mozaic_reactor::query(&selection.panel, &FindBlock { block })?
                    .ok_or_else(|| GONE.to_owned())?;
                let source = mozaic_quote::command(&found.command, &found.cwd, found.exit_code);
                Ok((Some(source), trimmed(&found.pages, found.dropped)?.text))
            }
            Pointed::Reply(seq) => {
                let said = mozaic_reactor::query(&selection.panel, &SaidAt { seq: U64(seq) })?
                    .ok_or_else(|| NO_REPLY.to_owned())?;
                let source = reply_source(&self.name("the agent"), &said.prompt);
                Ok((Some(source), reply_text(&said.texts)))
            }
        }
    }

    fn stored(&mut self, selection: &Selection) -> Result<Excerpt, String> {
        let (source, text) = self.shown(selection)?;
        let text = match source {
            None => with_problems_on_lines(selection, text),
            Some(_) => text,
        };
        let text = if text.is_empty() {
            None
        } else {
            Some(mozaic_reactor::content::put(EXCERPT, text.as_bytes())?)
        };
        Ok(selected(selection, source, text))
    }

    fn end(&mut self, stream: &str, reason: String) {
        if let Some(entry) = self.streams.remove(stream) {
            let (gone, retired) = oneshot::channel();
            let mut shared = entry.shared.borrow_mut();
            shared.ending = Some(reason);
            shared.gone = Some(gone);
            self.retiring.insert(stream.to_owned(), retired);
        }
    }

    fn renew_if_moved(&mut self, stream: &str, cwd: &str) {
        let moved = self.streams.get(stream).is_some_and(|entry| {
            let shared = entry.shared.borrow();
            renews(when_shell_moves(), &shared.cwd, cwd, shared.running)
        });
        if moved {
            self.end(stream, format!("the shell moved to {cwd}"));
        }
    }

    fn provider(&mut self) -> Option<Provider> {
        let wanted = chosen_provider();
        let other = self
            .provider
            .as_ref()
            .is_some_and(|provider| !wanted.is_empty() && provider.provider != wanted);
        if self.provider.is_none() || other {
            let current = mozaic_reactor::query(PROVIDERS, &CurrentProvider {})
                .ok()
                .flatten();
            let offered = mozaic_reactor::query(PROVIDERS, &Providers {}).unwrap_or_default();
            self.provider = chosen(&wanted, current, offered);
        }
        self.provider.clone()
    }

    fn name(&mut self, otherwise: &str) -> String {
        if let Some(provider) = self.provider() {
            return provider.name;
        }
        mozaic_reactor::query(PROVIDERS, &ProviderStatuses {})
            .unwrap_or_default()
            .into_iter()
            .next()
            .map_or_else(|| otherwise.to_owned(), |status| status.name)
    }

    fn closed(&self, stream: &str) -> bool {
        !self.streams.get(stream).is_some_and(Stream::alive)
            && !shell_running(stream)
            && gone_from_the_workspaces(stream)
    }

    fn unavailable(&mut self, stream: &str) -> Option<String> {
        if self.provider().is_some() {
            return None;
        }
        let statuses = mozaic_reactor::query(PROVIDERS, &ProviderStatuses {}).unwrap_or_default();
        let problem = unavailable(&chosen_provider(), &statuses)?;
        let wanted = ProviderWanted {
            strm: stream.to_owned(),
        };
        if let Err(reason) = mozaic_reactor::emit(PROVIDERS, &wanted, None) {
            eprintln!("couldn't ask for a provider again: {reason}");
        }
        Some(problem)
    }

    fn check(&mut self) -> Option<oneshot::Receiver<Provider>> {
        if !check_provider_before_starting() {
            return None;
        }
        let (answered, answer) = oneshot::channel();
        self.checks.retain(|each| !each.is_canceled());
        self.checks.push(answered);
        Some(answer)
    }

    fn answer_checks(&mut self, provider: &Provider) {
        for answered in self.checks.drain(..) {
            drop(answered.send(provider.clone()));
        }
    }

    fn getting_ready(&mut self, stream: &str) -> bool {
        self.provider().is_none() && self.unavailable(stream).is_none()
    }

    fn hold(&mut self, stream: String, request: String, asked: Prompt, typed: bool) {
        self.ensure(&stream, &asked.cwd);
        self.held.borrow_mut().push(Held {
            stream,
            request,
            asked,
            since: Instant::now(),
            typed,
        });
        if typed {
            let held = Rc::clone(&self.held);
            let wait = u32::try_from(HOLD_WITHIN.as_millis()).unwrap_or(u32::MAX);
            mozaic_reactor::spawn(async move {
                mozaic_reactor::sleep(wait).await;
                let lapsed = take_lapsed(&mut held.borrow_mut());
                for each in lapsed {
                    each.lapse();
                }
            });
        }
    }

    fn settle_held(held: &Held, decided: PromptReply) {
        match (held.typed, decided) {
            (false, decided) => answer_held(&held.request, decided),
            (true, PromptReply::Err { value }) => not_sent(&held.stream, &value),
            (true, PromptReply::Ok { .. }) => clear_not_sent(&held.stream),
        }
    }

    fn held_now(&mut self) -> Vec<Held> {
        let (lapsed, live): (Vec<_>, Vec<_>) = std::mem::take(&mut *self.held.borrow_mut())
            .into_iter()
            .partition(|held| held.since.elapsed() >= HOLD_WITHIN);
        for each in lapsed {
            each.lapse();
        }
        live
    }

    fn release_held(&mut self) {
        for held in self.held_now() {
            let asked = held.asked.clone();
            let decided = self
                .prompting(
                    &held.stream,
                    held.request.clone(),
                    asked.text,
                    asked.cwd,
                    asked.attachment,
                    asked.excerpts,
                )
                .map(|(decision, _)| decision);
            Self::settle_held(&held, WitResult::from(decided));
        }
    }

    fn refuse_held(&mut self, problem: &str) {
        for held in self.held_now() {
            let refused = WitResult::Err {
                value: problem.to_owned(),
            };
            Self::settle_held(&held, refused);
        }
    }

    fn prompting(
        &mut self,
        stream: &str,
        request: String,
        text: String,
        cwd: String,
        attachment: Option<Attachment>,
        excerpts: Vec<Excerpt>,
    ) -> Result<(Prompted, oneshot::Receiver<Prompted>), String> {
        if let Some(problem) = self.unavailable(stream) {
            return Err(problem);
        }
        let attached = mozaic_reactor::query(stream, &AttachedExcerpts {}).unwrap_or_default();
        let held = mozaic_reactor::query(stream, &AttachedPictures {}).unwrap_or_default();
        let keys: Vec<String> = attached
            .iter()
            .map(|each| each.key.clone())
            .chain(held.iter().map(|each| each.key.clone()))
            .collect();
        let excerpts: Vec<Excerpt> = attached
            .into_iter()
            .map(|each| each.excerpt)
            .chain(excerpts)
            .collect();
        let pictures: Vec<Picture> = held.into_iter().map(|each| each.picture).collect();
        self.last_asked = Some(stream.to_owned());
        let caused_by = request.clone();
        let handed = Handed {
            text,
            cwd,
            attachment,
            excerpts,
            pictures,
            from_agent: None,
            waits: false,
        };
        let sent = self.dispatch(stream, request, handed)?;
        clear_failed_line(stream);
        if !keys.is_empty() {
            mozaic_reactor::emit(stream, &AttachmentsSent { keys }, Some(&caused_by))?;
        }
        Ok(sent)
    }

    fn sending(
        &mut self,
        stream: &str,
        request: String,
        text: String,
        cwd: String,
        attachment: Option<Attachment>,
        excerpts: Vec<Excerpt>,
    ) -> Result<(Prompted, oneshot::Receiver<Prompted>), String> {
        let handed = Handed {
            text,
            cwd,
            attachment,
            excerpts,
            pictures: Vec::new(),
            from_agent: None,
            waits: false,
        };
        self.dispatch(stream, request, handed)
    }

    fn telling(
        &mut self,
        stream: &str,
        request: String,
        text: String,
        cwd: String,
    ) -> Result<Prompted, String> {
        let handed = Handed {
            text,
            cwd,
            attachment: None,
            excerpts: Vec::new(),
            pictures: Vec::new(),
            from_agent: None,
            waits: parked_answers_wait(),
        };
        let (decision, _) = self.dispatch(stream, request, handed)?;
        clear_failed_line(stream);
        Ok(decision)
    }

    fn answering_parked(
        &mut self,
        stream: &str,
        request: &str,
        asked: &TurnQuestion,
        change: ChangeAnswer,
        skip: bool,
    ) -> Result<(), String> {
        let ChangeAnswer {
            question,
            picked,
            other,
        } = change;
        let answer = replied(&asked.question, picked, &other, skip)?;
        let turn = turn_of(&question).ok_or_else(|| format!("`{question}` isn't a question"))?;
        let mut group = self.parked_group(stream, &question);
        if let Some(own) = group
            .iter_mut()
            .find(|each| each.question.question == question)
        {
            own.answer = Some(answer.clone());
        }
        if group.iter().all(|each| each.answer.is_some()) {
            self.tell_group(stream, request, &group)?;
        }
        self.settle_parked(stream, request, turn, question, answer)
    }

    fn sending_answers(
        &mut self,
        stream: &str,
        request: &str,
        question: &str,
    ) -> Result<(), String> {
        let turn = turn_of(question).ok_or_else(|| format!("`{question}` isn't a question"))?;
        let mut group = self.parked_group(stream, question);
        if group.is_empty() || !group.iter().all(|each| each.parked) {
            return Err(format!("`{question}` wasn't asked together with others"));
        }
        if group.iter().all(|each| each.answer.is_none()) {
            return Err("Answer at least one question first".to_owned());
        }
        let left: Vec<String> = group
            .iter()
            .filter(|each| each.answer.is_none())
            .map(|each| each.question.question.clone())
            .collect();
        for each in &mut group {
            each.answer.get_or_insert(QuestionAnswer::Skipped);
        }
        self.tell_group(stream, request, &group)?;
        left.into_iter().try_for_each(|skipped| {
            self.settle_parked(stream, request, turn, skipped, QuestionAnswer::Skipped)
        })
    }

    fn parking(
        &mut self,
        stream: &str,
        request: String,
        questions: Vec<Question>,
        together: bool,
    ) -> Result<(), String> {
        self.existing(stream)?.send(Command::Park {
            request,
            questions,
            together,
            gather: gathers_questions(),
        })
    }

    fn parked_group(&self, stream: &str, question: &str) -> Vec<TurnQuestion> {
        let Some((ask, _)) = question.rsplit_once('-') else {
            return Vec::new();
        };
        (0..=MOST_TOGETHER)
            .map_while(|at| {
                mozaic_reactor::query(
                    stream,
                    &AskedQuestion {
                        question: format!("{ask}-{at}"),
                    },
                )
                .ok()
                .flatten()
            })
            .collect()
    }

    fn open_parked(&self, stream: &str, question: &str) -> Option<TurnQuestion> {
        let asked = mozaic_reactor::query(
            stream,
            &AskedQuestion {
                question: question.to_owned(),
            },
        )
        .ok()
        .flatten()
        .filter(|asked| asked.parked)?;
        let open = asked.answer.is_none()
            || self
                .parked_group(stream, question)
                .iter()
                .any(|each| each.answer.is_none());
        open.then_some(asked)
    }

    fn tell_group(
        &mut self,
        stream: &str,
        request: &str,
        group: &[TurnQuestion],
    ) -> Result<(), String> {
        let answered: Vec<(&Question, &QuestionAnswer)> = group
            .iter()
            .filter_map(|each| Some((&each.question, each.answer.as_ref()?)))
            .collect();
        let note = match answered[..] {
            [(question, answer)] => parked_note(question, answer),
            _ => parked_notes(&answered),
        };
        let cwd = self.cwd_of(stream)?;
        self.telling(stream, request.to_owned(), note, cwd)
            .map(drop)
    }

    fn settle_parked(
        &self,
        stream: &str,
        request: &str,
        turn: u32,
        question: String,
        answer: QuestionAnswer,
    ) -> Result<(), String> {
        let cleared = Clear {
            key: signal_key(stream, &question),
        };
        let answered = QuestionAnswered {
            turn,
            question,
            answer,
        };
        let logged = mozaic_reactor::emit(stream, &answered, Some(request));
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(ATTENTION, &cleared).await);
        });
        logged
    }

    fn skip_dismissed(&mut self, cleared: &SignalCleared, caused_by: &str) -> Result<(), String> {
        if cleared.source != PROVIDERS || !skips_on_dismiss() {
            return Ok(());
        }
        let Some((stream, question)) = cleared.key.rsplit_once('/') else {
            return Ok(());
        };
        let parked = self
            .open_parked(stream, question)
            .filter(|asked| asked.answer.is_none());
        let Some(asked) = parked else {
            return Ok(());
        };
        let change = ChangeAnswer {
            question: question.to_owned(),
            picked: Vec::new(),
            other: String::new(),
        };
        self.answering_parked(stream, caused_by, &asked, change, true)
    }

    fn dispatch(
        &mut self,
        stream: &str,
        request: String,
        handed: Handed,
    ) -> Result<(Prompted, oneshot::Receiver<Prompted>), String> {
        let Handed {
            text,
            cwd,
            attachment,
            excerpts,
            pictures,
            from_agent,
            waits,
        } = handed;
        self.renew_if_moved(stream, &cwd);
        let entry = self.ensure(stream, &cwd);
        let decision = {
            let mut shared = entry.shared.borrow_mut();
            let decision = match shared.phase {
                Phase::Ready { steering } => prompted(
                    true,
                    shared.running,
                    steerable(
                        steering,
                        waits,
                        attachment.is_some(),
                        from_agent.as_ref().map(|sender| sender.may_steer),
                    ),
                ),
                _ => Prompted::Queued,
            };
            if decision == Prompted::Started {
                shared.running = true;
            }
            decision
        };
        let (settled, outcome) = oneshot::channel();
        entry.send(Command::Prompt {
            request,
            text,
            cwd,
            attachment,
            excerpts,
            pictures,
            from_agent,
            waits,
            settled,
        })?;
        Ok((decision, outcome))
    }

    fn running(&self, stream: &str) -> bool {
        self.streams
            .get(stream)
            .is_some_and(|entry| entry.alive() && entry.shared.borrow().running)
    }

    fn cwd_of(&mut self, stream: &str) -> Result<String, String> {
        let cwd = self
            .streams
            .get(stream)
            .filter(|entry| entry.alive())
            .map(|entry| entry.shared.borrow().cwd.clone())
            .or_else(|| terminal_cwd(stream));
        match cwd {
            Some(cwd) => Ok(cwd),
            None => Err(format!(
                "{} isn't ready for {} yet",
                terminal_name(stream),
                self.name(UNNAMED)
            )),
        }
    }

    fn changing(
        &mut self,
        stream: &str,
        request: String,
        change: ChangeAnswer,
    ) -> Result<(), String> {
        let ChangeAnswer {
            question,
            picked,
            other,
        } = change;
        let waiting = self.existing(stream).ok().and_then(|entry| {
            let asked = entry.shared.borrow().questions.get(&question).cloned();
            Some((entry, asked?))
        });
        if let Some((entry, asked)) = waiting {
            let answer = replied(&asked, picked, &other, false)?;
            return entry.send(Command::AnswerQuestion {
                request,
                question,
                answer,
            });
        }
        let asked = mozaic_reactor::query(
            stream,
            &AskedQuestion {
                question: question.clone(),
            },
        )?
        .ok_or_else(|| format!("`{question}` wasn't asked here"))?;
        let was = asked
            .answer
            .ok_or_else(|| format!("`{question}` isn't waiting for an answer"))?;
        let QuestionAnswer::Answered(now) = replied(&asked.question, picked, &other, false)? else {
            return Ok(());
        };
        if was == QuestionAnswer::Answered(now.clone()) {
            return Ok(());
        }
        let note = changed_note(&asked.question, &was, &now);
        let changed = AnswerChanged {
            turn: turn_of(&question).ok_or_else(|| format!("`{question}` isn't a question"))?,
            question,
            answer: now,
        };
        let cwd = self.cwd_of(stream)?;
        self.sending(stream, request.clone(), note, cwd, None, Vec::new())
            .map(drop)?;
        clear_failed_line(stream);
        mozaic_reactor::emit(stream, &changed, Some(&request))
    }

    fn ensure(&mut self, stream: &str, cwd: &str) -> &Stream {
        self.ensure_after(stream, cwd, None)
    }

    fn ensure_after(&mut self, stream: &str, cwd: &str, restart: Option<String>) -> &Stream {
        if !self.streams.get(stream).is_some_and(Stream::alive) {
            let (commands, receiver) = mpsc::unbounded();
            let shared = Rc::new(RefCell::new(Shared {
                cwd: cwd.to_owned(),
                restart,
                ..Shared::default()
            }));
            let wanted = ProviderWanted {
                strm: stream.to_owned(),
            };
            if let Err(reason) = mozaic_reactor::emit(PROVIDERS, &wanted, None) {
                eprintln!("couldn't ask for a provider: {reason}");
            }
            let waiting = match self.provider() {
                Some(provider) => {
                    let before = self.retiring.remove(stream);
                    let account = self.account();
                    let checked = self.check();
                    session::start(
                        stream,
                        provider,
                        Rc::clone(&shared),
                        receiver,
                        before,
                        account,
                        checked,
                    );
                    None
                }
                None => Some(receiver),
            };
            self.streams.insert(
                stream.to_owned(),
                Stream {
                    commands,
                    waiting,
                    shared,
                },
            );
        }
        &self.streams[stream]
    }

    fn resume(&mut self, stream: &str, reason: &str) {
        let idle = !self.streams.get(stream).is_some_and(Stream::alive)
            && !self.retiring.contains_key(stream);
        let open = idle
            .then(|| {
                mozaic_reactor::query(stream, &CurrentSession {})
                    .ok()
                    .flatten()
            })
            .flatten()
            .filter(|session| session.ended.is_none());
        if let Some(session) = open {
            self.ensure_after(stream, &session.cwd, Some(reason.to_owned()));
        }
    }

    fn retry(&mut self, stream: &str) -> Result<(), String> {
        let provider = self
            .provider()
            .ok_or_else(|| format!("{} isn't available", self.name(UNNAMED)))?;
        let account = self.account();
        let entry = self.streams.get(stream).ok_or_else(|| ENDED.to_owned())?;
        let failed = std::mem::take(&mut entry.shared.borrow_mut().phase);
        match failed {
            Phase::Failed { commands } => {
                session::start(
                    stream,
                    provider,
                    Rc::clone(&entry.shared),
                    commands,
                    None,
                    account,
                    None,
                );
            }
            other => entry.shared.borrow_mut().phase = other,
        }
        Ok(())
    }

    fn carrying_on(&mut self, stream: &str, turn: u32) -> Result<(), String> {
        let now = U64(crate::account::now());
        mozaic_reactor::query(stream, &CarryingOn { now })?
            .filter(|offer| offer.turn == turn)
            .ok_or_else(|| "that turn isn't waiting to be carried on".to_owned())?;
        if self.existing(stream).is_err() {
            let cwd = self.cwd_of(stream)?;
            self.ensure(stream, &cwd);
        }
        self.retry(stream)?;
        self.existing(stream)?.send(Command::CarryOn(turn))
    }

    fn starting_fresh(&mut self, stream: &str, turn: u32, caused_by: &str) -> Result<(), String> {
        let failed = self
            .streams
            .get(stream)
            .is_some_and(|entry| matches!(entry.shared.borrow().phase, Phase::Failed { .. }));
        if failed {
            let ended = SessionEnded {
                reason: "you started a new conversation".to_owned(),
            };
            mozaic_reactor::emit(stream, &ended, Some(caused_by))?;
        }
        mozaic_reactor::emit(stream, &CarryOnDismissed { turn }, Some(caused_by))?;
        if failed {
            self.retry(stream)?;
        }
        Ok(())
    }

    fn target(&mut self, panel: &str) -> Result<(String, String), String> {
        let workspace = workspace_of(panel)?;
        let links = mozaic_reactor::query(WORKSPACES, &Links {}).unwrap_or_default();
        let terminal = asked_terminal(panel, &workspace, &links, self.last_asked.as_deref())
            .ok_or_else(|| NO_TERMINAL.to_owned())?;
        let cwd = terminal_cwd(&terminal).ok_or_else(|| {
            format!(
                "{} isn't ready for {} yet",
                terminal_name(&terminal),
                self.name(UNNAMED)
            )
        })?;
        Ok((terminal, cwd))
    }

    fn tell<R: Request<Reply = WitResult<String, String>>>(
        &mut self,
        request: String,
        selection: &Selection,
        text: String,
    ) -> Result<Answer<R::Reply>, String> {
        let excerpts = match pointed_at(selection) {
            Pointed::Nothing => Vec::new(),
            _ => vec![self.stored(selection)?],
        };
        let (terminal, cwd) = match self.target(&selection.panel) {
            Err(reason) if reason == NO_TERMINAL && starts_claude_when_none() => {
                let value = self.start_claude(
                    &selection.panel,
                    &request,
                    Waiting::new(&selection.panel, text, home(), None, excerpts),
                )?;
                return Ok(Answer::Now(WitResult::Ok { value }));
            }
            found => found?,
        };
        let running = self.running(&terminal);
        let taken = self.prompting(
            &terminal,
            request.clone(),
            text,
            cwd.clone(),
            None,
            excerpts,
        )?;
        Ok(self.told_when_taken::<R>(request, running, taken, terminal_name(&terminal)))
    }

    fn start_claude(
        &mut self,
        origin: &str,
        request: &str,
        wanted: Waiting,
    ) -> Result<String, String> {
        let goes = new_claude_goes();
        if goes == TerminalGoes::IdleElseBeside {
            let agents = agents_near(Some(origin)).unwrap_or_default();
            if let Some(idle) = starting::idle_terminal(&agents, origin, terminal_busy) {
                let Waiting {
                    text,
                    attachment,
                    excerpts,
                    ..
                } = wanted;
                let (decision, _) = self.prompting(
                    &idle.terminal,
                    request.to_owned(),
                    text,
                    idle.folder.clone(),
                    attachment,
                    excerpts,
                )?;
                return Ok(told(decision, &idle.name, &self.name("The agent")));
            }
        }
        let ticket = self.starting.wait(wanted)?;
        let asked = ClaudeWanted {
            ticket,
            beside: origin.to_owned(),
            goes,
        };
        mozaic_reactor::live(origin, &asked)?;
        Ok("Starting a Claude beside this panel".to_owned())
    }

    fn told_when_taken<R: Request<Reply = WitResult<String, String>>>(
        &mut self,
        request: String,
        running: bool,
        taken: (Prompted, oneshot::Receiver<Prompted>),
        folder: String,
    ) -> Answer<R::Reply> {
        let (decision, outcome) = taken;
        let name = self.name("The agent");
        if !running || decision == Prompted::Started {
            return Answer::Now(WitResult::Ok {
                value: told(Prompted::Started, &folder, &name),
            });
        }
        mozaic_reactor::spawn(async move {
            let said = outcome
                .await
                .map(|outcome| told(outcome, &folder, &name))
                .map_err(|_| ENDED.to_owned());
            if let Err(reason) = mozaic_reactor::reply::<R>(&request, &WitResult::from(said)) {
                eprintln!("couldn't answer {request}: {reason}");
            }
        });
        Answer::Later(SET_WITHIN)
    }

    fn hand_over<R: Request<Reply = WitResult<String, String>>>(
        &mut self,
        request: String,
        target: &AgentListed,
        handed: Handed,
    ) -> Result<Answer<R::Reply>, String> {
        if let Some(problem) = self.unavailable(&target.terminal) {
            return Err(problem);
        }
        let running = self.running(&target.terminal);
        let taken = self.dispatch(&target.terminal, request.clone(), handed)?;
        clear_failed_line(&target.terminal);
        Ok(self.told_when_taken::<R>(request, running, taken, target.name.clone()))
    }

    fn messaging(&mut self, id: &str, stream: &str, payload: SendTo) -> Result<String, String> {
        let SendTo {
            to,
            text,
            quote,
            reply,
        } = payload;
        let excerpts = match quote.filter(|quote| !quote.trim().is_empty()) {
            Some(quote) => vec![quoted_text(stream, &quote)?],
            None => Vec::new(),
        };
        agents::sendable(&text, &excerpts)?;
        let agents = agents_near(Some(stream))?;
        let target = agents::resolve(&agents, &to)?.clone();
        let me = agents
            .iter()
            .find(|agent| agent.terminal == stream)
            .ok_or_else(|| NO_TERMINAL.to_owned())?;
        if target.terminal == stream {
            return Err("That's this terminal; say which other agent to send it to".to_owned());
        }
        let turn = mozaic_reactor::query(stream, &LatestSaid {})
            .ok()
            .flatten()
            .map_or(0, |said| said.turn);
        let counted = agents::counted(self.messages.get(stream).copied(), turn)?;
        if let Some(problem) = self.unavailable(&target.terminal) {
            return Err(problem);
        }
        let wants = reply.unwrap_or(false);
        let handed = Handed {
            text,
            cwd: target.folder.clone(),
            attachment: None,
            excerpts,
            pictures: Vec::new(),
            from_agent: Some(Sender {
                preface: Some(agents::preface(&me.name, &me.folder, wants)),
                terminal: stream.to_owned(),
                name: me.name.clone(),
                reply: wants,
                may_steer: false,
            }),
            waits: false,
        };
        let (decision, _) = self.dispatch(&target.terminal, id.to_owned(), handed)?;
        self.messages.insert(stream.to_owned(), counted);
        let sent = MessageSent {
            turn,
            request: id.to_owned(),
            asked: to,
            terminal: target.terminal.clone(),
            name: target.name.clone(),
            reply: wants,
        };
        mozaic_reactor::emit(stream, &sent, Some(id))?;
        Ok(agents::sent_note(&target, decision, wants))
    }

    fn answering(
        &mut self,
        stream: &str,
        turn: u32,
        at: u64,
        caused_by: &str,
        stopped: bool,
    ) -> Result<(), String> {
        let owing = mozaic_reactor::query(stream, &AnswersDue { turn })?;
        if owing.is_empty() {
            return Ok(());
        }
        for owed in owing {
            self.answering_one(stream, owed, at, caused_by, stopped)?;
        }
        mozaic_reactor::emit(stream, &MessageAnswered { turn }, Some(caused_by))
    }

    fn answering_one(
        &mut self,
        stream: &str,
        owed: OwedAnswer,
        at: u64,
        caused_by: &str,
        stopped: bool,
    ) -> Result<(), String> {
        let said = mozaic_reactor::query(stream, &SaidAt { seq: owed.seq })?;
        let texts = said.map(|said| said.texts).unwrap_or_default();
        let name = terminal_name(stream);
        if is_thread(&owed.terminal) {
            let answered = ThreadAnswered {
                thread: owed.request,
                strm: owed.terminal,
                name: claude_in(&name),
                text: agents::answer_body(&texts, stopped),
            };
            return mozaic_reactor::emit(stream, &answered, Some(caused_by));
        }
        let took = at.saturating_sub(owed.started_at.0);
        let cwd = terminal_cwd(&owed.terminal).ok_or_else(|| NO_TERMINAL.to_owned())?;
        let handed = Handed {
            text: agents::answer_text(
                &name,
                Duration::from_millis(took),
                &agents::answer_body(&texts, stopped),
            ),
            cwd,
            attachment: None,
            excerpts: Vec::new(),
            pictures: Vec::new(),
            from_agent: Some(Sender {
                preface: None,
                terminal: stream.to_owned(),
                name: name.clone(),
                reply: false,
                may_steer: true,
            }),
            waits: false,
        };
        let _ = self.dispatch(&owed.terminal, caused_by.to_owned(), handed)?;
        let heard = AnswerHeard {
            request: owed.request,
            name,
            took_ms: U64(took),
        };
        mozaic_reactor::emit(&owed.terminal, &heard, Some(caused_by))
    }

    fn thread_terminal(
        &mut self,
        near: Option<&str>,
        to: Option<&str>,
    ) -> Result<(String, String), String> {
        match (to, near) {
            (Some(to), _) => agents_near(None).and_then(|agents| {
                agents::resolve(&agents, to)
                    .map(|target| (target.terminal.clone(), target.folder.clone()))
            }),
            (None, Some(near)) => {
                let (terminal, _) = self.thread_chosen(near)?;
                let cwd = terminal_cwd(&terminal).ok_or_else(|| {
                    format!(
                        "{} isn't ready for {} yet",
                        terminal_name(&terminal),
                        self.name(UNNAMED)
                    )
                })?;
                Ok((terminal, cwd))
            }
            (None, None) => Err(NO_TERMINAL.to_owned()),
        }
    }

    fn thread_chosen(&self, panel: &str) -> Result<(String, Workspace), String> {
        let workspace = workspace_of(panel)?;
        let links = mozaic_reactor::query(WORKSPACES, &Links {}).unwrap_or_default();
        let agents = agents_near(Some(panel)).unwrap_or_default();
        let chosen = agents::thread_chosen(
            panel,
            &workspace,
            &links,
            self.last_asked.as_deref(),
            &agents,
        )
        .ok_or_else(|| NO_TERMINAL.to_owned())?;
        Ok((chosen, workspace))
    }

    fn thread_target_item(&self, panel: &str, everyone: bool) -> Result<Item, String> {
        let (chosen, workspace) = self.thread_chosen(panel)?;
        let menu = if everyone {
            let agents = agents_near(Some(panel))?;
            agents::every_agent_entries(panel, &chosen, &agents)
        } else {
            self.workspace_terminal_entries(panel, &workspace, &chosen)
        };
        Ok(Item {
            text: claude_in(&terminal_name(&chosen)),
            detail: None,
            tone: None,
            menu,
            more: None,
            popover: None,
            placing: None,
        })
    }

    fn workspace_terminal_entries(
        &self,
        panel: &str,
        workspace: &Workspace,
        chosen: &str,
    ) -> Vec<Entry> {
        workspace
            .panels
            .iter()
            .filter(|each| each.kind == TERMINAL)
            .map(|each| Entry {
                label: terminal_name(&each.panel),
                description: None,
                current: each.panel == chosen,
                does: Does::Request(Sent {
                    request: "link-terminal".to_owned(),
                    payload: json!({ "panel": panel, "terminal": each.panel }).to_string(),
                }),
                fold: None,
                shortcut: None,
            })
            .collect()
    }

    fn asking_in_thread(
        &mut self,
        question: ThreadQuestion,
        near: Option<&str>,
        to: Option<&str>,
    ) -> Result<ThreadAgent, String> {
        let (terminal, cwd) = self.thread_terminal(near, to)?;
        if let Some(problem) = self.unavailable(&terminal) {
            return Err(problem);
        }
        let handed = Handed {
            text: agents::thread_prompt(&question),
            cwd: cwd.clone(),
            attachment: None,
            excerpts: Vec::new(),
            pictures: Vec::new(),
            from_agent: Some(Sender {
                preface: Some(agents::thread_preface()),
                terminal: question.strm,
                name: question.author,
                reply: true,
                may_steer: true,
            }),
            waits: parked_answers_wait(),
        };
        let (decision, _) = self.dispatch(&terminal, question.thread, handed)?;
        clear_failed_line(&terminal);
        Ok(ThreadAgent {
            went: thread_went(decision, self.running(&terminal)),
            name: claude_in(&terminal_name(&terminal)),
            folder: cwd,
            terminal,
        })
    }

    fn open_card(&mut self, excerpt: Option<Excerpt>, near: String) -> Result<(), String> {
        let showing = Showing {
            key: Some(CARD_KEY.to_owned()),
            beside: Some(near.clone()),
            line: None,
        };
        let args = json!({ "excerpt": excerpt, "near": near });
        mozaic_reactor::show_panel(Some(CARD_KEY), &args, showing)
    }

    fn add(&mut self, request: &str, selection: &Selection) -> Result<String, String> {
        let (terminal, _) = self.target(&selection.panel)?;
        let excerpt = self.stored(selection)?;
        let label = excerpt_label(&excerpt);
        attach_to(&terminal, excerpt, request)?;
        Ok(format!(
            "Added {label} to {}'s prompt",
            terminal_name(&terminal)
        ))
    }

    fn capture(&mut self, request: &str, selection: &Selection) -> Result<String, String> {
        let path = selection
            .picture
            .as_deref()
            .ok_or_else(|| "The window couldn't take a picture of that".to_owned())?;
        let (terminal, _) = self.target(&selection.panel)?;
        self.pictures_allowed(&terminal)?;
        let name = attaching::screenshot_name(selection.title.as_deref().unwrap_or_default());
        let picture = kept_picture(path, Some(&name))?;
        attach_picture_to(&terminal, picture, request)?;
        Ok(format!(
            "Attached {name} to {}'s prompt",
            terminal_name(&terminal)
        ))
    }

    fn pictures_allowed(&mut self, terminal: &str) -> Result<(), String> {
        let refused = self
            .streams
            .get(terminal)
            .filter(|entry| entry.alive())
            .is_some_and(|entry| entry.shared.borrow().images == Some(false));
        if refused {
            return Err(format!("{} can't take pictures", self.name(UNNAMED)));
        }
        Ok(())
    }

    fn target_item(&self, panel: &str) -> Result<Item, String> {
        let workspace = workspace_of(panel)?;
        let links = mozaic_reactor::query(WORKSPACES, &Links {}).unwrap_or_default();
        let chosen = asked_terminal(panel, &workspace, &links, self.last_asked.as_deref())
            .ok_or_else(|| NO_TERMINAL.to_owned())?;
        let menu = self.workspace_terminal_entries(panel, &workspace, &chosen);
        Ok(Item {
            text: format!("Claude in {}", terminal_name(&chosen)),
            detail: None,
            tone: None,
            menu,
            more: None,
            popover: None,
            placing: None,
        })
    }

    fn existing(&self, stream: &str) -> Result<&Stream, String> {
        self.streams
            .get(stream)
            .filter(|entry| entry.alive())
            .ok_or_else(|| "there's no agent session in this terminal".to_owned())
    }

    fn unwatch(&mut self, terminal: &str, caused_by: &str) {
        if let Some(gone) = self.watching.remove(terminal) {
            unseen(&gone, caused_by);
        }
    }

    fn rewatch(&mut self, claude: &str) {
        let running = mozaic_reactor::query(claude, &CommandsRunning {}).unwrap_or_default();
        for command in running {
            let found = mozaic_reactor::query(
                &command.terminal,
                &FindBlock {
                    block: command.block,
                },
            )
            .ok()
            .flatten();
            let watched = Watched {
                claude: claude.to_owned(),
                command: command.command,
                cwd: found
                    .as_ref()
                    .map(|block| block.cwd.clone())
                    .unwrap_or_default(),
                block: command.block,
                started: Instant::now(),
            };
            match found {
                Some(block) if !block.finished => {
                    self.watching.insert(command.terminal, watched);
                }
                Some(block) => ended(&watched, block.exit_code, block.duration_ms, None),
                None => ended(&watched, None, U64(0), None),
            }
        }
    }

    fn each_alive(&self, mut act: impl FnMut(&str, &Stream) -> bool) -> u32 {
        let done = self
            .streams
            .iter()
            .filter(|(_, entry)| entry.alive())
            .filter(|(stream, entry)| act(stream, entry))
            .count();
        u32::try_from(done).unwrap_or(u32::MAX)
    }

    fn running_subagent(&self, strm: &str) -> Option<(&Stream, String)> {
        self.streams
            .values()
            .filter(|entry| entry.alive())
            .find_map(|entry| {
                let session_id = entry.shared.borrow().subagents.get(strm).cloned()?;
                Some((entry, session_id))
            })
    }
}

fn is_paused(stream: &str) -> bool {
    mozaic_reactor::query(stream, &ClaudeState {})
        .ok()
        .flatten()
        .is_some_and(|line| line.label == PAUSED)
}

fn quick_question() -> String {
    settings().quick_question
}

fn trimmed(
    pages: &[ContentRef],
    dropped: u32,
) -> Result<mozaic_terminal::excerpt::Excerpt, String> {
    let mut lines = Vec::new();
    for page in pages {
        let bytes = mozaic_reactor::content::read(page)?;
        lines.extend(page_lines(&bytes).map_err(|error| error.to_string())?);
    }
    Ok(excerpt(&lines, dropped))
}

fn attached(
    kind: &str,
    command: String,
    exit_code: Option<i32>,
    dropped: u32,
    pages: &[ContentRef],
) -> Result<Attachment, String> {
    let excerpt = trimmed(pages, dropped)?;
    let output = mozaic_reactor::content::put(kind, excerpt.text.as_bytes())?;
    Ok(Attachment {
        command,
        exit_code,
        lines: excerpt.lines,
        cut: excerpt.cut,
        output,
    })
}

const NOT_READY_IN_TIME: &str = "your agent didn't get ready within a minute";

fn not_sent(stream: &str, problem: &str) {
    eprintln!("a typed @ wasn't sent: {problem}");
    let raise = typed_not_sent(stream, problem);
    mozaic_reactor::spawn(async move {
        say(raise).await;
    });
}

fn clear_not_sent(stream: &str) {
    clear_if_showing(typed_key(stream));
}

fn clear_failed_line(stream: &str) {
    clear_if_showing(failed_key(stream));
}

pub fn clear_if_showing(key: String) {
    let showing = mozaic_reactor::query(ATTENTION, &mozaic_attention::Signals {})
        .is_ok_and(|signals| signals.iter().any(|signal| signal.key == key));
    if showing {
        clear_signal(key);
    }
}

pub async fn say(line: RaiseAs) {
    let plain = unmarked(&line);
    if mozaic_reactor::request(ATTENTION, &line).await.is_err() {
        drop(mozaic_reactor::request(ATTENTION, &plain).await);
    }
}

fn unmarked(line: &RaiseAs) -> Raise {
    let line = line.clone();
    Raise {
        key: line.key,
        severity: line.severity,
        title: line.title,
        detail: line.detail,
        panel: line.panel,
        workspace: line.workspace,
        actions: line.actions,
    }
}

pub fn clear_signal(key: String) {
    let clear = Clear { key };
    mozaic_reactor::spawn(async move {
        drop(mozaic_reactor::request(ATTENTION, &clear).await);
    });
}

fn take_lapsed(held: &mut Vec<Held>) -> Vec<Held> {
    let (lapsed, live): (Vec<_>, Vec<_>) = std::mem::take(held)
        .into_iter()
        .partition(|each| each.typed && each.since.elapsed() >= HOLD_WITHIN);
    *held = live;
    lapsed
}

impl Held {
    fn lapse(&self) {
        if self.typed {
            not_sent(&self.stream, NOT_READY_IN_TIME);
        }
    }
}

fn answer_held(request: &str, reply: PromptReply) {
    if let Err(reason) = mozaic_reactor::reply::<Prompt>(request, &reply) {
        eprintln!("couldn't answer {request}: {reason}");
    }
}

impl Reactor for Agent {
    fn signal_cleared(&mut self, event: Event<SignalCleared>) -> Result<(), String> {
        self.skip_dismissed(&event.payload, &event.id)
    }

    fn provider_changed(&mut self, event: Event<ProviderChanged>) -> Result<(), String> {
        if self.held.borrow().is_empty() {
            return Ok(());
        }
        let status = event.payload.status;
        let mut statuses =
            mozaic_reactor::query(PROVIDERS, &ProviderStatuses {}).unwrap_or_default();
        statuses.retain(|each| each.provider != status.provider);
        statuses.push(status);
        if let Some(problem) = unavailable(&chosen_provider(), &statuses) {
            self.refuse_held(&problem);
        }
        Ok(())
    }

    fn provider_ready(&mut self, event: Event<ProviderReady>) -> Result<(), String> {
        let provider = event.payload.provider;
        let wanted = chosen_provider();
        if !wanted.is_empty() && provider.provider != wanted {
            return Ok(());
        }
        self.answer_checks(&provider);
        let known = self.provider.as_ref() == Some(&provider);
        self.provider = Some(provider.clone());
        let account = self.account();
        if !known {
            for stream in self.streams.keys() {
                clear_not_sent(stream);
            }
        }
        for (stream, entry) in &mut self.streams {
            if let Some(commands) = entry.waiting.take() {
                let before = self.retiring.remove(stream);
                session::start(
                    stream,
                    provider.clone(),
                    Rc::clone(&entry.shared),
                    commands,
                    before,
                    account.clone(),
                    None,
                );
                continue;
            }
            if known || !provider.fallback {
                continue;
            }
            let failed = std::mem::take(&mut entry.shared.borrow_mut().phase);
            match failed {
                Phase::Failed { commands } => {
                    session::start(
                        stream,
                        provider.clone(),
                        Rc::clone(&entry.shared),
                        commands,
                        None,
                        account.clone(),
                        None,
                    );
                }
                other => entry.shared.borrow_mut().phase = other,
            }
        }
        self.release_held();
        Ok(())
    }

    fn input_wanted(&mut self, event: Event<InputWanted>) -> Result<(), String> {
        let InputWanted { prefix, cwd } = event.payload;
        if prefix == PREFIX {
            self.renew_if_moved(&event.stream, &cwd);
            self.ensure(&event.stream, &cwd);
        }
        Ok(())
    }

    fn input_sent(&mut self, event: Event<InputSent>) -> Result<(), String> {
        let InputSent { prefix, text, cwd } = event.payload;
        if prefix != PREFIX {
            return Ok(());
        }
        if self.getting_ready(&event.stream) {
            let typed = Prompt {
                text,
                cwd,
                attachment: None,
                excerpts: Vec::new(),
            };
            self.hold(event.stream, event.id, typed, true);
            return Ok(());
        }
        let stream = event.stream.clone();
        match self.prompting(&event.stream, event.id, text, cwd, None, Vec::new()) {
            Ok(_) => {
                clear_not_sent(&stream);
                Ok(())
            }
            Err(problem) => {
                not_sent(&stream, &problem);
                Err(problem)
            }
        }
    }

    fn output_piped(&mut self, event: Event<OutputPiped>) -> Result<(), String> {
        let OutputPiped {
            prefix,
            text,
            command,
            cwd,
            exit_code,
            dropped,
            pages,
        } = event.payload;
        if prefix != PREFIX {
            return Ok(());
        }
        let attachment = attached(PIPED, command, exit_code, dropped, &pages)?;
        self.prompting(
            &event.stream,
            event.id,
            text,
            cwd,
            Some(attachment),
            Vec::new(),
        )
        .map(drop)
    }

    fn block_started(&mut self, event: Event<BlockStarted>) -> Result<(), String> {
        self.unwatch(&event.stream, &event.id);
        let BlockStarted { command, cwd, .. } = event.payload;
        let now = Instant::now();
        let claimed = self.streams.iter().find_map(|(claude, entry)| {
            let mut shared = entry.shared.borrow_mut();
            claimed(&mut shared.runs, &event.stream, &command, now)
                .map(|run| (claude.clone(), run.turn))
        });
        let Some((claude, turn)) = claimed else {
            return Ok(());
        };
        let block = U64(event.seq);
        if claude != event.stream {
            let claimed = CommandClaimed {
                block,
                claude: claude.clone(),
                command: command.clone(),
            };
            if let Err(reason) = mozaic_reactor::emit(&event.stream, &claimed, Some(&event.id)) {
                eprintln!("couldn't log a command's source: {reason}");
            }
        }
        if let Some(turn) = turn {
            let started = CommandStarted {
                turn,
                terminal: event.stream.clone(),
                block,
                command: command.clone(),
            };
            if let Err(reason) = mozaic_reactor::emit(&claude, &started, Some(&event.id)) {
                eprintln!("couldn't log a command starting: {reason}");
            }
        }
        let watched = Watched {
            claude,
            command,
            cwd,
            block,
            started: now,
        };
        self.watching.insert(event.stream, watched);
        Ok(())
    }

    fn block_finished(&mut self, event: Event<BlockFinished>) -> Result<(), String> {
        let Some(watched) = self.watching.remove(&event.stream) else {
            return Ok(());
        };
        ended(
            &watched,
            event.payload.exit_code,
            event.payload.duration_ms,
            Some(&event.id),
        );
        if !tell_when_commands_finish() {
            return Ok(());
        }
        let Some(cwd) = self
            .streams
            .get(&watched.claude)
            .filter(|entry| entry.alive())
            .map(|entry| entry.shared.borrow().cwd.clone())
        else {
            return Ok(());
        };
        let BlockFinished {
            exit_code,
            duration_ms,
            ..
        } = event.payload;
        let note = mozaic_quote::finished(
            &watched.command,
            &folder_name(&watched.cwd, &home()),
            exit_code,
            Duration::from_millis(duration_ms.0),
        );
        self.sending(&watched.claude, event.id, note, cwd, None, Vec::new())
            .map(drop)
    }

    fn terminal_session_started(
        &mut self,
        event: Event<mozaic_terminal::SessionStarted>,
    ) -> Result<(), String> {
        self.unwatch(&event.stream, &event.id);
        if event.payload.reason == SessionReason::Cleared {
            self.end(&event.stream, CLEARED.to_owned());
        }
        Ok(())
    }

    fn terminal_session_ended(
        &mut self,
        event: Event<mozaic_terminal::SessionEnded>,
    ) -> Result<(), String> {
        self.unwatch(&event.stream, &event.id);
        self.end(&event.stream, CLOSED.to_owned());
        Ok(())
    }

    fn agent_wanted(
        &mut self,
        event: Event<AgentWanted>,
    ) -> Result<Answer<AgentWantedReply>, String> {
        self.renew_if_moved(&event.stream, &event.payload.cwd);
        self.ensure(&event.stream, &event.payload.cwd);
        Ok(Answer::Now(AgentWantedReply::Ok { value: () }))
    }

    fn resume_wanted(
        &mut self,
        event: Event<ResumeWanted>,
    ) -> Result<Answer<ResumeWantedReply>, String> {
        self.resume(&event.stream, STARTED);
        Ok(Answer::Now(ResumeWantedReply::Ok { value: () }))
    }

    fn session_options(
        &mut self,
        _event: Event<SessionOptions>,
    ) -> Result<Answer<SessionOptionsReply>, String> {
        let workspaces = mozaic_reactor::query(WORKSPACES, &mozaic_workspace::Workspaces {})?;
        let options = workspaces
            .iter()
            .flat_map(|workspace| &workspace.panels)
            .filter(|panel| panel.kind == TERMINAL)
            .filter_map(|panel| mozaic_reactor::query(&panel.panel, &CurrentSession {}).ok()?)
            .flat_map(|session| session.options);
        Ok(Answer::Now(SessionOptionsReply::Ok {
            value: offered_options(options),
        }))
    }

    fn claudes(&mut self, event: Event<Claudes>) -> Result<Answer<ClaudesReply>, String> {
        if !event.payload.args.is_empty() {
            let value = "mozaic claudes takes no arguments".to_owned();
            return Ok(Answer::Now(ClaudesReply::Err { value }));
        }
        let held = holding_up().map(|held| printed(&held));
        Ok(Answer::Now(WitResult::from(held)))
    }

    fn provider_choices(
        &mut self,
        _event: Event<ProviderChoices>,
    ) -> Result<Answer<ProviderChoicesReply>, String> {
        let current = mozaic_reactor::query(PROVIDERS, &CurrentProvider {})?;
        let offered = mozaic_reactor::query(PROVIDERS, &Providers {})?;
        let statuses = mozaic_reactor::query(PROVIDERS, &ProviderStatuses {})?;
        Ok(Answer::Now(ProviderChoicesReply::Ok {
            value: provider_choices(current.as_ref(), &offered, &statuses),
        }))
    }

    fn recent_prompts(
        &mut self,
        event: Event<RecentPrompts>,
    ) -> Result<Answer<RecentPromptsReply>, String> {
        let stream = &event.stream;
        let prompts = mozaic_reactor::query(stream, &Prompts {})?;
        let cwd = mozaic_reactor::query(stream, &mozaic_terminal::CurrentSession {})?
            .map(|session| session.cwd);
        let entries = cwd.map_or_else(Vec::new, |cwd| {
            again(prompts.iter().map(String::as_str), &cwd)
        });
        Ok(Answer::Now(RecentPromptsReply::Ok { value: entries }))
    }

    fn command_menu(
        &mut self,
        event: Event<CommandMenu>,
    ) -> Result<Answer<CommandMenuReply>, String> {
        let ask = Sent {
            request: "ask-about-command".to_owned(),
            payload: serde_json::json!({ "command": event.payload.id }).to_string(),
        };
        let entry = Entry {
            label: format!("Ask {}: {}", self.name(UNNAMED), quick_question()),
            description: None,
            current: false,
            does: Does::Request(ask),
            fold: None,
            shortcut: None,
        };
        Ok(Answer::Now(CommandMenuReply::Ok { value: vec![entry] }))
    }

    fn ask_about_command(
        &mut self,
        event: Event<AskAboutCommand>,
    ) -> Result<Answer<AskAboutCommandReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if self.closed(&stream) {
            return Ok(Answer::Now(AskAboutCommandReply::Err {
                value: CLOSED_TERMINAL.to_owned(),
            }));
        }
        let asked = payload
            .command
            .parse()
            .map_err(|_| format!("`{}` isn't a command id", payload.command))
            .and_then(|block| mozaic_reactor::query(&stream, &FindBlock { block: U64(block) }))
            .and_then(|found| found.ok_or_else(|| GONE.to_owned()))
            .and_then(|block| {
                let attachment = attached(
                    ASKED_ABOUT,
                    block.command,
                    block.exit_code,
                    block.dropped,
                    &block.pages,
                )?;
                self.prompting(
                    &stream,
                    id,
                    quick_question(),
                    block.cwd,
                    Some(attachment),
                    Vec::new(),
                )
            })
            .map(|(decision, _)| decision);
        Ok(Answer::Now(match asked {
            Ok(value) => AskAboutCommandReply::Ok { value },
            Err(value) => AskAboutCommandReply::Err { value },
        }))
    }

    fn prompt(&mut self, event: Event<Prompt>) -> Result<Answer<PromptReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if skills::is_send_to(&payload.text) {
            let opened = self.open_card(None, stream).map(|()| Prompted::Started);
            return Ok(Answer::Now(WitResult::from(opened)));
        }
        if self.closed(&stream) {
            return Ok(Answer::Now(PromptReply::Err {
                value: CLOSED_TERMINAL.to_owned(),
            }));
        }
        if self.getting_ready(&stream) {
            self.hold(stream, id, payload, false);
            return Ok(Answer::Later(HOLD_WITHIN));
        }
        let decided = self
            .prompting(
                &stream,
                id,
                payload.text,
                payload.cwd,
                payload.attachment,
                payload.excerpts,
            )
            .map(|(decision, _)| decision);
        Ok(Answer::Now(WitResult::from(decided)))
    }

    fn prompt_in_new_claude(
        &mut self,
        event: Event<PromptInNewClaude>,
    ) -> Result<Answer<PromptInNewClaudeReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let started = if starts_claude_when_none() {
            let wanted = Waiting::new(
                &stream,
                payload.text,
                payload.cwd,
                payload.attachment,
                payload.excerpts,
            );
            self.start_claude(&stream, &id, wanted)
        } else {
            Err(NO_TERMINAL.to_owned())
        };
        Ok(Answer::Now(WitResult::from(started)))
    }

    fn claude_opened(
        &mut self,
        event: Event<ClaudeOpened>,
    ) -> Result<Answer<ClaudeOpenedReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let sent = self
            .starting
            .take(&payload.ticket)
            .ok_or_else(|| "Nothing is waiting to be sent to this Claude".to_owned())
            .and_then(|waiting| {
                let cwd = terminal_cwd(&stream).unwrap_or(waiting.cwd);
                self.prompting(
                    &stream,
                    id,
                    waiting.text,
                    cwd,
                    waiting.attachment,
                    waiting.excerpts,
                )
            })
            .map(|_| ());
        Ok(Answer::Now(WitResult::from(sent)))
    }

    fn cancel(&mut self, event: Event<Cancel>) -> Result<Answer<CancelReply>, String> {
        let reply = match (
            self.existing(&event.stream),
            self.running_subagent(&event.stream),
        ) {
            (Err(_), Some((entry, session_id))) => entry.send(Command::StopSubagent(session_id)),
            (existing, _) => existing.and_then(|entry| entry.send(Command::Cancel)),
        };
        Ok(Answer::Now(match reply {
            Ok(()) => CancelReply::Ok { value: () },
            Err(value) => CancelReply::Err { value },
        }))
    }

    fn pause(&mut self, event: Event<Pause>) -> Result<Answer<PauseReply>, String> {
        let sent = self
            .existing(&event.stream)
            .and_then(|entry| entry.send(Command::Pause));
        Ok(Answer::Now(WitResult::from(sent)))
    }

    fn resume(&mut self, event: Event<Resume>) -> Result<Answer<ResumeReply>, String> {
        let sent = self
            .existing(&event.stream)
            .and_then(|entry| entry.send(Command::Resume));
        Ok(Answer::Now(WitResult::from(sent)))
    }

    fn pause_all(&mut self, _event: Event<PauseAll>) -> Result<Answer<PauseAllReply>, String> {
        let paused = self.each_alive(|_, entry| {
            entry.shared.borrow().running && entry.send(Command::Pause).is_ok()
        });
        Ok(Answer::Now(PauseAllReply::Ok { value: paused }))
    }

    fn resume_all(&mut self, _event: Event<ResumeAll>) -> Result<Answer<ResumeAllReply>, String> {
        let resumed = self
            .each_alive(|stream, entry| is_paused(stream) && entry.send(Command::Resume).is_ok());
        Ok(Answer::Now(ResumeAllReply::Ok { value: resumed }))
    }

    fn carry_on_now(
        &mut self,
        event: Event<CarryOnNow>,
    ) -> Result<Answer<CarryOnNowReply>, String> {
        let reply = self.carrying_on(&event.stream, event.payload.turn);
        Ok(Answer::Now(WitResult::from(reply)))
    }

    fn cancel_carry_on(
        &mut self,
        event: Event<CancelCarryOn>,
    ) -> Result<Answer<CancelCarryOnReply>, String> {
        let cancelled = CarryOnCancelled {
            turn: event.payload.turn,
        };
        let reply = mozaic_reactor::emit(&event.stream, &cancelled, Some(&event.id));
        Ok(Answer::Now(WitResult::from(reply)))
    }

    fn start_fresh(&mut self, event: Event<StartFresh>) -> Result<Answer<StartFreshReply>, String> {
        let reply = self.starting_fresh(&event.stream, event.payload.turn, &event.id);
        Ok(Answer::Now(WitResult::from(reply)))
    }

    fn resolve_path(
        &mut self,
        event: Event<ResolvePath>,
    ) -> Result<Answer<ResolvePathReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        mozaic_reactor::spawn(async move {
            let ResolvePath { text, folder, turn } = payload;
            let found = looking::find(&stream, &text, &folder, turn, &home()).await;
            if let Err(reason) = mozaic_reactor::reply::<ResolvePath>(&id, &WitResult::from(found))
            {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(looking::WITHIN))
    }

    fn skill_menu(&mut self, event: Event<SkillMenu>) -> Result<Answer<SkillMenuReply>, String> {
        let SkillMenu { text, cwd } = event.payload;
        let mut commands = mozaic_reactor::query(&event.stream, &OfferedCommands {})?;
        commands.extend(skills::own());
        let home = PathBuf::from(home());
        let exists = |path: &Path| path.exists();
        let places = Places {
            project: skills::project_root(Path::new(&cwd), &home, &exists),
            home: &home,
        };
        let value = skills::menu(&commands, &text, &places, &exists);
        Ok(Answer::Now(SkillMenuReply::Ok { value }))
    }

    fn tool_text(&mut self, event: Event<ToolText>) -> Result<Answer<ToolTextReply>, String> {
        let ToolText { text, part } = event.payload;
        let read = mozaic_reactor::content::read(&text)
            .map_err(|_| "This was cleared from storage.".to_owned())
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|error| error.to_string()));
        Ok(Answer::Now(match read {
            Ok(stored) => ToolTextReply::Ok {
                value: tool_text(&stored, part),
            },
            Err(value) => ToolTextReply::Err { value },
        }))
    }

    fn subagent_text(
        &mut self,
        event: Event<SubagentText>,
    ) -> Result<Answer<SubagentTextReply>, String> {
        let SubagentText { strm, part } = event.payload;
        let said = match part {
            SubagentPart::Tools => None,
            SubagentPart::Prompt | SubagentPart::Reply => {
                mozaic_reactor::query(&strm, &LatestSaid {})?
            }
        };
        let tools = match part {
            SubagentPart::Tools => mozaic_reactor::query(&strm, &ToolLines { count: TOOL_LINES })?,
            SubagentPart::Prompt | SubagentPart::Reply => Vec::new(),
        };
        Ok(Answer::Now(SubagentTextReply::Ok {
            value: subagent_said(said.as_ref(), &tools, part),
        }))
    }

    fn attach(&mut self, event: Event<Attach>) -> Result<Answer<AttachReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let attached = self
            .stored(&payload.selection)
            .and_then(|excerpt| attach_to(&stream, excerpt, &id));
        Ok(Answer::Now(WitResult::from(attached)))
    }

    fn attach_picture(
        &mut self,
        event: Event<AttachPicture>,
    ) -> Result<Answer<AttachPictureReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let attached = self
            .pictures_allowed(&stream)
            .and_then(|()| kept_picture(&payload.path, payload.name.as_deref()))
            .and_then(|picture| attach_picture_to(&stream, picture, &id));
        Ok(Answer::Now(WitResult::from(attached)))
    }

    fn attach_capture(
        &mut self,
        event: Event<AttachCapture>,
    ) -> Result<Answer<AttachCaptureReply>, String> {
        let selection = event.payload.selection;
        let taken = self.capture(&event.id, &selection);
        Ok(Answer::Now(WitResult::from(taken)))
    }

    fn detach(&mut self, event: Event<Detach>) -> Result<Answer<DetachReply>, String> {
        let detached = ExcerptDetached {
            key: event.payload.key,
        };
        let sent = mozaic_reactor::emit(&event.stream, &detached, Some(&event.id));
        Ok(Answer::Now(WitResult::from(sent)))
    }

    fn note_opened(&mut self, event: Event<NoteOpened>) -> Result<Answer<NoteOpenedReply>, String> {
        let opened = PanelOpened {
            panel: event.payload.panel,
        };
        let sent = mozaic_reactor::emit(&event.stream, &opened, Some(&event.id));
        Ok(Answer::Now(WitResult::from(sent)))
    }

    fn clear_opened(
        &mut self,
        event: Event<ClearOpened>,
    ) -> Result<Answer<ClearOpenedReply>, String> {
        let seen = OpenedSeen {
            panels: event.payload.panels,
        };
        let sent = mozaic_reactor::emit(&event.stream, &seen, Some(&event.id));
        Ok(Answer::Now(WitResult::from(sent)))
    }

    fn tell_claude(&mut self, event: Event<TellClaude>) -> Result<Answer<TellClaudeReply>, String> {
        let told = self.tell::<TellClaude>(event.id, &event.payload.selection, event.payload.text);
        Ok(told.unwrap_or_else(|value| Answer::Now(WitResult::Err { value })))
    }

    fn ask_about(&mut self, event: Event<AskAbout>) -> Result<Answer<AskAboutReply>, String> {
        let asked = self.tell::<AskAbout>(event.id, &event.payload.selection, quick_question());
        Ok(asked.unwrap_or_else(|value| Answer::Now(WitResult::Err { value })))
    }

    fn add_to_prompt(
        &mut self,
        event: Event<AddToPrompt>,
    ) -> Result<Answer<AddToPromptReply>, String> {
        let added = self.add(&event.id, &event.payload.selection);
        Ok(Answer::Now(WitResult::from(added)))
    }

    fn copy_as_context(
        &mut self,
        event: Event<CopyAsContext>,
    ) -> Result<Answer<CopyAsContextReply>, String> {
        let selection = &event.payload.selection;
        let copy = match pointed_at(selection) {
            Pointed::Clicked(source) => Ok(looking_at(&source)),
            _ => self
                .shown(selection)
                .map(|(source, text)| copied(&selected(selection, source, None), &text)),
        };
        Ok(Answer::Now(WitResult::from(copy)))
    }

    fn send_to_about(
        &mut self,
        event: Event<SendToAbout>,
    ) -> Result<Answer<SendToAboutReply>, String> {
        let selection = event.payload.selection;
        let opened = match pointed_at(&selection) {
            Pointed::Nothing => Ok(None),
            _ => self.stored(&selection).map(Some),
        }
        .and_then(|excerpt| self.open_card(excerpt, selection.panel))
        .map(|()| String::new());
        Ok(Answer::Now(WitResult::from(opened)))
    }

    fn open_send_to(
        &mut self,
        event: Event<OpenSendTo>,
    ) -> Result<Answer<OpenSendToReply>, String> {
        let Some(here) = event.payload.here else {
            return Ok(Answer::Now(WitResult::Err {
                value: NO_TERMINAL.to_owned(),
            }));
        };
        let front = here.panels.iter().find(|panel| panel.front);
        let opened = match (front, here.workspace) {
            (Some(front), _) => {
                let selection = Selection {
                    panel: front.panel.clone(),
                    path: None,
                    first_line: None,
                    last_line: None,
                    text: String::new(),
                    url: None,
                    title: Some(front.title.clone()),
                    entry: None,
                    about: Some(front.kind.clone()),
                    key: None,
                    picture: None,
                };
                self.stored(&selection)
                    .and_then(|excerpt| self.open_card(Some(excerpt), front.panel.clone()))
            }
            (None, Some(workspace)) => self.open_card(None, workspace),
            (None, None) => Err(NO_TERMINAL.to_owned()),
        };
        Ok(Answer::Now(WitResult::from(opened)))
    }

    fn start_send_to(
        &mut self,
        event: Event<StartSendTo>,
    ) -> Result<Answer<StartSendToReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let opened = mozaic_reactor::query(WORKSPACES, &Workspaces {}).and_then(|workspaces| {
            let near = payload.near.as_deref();
            let from = near.and_then(|near| agents::terminal_among(&workspaces, near));
            let agents = agents::listed(&workspaces, near, &home(), &panel_names(), agent_details);
            let picked = agents::first_pickable(&agents, from.as_deref());
            let opened = SendOpened {
                excerpt: payload.excerpt,
                origin: from,
                agents,
                picked,
                starts_one: Some(starts_claude_when_none()),
            };
            mozaic_reactor::emit(&stream, &opened, Some(&id))
        });
        Ok(Answer::Now(WitResult::from(opened)))
    }

    fn pick_send_to(
        &mut self,
        event: Event<PickSendTo>,
    ) -> Result<Answer<PickSendToReply>, String> {
        let picked = event
            .payload
            .values
            .into_iter()
            .next()
            .map_or(Ok(()), |terminal| {
                mozaic_reactor::emit(&event.stream, &SendPicked { terminal }, Some(&event.id))
            });
        Ok(Answer::Now(WitResult::from(picked)))
    }

    fn send_to(&mut self, event: Event<SendTo>) -> Result<Answer<SendToReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let sent = self.messaging(&id, &stream, payload);
        Ok(Answer::Now(WitResult::from(sent)))
    }

    fn turn_finished(&mut self, event: Event<TurnFinished>) -> Result<(), String> {
        self.answering(
            &event.stream,
            event.payload.turn,
            event.ts,
            &event.id,
            false,
        )
    }

    fn turn_interrupted(&mut self, event: Event<TurnInterrupted>) -> Result<(), String> {
        self.answering(&event.stream, event.payload.turn, event.ts, &event.id, true)
    }

    fn send_from_card(
        &mut self,
        event: Event<SendFromCard>,
    ) -> Result<Answer<SendFromCardReply>, String> {
        let SendFromCard {
            to,
            excerpt,
            text,
            context,
        } = event.payload;
        let excerpts: Vec<Excerpt> = excerpt
            .into_iter()
            .filter(|_| !context.trim().is_empty())
            .collect();
        if to.is_empty() && starts_claude_when_none() {
            let done = SendDone {
                text: "Started a Claude beside this card".to_owned(),
            };
            let wanted = Waiting::new(&event.stream, text.clone(), home(), None, excerpts.clone());
            let started = agents::sendable(&text, &excerpts)
                .and_then(|()| self.start_claude(&event.stream, &event.id, wanted))
                .and_then(|value| {
                    mozaic_reactor::emit(&event.stream, &done, Some(&event.id))?;
                    Ok(Answer::Now(WitResult::Ok { value }))
                });
            return Ok(started.unwrap_or_else(|value| Answer::Now(WitResult::Err { value })));
        }
        let sent = agents::sendable(&text, &excerpts)
            .and_then(|()| agents_near(None))
            .and_then(|agents| agents::resolve(&agents, &to).cloned())
            .and_then(|target| {
                let handed = Handed {
                    text,
                    cwd: target.folder.clone(),
                    attachment: None,
                    excerpts,
                    pictures: Vec::new(),
                    from_agent: None,
                    waits: false,
                };
                let done = SendDone {
                    text: format!("Sent to {}", claude_in(&target.name)),
                };
                let handed_over =
                    self.hand_over::<SendFromCard>(event.id.clone(), &target, handed)?;
                mozaic_reactor::emit(&event.stream, &done, Some(&event.id))?;
                Ok(handed_over)
            });
        Ok(sent.unwrap_or_else(|value| Answer::Now(WitResult::Err { value })))
    }

    fn ask_in_thread(
        &mut self,
        event: Event<AskInThread>,
    ) -> Result<Answer<AskInThreadReply>, String> {
        let AskInThread { question, near, to } = event.payload;
        let asked = self.asking_in_thread(question, near.as_deref(), to.as_deref());
        Ok(Answer::Now(WitResult::from(asked)))
    }

    fn agents(&mut self, event: Event<Agents>) -> Result<Answer<AgentsReply>, String> {
        Ok(Answer::Now(WitResult::from(agents_near(Some(
            &event.stream,
        )))))
    }

    fn claude_target(
        &mut self,
        event: Event<ClaudeTarget>,
    ) -> Result<Answer<ClaudeTargetReply>, String> {
        Ok(Answer::Now(WitResult::from(
            self.target_item(&event.payload.panel),
        )))
    }

    fn thread_target(
        &mut self,
        event: Event<ThreadTarget>,
    ) -> Result<Answer<ThreadTargetReply>, String> {
        let ThreadTarget { panel, everyone } = event.payload;
        Ok(Answer::Now(WitResult::from(
            self.thread_target_item(&panel, everyone),
        )))
    }

    fn link_terminal(
        &mut self,
        event: Event<LinkTerminal>,
    ) -> Result<Answer<LinkTerminalReply>, String> {
        let Event { id, payload, .. } = event;
        mozaic_reactor::spawn(async move {
            let linked = LinkPanel {
                panel: payload.panel,
                terminal: payload.terminal,
            };
            let done = match mozaic_reactor::request(WORKSPACES, &linked).await {
                Ok(reply) => reply,
                Err(reason) => WitResult::Err { value: reason },
            };
            if let Err(reason) = mozaic_reactor::reply::<LinkTerminal>(&id, &done) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(SET_WITHIN))
    }

    fn set_option(&mut self, event: Event<SetOption>) -> Result<Answer<SetOptionReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let sent = self.existing(&stream).and_then(|entry| {
            entry.send(Command::SetOption {
                request: id,
                id: payload.id,
                value: payload.value,
            })
        });
        Ok(match sent {
            Ok(()) => Answer::Later(SET_WITHIN),
            Err(value) => Answer::Now(SetOptionReply::Err { value }),
        })
    }

    fn answer_ask(&mut self, event: Event<AnswerAsk>) -> Result<Answer<AnswerAskReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let reply = self.existing(&stream).and_then(|entry| {
            let known = {
                let shared = entry.shared.borrow();
                shared.asks.get(&payload.ask).map(|options| {
                    payload
                        .chosen
                        .as_ref()
                        .is_none_or(|chosen| options.contains(chosen))
                })
            };
            match known {
                None => Err(format!("`{}` isn't waiting for an answer", payload.ask)),
                Some(false) => Err(format!(
                    "`{}` has no option `{}`",
                    payload.ask,
                    payload.chosen.unwrap_or_default()
                )),
                Some(true) => entry.send(Command::Answer {
                    request: id,
                    ask: payload.ask,
                    chosen: payload.chosen,
                }),
            }
        });
        Ok(Answer::Now(match reply {
            Ok(()) => AnswerAskReply::Ok { value: () },
            Err(value) => AnswerAskReply::Err { value },
        }))
    }

    fn asks_first(&mut self, event: Event<AsksFirst>) -> Result<Answer<AsksFirstReply>, String> {
        let AsksFirst { levels, untrusted } = event.payload;
        Ok(Answer::Now(AsksFirstReply::Ok {
            value: auto::why(settings().auto_mode, &levels, untrusted),
        }))
    }

    fn note_reads(&mut self, event: Event<NoteReads>) -> Result<Answer<NoteReadsReply>, String> {
        let noted = ReadsNoted {
            notes: event.payload.notes,
        };
        Ok(Answer::Now(
            match mozaic_reactor::emit(&event.stream, &noted, Some(&event.id)) {
                Ok(_) => NoteReadsReply::Ok { value: () },
                Err(value) => NoteReadsReply::Err { value },
            },
        ))
    }

    fn ask_to_send(&mut self, event: Event<AskToSend>) -> Result<Answer<AskToSendReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let ticket = format!("send-{id}");
        let wanted = Wanted::Send {
            says: payload.says,
            parts: payload.parts,
        };
        Ok(Answer::Now(
            match self
                .existing(&stream)
                .and_then(|entry| held_for(entry, &ticket, payload.call, wanted))
            {
                Ok(()) => AskToSendReply::Ok { value: ticket },
                Err(value) => AskToSendReply::Err { value },
            },
        ))
    }

    fn ask_to_change(
        &mut self,
        event: Event<AskToChange>,
    ) -> Result<Answer<AskToChangeReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let ticket = format!("change-{id}");
        let wanted = Wanted::Changes {
            changes: payload.changes,
            script: payload.script,
            read: payload.read,
            engine: payload.engine,
        };
        Ok(Answer::Now(
            match self
                .existing(&stream)
                .and_then(|entry| held_for(entry, &ticket, payload.call, wanted))
            {
                Ok(()) => AskToChangeReply::Ok { value: ticket },
                Err(value) => AskToChangeReply::Err { value },
            },
        ))
    }

    fn ask_to_save(&mut self, event: Event<AskToSave>) -> Result<Answer<AskToSaveReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let ticket = format!("save-{id}");
        let saved = mozaic_reactor::query(PACKAGE, &SavedScripts {})?;
        let held = saving::offered("", payload.script, &saved).and_then(|offer| {
            let wanted = Wanted::Save(Box::new(offer));
            self.existing(&stream)
                .and_then(|entry| held_for(entry, &ticket, payload.call, wanted))
        });
        Ok(Answer::Now(match held {
            Ok(()) => AskToSaveReply::Ok { value: ticket },
            Err(value) => AskToSaveReply::Err { value },
        }))
    }

    fn remove_script(
        &mut self,
        event: Event<RemoveScript>,
    ) -> Result<Answer<RemoveScriptReply>, String> {
        let name = event.payload.name;
        let saved = mozaic_reactor::query(PACKAGE, &SavedScripts {})?;
        if !saved.iter().any(|approved| approved.script.name == name) {
            return Ok(Answer::Now(RemoveScriptReply::Err {
                value: format!("there's no saved script called {name}"),
            }));
        }
        let removed = ScriptRemoved { name };
        Ok(Answer::Now(
            match mozaic_reactor::emit(PACKAGE, &removed, Some(&event.id)) {
                Ok(_) => {
                    shelf::show();
                    RemoveScriptReply::Ok { value: () }
                }
                Err(value) => RemoveScriptReply::Err { value },
            },
        ))
    }

    fn note_ran(&mut self, event: Event<NoteRan>) -> Result<Answer<NoteRanReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let reply = self.existing(&stream).and_then(|entry| {
            let Some(held) = entry.shared.borrow_mut().going.remove(&payload.ticket) else {
                return Err("Mozaic isn't holding that list any more".to_owned());
            };
            if held.asked && payload.why.is_none() {
                return Ok(());
            }
            let ran = ChangesRan {
                turn: held.turn,
                by: held.by,
                changes: held.changes,
                made: payload.made,
                why: payload.why.map(|why| why.chars().take(WHY).collect()),
                engine: held.engine,
            };
            mozaic_reactor::emit(&stream, &ran, Some(&id)).map(drop)
        });
        Ok(Answer::Now(match reply {
            Ok(()) => NoteRanReply::Ok { value: () },
            Err(value) => NoteRanReply::Err { value },
        }))
    }

    fn send_verdict(
        &mut self,
        event: Event<SendVerdict>,
    ) -> Result<Answer<SendVerdictReply>, String> {
        let ticket = event.payload.ticket;
        let reply = self.existing(&event.stream).and_then(|entry| {
            let held = entry.shared.borrow().sends.get(&ticket).cloned();
            let (state, said) = match held {
                None => return Err("Mozaic isn't holding that call any more".to_owned()),
                Some(Outbound::Unseen { .. }) => {
                    entry.send(Command::Outbound(ticket.clone()))?;
                    (SendState::Waiting, None)
                }
                Some(Outbound::Asked(_)) => (SendState::Waiting, None),
                Some(Outbound::Go) => (SendState::Go, None),
                Some(Outbound::Refused(why)) => (SendState::Refused, Some(why)),
            };
            if state != SendState::Waiting {
                entry.shared.borrow_mut().sends.remove(&ticket);
            }
            if state == SendState::Refused {
                entry.shared.borrow_mut().going.remove(&ticket);
                entry.shared.borrow_mut().saving.remove(&ticket);
            }
            Ok(Verdict { state, said })
        });
        Ok(Answer::Now(match reply {
            Ok(value) => SendVerdictReply::Ok { value },
            Err(value) => SendVerdictReply::Err { value },
        }))
    }

    fn drop_send(&mut self, event: Event<DropSend>) -> Result<Answer<DropSendReply>, String> {
        let ticket = event.payload.ticket;
        let reply = self.existing(&event.stream).and_then(|entry| {
            entry.shared.borrow_mut().going.remove(&ticket);
            entry.shared.borrow_mut().saving.remove(&ticket);
            let held = entry.shared.borrow_mut().sends.remove(&ticket);
            match held {
                Some(Outbound::Asked(ask)) => entry.send(Command::Withdrawn(ask)),
                _ => Ok(()),
            }
        });
        Ok(Answer::Now(match reply {
            Ok(()) => DropSendReply::Ok { value: () },
            Err(value) => DropSendReply::Err { value },
        }))
    }

    fn ask_later(&mut self, event: Event<AskLater>) -> Result<Answer<AskLaterReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let sent = parked_question(
            payload.header,
            payload.question,
            payload.multi_select,
            payload.options,
        )
        .and_then(|question| self.parking(&stream, id, vec![question], false));
        Ok(match sent {
            Ok(()) => Answer::Later(SET_WITHIN),
            Err(value) => Answer::Now(AskLaterReply::Err { value }),
        })
    }

    fn ask_later_all(
        &mut self,
        event: Event<AskLaterAll>,
    ) -> Result<Answer<AskLaterAllReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let sent = parked_questions(payload.questions)
            .and_then(|questions| self.parking(&stream, id, questions, true));
        Ok(match sent {
            Ok(()) => Answer::Later(SET_WITHIN),
            Err(value) => Answer::Now(AskLaterAllReply::Err { value }),
        })
    }

    fn send_answers(
        &mut self,
        event: Event<SendAnswers>,
    ) -> Result<Answer<SendAnswersReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let reply = self.sending_answers(&stream, &id, &payload.question);
        Ok(Answer::Now(WitResult::from(reply)))
    }

    fn answer_question(
        &mut self,
        event: Event<AnswerQuestion>,
    ) -> Result<Answer<AnswerQuestionReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Some(asked) = self.open_parked(&stream, &payload.question) {
            let change = ChangeAnswer {
                question: payload.question,
                picked: payload.picked,
                other: payload.other,
            };
            let reply = self.answering_parked(&stream, &id, &asked, change, payload.skip);
            return Ok(Answer::Now(WitResult::from(reply)));
        }
        let reply = self.existing(&stream).and_then(|entry| {
            let question = entry
                .shared
                .borrow()
                .questions
                .get(&payload.question)
                .cloned()
                .ok_or_else(|| format!("`{}` isn't waiting for an answer", payload.question))?;
            let answer = replied(&question, payload.picked, &payload.other, payload.skip)?;
            entry.send(Command::AnswerQuestion {
                request: id,
                question: payload.question,
                answer,
            })
        });
        Ok(Answer::Now(WitResult::from(reply)))
    }

    fn change_answer(
        &mut self,
        event: Event<ChangeAnswer>,
    ) -> Result<Answer<ChangeAnswerReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        Ok(Answer::Now(WitResult::from(
            self.changing(&stream, id, payload),
        )))
    }
}

fn holding_up() -> Result<Vec<Holding>, String> {
    let workspaces = mozaic_reactor::query(WORKSPACES, &mozaic_workspace::Workspaces {})?;
    let terminals = workspaces.into_iter().flat_map(|workspace| {
        let name = workspace.name;
        workspace
            .panels
            .into_iter()
            .filter(|panel| panel.kind == TERMINAL)
            .map(move |panel| (name.clone(), panel.panel))
    });
    Ok(terminals
        .filter_map(|(name, terminal)| {
            let standing = match mozaic_reactor::query(&terminal, &WouldCutOff {}) {
                Ok(Some(work)) => Standing::Holding(work),
                Ok(None) => return None,
                Err(error) => Standing::Unreadable(error),
            };
            Some(Holding {
                place: format!("{name} · {}", terminal_name(&terminal)),
                standing,
            })
        })
        .collect())
}

impl Restarted for Agent {
    fn restarted(&mut self, reason: &str) -> Result<(), String> {
        self.account();
        shelf::show();
        let Ok(workspaces) = mozaic_reactor::query(WORKSPACES, &mozaic_workspace::Workspaces {})
        else {
            return Ok(());
        };
        let terminals: Vec<String> = workspaces
            .into_iter()
            .flat_map(|workspace| workspace.panels)
            .filter(|panel| panel.kind == TERMINAL)
            .map(|panel| panel.panel)
            .collect();
        for terminal in terminals {
            self.resume(&terminal, reason);
            self.rewatch(&terminal);
        }
        Ok(())
    }
}
