use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::rc::Rc;
use std::time::Instant;

use crate::attaching;
use crate::auto;
use crate::changes::{self, CHANGING_ASK};
use crate::looking;
use crate::mozaic_agent::{
    ActionLevel, AnswerMoved, Ask, AskLater, AskLaterAll, AskLaterAllReply, AskLaterReply,
    AskOption, AskedQuestion, Attachment, CarryOnPlanned, CarryOnSent, CarryingOn, ChangeList,
    ChangesAsked, CommandsOffered, ConfigSet, ContentRef, CurrentSession, Excerpt, FileChange,
    LatestSaid, LeftBehind, ListedChange, MessageReceived, ModeChanged, OptionsChanged, Outgoing,
    PACKAGE, PauseEnded, PauseLeft, PauseNoted, PauseStarted, PauseWhy, Paused, PausedHelper,
    PermissionAnswered, PermissionAsked, Picture, PicturesSent, PlanEntry, PlanUpdated,
    PromptQueued, Prompted, Provider, Question, QuestionAnswer, QuestionAnswered, QuestionAsked,
    QuestionParked, QueuedPrompts, ReadsNoted, SaveAsked, SaveOffer, SavedScripts, ScriptEngine,
    ScriptSaved, SendAsked, SentPart, Session as Logged, SessionEnded, SessionFailed, SessionLost,
    SessionMeta, SessionRead, SessionReads, SessionRestarted, SessionStarted, SessionTaint,
    SessionTitled, SetOption, SetOptionReply, Steered, SubagentBegan, SubagentChanged,
    SubagentCost, SubagentProgressed, SubagentStarted, SubagentState, Subagents, TextAdded,
    TextStreamed, ThoughtHeard, ToolCall, ToolCalled, ToolUpdated, TurnFinished, TurnInterrupted,
    TurnOpened, TurnStarted, TurnStatus, UsageChanged,
};
use crate::names::titled;
use crate::pause::told::{self as pause, Helper};
use crate::places::{Place, gathered, opened_when_finished, places_in};
use crate::saving::{self, SAVING_ASK};
use crate::shelf;
use crate::skills::offered;
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::util::MatchDispatch;
use agent_client_protocol::v1::schema::{
    CancelNotification, ClientCapabilities, ContentBlock, CreateElicitationRequest,
    CreateElicitationResponse, ElicitationAcceptAction, ElicitationAction, ElicitationCapabilities,
    ElicitationContentValue, ElicitationFormCapabilities, EnvVariable, ImageContent,
    InitializeRequest, McpServer, McpServerStdio, NewSessionRequest, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, ResumeSessionRequest,
    SelectedPermissionOutcome, SessionId, SessionNotification, SetSessionModeRequest,
    SubagentCapabilities,
};
use agent_client_protocol::v1::{ActiveSession, SessionMessage, SessionSetup};
use agent_client_protocol::{
    Agent, Client, ConnectionTo, Dispatch, HandleDispatchFrom, Handled, Lines, Responder,
    UntypedMessage,
};
use futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures::channel::oneshot;
use futures::future::{self, Either};
use futures::{FutureExt, StreamExt, pin_mut, select_biased};
use mozaic_attention::{Clear, RaiseAs};
use mozaic_containers::{AdapterCommand, RunAdapter};
use mozaic_file::{OpenAt, Show};
use mozaic_reactor::Process;
use mozaic_wit_json::{Fact, U64, WitResult};
use serde::Serialize;
use serde_json::{Value, json};

use crate::account::{Account, now};
use crate::answers;
use crate::container;
use crate::limits::{RATE_LIMIT, readings, refusal};
use crate::network;
use crate::reactor::{
    Command, Outbound, Phase, Running, Sender, Shared, Wanted, add_asks_to_queue, announce_after,
    answers_folder, auto_mode, carry_on, carry_on_after, clear_if_showing, clear_signal, home,
    inside_containers, long_answers_in_panels, mozaic_tools, name_opened_panels, open_excerpts,
    quiet_reads, say, when_shell_moves,
};
use crate::restart::cut_off_reason;
use crate::sends;
use crate::taint::{self, SENDING_ASK};
use crate::tools::{ACTS, Daemon, Habits, READS, agent_env, quiet_tools, server_env};
use crate::turn::{
    Change, Ended, Field, LaterCalls, Murmur, Output, Pending, Run, accepted, allowing, approval,
    asked_questions, changes, changes_approval, config_options, context_note, explain, failed_key,
    finished, gathers, given, last_tool, locations, meta_at, own_tool_title, parked_signal,
    patched, plan_entries, previewed, question_signal, ran_in_terminal, remembered, reported,
    restored, resumed_mode, resumes, said_text, saving_approval, sending_title, session_meta,
    setting, signal_key, start_mode, steerable, steered_text, steering, subagent_doing,
    subagent_kind, subagent_title, takes_pictures, text, turn_failed, usage, with_attachment,
    with_excerpts, with_note,
};

enum Asker {
    Claude(Responder<RequestPermissionResponse>),
    Mozaic(String),
}

struct OpenCard {
    ask: String,
    tool: String,
    turn: u32,
    pages: usize,
}

const SEND: &str = "send";
const KEPT: &str = "dont";
const SIGHTINGS: u8 = 6;
const PLANNING: &str = "plan";
const START_MS: u32 = 30_000;
const PARKED: &str = "Your question is with the person and you can carry on. Their answer arrives later as a message beginning \"My answer to\", or \"skipped\" if they dismiss it.";
const PARKED_TOGETHER: &str = "Your questions are with the person and you can carry on. Their answers arrive later as one message beginning \"My answers to\", with \"skipped\" for any they leave out.";
const PARKED_JOINED: &str = "Your question joined the one already with the person and you can carry on. Their answers arrive later as one message beginning \"My answers to\", with \"skipped\" for any they leave out.";
const AUTO_RETRY_MS: u32 = 1_000;
const TERMINAL_RUN: &str = "terminal_run";
const ATTENTION: &str = mozaic_attention::PACKAGE;
const FLUSH_MS: u32 = 200;
const IDLE_MS: u32 = 3000;
const TOOL_INPUT: &str = "tool-input";
const TOOL_OUTPUT: &str = "tool-output";
const TOOL_IMAGE: &str = "tool-image";
const TOOL_DIFF: &str = "tool-diff";
const SUBAGENT: &str = "subagent";
const PROGRESS_MS: u32 = 1_000;
const CHECK_WAIT_MS: u32 = 2_000;
const CUT_OFF: &str = "its agent session stopped before the turn finished";
const PARENT_ENDED: &str = "its parent's turn ended first";
const LAUNCHED: &str = ":reply";

type Acp<T> = Result<T, agent_client_protocol::Error>;

pub fn start(
    stream: &str,
    provider: Provider,
    shared: Rc<RefCell<Shared>>,
    commands: UnboundedReceiver<Command>,
    before: Option<oneshot::Receiver<()>>,
    account: Account,
    checked: Option<oneshot::Receiver<Provider>>,
) {
    shared.borrow_mut().phase = Phase::Starting;
    mozaic_reactor::spawn(run(
        stream.to_owned(),
        provider,
        shared,
        commands,
        before,
        account,
        checked,
    ));
}

async fn newest(provider: Provider, checked: Option<oneshot::Receiver<Provider>>) -> Provider {
    let Some(checked) = checked else {
        return provider;
    };
    let wait = mozaic_reactor::sleep(CHECK_WAIT_MS);
    pin_mut!(wait);
    match future::select(checked, wait).await {
        Either::Left((Ok(answered), _)) => answered,
        _ => provider,
    }
}
struct Written {
    changes: Vec<ListedChange>,
    script: String,
    read: Vec<String>,
    engine: Option<ScriptEngine>,
}

fn log<F: Fact>(stream: &str, fact: &F, caused_by: Option<&str>) {
    if let Err(reason) = mozaic_reactor::emit(stream, fact, caused_by) {
        eprintln!("couldn't log a `{}`: {reason}", F::TYPE);
    }
}

fn wire(value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap_or_default()
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn put(kind: &str, value: &Value) -> Option<ContentRef> {
    let value = given(value)?;
    keep(kind, &serde_json::to_vec(value).ok()?)
}

fn has_diff(content: &Value) -> bool {
    content
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["type"] == "diff"))
}

fn file_changes(content: &Value) -> Vec<FileChange> {
    kept(changes(content))
}

fn kept(changes: Vec<Change>) -> Vec<FileChange> {
    changes
        .into_iter()
        .filter_map(|change| {
            Some(FileChange {
                patch: keep(TOOL_DIFF, change.patch.as_bytes())?,
                path: change.path,
                added: change.added,
                removed: change.removed,
                exact: change.exact,
            })
        })
        .collect()
}

fn keep(kind: &str, bytes: &[u8]) -> Option<ContentRef> {
    match mozaic_reactor::content::put(kind, bytes) {
        Ok(kept) => Some(kept),
        Err(reason) => {
            eprintln!("couldn't keep a tool's {kind}: {reason}");
            None
        }
    }
}

