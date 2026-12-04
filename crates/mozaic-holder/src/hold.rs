use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use crate::{FromHolder, ToHolder};

const KEPT: usize = 1024 * 1024;
const SEEN: usize = 64 * 1024;
const READ_CHUNK: usize = 16 * 1024;
const UNCLAIMED: Duration = Duration::from_secs(60 * 60);
const POLL: Duration = Duration::from_millis(50);

pub struct Shell {
    pub socket: PathBuf,
    pub columns: u16,
    pub rows: u16,
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Default)]
struct Held {
    client: Option<UnixStream>,
    claims: u64,
    kept: VecDeque<u8>,
    seen: VecDeque<u8>,
    exited: Option<(Option<i32>, Instant)>,
    delivered: bool,
    ending: bool,
}

impl Held {
    fn pass(&mut self, bytes: &[u8]) {
        if let Some(client) = self.client.as_mut() {
            if FromHolder::Output(bytes.to_vec()).write(client).is_ok() {
                last(&mut self.seen, bytes, SEEN);
                return;
            }
            self.client = None;
        }
        last(&mut self.kept, bytes, KEPT);
    }

    fn claimed(&mut self, mut stream: UnixStream) -> u64 {
        self.claims += 1;
        let seen: Vec<u8> = self.seen.iter().copied().collect();
        let replay = from_a_line(&seen);
        let replayed = replay.is_empty()
            || FromHolder::Replay(replay.to_vec())
                .write(&mut stream)
                .is_ok();
        self.client = replayed.then_some(stream);
        let kept: Vec<u8> = self.kept.drain(..).collect();
        if !kept.is_empty() {
            self.pass(&kept);
        }
        self.deliver_exit();
        self.claims
    }

    fn deliver_exit(&mut self) {
        let (Some(client), Some((code, _))) = (self.client.as_mut(), self.exited) else {
            return;
        };
        self.delivered = FromHolder::Exited(code).write(client).is_ok();
    }
}

type Shared<T> = Arc<Mutex<T>>;

fn from_a_line(seen: &[u8]) -> &[u8] {
    if seen.len() < SEEN {
        return seen;
    }
    let start = seen
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(0, |at| at + 1);
    &seen[start..]
}

fn last(buffer: &mut VecDeque<u8>, bytes: &[u8], limit: usize) {
    buffer.extend(bytes);
    let over = buffer.len().saturating_sub(limit);
    buffer.drain(..over);
}

fn locked<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Option<Shell> {
    let socket = PathBuf::from(args.next()?);
    let columns = args.next()?.parse().ok()?;
    let rows = args.next()?.parse().ok()?;
    let program = args.next()?;
    Some(Shell {
        socket,
        columns,
        rows,
        program,
        args: args.collect(),
    })
}

pub fn main() -> ExitCode {
    let Some(shell) = parse(std::env::args().skip(1)) else {
        eprintln!("usage: mozaic-pty <socket> <columns> <rows> <program> [args…]");
        return ExitCode::from(2);
    };
    match hold(&shell) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mozaic-pty: {error:#}");
            ExitCode::FAILURE
        }
    }
}

