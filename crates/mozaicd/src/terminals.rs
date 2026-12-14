use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use mozaic_host::Asked;
use mozaic_pty::{
    Cleared, CommandFinished, CommandStarted, FolderChanged, InputSent, InputWanted, Launch,
    ListeningStarted, ListeningStopped, OutputPiped, ShellEnded, ShellStarted, Start,
    StyledRun as Styled,
};
use mozaic_terminal::capture::{Capture, Captured, pages};
use mozaic_terminal::{ContentRef, StyledRun};
use mozaic_wit_json::{Fact, U64, WitResult};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::MissedTickBehavior;

use crate::ports;
use crate::remembered::Remembered;
use crate::server::{State, changed};
use crate::shells;
use crate::terminal::{Output, Shell, Terminal, output_channel, saved_key};

const FRAME_EVERY: Duration = Duration::from_millis(16);
const SHELL: &str = "/bin/zsh";
const BLOCK_OUTPUT: &str = "block-output";
const PORTS_EVERY: Duration = Duration::from_secs(1);
const ENDS_WITHIN: Duration = Duration::from_secs(5);
const LAUNCH_WITHIN: Duration = Duration::from_secs(5);
const SIZE: (u16, u16) = (100, 30);

pub async fn open(
    state: &Arc<State>,
    stream: &str,
    size: (u16, u16),
    cwd: Option<String>,
) -> anyhow::Result<()> {
    start(state, stream, size, cwd.map(PathBuf::from), false).await
}