fn read(content: &ContentRef) -> Result<String, String> {
    mozaic_reactor::content::read(content).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

fn read_bytes(content: &ContentRef) -> Result<Vec<u8>, String> {
    mozaic_reactor::content::read(content)
}

fn readable(pictures: &[Picture]) -> Vec<(&Picture, Vec<u8>)> {
    pictures
        .iter()
        .filter_map(|picture| match read_bytes(&picture.image) {
            Ok(bytes) => Some((picture, bytes)),
            Err(reason) => {
                eprintln!("couldn't read {} to send it: {reason}", picture.name);
                None
            }
        })
        .collect()
}

fn prompt_blocks(text: String, pictures: &[Picture]) -> Vec<ContentBlock> {
    std::iter::once(ContentBlock::from(text))
        .chain(readable(pictures).into_iter().map(|(picture, bytes)| {
            ContentBlock::Image(ImageContent::new(
                attaching::encoded(&bytes),
                picture.mime.clone(),
            ))
        }))
        .collect()
}

fn steering_blocks(text: String, pictures: &[Picture]) -> Vec<Value> {
    std::iter::once(json!({"type": "text", "text": text}))
        .chain(
            readable(pictures)
                .into_iter()
                .map(|(picture, bytes)| attaching::image_block(&picture.mime, &bytes)),
        )
        .collect()
}

fn interrupt_running(stream: &str, cut: &str) -> u32 {
    let last = mozaic_reactor::query(stream, &LatestSaid {}).ok().flatten();
    if let Some(turn) = &last {
        let running = turn.status == TurnStatus::Running;
        if running {
            let interrupted = TurnInterrupted {
                turn: turn.turn,
                reason: cut.to_owned(),
            };
            log(stream, &interrupted, None);
        }
        for subagent in mozaic_reactor::query(stream, &Subagents {}).unwrap_or_default() {
            if running || working(subagent.state) {
                interrupt_running(&subagent.strm, cut);
            }
        }
    }
    last.map_or(1, |turn| turn.turn + 1)
}

fn close_previous(stream: &str, cut: &str) -> (u32, Option<Logged>) {
    let next = interrupt_running(stream, cut);
    let open = mozaic_reactor::query(stream, &CurrentSession {})
        .ok()
        .flatten()
        .filter(|session| session.ended.is_none());
    (next, open)
}

fn working(state: SubagentState) -> bool {
    matches!(state, SubagentState::Running | SubagentState::Waiting)
}

fn helping(stream: &str) -> bool {
    mozaic_reactor::query(stream, &Subagents {})
        .unwrap_or_default()
        .iter()
        .any(|subagent| working(subagent.state))
}

async fn note_restart(stream: &str, reason: &str, account: &Account) {
    let last = mozaic_reactor::query(stream, &LatestSaid {}).ok().flatten();
    let Some(turn) = last.filter(|turn| turn.status == TurnStatus::Running || helping(stream))
    else {
        return;
    };
    let when = account.clock(now()).await;
    let restarted = SessionRestarted {
        turn: turn.turn,
        reason: reason.to_owned(),
        when,
    };
    log(stream, &restarted, None);
}

fn restored_queue(stream: &str, cwd: &str) -> VecDeque<Queued> {
    mozaic_reactor::query(stream, &QueuedPrompts {})
        .unwrap_or_default()
        .into_iter()
        .map(|text| Queued {
            request: None,
            text,
            cwd: cwd.to_owned(),
            attachment: None,
            excerpts: Vec::new(),
            pictures: Vec::new(),
            from_agent: None,
        })
        .collect()
}

fn session_of(message: &Dispatch) -> Option<String> {
    message
        .message()?
        .params()
        .get("sessionId")?
        .as_str()
        .map(ToOwned::to_owned)
}

struct Sessions(UnboundedSender<Dispatch>);

impl HandleDispatchFrom<Agent> for Sessions {
    async fn handle_dispatch_from(
        &mut self,
        message: Dispatch,
        _connection: ConnectionTo<Agent>,
    ) -> Result<Handled<Dispatch>, agent_client_protocol::Error> {
        if session_of(&message).is_none() {
            return Ok(Handled::No {
                message,
                retry: false,
            });
        }
        match self.0.unbounded_send(message) {
            Ok(()) => Ok(Handled::Yes),
            Err(unsent) => Ok(Handled::No {
                message: unsent.into_inner(),
                retry: false,
            }),
        }
    }

    fn describe_chain(&self) -> impl std::fmt::Debug {
        "every session's messages, the agent's and its subagents'"
    }
}

async fn run(
    stream: String,
    provider: Provider,
    shared: Rc<RefCell<Shared>>,
    mut commands: UnboundedReceiver<Command>,
    before: Option<oneshot::Receiver<()>>,
    account: Account,
    checked: Option<oneshot::Receiver<Provider>>,
) {
    if let Some(before) = before {
        before.await.unwrap_or(());
    }
    let provider = newest(provider, checked).await;
    let restart = shared.borrow_mut().restart.take();
    let cut = match &restart {
        Some(reason) => {
            note_restart(&stream, reason, &account).await;
            cut_off_reason(reason)
        }
        None => CUT_OFF.to_owned(),
    };
    let (next, open) = close_previous(&stream, &cut);
    if let Some(open) = &open {
        shared.borrow_mut().cwd.clone_from(&open.cwd);
    }
    let cwd = shared.borrow().cwd.clone();
    let restored = restored_queue(&stream, &cwd);
    let (command, inside) = match launch(&stream, &provider, &cwd).await {
        Ok(launched) => launched,
        Err(reason) => {
            let failed = SessionFailed {
                provider: provider.provider.clone(),
                fallback: provider.fallback,
                reason,
            };
            log(&stream, &failed, None);
            let phase = if provider.fallback {
                Phase::Ended
            } else {
                Phase::Failed { commands }
            };
            return settle(&shared, phase);
        }
    };
    let process = Process::start(&command);
    let (withdrawing, withdrawn) = mpsc::unbounded();
    let mut session = Session {
        stream: stream.clone(),
        process,
        provider: provider.clone(),
        shared: Rc::clone(&shared),
        steering: false,
        inside,
        last_cwd: cwd,
        next,
        current: None,
        queue: restored,
        restart: restart.is_some(),
        carry_at: None,
        holding: false,
        halt: None,
        auto_at: None,
        pending: Pending::default(),
        murmur: Murmur::default(),
        planned: Vec::new(),
        flush_at: None,
        idle_at: None,
        asks: HashMap::new(),
        read: SessionTaint::default(),
        read_session: String::new(),
        asked: 0,
        card: None,
        elicited: HashMap::new(),
        withdrawing,
        withdrawn,
        calls: Calls::default(),
        later: LaterCalls::default(),
        session_id: String::new(),
        children: HashMap::new(),
        unnamed: HashMap::new(),
        held: None,
        places: Vec::new(),
        progress_at: None,
        said_failed: false,
        keeps_failed: false,
        account,
    };
    let ended = {
        let conversation = session.converse(process, &mut commands, open);
        let deadline = deadline(&shared, &provider.provider);
        pin_mut!(conversation, deadline);
        match future::select(conversation, deadline).await {
            Either::Left((ended, _)) => ended,
            Either::Right((ended, _)) => ended,
        }
    };
    process.kill();
    let ended = match (ended, process.exit_code()) {
        (Err(_), Some(code)) => Err(stopped(code)),
        (ended, _) => ended,
    };
    let started = matches!(shared.borrow().phase, Phase::Ready { .. });
    let ending = shared.borrow_mut().ending.take();
    if let (Err(reason), None) = (&ended, &ending) {
        session.say_failed(reason);
    }
    let ending = ending.unwrap_or_else(|| "it ended".to_owned());
    session.interrupt(match &ended {
        Ok(()) => &ending,
        Err(reason) => reason,
    });
    let phase = match ended {
        Err(reason) if !started => {
            let failed = SessionFailed {
                provider: provider.provider.clone(),
                fallback: provider.fallback,
                reason,
            };
            log(&stream, &failed, None);
            if provider.fallback {
                Phase::Ended
            } else {
                Phase::Failed { commands }
            }
        }
        ended => {
            let reason = match ended {
                Ok(()) => ending,
                Err(reason) => reason,
            };
            log(&stream, &SessionEnded { reason }, None);
            Phase::Ended
        }
    };
    settle(&shared, phase);
}

fn settle(shared: &Rc<RefCell<Shared>>, phase: Phase) {
    let mut shared = shared.borrow_mut();
    shared.phase = phase;
    shared.running = false;
    shared.asks.clear();
    shared.sends.clear();
    shared.going.clear();
    shared.questions.clear();
    if let Some(gone) = shared.gone.take() {
        gone.send(()).unwrap_or(());
    }
}

async fn launch(
    stream: &str,
    provider: &Provider,
    cwd: &str,
) -> Result<(mozaic_reactor::Command, bool), String> {
    let given = provider
        .env
        .iter()
        .map(|variable| (variable.name.clone(), variable.value.clone()))
        .collect();
    let here = mozaic_reactor::Command {
        program: provider.program.clone(),
        args: provider.args.clone(),
        cwd: cwd.to_owned(),
        env: agent_env(own_daemon().as_ref(), given),
        terminal: Some(stream.to_owned()),
    };
    if !inside_containers() {
        return Ok((here, false));
    }
    let asked = match &provider.adapter {
        Some(adapter) => {
            let run = RunAdapter {
                adapter: mozaic_containers::Adapter {
                    npm: adapter.npm.clone(),
                    version: adapter.version.clone(),
                    entry: adapter.entry.clone(),
                },
                cwd: cwd.to_owned(),
            };
            mozaic_reactor::request(stream, &run).await
        }
        None => {
            let command = AdapterCommand {
                args: provider.args.clone(),
                version: provider.adapter_version.clone(),
                cwd: cwd.to_owned(),
            };
            mozaic_reactor::request(stream, &command).await
        }
    };
    match asked {
        Ok(WitResult::Ok { value: Some(run) }) => {
            let inside = mozaic_reactor::Command {
                program: run.program,
                args: run.args,
                cwd: cwd.to_owned(),
                env: Vec::new(),
                terminal: Some(stream.to_owned()),
            };
            Ok((inside, true))
        }
        Ok(WitResult::Err { value }) => Err(value),
        Ok(WitResult::Ok { value: None }) | Err(_) => Ok((here, false)),
    }
}

async fn configure(
    session: &mut ActiveSession<'_, Agent>,
    id: &str,
    value: &ConfigSet,
) -> Result<Value, String> {
    let mut params = setting(id, value);
    params["sessionId"] = wire(session.session_id());
    match UntypedMessage::new("session/set_config_option", params) {
        Ok(message) => session
            .connection()
            .send_request(message)
            .block_task()
            .await
            .map_err(|error| error.to_string()),
        Err(error) => Err(error.to_string()),
    }
}

fn stopped(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("the agent's process stopped with exit code {code}"),
        None => "the agent's process stopped".to_owned(),
    }
}

async fn deadline(shared: &Rc<RefCell<Shared>>, provider: &str) -> Result<(), String> {
    mozaic_reactor::sleep(START_MS).await;
    if matches!(shared.borrow().phase, Phase::Starting) {
        return Err(format!(
            "{provider} didn't start a session within {} s",
            START_MS / 1000
        ));
    }
    future::pending().await
}

fn habits() -> Habits {
    Habits {
        naming: name_opened_panels(),
        queueing: add_asks_to_queue(),
    }
}

fn own_daemon() -> Option<Daemon> {
    let var = |name: &str| std::env::var(name).ok();
    Some(Daemon {
        bin: var("MOZAIC_BIN")?,
        socket: var("MOZAIC_SOCKET")?,
        config: var("MOZAIC_CONFIG_DIR")?,
        cache: var("MOZAIC_CACHE_DIR")?,
    })
}

fn mozaic_servers(stream: &str, inside: bool, habits: Habits) -> Vec<McpServer> {
    if inside {
        return Vec::new();
    }
    let Some(daemon) = own_daemon() else {
        return Vec::new();
    };
    if !mozaic_tools() {
        return Vec::new();
    }
    let env: Vec<EnvVariable> = server_env(&daemon, stream, habits)
        .into_iter()
        .map(|(name, value)| EnvVariable::new(name, value))
        .collect();
    let server = |name: &str, part: &str| {
        McpServer::Stdio(
            McpServerStdio::new(name, Path::new(&daemon.bin).join("mozaic"))
                .args(vec!["mcp".into(), part.into()])
                .env(env.clone()),
        )
    };
    vec![server(READS, "reads"), server(ACTS, "acts")]
}

fn quieted(servers: &[McpServer], habits: Habits) -> Vec<String> {
    if servers.is_empty() {
        return Vec::new();
    }
    quiet_tools(quiet_reads(), habits)
}

fn restart_said(reason: Option<&str>) -> String {
    reason.map_or_else(
        || "agent restarted".to_owned(),
        |reason| crate::restart::cause(reason).said,
    )
}

async fn network_back() -> bool {
    let args = [
        "-s",
        "-o",
        "/dev/null",
        "-m",
        "4",
        "-w",
        "%{http_code}",
        network::PROBE_URL,
    ];
    let process = Process::start(&mozaic_reactor::Command::new("curl", &args, "/"));
    let lines = process.lines().collect::<Vec<String>>();
    let timeout = mozaic_reactor::sleep(network::PROBE_WAIT_MS);
    pin_mut!(lines, timeout);
    match future::select(lines, timeout).await {
        Either::Left((lines, _)) => lines.first().is_some_and(|code| network::reached(code)),
        Either::Right(_) => {
            process.kill();
            false
        }
    }
}

async fn waiting(timer: &mut Option<Pin<Box<dyn Future<Output = ()>>>>) {
    match timer {
        Some(timer) => timer.await,
        None => future::pending().await,
    }
}

fn transport(
    process: Process,
) -> Lines<
    impl futures::Sink<String, Error = std::io::Error> + Unpin,
    impl futures::Stream<Item = std::io::Result<String>> + Unpin,
> {
    let incoming = Box::pin(process.lines().map(Ok));
    let outgoing = Box::pin(futures::sink::unfold(
        process,
        |process, line: String| async move {
            let mut bytes = line.into_bytes();
            bytes.push(b'\n');
            process.write(&bytes);
            Ok::<_, std::io::Error>(process)
        },
    ));
    Lines::new(outgoing, incoming)
}

struct Current {
    turn: u32,
    prompt: String,
    started: Instant,
    streamed: u32,
    answer: String,
    stopped: bool,
}

#[derive(Default)]
struct Calls {
    outputs: HashMap<String, Output>,
    calls: HashMap<String, (String, String)>,
    turns: HashMap<String, u32>,
}

impl Calls {
    fn called(&mut self, turn: u32, update: &Value, cwd: &str) -> ToolCall {
        let id = string(&update["toolCallId"]);
        self.turns.insert(id.clone(), turn);
        let mut output = Output::default();
        output.update(update);
        self.outputs.insert(id.clone(), output);
        let kind = update["kind"].as_str().unwrap_or("other").to_owned();
        let title = string(&update["title"]);
        let explanation = sending_title(update, false).unwrap_or_else(|| {
            own_tool_title(update, &[READS, ACTS])
                .or_else(|| given(&update["rawInput"]).map(|raw| explain(raw, &kind, &title, cwd)))
        });
        self.calls.insert(id.clone(), (kind.clone(), title.clone()));
        ToolCall {
            id,
            title,
            kind,
            status: update["status"].as_str().unwrap_or("pending").to_owned(),
            locations: locations(update),
            input: put(TOOL_INPUT, &update["rawInput"]),
            explanation,
            changes: file_changes(&update["content"]),
        }
    }

    fn turn_of(&self, id: &str) -> Option<u32> {
        self.turns.get(id).copied()
    }

    fn running_in(&self, turn: u32) -> bool {
        self.turns.values().any(|called| *called == turn)
    }

