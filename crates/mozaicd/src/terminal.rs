use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::Context;
use mozaic_holder::{FromHolder, ToHolder};
use mozaic_pty::Launch;
use mozaic_terminal::capture::{Capture, Captured};
use mozaic_vt::{Alacritty, FrameEncoder, Mode, Snapshot, VtEngine};

use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::Message;

const SCROLLBACK: usize = 10_000;
const KEY_CHARS: usize = 32;
const KEY_ENV: &str = "MOZAIC_TERMINAL_KEY";
const CONNECT_FOR: Duration = Duration::from_secs(5);
const CONNECT_EVERY: Duration = Duration::from_millis(10);
const SYNC_TIMEOUT: Duration = Duration::from_millis(150);

pub enum Output {
    Captured(Captured),
    Ended,
}

struct Attached {
    window: u64,
    id: u32,
    outbox: UnboundedSender<Message>,
    encoder: FrameEncoder,
}

pub struct Shell<'a> {
    pub stream: &'a str,
    pub holder: &'a Path,
    pub held: &'a Path,
    pub key_file: &'a Path,
    pub socket: &'a Path,
    pub bin: &'a Path,
    pub launch: Option<&'a Launch>,
    pub integration: &'a Path,
    pub home: &'a Path,
    pub cwd: &'a Path,
    pub columns: u16,
    pub rows: u16,
    pub keep_prompt_eol_mark: bool,
    pub input_prefixes: &'a str,
}

