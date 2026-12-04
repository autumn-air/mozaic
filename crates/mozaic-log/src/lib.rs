use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::Context;
use mozaic_reply::{Answer, Reply};
use rusqlite::types::Type;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use serde_json::Value;
use ulid::Ulid;

mod flush;
mod schema;
mod stamp;
mod writer;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Durability {
    Normal,
    Full,
    FullFsync,
    #[default]
    Batched,
}

impl Durability {
    pub(crate) fn flushes_on_a_timer(self) -> bool {
        self == Durability::Batched
    }
}

pub struct NewEvent<'a> {
    pub stream: &'a str,
    pub source: &'a str,
    pub caused_by: Option<Ulid>,
    pub type_name: &'a str,
    pub version: &'a str,
    pub payload: &'a Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stored {
    pub seq: u64,
    pub id: Ulid,
    pub ts: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRow {
    pub seq: u64,
    pub id: Ulid,
    pub ts: u64,
    pub stream: String,
    pub source: String,
    pub caused_by: Option<Ulid>,
    pub type_name: String,
    pub version: String,
    pub payload: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub stream: String,
    pub fold: String,
    pub fold_hash: String,
    pub seq: u64,
    pub state: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriterState {
    Ok,
    Stuck,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Health {
    pub writer: WriterState,
    pub last_seq: u64,
    pub last_commit_ms: u64,
}

const DEFAULT_BUSY_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Log {
    path: PathBuf,
    commands: Option<Sender<writer::Command>>,
    progress: Arc<writer::Progress>,
    hooks: Arc<Mutex<Vec<writer::Hook>>>,
    thread: Option<JoinHandle<()>>,
}

impl Log {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        Self::open_with(path, Durability::default())
    }

    pub fn open_with(path: &Path, durability: Durability) -> anyhow::Result<Self> {
        Self::open_waiting(path, durability, DEFAULT_BUSY_TIMEOUT)
    }

    pub fn open_waiting(
        path: &Path,
        durability: Durability,
        busy_timeout: Duration,
    ) -> anyhow::Result<Self> {
        let mut db =
            Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        db.busy_timeout(busy_timeout)?;
        schema::configure(&db, durability)?;
        let flusher = durability
            .flushes_on_a_timer()
            .then(|| flush::Flusher::new(wal_path(path)));
        schema::migrate(&mut db)?;
        let (progress, stamper) = writer::recover(&db)?;
        let progress = Arc::new(progress);
        let hooks = Arc::new(Mutex::new(Vec::new()));
        let (commands, inbox) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("mozaic-log writer".into())
            .spawn({
                let progress = Arc::clone(&progress);
                let hooks = Arc::clone(&hooks);
                move || writer::run(db, stamper, inbox, progress, hooks, flusher)
            })?;
        Ok(Log {
            path: path.to_owned(),
            commands: Some(commands),
            progress,
            hooks,
            thread: Some(thread),
        })
    }

    pub fn on_commit(&self, hook: impl FnMut(u64) -> bool + Send + 'static) {
        self.hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Box::new(hook));
    }

    pub fn flushes(&self) -> u64 {
        self.progress.flushes()
    }

    pub fn committed(&self) -> u64 {
        self.progress.seq()
    }

    pub fn append(&self, event: NewEvent<'_>) -> Reply<Stored> {
        let (answer, reply) = mozaic_reply::channel(WRITER);
        let answer = answer
            .adapt(|mut stored: Vec<Stored>| stored.pop().context("the writer stored nothing"));
        self.send_appends([event], answer);
        reply
    }

    pub fn append_all<'a>(
        &self,
        events: impl IntoIterator<Item = NewEvent<'a>>,
    ) -> Reply<Vec<Stored>> {
        let (answer, reply) = mozaic_reply::channel(WRITER);
        self.send_appends(events, answer);
        reply
    }

    pub fn save_snapshot(&self, snapshot: Snapshot) -> Reply<()> {
        self.save_snapshots([snapshot])
    }

    pub fn save_snapshots(&self, snapshots: impl IntoIterator<Item = Snapshot>) -> Reply<()> {
        let snapshots: Vec<Snapshot> = snapshots.into_iter().collect();
        if snapshots.is_empty() {
            return Reply::ready(Ok(()));
        }
        let (answer, reply) = mozaic_reply::channel(WRITER);
        self.dispatch(writer::Command::Snapshot(snapshots, answer));
        reply
    }

    pub fn reader(&self) -> anyhow::Result<Reader> {
        Reader::open(&self.path)
    }

    pub fn ping(&self) -> Reply<()> {
        let (answer, reply) = mozaic_reply::channel(WRITER);
        self.dispatch(writer::Command::Ping(answer));
        reply
    }

    pub fn health(&self, deadline: Duration) -> Health {
        self.health_from(self.ping().wait_timeout(deadline))
    }

    pub fn health_from(&self, pinged: Option<anyhow::Result<()>>) -> Health {
        Health {
            writer: match pinged {
                Some(Ok(())) => WriterState::Ok,
                None => WriterState::Stuck,
                Some(Err(_)) => WriterState::Stopped,
            },
            last_seq: self.progress.seq(),
            last_commit_ms: self.progress.commit_ms(),
        }
    }

    fn send_appends<'a>(
        &self,
        events: impl IntoIterator<Item = NewEvent<'a>>,
        answer: Answer<Vec<Stored>>,
    ) {
        let pending = match events
            .into_iter()
            .map(pending)
            .collect::<anyhow::Result<Vec<_>>>()
        {
            Ok(pending) => pending,
            Err(error) => return answer.send(Err(error)),
        };
        if pending.is_empty() {
            return answer.send(Ok(Vec::new()));
        }
        self.dispatch(writer::Command::Append(pending, answer));
    }

    fn dispatch(&self, command: writer::Command) {
        if let Some(commands) = &self.commands {
            drop(commands.send(command));
        }
    }
}

