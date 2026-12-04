use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use mozaic_reply::{Answer, Reply};
use rusqlite::{Connection, MAIN_DB, OpenFlags, OptionalExtension, params};
use sha2::{Digest, Sha256};

const MIGRATIONS: &[&str] = &["CREATE TABLE content (
        hash   TEXT    PRIMARY KEY,
        kind   TEXT    NOT NULL,
        bytes  BLOB    NOT NULL,
        size   INTEGER NOT NULL,
        stored INTEGER NOT NULL,
        read   INTEGER NOT NULL
    );
    CREATE INDEX content_by_kind_and_read ON content (kind, read);"];

const REFRESH_AFTER_MS: u64 = 3_600_000;
const WRITER: &str = "the content store's writer";

pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentRef {
    pub hash: String,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retention {
    pub max_age_ms: u64,
    pub max_size: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub deleted: usize,
    pub freed: u64,
}

enum Command {
    Put(String, Vec<u8>, Answer<ContentRef>),
    Touch(String, Answer<()>),
    Sweep(String, Retention, Answer<Swept>),
}

pub struct ContentStore {
    path: PathBuf,
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl ContentStore {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        Self::open_with_clock(path, Arc::new(now_ms))
    }

    pub fn open_with_clock(path: &Path, clock: Clock) -> anyhow::Result<Self> {
        let mut db =
            Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        db.execute_batch(
            "PRAGMA auto_vacuum = INCREMENTAL;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;
        migrate(&mut db)?;
        let (commands, inbox) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("mozaic-content writer".into())
            .spawn(move || run(&db, &inbox, &clock))?;
        Ok(ContentStore {
            path: path.to_owned(),
            commands: Some(commands),
            thread: Some(thread),
        })
    }

    pub fn put(&self, kind: &str, bytes: Vec<u8>) -> Reply<ContentRef> {
        self.request(|answer| Command::Put(kind.to_owned(), bytes, answer))
    }

    pub fn touch(&self, hash: &str) -> Reply<()> {
        self.request(|answer| Command::Touch(hash.to_owned(), answer))
    }

    pub fn sweep(&self, kind: &str, retention: Retention) -> Reply<Swept> {
        self.request(|answer| Command::Sweep(kind.to_owned(), retention, answer))
    }

    pub fn reader(&self) -> anyhow::Result<Reader> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let db = Connection::open_with_flags(&self.path, flags)
            .with_context(|| format!("opening {} to read", self.path.display()))?;
        Ok(Reader { db })
    }

    fn request<T: Send + 'static>(&self, command: impl FnOnce(Answer<T>) -> Command) -> Reply<T> {
        let (answer, reply) = mozaic_reply::channel(WRITER);
        if let Some(commands) = &self.commands {
            drop(commands.send(command(answer)));
        }
        reply
    }
}

impl Drop for ContentStore {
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
    pub fn read(&self, hash: &str, offset: u64, len: usize) -> anyhow::Result<Option<Vec<u8>>> {
        let row: Option<i64> = self
            .db
            .query_row("SELECT rowid FROM content WHERE hash = ?1", [hash], |row| {
                row.get(0)
            })
            .optional()?;
        let Some(row) = row else {
            return Ok(None);
        };
        let blob = self
            .db
            .blob_open(MAIN_DB, c"content", c"bytes", row, true)?;
        let size = blob.len() as u64;
        let start = offset.min(size);
        let end = start.saturating_add(len as u64).min(size);
        let mut bytes = vec![0; usize::try_from(end - start)?];
        blob.read_at_exact(&mut bytes, usize::try_from(start)?)?;
        Ok(Some(bytes))
    }

    pub fn size(&self, kind: &str) -> anyhow::Result<u64> {
        Ok(self.db.query_row(
            "SELECT COALESCE(SUM(size), 0) FROM content WHERE kind = ?1",
            [kind],
            |row| row.get(0),
        )?)
    }
}

fn migrate(db: &mut Connection) -> anyhow::Result<()> {
    let current: usize = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > MIGRATIONS.len() {
        bail!(
            "this content store is at schema {current}, newer than this build's {}. Open it with a newer Mozaic",
            MIGRATIONS.len()
        );
    }
    let tx = db.transaction()?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index + 1)?;
    }
    tx.commit()?;
    Ok(())
}

fn run(db: &Connection, inbox: &Receiver<Command>, clock: &Clock) {
    while let Ok(command) = inbox.recv() {
        let now = clock();
        match command {
            Command::Put(kind, bytes, answer) => answer.send(put(db, &kind, &bytes, now)),
            Command::Touch(hash, answer) => answer.send(touch(db, &hash, now)),
            Command::Sweep(kind, retention, answer) => {
                answer.send(sweep(db, &kind, retention, now));
            }
        }
    }
}

fn put(db: &Connection, kind: &str, bytes: &[u8], now: u64) -> anyhow::Result<ContentRef> {
    let hash = format!("{:x}", Sha256::digest(bytes));
    db.execute(
        "INSERT INTO content (hash, kind, bytes, size, stored, read)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)
         ON CONFLICT (hash) DO UPDATE SET read = MAX(read, excluded.read)",
        params![hash, kind, bytes, bytes.len() as u64, now],
    )
    .with_context(|| format!("storing {} bytes of `{kind}`", bytes.len()))?;
    Ok(ContentRef {
        hash,
        bytes: bytes.len() as u64,
    })
}

fn touch(db: &Connection, hash: &str, now: u64) -> anyhow::Result<()> {
    db.execute(
        "UPDATE content SET read = ?2 WHERE hash = ?1 AND read <= ?3",
        params![hash, now, now.saturating_sub(REFRESH_AFTER_MS)],
    )?;
    Ok(())
}

fn sweep(db: &Connection, kind: &str, retention: Retention, now: u64) -> anyhow::Result<Swept> {
    let tx = db.unchecked_transaction()?;
    let cutoff = now.saturating_sub(retention.max_age_ms);
    let (mut deleted, mut freed): (usize, u64) = tx.query_row(
        "SELECT COUNT(*), COALESCE(SUM(size), 0) FROM content WHERE kind = ?1 AND read < ?2",
        params![kind, cutoff],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    tx.execute(
        "DELETE FROM content WHERE kind = ?1 AND read < ?2",
        params![kind, cutoff],
    )?;
    let mut total: u64 = tx.query_row(
        "SELECT COALESCE(SUM(size), 0) FROM content WHERE kind = ?1",
        [kind],
        |row| row.get(0),
    )?;
    if total > retention.max_size {
        let oldest: Vec<(String, u64)> = tx
            .prepare("SELECT hash, size FROM content WHERE kind = ?1 ORDER BY read, stored")?
            .query_map([kind], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (hash, size) in oldest {
            if total <= retention.max_size {
                break;
            }
            tx.execute("DELETE FROM content WHERE hash = ?1", [&hash])?;
            total -= size;
            deleted += 1;
            freed += size;
        }
    }
    tx.commit()?;
    db.execute_batch("PRAGMA incremental_vacuum;")?;
    Ok(Swept { deleted, freed })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}
