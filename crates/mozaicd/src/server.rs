use std::collections::{BTreeSet, HashMap};
use std::fs::{File, TryLockError};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, bail};
use futures_util::{SinkExt, StreamExt};
use mozaic_host::{
    Asked, Notice, ReactorNotice, SystemProcesses, Tagged, Unanswered, WantedPanel, failed_reply,
};
use mozaic_window::{
    Answer, ApplyPreset, BytesRead, ContributionsListed, Live, Notification, PanelWanted, Problem,
    RemovePreset, RenamePreset, Replied, SavePreset, SaveSetting, SectionsListed, SettingsListed,
    Stored, ToDaemon, ToWindow, ToolsListed,
};
use mozaic_wit_json::{Bytes, U64};
use tokio::net::{UnixListener, UnixStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::{Mutex, Notify, broadcast, mpsc, watch};
use tokio::task::{AbortHandle, JoinSet};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{
    ErrorResponse, Request as UpgradeRequest, Response as UpgradeResponse,
};
use tokio_tungstenite::tungstenite::http::HeaderValue;

use crate::Paths;
use crate::activity;
use crate::core::{Core, Wiring};
use crate::extensions::Fingerprint;
use crate::settings::{self, Limits, Settings};
use crate::terminal::Terminal;
use crate::watches::{Target, Watches};
use crate::{cargo_workspace, environment, extensions};
use crate::{input, shells};

pub type Outbox = mpsc::UnboundedSender<Message>;

pub struct State {
    pub core: Core,
    pub paths: Paths,
    pub settings: watch::Sender<Settings>,
    pub terminals: Mutex<HashMap<String, Arc<Terminal>>>,
    pub tasks: Mutex<JoinSet<()>>,
    watches: Mutex<Watches>,
    activities: Mutex<HashMap<(u64, u32), AbortHandle>>,
    windows: Mutex<HashMap<u64, Outbox>>,
    notices: broadcast::Sender<String>,
    next_window: AtomicU64,
    stop: Notify,
    saving: Mutex<()>,
    saved: Notify,
    pub tagged: Tagged,
    _held: Option<File>,
}

#[derive(Debug)]
pub struct AlreadyRunning {
    pub data: PathBuf,
}

impl std::fmt::Display for AlreadyRunning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "another mozaicd is already running or starting on {}",
            self.data.display()
        )
    }
}

impl std::error::Error for AlreadyRunning {}

pub async fn serve(paths: Paths) -> anyhow::Result<()> {
    prepare(&paths)?;
    let held = hold(&paths)?;
    clear_socket(&paths)?;
    match crate::naming::migrate(&paths) {
        Ok(notes) => notes.iter().for_each(|note| eprintln!("mozaicd: {note}")),
        Err(error) => eprintln!("mozaicd: naming settings by package: {error:#}"),
    }
    if cargo_workspace::has_extension_sources(&paths)
        && let Err(error) = cargo_workspace::write_extensions_workspace(&paths)
    {
        eprintln!("mozaicd: {error:#}");
    }
    let settings = Settings::load(&paths.settings()).unwrap_or_else(|error| {
        eprintln!("mozaicd: {error:#}; using the default settings");
        Settings::default()
    });
    let (emitted, mut written) = mpsc::unbounded_channel::<String>();
    let emitted = Arc::new(move |stream: &str| drop(emitted.send(stream.to_owned())));
    let (sent, mut lived) = mpsc::unbounded_channel::<Live>();
    let live = Arc::new(move |stream: &str, type_name: &str, payload: &str| {
        drop(sent.send(Live {
            strm: stream.to_owned(),
            typ: type_name.to_owned(),
            payload: payload.to_owned(),
        }));
    });
    let (asked, mut notifying) = mpsc::unbounded_channel::<Notification>();
    let notify = Arc::new(move |title: &str, body: &str, bounce: bool| {
        drop(asked.send(Notification {
            title: title.to_owned(),
            body: body.to_owned(),
            bounce,
        }));
    });
    let (wanted, mut showing) = mpsc::unbounded_channel::<WantedPanel>();
    let show_panel = Arc::new(move |panel: WantedPanel| drop(wanted.send(panel)));
    let tagged = Tagged::default();
    let processes = Arc::new(SystemProcesses::tagging(Arc::clone(&tagged)));
    let (pty, shell_requests) = shells::package()?;
    let answered = HashMap::from([(shells::PTY.to_owned(), pty)]);
    let (saving, saves) = mpsc::unbounded_channel::<Save>();
    let save_settings = Arc::new(move |package: &str, changes| {
        let (answer, reply) = mozaic_reply::channel("saving settings");
        if let Err(mpsc::error::SendError((_, _, answer))) =
            saving.send((package.to_owned(), changes, answer))
        {
            answer.send(Err(anyhow::anyhow!("the daemon stopped saving settings")));
        }
        reply
    });
    let loaded = extensions::fingerprint(
        &[
            &paths.builtins,
            &paths.your_extensions(),
            &paths.installed(),
        ],
        &paths.wit,
    );
    let wiring = Wiring {
        emitted,
        live,
        notify,
        show_panel,
        save_settings,
        processes,
        answered,
    };
    let (core, notices) = Core::open(&paths, &settings, wiring).await?;
    let listener = UnixListener::bind(paths.socket())?;
    std::fs::set_permissions(paths.socket(), std::fs::Permissions::from_mode(0o600))?;
    let (notices_out, _) = broadcast::channel(256);
    let state = Arc::new(State {
        core,
        paths: paths.clone(),
        settings: watch::Sender::new(settings),
        terminals: Mutex::default(),
        tasks: Mutex::default(),
        watches: Mutex::default(),
        activities: Mutex::default(),
        windows: Mutex::default(),
        notices: notices_out.clone(),
        next_window: AtomicU64::new(1),
        stop: Notify::new(),
        saving: Mutex::new(()),
        saved: Notify::new(),
        tagged,
        _held: held,
    });
    forward(notices.folds, notices_out, notice_message);
    forward_reactors(Arc::downgrade(&state), notices.reactors);
    {
        let mut tasks = state.tasks.lock().await;
        tasks.spawn(reload_settings(Arc::clone(&state)));
        tasks.spawn(reload_extensions(
            Arc::clone(&state),
            loaded,
            notices.stopped,
        ));
        tasks.spawn(sweep_content(Arc::clone(&state)));
        tasks.spawn(resolve_environment(Arc::clone(&state)));
        tasks.spawn(shells::answer(Arc::clone(&state), shell_requests));
        tasks.spawn(save_asked(Arc::clone(&state), saves));
        let watched = Arc::clone(&state);
        tasks.spawn(async move {
            while let Some(stream) = written.recv().await {
                changed(&watched, &stream).await;
            }
        });
        let watching = Arc::clone(&state);
        tasks.spawn(async move {
            while let Some(live) = lived.recv().await {
                send_live(&watching, live).await;
            }
        });
        let notifying_windows = Arc::clone(&state);
        tasks.spawn(async move {
            while let Some(notification) = notifying.recv().await {
                broadcast(&notifying_windows, &ToWindow::Notify(notification));
            }
        });
        let showing_windows = Arc::clone(&state);
        tasks.spawn(async move {
            while let Some(WantedPanel {
                kind,
                args,
                key,
                beside,
                line,
            }) = showing.recv().await
            {
                let wanted = PanelWanted {
                    kind,
                    args,
                    key,
                    beside,
                    line,
                };
                broadcast(&showing_windows, &ToWindow::PanelWanted(wanted));
            }
        });
    }
    let mut terminate = signal(SignalKind::terminate())?;
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                if let Ok((stream, _)) = accepted {
                    connections.spawn(connection(Arc::clone(&state), stream));
                }
            }
            () = state.stop.notified() => break,
            _ = terminate.recv() => break,
            _ = tokio::signal::ctrl_c() => break,
        }
    }
    drop(listener);
    drop(std::fs::remove_file(paths.socket()));
    connections.shutdown().await;
    state.tasks.lock().await.shutdown().await;
    state.terminals.lock().await.clear();
    drop(Arc::into_inner(state));
    Ok(())
}

