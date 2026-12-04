use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

pub struct EventLog {
    db: Connection,
}

impl EventLog {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS events (seq INTEGER PRIMARY KEY, at_ms INTEGER NOT NULL, kind TEXT NOT NULL, version INTEGER NOT NULL, payload TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS snapshots (seq INTEGER PRIMARY KEY, state TEXT NOT NULL);",
        )?;
        Ok(Self { db })
    }

    pub fn append(&self, kind: &str, payload: &str) -> anyhow::Result<i64> {
        let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as i64;
        self.db.execute("INSERT INTO events (at_ms, kind, version, payload) VALUES (?1, ?2, 1, ?3)", params![at_ms, kind, payload])?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn latest_snapshot(&self) -> anyhow::Result<Option<(i64, String)>> {
        Ok(self.db.query_row("SELECT seq, state FROM snapshots ORDER BY seq DESC LIMIT 1", [], |row| Ok((row.get(0)?, row.get(1)?))).optional()?)
    }

    pub fn events_after(&self, seq: i64) -> anyhow::Result<Vec<(i64, String)>> {
        let mut query = self.db.prepare("SELECT seq, payload FROM events WHERE seq > ?1 ORDER BY seq")?;
        let rows = query.query_map([seq], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn highest(&self, kind_prefix: &str, field: &str) -> anyhow::Result<u32> {
        let query = format!("SELECT COALESCE(MAX(json_extract(payload, '$.{field}')), 0) FROM events WHERE kind LIKE ?1");
        Ok(self.db.query_row(&query, [format!("{kind_prefix}%")], |row| row.get::<_, i64>(0))? as u32)
    }

    pub fn save_snapshot(&self, seq: i64, state: &str) -> anyhow::Result<()> {
        self.db.execute("INSERT OR REPLACE INTO snapshots (seq, state) VALUES (?1, ?2)", params![seq, state])?;
        Ok(())
    }
}
