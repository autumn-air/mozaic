use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::package::{self, ARCHIVE, Asked, DESCRIPTION, Files, GITHUB};

const CURL: &str = "/usr/bin/curl";
const MOST_REDIRECTS: usize = 5;
const SHORTEST: Duration = Duration::from_millis(100);
const ANSWERED: &str = "mozaic-answered ";
const WRITE_OUT: &str = "%{stderr}\nmozaic-answered %{http_code} %{redirect_url}\n";
const HEADERS_ONLY: [&str; 3] = ["--head", "--output", "/dev/null"];
const FOLLOWING: [&str; 3] = ["--location", "--max-redirs", "5"];
const SAFELY: [&str; 9] = [
    "--disable",
    "--fail",
    "--silent",
    "--show-error",
    "--globoff",
    "--proto",
    "=https",
    "--proto-redir",
    "=https",
];
const OK: u16 = 200;
const MISSING: u16 = 404;

#[derive(Clone, Copy)]
pub struct Most {
    pub bytes: usize,
    pub time: Duration,
}

pub struct Fetcher {
    pub curl: PathBuf,
    pub description: Most,
    pub archive: Most,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    NoRelease,
    Failed(String),
}

struct Answer {
    status: u16,
    redirect: String,
    body: Vec<u8>,
}

impl From<String> for Stopped {
    fn from(why: String) -> Self {
        Stopped::Failed(why)
    }
}

impl Default for Fetcher {
    fn default() -> Self {
        Fetcher {
            curl: PathBuf::from(CURL),
            description: Most {
                bytes: package::MOST_DESCRIBED,
                time: Duration::from_secs(20),
            },
            archive: Most {
                bytes: package::MOST_ARCHIVED,
                time: Duration::from_secs(180),
            },
        }
    }
}

impl Fetcher {
    pub fn release(&self, from: &str, rev: Option<&str>) -> Result<(Asked, Files), Stopped> {
        match package::address(from) {
            Some(repo) => self.on_github(repo, rev),
            None => self.in_folder(Path::new(from), rev),
        }
    }

    pub fn in_folder(&self, folder: &Path, rev: Option<&str>) -> Result<(Asked, Files), Stopped> {
        let [description, archive] = [DESCRIPTION, ARCHIVE].map(|name| folder.join(name));
        if !(description.is_file() && archive.is_file()) {
            return Err(Stopped::NoRelease);
        }
        let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
        let folder = folder.canonicalize().map_err(failed)?;
        if rev.is_some() {
            return Err(Stopped::Failed(format!(
                "{} is a folder, so there's no tag to choose there; leave out --rev",
                folder.display()
            )));
        }
        let read = |path: &Path, most: Most| {
            std::fs::File::open(path)
                .and_then(|file| up_to(file, most.bytes))
                .map_err(failed)
        };
        let files = Files {
            description: read(&description, self.description)?,
            archive: read(&archive, self.archive)?,
        };
        Ok((Asked::Folder(folder), files))
    }

    pub fn on_github(&self, repo: String, rev: Option<&str>) -> Result<(Asked, Files), Stopped> {
        let until = Instant::now() + self.description.time;
        let tag = match rev {
            Some(tag) => tag.to_owned(),
            None => self.latest(&repo, until)?,
        };
        let asked = Asked::Release {
            repo: repo.clone(),
            tag: tag.clone(),
        };
        package::tagged(&tag).map_err(|reason| asked.refused(&reason))?;
        let at = |name: &str| {
            format!(
                "{repo}/releases/download/{}/{name}",
                tag.replace('+', "%2B")
            )
        };
        let description = self.file(&at(DESCRIPTION), self.description.bytes, until)?;
        let until = Instant::now() + self.archive.time;
        let archive = self.file(&at(ARCHIVE), self.archive.bytes, until)?;
        Ok((
            asked,
            Files {
                description,
                archive,
            },
        ))
    }