pub async fn restart(state: &Arc<State>, stream: &str, rebuild: bool) -> Result<(), String> {
    let running = state.terminals.lock().await.get(stream).cloned();
    let size = running.as_ref().map_or(SIZE, |terminal| terminal.size());
    if let Some(terminal) = &running {
        terminal.end();
        let deadline = Instant::now() + ENDS_WITHIN;
        while !terminal.ended() {
            if Instant::now() > deadline {
                return Err("the shell didn't stop, so it wasn't restarted".into());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
    start(state, stream, size, None, rebuild)
        .await
        .map_err(|error| format!("restarting a terminal: {error:#}"))?;
    let started = state.terminals.lock().await.get(stream).cloned();
    if let (Some(ended), Some(started)) = (running, started) {
        ended.hand_over(&started);
    }
    Ok(())
}

pub async fn stop_process(state: &State, stream: &str, pid: u32) -> Result<(), String> {
    if !ports::belongs(&roots(state, stream).await, pid) {
        return Err(format!("process {pid} isn't running in that terminal"));
    }
    std::process::Command::new("/bin/kill")
        .arg(pid.to_string())
        .status()
        .map_err(|error| format!("stopping {pid}: {error}"))
        .map(drop)
}

async fn start(
    state: &Arc<State>,
    stream: &str,
    (columns, rows): (u16, u16),
    asked: Option<PathBuf>,
    rebuild: bool,
) -> anyhow::Result<()> {
    if state
        .terminals
        .lock()
        .await
        .get(stream)
        .is_some_and(|terminal| !terminal.ended())
    {
        return Ok(());
    }
    let held = state.paths.holder_socket(stream);
    let remembered = remembered(state, stream).await;
    let (output, outputs) = output_channel();
    if let Some(socket) = state.paths.running_holder(stream) {
        let cwd = remembered.cwd.clone().unwrap_or_default();
        let running = remembered.running.then(Instant::now);
        let capture = Capture::resumed(cwd, running.is_some());
        let key = (socket == held)
            .then(|| saved_key(&state.paths.holder_key(stream)))
            .flatten();
        if let Ok(terminal) = Terminal::reattach(
            &socket,
            columns,
            rows,
            capture,
            key.as_deref(),
            output.clone(),
        ) {
            return keep(state, stream, terminal, outputs, None, running).await;
        }
    }
    let start = if remembered.started {
        Start::Restarted
    } else {
        Start::Started
    };
    let cwd = remembered
        .cwd
        .map(PathBuf::from)
        .or(asked)
        .filter(|cwd| cwd.is_dir())
        .unwrap_or_else(|| state.paths.home.clone());
    let launch = launched(state, stream, &cwd, rebuild).await;
    let (output, outputs) = output_channel();
    let terminal = Terminal::spawn(
        &Shell {
            stream,
            holder: &state.paths.holder,
            held: &held,
            key_file: &state.paths.holder_key(stream),
            socket: &state.paths.socket(),
            bin: &state.paths.bin,
            launch: launch.as_ref(),
            integration: &state.paths.shell,
            home: &state.paths.home,
            cwd: &cwd,
            columns,
            rows,
            keep_prompt_eol_mark: state.settings.borrow().terminal.keep_prompt_eol_mark,
            input_prefixes: &input_prefixes(state),
        },
        output,
    )?;
    let started = ShellStarted {
        shell: launch.map_or_else(|| SHELL.into(), |launch| launch.shell),
        cwd: cwd.display().to_string(),
        start,
    };
    keep(state, stream, terminal, outputs, Some(started), None).await
}

async fn keep(
    state: &Arc<State>,
    stream: &str,
    terminal: Arc<Terminal>,
    outputs: UnboundedReceiver<Output>,
    started: Option<ShellStarted>,
    running: Option<Instant>,
) -> anyhow::Result<()> {
    state
        .terminals
        .lock()
        .await
        .insert(stream.to_owned(), Arc::clone(&terminal));
    if let Some(started) = started {
        emit(state, stream, &started).await?;
    }
    let mut tasks = state.tasks.lock().await;
    tasks.spawn(record(
        Arc::clone(state),
        stream.to_owned(),
        Arc::clone(&terminal),
        outputs,
        running,
    ));
    tasks.spawn(watch_ports(
        Arc::clone(state),
        stream.to_owned(),
        Arc::clone(&terminal),
    ));
    tasks.spawn(frames(terminal));
    Ok(())
}

async fn watch_ports(state: Arc<State>, stream: String, terminal: Arc<Terminal>) {
    let mut open = remembered(&state, &stream).await.ports;
    let mut every = tokio::time::interval(PORTS_EVERY);
    every.set_missed_tick_behavior(MissedTickBehavior::Skip);
    while !terminal.ended() {
        every.tick().await;
        let roots = roots(&state, &stream).await;
        if roots.is_empty() {
            continue;
        }
        let Ok(now) = tokio::task::spawn_blocking(move || ports::under(&roots)).await else {
            continue;
        };
        for gone in open.iter().filter(|port| !now.contains(port)) {
            let stopped = ListeningStopped {
                pid: gone.pid,
                port: gone.port,
            };
            drop(emit(&state, &stream, &stopped).await);
        }
        for new in now.iter().filter(|port| !open.contains(port)) {
            let started = ListeningStarted {
                pid: new.pid,
                port: new.port,
                process: new.process.clone(),
            };
            drop(emit(&state, &stream, &started).await);
        }
        open = now;
    }
}

pub async fn roots(state: &State, stream: &str) -> Vec<u32> {
    let holder = state
        .terminals
        .lock()
        .await
        .get(stream)
        .and_then(|terminal| terminal.process());
    let tagged = state
        .tagged
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(stream)
        .cloned()
        .unwrap_or_default();
    holder.into_iter().chain(tagged).collect()
}

async fn remembered(state: &State, stream: &str) -> Remembered {
    let Ok(reader) = state.core.reader() else {
        return Remembered::default();
    };
    let stream = stream.to_owned();
    tokio::task::spawn_blocking(move || Remembered::read(&reader, &stream))
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
}

async fn launched(state: &State, stream: &str, cwd: &Path, rebuild: bool) -> Option<Launch> {
    for offered in state.core.contributions("launcher") {
        let Some(request) = serde_json::from_str::<serde_json::Value>(&offered.table)
            .ok()
            .and_then(|launcher| launcher["request"].as_str().map(str::to_owned))
        else {
            continue;
        };
        let asked = Asked {
            stream: stream.to_owned(),
            type_name: format!("{}/{request}", offered.pkg),
            payload: serde_json::json!({ "cwd": cwd, "rebuild": rebuild }),
            source: shells::PTY.to_owned(),
        };
        let reply = tokio::time::timeout(LAUNCH_WITHIN, state.core.request(asked)).await;
        let answered = match reply {
            Ok(Ok(reply)) => serde_json::from_str::<WitResult<Option<Launch>, String>>(&reply)
                .map_err(|error| error.to_string()),
            Ok(Err(error)) => Err(format!("{error:#}")),
            Err(_) => Err(format!("no answer within {}s", LAUNCH_WITHIN.as_secs())),
        };
        match answered {
            Ok(WitResult::Ok {
                value: Some(launch),
            }) => return Some(launch),
            Ok(WitResult::Ok { value: None }) => {}
            Ok(WitResult::Err { value }) | Err(value) => {
                eprintln!(
                    "mozaicd: `{}/{request}` couldn't launch `{stream}`: {value}",
                    offered.pkg
                );
            }
        }
    }
    None
}

fn input_prefixes(state: &State) -> String {
    state
        .core
        .contributions("input-mode")
        .iter()
        .filter_map(|offered| serde_json::from_str::<serde_json::Value>(&offered.table).ok())
        .filter_map(|mode| mode["prefix"].as_str().map(str::to_owned))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

async fn emit<F: Fact>(state: &State, stream: &str, fact: &F) -> anyhow::Result<()> {
    state
        .core
        .emit(stream, F::TYPE, &serde_json::to_value(fact)?)
        .await?;
    changed(state, stream).await;
    Ok(())
}

async fn record(
    state: Arc<State>,
    stream: String,
    terminal: Arc<Terminal>,
    mut outputs: UnboundedReceiver<Output>,
    mut running: Option<Instant>,
) {
    while let Some(output) = outputs.recv().await {
        let recorded = match output {
            Output::Captured(Captured::CwdChanged(cwd)) => {
                emit(&state, &stream, &FolderChanged { cwd }).await
            }
            Output::Captured(Captured::BlockStarted {
                command,
                cwd,
                styled_command,
            }) => emit(
                &state,
                &stream,
                &CommandStarted {
                    command,
                    cwd,
                    styled_command: styled_command
                        .map(|runs| runs.into_iter().map(styled).collect()),
                },
            )
            .await
            .map(|_| running = Some(Instant::now())),
            Output::Captured(Captured::BlockFinished {
                exit_code,
                lines,
                dropped,
                piped,
            }) => match running.take() {
                Some(started) => {
                    let finished =
                        finish(&state, &stream, started, exit_code, &lines, dropped).await;
                    match (finished, piped) {
                        (Ok(pages), Some(piped)) => {
                            let piped = OutputPiped {
                                prefix: piped.prefix,
                                text: piped.text,
                                command: piped.command,
                                cwd: piped.cwd,
                                exit_code,
                                dropped,
                                pages,
                            };
                            emit(&state, &stream, &piped).await
                        }
                        (finished, _) => finished.map(drop),
                    }
                }
                None => Ok(()),
            },
            Output::Captured(Captured::InputWanted { prefix, cwd }) => {
                emit(&state, &stream, &InputWanted { prefix, cwd }).await
            }
            Output::Captured(Captured::Input { prefix, text, cwd }) => {
                emit(&state, &stream, &InputSent { prefix, text, cwd }).await
            }
            Output::Captured(Captured::Cleared { cwd }) => {
                emit(
                    &state,
                    &stream,
                    &Cleared {
                        shell: SHELL.into(),
                        cwd,
                    },
                )
                .await
            }
            Output::Ended => {
                let exit_code = terminal.exit_code();
                state.terminals.lock().await.remove(&stream);
                emit(&state, &stream, &ShellEnded { exit_code }).await
            }
        };
        if let Err(error) = recorded {
            eprintln!("mozaicd: recording `{stream}`: {error:#}");
        }
    }
}

async fn finish(
    state: &State,
    stream: &str,
    started: Instant,
    exit_code: Option<i32>,
    lines: &[mozaic_terminal::OutputLine],
    dropped: u32,
) -> anyhow::Result<Vec<ContentRef>> {
    let mut stored = Vec::new();
    for page in pages(lines)? {
        let content = state.core.content.put(BLOCK_OUTPUT, page).await?;
        stored.push(ContentRef {
            hash: content.hash,
            bytes: U64(content.bytes),
        });
    }
    emit(
        state,
        stream,
        &CommandFinished {
            exit_code,
            duration_ms: U64(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)),
            lines: u32::try_from(lines.len()).unwrap_or(u32::MAX),
            dropped,
            pages: stored.clone(),
        },
    )
    .await?;
    Ok(stored)
}

fn styled(run: StyledRun) -> Styled {
    Styled {
        text: run.text,
        fg: run.fg,
        bg: run.bg,
        flgs: run.flgs,
        cells: run.cells,
    }
}

async fn frames(terminal: Arc<Terminal>) {
    let mut ticks = tokio::time::interval(FRAME_EVERY);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    while !terminal.ended() {
        ticks.tick().await;
        terminal.tick();
    }
    terminal.tick();
}
