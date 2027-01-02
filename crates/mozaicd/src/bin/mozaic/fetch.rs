use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::limited::{self, Ended, TOO_LONG};
use crate::package::{self, ARCHIVE, Asked, DESCRIPTION, Files, GITHUB};

pub const CURL: &str = "/usr/bin/curl";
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
const NO_ADDRESS: &[i32] = &[5, 6];
const NO_CONNECTION: &[i32] = &[7, 52, 55, 56, 97];
const TIMED_OUT: &[i32] = &[28];
const NO_TLS: &[i32] = &[35, 51, 53, 54, 58, 59, 60, 66, 77, 80, 82, 83, 90, 91];
const UNREACHED: [&[i32]; 4] = [NO_ADDRESS, NO_CONNECTION, TIMED_OUT, NO_TLS];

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
    Unreached(String),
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
            Some(repo) => self.on_github(&repo, rev),
            None => self.in_folder(Path::new(from), rev),
        }
    }

    pub fn in_folder(&self, folder: &Path, rev: Option<&str>) -> Result<(Asked, Files), Stopped> {
        let (asked, description) = self.described_in(folder, rev)?;
        let archive = held(&folder.join(ARCHIVE), self.archive)?;
        Ok((
            asked,
            Files {
                description,
                archive,
            },
        ))
    }

    pub fn described_in(
        &self,
        folder: &Path,
        rev: Option<&str>,
    ) -> Result<(Asked, Vec<u8>), Stopped> {
        let [description, archive] = [DESCRIPTION, ARCHIVE].map(|name| folder.join(name));
        if !(description.is_file() && archive.is_file()) {
            return Err(Stopped::NoRelease);
        }
        let folder = folder
            .canonicalize()
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        if rev.is_some() {
            return Err(Stopped::Failed(format!(
                "{} is a folder, so there's no tag to choose there; leave out --rev",
                folder.display()
            )));
        }
        let description = held(&description, self.description)?;
        Ok((Asked::Folder(folder), description))
    }

    pub fn on_github(&self, repo: &str, rev: Option<&str>) -> Result<(Asked, Files), Stopped> {
        let (tag, description) = self.tag_described(repo, rev)?;
        let until = Instant::now() + self.archive.time;
        let archive = self.file(&file_at(repo, &tag, ARCHIVE), self.archive.bytes, until)?;
        Ok((
            release_of(repo, tag),
            Files {
                description,
                archive,
            },
        ))
    }

    pub fn described_on_github(
        &self,
        repo: &str,
        rev: Option<&str>,
    ) -> Result<(Asked, Vec<u8>), Stopped> {
        let (tag, description) = self.tag_described(repo, rev)?;
        Ok((release_of(repo, tag), description))
    }

    fn tag_described(&self, repo: &str, rev: Option<&str>) -> Result<(String, Vec<u8>), Stopped> {
        let until = Instant::now() + self.description.time;
        let tag = match rev {
            Some(tag) => tag.to_owned(),
            None => self.latest(repo, until)?,
        };
        package::tagged(&tag).map_err(|reason| release_of(repo, tag.clone()).refused(&reason))?;
        let url = file_at(repo, &tag, DESCRIPTION);
        let description = self.file(&url, self.description.bytes, until)?;
        Ok((tag, description))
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
        let why = |why: &str| package::printable(&format!("couldn't fetch {url}: {why}"));
        let mut curl = Command::new(&self.curl);
        curl.args(SAFELY)
            .args(how)
            .args(["--max-time", &format!("{:.1}", left.as_secs_f64())])
            .args(["--write-out", WRITE_OUT, "--url", url]);
        let ended = limited::run(&mut curl, most, until)
            .map_err(|error| Stopped::Unreached(why(&error.to_string())))?;
        let (curls, body, said) = match ended {
            Ended::Done { status, out, said } => (status, out, said),
            Ended::TooLong => return Err(Stopped::Unreached(why(TOO_LONG))),
            Ended::TooMuch(body) => {
                return Ok(Answer {
                    status: OK,
                    redirect: String::new(),
                    body,
                });
            }
        };
        let (status, redirect) = answered(&said);
        if !curls.success() && status < 400 {
            let why = why(complaint(&said));
            let unreached = curls
                .code()
                .is_some_and(|code| UNREACHED.iter().any(|codes| codes.contains(&code)));
            return Err(if unreached {
                Stopped::Unreached(why)
            } else {
                Stopped::Failed(why)
            });
        }
        Ok(Answer {
            status,
            redirect: redirect.to_owned(),
            body,
        })
    }
}

fn held(path: &Path, most: Most) -> Result<Vec<u8>, String> {
    std::fs::File::open(path)
        .and_then(|file| limited::up_to(file, most.bytes))
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn release_of(repo: &str, tag: String) -> Asked {
    Asked::Release {
        repo: repo.to_owned(),
        tag,
    }
}

fn file_at(repo: &str, tag: &str, name: &str) -> String {
    format!(
        "{repo}/releases/download/{}/{name}",
        tag.replace('+', "%2B")
    )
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