    fn latest(&self, repo: &str, until: Instant) -> Result<String, Stopped> {
        let first = format!("{repo}/releases/latest/download/{DESCRIPTION}");
        let mut at = first.clone();
        for _ in 0..MOST_REDIRECTS {
            let Answer {
                status, redirect, ..
            } = self.ask(&HEADERS_ONLY, &at, 0, until)?;
            if let Some(tag) = tag_in(&redirect) {
                return Ok(tag);
            }
            if !redirect.starts_with(GITHUB) {
                return Err(unexpected(&at, status));
            }
            at = redirect;
        }
        Err(Stopped::Failed(format!(
            "{first} leads to no release after {MOST_REDIRECTS} redirects"
        )))
    }

    fn file(&self, url: &str, bytes: usize, until: Instant) -> Result<Vec<u8>, Stopped> {
        let answer = self.ask(&FOLLOWING, url, bytes, until)?;
        if answer.status == OK {
            Ok(answer.body)
        } else {
            Err(unexpected(url, answer.status))
        }
    }

    fn ask(&self, how: &[&str], url: &str, most: usize, until: Instant) -> Result<Answer, Stopped> {
        let left = until
            .saturating_duration_since(Instant::now())
            .max(SHORTEST);
        let failed = |why: &str| {
            Stopped::Failed(package::printable(&format!("couldn't fetch {url}: {why}")))
        };
        let wrong = |error: std::io::Error| failed(&error.to_string());
        let child = Command::new(&self.curl)
            .args(SAFELY)
            .args(how)
            .args(["--max-time", &format!("{:.1}", left.as_secs_f64())])
            .args(["--write-out", WRITE_OUT, "--url", url])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(wrong)?;
        let mut curl = Running(child);
        let stdout = curl.0.stdout.take();
        let body = stdout
            .map_or_else(|| Ok(Vec::new()), |stdout| up_to(stdout, most))
            .map_err(wrong)?;
        if body.len() > most {
            return Ok(Answer {
                status: OK,
                redirect: String::new(),
                body,
            });
        }
        let mut said = String::new();
        if let Some(mut stderr) = curl.0.stderr.take() {
            stderr.read_to_string(&mut said).map_err(wrong)?;
        }
        let done = curl.0.wait().map_err(wrong)?;
        let (status, redirect) = answered(&said);
        if !done.success() && status < 400 {
            return Err(failed(complaint(&said)));
        }
        Ok(Answer {
            status,
            redirect: redirect.to_owned(),
            body,
        })
    }
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

fn up_to(from: impl Read, most: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    from.take(most as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn unexpected(url: &str, status: u16) -> Stopped {
    if status == MISSING {
        Stopped::NoRelease
    } else {
        Stopped::Failed(package::printable(&format!(
            "couldn't fetch {url}: GitHub answered {status}"
        )))
    }
}

fn answered(said: &str) -> (u16, &str) {
    said.lines()
        .rev()
        .find_map(|line| line.strip_prefix(ANSWERED)?.split_once(' '))
        .map_or((0, ""), |(status, redirect)| {
            (status.parse().unwrap_or_default(), redirect.trim())
        })
}

fn complaint(said: &str) -> &str {
    said.lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty() && !line.starts_with(ANSWERED))
        .unwrap_or("curl didn't say why")
}

fn tag_in(redirect: &str) -> Option<String> {
    let mut parts = redirect.strip_prefix(GITHUB)?.splitn(3, '/');
    let (_, _, path) = (parts.next()?, parts.next()?, parts.next()?);
    path.strip_prefix("releases/download/")?
        .strip_suffix(DESCRIPTION)?
        .strip_suffix('/')
        .map(unescaped)
}

fn unescaped(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        bytes.extend(before.bytes());
        let byte = after
            .get(..2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        let Some(byte) = byte else {
            return text.to_owned();
        };
        bytes.push(byte);
        rest = &after[2..];
    }
    bytes.extend(rest.bytes());
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
