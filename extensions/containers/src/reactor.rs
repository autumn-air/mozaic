use std::path::Path;
use std::time::Duration;

use mozaic_attention::{Action, Clear, Raise, Severity};
use mozaic_git::CurrentRepo;
use mozaic_reactor::{Command, Process, Restarted};
use mozaic_terminal::{CurrentSession, OpenPage, Restart, SessionEnded};
use mozaic_wit_json::{Answer, Event, Request, WitResult};

use crate::adapter;
use crate::mozaic_containers::{
    AdapterCommand, AdapterCommandReply, AskUseMac, AskUseMacReply, Container, LaunchShell,
    LaunchShellReply, More, MoreReply, OpenServer, OpenServerReply, Placement, PublishPort,
    PublishPortReply, Reactor, Rebuild, RebuildReply, Run, RunAdapter, RunAdapterReply, Runtime,
    RuntimePlaced, Settings, ShellPlaced, StopServer, StopServerReply, UseApple, UseAppleReply,
    UseDocker, UseDockerReply, UseMac, UseMacReply, WhichRuntime,
};
use crate::place::{self, within};
use crate::runtimes;
use crate::servers;

const ATTENTION: &str = mozaic_attention::PACKAGE;
const WITHIN: Duration = Duration::from_secs(30);
const INSTALL_WITHIN: Duration = Duration::from_secs(10 * 60);
const APPLIED_EVERY_MS: u32 = 50;
const APPLIED_TRIES: u32 = 100;
const STOP_STEP_SECONDS: u32 = 60;

type Done = WitResult<(), String>;

#[derive(Default)]
pub struct Containers;

fn cwd_of(stream: &str) -> Result<String, String> {
    mozaic_reactor::query(stream, &CurrentSession {})?
        .map(|session| session.cwd)
        .ok_or_else(|| "this terminal hasn't started yet".to_owned())
}

fn later<R: Request<Reply = Done>>(
    id: String,
    work: impl Future<Output = Result<(), String>> + 'static,
) -> Result<Answer<Done>, String> {
    mozaic_reactor::spawn(async move {
        let done = WitResult::from(work.await);
        if let Err(reason) = mozaic_reactor::reply::<R>(&id, &done) {
            eprintln!("couldn't answer {id}: {reason}");
        }
    });
    Ok(Answer::Later(WITHIN))
}

fn leaving(stream: &str) -> String {
    format!("leave-container:{stream}")
}

async fn ask_to_leave(stream: String) -> Result<(), String> {
    if mozaic_reactor::query(&stream, &Placement {})?.is_none() {
        return Ok(());
    }
    let folder = folder_name(&stream).await;
    let raise = Raise {
        key: leaving(&stream),
        severity: Severity::Warn,
        title: format!("Your agent asks to leave {folder}'s container and run on this Mac"),
        detail: None,
        panel: None,
        workspace: None,
        actions: vec![Action {
            label: "Move to this Mac".to_owned(),
            strm: stream,
            request: format!("{}/use-mac", crate::mozaic_containers::PACKAGE),
            payload: "{}".to_owned(),
            emphasis: None,
        }],
    };
    match mozaic_reactor::request(ATTENTION, &raise).await? {
        WitResult::Ok { .. } => Ok(()),
        WitResult::Err { value } => Err(value),
    }
}

async fn restart(stream: &str, rebuild: bool) -> Result<(), String> {
    match mozaic_reactor::request(stream, &Restart { rebuild }).await? {
        WitResult::Ok { .. } => Ok(()),
        WitResult::Err { value } => Err(value),
    }
}

async fn moved(stream: String, docker: Vec<String>, apple: Vec<String>) -> Result<(), String> {
    mozaic_reactor::save_setting(&["folders"], &docker)?;
    mozaic_reactor::save_setting(&["apple-folders"], &apple)?;
    for _ in 0..APPLIED_TRIES {
        let saved = mozaic_reactor::settings::<Settings>()?;
        if saved.folders == docker && saved.apple_folders == apple {
            break;
        }
        mozaic_reactor::sleep(APPLIED_EVERY_MS).await;
    }
    restart(&stream, false).await
}

fn without(folders: &[String], cwd: &str) -> Vec<String> {
    folders
        .iter()
        .filter(|folder| !within(folder, cwd))
        .cloned()
        .collect()
}

fn choose<R: Request<Reply = Done>>(
    event: Event<impl Sized>,
    target: Runtime,
) -> Result<Answer<Done>, String> {
    let cwd = cwd_of(&event.stream)?;
    let root = mozaic_reactor::query(&event.stream, &CurrentRepo {})
        .ok()
        .flatten()
        .map(|repo| repo.root);
    let settings = mozaic_reactor::settings::<Settings>()?;
    let (mut mine, mut other) = match target {
        Runtime::Docker => (settings.folders, settings.apple_folders),
        Runtime::Apple => (settings.apple_folders, settings.folders),
    };
    if mine.iter().any(|folder| within(folder, &cwd)) {
        let stream = event.stream;
        return later::<R>(event.id, async move { restart(&stream, false).await });
    }
    other = without(&other, &cwd);
    mine.push(root.unwrap_or(cwd));
    let (docker, apple) = match target {
        Runtime::Docker => (mine, other),
        Runtime::Apple => (other, mine),
    };
    later::<R>(event.id, moved(event.stream, docker, apple))
}

