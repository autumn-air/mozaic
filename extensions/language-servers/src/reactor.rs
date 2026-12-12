use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use mozaic_file::{FileOpened, FilePreviewed, Path as FilePath};
use mozaic_reactor::{Command, Process, Restarted, Watch};
use mozaic_wit_json::{Answer, Event};
use mozaic_workspace::{PanelRemoved, Workspaces};
use serde_json::Value;

use crate::frames::{Framer, frame};
use crate::lsp;
use crate::mozaic_language_servers::{
    Document, DocumentClosed, DocumentOpened, GoToDefinition, GoToDefinitionReply, Hover,
    HoverReply, Problem, ProblemsPublished, Reactor, References, ReferencesReply, ReferencesShown,
    Reported, Restart, RestartReply, Server, ServerMissing, ServerStarted, ServerStopped,
    ServersLost, Settings, ShowReferences, ShowReferencesReply, Start, StartReply, Stop, StopReply,
    StoppedWhy,
};
use crate::references;
use crate::servers::{self, Entry};

const STREAM: &str = crate::mozaic_language_servers::PACKAGE;
const WORKSPACES: &str = mozaic_workspace::PACKAGE;
const FILE_PANEL: &str = mozaic_file::PACKAGE;
const LOGIN_SHELL: &str = "/bin/zsh";
const INITIALIZE: i64 = 1;
const IDLE_CHECK_MS: u32 = 30_000;
const ADOPT_AFTER_MS: u32 = 3_000;
const KILL_AFTER_MS: u32 = 1_500;
const ANSWER_WITHIN: Duration = Duration::from_secs(10);
const MOST_ASKED: usize = 64;
const MOST_SHOWN_BYTES: u64 = 1024 * 1024;

enum Question {
    Hover,
    Definition,
    References {
        path: String,
        line: u32,
        column: u32,
    },
}

struct Asked {
    request: String,
    question: Question,
}

struct Wanted {
    entry: Entry,
    server: Server,
}

struct Live {
    process: Process,
    next_id: i64,
    ready: bool,
}

struct Open {
    server: String,
    language_id: String,
    version: i64,
    sent: bool,
    watch: Watch,
}

#[derive(Default)]
struct Hub {
    live: HashMap<String, Live>,
    used: HashMap<String, u64>,
    wanted: HashMap<String, Wanted>,
    documents: HashMap<String, Open>,
    panels: HashMap<String, String>,
    published: HashMap<String, Vec<Problem>>,
    asked: HashMap<(String, i64), Asked>,
    said_missing: HashSet<String>,
    held_off: HashSet<String>,
}

type Shared = Rc<RefCell<Hub>>;

#[derive(Default)]
pub struct Keeper {
    hub: Shared,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn settings() -> Settings {
    mozaic_reactor::settings_or(Settings::defaults)
}

fn say<F: mozaic_wit_json::Fact>(fact: &F) {
    if let Err(reason) = mozaic_reactor::emit(STREAM, fact, None) {
        eprintln!("couldn't record a fact: {reason}");
    }
}

fn send(process: Process, message: &Value) {
    process.write(&frame(message));
}

impl Restarted for Keeper {
    fn restarted(&mut self, reason: &str) -> Result<(), String> {
        say(&ServersLost {
            reason: reason.to_owned(),
        });
        mozaic_reactor::spawn(follow_idle(Rc::clone(&self.hub)));
        mozaic_reactor::spawn(adopt_panels(Rc::clone(&self.hub)));
        Ok(())
    }
}

impl Keeper {
    fn opened(&self, panel: String, path: String) {
        track(&self.hub, panel, path);
    }
}

impl Reactor for Keeper {
    fn file_opened(&mut self, event: Event<FileOpened>) -> Result<(), String> {
        self.opened(event.stream, event.payload.file.path);
        Ok(())
    }

    fn file_previewed(&mut self, event: Event<FilePreviewed>) -> Result<(), String> {
        self.opened(event.stream, event.payload.file.path);
        Ok(())
    }

    fn panel_removed(&mut self, event: Event<PanelRemoved>) -> Result<(), String> {
        let released = self.hub.borrow_mut().panels.remove(&event.payload.panel);
        if let Some(path) = released {
            release(&self.hub, &path);
        }
        Ok(())
    }

    fn restart(&mut self, event: Event<Restart>) -> Result<Answer<RestartReply>, String> {
        restart(&self.hub, &event.payload.server);
        Ok(Answer::Now(RestartReply::from(Ok(()))))
    }