    fn updated(
        &mut self,
        turn: u32,
        update: &Value,
        cwd: &str,
        meta: Option<&SessionMeta>,
    ) -> (ToolUpdated, bool) {
        let id = string(&update["toolCallId"]);
        let turn = self.turn_of(&id).unwrap_or(turn);
        let output = self.outputs.entry(id.clone()).or_default();
        output.update(update);
        let status = update["status"].as_str();
        let done = status.is_some_and(finished);
        let kind = if output.holds_image() {
            TOOL_IMAGE
        } else {
            TOOL_OUTPUT
        };
        let output = (done && !output.is_empty())
            .then(|| put(kind, &output.to_json()))
            .flatten();
        let title = update["title"].as_str().map(ToOwned::to_owned);
        let (kind, called) = self.calls.get(&id).cloned().unwrap_or_default();
        let explanation = sending_title(update, done).unwrap_or_else(|| {
            own_tool_title(update, &[READS, ACTS]).or_else(|| {
                given(&update["rawInput"])
                    .map(|raw| explain(raw, &kind, title.as_deref().unwrap_or(&called), cwd))
            })
        });
        if done {
            self.outputs.remove(&id);
            self.calls.remove(&id);
            self.turns.remove(&id);
        }
        let changes =
            match meta.and_then(|meta| patched(meta_at(&update["_meta"], &meta.tool_response))) {
                Some(change) => Some(kept(vec![change])),
                None => has_diff(&update["content"]).then(|| file_changes(&update["content"])),
            };
        let updated = ToolUpdated {
            turn,
            id,
            title,
            status: status.map(ToOwned::to_owned),
            input: put(TOOL_INPUT, &update["rawInput"]),
            output,
            explanation,
            changes,
        };
        (updated, done)
    }
}

fn worth_logging(updated: &ToolUpdated) -> bool {
    updated.status.is_some()
        || updated.input.is_some()
        || updated.title.is_some()
        || updated.changes.is_some()
}

struct Opened {
    turn: u32,
    started: Instant,
}

enum Stop {
    Network,
    Limit(String, Option<u64>),
}

fn paused_helper(helper: &Helper) -> PausedHelper {
    PausedHelper {
        title: helper.title.clone(),
        tools: helper.tools,
        last: helper.last.clone(),
    }
}

fn helper_of(helper: PausedHelper) -> Helper {
    Helper {
        title: helper.title,
        tools: helper.tools,
        last: helper.last,
    }
}

struct Left {
    asked: String,
    helpers: Vec<Helper>,
}

struct Halt {
    why: PauseWhy,
    reason: String,
    asked: String,
    helpers: Vec<Helper>,
    cancelled: bool,
    settled: bool,
    resume_when_settled: bool,
    at: u64,
}

struct Held {
    turn: u32,
    started: Instant,
    cancelled: bool,
}

struct Child {
    strm: String,
    owner: String,
    row: u32,
    title: String,
    state: SubagentState,
    turn: Option<Opened>,
    next: u32,
    calls: Calls,
    pending: Pending,
    asks: Vec<String>,
    tools: u32,
    latest: String,
    last_tool: Option<String>,
    due: bool,
    cost: Option<f64>,
}

impl Child {
    fn working(&self) -> bool {
        self.turn.is_some() || matches!(self.state, SubagentState::Running | SubagentState::Waiting)
    }

    fn flush(&mut self) {
        let text = self.pending.take();
        if let (Some(opened), Some(text)) = (&self.turn, text) {
            let added = TextAdded {
                turn: opened.turn,
                text,
            };
            log(&self.strm, &added, None);
        }
    }

    fn noted(&mut self, id: &str, update: &Value) {
        if id != self.latest {
            self.latest = id.to_owned();
            self.tools += 1;
        }
        if let Some(tool) = last_tool(update) {
            self.last_tool = Some(tool);
        }
        self.due = true;
    }

    fn report(&mut self, session_id: &str) {
        if !self.due {
            return;
        }
        self.due = false;
        let progressed = SubagentProgressed {
            session_id: session_id.to_owned(),
            last_tool: self.last_tool.clone().unwrap_or_default(),
            tools: self.tools,
        };
        log(&self.owner, &progressed, None);
    }

    fn open(&mut self, prompt: String, cwd: &str) -> u32 {
        if let Some(opened) = &self.turn {
            return opened.turn;
        }
        let turn = self.next;
        self.next += 1;
        let started = TurnStarted {
            turn,
            prompt,
            cwd: cwd.to_owned(),
            context_note: None,
            attachment: None,
            excerpts: Vec::new(),
        };
        log(&self.strm, &started, None);
        self.turn = Some(Opened {
            turn,
            started: Instant::now(),
        });
        turn
    }

    fn close(&mut self, ended: Ended) {
        self.flush();
        let Some(opened) = self.turn.take() else {
            return;
        };
        match ended {
            Ended::Finished(stop_reason) => {
                let took = opened.started.elapsed();
                let finished = TurnFinished {
                    turn: opened.turn,
                    stop_reason,
                    duration_ms: U64(u64::try_from(took.as_millis()).unwrap_or(u64::MAX)),
                };
                log(&self.strm, &finished, None);
            }
            Ended::Interrupted(reason) => {
                let interrupted = TurnInterrupted {
                    turn: opened.turn,
                    reason,
                };
                log(&self.strm, &interrupted, None);
            }
        }
    }
}

struct Queued {
    request: Option<String>,
    text: String,
    cwd: String,
    attachment: Option<Attachment>,
    excerpts: Vec<Excerpt>,
    pictures: Vec<Picture>,
    from_agent: Option<Sender>,
}

struct Elicited {
    turn: u32,
    responder: Responder<CreateElicitationResponse>,
    fields: Vec<Field>,
    answers: HashMap<String, QuestionAnswer>,
    _watching: oneshot::Sender<()>,
}

enum Next {
    Command(Option<Command>),
    Message(Option<Dispatch>),
    Update(Acp<SessionMessage>),
    Withdrawn(Option<String>),
    Flush,
    Progress,
    Idle,
    CarryOn,
    Auto,
    Exited,
}

struct Session {
    stream: String,
    process: Process,
    provider: Provider,
    shared: Rc<RefCell<Shared>>,
    steering: bool,
    inside: bool,
    last_cwd: String,
    next: u32,
    current: Option<Current>,
    queue: VecDeque<Queued>,
    restart: bool,
    carry_at: Option<Pin<Box<dyn Future<Output = ()>>>>,
    holding: bool,
    halt: Option<Halt>,
    auto_at: Option<Pin<Box<dyn Future<Output = ()>>>>,
    pending: Pending,
    murmur: Murmur,
    planned: Vec<PlanEntry>,
    flush_at: Option<Pin<Box<dyn Future<Output = ()>>>>,
    idle_at: Option<Pin<Box<dyn Future<Output = ()>>>>,
    asks: HashMap<String, Asker>,
    asked: u32,
    read: SessionTaint,
    read_session: String,
    card: Option<OpenCard>,
    elicited: HashMap<String, Elicited>,
    withdrawing: UnboundedSender<String>,
    withdrawn: UnboundedReceiver<String>,
    calls: Calls,
    later: LaterCalls,
    session_id: String,
    children: HashMap<String, Child>,
    unnamed: HashMap<String, (String, Value)>,
    held: Option<Held>,
    places: Vec<Place>,
    said_failed: bool,
    keeps_failed: bool,
    progress_at: Option<Pin<Box<dyn Future<Output = ()>>>>,
    account: Account,
}

impl Session {
    async fn converse(
        &mut self,
        process: Process,
        commands: &mut UnboundedReceiver<Command>,
        resume: Option<Logged>,
    ) -> Result<(), String> {
        let capabilities = ClientCapabilities::new()
            .elicitation(ElicitationCapabilities::new().form(ElicitationFormCapabilities::new()))
            .subagents(SubagentCapabilities::new())
            .meta(json!({"terminal_output": true}).as_object().cloned());
        let (sessions, mut messages) = mpsc::unbounded();
        let cwd = self.last_cwd.clone();
        let habits = habits();
        let servers = mozaic_servers(&self.stream, self.inside, habits);
        let allowed_at = self
            .provider
            .meta
            .as_ref()
            .map_or(&[][..], |meta| meta.allowed_tools.as_slice());
        let meta = session_meta(allowing(&quieted(&servers, habits), allowed_at));
        Client
            .v1()
            .name("mozaic")
            .with_handler(Sessions(sessions))
            .connect_with(transport(process), async |cx| {
                let initialized = cx
                    .send_request(
                        InitializeRequest::new(ProtocolVersion::V1)
                            .client_capabilities(capabilities),
                    )
                    .block_task()
                    .await?;
                let initialized = wire(&initialized);
                self.steering = steering(&initialized);
                self.shared.borrow_mut().images = Some(takes_pictures(&initialized));
                if let Some(resumed) = &resume {
                    let attempt = if resumes(&initialized) {
                        cx.resume_session_from(
                            ResumeSessionRequest::new(resumed.session_id.clone(), &cwd)
                                .mcp_servers(servers.clone())
                                .meta(Some(meta.clone())),
                        )
                        .block_task()
                        .start_session()
                        .await
                        .map_err(|error| format!("it couldn't be resumed: {error}"))
                    } else {
                        Err(format!("{} can't resume sessions", self.provider.provider))
                    };
                    match attempt {
                        Ok(SessionSetup {
                            mut session,
                            response,
                            ..
                        }) => {
                            self.started(&mut session, Some(resumed), &wire(&response))
                                .await?;
                            return self
                                .converse_until_closed(&mut session, commands, &mut messages)
                                .await;
                        }
                        Err(reason) => log(&self.stream, &SessionLost { reason }, None),
                    }
                }
                cx.build_session_from(
                    NewSessionRequest::new(&cwd)
                        .mcp_servers(servers)
                        .meta(Some(meta)),
                )
                .block_task()
                .run_until(
                    async |SessionSetup {
                               mut session,
                               response,
                               ..
                           }| {
                        self.started(&mut session, None, &wire(&response)).await?;
                        self.converse_until_closed(&mut session, commands, &mut messages)
                            .await
                    },
                )
                .await
            })
            .await
            .map_err(|error| error.to_string())
    }

