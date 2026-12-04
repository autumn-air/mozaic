use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context;

const EXIT_POLL: Duration = Duration::from_millis(10);

pub struct Launch {
    pub name: String,
    pub program: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub env: Vec<(String, String)>,
    pub stderr: Option<File>,
    pub terminal: Option<String>,
}

pub type Tagged = Arc<Mutex<HashMap<String, BTreeSet<u32>>>>;

pub enum ProcessEvent {
    Output(Vec<u8>),
    Exited(Option<i32>),
}

type Report = Box<dyn Fn(ProcessEvent) -> bool + Send + Sync>;

pub struct ProcessOutput(Report);

impl ProcessOutput {
    pub fn new(report: impl Fn(ProcessEvent) -> bool + Send + Sync + 'static) -> Self {
        ProcessOutput(Box::new(report))
    }

    pub fn output(&self, bytes: Vec<u8>) -> bool {
        (self.0)(ProcessEvent::Output(bytes))
    }

    pub fn exited(&self, code: Option<i32>) {
        (self.0)(ProcessEvent::Exited(code));
    }
}

pub trait RunningProcess: Send {
    fn write(&mut self, bytes: &[u8]);
    fn kill(&mut self);
}

pub trait Processes: Send + Sync {
    fn start(
        &self,
        launch: Launch,
        output: ProcessOutput,
    ) -> anyhow::Result<Box<dyn RunningProcess>>;
}

#[derive(Default)]
pub struct SystemProcesses {
    tagged: Tagged,
}

impl SystemProcesses {
    pub fn tagging(tagged: Tagged) -> Self {
        SystemProcesses { tagged }
    }
}

fn tagged_lock(tagged: &Tagged) -> std::sync::MutexGuard<'_, HashMap<String, BTreeSet<u32>>> {
    tagged.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Leader {
    child: Child,
    reaped: bool,
}

impl Leader {
    fn try_reap(&mut self) -> std::io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait();
        self.reaped |= !matches!(status, Ok(None));
        status
    }
}

struct SystemProcess {
    leader: Arc<Mutex<Leader>>,
    stdin: Option<ChildStdin>,
}

fn locked(leader: &Mutex<Leader>) -> std::sync::MutexGuard<'_, Leader> {
    leader.lock().unwrap_or_else(PoisonError::into_inner)
}

fn kill_group(leader: u32) {
    if let Ok(group) = libc::pid_t::try_from(leader) {
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
}

impl Processes for SystemProcesses {
    fn start(
        &self,
        launch: Launch,
        output: ProcessOutput,
    ) -> anyhow::Result<Box<dyn RunningProcess>> {
        let stderr = launch.stderr.map_or_else(Stdio::null, Stdio::from);
        let mut child = Command::new(&launch.program)
            .args(&launch.args)
            .current_dir(&launch.cwd)
            .env_clear()
            .envs(launch.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .process_group(0)
            .spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("the process has no stdout")?;
        let pid = child.id();
        let terminal = launch.terminal;
        if let Some(terminal) = &terminal {
            tagged_lock(&self.tagged)
                .entry(terminal.clone())
                .or_default()
                .insert(pid);
        }
        let leader = Arc::new(Mutex::new(Leader {
            child,
            reaped: false,
        }));
        let watched = Arc::clone(&leader);
        let tagged = Arc::clone(&self.tagged);
        std::thread::Builder::new()
            .name(launch.name)
            .spawn(move || {
                forward(stdout, &watched, &output);
                if let Some(terminal) = terminal
                    && let Some(pids) = tagged_lock(&tagged).get_mut(&terminal)
                {
                    pids.remove(&pid);
                }
            })?;
        Ok(Box::new(SystemProcess { leader, stdin }))
    }
}

impl RunningProcess for SystemProcess {
    fn write(&mut self, bytes: &[u8]) {
        if let Some(stdin) = &mut self.stdin {
            drop(stdin.write_all(bytes).and_then(|()| stdin.flush()));
        }
    }

    fn kill(&mut self) {
        let mut leader = locked(&self.leader);
        if !leader.reaped {
            kill_group(leader.child.id());
        }
        drop(leader.child.kill());
    }
}

fn forward(mut stdout: impl Read, leader: &Mutex<Leader>, output: &ProcessOutput) {
    let mut buffer = [0_u8; 8192];
    while let Ok(read @ 1..) = stdout.read(&mut buffer) {
        if !output.output(buffer[..read].to_vec()) {
            return;
        }
    }
    let code = loop {
        let status = locked(leader).try_reap();
        match status {
            Ok(Some(status)) => break status.code(),
            Ok(None) => std::thread::sleep(EXIT_POLL),
            Err(_) => break None,
        }
    };
    output.exited(code);
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_process_started_for_a_terminal_is_listed_under_it_until_it_exits() {
        let tagged = Tagged::default();
        let processes = SystemProcesses::tagging(Arc::clone(&tagged));
        let launch = |terminal: Option<&str>| Launch {
            name: "tagged test".to_owned(),
            program: "/bin/sleep".to_owned(),
            args: vec!["0.3".to_owned()],
            cwd: "/".to_owned(),
            env: Vec::new(),
            stderr: None,
            terminal: terminal.map(str::to_owned),
        };
        let _tagged = processes
            .start(launch(Some("terminal:a")), ProcessOutput::new(|_| true))
            .unwrap();
        let _untagged = processes
            .start(launch(None), ProcessOutput::new(|_| true))
            .unwrap();
        assert_eq!(
            tagged_lock(&tagged).get("terminal:a").map(BTreeSet::len),
            Some(1)
        );
        assert_eq!(tagged_lock(&tagged).len(), 1);
        let deadline = Instant::now() + Duration::from_secs(5);
        while tagged_lock(&tagged)
            .get("terminal:a")
            .is_some_and(|pids| !pids.is_empty())
        {
            assert!(
                Instant::now() < deadline,
                "the exited process stayed listed"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn killing_a_process_ends_what_it_started() {
        let (events, received) = std::sync::mpsc::channel();
        let launch = Launch {
            name: "group test".to_owned(),
            program: "/bin/sh".to_owned(),
            args: vec!["-c".to_owned(), "/bin/sleep 60 & echo $!; wait".to_owned()],
            cwd: "/".to_owned(),
            env: Vec::new(),
            stderr: None,
            terminal: None,
        };
        let mut running = SystemProcesses::default()
            .start(
                launch,
                ProcessOutput::new(move |event| events.send(event).is_ok()),
            )
            .unwrap();
        let mut printed = Vec::new();
        while !printed.ends_with(b"\n") {
            match received.recv_timeout(Duration::from_secs(5)).unwrap() {
                ProcessEvent::Output(bytes) => printed.extend(bytes),
                ProcessEvent::Exited(code) => panic!("the shell exited with {code:?} first"),
            }
        }
        let sleeping: libc::pid_t = String::from_utf8(printed).unwrap().trim().parse().unwrap();
        running.kill();
        assert!(
            matches!(
                received.recv_timeout(Duration::from_secs(5)),
                Ok(ProcessEvent::Exited(None))
            ),
            "the killed shell wasn't reported as exited"
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while unsafe { libc::kill(sleeping, 0) } == 0 {
            assert!(
                Instant::now() < deadline,
                "the sleep the shell started outlived it"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