    fn stop(&mut self, event: Event<Stop>) -> Result<Answer<StopReply>, String> {
        let key = event.payload.server;
        self.hub.borrow_mut().held_off.insert(key.clone());
        stop_server(&self.hub, &key, StoppedWhy::You);
        Ok(Answer::Now(StopReply::from(Ok(()))))
    }

    fn hover(&mut self, event: Event<Hover>) -> Result<Answer<HoverReply>, String> {
        let Event { id, payload, .. } = event;
        let Hover { path, line, column } = payload;
        let put = put_question(&self.hub, &path, id, Question::Hover, |id| {
            lsp::hover(id, &path, line, column)
        });
        Ok(if put {
            Answer::Later(ANSWER_WITHIN)
        } else {
            Answer::Now(HoverReply::from(starting_or_none(&self.hub, &path)))
        })
    }

    fn go_to_definition(
        &mut self,
        event: Event<GoToDefinition>,
    ) -> Result<Answer<GoToDefinitionReply>, String> {
        let Event { id, payload, .. } = event;
        let GoToDefinition { path, line, column } = payload;
        let put = put_question(&self.hub, &path, id, Question::Definition, |id| {
            lsp::definition(id, &path, line, column)
        });
        Ok(if put {
            Answer::Later(ANSWER_WITHIN)
        } else {
            Answer::Now(GoToDefinitionReply::from(starting_or_none(
                &self.hub, &path,
            )))
        })
    }

    fn references(&mut self, event: Event<References>) -> Result<Answer<ReferencesReply>, String> {
        let Event { id, payload, .. } = event;
        let References { path, line, column } = payload;
        let question = Question::References {
            path: path.clone(),
            line,
            column,
        };
        let put = put_question(&self.hub, &path, id, question, |id| {
            lsp::references(id, &path, line, column)
        });
        Ok(if put {
            Answer::Later(ANSWER_WITHIN)
        } else {
            Answer::Now(ReferencesReply::from(Err(if starting(&self.hub, &path) {
                starting_message(&path)
            } else {
                format!(
                    "no language server is working on {path}: one starts when a panel shows the file and Settings → Language servers names a server for its kind"
                )
            })))
        })
    }

    fn show_references(
        &mut self,
        event: Event<ShowReferences>,
    ) -> Result<Answer<ShowReferencesReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Some(references) = payload.references {
            mozaic_reactor::emit(&stream, &ReferencesShown { references }, Some(&id))?;
        }
        Ok(Answer::Now(ShowReferencesReply::from(Ok(()))))
    }

    fn start(&mut self, event: Event<Start>) -> Result<Answer<StartReply>, String> {
        let key = event.payload.server;
        self.hub.borrow_mut().held_off.remove(&key);
        mozaic_reactor::spawn(ensure_started(Rc::clone(&self.hub), key));
        Ok(Answer::Now(StartReply::from(Ok(()))))
    }
}

fn starting_message(path: &str) -> String {
    format!("the language server for {path} is starting: ask again in a moment")
}

fn starting_or_none<T>(hub: &Shared, path: &str) -> Result<Option<T>, String> {
    if starting(hub, path) {
        Err(starting_message(path))
    } else {
        Ok(None)
    }
}

fn starting(hub: &Shared, path: &str) -> bool {
    hub.borrow()
        .documents
        .get(path)
        .is_some_and(|open| !open.sent)
}

fn put_question(
    hub: &Shared,
    path: &str,
    request: String,
    question: Question,
    message: impl FnOnce(i64) -> Value,
) -> bool {
    let mut held = hub.borrow_mut();
    if held.asked.len() >= MOST_ASKED {
        return false;
    }
    let Some(key) = held
        .documents
        .get(path)
        .filter(|open| open.sent)
        .map(|open| open.server.clone())
    else {
        return false;
    };
    let Some(live) = held.live.get_mut(&key) else {
        return false;
    };
    let id = live.next_id;
    live.next_id += 1;
    send(live.process, &message(id));
    held.used.insert(key.clone(), now());
    held.asked.insert((key, id), Asked { request, question });
    true
}

fn answer_question(asked: &Asked, result: &Value) {
    let sent = match &asked.question {
        Question::Hover => mozaic_reactor::reply::<Hover>(
            &asked.request,
            &HoverReply::from(Ok(lsp::hover_text(result))),
        ),
        Question::Definition => mozaic_reactor::reply::<GoToDefinition>(
            &asked.request,
            &GoToDefinitionReply::from(Ok(lsp::definition_place(result))),
        ),
        Question::References { path, line, column } => {
            let found = references::found(
                path,
                *line,
                *column,
                lsp::reference_spans(result),
                read_shown,
            );
            mozaic_reactor::reply::<References>(&asked.request, &ReferencesReply::from(Ok(found)))
        }
    };
    if let Err(reason) = sent {
        eprintln!("couldn't answer {}: {reason}", asked.request);
    }
}

