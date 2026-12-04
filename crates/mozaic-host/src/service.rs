use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::Context;
use mozaic_log::{Log, StoredRow};
use mozaic_reply::{Answer, Reply};
use wasmtime::Engine;

use crate::{Cache, CurrentEvent, Host, Notice, Settings, Spec, SystemClock, Unanswered};

enum Command {
    Install(Spec, Answer<()>),
    ReadCurrent(StoredRow, Answer<Result<CurrentEvent, String>>),
    Query(Question, Answer<Result<String, Unanswered>>),
    Memory(Answer<usize>),
    Committed,
    Stop,
}

struct Question {
    package: String,
    stream: String,
    name: String,
    args: String,
}

pub struct FoldHost {
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct FoldReader {
    commands: Sender<Command>,
}

impl FoldReader {
    pub fn read_current(&self, row: StoredRow) -> Reply<Result<CurrentEvent, String>> {
        send(&self.commands, |answer| Command::ReadCurrent(row, answer))
    }

    pub fn query(
        &self,
        package: &str,
        stream: &str,
        name: &str,
        args: &str,
    ) -> Reply<Result<String, Unanswered>> {
        send(&self.commands, |answer| {
            Command::Query(question(package, stream, name, args), answer)
        })
    }
}

fn question(package: &str, stream: &str, name: &str, args: &str) -> Question {
    Question {
        package: package.into(),
        stream: stream.into(),
        name: name.into(),
        args: args.into(),
    }
}

fn send<T: Send + 'static>(
    commands: &Sender<Command>,
    command: impl FnOnce(Answer<T>) -> Command,
) -> Reply<T> {
    let (answer, reply) = mozaic_reply::channel("the fold host");
    drop(commands.send(command(answer)));
    reply
}

impl FoldHost {
    pub fn spawn(
        engine: Engine,
        cache: Cache,
        log: Arc<Log>,
        settings: Settings,
        tick_every: Duration,
    ) -> anyhow::Result<(Self, Receiver<anyhow::Result<Notice>>)> {
        let (commands, inbox) = mpsc::channel();
        log.on_commit({
            let commands = commands.clone();
            move |_| commands.send(Command::Committed).is_ok()
        });
        let (notices, noticed) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("mozaic-host folds".into())
            .spawn(move || {
                match Host::new(engine, cache, log, SystemClock::default(), settings) {
                    Ok(host) => {
                        drop(ready.send(Ok(())));
                        run(host, &inbox, &notices, tick_every);
                    }
                    Err(error) => drop(ready.send(Err(error))),
                }
            })?;
        started.recv().context("the fold host's thread stopped")??;
        Ok((
            FoldHost {
                commands: Some(commands),
                thread: Some(thread),
            },
            noticed,
        ))
    }

    pub fn install(&self, spec: Spec) -> Reply<()> {
        self.request(|answer| Command::Install(spec, answer))
    }

    pub fn read_current(&self, row: StoredRow) -> Reply<Result<CurrentEvent, String>> {
        self.request(|answer| Command::ReadCurrent(row, answer))
    }

    pub fn query(
        &self,
        package: &str,
        stream: &str,
        name: &str,
        args: &str,
    ) -> Reply<Result<String, Unanswered>> {
        self.request(|answer| Command::Query(question(package, stream, name, args), answer))
    }

    pub fn reader(&self) -> Option<FoldReader> {
        self.commands
            .clone()
            .map(|commands| FoldReader { commands })
    }

    pub fn memory(&self) -> Reply<usize> {
        self.request(Command::Memory)
    }

    fn request<T: Send + 'static>(&self, command: impl FnOnce(Answer<T>) -> Command) -> Reply<T> {
        match &self.commands {
            Some(commands) => send(commands, command),
            None => mozaic_reply::channel("the fold host").1,
        }
    }
}

impl Drop for FoldHost {
    fn drop(&mut self) {
        if let Some(commands) = self.commands.take() {
            drop(commands.send(Command::Stop));
        }
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

fn run(
    mut host: Host<SystemClock>,
    inbox: &Receiver<Command>,
    notices: &Sender<anyhow::Result<Notice>>,
    tick_every: Duration,
) {
    let mut next_tick = Instant::now() + tick_every;
    loop {
        let now = Instant::now();
        let done = if now >= next_tick {
            next_tick = now + tick_every;
            host.tick()
        } else {
            match inbox.recv_timeout(next_tick - now) {
                Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => {
                    let done = host.shutdown();
                    report(&mut host, done, notices);
                    return;
                }
                Ok(command) => handle(&mut host, command),
                Err(RecvTimeoutError::Timeout) => continue,
            }
        };
        report(&mut host, done, notices);
    }
}

fn report(
    host: &mut Host<SystemClock>,
    done: anyhow::Result<()>,
    notices: &Sender<anyhow::Result<Notice>>,
) {
    if let Err(error) = done {
        drop(notices.send(Err(error)));
    }
    for notice in host.take_notices() {
        drop(notices.send(Ok(notice)));
    }
}

fn handle(host: &mut Host<SystemClock>, command: Command) -> anyhow::Result<()> {
    match command {
        Command::Install(spec, answer) => {
            host.install(spec);
            answer.send(Ok(()));
        }
        Command::ReadCurrent(row, answer) => answer.send(host.read_current(row)),
        Command::Query(question, answer) => answer.send(host.query(
            &question.package,
            &question.stream,
            &question.name,
            &question.args,
        )),
        Command::Memory(answer) => answer.send(Ok(host.memory())),
        Command::Committed => return host.pull(),
        Command::Stop => {}
    }
    Ok(())
}
