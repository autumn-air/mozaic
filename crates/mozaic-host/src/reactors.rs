use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail};
use mozaic_content::ContentRef;
use mozaic_log::{Log, NewEvent, Reader, StoredRow};
use mozaic_reply::{Answer, Reply};
use mozaic_wit_json::{REPLY_SUFFIX, reply_type};
use serde_json::{Value, json};
use ulid::Ulid;
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Engine, Store, Trap};
use wasmtime_wasi::cli::OutputFile;
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxView, WasiView};

use crate::host::package_of;
use crate::loaded::{Origin, out_of_fuel};
use crate::processes::{Launch, ProcessEvent, ProcessOutput, Processes, RunningProcess};
use crate::watching::{self, FolderWatching, Folders, Watching};
use crate::{Cache, CurrentEvent, FoldReader, Installed, Unanswered};

mod bindings {
    wasmtime::component::bindgen!({ world: "reactor", path: "../../wit/reactor.wit" });
}

use bindings::mozaic::reactor::types::{
    Answer as Answered, Command as Spawn, ContentRef as PutRef, Message, PanelWanted, SettingChange,
};
use bindings::{Reactor as Bindings, ReactorPre as BindingsPre};

const PAGE: usize = 256;
const CRASH_LIMIT: usize = 3;
const LARGE_FACT: usize = 64 * 1024;
const CRASH_WINDOW: Duration = Duration::from_secs(5 * 60);
const DAEMON: &str = "mozaicd";
const RELOADED: &str = "it was reloaded";
const STARTED: &str = "Mozaic started";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Fact,
    Live,
    Request,
    Reply,
}

pub type Check = Arc<dyn Fn(Role, &str, &Value) -> Result<(), String> + Send + Sync>;
pub type Emitted = Arc<dyn Fn(&str) + Send + Sync>;
pub type PutContent = Arc<dyn Fn(&str, Vec<u8>) -> anyhow::Result<ContentRef> + Send + Sync>;
pub type ReadContent = Arc<dyn Fn(&str) -> anyhow::Result<Option<Vec<u8>>> + Send + Sync>;
pub type ReadSettings = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
pub type SendLive = Arc<dyn Fn(&str, &str, &str) + Send + Sync>;
pub type SendNotify = Arc<dyn Fn(&str, &str, bool) + Send + Sync>;
pub type ShowPanel = Arc<dyn Fn(WantedPanel) + Send + Sync>;
pub type SaveSettings = Arc<dyn Fn(&str, Vec<(Vec<String>, String)>) -> Reply<()> + Send + Sync>;
pub type AnswerCore = Arc<dyn Fn(Asked) -> Reply<Value> + Send + Sync>;

