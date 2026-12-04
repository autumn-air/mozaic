use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, anyhow};
use mozaic_reply::Answer;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use ulid::Ulid;

use crate::stamp::{Stamper, now_ms};
use crate::{Snapshot, Stored};

pub(crate) enum Command {
    Append(Vec<Pending>, Answer<Vec<Stored>>),
    Snapshot(Vec<Snapshot>, Answer<()>),
    Ping(Answer<()>),
}

pub(crate) type Hook = Box<dyn FnMut(u64) -> bool + Send>;

pub(crate) struct Pending {
    pub stream: String,
    pub source: String,
    pub caused_by: Option<Ulid>,
    pub type_name: String,
    pub version: String,
    pub payload: String,
}

#[derive(Default)]
pub(crate) struct Progress {
    seq: AtomicU64,
    commit_ms: AtomicU64,
}

impl Progress {
    pub fn seq(&self) -> u64 {
        self.seq.load(Ordering::Acquire)
    }

    pub fn commit_ms(&self) -> u64 {
        self.commit_ms.load(Ordering::Acquire)
    }

    fn committed(&self, seq: u64) {
        self.seq.store(seq, Ordering::Release);
        self.commit_ms.store(now_ms(), Ordering::Release);
    }
}

enum Response {
    Append(Answer<Vec<Stored>>, anyhow::Result<Vec<Stored>>),
    Snapshot(Answer<()>, anyhow::Result<()>),
    Ping(Answer<()>),
}

pub(crate) fn recover(db: &Connection) -> anyhow::Result<(Progress, Stamper)> {
    let last: Option<(u64, String, u64)> = db
        .query_row(
            "SELECT seq, id, ts FROM events ORDER BY seq DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let progress = Progress::default();
    let Some((seq, id, ts)) = last else {
        return Ok((progress, Stamper::new(0, None)));
    };
    let id = Ulid::from_string(&id).with_context(|| format!("event {seq} has an invalid id"))?;
    progress.seq.store(seq, Ordering::Release);
    Ok((progress, Stamper::new(ts, Some(id))))
}

pub(crate) fn run(
    mut db: Connection,
    mut stamper: Stamper,
    inbox: Receiver<Command>,
    progress: Arc<Progress>,
    hooks: Arc<Mutex<Vec<Hook>>>,
) {
    while let Ok(first) = inbox.recv() {
        let batch: Vec<Command> = std::iter::once(first).chain(inbox.try_iter()).collect();
        let (replies, committed) = write(&mut db, &mut stamper, batch);
        let replies = match committed {
            Ok(Some(seq)) => {
                progress.committed(seq);
                hooks
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .retain_mut(|hook| hook(seq));
                replies
            }
            Ok(None) => replies,
            Err(error) => replies
                .into_iter()
                .map(|reply| reply.failed(&error))
                .collect(),
        };
        for reply in replies {
            reply.send();
        }
    }
}

fn write(
    db: &mut Connection,
    stamper: &mut Stamper,
    batch: Vec<Command>,
) -> (Vec<Response>, anyhow::Result<Option<u64>>) {
    let mut replies = Vec::with_capacity(batch.len());
    let committed = (|| {
        let mut tx = db.transaction()?;
        let mut last_seq = None;
        for command in batch {
            let reply = apply(&mut tx, stamper, command);
            if let Response::Append(_, Ok(stored)) = &reply {
                last_seq = stored.last().map(|stored| stored.seq).or(last_seq);
            }
            replies.push(reply);
        }
        tx.commit()?;
        Ok(last_seq)
    })();
    (replies, committed)
}

fn apply(tx: &mut Transaction<'_>, stamper: &mut Stamper, command: Command) -> Response {
    match command {
        Command::Append(pending, reply) => Response::Append(
            reply,
            isolated(tx, |db| {
                pending
                    .iter()
                    .map(|event| insert(db, stamper, event))
                    .collect()
            }),
        ),
        Command::Snapshot(snapshots, reply) => Response::Snapshot(
            reply,
            isolated(tx, |db| {
                snapshots.iter().try_for_each(|snapshot| save(db, snapshot))
            }),
        ),
        Command::Ping(reply) => Response::Ping(reply),
    }
}

fn isolated<T>(
    tx: &mut Transaction<'_>,
    write: impl FnOnce(&Connection) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let savepoint = tx.savepoint()?;
    let value = write(&savepoint)?;
    savepoint.commit()?;
    Ok(value)
}

fn insert(db: &Connection, stamper: &mut Stamper, event: &Pending) -> anyhow::Result<Stored> {
    let (ts, id) = stamper.stamp(now_ms());
    db.prepare_cached(
        "INSERT INTO events (id, ts, stream, source, caused_by, type, version, payload)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?
    .execute(params![
        id.to_string(),
        ts,
        event.stream,
        event.source,
        event.caused_by.map(|caused_by| caused_by.to_string()),
        event.type_name,
        event.version,
        event.payload,
    ])
    .with_context(|| format!("appending `{}` to `{}`", event.type_name, event.stream))?;
    let seq = u64::try_from(db.last_insert_rowid())?;
    Ok(Stored { seq, id, ts })
}

fn save(db: &Connection, snapshot: &Snapshot) -> anyhow::Result<()> {
    db.prepare_cached(
        "INSERT INTO snapshots (stream, fold, fold_hash, seq, state)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (stream, fold) DO UPDATE
         SET fold_hash = excluded.fold_hash, seq = excluded.seq, state = excluded.state",
    )?
    .execute(params![
        snapshot.stream,
        snapshot.fold,
        snapshot.fold_hash,
        snapshot.seq,
        snapshot.state,
    ])
    .with_context(|| {
        format!(
            "saving the `{}` snapshot of `{}`",
            snapshot.fold, snapshot.stream
        )
    })?;
    Ok(())
}

impl Response {
    fn failed(self, error: &anyhow::Error) -> Response {
        let failure = || anyhow!("the batch didn't commit: {error:#}");
        match self {
            Response::Append(reply, _) => Response::Append(reply, Err(failure())),
            Response::Snapshot(reply, _) => Response::Snapshot(reply, Err(failure())),
            ping => ping,
        }
    }

    fn send(self) {
        match self {
            Response::Append(answer, result) => answer.send(result),
            Response::Snapshot(answer, result) => answer.send(result),
            Response::Ping(answer) => answer.send(Ok(())),
        }
    }
}