    async fn started(
        &mut self,
        session: &mut ActiveSession<'_, Agent>,
        resumed: Option<&Logged>,
        created: &Value,
    ) -> Acp<()> {
        let session_id = resumed.map_or_else(
            || string(&created["sessionId"]),
            |resumed| resumed.session_id.clone(),
        );
        self.session_id.clone_from(&session_id);
        let modes: Vec<String> = created["modes"]["availableModes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|mode| string(&mode["id"]))
            .collect();
        let mut mode = created["modes"]["currentModeId"]
            .as_str()
            .map(ToOwned::to_owned);
        let wanted = match resumed {
            Some(resumed) => resumed_mode(resumed.mode.as_deref(), mode.as_deref(), &modes),
            None => start_mode(
                self.provider.start_mode.as_deref(),
                mode.as_deref().unwrap_or_default(),
                &modes,
            ),
        };
        if let Some(wanted) = wanted {
            session
                .connection()
                .send_request(SetSessionModeRequest::new(
                    session.session_id().clone(),
                    wanted.clone(),
                ))
                .block_task()
                .await?;
            mode = Some(wanted);
        }
        let mut options = config_options(&created["configOptions"]);
        for (id, value) in
            resumed.map_or_else(Vec::new, |resumed| restored(&resumed.options, &options))
        {
            match configure(session, &id, &value).await {
                Ok(set) => options = config_options(&set["configOptions"]),
                Err(reason) => eprintln!("couldn't set `{id}` back after resuming: {reason}"),
            }
        }
        let started = SessionStarted {
            provider: self.provider.provider.clone(),
            session_id,
            cwd: self.last_cwd.clone(),
            agent_version: self.provider.agent_version.clone(),
            adapter_version: self.provider.adapter_version.clone(),
            mode,
            modes,
            steering: self.steering,
            options,
        };
        log(&self.stream, &started, None);
        self.shared.borrow_mut().phase = Phase::Ready {
            steering: self.steering,
        };
        Ok(())
    }

    fn plan_carry_on(&mut self) {
        let now = now();
        let offer = mozaic_reactor::query(&self.stream, &CarryingOn { now: U64(now) })
            .ok()
            .flatten();
        let Some(offer) = offer else {
            return;
        };
        let replanned = offer.send_at.is_some();
        if !offer.by_itself || !carry_on() || !(self.restart || replanned) {
            return;
        }
        let said = restart_said(self.shared.borrow().restart.as_deref());
        let raise = pause::restart_signal(&self.stream, &self.provider.name, &said, offer.turn);
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(ATTENTION, &raise).await);
        });
        let countdown = carry_on_after();
        let planned = CarryOnPlanned {
            turn: offer.turn,
            send_at: U64(now + countdown.as_millis() as u64),
        };
        log(&self.stream, &planned, None);
        self.carry_at = Some(Box::pin(
            mozaic_reactor::sleep(countdown.as_millis() as u32),
        ));
        self.holding = true;
    }

    fn carry_on(&mut self, session: &mut ActiveSession<'_, Agent>, asked: Option<u32>) -> Acp<()> {
        self.carry_at = None;
        self.holding = false;
        let clear = Clear {
            key: pause::key(&self.stream),
        };
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(ATTENTION, &clear).await);
        });
        let offer = mozaic_reactor::query(&self.stream, &CarryingOn { now: U64(now()) })
            .ok()
            .flatten();
        let Some(offer) = offer.filter(|offer| {
            self.current.is_none()
                && match asked {
                    Some(turn) => offer.turn == turn,
                    None => offer.by_itself && offer.send_at.is_some(),
                }
        }) else {
            return Ok(());
        };
        log(&self.stream, &CarryOnSent { turn: offer.turn }, None);
        let queued = Queued {
            request: None,
            text: offer.prompt,
            cwd: self.last_cwd.clone(),
            attachment: None,
            excerpts: Vec::new(),
            pictures: Vec::new(),
            from_agent: None,
        };
        self.start_turn(session, queued)
    }

    async fn converse_until_closed(
        &mut self,
        session: &mut ActiveSession<'_, Agent>,
        commands: &mut UnboundedReceiver<Command>,
        messages: &mut UnboundedReceiver<Dispatch>,
    ) -> Acp<()> {
        self.plan_carry_on();
        loop {
            if self.current.is_none()
                && !self.holding
                && let Some(queued) = self.queue.pop_front()
            {
                self.start_turn(session, queued)?;
            }
            let next = {
                let update = session.read_update().fuse();
                let mut command = commands.next();
                let mut message = messages.next();
                let timer = waiting(&mut self.flush_at).fuse();
                let progress = waiting(&mut self.progress_at).fuse();
                let idle = waiting(&mut self.idle_at).fuse();
                let carry = waiting(&mut self.carry_at).fuse();
                let auto = waiting(&mut self.auto_at).fuse();
                let exited = self.process.exited().fuse();
                let mut withdrawn = self.withdrawn.next();
                pin_mut!(update, timer, progress, idle, carry, auto, exited);
                select_biased! {
                    command = command => Next::Command(command),
                    message = message => Next::Message(message),
                    update = update => Next::Update(update),
                    ask = withdrawn => Next::Withdrawn(ask),
                    () = timer => Next::Flush,
                    () = progress => Next::Progress,
                    () = idle => Next::Idle,
                    () = carry => Next::CarryOn,
                    () = auto => Next::Auto,
                    _ = exited => Next::Exited,
                }
            };
            match next {
                Next::Flush => self.flush(),
                Next::Progress => self.report_progress(),
                Next::Idle => self.go_idle(),
                Next::CarryOn => self.carry_on(session, None)?,
                Next::Auto => self.auto_resume(session).await?,
                Next::Message(Some(message)) => self.dispatch(message).await?,
                Next::Message(None) => return Err(agent_client_protocol::Error::internal_error()),
                Next::Withdrawn(Some(ask)) => self.withdraw(&ask),
                Next::Withdrawn(None) => {}
                Next::Command(Some(command)) if self.shared.borrow().ending.is_none() => {
                    self.command(session, command).await?;
                }
                Next::Command(_) => return Ok(()),
                Next::Update(Ok(SessionMessage::PromptResponse(response))) => {
                    let left = self.left_behind();
                    let (ended, stop) = match response {
                        Ok(response) => (Ok(string(&wire(&response.stop_reason))), None),
                        Err(error) => {
                            let (reason, stop) = self.failed(error).await;
                            (Err(reason), stop)
                        }
                    };
                    self.finish(ended, stop.is_some());
                    if let Some(stop) = stop {
                        self.stopped_by(stop, left);
                    }
                }
                Next::Update(Ok(SessionMessage::Message(dispatch))) => {
                    self.dispatch(dispatch.into_raw()).await?;
                }
                Next::Update(Ok(_)) => {}
                Next::Update(Err(error)) => return Err(error),
                Next::Exited => return Err(agent_client_protocol::Error::internal_error()),
            }
            self.pause_step(session).await?;
        }
    }

    fn cancel_everything(&mut self, session: &mut ActiveSession<'_, Agent>) -> Acp<bool> {
        if self.current.is_none() && self.held.is_none() {
            return Ok(false);
        }
        session
            .connection()
            .send_notification(CancelNotification::new(session.session_id().clone()))?;
        let working: Vec<String> = self
            .children
            .iter()
            .filter(|(_, child)| child.working())
            .map(|(id, _)| id.clone())
            .collect();
        for id in working {
            session
                .connection()
                .send_notification(CancelNotification::new(SessionId::new(id)))?;
        }
        if let Some(current) = &mut self.current {
            current.stopped = true;
        }
        if let Some(held) = &mut self.held {
            held.cancelled = true;
        }
        self.cancel_asks(None);
        self.withdraw_all(None);
        Ok(true)
    }

    fn mid_work(&self) -> bool {
        self.current.is_some() || self.held.is_some() || self.children.values().any(Child::working)
    }

    fn at_boundary(&self) -> bool {
        let calls_running = !self.calls.turns.is_empty() && self.asks.is_empty();
        let helpers_running = self
            .children
            .values()
            .any(|child| child.working() && !child.calls.turns.is_empty() && child.asks.is_empty());
        !calls_running && !helpers_running
    }

    fn stopped_helpers(&self) -> Vec<Helper> {
        self.children
            .values()
            .filter(|child| child.working())
            .map(|child| Helper {
                title: child.title.clone(),
                tools: child.tools,
                last: child.last_tool.clone(),
            })
            .collect()
    }

    fn left_behind(&self) -> Left {
        Left {
            asked: self
                .current
                .as_ref()
                .map(|current| current.prompt.clone())
                .unwrap_or_default(),
            helpers: self.stopped_helpers(),
        }
    }

    fn pause(
        &mut self,
        why: PauseWhy,
        reason: String,
        resumes_at: Option<u64>,
        left: Option<Left>,
    ) {
        if self.halt.is_some() {
            return;
        }
        let working = self.mid_work();
        if why == PauseWhy::You && !working {
            return;
        }
        let left = left.unwrap_or_else(|| self.left_behind());
        let started = PauseStarted {
            why,
            reason: reason.clone(),
            resumes_at: resumes_at.map(U64),
        };
        log(&self.stream, &started, None);
        self.holding = true;
        self.halt = Some(Halt {
            why,
            reason,
            asked: left.asked,
            helpers: left.helpers,
            cancelled: !working,
            settled: false,
            resume_when_settled: false,
            at: now(),
        });
    }

    fn stopped_by(&mut self, stop: Stop, left: Left) {
        let (why, reason, wait) = match stop {
            Stop::Network => (
                PauseWhy::Network,
                network::REASON.to_owned(),
                network::PROBE_MS,
            ),
            Stop::Limit(said, at) => {
                let wait = at.map_or(network::LIMIT_RECHECK_MS, |at| {
                    u32::try_from(at.saturating_sub(now()) + network::RESET_MARGIN_MS)
                        .unwrap_or(u32::MAX)
                });
                (PauseWhy::UsageLimit, said, wait)
            }
        };
        let resumes_at = matches!(why, PauseWhy::UsageLimit).then(|| now() + u64::from(wait));
        self.pause(why, reason, resumes_at, Some(left));
        if self.halt.is_some() {
            self.auto_at = Some(Box::pin(mozaic_reactor::sleep(wait)));
        }
    }

    async fn auto_resume(&mut self, session: &mut ActiveSession<'_, Agent>) -> Acp<()> {
        self.auto_at = None;
        let Some(halt) = &self.halt else {
            return Ok(());
        };
        if !halt.settled {
            self.auto_at = Some(Box::pin(mozaic_reactor::sleep(AUTO_RETRY_MS)));
            return Ok(());
        }
        match halt.why {
            PauseWhy::Network if !network_back().await => {
                self.auto_at = Some(Box::pin(mozaic_reactor::sleep(network::PROBE_MS)));
                Ok(())
            }
            PauseWhy::Network | PauseWhy::UsageLimit => self.resume(session, true).await,
            PauseWhy::You | PauseWhy::Restart => Ok(()),
        }
    }

    async fn pause_step(&mut self, session: &mut ActiveSession<'_, Agent>) -> Acp<()> {
        let Some(halt) = &self.halt else {
            return Ok(());
        };
        if halt.settled {
            return Ok(());
        }
        if !halt.cancelled {
            if !self.mid_work() || self.at_boundary() {
                let helpers = self.stopped_helpers();
                self.cancel_everything(session)?;
                if let Some(halt) = &mut self.halt {
                    halt.cancelled = true;
                    halt.helpers = helpers;
                }
            }
            return Ok(());
        }
        if self.current.is_none() && self.held.is_none() {
            self.settle();
            if self
                .halt
                .as_ref()
                .is_some_and(|halt| halt.resume_when_settled)
            {
                self.resume(session, false).await?;
            }
        }
        Ok(())
    }

    fn settle(&mut self) {
        let Some(halt) = &mut self.halt else {
            return;
        };
        halt.settled = true;
        let helpers = u32::try_from(halt.helpers.len()).unwrap_or(u32::MAX);
        let raise = pause::signal(
            &self.stream,
            &self.provider.name,
            halt.why,
            &halt.reason,
            helpers,
        );
        let noted = PauseNoted {
            left: LeftBehind {
                reason: halt.reason.clone(),
                asked: halt.asked.clone(),
                at: U64(halt.at),
                helpers: halt.helpers.iter().map(paused_helper).collect(),
            },
        };
        log(&self.stream, &noted, None);
        log(&self.stream, &Paused { helpers }, None);
        mozaic_reactor::spawn(async move {
            say(raise).await;
        });
    }

    fn end_pause(&mut self, by_itself: bool) {
        self.holding = false;
        log(&self.stream, &PauseEnded { by_itself }, None);
        let clear = Clear {
            key: pause::key(&self.stream),
        };
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(ATTENTION, &clear).await);
        });
    }

    async fn resume(&mut self, session: &mut ActiveSession<'_, Agent>, by_itself: bool) -> Acp<()> {
        self.auto_at = None;
        if let Some(halt) = &mut self.halt
            && !halt.settled
        {
            halt.resume_when_settled = true;
            return Ok(());
        }
        let halt = self.halt.take();
        let kept = if halt.is_none() {
            mozaic_reactor::query(&self.stream, &PauseLeft {})
                .ok()
                .flatten()
        } else {
            None
        };
        self.end_pause(by_itself);
        let (when, reason, asked, helpers) = match halt {
            Some(halt) => (
                self.account.clock(halt.at).await,
                halt.reason,
                halt.asked,
                halt.helpers,
            ),
            None => match kept {
                Some(left) => (
                    self.account.clock(left.at.0).await,
                    left.reason,
                    left.asked,
                    left.helpers.into_iter().map(helper_of).collect(),
                ),
                None => (
                    self.account.clock(now()).await,
                    pause::YOU.to_owned(),
                    String::new(),
                    Vec::new(),
                ),
            },
        };
        let text = pause::carry_on(&when, &reason, &asked, &helpers);
        let queued = Queued {
            request: None,
            text,
            cwd: self.last_cwd.clone(),
            attachment: None,
            excerpts: Vec::new(),
            pictures: Vec::new(),
            from_agent: None,
        };
        if self.current.is_none() {
            self.start_turn(session, queued)?;
        }
        Ok(())
    }

    async fn command(
        &mut self,
        session: &mut ActiveSession<'_, Agent>,
        command: Command,
    ) -> Acp<()> {
        match command {
            Command::Prompt {
                request,
                text,
                cwd,
                attachment,
                excerpts,
                pictures,
                from_agent,
                waits,
                settled,
            } => {
                if self.halt.as_ref().is_some_and(|halt| halt.settled) {
                    self.halt = None;
                    self.end_pause(false);
                }
                let queued = Queued {
                    request: Some(request),
                    text,
                    cwd,
                    attachment,
                    excerpts,
                    pictures,
                    from_agent,
                };
                let outcome = match &self.current {
                    None => {
                        self.start_turn(session, queued)?;
                        Prompted::Started
                    }
                    Some(current)
                        if steerable(
                            self.steering,
                            waits,
                            queued.attachment.is_some(),
                            queued.from_agent.as_ref().map(|sender| sender.may_steer),
                        ) =>
                    {
                        let turn = current.turn;
                        self.steer(session, turn, queued).await
                    }
                    Some(_) => {
                        self.wait(queued);
                        Prompted::Queued
                    }
                };
                settled.send(outcome).unwrap_or(());
                Ok(())
            }
            Command::CarryOn(turn) => self.carry_on(session, Some(turn)),
            Command::Cancel => {
                self.cancel_everything(session)?;
                Ok(())
            }
            Command::Pause => {
                let said = pause::YOU.to_owned();
                self.pause(PauseWhy::You, said, None, None);
                Ok(())
            }
            Command::Resume => self.resume(session, false).await,
            Command::Outbound(ticket) => {
                self.outbound(&ticket);
                Ok(())
            }
            Command::Withdrawn(ask) => {
                self.answer(&ask, None, None);
                Ok(())
            }
            Command::StopSubagent(id) => {
                if self.children.get(&id).is_some_and(Child::working) {
                    session
                        .connection()
                        .send_notification(CancelNotification::new(SessionId::new(id)))?;
                }
                Ok(())
            }
            Command::Answer {
                request,
                ask,
                chosen,
            } => {
                self.answer(&ask, chosen, Some(&request));
                Ok(())
            }
            Command::AnswerQuestion {
                request,
                question,
                answer,
            } => {
                self.answer_question(&question, answer, &request);
                Ok(())
            }
            Command::Park {
                request,
                questions,
                together,
                gather,
            } => {
                self.park(&request, questions, together, gather);
                Ok(())
            }
            Command::SetOption { request, id, value } => {
                self.set_option(session, &request, &id, &value).await;
                Ok(())
            }
        }
    }

    async fn set_option(
        &mut self,
        session: &mut ActiveSession<'_, Agent>,
        request: &str,
        id: &str,
        value: &ConfigSet,
    ) {
        let reply = match configure(session, id, value).await {
            Ok(set) => {
                let options = config_options(&set["configOptions"]);
                log(&self.stream, &OptionsChanged { options }, Some(request));
                SetOptionReply::Ok { value: () }
            }
            Err(value) => SetOptionReply::Err { value },
        };
        if let Err(reason) = mozaic_reactor::reply::<SetOption>(request, &reply) {
            eprintln!("couldn't answer `{request}`: {reason}");
        }
    }

    fn start_turn(&mut self, session: &mut ActiveSession<'_, Agent>, queued: Queued) -> Acp<()> {
        self.flush();
        self.release();
        if !self.keeps_failed {
            self.clear_failed();
        }
        let turn = self.next;
        self.next += 1;
        let note = context_note(when_shell_moves(), &self.last_cwd, &queued.cwd);
        self.last_cwd.clone_from(&queued.cwd);
        self.shared.borrow_mut().cwd.clone_from(&queued.cwd);
        let asked = match &queued.attachment {
            Some(attachment) => with_attachment(
                &queued.text,
                attachment,
                &queued.cwd,
                read(&attachment.output),
            ),
            None => queued.text.clone(),
        };
        let asked = with_note(
            queued
                .from_agent
                .as_ref()
                .and_then(|sender| sender.preface.as_deref()),
            &with_excerpts(&asked, &queued.excerpts, read),
        );
        let prompt = queued.text.clone();
        let started = TurnStarted {
            turn,
            prompt: queued.text,
            cwd: queued.cwd,
            context_note: note.clone(),
            attachment: queued.attachment,
            excerpts: queued.excerpts,
        };
        log(&self.stream, &started, queued.request.as_deref());
        if !queued.pictures.is_empty() {
            let shown = PicturesSent {
                turn,
                pictures: queued.pictures.clone(),
            };
            log(&self.stream, &shown, queued.request.as_deref());
        }
        if let Some(sender) = queued.from_agent {
            let received = MessageReceived {
                turn,
                request: queued.request.clone().unwrap_or_default(),
                terminal: sender.terminal,
                name: sender.name,
                reply: sender.reply,
            };
            log(&self.stream, &received, queued.request.as_deref());
        }
        session.send_prompt_blocks(prompt_blocks(
            with_note(note.as_deref(), &asked),
            &queued.pictures,
        ))?;
        self.current = Some(Current {
            turn,
            prompt,
            started: Instant::now(),
            streamed: 0,
            answer: String::new(),
            stopped: false,
        });
        self.shared.borrow_mut().running = true;
        Ok(())
    }

    fn wait(&mut self, queued: Queued) {
        let waiting = PromptQueued {
            text: queued.text.clone(),
        };
        log(&self.stream, &waiting, queued.request.as_deref());
        self.queue.push_back(queued);
    }

    async fn steer(
        &mut self,
        session: &mut ActiveSession<'_, Agent>,
        turn: u32,
        queued: Queued,
    ) -> Prompted {
        self.flush();
        let params = json!({
            "sessionId": session.session_id(),
            "prompt": steering_blocks(
                with_note(
                    queued
                        .from_agent
                        .as_ref()
                        .and_then(|sender| sender.preface.as_deref()),
                    &with_excerpts(&queued.text, &queued.excerpts, read),
                ),
                &queued.pictures,
            ),
            "_meta": {"steering": {"idleBehavior": "promptRequired"}},
        });
        let steered = match UntypedMessage::new("_session/steering", params) {
            Ok(message) => session
                .connection()
                .send_request(message)
                .block_task()
                .await
                .is_ok_and(|reply| reply["outcome"] == "injected"),
            Err(_) => false,
        };
        if steered {
            let text = steered_text(&queued.text, &queued.excerpts, &queued.pictures);
            log(
                &self.stream,
                &Steered { turn, text },
                queued.request.as_deref(),
            );
            if let Some(sender) = queued.from_agent {
                let received = MessageReceived {
                    turn,
                    request: queued.request.clone().unwrap_or_default(),
                    terminal: sender.terminal,
                    name: sender.name,
                    reply: sender.reply,
                };
                log(&self.stream, &received, queued.request.as_deref());
            }
            if !queued.pictures.is_empty() {
                let shown = PicturesSent {
                    turn,
                    pictures: queued.pictures.clone(),
                };
                log(&self.stream, &shown, queued.request.as_deref());
            }
            Prompted::Steered
        } else {
            self.wait(queued);
            Prompted::Queued
        }
    }

    async fn failed(&self, error: agent_client_protocol::Error) -> (String, Option<Stop>) {
        if let Some(found) = refusal(error.data.as_ref(), &error.message)
            && let Some(refused) = self.account.refused(found, &self.stream).await
        {
            return (
                refused.reason.clone(),
                Some(Stop::Limit(refused.reason, refused.resets_at)),
            );
        }
        let stop = network::dropped(&error.message, error.data.as_ref()).then_some(Stop::Network);
        let reason = container::explained(
            error.to_string(),
            self.inside,
            self.provider.sign_in.as_deref(),
        );
        (reason, stop)
    }

    fn say_failed(&mut self, reason: &str) {
        let after = announce_after();
        let Some(current) = &self.current else {
            return;
        };
        let took = current.started.elapsed();
        if after.is_zero() || took < after || current.stopped || self.halt.is_some() {
            return;
        }
        let raise = turn_failed(
            &self.stream,
            &self.provider.name,
            &current.prompt,
            took,
            reason,
        );
        self.said_failed = true;
        self.keeps_failed = !self.queue.is_empty();
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(ATTENTION, &raise).await);
        });
    }

    fn clear_failed(&mut self) {
        let key = failed_key(&self.stream);
        if std::mem::take(&mut self.said_failed) {
            clear_signal(key);
        } else {
            clear_if_showing(key);
        }
    }

    fn finish(&mut self, ended: Result<String, String>, pauses: bool) {
        self.flush();
        if let Err(reason) = &ended
            && !pauses
        {
            self.say_failed(reason);
        }
        let Some(current) = self.current.take() else {
            return;
        };
        let spared = self.held.as_ref().map(|held| held.turn);
        self.end_children(PARENT_ENDED, spared);
        self.cancel_asks(spared);
        self.withdraw_all(spared);
        match ended {
            Ok(stop_reason) => {
                let cancelled = stop_reason == "cancelled";
                let took = current.started.elapsed();
                let duration_ms = U64(u64::try_from(took.as_millis()).unwrap_or(u64::MAX));
                let finished = TurnFinished {
                    turn: current.turn,
                    stop_reason,
                    duration_ms,
                };
                log(&self.stream, &finished, None);
                if let Some(path) = self.moved_answer(&current, cancelled) {
                    self.places.clear();
                    self.show_answer(path);
                } else if opened_when_finished(cancelled, open_excerpts()) {
                    self.open_places(current.turn);
                } else {
                    self.places.clear();
                }
            }
            Err(reason) => {
                self.places.clear();
                log(
                    &self.stream,
                    &TurnInterrupted {
                        turn: current.turn,
                        reason,
                    },
                    None,
                );
            }
        }
        self.shared.borrow_mut().running = !self.queue.is_empty();
    }

    fn interrupt(&mut self, reason: &str) {
        self.flush();
        self.end_children(reason, None);
        self.cancel_asks(None);
        self.withdraw_all(None);
        let open = [
            self.current.take().map(|current| current.turn),
            self.held.take().map(|held| held.turn),
        ];
        for turn in open.into_iter().flatten() {
            let interrupted = TurnInterrupted {
                turn,
                reason: reason.to_owned(),
            };
            log(&self.stream, &interrupted, None);
        }
    }

    fn stream_live(&mut self, turn: u32, piece: &str) {
        let Some(current) = &mut self.current else {
            return;
        };
        let streamed = TextStreamed {
            key: turn.to_string(),
            offset: current.streamed,
            text: piece.to_owned(),
        };
        current.streamed += u32::try_from(piece.encode_utf16().count()).unwrap_or(u32::MAX);
        if let Err(reason) = mozaic_reactor::live(&self.stream, &streamed) {
            eprintln!("couldn't stream text: {reason}");
        }
    }

    fn flush(&mut self) {
        self.flush_at = None;
        let text = self.pending.take();
        let turn = self.current.as_ref().map(|current| current.turn);
        let turn = turn.or_else(|| self.held.as_ref().map(|held| held.turn));
        if let (Some(turn), Some(text)) = (turn, text) {
            gathered(&mut self.places, places_in(&text));
            if let Some(current) = self.current.as_mut().filter(|current| current.turn == turn) {
                current.answer.push_str(&text);
            }
            log(&self.stream, &TextAdded { turn, text }, None);
        }
    }

    fn moved_answer(&self, current: &Current, cancelled: bool) -> Option<String> {
        if cancelled || !long_answers_in_panels() || !answers::is_long(&current.answer) {
            return None;
        }
        let skill = answers::skill_of(&current.prompt)?;
        let folder = answers_folder(&self.stream, current.turn)?;
        let written = answers::written(&folder, skill, &current.answer)
            .inspect_err(|reason| eprintln!("couldn't write the answer: {reason}"))
            .ok()?;
        let path = written.to_string_lossy().into_owned();
        let moved = AnswerMoved {
            turn: current.turn,
            lines: answers::lines_in(&current.answer),
            path: path.clone(),
        };
        log(&self.stream, &moved, None);
        Some(path)
    }

    fn show_answer(&self, path: String) {
        let stream = self.stream.clone();
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(&stream, &Show { path }).await);
        });
    }

    fn open_places(&mut self, turn: u32) {
        let places = std::mem::take(&mut self.places);
        if places.is_empty() {
            return;
        }
        let stream = self.stream.clone();
        let folder = self.last_cwd.clone();
        mozaic_reactor::spawn(async move {
            let texts: Vec<String> = places.iter().map(|place| place.path.clone()).collect();
            let found = looking::find_closest(&stream, &texts, &folder, turn, &home()).await;
            let mut opened: Vec<Place> = Vec::new();
            for (place, path) in places.into_iter().zip(found) {
                let Some(path) = path else {
                    continue;
                };
                let at = Place {
                    path,
                    line: place.line,
                };
                if !opened.contains(&at) {
                    opened.push(at);
                }
            }
            for Place { path, line } in opened {
                let at = OpenAt { path, line };
                drop(mozaic_reactor::request(&stream, &at).await);
            }
        });
    }

    fn session_update(&self, update: &Value) -> bool {
        match update["sessionUpdate"].as_str() {
            Some("current_mode_update") => {
                let mode = string(&update["currentModeId"]);
                log(&self.stream, &ModeChanged { mode }, None);
                true
            }
            Some("available_commands_update") => {
                let commands = offered(&update["availableCommands"]);
                log(&self.stream, &CommandsOffered { commands }, None);
                true
            }
            Some("config_option_update") => {
                let options = config_options(&update["configOptions"]);
                log(&self.stream, &OptionsChanged { options }, None);
                true
            }
            Some("usage_update") => {
                if let Some(usage) = usage(update) {
                    log(&self.stream, &UsageChanged { usage }, None);
                }
                true
            }
            Some("session_info_update") => {
                if let Some(title) = titled(update) {
                    log(&self.stream, &SessionTitled { title }, None);
                }
                true
            }
            _ => false,
        }
    }

    fn hear_usage(&self, update: &Value) {
        let found = readings(&update["_meta"][RATE_LIMIT]);
        if !found.is_empty() {
            self.account.heard(found, &self.stream);
        }
    }

    fn remember_run(&self, update: &Value) {
        let tool = format!("mcp__{ACTS}__{TERMINAL_RUN}");
        if let Some((terminal, command)) = ran_in_terminal(update, &tool, &self.stream) {
            let run = Run {
                call: string(&update["toolCallId"]),
                terminal,
                command,
                turn: self.current.as_ref().map(|current| current.turn),
                seen: Instant::now(),
                claimed: false,
            };
            remembered(&mut self.shared.borrow_mut().runs, run);
        }
    }

    async fn dispatch(&mut self, message: Dispatch) -> Acp<()> {
        let on = session_of(&message).unwrap_or_default();
        MatchDispatch::new(message)
            .if_notification(async |notification: SessionNotification| {
                self.update(&on, &wire(&notification.update));
                Ok(())
            })
            .await
            .if_request(
                async |request: RequestPermissionRequest,
                       responder: Responder<RequestPermissionResponse>| {
                    self.ask(&on, &wire(&request), responder)
                },
            )
            .await
            .if_request(
                async |request: CreateElicitationRequest,
                       responder: Responder<CreateElicitationResponse>| {
                    self.elicit(&on, &wire(&request), responder)
                },
            )
            .await
            .otherwise_ignore()
    }

    fn update(&mut self, on: &str, update: &Value) {
        if update["sessionUpdate"] != "session_message" {
            let id = match update["sessionUpdate"].as_str() {
                Some("subagent_update") => string(&update["sessionId"]),
                _ => on.to_owned(),
            };
            self.name_unnamed(&id, None);
        }
        match update["sessionUpdate"].as_str() {
            Some("usage_update") => self.hear_usage(update),
            Some("subagent_update") => return self.subagent_update(on, update),
            Some("session_message") => return self.session_message(on, update),
            _ => {}
        }
        if on != self.session_id {
            return self.child_update(on, update);
        }
        if self.session_update(update) {
            return;
        }
        let Some(turn) = self.turn_for(update) else {
            return;
        };
        self.turn_update(turn, update);
        if self.current.is_none() && self.held.is_some() {
            self.idle_at = Some(Box::pin(mozaic_reactor::sleep(IDLE_MS)));
        }
    }

    fn turn_for(&mut self, update: &Value) -> Option<u32> {
        let kind = update["sessionUpdate"].as_str();
        if kind == Some("tool_call_update")
            && let Some(turn) = self.calls.turn_of(&string(&update["toolCallId"]))
        {
            return Some(turn);
        }
        let active = match (&self.current, &self.held) {
            (Some(current), _) => Some(current.turn),
            (None, Some(held)) => Some(held.turn),
            (None, None) => None,
        };
        let begins = matches!(kind, Some("tool_call" | "agent_message_chunk"));
        active.or_else(|| begins.then(|| self.hold()))
    }

    fn turn_update(&mut self, turn: u32, update: &Value) {
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => {
                let Some(piece) = text(update) else {
                    return;
                };
                self.stream_live(turn, piece);
                if self.pending.push(piece) {
                    self.flush_at = Some(Box::pin(mozaic_reactor::sleep(FLUSH_MS)));
                }
            }
            Some("agent_thought_chunk") => {
                if self.murmur.due(Instant::now()) {
                    log(&self.stream, &ThoughtHeard { turn }, None);
                }
            }
            Some("plan") => self.plan(turn, &update["entries"]),
            Some("tool_call") => {
                self.flush();
                if let Some(current) = &mut self.current {
                    current.answer.clear();
                }
                self.places.clear();
                self.note_read(update);
                self.remember_run(update);
                self.plan(turn, &update["rawInput"]["todos"]);
                self.later.called(turn, update);
                let tool = self.calls.called(turn, update, &self.last_cwd);
                log(&self.stream, &ToolCalled { turn, tool }, None);
            }
            Some("tool_call_update") => {
                self.note_read(update);
                self.remember_run(update);
                self.plan(turn, &update["rawInput"]["todos"]);
                let meta = self.provider.meta.as_ref();
                let (updated, done) = self.calls.updated(turn, update, &self.last_cwd, meta);
                if done {
                    self.flush();
                }
                if worth_logging(&updated) {
                    log(&self.stream, &updated, None);
                }
            }
            _ => {}
        }
    }

    fn go_idle(&mut self) {
        self.idle_at = None;
        self.flush();
        self.release();
    }

    fn plan(&mut self, turn: u32, list: &Value) {
        let Some(entries) = plan_entries(list) else {
            return;
        };
        if entries != self.planned {
            self.planned.clone_from(&entries);
            log(&self.stream, &PlanUpdated { turn, entries }, None);
        }
    }

    fn place(&mut self, on: &str) -> Option<(String, u32)> {
        if on == self.session_id {
            let turn = match (&self.current, &self.held) {
                (Some(current), _) => current.turn,
                (None, Some(held)) => held.turn,
                (None, None) => self.hold(),
            };
            return Some((self.stream.clone(), turn));
        }
        let cwd = self.last_cwd.clone();
        let child = self.children.get_mut(on)?;
        let title = child.title.clone();
        let turn = child.open(title, &cwd);
        Some((child.strm.clone(), turn))
    }

    fn hold(&mut self) -> u32 {
        let turn = self.next;
        self.next += 1;
        let opened = TurnOpened {
            turn,
            cwd: self.last_cwd.clone(),
        };
        log(&self.stream, &opened, None);
        self.held = Some(Held {
            turn,
            started: Instant::now(),
            cancelled: false,
        });
        turn
    }

    fn holds(&self, child: &Child) -> bool {
        let Some(held) = &self.held else {
            return false;
        };
        let in_held = |child: &Child| child.owner == self.stream && child.row == held.turn;
        in_held(child)
            || self
                .children
                .values()
                .any(|parent| parent.strm == child.owner && in_held(parent))
    }

    fn release(&mut self) {
        let Some(held) = &self.held else {
            return;
        };
        let working = self
            .children
            .values()
            .any(|child| child.owner == self.stream && child.row == held.turn && child.working());
        if working || self.calls.running_in(held.turn) {
            return;
        }
        let Some(held) = self.held.take() else {
            return;
        };
        let took = held.started.elapsed();
        let finished = TurnFinished {
            turn: held.turn,
            stop_reason: if held.cancelled {
                "cancelled"
            } else {
                "end_turn"
            }
            .to_owned(),
            duration_ms: U64(u64::try_from(took.as_millis()).unwrap_or(u64::MAX)),
        };
        let cancelled = held.cancelled;
        log(&self.stream, &finished, None);
        if cancelled {
            self.places.clear();
        } else {
            self.open_places(held.turn);
        }
    }

    fn subagent_update(&mut self, on: &str, update: &Value) {
        let id = string(&update["sessionId"]);
        if id.is_empty() || id == self.session_id {
            return;
        }
        if !self.children.contains_key(&id) && subagent_doing(update).is_none() {
            self.unnamed.insert(id, (on.to_owned(), update.clone()));
            return;
        }
        self.begin(&id, on, update, None);
    }

    fn begin(&mut self, id: &str, on: &str, update: &Value, prompt: Option<&str>) {
        if !self.children.contains_key(id) {
            let Some(placed) = self.place(on) else {
                return;
            };
            self.adopt(id, placed, update, prompt);
        }
        if let Some(state) = given(&update["state"]) {
            self.changed(id, state);
        }
    }

    fn name_unnamed(&mut self, id: &str, prompt: Option<&str>) {
        if let Some((on, update)) = self.unnamed.remove(id) {
            self.begin(id, &on, &update, prompt);
        }
    }

    fn adopt(
        &mut self,
        id: &str,
        (owner, turn): (String, u32),
        update: &Value,
        prompt: Option<&str>,
    ) {
        let strm = format!("{SUBAGENT}:{id}");
        let role = subagent_kind(update);
        let title = subagent_title(subagent_doing(update).as_deref(), prompt, role.as_deref());
        let next = interrupt_running(&strm, CUT_OFF);
        let began = SubagentBegan {
            parent: owner.clone(),
            session_id: id.to_owned(),
            title: title.clone(),
            role: role.clone(),
        };
        log(&strm, &began, None);
        let started = SubagentStarted {
            turn,
            session_id: id.to_owned(),
            strm: strm.clone(),
            title: title.clone(),
            role,
            cwd: update["cwd"].as_str().map(ToOwned::to_owned),
        };
        log(&owner, &started, None);
        self.shared
            .borrow_mut()
            .subagents
            .insert(strm.clone(), id.to_owned());
        let child = Child {
            strm,
            owner,
            row: turn,
            title,
            state: SubagentState::Running,
            turn: None,
            next,
            calls: Calls::default(),
            pending: Pending::default(),
            asks: Vec::new(),
            tools: 0,
            latest: String::new(),
            last_tool: None,
            due: false,
            cost: None,
        };
        self.children.insert(id.to_owned(), child);
    }

    fn changed(&mut self, id: &str, state: &Value) {
        let reported = reported(state);
        let Some(child) = self.children.get_mut(id) else {
            return;
        };
        if child.state != reported.state || reported.reason.is_some() {
            child.state = reported.state;
            let changed = SubagentChanged {
                session_id: id.to_owned(),
                state: reported.state,
                reason: reported.reason,
            };
            log(&child.owner, &changed, None);
        }
        if let Some(ended) = reported.ended {
            self.end_child(id, ended);
        }
        self.release();
    }

    fn end_child(&mut self, id: &str, ended: Ended) {
        let Some(child) = self.children.get_mut(id) else {
            return;
        };
        child.report(id);
        child.close(ended);
        let asks = std::mem::take(&mut child.asks);
        for ask in asks {
            self.answer(&ask, None, None);
        }
    }

    fn end_children(&mut self, reason: &str, spared: Option<u32>) {
        let open: Vec<String> = self
            .children
            .iter()
            .filter(|(_, child)| child.turn.is_some())
            .filter(|(_, child)| spared.is_none() || !self.holds(child))
            .map(|(id, _)| id.clone())
            .collect();
        for id in open {
            self.end_child(&id, Ended::Interrupted(reason.to_owned()));
        }
    }

    fn session_message(&mut self, on: &str, update: &Value) {
        let recipient = string(&update["recipientSessionId"]);
        if recipient != on || string(&update["messageId"]).ends_with(LAUNCHED) {
            return;
        }
        let text = said_text(&update["content"]);
        self.name_unnamed(&recipient, Some(&text));
        let sender = string(&update["senderSessionId"]);
        let cwd = self.last_cwd.clone();
        if let Some(child) = self.children.get_mut(&recipient) {
            match &child.turn {
                Some(opened) => {
                    let steered = Steered {
                        turn: opened.turn,
                        text,
                    };
                    log(&child.strm, &steered, None);
                }
                None => {
                    child.open(text, &cwd);
                }
            }
        } else if let Some(child) = self.children.get_mut(&sender) {
            if let Some(pending) = child
                .pending
                .take()
                .filter(|pending| pending.trim() != text.trim())
            {
                child.pending.push(&pending);
                child.flush();
            }
            child.pending.push(&text);
            child.flush();
        }
    }

    fn note_read(&mut self, update: &Value) {
        let Some(note) = sends::claude_read(update) else {
            return;
        };
        if self.read_session != self.session_id {
            self.read_session.clone_from(&self.session_id);
            self.read = SessionTaint::default();
        }
        if !sends::adds(&self.read, &note) {
            return;
        }
        self.read = taint::noted(std::mem::take(&mut self.read), &note, now_ms());
        let noted = ReadsNoted { notes: vec![note] };
        log(&self.stream, &noted, None);
    }

    fn taint(&self) -> SessionTaint {
        let held = if self.read_session == self.session_id {
            self.read.clone()
        } else {
            SessionTaint::default()
        };
        match mozaic_reactor::query(&self.stream, &SessionReads {}) {
            Ok(kept) => joined(kept, &held),
            Err(_) => unknown(now_ms()),
        }
    }

    fn seen(&self, call: &str) -> Option<String> {
        if self.calls.turns.contains_key(call) {
            return Some(self.session_id.clone());
        }
        self.children
            .iter()
            .find(|(_, child)| child.calls.turns.contains_key(call))
            .map(|(on, _)| on.clone())
    }

    fn outbound(&mut self, ticket: &str) {
        let held = self.shared.borrow().sends.get(ticket).cloned();
        let Some(Outbound::Unseen {
            call,
            wanted,
            looked,
        }) = held
        else {
            return;
        };
        let on = call.as_deref().and_then(|call| self.seen(call));
        if call.is_some() && on.is_none() && looked < SIGHTINGS {
            let again = Outbound::Unseen {
                call,
                wanted,
                looked: looked + 1,
            };
            self.shared
                .borrow_mut()
                .sends
                .insert(ticket.to_owned(), again);
            return;
        }
        let on = on.unwrap_or_else(|| self.session_id.clone());
        let held = match wanted {
            Wanted::Send { says, parts } => self.decided(ticket, &on, call, &says, parts),
            Wanted::Changes {
                changes,
                script,
                read,
                engine,
            } => {
                let written = Written {
                    changes,
                    script,
                    read,
                    engine,
                };
                self.decided_changes(ticket, &on, call, written)
            }
            Wanted::Save(offer) => self.decided_save(ticket, &on, call, *offer),
        };
        self.shared
            .borrow_mut()
            .sends
            .insert(ticket.to_owned(), held);
    }

    fn decided(
        &mut self,
        ticket: &str,
        on: &str,
        call: Option<String>,
        says: &str,
        parts: Vec<SentPart>,
    ) -> Outbound {
        let SessionTaint {
            untrusted: Some(untrusted),
            private: Some(private),
        } = self.taint()
        else {
            return Outbound::Go;
        };
        self.flush();
        let Some(turn) = self.asking_turn(on) else {
            return Outbound::Refused(
                "Your agent isn't in a turn, so nobody could be asked".to_owned(),
            );
        };
        let now = now_ms();
        let outgoing = Outgoing {
            by: self.provider.name.clone(),
            parts,
            read_untrusted: sends::line(&untrusted, now),
            read_private: sends::line(&private, now),
        };
        self.asked += 1;
        let ask = Ask {
            ask: format!("{turn}{SENDING_ASK}{}", self.asked),
            tool: call.unwrap_or_else(|| ticket.to_owned()),
            title: says.to_owned(),
            options: [
                (SEND, "Send it", "allow_once"),
                (KEPT, "Don't", "reject_once"),
            ]
            .map(|(id, name, kind)| AskOption {
                id: id.to_owned(),
                name: name.to_owned(),
                kind: kind.to_owned(),
            })
            .into(),
        };
        let sent = SendAsked {
            ask: ask.ask.clone(),
            outgoing: outgoing.clone(),
        };
        log(&self.stream, &sent, None);
        let id = ask.ask.clone();
        if let Some(child) = self.children.get_mut(on) {
            child.asks.push(id.clone());
        }
        let detail = sends::told(
            &outgoing.parts,
            &outgoing.read_untrusted,
            &outgoing.read_private,
        );
        let raise = approval(&self.stream, &self.provider.name, &ask, Some(detail));
        self.put(turn, ask, raise, Asker::Mozaic(ticket.to_owned()));
        Outbound::Asked(id)
    }

    fn decided_changes(
        &mut self,
        ticket: &str,
        on: &str,
        call: Option<String>,
        written: Written,
    ) -> Outbound {
        let Written {
            changes: listed,
            script,
            read: script_read,
            engine,
        } = written;
        let session_read = self.taint().untrusted;
        let untrusted = !script_read.is_empty() || session_read.is_some();
        let levels = vec![ActionLevel::Changes; listed.len()];
        let asks = self.planning() || auto::why(auto_mode(), &levels, untrusted).is_some();
        self.flush();
        let Some(turn) = self.asking_turn(on) else {
            return Outbound::Refused(
                "Your agent isn't in a turn, so nobody could be asked".to_owned(),
            );
        };
        let by = self.provider.name.clone();
        let running = Running {
            asked: asks,
            turn,
            by: by.clone(),
            changes: listed.clone(),
            engine: engine.clone(),
        };
        self.shared
            .borrow_mut()
            .going
            .insert(ticket.to_owned(), running);
        if !asks {
            return Outbound::Go;
        }
        let count = listed.len();
        let session_read =
            sends::also_read(session_read, &script_read).map(|read| sends::line(&read, now_ms()));
        let listed = ChangeList {
            by,
            changes: listed,
            script,
            script_read,
            session_read,
            engine,
        };
        self.asked += 1;
        let ask = Ask {
            ask: format!("{turn}{CHANGING_ASK}{}", self.asked),
            tool: call.unwrap_or_else(|| ticket.to_owned()),
            title: changes::title(count),
            options: changes::options(count),
        };
        let detail = changes::told(&listed);
        let asked = ChangesAsked {
            ask: ask.ask.clone(),
            listed,
        };
        log(&self.stream, &asked, None);
        let id = ask.ask.clone();
        if let Some(child) = self.children.get_mut(on) {
            child.asks.push(id.clone());
        }
        let raise = changes_approval(&self.stream, &self.provider.name, &ask, count, detail);
        self.put(turn, ask, raise, Asker::Mozaic(ticket.to_owned()));
        Outbound::Asked(id)
    }

    fn decided_save(
        &mut self,
        ticket: &str,
        on: &str,
        call: Option<String>,
        mut offer: SaveOffer,
    ) -> Outbound {
        self.flush();
        let Some(turn) = self.asking_turn(on) else {
            return Outbound::Refused(
                "Your agent isn't in a turn, so nobody could be asked".to_owned(),
            );
        };
        offer.by = self.provider.name.clone();
        offer.session_read = self
            .taint()
            .untrusted
            .map(|read| sends::line(&read, now_ms()));
        self.shared
            .borrow_mut()
            .saving
            .insert(ticket.to_owned(), offer.clone());
        self.asked += 1;
        let ask = Ask {
            ask: format!("{turn}{SAVING_ASK}{}", self.asked),
            tool: call.unwrap_or_else(|| ticket.to_owned()),
            title: saving::title(&offer),
            options: saving::options(offer.before.is_some()),
        };
        let detail = saving::told(&offer);
        let asked = SaveAsked {
            ask: ask.ask.clone(),
            offer,
        };
        log(&self.stream, &asked, None);
        let id = ask.ask.clone();
        if let Some(child) = self.children.get_mut(on) {
            child.asks.push(id.clone());
        }
        let raise = saving_approval(&self.stream, &self.provider.name, &ask, detail);
        self.put(turn, ask, raise, Asker::Mozaic(ticket.to_owned()));
        Outbound::Asked(id)
    }

    fn save(&mut self, ticket: &str, chosen: Option<&str>) {
        let offer = self.shared.borrow_mut().saving.remove(ticket);
        let verdict = match (offer, chosen) {
            (Some(offer), Some(saving::SAVE)) => match self.saved(offer) {
                Ok(()) => Outbound::Go,
                Err(why) => Outbound::Refused(why),
            },
            (_, Some(_)) => Outbound::Refused("You said not to save it".to_owned()),
            (_, None) => Outbound::Refused("The ask was closed before you answered".to_owned()),
        };
        if let Some(held) = self.shared.borrow_mut().sends.get_mut(ticket) {
            *held = verdict;
        }
    }

    fn saved(&self, offer: SaveOffer) -> Result<(), String> {
        let saved = mozaic_reactor::query(PACKAGE, &SavedScripts {})?;
        saving::still(&offer, &saved)?;
        let fact = ScriptSaved {
            script: offer.script,
            by: offer.by,
        };
        mozaic_reactor::emit(PACKAGE, &fact, None)?;
        shelf::show();
        Ok(())
    }

    fn planning(&self) -> bool {
        mozaic_reactor::query(&self.stream, &CurrentSession {})
            .ok()
            .flatten()
            .and_then(|session| session.mode)
            .is_some_and(|mode| mode == PLANNING)
    }

    fn put(&mut self, turn: u32, asked: Ask, raise: RaiseAs, asker: Asker) {
        self.shared.borrow_mut().asks.insert(
            asked.ask.clone(),
            asked
                .options
                .iter()
                .map(|option| option.id.clone())
                .collect(),
        );
        let id = asked.ask.clone();
        log(&self.stream, &PermissionAsked { turn, ask: asked }, None);
        mozaic_reactor::spawn(async move {
            say(raise).await;
        });
        self.asks.insert(id, asker);
    }

    fn child_update(&mut self, on: &str, update: &Value) {
        self.note_read(update);
        let cwd = self.last_cwd.clone();
        let meta = self.provider.meta.clone();
        let Some(child) = self.children.get_mut(on) else {
            return;
        };
        match update["sessionUpdate"].as_str() {
            Some("usage_update") => {
                if let Some(cost) = usage(update).and_then(|usage| usage.cost)
                    && child.cost != Some(cost.amount.0)
                {
                    child.cost = Some(cost.amount.0);
                    let session_id = on.to_owned();
                    log(&self.stream, &SubagentCost { session_id, cost }, None);
                }
                return;
            }
            Some("agent_message_chunk") => {
                if let Some(piece) = text(update) {
                    child.pending.push(piece);
                }
            }
            Some("tool_call") => {
                child.flush();
                let title = child.title.clone();
                let turn = child.open(title, &cwd);
                let tool = child.calls.called(turn, update, &cwd);
                child.noted(&tool.id, update);
                log(&child.strm, &ToolCalled { turn, tool }, None);
            }
            Some("tool_call_update") => {
                let Some(turn) = child.turn.as_ref().map(|opened| opened.turn) else {
                    return;
                };
                let (updated, _) = child.calls.updated(turn, update, &cwd, meta.as_ref());
                if updated.id == child.latest && updated.title.is_some() {
                    child.noted(&updated.id, update);
                }
                if worth_logging(&updated) {
                    log(&child.strm, &updated, None);
                }
            }
            _ => return,
        }
        self.remember_run(update);
        if child_due(&self.children) && self.progress_at.is_none() {
            self.progress_at = Some(Box::pin(mozaic_reactor::sleep(PROGRESS_MS)));
        }
    }

    fn report_progress(&mut self) {
        self.progress_at = None;
        for (id, child) in &mut self.children {
            child.report(id);
        }
    }

    fn ask(
        &mut self,
        on: &str,
        request: &Value,
        responder: Responder<RequestPermissionResponse>,
    ) -> Acp<()> {
        self.flush();
        let Some(turn) = self.asking_turn(on) else {
            return responder.respond(RequestPermissionResponse::new(
                RequestPermissionOutcome::Cancelled,
            ));
        };
        let child = (on != self.session_id)
            .then(|| self.children.get(on))
            .flatten()
            .map(|child| {
                let opened = child.turn.as_ref().map(|opened| opened.turn);
                (child.strm.clone(), opened, child.title.clone())
            });
        self.asked += 1;
        let ask = format!("{turn}-{}", self.asked);
        let options: Vec<AskOption> = request["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|option| AskOption {
                id: string(&option["optionId"]),
                name: string(&option["name"]),
                kind: string(&option["kind"]),
            })
            .collect();
        let tool = &request["toolCall"];
        let cwd = self.last_cwd.clone();
        let preview = previewed(&tool["rawInput"], |path| {
            std::fs::read_to_string(Path::new(&cwd).join(path)).ok()
        });
        let changes = match preview {
            Some(change) => Some(kept(vec![change])),
            None => has_diff(&tool["content"]).then(|| file_changes(&tool["content"])),
        };
        let (shown_on, shown_turn) = match &child {
            Some((strm, opened, _)) => (strm.clone(), *opened),
            None => (self.stream.clone(), Some(turn)),
        };
        if let (Some(changes), Some(shown_turn)) = (changes, shown_turn) {
            let previewed = ToolUpdated {
                turn: shown_turn,
                id: string(&tool["toolCallId"]),
                title: None,
                status: None,
                input: None,
                output: None,
                explanation: None,
                changes: Some(changes),
            };
            log(&shown_on, &previewed, None);
        }
        let asked = match &child {
            Some((_, _, title)) => Ask {
                ask: ask.clone(),
                tool: on.to_owned(),
                title: format!("{title}: {}", string(&tool["title"])),
                options,
            },
            None => Ask {
                ask: ask.clone(),
                tool: string(&tool["toolCallId"]),
                title: string(&tool["title"]),
                options,
            },
        };
        if let Some(child) = self.children.get_mut(on) {
            child.asks.push(ask.clone());
        }
        let raise = approval(&self.stream, &self.provider.name, &asked, None);
        self.put(turn, asked, raise, Asker::Claude(responder));
        Ok(())
    }

    fn answer(&mut self, ask: &str, chosen: Option<String>, request: Option<&str>) {
        let Some(asker) = self.asks.remove(ask) else {
            return;
        };
        self.shared.borrow_mut().asks.remove(ask);
        let clear = Clear {
            key: signal_key(&self.stream, ask),
        };
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(ATTENTION, &clear).await);
        });
        match asker {
            Asker::Claude(responder) => {
                let outcome = match &chosen {
                    Some(option) => RequestPermissionOutcome::Selected(
                        SelectedPermissionOutcome::new(option.clone()),
                    ),
                    None => RequestPermissionOutcome::Cancelled,
                };
                if let Err(error) = responder.respond(RequestPermissionResponse::new(outcome)) {
                    eprintln!("couldn't answer {ask}: {error}");
                }
            }
            Asker::Mozaic(ticket) if ask.contains(SAVING_ASK) => {
                self.save(&ticket, chosen.as_deref());
            }
            Asker::Mozaic(ticket) => {
                let changing = ask.contains(CHANGING_ASK);
                self.verdict(&ticket, chosen.as_deref(), changing);
            }
        }
        let Some(turn) = asked_in(ask) else {
            return;
        };
        let answered = PermissionAnswered {
            turn,
            ask: ask.to_owned(),
            chosen,
        };
        log(&self.stream, &answered, request);
    }

    fn verdict(&mut self, ticket: &str, chosen: Option<&str>, changing: bool) {
        let (yes, no) = if changing {
            (changes::MAKE, "You said not to make these changes")
        } else {
            (SEND, "You said not to send it")
        };
        let verdict = match chosen {
            Some(chosen) if chosen == yes => Outbound::Go,
            Some(_) => Outbound::Refused(no.to_owned()),
            None => Outbound::Refused("The ask was closed before you answered".to_owned()),
        };
        if let Some(held) = self.shared.borrow_mut().sends.get_mut(ticket) {
            *held = verdict;
        }
    }

    fn asking_turn(&self, on: &str) -> Option<u32> {
        self.children
            .get(on)
            .filter(|child| child.owner == self.stream)
            .map(|child| child.row)
            .or_else(|| self.current.as_ref().map(|current| current.turn))
            .or_else(|| self.held.as_ref().map(|held| held.turn))
    }

    fn cancel_asks(&mut self, spared: Option<u32>) {
        let asks: Vec<String> = self
            .asks
            .keys()
            .filter(|ask| spared.is_none_or(|turn| asked_in(ask) != Some(turn)))
            .cloned()
            .collect();
        for ask in asks {
            self.answer(&ask, None, None);
        }
    }

    fn elicit(
        &mut self,
        on: &str,
        request: &Value,
        responder: Responder<CreateElicitationResponse>,
    ) -> Acp<()> {
        self.flush();
        let turn = self.asking_turn(on);
        let ask = format!("{}-{}", turn.unwrap_or_default(), self.asked + 1);
        let Some(mut fields) = asked_questions(request, &ask) else {
            return responder.respond_with_error(agent_client_protocol::Error::method_not_found());
        };
        if self.children.contains_key(on) {
            for field in &mut fields {
                on.clone_into(&mut field.question.tool);
            }
        }
        let Some(turn) = turn else {
            return responder.respond(CreateElicitationResponse::new(ElicitationAction::Cancel));
        };
        self.asked += 1;
        for Field { question, .. } in &fields {
            self.shared
                .borrow_mut()
                .questions
                .insert(question.question.clone(), question.clone());
            let raise = question_signal(&self.stream, question);
            let asked = QuestionAsked {
                turn,
                question: question.clone(),
            };
            log(&self.stream, &asked, None);
            mozaic_reactor::spawn(async move {
                say(raise).await;
            });
        }
        let (watching, unwatched) = oneshot::channel::<()>();
        let cancellation = responder.cancellation();
        let withdrawing = self.withdrawing.clone();
        let withdrawn = ask.clone();
        mozaic_reactor::spawn(async move {
            let cancelled = Box::pin(cancellation.cancelled());
            if let Either::Left(_) = future::select(cancelled, unwatched).await {
                drop(withdrawing.unbounded_send(withdrawn));
            }
        });
        let elicited = Elicited {
            turn,
            responder,
            fields,
            answers: HashMap::new(),
            _watching: watching,
        };
        self.elicited.insert(ask, elicited);
        Ok(())
    }

    fn park(&mut self, request: &str, questions: Vec<Question>, together: bool, gather: bool) {
        self.flush();
        let joining = (!together && gather)
            .then(|| self.joinable(questions.len()))
            .flatten();
        let reply = match (joining, self.asking_turn("")) {
            (_, None) => Err("Claude isn't in a turn".to_owned()),
            (Some(card), Some(turn)) => {
                let adding = questions.len();
                self.later.claim(turn);
                self.park_all(
                    request, questions, card.turn, &card.ask, &card.tool, card.pages,
                );
                self.card = Some(OpenCard {
                    pages: card.pages + adding,
                    ..card
                });
                Ok(PARKED_JOINED.to_owned())
            }
            (None, Some(turn)) => {
                self.asked += 1;
                let ask = format!("{turn}-{}", self.asked);
                let tool = self
                    .later
                    .claim(turn)
                    .unwrap_or_else(|| format!("parked-{ask}"));
                let pages = questions.len();
                self.park_all(request, questions, turn, &ask, &tool, 0);
                self.card = Some(OpenCard {
                    ask,
                    tool,
                    turn,
                    pages,
                });
                Ok(if together { PARKED_TOGETHER } else { PARKED }.to_owned())
            }
        };
        let replied = if together {
            let reply = match reply {
                Ok(value) => AskLaterAllReply::Ok { value },
                Err(value) => AskLaterAllReply::Err { value },
            };
            mozaic_reactor::reply::<AskLaterAll>(request, &reply)
        } else {
            let reply = match reply {
                Ok(value) => AskLaterReply::Ok { value },
                Err(value) => AskLaterReply::Err { value },
            };
            mozaic_reactor::reply::<AskLater>(request, &reply)
        };
        if let Err(reason) = replied {
            eprintln!("couldn't answer `{request}`: {reason}");
        }
    }

    fn joinable(&self, adding: usize) -> Option<OpenCard> {
        let card = self.card.as_ref()?;
        let answered = (0..card.pages).any(|at| {
            let asked = mozaic_reactor::query(
                &self.stream,
                &AskedQuestion {
                    question: format!("{}-{at}", card.ask),
                },
            );
            matches!(asked, Ok(Some(found)) if found.answer.is_some())
        });
        gathers(card.pages, adding, answered).then(|| OpenCard {
            ask: card.ask.clone(),
            tool: card.tool.clone(),
            turn: card.turn,
            pages: card.pages,
        })
    }

    fn park_all(
        &self,
        request: &str,
        questions: Vec<Question>,
        turn: u32,
        ask: &str,
        tool: &str,
        first: usize,
    ) {
        for (at, mut question) in questions.into_iter().enumerate() {
            question.question = format!("{ask}-{}", first + at);
            question.tool = tool.to_owned();
            self.park_one(turn, request, question);
        }
    }

    fn park_one(&self, turn: u32, request: &str, question: Question) {
        let raise = parked_signal(&self.stream, &question);
        let key = question.question.clone();
        log(
            &self.stream,
            &QuestionAsked { turn, question },
            Some(request),
        );
        log(
            &self.stream,
            &QuestionParked {
                turn,
                question: key,
            },
            Some(request),
        );
        mozaic_reactor::spawn(async move {
            say(raise).await;
        });
    }

    fn settle_question(
        &mut self,
        ask: &str,
        question: &str,
        answer: QuestionAnswer,
        caused_by: Option<&str>,
    ) {
        let Some(elicited) = self.elicited.get_mut(ask) else {
            return;
        };
        let first = match elicited.answers.get(question) {
            Some(settled) if *settled == answer => return,
            settled => settled.is_none(),
        };
        elicited.answers.insert(question.to_owned(), answer.clone());
        if first {
            let clear = Clear {
                key: signal_key(&self.stream, question),
            };
            mozaic_reactor::spawn(async move {
                drop(mozaic_reactor::request(ATTENTION, &clear).await);
            });
        }
        let answered = QuestionAnswered {
            turn: elicited.turn,
            question: question.to_owned(),
            answer,
        };
        log(&self.stream, &answered, caused_by);
    }

    fn answer_question(&mut self, question: &str, answer: QuestionAnswer, request: &str) {
        let Some(ask) = self
            .elicited
            .iter()
            .find(|(_, elicited)| {
                elicited
                    .fields
                    .iter()
                    .any(|field| field.question.question == question)
            })
            .map(|(ask, _)| ask.clone())
        else {
            return;
        };
        self.settle_question(&ask, question, answer, Some(request));
        let done = self
            .elicited
            .get(&ask)
            .is_some_and(|elicited| elicited.answers.len() == elicited.fields.len());
        let Some(elicited) = done.then(|| self.elicited.remove(&ask)).flatten() else {
            return;
        };
        self.forget(&elicited);
        let content =
            accepted(elicited.fields.iter().filter_map(|field| {
                Some((field, elicited.answers.get(&field.question.question)?))
            }));
        let content: BTreeMap<String, ElicitationContentValue> =
            serde_json::from_value(Value::Object(content)).unwrap_or_default();
        let action = ElicitationAction::Accept(ElicitationAcceptAction::new().content(content));
        let reply = elicited
            .responder
            .respond(CreateElicitationResponse::new(action));
        if let Err(error) = reply {
            eprintln!("couldn't answer {ask}'s questions: {error}");
        }
    }

    fn withdraw(&mut self, ask: &str) {
        let waiting: Vec<String> = self.elicited.get(ask).map_or_else(Vec::new, |elicited| {
            elicited
                .fields
                .iter()
                .map(|field| field.question.question.clone())
                .filter(|question| !elicited.answers.contains_key(question))
                .collect()
        });
        for question in waiting {
            self.settle_question(ask, &question, QuestionAnswer::Cancelled, None);
        }
        let Some(elicited) = self.elicited.remove(ask) else {
            return;
        };
        self.forget(&elicited);
        let cancelled = CreateElicitationResponse::new(ElicitationAction::Cancel);
        if let Err(error) = elicited.responder.respond(cancelled) {
            eprintln!("couldn't withdraw {ask}'s questions: {error}");
        }
    }

    fn forget(&self, elicited: &Elicited) {
        let mut shared = self.shared.borrow_mut();
        for field in &elicited.fields {
            shared.questions.remove(&field.question.question);
        }
    }

    fn withdraw_all(&mut self, spared: Option<u32>) {
        let asks: Vec<String> = self
            .elicited
            .iter()
            .filter(|(_, elicited)| spared != Some(elicited.turn))
            .map(|(ask, _)| ask.clone())
            .collect();
        for ask in asks {
            self.withdraw(&ask);
        }
    }
}

fn joined(kept: SessionTaint, held: &SessionTaint) -> SessionTaint {
    SessionTaint {
        untrusted: kept.untrusted.or_else(|| held.untrusted.clone()),
        private: kept.private.or_else(|| held.private.clone()),
    }
}

fn unknown(at: u64) -> SessionTaint {
    let read = SessionRead {
        what: "something Mozaic couldn't check, as the record of this session couldn't be read"
            .to_owned(),
        at: U64(at),
    };
    SessionTaint {
        untrusted: Some(read.clone()),
        private: Some(read),
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn asked_in(ask: &str) -> Option<u32> {
    ask.split('-').next()?.parse().ok()
}

fn child_due(children: &HashMap<String, Child>) -> bool {
    children.values().any(|child| child.due)
}