pub struct Terminal {
    vt: Arc<Mutex<Alacritty>>,
    input: std::sync::mpsc::Sender<Vec<u8>>,
    holder: Arc<Mutex<UnixStream>>,
    exit_code: Arc<Mutex<Option<i32>>>,
    process: Option<u32>,
    dirty: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
    attached: Mutex<Vec<Attached>>,
    synchronizing_since: Mutex<Option<Instant>>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Terminal {
    pub fn spawn(
        shell: &Shell<'_>,
        output: tokio::sync::mpsc::UnboundedSender<Output>,
    ) -> anyhow::Result<Arc<Self>> {
        if let Some(dir) = shell.held.parent() {
            std::fs::create_dir_all(dir)?;
        }
        drop(std::fs::remove_file(shell.held));
        let key = new_key().context("making the terminal's key")?;
        save_key(shell.key_file, &key).context("saving the terminal's key")?;
        let mut holder = command(shell, &key)
            .spawn()
            .with_context(|| format!("starting {}", shell.holder.display()))?;
        let started = Instant::now();
        let stream = loop {
            match UnixStream::connect(shell.held) {
                Ok(stream) => break stream,
                Err(_) if holder.try_wait()?.is_none() && started.elapsed() < CONNECT_FOR => {
                    std::thread::sleep(CONNECT_EVERY);
                }
                Err(error) => return Err(error).context("reaching the shell's PTY holder"),
            }
        };
        std::thread::Builder::new()
            .name("mozaicd pty holder".into())
            .spawn(move || drop(holder.wait()))?;
        Ok(Self::over(
            stream,
            shell.columns,
            shell.rows,
            Capture::default(),
            Some(&key),
            output,
        )?)
    }

    pub fn reattach(
        held: &Path,
        columns: u16,
        rows: u16,
        capture: Capture,
        key: Option<&str>,
        output: tokio::sync::mpsc::UnboundedSender<Output>,
    ) -> std::io::Result<Arc<Self>> {
        let terminal = Self::over(
            UnixStream::connect(held)?,
            columns,
            rows,
            capture,
            key,
            output,
        )?;
        terminal.resize(columns, rows.saturating_sub(1).max(1))?;
        terminal.resize(columns, rows)?;
        Ok(terminal)
    }

    fn over(
        stream: UnixStream,
        columns: u16,
        rows: u16,
        mut capture: Capture,
        key: Option<&str>,
        output: tokio::sync::mpsc::UnboundedSender<Output>,
    ) -> std::io::Result<Arc<Self>> {
        let process = peer(&stream);
        let mut reading = stream.try_clone()?;
        let holder = Arc::new(Mutex::new(stream));
        let (input, inputs) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::Builder::new()
            .name("mozaicd terminal input".into())
            .spawn({
                let holder = Arc::clone(&holder);
                move || {
                    for bytes in inputs {
                        if ToHolder::Input(bytes).write(&mut *locked(&holder)).is_err() {
                            break;
                        }
                    }
                }
            })?;
        let vt = Arc::new(Mutex::new(match key {
            Some(key) => Alacritty::signed(columns, rows, SCROLLBACK, key),
            None => Alacritty::new(columns, rows, SCROLLBACK),
        }));
        let dirty = Arc::new(AtomicBool::new(true));
        let ended = Arc::new(AtomicBool::new(false));
        let exit_code = Arc::new(Mutex::new(None));
        std::thread::Builder::new()
            .name("mozaicd terminal reader".into())
            .spawn({
                let (vt, input, dirty, ended, exit_code) = (
                    Arc::clone(&vt),
                    input.clone(),
                    Arc::clone(&dirty),
                    Arc::clone(&ended),
                    Arc::clone(&exit_code),
                );
                move || {
                    loop {
                        match FromHolder::read(&mut reading) {
                            Ok(Some(FromHolder::Shell(_))) => {}
                            Ok(Some(FromHolder::Replay(bytes))) => {
                                drop(locked(&vt).feed(&bytes));
                                dirty.store(true, Ordering::Release);
                            }
                            Ok(Some(FromHolder::Output(bytes))) => {
                                let captured = {
                                    let mut vt = locked(&vt);
                                    let fed = vt.feed(&bytes);
                                    if !fed.replies.is_empty() {
                                        drop(input.send(fed.replies));
                                    }
                                    capture.marks(&fed.marks, &*vt)
                                };
                                dirty.store(true, Ordering::Release);
                                for captured in captured {
                                    drop(output.send(Output::Captured(captured)));
                                }
                            }
                            Ok(Some(FromHolder::Exited(code))) => {
                                *locked(&exit_code) = code;
                                break;
                            }
                            Ok(None) | Err(_) => break,
                        }
                    }
                    ended.store(true, Ordering::Release);
                    drop(output.send(Output::Ended));
                }
            })?;
        Ok(Arc::new(Terminal {
            vt,
            input,
            holder,
            exit_code,
            process,
            dirty,
            ended,
            attached: Mutex::default(),
            synchronizing_since: Mutex::default(),
        }))
    }

    pub fn write(&self, bytes: Vec<u8>) {
        drop(self.input.send(bytes));
    }

    pub fn mode(&self) -> Mode {
        locked(&self.vt).mode()
    }

    pub fn end(&self) {
        drop(ToHolder::End.write(&mut *locked(&self.holder)));
    }

    pub fn size(&self) -> (u16, u16) {
        let screen = locked(&self.vt).screen();
        (screen.columns, screen.rows)
    }

    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    pub fn process(&self) -> Option<u32> {
        self.process
    }

    pub fn exit_code(&self) -> Option<i32> {
        *locked(&self.exit_code)
    }

    pub fn resize(&self, columns: u16, rows: u16) -> std::io::Result<()> {
        ToHolder::Resize { columns, rows }.write(&mut *locked(&self.holder))?;
        locked(&self.vt).resize(columns, rows);
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }

    pub fn attach(&self, window: u64, id: u32, outbox: UnboundedSender<Message>) {
        let mut encoder = FrameEncoder::default();
        let screen = locked(&self.vt).screen();
        send_frame(&outbox, id, &mut encoder, screen);
        locked(&self.attached).push(Attached {
            window,
            id,
            outbox,
            encoder,
        });
    }

    pub fn hand_over(&self, to: &Terminal) {
        for attached in locked(&self.attached).drain(..) {
            to.attach(attached.window, attached.id, attached.outbox);
        }
    }

    pub fn detach(&self, window: u64, id: u32) {
        locked(&self.attached).retain(|attached| (attached.window, attached.id) != (window, id));
    }

    pub fn detach_window(&self, window: u64) {
        locked(&self.attached).retain(|attached| attached.window != window);
    }

    pub fn tick(&self) {
        if !self.dirty.load(Ordering::Acquire) {
            return;
        }
        let snapshot = {
            let mut vt = locked(&self.vt);
            let mut since = locked(&self.synchronizing_since);
            if vt.synchronizing() && since.get_or_insert_with(Instant::now).elapsed() < SYNC_TIMEOUT
            {
                return;
            }
            *since = None;
            self.dirty.store(false, Ordering::Release);
            vt.snapshot()
        };
        for attached in locked(&self.attached).iter_mut() {
            send_frame(
                &attached.outbox,
                attached.id,
                &mut attached.encoder,
                snapshot.clone(),
            );
        }
    }
}

fn send_frame(
    outbox: &UnboundedSender<Message>,
    id: u32,
    encoder: &mut FrameEncoder,
    snapshot: Snapshot,
) {
    let Some(frame) = encoder.encode(snapshot) else {
        return;
    };
    let Ok(encoded) = frame.encode() else {
        return;
    };
    let mut bytes = id.to_le_bytes().to_vec();
    bytes.extend_from_slice(&encoded);
    drop(outbox.send(Message::Binary(bytes.into())));
}

fn peer(stream: &UnixStream) -> Option<u32> {
    let mut pid: libc::pid_t = 0;
    let mut size = libc::socklen_t::try_from(std::mem::size_of::<libc::pid_t>()).ok()?;
    let found = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERPID,
            (&raw mut pid).cast(),
            &raw mut size,
        )
    };
    if found != 0 {
        return None;
    }
    u32::try_from(pid).ok()
}