type Save = (String, Vec<(Vec<String>, String)>, mozaic_reply::Answer<()>);

const RELOAD_EVERY: std::time::Duration = std::time::Duration::from_secs(1);
const EXTENSIONS_EVERY: std::time::Duration = std::time::Duration::from_millis(250);
const SWEEP_EVERY: std::time::Duration = std::time::Duration::from_secs(60 * 60);
const BLOCK_OUTPUT: &str = "block-output";
const FILE_TEXT: &str = "file-text";
const SWEPT_CONTENT: &str = "swept-content";
const WINDOW: &str = "mozaic:window";
const PRESET: &str = "preset";

async fn reload_settings(state: Arc<State>) {
    let path = state.paths.settings();
    let mut seen = tokio::fs::read_to_string(&path).await.ok();
    let mut ticks = tokio::time::interval(RELOAD_EVERY);
    loop {
        tokio::select! {
            _ = ticks.tick() => {}
            () = state.saved.notified() => {}
        }
        let text = tokio::fs::read_to_string(&path).await.ok();
        if text == seen {
            continue;
        }
        seen.clone_from(&text);
        let loaded = match text {
            Some(text) => Settings::parse(&text, &path),
            None => Ok(Settings::default()),
        };
        match loaded {
            Ok(settings) => {
                state.settings.send_replace(settings.clone());
                match state.core.apply(&settings).await {
                    Ok(problems) => {
                        for problem in problems {
                            broadcast_error(&state, &problem);
                        }
                        settings_changed(&state).await;
                    }
                    Err(error) => {
                        broadcast_error(&state, &format!("applying {}: {error:#}", path.display()));
                    }
                }
            }
            Err(error) => broadcast_error(&state, &format!("{error:#}; keeping the last settings")),
        }
    }
}

fn new_problems<'a>(shown: &[String], now: &'a [String]) -> impl Iterator<Item = &'a String> {
    now.iter().filter(|problem| !shown.contains(problem))
}