pub fn hold(shell: &Shell) -> anyhow::Result<()> {
    let pair = native_pty_system().openpty(PtySize {
        rows: shell.rows,
        cols: shell.columns,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    let mut command = CommandBuilder::new(&shell.program);
    command.args(&shell.args);
    command.cwd(std::env::current_dir()?);
    let child: Shared<Box<dyn Child + Send + Sync>> =
        Arc::new(Mutex::new(pair.slave.spawn_command(command)?));
    drop(pair.slave);
    let reader = pair.master.try_clone_reader()?;
    let writer: Shared<Box<dyn Write + Send>> = Arc::new(Mutex::new(pair.master.take_writer()?));
    let master: Shared<Box<dyn MasterPty + Send>> = Arc::new(Mutex::new(pair.master));
    drop(std::fs::remove_file(&shell.socket));
    let listener = UnixListener::bind(&shell.socket)?;
    listener.set_nonblocking(true)?;
    let held: Shared<Held> = Arc::default();
    std::thread::Builder::new()
        .name("mozaic-pty output".into())
        .spawn({
            let (held, child) = (Arc::clone(&held), Arc::clone(&child));
            move || watch(reader, &held, &child)
        })?;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Err(error) = claim(stream, &held, &writer, &master, &child) {
                    eprintln!("mozaic-pty: {error:#}");
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(error) => return Err(error.into()),
        }
        if !shell.socket.exists() && !locked(&held).ending {
            end(&held, &child);
        }
        let state = locked(&held);
        let done = match state.exited {
            Some((_, at)) => state.delivered || state.ending || at.elapsed() > UNCLAIMED,
            None => false,
        };
        if done {
            break;
        }
        drop(state);
        std::thread::sleep(POLL);
    }
    drop(std::fs::remove_file(&shell.socket));
    Ok(())
}

fn end(held: &Mutex<Held>, child: &Mutex<Box<dyn Child + Send + Sync>>) {
    locked(held).ending = true;
    drop(locked(child).kill());
}

fn watch(
    mut reader: Box<dyn Read + Send>,
    held: &Mutex<Held>,
    child: &Mutex<Box<dyn Child + Send + Sync>>,
) {
    let mut buffer = vec![0; READ_CHUNK];
    while let Ok(read) = reader.read(&mut buffer) {
        if read == 0 {
            break;
        }
        locked(held).pass(&buffer[..read]);
    }
    let code = locked(child)
        .wait()
        .ok()
        .and_then(|status| i32::try_from(status.exit_code()).ok());
    let mut state = locked(held);
    state.exited = Some((code, Instant::now()));
    state.deliver_exit();
}

fn claim(
    stream: UnixStream,
    held: &Shared<Held>,
    writer: &Shared<Box<dyn Write + Send>>,
    master: &Shared<Box<dyn MasterPty + Send>>,
    child: &Shared<Box<dyn Child + Send + Sync>>,
) -> anyhow::Result<()> {
    stream.set_nonblocking(false)?;
    let mut incoming = stream.try_clone()?;
    let claimed = locked(held).claimed(stream);
    let (held, writer, master, child) = (
        Arc::clone(held),
        Arc::clone(writer),
        Arc::clone(master),
        Arc::clone(child),
    );
    std::thread::Builder::new()
        .name("mozaic-pty input".into())
        .spawn(move || {
            while let Ok(Some(frame)) = ToHolder::read(&mut incoming) {
                match frame {
                    ToHolder::Input(bytes) => {
                        let mut writer = locked(&writer);
                        drop(writer.write_all(&bytes).and_then(|()| writer.flush()));
                    }
                    ToHolder::Resize { columns, rows } => drop(locked(&master).resize(PtySize {
                        rows,
                        cols: columns,
                        pixel_width: 0,
                        pixel_height: 0,
                    })),
                    ToHolder::End => end(&held, &child),
                }
            }
            let mut state = locked(&held);
            if state.claims == claimed {
                state.client = None;
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_holder_reads_its_socket_size_and_command() {
        let args = ["/tmp/a.sock", "80", "24", "/bin/zsh", "-il"].map(String::from);
        let shell = parse(args.into_iter()).unwrap();
        assert_eq!(shell.socket, PathBuf::from("/tmp/a.sock"));
        assert_eq!((shell.columns, shell.rows), (80, 24));
        assert_eq!(
            (shell.program.as_str(), shell.args.as_slice()),
            ("/bin/zsh", &["-il".to_owned()][..])
        );
        assert!(parse(["/tmp/a.sock", "wide"].map(String::from).into_iter()).is_none());
    }

    #[test]
    fn a_client_that_ends_the_shell_and_hangs_up_at_once_still_ends_it() {
        let dir = std::env::temp_dir().join(format!("mozaic-pty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let shell = Shell {
            socket: dir.join("end.sock"),
            columns: 80,
            rows: 24,
            program: "/bin/sleep".into(),
            args: vec!["30".into()],
        };
        let socket = shell.socket.clone();
        let holding = std::thread::spawn(move || hold(&shell));
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut client = loop {
            if let Ok(client) = UnixStream::connect(&socket) {
                break client;
            }
            assert!(Instant::now() < deadline, "the holder never listened");
            std::thread::sleep(POLL);
        };
        ToHolder::End.write(&mut client).unwrap();
        drop(client);
        while !holding.is_finished() {
            assert!(Instant::now() < deadline, "the holder kept the shell");
            std::thread::sleep(POLL);
        }
        holding.join().unwrap().unwrap();
        assert!(!socket.exists());
        drop(std::fs::remove_dir(&dir));
    }

    #[test]
    fn a_new_client_hears_what_the_last_one_saw_as_a_replay_then_what_it_missed() {
        let mut held = Held::default();
        let (first, _gone) = UnixStream::pair().unwrap();
        held.claimed(first);
        held.pass(b"$ python3 -m http.server\r\nServing HTTP\r\n");
        held.client = None;
        held.pass(b"GET /\r\n");
        let (second, mut heard) = UnixStream::pair().unwrap();
        held.claimed(second);
        assert_eq!(
            FromHolder::read(&mut heard).unwrap(),
            Some(FromHolder::Replay(
                b"$ python3 -m http.server\r\nServing HTTP\r\n".to_vec()
            ))
        );
        assert_eq!(
            FromHolder::read(&mut heard).unwrap(),
            Some(FromHolder::Output(b"GET /\r\n".to_vec()))
        );
    }

    #[test]
    fn a_full_replay_starts_at_a_line() {
        let mut seen = vec![b'a'; SEEN - 7];
        seen.extend_from_slice(b"\nbcdefg");
        assert_eq!(from_a_line(&seen), b"bcdefg");
        assert_eq!(from_a_line(b"a\nb"), b"a\nb");
    }

    #[test]
    fn output_is_kept_while_no_one_is_connected_up_to_a_limit() {
        let mut held = Held::default();
        held.pass(&vec![b'a'; KEPT]);
        held.pass(b"bc");
        assert_eq!(held.kept.len(), KEPT);
        assert_eq!(
            held.kept.iter().rev().take(2).collect::<Vec<_>>(),
            [&b'c', &b'b']
        );
    }
}