fn read_shown(path: &str) -> Option<String> {
    let size = std::fs::metadata(path).ok()?.len();
    (size <= MOST_SHOWN_BYTES).then(|| std::fs::read_to_string(path).ok())?
}

fn give_up_questions(hub: &Shared, key: &str) {
    let given_up: Vec<Asked> = {
        let mut held = hub.borrow_mut();
        let ids: Vec<(String, i64)> = held
            .asked
            .keys()
            .filter(|(server, _)| server == key)
            .cloned()
            .collect();
        ids.iter().filter_map(|id| held.asked.remove(id)).collect()
    };
    for asked in &given_up {
        answer_question(asked, &Value::Null);
    }
}

fn track(hub: &Shared, panel: String, path: String) {
    let settings = settings();
    if !settings.enabled {
        return;
    }
    let released = {
        let mut held = hub.borrow_mut();
        if held.panels.get(&panel) == Some(&path) {
            return;
        }
        held.panels.insert(panel, path.clone())
    };
    if let Some(old) = released {
        release(hub, &old);
    }
    let entries = servers::parse(&settings.servers);
    let Some(entry) = servers::for_path(&entries, &path).cloned() else {
        return;
    };
    mozaic_reactor::spawn(open_document(
        Rc::clone(hub),
        path,
        entry,
        settings.idle_minutes,
    ));
}

fn release(hub: &Shared, path: &str) {
    let held = hub.borrow().panels.values().any(|shown| shown == path);
    if !held {
        close_document(hub, path);
    }
}

fn close_document(hub: &Shared, path: &str) {
    let closed = {
        let mut held = hub.borrow_mut();
        let Some(open) = held.documents.remove(path) else {
            return;
        };
        open.watch.stop();
        held.published.remove(path);
        if open.sent
            && let Some(live) = held.live.get(&open.server)
        {
            send(live.process, &lsp::did_close(path));
        }
        open
    };
    drop(closed);
    say(&DocumentClosed {
        path: path.to_owned(),
    });
}

fn folder_of(path: &str, roots: &[servers::Marker]) -> String {
    let folders = mozaic_reactor::query(WORKSPACES, &Workspaces {})
        .unwrap_or_default()
        .into_iter()
        .flat_map(|workspace| workspace.folders)
        .collect::<Vec<_>>();
    servers::root_for(
        path,
        &folders,
        roots,
        |folder| Path::new(folder).join(".git").exists(),
        |marker, folder| marker.is_in(Path::new(folder)),
    )
}

async fn open_document(hub: Shared, path: String, entry: Entry, idle_minutes: u32) {
    let folder = folder_of(&path, &entry.roots);
    let key = entry.key(&folder);
    let server = Server {
        key: key.clone(),
        language: entry.language.clone(),
        command: entry.command.clone(),
        folder,
        idle_minutes,
    };
    {
        let mut held = hub.borrow_mut();
        if !held.panels.values().any(|shown| *shown == path) {
            return;
        }
        let open = Open {
            server: key.clone(),
            language_id: servers::language_id(&entry, &path),
            version: 0,
            sent: false,
            watch: Watch::start(&path),
        };
        if let Some(before) = held.documents.insert(path.clone(), open) {
            before.watch.stop();
        }
        held.wanted.insert(key.clone(), Wanted { entry, server });
        let ready = held
            .live
            .get(&key)
            .filter(|live| live.ready)
            .map(|live| live.process);
        if let Some(process) = ready
            && let Some(open) = held.documents.get_mut(&path)
        {
            send_did_open(process, &path, open);
        }
    }
    say(&DocumentOpened {
        document: Document {
            path: path.clone(),
            server: key.clone(),
        },
    });
    mozaic_reactor::spawn(follow_file(Rc::clone(&hub), path));
    ensure_started(hub, key).await;
}

async fn follow_file(hub: Shared, path: String) {
    let Some(watch) = hub.borrow().documents.get(&path).map(|open| open.watch) else {
        return;
    };
    while watch.changed().await {
        let current = hub.borrow().documents.get(&path).map(|open| open.watch);
        if current != Some(watch) {
            return;
        }
        file_changed(&hub, &path).await;
    }
}