async fn reload_extensions(state: Arc<State>, mut seen: Fingerprint, stopped: Vec<ReactorNotice>) {
    catalog_extensions(&state).await;
    hear_stopped(&state, stopped).await;
    let builtins = state.paths.builtins.clone();
    let yours = state.paths.your_extensions();
    let installed = state.paths.installed();
    let dirs = [builtins.as_path(), yours.as_path(), installed.as_path()];
    let mut shown = Vec::new();
    let mut settling = None;
    let mut ticks = tokio::time::interval(EXTENSIONS_EVERY);
    loop {
        ticks.tick().await;
        let now = extensions::fingerprint(&dirs, &state.paths.wit);
        if now == seen {
            settling = None;
            continue;
        }
        if settling.as_ref() != Some(&now) {
            settling = Some(now);
            continue;
        }
        settling = None;
        seen = now;
        let settings = state.settings.borrow().clone();
        let problems_before = state.core.problems();
        match state.core.reload(&state.paths, &settings).await {
            Ok(reloaded) => {
                let catalog_listens = catalog_listens(&state);
                for problem in new_problems(&shown, &reloaded.problems) {
                    if !(catalog_listens && catalog_takes(problem)) {
                        broadcast_error(&state, problem);
                    }
                }
                if !reloaded.packages.is_empty() {
                    eprintln!("mozaicd: reloaded {}", reloaded.packages.join(", "));
                }
                if reloaded.tables {
                    broadcast(&state, &ToWindow::ExtensionsChanged);
                }
                if reloaded.tables || state.core.problems() != problems_before {
                    catalog_extensions(&state).await;
                }
                shown = reloaded.problems;
                hear_stopped(&state, reloaded.stopped).await;
                if reloaded.tables {
                    let watches = state.watches.lock().await.all();
                    reanswer(&state, watches).await;
                }
            }
            Err(error) => broadcast_error(
                &state,
                &format!("reloading extensions: {error:#}; the ones already running stay"),
            ),
        }
    }
}

const CATALOG: &str = "mozaic:catalog";
const EXTENSIONS_LOADED: &str = "mozaic:catalog/extensions-loaded";
const UNLOADED: &str = "your extension in ";

fn catalog_takes(problem: &str) -> bool {
    problem.starts_with(UNLOADED)
}

fn catalog_listens(state: &State) -> bool {
    state
        .core
        .installed()
        .iter()
        .any(|extension| extension.pkg == CATALOG)
}

async fn note_catalog(
    state: &State,
    type_name: &str,
    payload: &serde_json::Value,
) -> anyhow::Result<()> {
    state.core.emit(CATALOG, type_name, payload).await?;
    changed(state, CATALOG).await;
    Ok(())
}

async fn catalog_extensions(state: &State) {
    let extensions = state.core.installed();
    if !extensions.iter().any(|extension| extension.pkg == CATALOG) {
        return;
    }
    let problems = state
        .core
        .problems()
        .into_iter()
        .filter(|problem| catalog_takes(problem))
        .collect();
    let loaded = mozaic_catalog::ExtensionsLoaded {
        extensions,
        problems: Some(problems),
    };
    let written = match serde_json::to_value(&loaded) {
        Ok(payload) => note_catalog(state, EXTENSIONS_LOADED, &payload).await,
        Err(error) => Err(error.into()),
    };
    if let Err(error) = written {
        eprintln!("mozaicd: noting the installed extensions: {error:#}");
    }
}

async fn resolve_environment(state: Arc<State>) {
    let paths = &state.paths;
    match environment::from_login_shell(&paths.login_shell, &paths.home, environment::TIMEOUT).await
    {
        Ok(variables) => state.core.set_environment(variables),
        Err(error) => {
            state.core.set_environment(environment::own());
            let problem =
                format!("{error:#}, so processes extensions start get mozaicd's own environment");
            eprintln!("mozaicd: {problem}");
            broadcast_error(&state, &problem);
        }
    }
}

fn forward<T: Send + 'static>(
    notices: std::sync::mpsc::Receiver<T>,
    out: broadcast::Sender<String>,
    messages: fn(T) -> Vec<ToWindow>,
) {
    tokio::task::spawn_blocking(move || {
        for notice in notices {
            for message in messages(notice) {
                if let Ok(text) = serde_json::to_string(&message) {
                    drop(out.send(text));
                }
            }
        }
    });
}

async fn sweep_content(state: Arc<State>) {
    let mut ticks = tokio::time::interval(SWEEP_EVERY);
    loop {
        ticks.tick().await;
        let settings = state.settings.borrow().clone();
        let declared = state
            .core
            .contributions(SWEPT_CONTENT)
            .into_iter()
            .filter_map(|offered| {
                let table: serde_json::Value = serde_json::from_str(&offered.table).ok()?;
                let kind = format!("{}/{}", offered.pkg, table["kind"].as_str()?);
                let limits = Limits::declared(&table).unwrap_or_else(|error| {
                    eprintln!("mozaicd: the limits {kind} declares: {error:#}");
                    Limits::default()
                });
                Some((kind, limits))
            });
        let kinds: Vec<(String, Limits)> = [BLOCK_OUTPUT, FILE_TEXT]
            .map(|kind| (kind.to_owned(), Limits::default()))
            .into_iter()
            .chain(declared)
            .collect();
        for (kind, declared) in &kinds {
            let kept = settings.kept(kind, *declared);
            let retention = mozaic_content::Retention {
                max_age_ms: u64::try_from(kept.max_age.0.as_millis()).unwrap_or(u64::MAX),
                max_size: kept.max_size.0,
            };
            if let Err(error) = state.core.content.sweep(kind, retention).await {
                eprintln!("mozaicd: sweeping {kind}: {error:#}");
            }
        }
    }
}

fn broadcast(state: &State, message: &ToWindow) {
    if let Ok(text) = serde_json::to_string(message) {
        drop(state.notices.send(text));
    }
}

fn broadcast_error(state: &State, error: &str) {
    broadcast(
        state,
        &ToWindow::Error(Problem {
            id: None,
            reason: error.to_owned(),
        }),
    );
}

