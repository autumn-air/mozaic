use std::cell::RefCell;
use std::collections::HashMap;

use futures::StreamExt;
use mozaic_reactor::{Command, Process};

use crate::adapter;
use crate::mozaic_containers::{Reach, Runtime, Server, ServerClosed, ServerOpened};

const WATCH: &str = include_str!("watch.sh");
const RETRY_MS: u32 = 2000;
const SNAPSHOT_END: &str = ".";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listener {
    pub pid: u32,
    pub port: u16,
    pub name: String,
    pub local: bool,
    pub terminal: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub address: Option<String>,
    pub listeners: Vec<Listener>,
}

pub fn parse(lines: &[String]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["I", address] => snapshot.address = Some((*address).to_owned()),
            ["S", port, scope, pid, terminal, name @ ..] => {
                let (Ok(port), Ok(pid)) = (port.parse(), pid.parse()) else {
                    continue;
                };
                snapshot.listeners.push(Listener {
                    pid,
                    port,
                    name: name.join(" "),
                    local: *scope == "local",
                    terminal: (*terminal != "-").then(|| (*terminal).to_owned()),
                });
            }
            _ => {}
        }
    }
    snapshot
}

fn published_at(ports: &[String], inside: u16) -> Option<u16> {
    ports.iter().find_map(|spec| match spec.split_once(':') {
        Some((host, container)) if container.parse() == Ok(inside) => host.parse().ok(),
        None if spec.parse() == Ok(inside) => Some(inside),
        _ => None,
    })
}

pub fn served(
    listener: &Listener,
    runtime: Runtime,
    ports: &[String],
    address: Option<&str>,
) -> Server {
    let (reach, open) = if listener.local {
        (Reach::OnlyInside, None)
    } else if let Some(host) = published_at(ports, listener.port) {
        (Reach::Reachable, Some(format!("localhost:{host}")))
    } else {
        match (runtime, address) {
            (Runtime::Apple, Some(address)) => (
                Reach::Reachable,
                Some(format!("{address}:{}", listener.port)),
            ),
            _ => (Reach::NotPublished, None),
        }
    };
    Server {
        pid: listener.pid,
        port: listener.port,
        name: listener.name.clone(),
        reach,
        address: open,
    }
}

struct Watched {
    runtime: Runtime,
    ports: Vec<String>,
    streams: Vec<String>,
    watching: bool,
    generation: u64,
    open: HashMap<(u32, u16), (Server, Vec<String>)>,
}

thread_local! {
    static WATCHED: RefCell<HashMap<String, Watched>> = RefCell::new(HashMap::new());
}

pub fn join(stream: &str, name: &str, runtime: Runtime, ports: Vec<String>) {
    leave(stream);
    let start = WATCHED.with_borrow_mut(|all| {
        let watched = all.entry(name.to_owned()).or_insert_with(|| Watched {
            runtime,
            ports: Vec::new(),
            streams: Vec::new(),
            watching: false,
            generation: 0,
            open: HashMap::new(),
        });
        watched.runtime = runtime;
        watched.ports = ports;
        watched.streams.push(stream.to_owned());
        watched.generation += 1;
        !std::mem::replace(&mut watched.watching, true)
    });
    if start {
        let name = name.to_owned();
        mozaic_reactor::spawn(async move { watch(name).await });
    }
}

pub struct Left {
    pub name: String,
    pub runtime: Runtime,
    pub generation: u64,
}

pub fn leave(stream: &str) -> Option<Left> {
    WATCHED.with_borrow_mut(|all| {
        let (name, watched) = all
            .iter_mut()
            .find(|(_, watched)| watched.streams.iter().any(|known| known == stream))?;
        watched.streams.retain(|known| known != stream);
        watched.generation += 1;
        if watched.streams.is_empty() {
            watched.open.clear();
        }
        Some(Left {
            name: name.clone(),
            runtime: watched.runtime,
            generation: watched.generation,
        })
    })
}

pub fn alone(name: &str, generation: u64) -> bool {
    WATCHED.with_borrow(|all| {
        all.get(name)
            .is_some_and(|watched| watched.streams.is_empty() && watched.generation == generation)
    })
}

fn wanted(name: &str) -> bool {
    WATCHED.with_borrow(|all| {
        all.get(name)
            .is_some_and(|watched| !watched.streams.is_empty())
    })
}

fn runtime_of(name: &str) -> Option<Runtime> {
    WATCHED.with_borrow(|all| all.get(name).map(|watched| watched.runtime))
}

pub fn watching(runtime: Runtime, name: &str) -> (&'static str, Vec<String>) {
    let program = adapter::program(runtime);
    let user = match runtime {
        Runtime::Docker => "-u",
        Runtime::Apple => "--user",
    };
    (
        program,
        ["exec", user, "0", name, "sh", "-c", WATCH]
            .map(str::to_owned)
            .to_vec(),
    )
}