async fn file_changed(hub: &Shared, path: &str) {
    let Some(key) = hub
        .borrow()
        .documents
        .get(path)
        .map(|open| open.server.clone())
    else {
        return;
    };
    if hub.borrow().held_off.contains(&key) {
        return;
    }
    if !hub.borrow().live.contains_key(&key) {
        ensure_started(Rc::clone(hub), key).await;
        return;
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let mut held = hub.borrow_mut();
    let Some(open) = held.documents.get_mut(path) else {
        return;
    };
    let wrote = open.sent;
    if wrote {
        open.version += 1;
    }
    let version = open.version;
    held.used.insert(key.clone(), now());
    if wrote && let Some(live) = held.live.get(&key) {
        send(live.process, &lsp::did_change(path, version, &text));
        send(live.process, &lsp::did_save(path));
    }
}

fn login_shell(script: &str, words: &[&str], folder: &str) -> Command {
    let mut command = Command::new(
        LOGIN_SHELL,
        &[&["-lc", script, "server"][..], words].concat(),
        folder,
    );
    command.env = ["HOME", "USER", "LANG"]
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
        .collect();
    command
}

async fn command_found(wanted: &Wanted) -> bool {
    let check = login_shell(
        "command -v \"$1\" >/dev/null",
        &[&wanted.entry.command],
        &wanted.server.folder,
    );
    Process::run(&check).await.succeeded()
}

async fn ensure_started(hub: Shared, key: String) {
    {
        let held = hub.borrow();
        if held.live.contains_key(&key) || held.held_off.contains(&key) {
            return;
        }
    }
    let Some(wanted) = hub.borrow_mut().wanted.remove(&key) else {
        return;
    };
    let found = command_found(&wanted).await;
    let program = wanted.entry.program().to_owned();
    let mut held = hub.borrow_mut();
    let server = wanted.server.clone();
    held.wanted.insert(key.clone(), wanted);
    if held.live.contains_key(&key) {
        return;
    }
    if !found {
        if held.said_missing.insert(key) {
            let install = servers::install_line(&program).map(str::to_owned);
            drop(held);
            say(&ServerMissing { server, install });
        }
        return;
    }
    let Some(wanted) = held.wanted.get(&key) else {
        return;
    };
    let args: Vec<&str> = wanted.entry.args.iter().map(String::as_str).collect();
    let words: Vec<&str> = std::iter::once(wanted.entry.command.as_str())
        .chain(args)
        .collect();
    let command = login_shell("exec \"$@\"", &words, &server.folder);
    let process = Process::start(&command);
    held.said_missing.remove(&key);
    held.live.insert(
        key.clone(),
        Live {
            process,
            next_id: INITIALIZE + 1,
            ready: false,
        },
    );
    held.used.insert(key.clone(), now());
    send(process, &lsp::initialize(INITIALIZE, &server.folder));
    drop(held);
    say(&ServerStarted { server });
    mozaic_reactor::spawn(read_server(hub, key, process));
}

async fn read_server(hub: Shared, key: String, process: Process) {
    let mut framer = Framer::default();
    while let Some(chunk) = process.read().await {
        for message in framer.push(&chunk) {
            heard(&hub, &key, process, &message);
        }
    }
    process.exited().await;
    ended(&hub, &key, process);
}

fn heard(hub: &Shared, key: &str, process: Process, message: &Value) {
    match (message["method"].as_str(), message.get("id")) {
        (Some(method), Some(id)) => send(
            process,
            &lsp::result(id, lsp::answer_to_server(method, &message["params"])),
        ),
        (Some("textDocument/publishDiagnostics"), None) => published(hub, &message["params"]),
        (Some(_), None) => {}
        (None, Some(id)) if id.as_i64() == Some(INITIALIZE) => ready(hub, key, process),
        (None, Some(id)) => {
            let asked = id
                .as_i64()
                .and_then(|id| hub.borrow_mut().asked.remove(&(key.to_owned(), id)));
            if let Some(asked) = asked {
                answer_question(&asked, &message["result"]);
            }
        }
        (None, None) => {}
    }
}

fn ready(hub: &Shared, key: &str, process: Process) {
    let mut held = hub.borrow_mut();
    if held.live.get(key).map(|live| live.process) != Some(process) {
        return;
    }
    send(process, &lsp::initialized());
    if let Some(live) = held.live.get_mut(key) {
        live.ready = true;
    }
    for (path, open) in held
        .documents
        .iter_mut()
        .filter(|(_, open)| open.server == key)
    {
        send_did_open(process, path, open);
    }
}

fn send_did_open(process: Process, path: &str, open: &mut Open) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    open.version += 1;
    open.sent = true;
    send(
        process,
        &lsp::did_open(path, &open.language_id, open.version, &text),
    );
}