fn prepare(paths: &Paths) -> anyhow::Result<()> {
    std::fs::create_dir_all(&paths.data)?;
    std::fs::set_permissions(&paths.data, std::fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn hold(paths: &Paths) -> anyhow::Result<Option<File>> {
    match locked(&paths.lock()) {
        Ok(file) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Err(already_running(paths)),
        Err(TryLockError::Error(error)) => {
            eprintln!(
                "mozaicd: locking {}: {error}; starting without the lock",
                paths.lock().display()
            );
            Ok(None)
        }
    }
}

fn locked(path: &Path) -> Result<File, TryLockError> {
    let file = File::options()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(TryLockError::Error)?;
    file.try_lock()?;
    Ok(file)
}

fn already_running(paths: &Paths) -> anyhow::Error {
    AlreadyRunning {
        data: paths.data.clone(),
    }
    .into()
}

fn clear_socket(paths: &Paths) -> anyhow::Result<()> {
    let socket = paths.socket();
    if socket.exists() {
        if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
            return Err(already_running(paths));
        }
        std::fs::remove_file(&socket)?;
    }
    Ok(())
}

const VERSION_HEADER: &str = "x-mozaic-version";

static SAID_VERSION: HeaderValue = HeaderValue::from_static(crate::VERSION);

#[expect(
    clippy::result_large_err,
    clippy::unnecessary_wraps,
    reason = "accept_hdr_async takes a callback that may refuse"
)]
fn says_version(
    _: &UpgradeRequest,
    mut response: UpgradeResponse,
) -> Result<UpgradeResponse, ErrorResponse> {
    response
        .headers_mut()
        .insert(VERSION_HEADER, SAID_VERSION.clone());
    Ok(response)
}

