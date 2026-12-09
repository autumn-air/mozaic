import { execFileSync } from "node:child_process"
import path from "node:path"
import type { Profile } from "./mozaic.ts"

const SCHEMA = [
  `CREATE TABLE events (seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, ts INTEGER NOT NULL, stream TEXT NOT NULL, source TEXT NOT NULL, caused_by TEXT REFERENCES events (id), type TEXT NOT NULL, version TEXT NOT NULL, payload TEXT NOT NULL);`,
  `CREATE INDEX events_by_stream ON events (stream, seq);`,
  `CREATE TABLE snapshots (stream TEXT NOT NULL, fold TEXT NOT NULL, fold_hash TEXT NOT NULL, seq INTEGER NOT NULL, state BLOB NOT NULL, PRIMARY KEY (stream, fold));`,
  `CREATE INDEX events_by_type ON events (type, seq);`,
  `CREATE INDEX events_by_cause ON events (caused_by) WHERE caused_by IS NOT NULL;`,
  `PRAGMA user_version = 4;`,
]

const sql = (value: unknown) => `'${JSON.stringify(value).replaceAll("'", "''")}'`

export const eventRow = (id: string, ts: number, stream: string, type: string, payload: unknown, version = "0.1.0") =>
  `INSERT INTO events (id, ts, stream, source, type, version, payload) VALUES ('${id}', ${ts}, '${stream}', '${stream}', '${stream}/${type}', '${version}', ${sql(payload)});`

export const seedLog = (you: Profile, rows: readonly string[]) =>
  execFileSync("/usr/bin/sqlite3", [path.join(you.env.MOZAIC_DATA_DIR as string, "log.sqlite")], {
    input: [...SCHEMA, ...rows].join("\n"),
  })
