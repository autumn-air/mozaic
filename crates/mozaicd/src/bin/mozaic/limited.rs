use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub const TOO_LONG: &str = "it took too long";
const MOST_SAID: usize = 1 << 20;
const LOOK_AGAIN: Duration = Duration::from_millis(1);

#[derive(Debug)]
pub enum Ended {
    Done {
        status: ExitStatus,
        out: Vec<u8>,
        said: String,
    },
    TooMuch(Vec<u8>),
    TooLong,
}

struct Group {
    leader: Child,
    ended: bool,
}

impl Drop for Group {
    fn drop(&mut self) {
        if !self.ended {
            unsafe { libc::killpg(self.leader.id().cast_signed(), libc::SIGKILL) };
            drop(self.leader.wait());
        }
    }
}

impl Group {
    fn status(&mut self, until: Instant) -> io::Result<Option<ExitStatus>> {
        loop {
            let status = self.leader.try_wait()?;
            self.ended = status.is_some();
            if self.ended || Instant::now() >= until {
                return Ok(status);
            }
            std::thread::sleep(LOOK_AGAIN);
        }
    }
}

pub fn run(command: &mut Command, most: usize, until: Instant) -> io::Result<Ended> {
    let leader = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let mut group = Group {
        leader,
        ended: false,
    };
    let out = reading(group.leader.stdout.take(), most);
    let said = reading(group.leader.stderr.take(), MOST_SAID);
    let Some(out) = by(until, &out)? else {
        return Ok(Ended::TooLong);
    };
    if out.len() > most {
        return Ok(Ended::TooMuch(out));
    }
    let Some(said) = by(until, &said)? else {
        return Ok(Ended::TooLong);
    };
    Ok(match group.status(until)? {
        Some(status) => Ended::Done {
            status,
            out,
            said: String::from_utf8_lossy(&said).into_owned(),
        },
        None => Ended::TooLong,
    })
}

fn reading(pipe: Option<impl Read + Send + 'static>, most: usize) -> Receiver<io::Result<Vec<u8>>> {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let read = pipe.map_or_else(|| Ok(Vec::new()), |pipe| up_to(pipe, most));
        drop(tell.send(read));
    });
    told
}

fn by(until: Instant, told: &Receiver<io::Result<Vec<u8>>>) -> io::Result<Option<Vec<u8>>> {
    told.recv_timeout(until.saturating_duration_since(Instant::now()))
        .ok()
        .transpose()
}

pub fn up_to(from: impl Read, most: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    from.take(most as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str, most: usize, limit: Duration) -> Ended {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        run(&mut command, most, Instant::now() + limit).unwrap()
    }

    #[test]
    fn what_a_command_prints_and_how_it_ended_come_back() {
        let Ended::Done { status, out, said } = sh(
            "echo out; echo said >&2; exit 3",
            100,
            Duration::from_secs(20),
        ) else {
            panic!("it was stopped");
        };
        assert_eq!(status.code(), Some(3));
        assert_eq!((&*out, &*said), (&b"out\n"[..], "said\n"));
    }

    #[test]
    fn a_command_over_its_limit_is_killed_with_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let pids = dir.path().join("pids");
        let script = format!(
            "sleep 20 & echo $! > '{0}.new'; mv '{0}.new' '{0}'; echo out; wait",
            pids.display()
        );
        for (script, most) in [(&*script, 100), ("exec >&- 2>&-; sleep 20", 100)] {
            let started = Instant::now();
            let ended = sh(script, most, Duration::from_millis(300));
            assert!(matches!(ended, Ended::TooLong), "{ended:?}");
            assert!(started.elapsed() < Duration::from_secs(10));
        }
        let pid: i32 = std::fs::read_to_string(pids)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let gone = || unsafe { libc::kill(pid, 0) } != 0;
        let until = Instant::now() + Duration::from_secs(10);
        while !gone() && Instant::now() < until {
            std::thread::sleep(LOOK_AGAIN);
        }
        assert!(gone());
    }

    #[test]
    fn output_past_the_most_stops_it() {
        let endless = "while :; do echo more; done";
        let ended = sh(endless, 10, Duration::from_secs(20));
        assert!(matches!(ended, Ended::TooMuch(out) if out.len() == 11));
    }
}