fn wal_path(path: &Path) -> PathBuf {
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    PathBuf::from(wal)
}

const WRITER: &str = "the log's writer";

fn pending(event: NewEvent<'_>) -> anyhow::Result<writer::Pending> {
    Ok(writer::Pending {
        stream: event.stream.to_owned(),
        source: event.source.to_owned(),
        caused_by: event.caused_by,
        type_name: event.type_name.to_owned(),
        version: event.version.to_owned(),
        payload: serde_json::to_string(event.payload)?,
    })
}

impl Drop for Log {
    fn drop(&mut self) {
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

pub struct Reader {
    db: Connection,
}

impl Reader {
    fn open(path: &Path) -> anyhow::Result<Self> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let db = Connection::open_with_flags(path, flags)
            .with_context(|| format!("opening {} to read", path.display()))?;
        Ok(Reader { db })
    }

    pub fn after(&self, stream: &str, seq: u64, limit: usize) -> anyhow::Result<Vec<StoredRow>> {
        let mut query = self.db.prepare_cached(
            "SELECT seq, id, ts, stream, source, caused_by, type, version, payload
             FROM events
             WHERE stream = ?1 AND seq > ?2
             ORDER BY seq
             LIMIT ?3",
        )?;
        let rows = query.query_map(params![stream, seq, limit], stored_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn after_types(
        &self,
        stream: &str,
        seq: u64,
        types: &[String],
        limit: usize,
    ) -> anyhow::Result<Vec<StoredRow>> {
        self.of_types(Some(stream), seq, types, limit)
    }

    pub fn since(
        &self,
        seq: u64,
        types: &[String],
        limit: usize,
    ) -> anyhow::Result<Vec<StoredRow>> {
        self.of_types(None, seq, types, limit)
    }

    pub fn latest_of_package(&self, package: &str, limit: usize) -> anyhow::Result<Vec<StoredRow>> {
        let mut query = self.db.prepare_cached(
            "SELECT seq, id, ts, stream, source, caused_by, type, version, payload
             FROM events
             WHERE source = ?1 OR substr(type, 1, length(?2)) = ?2
             ORDER BY seq DESC
             LIMIT ?3",
        )?;
        let within = format!("{package}/");
        let limit = i64::try_from(limit)?;
        let rows = query.query_map(rusqlite::params![package, within, limit], stored_row)?;
        let mut rows: Vec<StoredRow> = rows.collect::<Result<_, _>>()?;
        rows.reverse();
        Ok(rows)
    }

    pub fn of_package_since(
        &self,
        package: &str,
        seq: u64,
        limit: usize,
    ) -> anyhow::Result<Vec<StoredRow>> {
        let mut query = self.db.prepare_cached(
            "SELECT seq, id, ts, stream, source, caused_by, type, version, payload
             FROM events
             WHERE seq > ?1 AND (source = ?2 OR substr(type, 1, length(?3)) = ?3)
             ORDER BY seq
             LIMIT ?4",
        )?;
        let within = format!("{package}/");
        let (seq, limit) = (i64::try_from(seq)?, i64::try_from(limit)?);
        let rows = query.query_map(rusqlite::params![seq, package, within, limit], stored_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn of_types(
        &self,
        stream: Option<&str>,
        seq: u64,
        types: &[String],
        limit: usize,
    ) -> anyhow::Result<Vec<StoredRow>> {
        if types.is_empty() {
            return Ok(Vec::new());
        }
        let in_stream = if stream.is_some() {
            "stream = ? AND "
        } else {
            ""
        };
        let placeholders = vec!["?"; types.len()].join(", ");
        let mut query = self.db.prepare_cached(&format!(
            "SELECT seq, id, ts, stream, source, caused_by, type, version, payload
             FROM events
             WHERE {in_stream}seq > ? AND type IN ({placeholders})
             ORDER BY seq
             LIMIT ?"
        ))?;
        let stream = stream.map(|stream| rusqlite::types::Value::Text(stream.to_owned()));
        let seq = rusqlite::types::Value::Integer(i64::try_from(seq)?);
        let limit = rusqlite::types::Value::Integer(i64::try_from(limit)?);
        let values = stream
            .into_iter()
            .chain(std::iter::once(seq))
            .chain(types.iter().cloned().map(rusqlite::types::Value::Text))
            .chain(std::iter::once(limit));
        let rows = query.query_map(rusqlite::params_from_iter(values), stored_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn unanswered(
        &self,
        requests: &[String],
        reply_suffix: &str,
        through: u64,
    ) -> anyhow::Result<Vec<StoredRow>> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; requests.len()].join(", ");
        let mut query = self.db.prepare_cached(&format!(
            "SELECT seq, id, ts, stream, source, caused_by, type, version, payload
             FROM events AS asked
             WHERE seq <= ? AND type IN ({placeholders})
               AND NOT EXISTS (
                 SELECT 1 FROM events AS replied
                 WHERE replied.caused_by = asked.id AND replied.type = asked.type || ?
               )
             ORDER BY seq"
        ))?;
        let through = rusqlite::types::Value::Integer(i64::try_from(through)?);
        let suffix = rusqlite::types::Value::Text(reply_suffix.to_owned());
        let values = std::iter::once(through)
            .chain(requests.iter().cloned().map(rusqlite::types::Value::Text))
            .chain(std::iter::once(suffix));
        let rows = query.query_map(rusqlite::params_from_iter(values), stored_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn snapshot(
        &self,
        stream: &str,
        fold: &str,
        fold_hash: &str,
    ) -> anyhow::Result<Option<Snapshot>> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT seq, state FROM snapshots
                 WHERE stream = ?1 AND fold = ?2 AND fold_hash = ?3",
            )?
            .query_row(params![stream, fold, fold_hash], |row| {
                Ok(Snapshot {
                    stream: stream.to_owned(),
                    fold: fold.to_owned(),
                    fold_hash: fold_hash.to_owned(),
                    seq: row.get(0)?,
                    state: row.get(1)?,
                })
            })
            .optional()?)
    }

    pub fn quick_check(&self) -> anyhow::Result<Vec<String>> {
        let mut query = self.db.prepare("PRAGMA quick_check")?;
        let problems = query.query_map([], |row| row.get(0))?;
        Ok(problems.collect::<Result<_, _>>()?)
    }
}

fn stored_row(row: &Row<'_>) -> rusqlite::Result<StoredRow> {
    Ok(StoredRow {
        seq: row.get(0)?,
        id: ulid_column(row, 1)?,
        ts: row.get(2)?,
        stream: row.get(3)?,
        source: row.get(4)?,
        caused_by: row
            .get::<_, Option<String>>(5)?
            .map(|text| parse_ulid(5, &text))
            .transpose()?,
        type_name: row.get(6)?,
        version: row.get(7)?,
        payload: row.get(8)?,
    })
}

fn ulid_column(row: &Row<'_>, index: usize) -> rusqlite::Result<Ulid> {
    parse_ulid(index, &row.get::<_, String>(index)?)
}

fn parse_ulid(index: usize, text: &str) -> rusqlite::Result<Ulid> {
    Ulid::from_string(text).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}