fn published(hub: &Shared, params: &Value) {
    let Some((path, problems)) = lsp::published(params) else {
        return;
    };
    {
        let mut held = hub.borrow_mut();
        if !held.documents.contains_key(&path) {
            return;
        }
        let before = held.published.get(&path).map_or(&[][..], Vec::as_slice);
        if before == problems.as_slice() {
            return;
        }
        if problems.is_empty() {
            held.published.remove(&path);
        } else {
            held.published.insert(path.clone(), problems.clone());
        }
    }
    say(&ProblemsPublished {
        reported: Reported { path, problems },
    });
}

fn ended(hub: &Shared, key: &str, process: Process) {
    {
        let mut held = hub.borrow_mut();
        if held.live.get(key).map(|live| live.process) != Some(process) {
            return;
        }
        held.live.remove(key);
        held.used.remove(key);
        forget_documents_sent(&mut held, key);
    }
    give_up_questions(hub, key);
    say(&ServerStopped {
        key: key.to_owned(),
        why: StoppedWhy::Exited,
    });
}

fn forget_documents_sent(held: &mut Hub, key: &str) {
    let paths: Vec<String> = held
        .documents
        .iter_mut()
        .filter(|(_, open)| open.server == key)
        .map(|(path, open)| {
            open.sent = false;
            path.clone()
        })
        .collect();
    for path in paths {
        held.published.remove(&path);
    }
}

fn stop_server(hub: &Shared, key: &str, why: StoppedWhy) {
    let process = {
        let mut held = hub.borrow_mut();
        let Some(live) = held.live.remove(key) else {
            return;
        };
        held.used.remove(key);
        forget_documents_sent(&mut held, key);
        send(
            live.process,
            &lsp::request(live.next_id, "shutdown", Value::Null),
        );
        send(live.process, &lsp::notification("exit", Value::Null));
        live.process
    };
    give_up_questions(hub, key);
    say(&ServerStopped {
        key: key.to_owned(),
        why,
    });
    mozaic_reactor::spawn(async move {
        mozaic_reactor::sleep(KILL_AFTER_MS).await;
        process.kill();
    });
}

fn restart(hub: &Shared, key: &str) {
    let panels: Vec<(String, String)> = {
        let mut held = hub.borrow_mut();
        held.held_off.remove(key);
        held.said_missing.remove(key);
        let served: HashSet<&String> = held
            .documents
            .iter()
            .filter(|(_, open)| open.server == key)
            .map(|(path, _)| path)
            .collect();
        held.panels
            .iter()
            .filter(|(_, path)| served.contains(path))
            .map(|(panel, path)| (panel.clone(), path.clone()))
            .collect()
    };
    stop_server(hub, key, StoppedWhy::You);
    for (panel, path) in panels {
        hub.borrow_mut().panels.remove(&panel);
        close_document(hub, &path);
        track(hub, panel, path);
    }
}

async fn follow_idle(hub: Shared) {
    loop {
        mozaic_reactor::sleep(IDLE_CHECK_MS).await;
        let minutes = settings().idle_minutes;
        let stale = refreshed(&mut hub.borrow_mut(), now(), minutes);
        for key in stale {
            stop_server(&hub, &key, StoppedWhy::Idle);
        }
    }
}

fn refreshed(held: &mut Hub, now: u64, idle_minutes: u32) -> Vec<String> {
    let serving: HashSet<String> = held
        .documents
        .values()
        .map(|open| open.server.clone())
        .collect();
    held.wanted
        .retain(|key, _| serving.contains(key) || held.live.contains_key(key));
    held.said_missing.retain(|key| serving.contains(key));
    held.held_off.retain(|key| serving.contains(key));
    servers::stale(&mut held.used, &serving, now, idle_minutes)
}

async fn adopt_panels(hub: Shared) {
    mozaic_reactor::sleep(ADOPT_AFTER_MS).await;
    let Ok(workspaces) = mozaic_reactor::query(WORKSPACES, &Workspaces {}) else {
        return;
    };
    let panels = workspaces
        .into_iter()
        .flat_map(|workspace| workspace.panels)
        .filter(|panel| panel.kind == FILE_PANEL);
    for panel in panels {
        if let Ok(Some(path)) = mozaic_reactor::query(&panel.panel, &FilePath {}) {
            track(&hub, panel.panel, path);
        }
    }
}