async fn folder_name(stream: &str) -> String {
    mozaic_reactor::query(stream, &Placement {})
        .ok()
        .flatten()
        .and_then(|container| {
            Path::new(&container.folder)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "This folder".to_owned())
}

impl Restarted for Containers {}

impl Reactor for Containers {
    fn launch_shell(
        &mut self,
        event: Event<LaunchShell>,
    ) -> Result<Answer<LaunchShellReply>, String> {
        let LaunchShell { cwd, rebuild } = event.payload;
        let settings = mozaic_reactor::settings::<Settings>()?;
        let container = place::for_cwd(&settings, Path::new(&cwd));
        let runtime = RuntimePlaced {
            runtime: container.as_ref().map(|container| container.runtime),
        };
        mozaic_reactor::emit(&event.stream, &runtime, Some(&event.id))?;
        let placed = ShellPlaced {
            container: container.as_ref().map(|container| Container {
                name: container.name.clone(),
                folder: container.folder.display().to_string(),
            }),
        };
        mozaic_reactor::emit(&event.stream, &placed, Some(&event.id))?;
        if let Some(container) = &container {
            servers::join(
                &event.stream,
                &container.name,
                container.runtime,
                container.ports.clone(),
            );
        }
        let value = container.map(|container| container.launch(rebuild));
        Ok(Answer::Now(LaunchShellReply::Ok { value }))
    }

    fn use_docker(&mut self, event: Event<UseDocker>) -> Result<Answer<UseDockerReply>, String> {
        choose::<UseDocker>(event, Runtime::Docker)
    }

    fn use_apple(&mut self, event: Event<UseApple>) -> Result<Answer<UseAppleReply>, String> {
        choose::<UseApple>(event, Runtime::Apple)
    }

    fn ask_use_mac(&mut self, event: Event<AskUseMac>) -> Result<Answer<AskUseMacReply>, String> {
        later::<AskUseMac>(event.id, ask_to_leave(event.stream))
    }

    fn use_mac(&mut self, event: Event<UseMac>) -> Result<Answer<UseMacReply>, String> {
        let asked = Clear {
            key: leaving(&event.stream),
        };
        mozaic_reactor::spawn(async move {
            drop(mozaic_reactor::request(ATTENTION, &asked).await);
        });
        let cwd = cwd_of(&event.stream)?;
        let settings = mozaic_reactor::settings::<Settings>()?;
        let docker = without(&settings.folders, &cwd);
        let apple = without(&settings.apple_folders, &cwd);
        let listed =
            docker.len() < settings.folders.len() || apple.len() < settings.apple_folders.len();
        let placed = mozaic_reactor::query(&event.stream, &Placement {})?.is_some();
        match (listed, placed) {
            (true, _) => later::<UseMac>(event.id, moved(event.stream, docker, apple)),
            (false, true) => {
                later::<UseMac>(event.id, async move { restart(&event.stream, false).await })
            }
            (false, false) => Ok(Answer::Now(UseMacReply::Ok { value: () })),
        }
    }

    fn session_ended(&mut self, event: Event<SessionEnded>) -> Result<(), String> {
        let Some(left) = servers::leave(&event.stream) else {
            return Ok(());
        };
        let wait = mozaic_reactor::settings::<Settings>()?.stop_after;
        if wait > 0 {
            mozaic_reactor::spawn(stopping(left, wait));
        }
        Ok(())
    }

    fn stop_server(&mut self, event: Event<StopServer>) -> Result<Answer<StopServerReply>, String> {
        let name = placed_name(&event.stream)?;
        let runtime = runtime_in(&event.stream)?;
        let pid = event.payload.pid.to_string();
        later::<StopServer>(event.id, async move {
            let program = adapter::program(runtime);
            let user = match runtime {
                Runtime::Docker => "-u",
                Runtime::Apple => "--user",
            };
            let args = ["exec", user, "0", &name, "kill", &pid];
            let output = Process::run(&Command::new(program, &args, "/")).await;
            if output.succeeded() {
                return Ok(());
            }
            Err(format!("couldn't stop {pid}: {}", output.tail(2)))
        })
    }

    fn open_server(&mut self, event: Event<OpenServer>) -> Result<Answer<OpenServerReply>, String> {
        let url = format!("http://{}", event.payload.address);
        let stream = event.stream;
        later::<OpenServer>(event.id, async move {
            match mozaic_reactor::request(&stream, &OpenPage { url }).await? {
                WitResult::Ok { .. } => Ok(()),
                WitResult::Err { value } => Err(value),
            }
        })
    }

    fn publish_port(
        &mut self,
        event: Event<PublishPort>,
    ) -> Result<Answer<PublishPortReply>, String> {
        let mut ports = mozaic_reactor::settings::<Settings>()?.ports;
        let port = event.payload.port.to_string();
        if !ports.contains(&port) {
            ports.push(port);
        }
        mozaic_reactor::save_setting(&["ports"], &ports)?;
        let stream = event.stream;
        later::<PublishPort>(event.id, async move {
            for _ in 0..APPLIED_TRIES {
                if mozaic_reactor::settings::<Settings>()?.ports == ports {
                    break;
                }
                mozaic_reactor::sleep(APPLIED_EVERY_MS).await;
            }
            restart(&stream, true).await
        })
    }

    fn more(&mut self, event: Event<More>) -> Result<Answer<MoreReply>, String> {
        let Event { id, stream, .. } = event;
        let here = mozaic_reactor::query(&stream, &WhichRuntime {})?;
        mozaic_reactor::spawn(async move {
            let checked = Command::new("/bin/sh", &["-c", runtimes::STATUS], "/");
            let output = Process::run(&checked).await;
            let folder = folder_name(&stream).await;
            let entries = runtimes::entries(runtimes::states(&output.text()), here, &folder);
            let reply = MoreReply::Ok { value: entries };
            if let Err(reason) = mozaic_reactor::reply::<More>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn rebuild(&mut self, event: Event<Rebuild>) -> Result<Answer<RebuildReply>, String> {
        later::<Rebuild>(event.id, async move { restart(&event.stream, true).await })
    }

    fn adapter_command(
        &mut self,
        event: Event<AdapterCommand>,
    ) -> Result<Answer<AdapterCommandReply>, String> {
        let Some(container) = mozaic_reactor::query(&event.stream, &Placement {})? else {
            return Ok(Answer::Now(AdapterCommandReply::Ok { value: None }));
        };
        let runtime =
            mozaic_reactor::query(&event.stream, &WhichRuntime {})?.unwrap_or(Runtime::Docker);
        let AdapterCommand { args, version, cwd } = event.payload;
        let Some(adapter) = adapter::adapter(&args, version.as_deref()) else {
            let value = "this agent can't run inside a container yet".to_owned();
            return Ok(Answer::Now(AdapterCommandReply::Err { value }));
        };
        Ok(inside::<AdapterCommand>(
            event.id, runtime, adapter, container, cwd,
        ))
    }

    fn run_adapter(&mut self, event: Event<RunAdapter>) -> Result<Answer<RunAdapterReply>, String> {
        let Some(container) = mozaic_reactor::query(&event.stream, &Placement {})? else {
            return Ok(Answer::Now(RunAdapterReply::Ok { value: None }));
        };
        let runtime =
            mozaic_reactor::query(&event.stream, &WhichRuntime {})?.unwrap_or(Runtime::Docker);
        let RunAdapter { adapter, cwd } = event.payload;
        let adapter = adapter::Adapter {
            package: adapter.npm,
            version: adapter.version,
            entry: adapter.entry,
        };
        Ok(inside::<RunAdapter>(
            event.id, runtime, adapter, container, cwd,
        ))
    }
}

fn placed_name(stream: &str) -> Result<String, String> {
    mozaic_reactor::query(stream, &Placement {})?
        .map(|container| container.name)
        .ok_or_else(|| "this terminal isn't in a container".to_owned())
}

fn runtime_in(stream: &str) -> Result<Runtime, String> {
    Ok(mozaic_reactor::query(stream, &WhichRuntime {})?.unwrap_or(Runtime::Docker))
}

async fn stopping(left: servers::Left, seconds: u32) {
    let mut waited = 0;
    while waited < seconds {
        let step = (seconds - waited).min(STOP_STEP_SECONDS);
        mozaic_reactor::sleep(step * 1000).await;
        waited += step;
        if !servers::alone(&left.name, left.generation) {
            return;
        }
    }
    let program = adapter::program(left.runtime);
    let output = Process::run(&Command::new(program, &["stop", &left.name], "/")).await;
    if !output.succeeded() {
        eprintln!("couldn't stop {}: {}", left.name, output.tail(2));
    }
}

fn inside<R: Request<Reply = WitResult<Option<Run>, String>>>(
    id: String,
    runtime: Runtime,
    adapter: adapter::Adapter,
    container: Container,
    cwd: String,
) -> Answer<R::Reply> {
    mozaic_reactor::spawn(async move {
        let installed = adapter::install(runtime, &adapter, &cwd).await.map(|()| {
            Some(Run {
                program: adapter::program(runtime).to_owned(),
                args: adapter::running(&adapter, &container.name, &cwd),
            })
        });
        let reply = WitResult::from(installed);
        if let Err(reason) = mozaic_reactor::reply::<R>(&id, &reply) {
            eprintln!("couldn't answer {id}: {reason}");
        }
    });
    Answer::Later(INSTALL_WITHIN)
}