#[derive(Clone)]
pub struct CorePackage {
    pub version: String,
    pub check: Check,
    pub answer: AnswerCore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedPanel {
    pub kind: String,
    pub args: String,
    pub key: Option<String>,
    pub beside: Option<String>,
    pub line: Option<u32>,
}

#[derive(Clone)]
pub struct Outlets {
    pub emitted: Emitted,
    pub put_content: PutContent,
    pub read_content: ReadContent,
    pub settings: ReadSettings,
    pub live: SendLive,
    pub notify: SendNotify,
    pub show_panel: ShowPanel,
    pub save_settings: SaveSettings,
    pub processes: Arc<dyn Processes>,
    pub core: HashMap<String, CorePackage>,
}

#[derive(Clone, Default)]
pub struct Claim(Arc<AtomicBool>);

impl Claim {
    pub fn take(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }
}

#[derive(Clone)]
pub struct ReactorSpec {
    pub package: String,
    pub version: String,
    pub reacts: Vec<String>,
    pub requests: Vec<String>,
    pub installed: Installed,
    pub fuel: u64,
    pub fuel_origin: Origin,
    pub check: Check,
    pub env: Vec<(String, String)>,
    pub logs: Vec<(String, String)>,
    pub claim: Claim,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub stream: String,
    pub type_name: String,
    pub payload: Value,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReactorNotice {
    Started { package: String },
    Restarted { package: String, reason: String },
    Reloaded { package: String },
    Failed { package: String, reason: String },
    Warning { package: String, reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Owner {
    package: String,
    instance: u64,
}

enum Command {
    Install(ReactorSpec, Answer<()>),
    Fuel(String, u64, Origin),
    Environment(Vec<(String, String)>),
    Request(Asked, Answer<String>),
    Committed,
    Output(Owner, u32, Vec<u8>),
    Exited(Owner, u32, Option<i32>),
    Changed(Owner, u32),
    Replied(Owner, u32, Result<String, String>),
    Stop,
}

pub struct ReactorHost {
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl ReactorHost {
    pub fn spawn(
        engine: Engine,
        cache: Cache,
        log: Arc<Log>,
        folds: FoldReader,
        logs: PathBuf,
        outlets: Outlets,
    ) -> anyhow::Result<(Self, Receiver<anyhow::Result<ReactorNotice>>)> {
        let (commands, inbox) = mpsc::channel();
        let (notices, noticed) = mpsc::channel();
        let reactors = Reactors {
            engine,
            cache,
            reader: log.reader()?,
            seen: log.committed(),
            started: log.committed(),
            log: Arc::clone(&log),
            folds,
            logs,
            outlets,
            commands: commands.clone(),
            environment: Arc::default(),
            timers: Arc::default(),
            requests: Arc::default(),
            folders: Folders::default(),
            notices,
            running: HashMap::new(),
            next_instance: 0,
            has_environment: false,
            unstarted: Vec::new(),
        };
        log.on_commit({
            let commands = commands.clone();
            move |_| commands.send(Command::Committed).is_ok()
        });
        let thread = std::thread::Builder::new()
            .name("mozaic-host reactors".into())
            .spawn(move || run(reactors, &inbox))?;
        Ok((
            ReactorHost {
                commands: Some(commands),
                thread: Some(thread),
            },
            noticed,
        ))
    }

    pub fn install(&self, spec: ReactorSpec) -> Reply<()> {
        let (answer, reply) = mozaic_reply::channel("the reactor host");
        if let Some(commands) = &self.commands {
            drop(commands.send(Command::Install(spec, answer)));
        }
        reply
    }

    pub fn set_fuel(&self, package: &str, fuel: u64, origin: Origin) {
        if let Some(commands) = &self.commands {
            drop(commands.send(Command::Fuel(package.to_owned(), fuel, origin)));
        }
    }

    pub fn set_environment(&self, environment: Vec<(String, String)>) {
        if let Some(commands) = &self.commands {
            drop(commands.send(Command::Environment(environment)));
        }
    }

    pub fn request(&self, asked: Asked) -> Reply<String> {
        let (answer, reply) = mozaic_reply::channel("the reactor host");
        if let Some(commands) = &self.commands {
            drop(commands.send(Command::Request(asked, answer)));
        }
        reply
    }
}

impl Drop for ReactorHost {
    fn drop(&mut self) {
        if let Some(commands) = self.commands.take() {
            drop(commands.send(Command::Stop));
        }
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

type Environment = Arc<Mutex<Vec<(String, String)>>>;
type Timers = Arc<Mutex<BinaryHeap<Reverse<(Instant, Owner, u32)>>>>;
type Requests = Arc<Mutex<HashMap<Ulid, Pending>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waiting {
    Queued,
    Handling(u64),
    Later {
        instance: u64,
        due: Instant,
        within: Duration,
    },
    Daemon,
}

impl Waiting {
    fn on(self, instance: u64) -> bool {
        match self {
            Waiting::Queued | Waiting::Daemon => false,
            Waiting::Handling(on) | Waiting::Later { instance: on, .. } => on == instance,
        }
    }
}

struct Pending {
    package: String,
    stream: String,
    type_name: String,
    version: String,
    answer: Answer<String>,
    waiting: Waiting,
}

impl Pending {
    fn settle(self, log: &Log, request: Ulid, source: &str, reply: &Value) {
        let written = log
            .append(NewEvent {
                stream: &self.stream,
                source,
                caused_by: Some(request),
                type_name: &reply_type(&self.type_name),
                version: &self.version,
                payload: reply,
            })
            .wait();
        self.answer.send(written.map(|_| reply.to_string()));
    }

    fn fail(self, log: &Log, request: Ulid, reason: &str) {
        self.settle(log, request, DAEMON, &failed_reply(reason));
    }
}

pub fn failed_reply(reason: &str) -> Value {
    json!({"_tag": "failed", "value": reason})
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Guest {
    wasi: WasiCtx,
    table: ResourceTable,
    owner: Owner,
    version: String,
    logs: HashMap<String, String>,
    check: Check,
    log: Arc<Log>,
    folds: FoldReader,
    outlets: Outlets,
    commands: Sender<Command>,
    environment: Environment,
    timers: Timers,
    requests: Requests,
    stderr: PathBuf,
    children: HashMap<u32, Box<dyn RunningProcess>>,
    next_process: u32,
    next_timer: u32,
    watches: HashMap<u32, Watching>,
    folders: Folders,
    folder_watches: HashMap<u32, FolderWatching>,
    next_watch: u32,
    next_asked: u32,
    large: BTreeSet<String>,
}

impl WasiView for Guest {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl bindings::mozaic::reactor::types::Host for Guest {}

impl bindings::mozaic::reactor::host::Host for Guest {
    fn live(&mut self, stream: String, type_name: String, payload: String) -> Result<(), String> {
        let package = &self.owner.package;
        if type_name.split('/').next() != Some(package) {
            return Err(format!(
                "a reactor sends only its own package's live updates, and `{type_name}` isn't one of `{package}`'s"
            ));
        }
        let value: Value = serde_json::from_str(&payload).map_err(|error| error.to_string())?;
        (self.check)(Role::Live, &type_name, &value)?;
        (self.outlets.live)(&stream, &type_name, &payload);
        Ok(())
    }

    fn notify(&mut self, title: String, body: String, bounce: bool) {
        (self.outlets.notify)(&title, &body, bounce);
    }

    fn show_panel(&mut self, wanted: PanelWanted) {
        let package = &self.owner.package;
        let kind = wanted
            .panel
            .map_or_else(|| package.clone(), |panel| format!("{package}/{panel}"));
        (self.outlets.show_panel)(WantedPanel {
            kind,
            args: wanted.args,
            key: wanted.key,
            beside: wanted.beside,
            line: wanted.line,
        });
    }

    fn save_settings(&mut self, changes: Vec<SettingChange>) -> Result<(), String> {
        let changes = changes
            .into_iter()
            .map(|change| (change.key, change.value))
            .collect();
        (self.outlets.save_settings)(&self.owner.package, changes)
            .wait()
            .map_err(|error| format!("{error:#}"))
    }

    fn put_content(&mut self, kind: String, bytes: Vec<u8>) -> Result<PutRef, String> {
        let kind = format!("{}/{kind}", self.owner.package);
        let stored =
            (self.outlets.put_content)(&kind, bytes).map_err(|error| format!("{error:#}"))?;
        Ok(PutRef {
            hash: stored.hash,
            bytes: stored.bytes,
        })
    }

    fn read_content(&mut self, content: PutRef) -> Result<Vec<u8>, String> {
        (self.outlets.read_content)(&content.hash)
            .map_err(|error| format!("{error:#}"))?
            .ok_or_else(|| format!("content `{}` is gone", content.hash))
    }

    fn settings(&mut self) -> Result<String, String> {
        let package = &self.owner.package;
        (self.outlets.settings)(package).ok_or_else(|| format!("`{package}` declares no settings"))
    }

    fn spawn(&mut self, command: Spawn) -> u32 {
        let process = self.next_process;
        self.next_process += 1;
        match self.start(&command, process) {
            Ok(child) => {
                self.children.insert(process, child);
            }
            Err(error) => {
                self.note(&format!("couldn't start `{}`: {error:#}", command.program));
                drop(
                    self.commands
                        .send(Command::Exited(self.owner.clone(), process, None)),
                );
            }
        }
        process
    }

    fn write(&mut self, process: u32, bytes: Vec<u8>) {
        if let Some(child) = self.children.get_mut(&process) {
            child.write(&bytes);
        }
    }

    fn kill(&mut self, process: u32) {
        if let Some(child) = self.children.get_mut(&process) {
            child.kill();
        }
    }

    fn set_timer(&mut self, ms: u32) -> u32 {
        let timer = self.next_timer;
        self.next_timer += 1;
        let due = Instant::now() + Duration::from_millis(u64::from(ms));
        locked(&self.timers).push(Reverse((due, self.owner.clone(), timer)));
        timer
    }

    fn watch(&mut self, path: String) -> u32 {
        let watcher = self.next_watch;
        self.next_watch += 1;
        let (commands, owner) = (self.commands.clone(), self.owner.clone());
        let changed = move || drop(commands.send(Command::Changed(owner.clone(), watcher)));
        match watching::watch(Path::new(&path), changed) {
            Ok(watching) => {
                self.watches.insert(watcher, watching);
            }
            Err(error) => self.note(&format!("couldn't watch {path}: {error:#}")),
        }
        watcher
    }

    fn request(&mut self, stream: String, type_name: String, payload: String) -> u32 {
        let asked = self.next_asked;
        self.next_asked += 1;
        let (commands, owner) = (self.commands.clone(), self.owner.clone());
        let payload = match serde_json::from_str(&payload) {
            Ok(payload) => payload,
            Err(error) => {
                drop(commands.send(Command::Replied(owner, asked, Err(error.to_string()))));
                return asked;
            }
        };
        let (answer, reply) = mozaic_reply::channel("a reactor's request");
        drop(self.commands.send(Command::Request(
            Asked {
                stream,
                type_name,
                payload,
                source: self.owner.package.clone(),
            },
            answer,
        )));
        let waiting = std::thread::Builder::new()
            .name("mozaic-host reactor request".into())
            .spawn(move || {
                let replied = reply.wait().map_err(|error| format!("{error:#}"));
                drop(commands.send(Command::Replied(owner, asked, replied)));
            });
        if let Err(error) = waiting {
            self.note(&format!("couldn't wait for a request's answer: {error}"));
        }
        asked
    }

    fn unwatch(&mut self, watcher: u32) {
        self.watches.remove(&watcher);
        self.folder_watches.remove(&watcher);
    }

    fn watch_folder(&mut self, path: String) -> u32 {
        let watcher = self.next_watch;
        self.next_watch += 1;
        let (commands, owner) = (self.commands.clone(), self.owner.clone());
        let changed = move || drop(commands.send(Command::Changed(owner.clone(), watcher)));
        match self.folders.watch(Path::new(&path), changed) {
            Ok(watching) => {
                self.folder_watches.insert(watcher, watching);
            }
            Err(error) => self.note(&format!("couldn't watch {path}: {error:#}")),
        }
        watcher
    }

    fn changes(&mut self, watcher: u32) -> Vec<String> {
        self.folder_watches
            .get(&watcher)
            .map(FolderWatching::changes)
            .unwrap_or_default()
    }

    fn emit(
        &mut self,
        stream: String,
        type_name: String,
        payload: String,
        caused_by: Option<String>,
    ) -> Result<(), String> {
        let package = &self.owner.package;
        let version = if type_name.split('/').next() == Some(package) {
            &self.version
        } else {
            self.logs.get(&type_name).ok_or_else(|| {
                format!(
                    "a reactor logs its own package's facts and those its WIT lists in `logs`, and `{type_name}` is neither for `{package}`"
                )
            })?
        };
        let bytes = payload.len();
        let payload: Value = serde_json::from_str(&payload).map_err(|error| error.to_string())?;
        (self.check)(Role::Fact, &type_name, &payload)?;
        let caused_by = caused_by
            .map(|id| {
                id.parse::<Ulid>()
                    .map_err(|error| format!("`{id}` isn't an event id: {error}"))
            })
            .transpose()?;
        self.log
            .append(NewEvent {
                stream: &stream,
                source: package,
                caused_by,
                type_name: &type_name,
                version,
                payload: &payload,
            })
            .wait()
            .map_err(|error| format!("{error:#}"))?;
        (self.outlets.emitted)(&stream);
        if bytes > LARGE_FACT && self.large.insert(type_name.clone()) {
            self.note(&format!(
                "a `{type_name}` was {} KB, more than the {} KB a fact should hold; put large output in the content store with mozaic_reactor::content::put and log its content-ref",
                bytes / 1024,
                LARGE_FACT / 1024
            ));
        }
        Ok(())
    }

    fn query(&mut self, stream: String, name: String, args: String) -> Result<String, String> {
        let package = name.split('/').next().unwrap_or(&name);
        match self.folds.query(package, &stream, &name, &args).wait() {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(Unanswered::Failed(reason))) => Err(reason),
            Ok(Err(Unanswered::Stopped(failed))) => Err(failed.reason),
            Err(error) => Err(format!("{error:#}")),
        }
    }

    fn reply(&mut self, request: String, reply: String) -> Result<(), String> {
        let id: Ulid = request
            .parse()
            .map_err(|error| format!("`{request}` isn't a request id: {error}"))?;
        let reply: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
        let mut requests = locked(&self.requests);
        let Some(pending) = requests
            .get(&id)
            .filter(|pending| pending.package == self.owner.package)
        else {
            return Err(format!(
                "`{request}` isn't waiting for {}'s answer",
                self.owner.package
            ));
        };
        match pending.waiting {
            Waiting::Later { instance, .. } if instance == self.owner.instance => {
                (self.check)(Role::Reply, &pending.type_name, &reply)?;
            }
            Waiting::Handling(_) => {
                return Err(format!(
                    "answer `{}` by returning it from its handler; `reply` is for a request whose handler returned Later",
                    pending.type_name
                ));
            }
            Waiting::Queued | Waiting::Later { .. } | Waiting::Daemon => {
                return Err(format!(
                    "`{request}` isn't waiting for this instance of {}",
                    self.owner.package
                ));
            }
        }
        if let Some(pending) = requests.remove(&id) {
            drop(requests);
            pending.settle(&self.log, id, &self.owner.package, &reply);
        }
        Ok(())
    }
}

impl Guest {
    fn start(&self, command: &Spawn, process: u32) -> anyhow::Result<Box<dyn RunningProcess>> {
        let env = locked(&self.environment)
            .iter()
            .cloned()
            .chain(command.env.iter().cloned())
            .collect();
        let (commands, owner) = (self.commands.clone(), self.owner.clone());
        let output = ProcessOutput::new(move |event| {
            let message = match event {
                ProcessEvent::Output(bytes) => Command::Output(owner.clone(), process, bytes),
                ProcessEvent::Exited(code) => Command::Exited(owner.clone(), process, code),
            };
            commands.send(message).is_ok()
        });
        let launch = Launch {
            name: format!("mozaic-host {} process {process}", self.owner.package),
            program: command.program.clone(),
            args: command.args.clone(),
            cwd: command.cwd.clone(),
            env,
            stderr: self.stderr_file().ok(),
            terminal: command.terminal.clone(),
        };
        self.outlets.processes.start(launch, output)
    }

    fn stderr_file(&self) -> std::io::Result<File> {
        open_log(&self.stderr)
    }

    fn note(&self, line: &str) {
        note(&self.stderr, line);
    }

    fn forget_child(&mut self, process: u32) {
        self.children.remove(&process);
    }

    fn stop_children(&mut self) {
        for child in self.children.values_mut() {
            child.kill();
        }
    }
}

fn linker(engine: &Engine) -> wasmtime::Result<Linker<Guest>> {
    let mut linker = Linker::new(engine);
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
    Bindings::add_to_linker::<Guest, HasSelf<Guest>>(&mut linker, |guest| guest)?;
    Ok(linker)
}

pub(crate) fn fits(engine: &Engine, component: &Component) -> wasmtime::Result<()> {
    BindingsPre::new(linker(engine)?.instantiate_pre(component)?).map(drop)
}

struct Running {
    spec: ReactorSpec,
    store: Store<Guest>,
    bindings: Bindings,
    instance: u64,
    crashes: VecDeque<Instant>,
}

impl Running {
    fn handle(&mut self, message: &Message) -> wasmtime::Result<Result<Option<Answered>, String>> {
        self.store.set_fuel(self.spec.fuel)?;
        self.bindings.call_handle(&mut self.store, message)
    }

    fn crash(&self, trap: &wasmtime::Error) -> String {
        match trap.downcast_ref::<Trap>() {
            Some(Trap::OutOfFuel) => out_of_fuel(self.spec.fuel, self.spec.fuel_origin),
            _ => format!("{trap:#}"),
        }
    }
}

enum Called {
    Answered(Option<Answered>),
    Refused(String),
    Crashed,
    Gone,
}

struct Reactors {
    engine: Engine,
    cache: Cache,
    log: Arc<Log>,
    reader: Reader,
    folds: FoldReader,
    logs: PathBuf,
    outlets: Outlets,
    commands: Sender<Command>,
    environment: Environment,
    timers: Timers,
    requests: Requests,
    folders: Folders,
    notices: Sender<anyhow::Result<ReactorNotice>>,
    running: HashMap<String, Running>,
    next_instance: u64,
    seen: u64,
    started: u64,
    has_environment: bool,
    unstarted: Vec<Owner>,
}

impl Reactors {
    fn install(&mut self, spec: ReactorSpec) -> anyhow::Result<()> {
        if !self.running.contains_key(&spec.package) {
            self.sweep(&spec)?;
        }
        let running = self.start(spec, VecDeque::new())?;
        if !running.spec.claim.take() {
            bail!("it was given up before it was ready");
        }
        let fresh = Owner {
            package: running.spec.package.clone(),
            instance: running.instance,
        };
        match self.running.insert(fresh.package.clone(), running) {
            Some(old) => {
                self.retire(old, Some(&format!("{} was reloaded", fresh.package)));
                self.notice(ReactorNotice::Reloaded {
                    package: fresh.package.clone(),
                });
                self.call(&fresh, Message::Restarted(RELOADED.to_owned()));
            }
            None => {
                self.notice(ReactorNotice::Started {
                    package: fresh.package.clone(),
                });
                if self.has_environment {
                    self.call(&fresh, Message::Restarted(STARTED.to_owned()));
                } else {
                    self.unstarted.push(fresh);
                }
            }
        }
        Ok(())
    }

    fn set_fuel(&mut self, package: &str, fuel: u64, origin: Origin) {
        if let Some(running) = self.running.get_mut(package) {
            running.spec.fuel = fuel;
            running.spec.fuel_origin = origin;
        }
    }

    fn start_waiting(&mut self) {
        for owner in std::mem::take(&mut self.unstarted) {
            self.call(&owner, Message::Restarted(STARTED.to_owned()));
        }
    }

    fn sweep(&self, spec: &ReactorSpec) -> anyhow::Result<()> {
        let unanswered = self
            .reader
            .unanswered(&spec.requests, REPLY_SUFFIX, self.started)?;
        let reason = failed_reply(&format!("mozaicd stopped before {} answered", spec.package));
        let types: Vec<String> = unanswered
            .iter()
            .map(|row| reply_type(&row.type_name))
            .collect();
        self.log
            .append_all(
                unanswered
                    .iter()
                    .zip(&types)
                    .map(|(row, type_name)| NewEvent {
                        stream: &row.stream,
                        source: DAEMON,
                        caused_by: Some(row.id),
                        type_name,
                        version: &spec.version,
                        payload: &reason,
                    }),
            )
            .wait()?;
        Ok(())
    }

    fn ask_core(&self, package: &str, core: &CorePackage, asked: Asked, answer: Answer<String>) {
        if let Err(reason) = (core.check)(Role::Request, &asked.type_name, &asked.payload) {
            return answer.send(Err(anyhow::Error::msg(reason)));
        }
        let logged = self
            .log
            .append(NewEvent {
                stream: &asked.stream,
                source: &asked.source,
                caused_by: None,
                type_name: &asked.type_name,
                version: &core.version,
                payload: &asked.payload,
            })
            .wait();
        let request = match logged {
            Ok(stored) => stored.id,
            Err(error) => return answer.send(Err(error)),
        };
        let pending = Pending {
            package: package.to_owned(),
            stream: asked.stream.clone(),
            type_name: asked.type_name.clone(),
            version: core.version.clone(),
            answer,
            waiting: Waiting::Daemon,
        };
        let reply = (core.answer)(asked);
        let log = Arc::clone(&self.log);
        let waiting = std::thread::Builder::new()
            .name("mozaic-host core request".into())
            .spawn(move || match reply.wait() {
                Ok(reply) => pending.settle(&log, request, DAEMON, &reply),
                Err(error) => pending.fail(&log, request, &format!("{error:#}")),
            });
        if let Err(error) = waiting {
            eprintln!("mozaic-host: couldn't wait for a core request's answer: {error}");
        }
    }

    fn ask(&self, asked: Asked, answer: Answer<String>) {
        let package = package_of(&asked.type_name);
        if let Some(core) = self.outlets.core.get(package) {
            let package = package.to_owned();
            return self.ask_core(&package, core, asked, answer);
        }
        let Some(running) = self.running.get(package) else {
            return answer.send(Err(anyhow!(
                "nothing answers `{}`: {package} has no running reactor",
                asked.type_name
            )));
        };
        if let Err(reason) = (running.spec.check)(Role::Request, &asked.type_name, &asked.payload) {
            return answer.send(Err(anyhow::Error::msg(reason)));
        }
        let version = running.spec.version.clone();
        let logged = self
            .log
            .append(NewEvent {
                stream: &asked.stream,
                source: &asked.source,
                caused_by: None,
                type_name: &asked.type_name,
                version: &version,
                payload: &asked.payload,
            })
            .wait();
        match logged {
            Ok(stored) => {
                locked(&self.requests).insert(
                    stored.id,
                    Pending {
                        package: package.to_owned(),
                        stream: asked.stream,
                        type_name: asked.type_name,
                        version,
                        answer,
                        waiting: Waiting::Queued,
                    },
                );
            }
            Err(error) => answer.send(Err(error)),
        }
    }

    fn start(&mut self, spec: ReactorSpec, crashes: VecDeque<Instant>) -> anyhow::Result<Running> {
        let component = self.cache.load(&spec.installed)?;
        let linker = linker(&self.engine)?;
        let stderr = stderr_log(&self.logs, &spec.package);
        let mut wasi = WasiCtx::builder();
        match open_log(&stderr) {
            Ok(file) => wasi.stderr(OutputFile::new(file)),
            Err(_) => wasi.inherit_stderr(),
        };
        wasi.envs(&spec.env);
        let wasi = wasi.preopened_dir("/", "/", FsPerms::ReadWrite)?.build();
        let instance = self.next_instance;
        self.next_instance += 1;
        let guest = Guest {
            wasi,
            table: ResourceTable::new(),
            owner: Owner {
                package: spec.package.clone(),
                instance,
            },
            version: spec.version.clone(),
            logs: spec.logs.iter().cloned().collect(),
            check: Arc::clone(&spec.check),
            log: Arc::clone(&self.log),
            folds: self.folds.clone(),
            outlets: self.outlets.clone(),
            commands: self.commands.clone(),
            environment: Arc::clone(&self.environment),
            timers: Arc::clone(&self.timers),
            requests: Arc::clone(&self.requests),
            stderr,
            children: HashMap::new(),
            next_process: 0,
            next_timer: 0,
            watches: HashMap::new(),
            folders: self.folders.clone(),
            folder_watches: HashMap::new(),
            next_watch: 0,
            next_asked: 0,
            large: BTreeSet::new(),
        };
        let mut store = Store::new(&self.engine, guest);
        store.set_fuel(spec.fuel)?;
        let bindings = Bindings::instantiate(&mut store, &component, &linker)?;
        Ok(Running {
            spec,
            store,
            bindings,
            instance,
            crashes,
        })
    }

    fn retire(&self, mut old: Running, why: Option<&str>) {
        old.store.data_mut().stop_children();
        locked(&self.timers).retain(|Reverse((_, owner, _))| owner.instance != old.instance);
        if let Some(why) = why {
            self.fail_where(why, |pending| pending.waiting.on(old.instance));
        }
    }

    fn fail(&self, request: Ulid, reason: &str) {
        let pending = locked(&self.requests).remove(&request);
        if let Some(pending) = pending {
            pending.fail(&self.log, request, reason);
        }
    }

    fn fail_where(&self, reason: &str, which: impl Fn(&Pending) -> bool) {
        let failing: Vec<(Ulid, Pending)> = locked(&self.requests)
            .extract_if(|_, pending| which(pending))
            .collect();
        for (request, pending) in failing {
            pending.fail(&self.log, request, reason);
        }
    }

    fn deliver(&mut self, owner: &Owner, message: Message) {
        self.call(owner, message);
    }

    fn deliver_exit(&mut self, owner: &Owner, process: u32, code: Option<i32>) {
        if let Some(running) = self
            .running
            .get_mut(&owner.package)
            .filter(|running| running.instance == owner.instance)
        {
            running.store.data_mut().forget_child(process);
        }
        self.deliver(owner, Message::Exited((process, code)));
    }

    fn call(&mut self, owner: &Owner, message: Message) -> Called {
        let Some(running) = self.running.get_mut(&owner.package) else {
            return Called::Gone;
        };
        if running.instance != owner.instance {
            return Called::Gone;
        }
        match running.handle(&message) {
            Ok(Ok(answer)) => Called::Answered(answer),
            Ok(Err(reason)) => {
                self.notice(ReactorNotice::Warning {
                    package: owner.package.clone(),
                    reason: reason.clone(),
                });
                Called::Refused(reason)
            }
            Err(trap) => {
                let crash = running.crash(&trap);
                if let Some(fresh) = self.restart(&owner.package, &crash) {
                    self.call(&fresh, Message::Restarted(crash));
                }
                Called::Crashed
            }
        }
    }

    fn deliver_request(&mut self, owner: &Owner, request: Ulid, envelope: String) {
        let type_name = {
            let mut requests = locked(&self.requests);
            let Some(pending) = requests
                .get_mut(&request)
                .filter(|pending| pending.waiting == Waiting::Queued)
            else {
                return;
            };
            pending.waiting = Waiting::Handling(owner.instance);
            pending.type_name.clone()
        };
        let package = &owner.package;
        match self.call(owner, Message::Event(envelope)) {
            Called::Answered(Some(Answered::Now(reply))) => self.answer_now(owner, request, &reply),
            Called::Answered(Some(Answered::Later(ms))) => {
                let within = Duration::from_millis(u64::from(ms));
                if let Some(pending) = locked(&self.requests).get_mut(&request) {
                    pending.waiting = Waiting::Later {
                        instance: owner.instance,
                        due: Instant::now() + within,
                        within,
                    };
                }
            }
            Called::Answered(None) => {
                self.fail(
                    request,
                    &format!("{package} gave no answer to `{type_name}`"),
                );
            }
            Called::Refused(reason) => self.fail(request, &reason),
            Called::Crashed | Called::Gone => {
                self.fail(request, &format!("{package} stopped before it answered"));
            }
        }
    }

    fn answer_now(&self, owner: &Owner, request: Ulid, reply: &str) {
        let Some(pending) = locked(&self.requests).remove(&request) else {
            return;
        };
        let Some(check) = self
            .running
            .get(&owner.package)
            .map(|running| Arc::clone(&running.spec.check))
        else {
            return pending.fail(&self.log, request, "the reactor stopped while answering");
        };
        let checked = serde_json::from_str::<Value>(reply)
            .map_err(|error| error.to_string())
            .and_then(|reply| check(Role::Reply, &pending.type_name, &reply).map(|()| reply));
        match checked {
            Ok(reply) => pending.settle(&self.log, request, &owner.package, &reply),
            Err(reason) => {
                let reason = format!("{}'s answer isn't valid: {reason}", owner.package);
                self.notice(ReactorNotice::Warning {
                    package: owner.package.clone(),
                    reason: reason.clone(),
                });
                pending.fail(&self.log, request, &reason);
            }
        }
    }

    fn expire_requests(&self) {
        let now = Instant::now();
        let expired: Vec<(Ulid, Pending)> = locked(&self.requests)
            .extract_if(
                |_, pending| matches!(pending.waiting, Waiting::Later { due, .. } if due <= now),
            )
            .collect();
        for (request, pending) in expired {
            let Waiting::Later { within, .. } = pending.waiting else {
                continue;
            };
            let reason = format!(
                "{} said it would answer within {} s and didn't",
                pending.package,
                within.as_secs_f32()
            );
            pending.fail(&self.log, request, &reason);
        }
    }

    fn restart(&mut self, package: &str, crash: &str) -> Option<Owner> {
        let old = self.running.remove(package)?;
        let spec = old.spec.clone();
        let mut crashes = old.crashes.clone();
        self.retire(old, Some(&format!("{package} crashed: {crash}")));
        let now = Instant::now();
        crashes.retain(|at| now.duration_since(*at) < CRASH_WINDOW);
        crashes.push_back(now);
        if crashes.len() >= CRASH_LIMIT {
            self.stopped(
                package,
                format!(
                    "it crashed {CRASH_LIMIT} times within {} minutes, so it stays stopped. The last crash: {crash}",
                    CRASH_WINDOW.as_secs() / 60
                ),
            );
            return None;
        }
        match self.start(spec, crashes) {
            Ok(running) => {
                let fresh = Owner {
                    package: package.to_owned(),
                    instance: running.instance,
                };
                self.running.insert(package.to_owned(), running);
                self.record(package, &format!("crashed and restarted: {crash}"));
                self.notice(ReactorNotice::Restarted {
                    package: package.to_owned(),
                    reason: crash.to_owned(),
                });
                Some(fresh)
            }
            Err(error) => {
                self.stopped(
                    package,
                    format!("it crashed ({crash}) and couldn't start again: {error:#}"),
                );
                None
            }
        }
    }

    fn stopped(&self, package: &str, reason: String) {
        self.fail_where(&format!("{package} stopped: {reason}"), |pending| {
            pending.package == package
        });
        self.record(package, &format!("stopped: {reason}"));
        self.notice(ReactorNotice::Failed {
            package: package.to_owned(),
            reason,
        });
    }

    fn notice(&self, notice: ReactorNotice) {
        drop(self.notices.send(Ok(notice)));
    }

    fn record(&self, package: &str, what: &str) {
        eprintln!("{DAEMON}: {package} {what}");
        note(&stderr_log(&self.logs, package), what);
    }

    fn hearing(&self, type_name: &str) -> Vec<(Owner, bool)> {
        self.running
            .iter()
            .filter_map(|(package, running)| {
                let request = running.spec.requests.iter().any(|asked| asked == type_name);
                let heard = running.spec.reacts.iter().any(|heard| heard == type_name);
                let owner = Owner {
                    package: package.clone(),
                    instance: running.instance,
                };
                (request || heard).then_some((owner, request))
            })
            .collect()
    }

    fn current(&self, row: StoredRow) -> anyhow::Result<CurrentEvent> {
        let package = package_of(&row.type_name);
        match self.outlets.core.get(package) {
            Some(core) if row.version == core.version => CurrentEvent::new(row),
            Some(core) => Err(anyhow!(
                "`{package}` is at {}, and nothing upcasts its {} events",
                core.version,
                row.version
            )),
            None => self
                .folds
                .read_current(row)
                .wait()
                .and_then(|current| current.map_err(anyhow::Error::msg)),
        }
    }

    fn pull(&mut self) -> anyhow::Result<()> {
        let committed = self.log.committed();
        if committed <= self.seen {
            return Ok(());
        }
        let types: Vec<String> = self
            .running
            .values()
            .flat_map(|running| {
                running
                    .spec
                    .reacts
                    .iter()
                    .chain(&running.spec.requests)
                    .cloned()
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        loop {
            #[expect(
                clippy::disallowed_methods,
                reason = "each row is upcast through the fold host before a reactor hears it"
            )]
            let rows = self.reader.since(self.seen, &types, PAGE)?;
            let Some(last) = rows.last().map(|row| row.seq) else {
                break;
            };
            for row in rows {
                let hearing = self.hearing(&row.type_name);
                let (type_name, id) = (row.type_name.clone(), row.id);
                match self.current(row) {
                    Ok(current) => {
                        for (owner, request) in &hearing {
                            let envelope = current.envelope().to_owned();
                            if *request {
                                self.deliver_request(owner, id, envelope);
                            } else {
                                self.deliver(owner, Message::Event(envelope));
                            }
                        }
                    }
                    Err(error) => {
                        let reason = format!("couldn't upcast a `{type_name}`: {error:#}");
                        self.fail(id, &reason);
                        for (owner, _) in hearing {
                            self.notice(ReactorNotice::Warning {
                                package: owner.package,
                                reason: reason.clone(),
                            });
                        }
                    }
                }
            }
            self.seen = last;
        }
        self.seen = self.seen.max(committed);
        Ok(())
    }

    fn catch_up(&mut self) {
        if let Err(error) = self.pull() {
            drop(self.notices.send(Err(error)));
        }
    }

    fn next_wake(&self) -> Option<Instant> {
        let timer = locked(&self.timers).peek().map(|Reverse((due, ..))| *due);
        let deadline = locked(&self.requests)
            .values()
            .filter_map(|pending| match pending.waiting {
                Waiting::Later { due, .. } => Some(due),
                Waiting::Queued | Waiting::Handling(_) | Waiting::Daemon => None,
            })
            .min();
        timer.into_iter().chain(deadline).min()
    }

    fn fire_due_timers(&mut self) {
        loop {
            let due = {
                let mut timers = locked(&self.timers);
                match timers.peek() {
                    Some(Reverse((due, ..))) if *due <= Instant::now() => timers.pop(),
                    _ => None,
                }
            };
            let Some(Reverse((_, owner, timer))) = due else {
                return;
            };
            self.deliver(&owner, Message::Timer(timer));
        }
    }

    fn stop(&mut self) {
        for running in std::mem::take(&mut self.running).into_values() {
            self.retire(running, None);
        }
    }
}

pub fn stderr_log(logs: &Path, package: &str) -> PathBuf {
    logs.join(format!("{}.log", package.replace(':', "-")))
}

fn note(log: &Path, line: &str) {
    if let Ok(mut file) = open_log(log) {
        drop(writeln!(file, "mozaicd: {line}"));
    }
}

fn open_log(path: &Path) -> std::io::Result<File> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

fn run(mut reactors: Reactors, inbox: &Receiver<Command>) {
    loop {
        let command = match reactors.next_wake() {
            Some(due) => inbox.recv_timeout(due.saturating_duration_since(Instant::now())),
            None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match command {
            Ok(Command::Install(spec, answer)) => answer.send(reactors.install(spec)),
            Ok(Command::Fuel(package, fuel, origin)) => reactors.set_fuel(&package, fuel, origin),
            Ok(Command::Environment(environment)) => {
                *locked(&reactors.environment) = environment;
                reactors.has_environment = true;
                reactors.start_waiting();
                reactors.catch_up();
            }
            Ok(Command::Request(asked, answer)) => reactors.ask(asked, answer),
            Ok(Command::Committed) if reactors.has_environment => reactors.catch_up(),
            Ok(Command::Committed) => {}
            Ok(Command::Output(owner, process, bytes)) => {
                reactors.deliver(&owner, Message::Output((process, bytes)));
            }
            Ok(Command::Exited(owner, process, code)) => {
                reactors.deliver_exit(&owner, process, code);
            }
            Ok(Command::Changed(owner, watcher)) => {
                reactors.deliver(&owner, Message::Changed(watcher));
            }
            Ok(Command::Replied(owner, asked, replied)) => {
                reactors.deliver(&owner, Message::Replied((asked, replied)));
            }
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        reactors.fire_due_timers();
        reactors.expire_requests();
    }
    reactors.stop();
}