pub fn saved_key(key_file: &Path) -> Option<String> {
    let key = std::fs::read_to_string(key_file).ok()?;
    let key = key.trim();
    (key.len() == KEY_CHARS && key.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| key.to_owned())
}

fn new_key() -> std::io::Result<String> {
    let mut bytes = [0u8; KEY_CHARS / 2];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn save_key(key_file: &Path, key: &str) -> std::io::Result<()> {
    if let Some(dir) = key_file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    drop(std::fs::remove_file(key_file));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(key_file)?
        .write_all(key.as_bytes())
}

fn command(shell: &Shell<'_>, key: &str) -> Command {
    let mut command = Command::new(shell.holder);
    command
        .arg(shell.held)
        .arg(shell.columns.to_string())
        .arg(shell.rows.to_string());
    match shell.launch {
        Some(launch) => {
            command
                .arg(&launch.program)
                .args(&launch.args)
                .envs(launch.env.iter().map(|(name, value)| (name, value)));
        }
        None => {
            command.args(["/bin/zsh", "-il"]);
        }
    }
    if let Ok(user) = std::env::var("ZDOTDIR") {
        command.env("MOZAIC_USER_ZDOTDIR", user);
    }
    command.env("ZDOTDIR", shell.integration);
    command.env("HOME", shell.home);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Mozaic");
    command.env("MOZAIC_TERMINAL", shell.stream);
    command.env("MOZAIC_SOCKET", shell.socket);
    command.env("MOZAIC_BIN", shell.bin);
    command.env("MOZAIC_INPUT_PREFIXES", shell.input_prefixes);
    command.env(KEY_ENV, key);
    if shell.keep_prompt_eol_mark {
        command.env("MOZAIC_KEEP_PROMPT_EOL_MARK", "1");
    }
    command
        .current_dir(shell.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .process_group(0);
    command
}

pub fn output_channel() -> (
    UnboundedSender<Output>,
    tokio::sync::mpsc::UnboundedReceiver<Output>,
) {
    unbounded_channel()
}