async fn watch(name: String) {
    while wanted(&name) {
        if let Some(runtime) = runtime_of(&name) {
            let (program, args) = watching(runtime, &name);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let process = Process::start(&Command::new(program, &args, "/"));
            let mut lines = Box::pin(process.lines());
            let mut taken = Vec::new();
            while let Some(line) = lines.next().await {
                if line != SNAPSHOT_END {
                    taken.push(line);
                    continue;
                }
                apply(&name, &parse(&std::mem::take(&mut taken)));
                if !wanted(&name) {
                    process.kill();
                    break;
                }
            }
        }
        mozaic_reactor::sleep(RETRY_MS).await;
    }
    WATCHED.with_borrow_mut(|all| {
        if let Some(watched) = all.get_mut(&name) {
            watched.watching = false;
            if watched.streams.is_empty() {
                all.remove(&name);
            }
        }
    });
}

fn targets(streams: &[String], listener: &Listener) -> Vec<String> {
    match &listener.terminal {
        Some(terminal) if streams.contains(terminal) => vec![terminal.clone()],
        _ => streams.to_vec(),
    }
}

pub fn apply(name: &str, snapshot: &Snapshot) {
    let (opened, closed) = WATCHED.with_borrow_mut(|all| {
        let Some(watched) = all.get_mut(name) else {
            return (Vec::new(), Vec::new());
        };
        let mut opened = Vec::new();
        let mut now = HashMap::new();
        for listener in &snapshot.listeners {
            let server = served(
                listener,
                watched.runtime,
                &watched.ports,
                snapshot.address.as_deref(),
            );
            let key = (server.pid, server.port);
            let streams = match watched.open.get(&key) {
                Some((known, streams)) if *known == server => streams.clone(),
                _ => {
                    let streams = targets(&watched.streams, listener);
                    opened.extend(
                        streams
                            .iter()
                            .map(|stream| (stream.clone(), server.clone())),
                    );
                    streams
                }
            };
            now.insert(key, (server, streams));
        }
        let closed: Vec<(String, ServerClosed)> = watched
            .open
            .iter()
            .filter(|(key, _)| !now.contains_key(key))
            .flat_map(|((pid, port), (_, streams))| {
                streams.iter().map(|stream| {
                    (
                        stream.clone(),
                        ServerClosed {
                            pid: *pid,
                            port: *port,
                        },
                    )
                })
            })
            .collect();
        watched.open = now;
        (opened, closed)
    });
    for (stream, server) in opened {
        emit(&stream, &ServerOpened { server });
    }
    for (stream, gone) in closed {
        emit(&stream, &gone);
    }
}

fn emit<F: mozaic_wit_json::Fact>(stream: &str, fact: &F) {
    if let Err(reason) = mozaic_reactor::emit(stream, fact, None) {
        eprintln!("couldn't say {stream}'s server: {reason}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn a_snapshot_reads_the_address_and_each_listener_with_its_terminal() {
        let snapshot = parse(&lines(
            "I 192.168.64.3\nS 5173 any 42 terminal:a node\nS 8000 local 77 - python3 -m http\nS x any 1 - bad",
        ));
        assert_eq!(snapshot.address.as_deref(), Some("192.168.64.3"));
        assert_eq!(snapshot.listeners.len(), 2);
        assert_eq!(
            snapshot.listeners[0].terminal.as_deref(),
            Some("terminal:a")
        );
        assert!(snapshot.listeners[1].local);
        assert_eq!(snapshot.listeners[1].terminal, None);
        assert_eq!(snapshot.listeners[1].name, "python3 -m http");
    }

    fn listener(port: u16, local: bool) -> Listener {
        Listener {
            pid: 9,
            port,
            name: "node".into(),
            local,
            terminal: None,
        }
    }

    #[test]
    fn a_published_port_opens_at_localhost_and_others_depend_on_the_runtime() {
        let ports = vec!["5173".to_owned(), "8080:80".to_owned()];
        let published = served(&listener(80, false), Runtime::Docker, &ports, None);
        assert_eq!(published.address.as_deref(), Some("localhost:8080"));
        let apple = served(
            &listener(8000, false),
            Runtime::Apple,
            &ports,
            Some("192.168.64.3"),
        );
        assert_eq!(apple.address.as_deref(), Some("192.168.64.3:8000"));
        assert!(matches!(apple.reach, Reach::Reachable));
        let docker = served(
            &listener(8000, false),
            Runtime::Docker,
            &ports,
            Some("172.17.0.2"),
        );
        assert!(matches!(docker.reach, Reach::NotPublished));
        assert_eq!(docker.address, None);
        let inside = served(&listener(5173, true), Runtime::Docker, &ports, None);
        assert!(matches!(inside.reach, Reach::OnlyInside));
    }

    #[test]
    fn the_watcher_runs_as_root_in_the_terminals_container_through_its_runtime() {
        let (program, args) = watching(Runtime::Apple, "mozaic-app-1");
        assert_eq!(program, "container");
        assert_eq!(args[..5], ["exec", "--user", "0", "mozaic-app-1", "sh"]);
        assert_eq!(watching(Runtime::Docker, "x").1[1], "-u");
    }
}
