use anyhow::bail;
use rusqlite::Connection;

use crate::Durability;

const MIGRATIONS: &[&str] = &[
    "CREATE TABLE events (
        seq        INTEGER PRIMARY KEY,
        id         TEXT    NOT NULL UNIQUE,
        ts         INTEGER NOT NULL,
        stream     TEXT    NOT NULL,
        source     TEXT    NOT NULL,
        caused_by  TEXT    REFERENCES events (id),
        type       TEXT    NOT NULL,
        version    TEXT    NOT NULL,
        payload    TEXT    NOT NULL
    );
    CREATE INDEX events_by_stream ON events (stream, seq);",
    "CREATE TABLE snapshots (
        stream     TEXT    NOT NULL,
        fold       TEXT    NOT NULL,
        fold_hash  TEXT    NOT NULL,
        seq        INTEGER NOT NULL,
        state      BLOB    NOT NULL,
        PRIMARY KEY (stream, fold)
    );",
    "CREATE INDEX events_by_type ON events (type, seq);
    CREATE INDEX events_by_cause ON events (caused_by) WHERE caused_by IS NOT NULL;",
    "UPDATE events SET stream = 'mozaic:workspace' WHERE stream = 'mozaic:workspaces';
    DELETE FROM snapshots WHERE stream IN ('mozaic:workspaces', 'mozaic:workspace');",
];

pub(crate) fn configure(db: &Connection, durability: Durability) -> anyhow::Result<()> {
    let (synchronous, fullfsync, checkpoint_fullfsync) = match durability {
        Durability::Normal => ("NORMAL", false, false),
        Durability::Full => ("FULL", false, false),
        Durability::FullFsync => ("FULL", true, true),
        Durability::Batched => ("FULL", false, true),
    };
    db.execute_batch(&format!(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = {synchronous};
         PRAGMA fullfsync = {fullfsync};
         PRAGMA checkpoint_fullfsync = {checkpoint_fullfsync};
         PRAGMA foreign_keys = ON;"
    ))?;
    Ok(())
}

pub(crate) fn migrate(db: &mut Connection) -> anyhow::Result<()> {
    let current: usize = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > MIGRATIONS.len() {
        bail!(
            "this log is at schema {current}, newer than this build's {}. Open it with a newer Mozaic",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_workspaces_stream_takes_its_packages_name_and_folds_it_again() {
        let mut db = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..3] {
            db.execute_batch(sql).unwrap();
        }
        db.pragma_update(None, "user_version", 3).unwrap();
        db.execute_batch(
            "INSERT INTO events (id, ts, stream, source, type, version, payload)
             VALUES ('a', 1, 'mozaic:workspaces', 'mozaic:workspace', 'mozaic:workspace/workspace-created', '0.7.0', '{}'),
                    ('b', 2, 'terminal:1', 'mozaic:terminal', 'mozaic:terminal/block-started', '0.5.0', '{}');
             INSERT INTO snapshots (stream, fold, fold_hash, seq, state)
             VALUES ('mozaic:workspaces', 'mozaic:workspace', 'h', 1, x'00'),
                    ('terminal:1', 'mozaic:terminal', 'h', 2, x'00');",
        )
        .unwrap();
        migrate(&mut db).unwrap();
        let streams: Vec<String> = db
            .prepare("SELECT stream FROM events ORDER BY seq")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(streams, ["mozaic:workspace", "terminal:1"]);
        let kept: Vec<String> = db
            .prepare("SELECT stream FROM snapshots")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(kept, ["terminal:1"]);
    }

    #[test]
    fn the_default_durability_syncs_each_commit_and_fully_flushes_checkpoints() {
        let db = Connection::open_in_memory().unwrap();
        configure(&db, Durability::default()).unwrap();
        let synchronous: u32 = db
            .pragma_query_value(None, "synchronous", |row| row.get(0))
            .unwrap();
        let fullfsync: bool = db
            .pragma_query_value(None, "fullfsync", |row| row.get(0))
            .unwrap();
        let checkpoint_fullfsync: bool = db
            .pragma_query_value(None, "checkpoint_fullfsync", |row| row.get(0))
            .unwrap();
        assert_eq!(
            (synchronous, fullfsync, checkpoint_fullfsync),
            (2, false, true)
        );
    }
}