async fn connection(state: Arc<State>, stream: UnixStream) {
    let Ok(socket) = tokio_tungstenite::accept_hdr_async(stream, says_version).await else {
        return;
    };
    let (mut sink, mut source) = socket.split();
    let (outbox, mut inbox) = mpsc::unbounded_channel::<Message>();
    let window = state.next_window.fetch_add(1, Ordering::Relaxed);
    state.windows.lock().await.insert(window, outbox.clone());
    let mut notices = state.notices.subscribe();
    let writer = tokio::spawn(async move {
        while let Some(message) = inbox.recv().await {
            if sink.send(message).await.is_err() {
                break;
            }
        }
    });
    loop {
        tokio::select! {
            message = source.next() => match message {
                Some(Ok(Message::Text(text))) => handle(&state, window, &outbox, &text).await,
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            Ok(notice) = notices.recv() => drop(outbox.send(Message::Text(notice.into()))),
        }
    }
    state.windows.lock().await.remove(&window);
    state.watches.lock().await.remove_window(window);
    state.activities.lock().await.retain(|(of, _), following| {
        let other = *of != window;
        if !other {
            following.abort();
        }
        other
    });
    for terminal in state.terminals.lock().await.values() {
        terminal.detach_window(window);
    }
    writer.abort();
}

async fn terminal(state: &State, stream: &str) -> Option<Arc<Terminal>> {
    state.terminals.lock().await.get(stream).cloned()
}

async fn handle(state: &Arc<State>, window: u64, outbox: &Outbox, text: &str) {
    let message: ToDaemon = match serde_json::from_str(text) {
        Ok(message) => message,
        Err(error) => {
            return problem(outbox, None, format!("unreadable message: {error}"));
        }
    };
    match message {
        ToDaemon::Health => send(outbox, &ToWindow::Health(state.core.health().await)),
        ToDaemon::Watch(watch) => {
            let target = Target::Query {
                stream: watch.strm,
                query: watch.query,
                args: watch.args,
            };
            state
                .watches
                .lock()
                .await
                .add(window, watch.id, target.clone());
            let answer = answer(state, watch.id, &target).await;
            deliver(state, window, watch.id, outbox, &answer).await;
        }
        ToDaemon::WatchSettings(watch) => {
            let target = Target::Settings { package: watch.pkg };
            state
                .watches
                .lock()
                .await
                .add(window, watch.id, target.clone());
            let answer = answer(state, watch.id, &target).await;
            deliver(state, window, watch.id, outbox, &answer).await;
        }
        ToDaemon::ApplyPreset(apply) => match apply_preset(state, &apply).await {
            Ok(()) => send(outbox, &ToWindow::Saved { value: apply.id }),
            Err(error) => problem(outbox, Some(apply.id), format!("{error:#}")),
        },
        ToDaemon::SavePreset(save) => match save_preset(state, &save).await {
            Ok(()) => send(outbox, &ToWindow::Saved { value: save.id }),
            Err(error) => problem(outbox, Some(save.id), format!("{error:#}")),
        },
        ToDaemon::RenamePreset(rename) => match rename_preset(state, &rename) {
            Ok(()) => send(outbox, &ToWindow::Saved { value: rename.id }),
            Err(error) => problem(outbox, Some(rename.id), format!("{error:#}")),
        },
        ToDaemon::RemovePreset(remove) => match remove_preset(state, &remove) {
            Ok(()) => send(outbox, &ToWindow::Saved { value: remove.id }),
            Err(error) => problem(outbox, Some(remove.id), format!("{error:#}")),
        },
        ToDaemon::SaveSetting(save) => match save_setting(state, &save).await {
            Ok(()) => send(outbox, &ToWindow::Saved { value: save.id }),
            Err(error) => problem(outbox, Some(save.id), format!("{error:#}")),
        },
        ToDaemon::ListSections { value } => {
            let sections = state.core.sections();
            send(
                outbox,
                &ToWindow::Sections(SectionsListed {
                    id: value,
                    sections,
                }),
            );
        }
        ToDaemon::ListContributions(asked) => {
            let mut offered = state.core.contributions(&asked.kind);
            if asked.kind == PRESET {
                offered.extend(state.core.your_presets(&state.paths));
            }
            send(
                outbox,
                &ToWindow::Contributions(ContributionsListed {
                    id: asked.id,
                    kind: asked.kind,
                    offered,
                }),
            );
        }
        ToDaemon::ListSettings { value } => {
            let settings = state.core.described_settings();
            send(
                outbox,
                &ToWindow::Settings(SettingsListed {
                    id: value,
                    settings,
                    file: state.paths.settings().display().to_string(),
                }),
            );
        }
        ToDaemon::ListTools { value } => {
            let tools = state.core.tools();
            send(outbox, &ToWindow::Tools(ToolsListed { id: value, tools }));
        }
        ToDaemon::Unwatch { value } => {
            state.watches.lock().await.remove(window, value);
            if let Some(following) = state.activities.lock().await.remove(&(window, value)) {
                following.abort();
            }
        }
        ToDaemon::WatchActivity(watch) => {
            let id = watch.id;
            let following =
                tokio::spawn(activity::follow(Arc::clone(state), outbox.clone(), watch));
            state
                .activities
                .lock()
                .await
                .insert((window, id), following.abort_handle());
        }
        ToDaemon::Stop => state.stop.notify_one(),
        ToDaemon::Attach(attach) => match terminal(state, &attach.strm).await {
            Some(terminal) => terminal.attach(window, attach.id, outbox.clone()),
            None => no_terminal(outbox, Some(attach.id), &attach.strm),
        },
        ToDaemon::Detach { value } => {
            for terminal in state.terminals.lock().await.values() {
                terminal.detach(window, value);
            }
        }
        ToDaemon::Key(press) => match terminal(state, &press.strm).await {
            Some(terminal) => terminal.write(input::key(&press.key, &press.mods, terminal.mode())),
            None => no_terminal(outbox, None, &press.strm),
        },
        ToDaemon::Text(typed) => match terminal(state, &typed.strm).await {
            Some(terminal) => {
                terminal.write(input::text(&typed.text, typed.paste, terminal.mode()))
            }
            None => no_terminal(outbox, None, &typed.strm),
        },
        ToDaemon::Mouse(mouse) => match terminal(state, &mouse.strm).await {
            Some(terminal) => {
                let mode = terminal.mode();
                if let Some(bytes) =
                    input::mouse(&mouse.action, mouse.column, mouse.line, &mouse.mods, mode)
                {
                    terminal.write(bytes);
                }
            }
            None => no_terminal(outbox, None, &mouse.strm),
        },
        ToDaemon::Resize(resize) => match terminal(state, &resize.strm).await {
            Some(terminal) => {
                if let Err(error) = terminal.resize(resize.columns, resize.rows) {
                    problem(outbox, None, format!("resizing: {error:#}"));
                }
            }
            None => no_terminal(outbox, None, &resize.strm),
        },
        ToDaemon::PutContent(put) => match state
            .core
            .content
            .put(&put.kind, put.text.into_bytes())
            .await
        {
            Ok(content) => send(
                outbox,
                &ToWindow::Stored(Stored {
                    id: put.id,
                    hash: content.hash,
                    bytes: U64(content.bytes),
                }),
            ),
            Err(error) => problem(
                outbox,
                Some(put.id),
                format!("storing {}: {error:#}", put.kind),
            ),
        },
        ToDaemon::ReadBytes(read) => {
            let data = read_bytes(state, &read.hash).await.map(Bytes);
            send(outbox, &ToWindow::Bytes(BytesRead { id: read.id, data }));
        }
        ToDaemon::ReadContent(read) => {
            let text = read_content(state, &read.hash).await;
            send(
                outbox,
                &ToWindow::Content(mozaic_window::Content { id: read.id, text }),
            );
        }
        ToDaemon::Request(request) => {
            let (state, outbox) = (Arc::clone(state), outbox.clone());
            tokio::spawn(async move {
                let reply = ask(&state, request.strm, request.typ, &request.payload).await;
                send(
                    &outbox,
                    &ToWindow::Replied(Replied {
                        id: request.id,
                        reply,
                    }),
                );
            });
        }
    }
}

async fn ask(state: &State, stream: String, type_name: String, payload: &str) -> String {
    let replied = match serde_json::from_str(payload) {
        Ok(payload) => {
            state
                .core
                .request(Asked {
                    stream,
                    type_name,
                    payload,
                    source: WINDOW.into(),
                })
                .await
        }
        Err(error) => Err(anyhow::Error::from(error).context("reading the request's payload")),
    };
    replied.unwrap_or_else(|error| failed_reply(&format!("{error:#}")).to_string())
}

async fn send_live(state: &State, live: Live) {
    let windows: BTreeSet<u64> = state
        .watches
        .lock()
        .await
        .on_stream(&live.strm)
        .iter()
        .map(|watch| watch.window)
        .collect();
    let outboxes: Vec<Outbox> = {
        let open = state.windows.lock().await;
        windows
            .iter()
            .filter_map(|window| open.get(window).cloned())
            .collect()
    };
    let message = ToWindow::Live(live);
    for outbox in &outboxes {
        send(outbox, &message);
    }
}

pub async fn changed(state: &State, stream: &str) {
    let watches = state.watches.lock().await.on_stream(stream);
    reanswer(state, watches).await;
}

async fn settings_text(path: &std::path::Path) -> anyhow::Result<String> {
    match tokio::fs::read_to_string(path).await {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

async fn save_setting(state: &State, save: &SaveSetting) -> anyhow::Result<()> {
    save_settings(state, &save.pkg, &[(save.key.clone(), save.value.clone())]).await
}

async fn save_settings(
    state: &State,
    package: &str,
    changes: &[(Vec<String>, String)],
) -> anyhow::Result<()> {
    let path = state.paths.settings();
    let _saving = state.saving.lock().await;
    let mut text = settings_text(&path).await?;
    for (key, value) in changes {
        let value: serde_json::Value =
            serde_json::from_str(value).context("reading the setting's value")?;
        text = state
            .core
            .edit_setting(&text, &path, package, key, &value)?;
    }
    settings::write(&path, &text)?;
    state.saved.notify_one();
    Ok(())
}

async fn save_asked(state: Arc<State>, mut saves: mpsc::UnboundedReceiver<Save>) {
    while let Some((package, changes, answer)) = saves.recv().await {
        answer.send(save_settings(&state, &package, &changes).await);
    }
}

async fn apply_preset(state: &State, apply: &ApplyPreset) -> anyhow::Result<()> {
    let path = state.paths.settings();
    let _saving = state.saving.lock().await;
    let text = settings_text(&path).await?;
    let edited =
        state
            .core
            .applied_preset(&text, &path, &apply.pkg, &apply.preset, &state.paths)?;
    settings::write(&path, &edited)?;
    state.saved.notify_one();
    Ok(())
}

fn preset_slug(name: &str) -> anyhow::Result<String> {
    let slug: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|letter| {
            if letter.is_alphanumeric() {
                letter
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        bail!("Give the preset a name");
    }
    Ok(slug.to_owned())
}

fn your_preset_file(state: &State, pkg: &str, preset: &str) -> anyhow::Result<PathBuf> {
    let stem = preset
        .strip_prefix("yours/")
        .with_context(|| format!("`{preset}` isn't one of your presets"))?;
    let file = state.paths.your_presets(pkg).join(format!("{stem}.toml"));
    anyhow::ensure!(file.is_file(), "{pkg} has no preset of yours called {stem}");
    Ok(file)
}

fn rename_preset(state: &State, rename: &RenamePreset) -> anyhow::Result<()> {
    preset_slug(&rename.name)?;
    let file = your_preset_file(state, &rename.pkg, &rename.preset)?;
    let mut preset: toml::Table = toml::from_str(&std::fs::read_to_string(&file)?)?;
    preset.insert("name".to_owned(), rename.name.trim().into());
    std::fs::write(&file, toml::to_string(&preset)?)
        .with_context(|| format!("writing {}", file.display()))
}

fn remove_preset(state: &State, remove: &RemovePreset) -> anyhow::Result<()> {
    let file = your_preset_file(state, &remove.pkg, &remove.preset)?;
    let name = file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    crate::trashed(&state.paths, &file, &name).map_err(anyhow::Error::msg)?;
    Ok(())
}

async fn save_preset(state: &State, save: &SavePreset) -> anyhow::Result<()> {
    let slug = preset_slug(&save.name)?;
    let path = state.paths.settings();
    let text = settings_text(&path).await?;
    let preset = state
        .core
        .saved_preset(&text, &path, &save.pkg, &save.name)?;
    let folder = state.paths.your_presets(&save.pkg);
    std::fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    let file = folder.join(format!("{slug}.toml"));
    std::fs::write(&file, preset).with_context(|| format!("writing {}", file.display()))?;
    Ok(())
}

async fn settings_changed(state: &State) {
    let watches = state.watches.lock().await.on_settings();
    reanswer(state, watches).await;
}

async fn reanswer(state: &State, watches: Vec<crate::watches::Watch>) {
    for watch in watches {
        let answer = answer(state, watch.id, &watch.target).await;
        let outbox = state.windows.lock().await.get(&watch.window).cloned();
        if let Some(outbox) = outbox {
            deliver(state, watch.window, watch.id, &outbox, &answer).await;
        }
    }
}

async fn deliver(state: &State, window: u64, id: u32, outbox: &Outbox, answer: &ToWindow) {
    let Ok(text) = serde_json::to_string(answer) else {
        return;
    };
    if state.watches.lock().await.changed(window, id, &text) {
        drop(outbox.send(Message::Text(text.into())));
    }
}

async fn answer(state: &State, id: u32, target: &Target) -> ToWindow {
    let asked = match target {
        Target::Query {
            stream,
            query,
            args,
        } => state.core.ask(stream, query, args).await,
        Target::Settings { package } if package == settings::OWN => Ok(Ok(settings::own_values(
            &state.settings.borrow(),
        )
        .to_string())),
        Target::Settings { package } => Ok(state
            .core
            .settings_of(package)
            .ok_or_else(|| Unanswered::Failed(format!("`{package}` declares no settings")))),
    };
    let (reason, stopped) = match asked {
        Ok(Ok(answer)) => return ToWindow::Answer(Answer { id, answer }),
        Ok(Err(Unanswered::Stopped(failed))) => (failed.reason, true),
        Ok(Err(Unanswered::Failed(reason))) => (reason, false),
        Err(error) => (format!("{error:#}"), false),
    };
    ToWindow::Unanswered(mozaic_window::Unanswered {
        id,
        reason,
        stopped,
    })
}

async fn read_content(state: &Arc<State>, hash: &str) -> Option<String> {
    let bytes = read_bytes(state, hash).await?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

async fn read_bytes(state: &Arc<State>, hash: &str) -> Option<Vec<u8>> {
    let reading = Arc::clone(state);
    let owned = hash.to_owned();
    let bytes = tokio::task::spawn_blocking(move || {
        reading
            .core
            .content
            .reader()
            .ok()?
            .read(&owned, 0, usize::MAX)
            .ok()?
    })
    .await
    .ok()??;
    drop(state.core.content.touch(hash).await);
    Some(bytes)
}

fn no_terminal(outbox: &Outbox, id: Option<u32>, stream: &str) {
    problem(outbox, id, format!("no terminal is open on `{stream}`"));
}

pub fn problem(outbox: &Outbox, id: Option<u32>, reason: String) {
    send(outbox, &ToWindow::Error(Problem { id, reason }));
}

pub fn send(outbox: &Outbox, message: &ToWindow) {
    if let Ok(text) = serde_json::to_string(message) {
        drop(outbox.send(Message::Text(text.into())));
    }
}

fn notice_message(notice: anyhow::Result<Notice>) -> Vec<ToWindow> {
    let notice = match notice {
        Ok(Notice::Failed(failed)) => mozaic_window::Notice {
            pkg: failed.fold,
            strm: Some(failed.stream),
            reason: failed.reason,
            failed: true,
        },
        Ok(Notice::Warning(warning)) => mozaic_window::Notice {
            pkg: warning.fold,
            strm: warning.stream,
            reason: warning.reason,
            failed: false,
        },
        Err(_) => return Vec::new(),
    };
    vec![ToWindow::Notice(notice)]
}

fn reactor_message(notice: anyhow::Result<ReactorNotice>, catalog_listens: bool) -> Vec<ToWindow> {
    match notice {
        Ok(ReactorNotice::Restarted { package, reason }) => vec![
            reactor_notice(
                package.clone(),
                format!("crashed and restarted: {reason}"),
                false,
            ),
            ToWindow::Restarted { value: package },
        ],
        Ok(ReactorNotice::Started { .. }) => Vec::new(),
        Ok(ReactorNotice::Reloaded { package }) => vec![ToWindow::Restarted { value: package }],
        Ok(ReactorNotice::Failed { .. }) if catalog_listens => Vec::new(),
        Ok(ReactorNotice::Failed { package, reason }) => {
            vec![reactor_notice(package, reason, true)]
        }
        Ok(ReactorNotice::Warning { package, reason }) => {
            vec![reactor_notice(package, reason, false)]
        }
        Err(_) => Vec::new(),
    }
}

const EXTENSION_STOPPED: &str = "mozaic:catalog/extension-stopped";
const EXTENSION_RESTARTED: &str = "mozaic:catalog/extension-restarted";
const STOPPED_EXTENSIONS: &str = "mozaic:catalog/stopped-extensions";

fn catalog_fact(notice: &ReactorNotice) -> Option<(&'static str, serde_json::Value)> {
    let (type_name, payload) = match notice {
        ReactorNotice::Failed { package, reason } => (
            EXTENSION_STOPPED,
            serde_json::to_value(mozaic_catalog::ExtensionStopped {
                stop: mozaic_catalog::Stop {
                    pkg: package.clone(),
                    reason: reason.clone(),
                },
            }),
        ),
        ReactorNotice::Started { package }
        | ReactorNotice::Reloaded { package }
        | ReactorNotice::Restarted { package, .. } => (
            EXTENSION_RESTARTED,
            serde_json::to_value(mozaic_catalog::ExtensionRestarted {
                pkg: package.clone(),
            }),
        ),
        ReactorNotice::Warning { .. } => return None,
    };
    payload.ok().map(|payload| (type_name, payload))
}

fn lists(stops: &[mozaic_catalog::Stop], package: &str) -> bool {
    stops.iter().any(|stop| stop.pkg == package)
}

async fn stopped_extensions(state: &State) -> Vec<mozaic_catalog::Stop> {
    let answer = match state.core.ask(CATALOG, STOPPED_EXTENSIONS, "{}").await {
        Ok(Ok(answer)) => serde_json::from_str(&answer).map_err(anyhow::Error::from),
        Ok(Err(Unanswered::Stopped(failed))) => Err(anyhow::anyhow!(failed.reason)),
        Ok(Err(Unanswered::Failed(reason))) => Err(anyhow::anyhow!(reason)),
        Err(error) => Err(error),
    };
    answer.unwrap_or_else(|error| {
        eprintln!("mozaicd: asking which extensions stopped: {error:#}");
        Vec::new()
    })
}

async fn tell_catalog(state: &State, notice: &ReactorNotice) {
    let Some((type_name, payload)) = catalog_fact(notice) else {
        return;
    };
    if !catalog_listens(state) {
        return;
    }
    if let ReactorNotice::Started { package } = notice
        && !lists(&stopped_extensions(state).await, package)
    {
        return;
    }
    if let Err(error) = note_catalog(state, type_name, &payload).await {
        eprintln!("mozaicd: noting that an extension stopped or restarted: {error:#}");
    }
}

async fn hear_reactor(state: &State, notice: anyhow::Result<ReactorNotice>) {
    if let Ok(notice) = &notice {
        tell_catalog(state, notice).await;
    }
    for message in reactor_message(notice, catalog_listens(state)) {
        broadcast(state, &message);
    }
}

async fn hear_stopped(state: &State, stopped: Vec<ReactorNotice>) {
    for notice in stopped {
        hear_reactor(state, Ok(notice)).await;
    }
}

fn forward_reactors(
    state: std::sync::Weak<State>,
    notices: std::sync::mpsc::Receiver<anyhow::Result<ReactorNotice>>,
) {
    let runtime = tokio::runtime::Handle::current();
    tokio::task::spawn_blocking(move || {
        for notice in notices {
            let Some(state) = state.upgrade() else {
                return;
            };
            runtime.block_on(hear_reactor(&state, notice));
        }
    });
}

fn reactor_notice(pkg: String, reason: String, failed: bool) -> ToWindow {
    ToWindow::Notice(mozaic_window::Notice {
        pkg,
        strm: None,
        reason,
        failed,
    })
}

#[cfg(test)]
mod tests {
    use super::{ReactorNotice, catalog_fact, catalog_takes, lists, new_problems, reactor_message};
    use serde_json::json;

    #[test]
    fn catalog_takes_the_lines_about_an_extension_of_yours_that_didnt_load() {
        assert!(catalog_takes(
            "your extension in /yours/queue didn't load: it has 0 .wit files"
        ));
        assert!(catalog_takes(
            "your extension in /yours/queue isn't built yet: run mozaic build /yours/queue"
        ));
        assert!(!catalog_takes(
            "/a/x and /b/x both hold t:x, so only the first loads"
        ));
        assert!(!catalog_takes(
            "git's item is for `x/y`, which no loaded extension offers"
        ));
    }

    #[test]
    fn a_problem_is_shown_once_and_again_after_it_clears_and_comes_back() {
        let (gone, other) = ("t:one was removed".to_owned(), "t:two".to_owned());
        let reloads = [
            vec![gone.clone()],
            vec![gone.clone(), other.clone()],
            vec![other.clone()],
            vec![gone.clone(), other.clone()],
        ];
        let mut shown = Vec::new();
        let mut said = Vec::new();
        for now in reloads {
            said.push(new_problems(&shown, &now).cloned().collect::<Vec<_>>());
            shown = now;
        }
        assert_eq!(said, [vec![gone.clone()], vec![other], vec![], vec![gone]]);
    }

    fn failed() -> ReactorNotice {
        ReactorNotice::Failed {
            package: "mozaic:git".to_owned(),
            reason: "out of fuel".to_owned(),
        }
    }

    #[test]
    fn a_stopped_extension_is_noted_to_catalog_and_a_restart_or_a_reload_clears_it() {
        assert_eq!(
            catalog_fact(&failed()),
            Some((
                "mozaic:catalog/extension-stopped",
                json!({"stop": {"pkg": "mozaic:git", "reason": "out of fuel"}})
            ))
        );
        let reloaded = ReactorNotice::Reloaded {
            package: "mozaic:git".to_owned(),
        };
        let restarted = ReactorNotice::Restarted {
            package: "mozaic:git".to_owned(),
            reason: "crashed".to_owned(),
        };
        for clears in [reloaded, restarted] {
            assert_eq!(
                catalog_fact(&clears),
                Some((
                    "mozaic:catalog/extension-restarted",
                    json!({"pkg": "mozaic:git"})
                ))
            );
        }
        let warning = ReactorNotice::Warning {
            package: "mozaic:git".to_owned(),
            reason: "slow".to_owned(),
        };
        assert_eq!(catalog_fact(&warning), None);
    }

    #[test]
    fn a_start_clears_only_a_stop_catalog_still_lists_and_windows_hear_nothing() {
        let started = ReactorNotice::Started {
            package: "mozaic:git".to_owned(),
        };
        assert_eq!(
            catalog_fact(&started),
            Some((
                "mozaic:catalog/extension-restarted",
                json!({"pkg": "mozaic:git"})
            ))
        );
        let stop = |pkg: &str| mozaic_catalog::Stop {
            pkg: pkg.to_owned(),
            reason: "it couldn't start: no".to_owned(),
        };
        assert!(lists(
            &[stop("mozaic:web"), stop("mozaic:git")],
            "mozaic:git"
        ));
        assert!(!lists(&[stop("mozaic:web")], "mozaic:git"));
        assert!(reactor_message(Ok(started.clone()), true).is_empty());
        assert!(reactor_message(Ok(started), false).is_empty());
    }

    #[test]
    fn a_stop_prints_in_the_terminals_only_while_catalog_is_not_there_to_show_it() {
        assert_eq!(reactor_message(Ok(failed()), false).len(), 1);
        assert!(reactor_message(Ok(failed()), true).is_empty());
        let warning = ReactorNotice::Warning {
            package: "mozaic:git".to_owned(),
            reason: "slow".to_owned(),
        };
        assert_eq!(reactor_message(Ok(warning), true).len(), 1);
    }
}
