use std::path::Path;
use std::time::Duration;

use mozaic_git::CurrentRepo;
use mozaic_reactor::Restarted;
use mozaic_terminal::{CurrentSession, Restart};
use mozaic_wit_json::{Answer, Event, Request, WitResult};

use crate::adapter::{self, DOCKER};
use crate::mozaic_containers::{
    AdapterCommand, AdapterCommandReply, Container, LaunchShell, LaunchShellReply, Placement,
    Reactor, Rebuild, RebuildReply, Run, RunAdapter, RunAdapterReply, Settings, ShellPlaced,
    UseDocker, UseDockerReply, UseMac, UseMacReply,
};
use crate::place::{self, within};

const WITHIN: Duration = Duration::from_secs(30);
const INSTALL_WITHIN: Duration = Duration::from_secs(10 * 60);
const APPLIED_EVERY_MS: u32 = 50;
const APPLIED_TRIES: u32 = 100;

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

async fn restart(stream: &str, rebuild: bool) -> Result<(), String> {
    match mozaic_reactor::request(stream, &Restart { rebuild }).await? {
        WitResult::Ok { .. } => Ok(()),
        WitResult::Err { value } => Err(value),
    }
}

async fn moved(stream: String, folders: Vec<String>) -> Result<(), String> {
    mozaic_reactor::save_setting(&["folders"], &folders)?;
    for _ in 0..APPLIED_TRIES {
        if mozaic_reactor::settings::<Settings>()?.folders == folders {
            break;
        }
        mozaic_reactor::sleep(APPLIED_EVERY_MS).await;
    }
    restart(&stream, false).await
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
        let placed = ShellPlaced {
            container: container.as_ref().map(|container| Container {
                name: container.name.clone(),
                folder: container.folder.display().to_string(),
            }),
        };
        mozaic_reactor::emit(&event.stream, &placed, Some(&event.id))?;
        let value = container.map(|container| container.launch(rebuild));
        Ok(Answer::Now(LaunchShellReply::Ok { value }))
    }

    fn use_docker(&mut self, event: Event<UseDocker>) -> Result<Answer<UseDockerReply>, String> {
        let cwd = cwd_of(&event.stream)?;
        let root = mozaic_reactor::query(&event.stream, &CurrentRepo {})
            .ok()
            .flatten()
            .map(|repo| repo.root);
        let mut folders = mozaic_reactor::settings::<Settings>()?.folders;
        if folders.iter().any(|folder| within(folder, &cwd)) {
            return later::<UseDocker>(
                event.id,
                async move { restart(&event.stream, false).await },
            );
        }
        folders.push(root.unwrap_or(cwd));
        later::<UseDocker>(event.id, moved(event.stream, folders))
    }

    fn use_mac(&mut self, event: Event<UseMac>) -> Result<Answer<UseMacReply>, String> {
        let cwd = cwd_of(&event.stream)?;
        let folders = mozaic_reactor::settings::<Settings>()?.folders;
        let kept: Vec<String> = folders
            .iter()
            .filter(|folder| !within(folder, &cwd))
            .cloned()
            .collect();
        let docker = mozaic_reactor::query(&event.stream, &Placement {})?.is_some();
        match (kept.len() < folders.len(), docker) {
            (true, _) => later::<UseMac>(event.id, moved(event.stream, kept)),
            (false, true) => {
                later::<UseMac>(event.id, async move { restart(&event.stream, false).await })
            }
            (false, false) => Ok(Answer::Now(UseMacReply::Ok { value: () })),
        }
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
        let AdapterCommand { args, version, cwd } = event.payload;
        let Some(adapter) = adapter::adapter(&args, version.as_deref()) else {
            let value = "this agent can't run inside a container yet".to_owned();
            return Ok(Answer::Now(AdapterCommandReply::Err { value }));
        };
        Ok(inside::<AdapterCommand>(event.id, adapter, container, cwd))
    }

    fn run_adapter(&mut self, event: Event<RunAdapter>) -> Result<Answer<RunAdapterReply>, String> {
        let Some(container) = mozaic_reactor::query(&event.stream, &Placement {})? else {
            return Ok(Answer::Now(RunAdapterReply::Ok { value: None }));
        };
        let RunAdapter { adapter, cwd } = event.payload;
        let adapter = adapter::Adapter {
            package: adapter.npm,
            version: adapter.version,
            entry: adapter.entry,
        };
        Ok(inside::<RunAdapter>(event.id, adapter, container, cwd))
    }
}

fn inside<R: Request<Reply = WitResult<Option<Run>, String>>>(
    id: String,
    adapter: adapter::Adapter,
    container: Container,
    cwd: String,
) -> Answer<R::Reply> {
    mozaic_reactor::spawn(async move {
        let installed = adapter::install(&adapter, &cwd).await.map(|()| {
            Some(Run {
                program: DOCKER.to_owned(),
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
