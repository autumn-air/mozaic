mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mozaic_host::{
    Budgets, Cache, Clock, FoldFailed, FoldWarning, Host, Installed, Notice, Origin, Origins,
    Settings, Spec, Unanswered, engine,
};
use mozaic_log::{Durability, Log, NewEvent, StoredRow};
use serde_json::{Value, json};
use tempfile::TempDir;

const BLOCKS: &str = "mozaic:blocks";

struct Fake(Rc<Cell<Duration>>);

impl Clock for Fake {
    fn now(&self) -> Duration {
        self.0.get()
    }
}

struct Rig {
    host: Host<Fake>,
    log: Arc<Log>,
    time: Rc<Cell<Duration>>,
    installed: Installed,
    settings: Settings,
    dir: TempDir,
}

impl Rig {
    fn new(settings: Settings) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let log =
            Arc::new(Log::open_with(&dir.path().join("log.sqlite"), Durability::Normal).unwrap());
        Self::open(dir, log, settings)
    }

    fn open(dir: TempDir, log: Arc<Log>, settings: Settings) -> Self {
        let engine = engine().unwrap();
        let cache = Cache::new(dir.path().join("folds"), engine.clone());
        let installed = cache.install(&common::built("folds/blocks.wasm")).unwrap();
        let time = Rc::new(Cell::new(Duration::ZERO));
        let mut host = Host::new(
            engine,
            cache,
            Arc::clone(&log),
            Fake(Rc::clone(&time)),
            settings,
        )
        .unwrap();
        host.install(spec(BLOCKS, &installed));
        Rig {
            host,
            log,
            time,
            installed,
            settings,
            dir,
        }
    }

    fn restart(self) -> Self {
        let Rig {
            dir, log, settings, ..
        } = self;
        Self::open(dir, log, settings)
    }

    fn append(&self, stream: &str, name: &str, version: &str, payload: Value) -> StoredRow {
        let type_name = format!("{BLOCKS}/{name}");
        let stored = self
            .log
            .append(NewEvent {
                stream,
                source: BLOCKS,
                caused_by: None,
                type_name: &type_name,
                version,
                payload: &payload,
            })
            .wait()
            .unwrap();
        StoredRow {
            seq: stored.seq,
            id: stored.id,
            ts: stored.ts,
            stream: stream.into(),
            source: BLOCKS.into(),
            caused_by: None,
            type_name,
            version: version.into(),
            payload: payload.to_string(),
        }
    }

    fn pull(&mut self) -> Vec<FoldFailed> {
        self.host.pull().unwrap();
        self.failures()
    }

    fn failures(&mut self) -> Vec<FoldFailed> {
        self.host
            .take_notices()
            .into_iter()
            .filter_map(|notice| match notice {
                Notice::Failed(failed) => Some(failed),
                Notice::Warning(_) => None,
            })
            .collect()
    }

    fn warnings(&mut self) -> Vec<FoldWarning> {
        self.host
            .take_notices()
            .into_iter()
            .filter_map(|notice| match notice {
                Notice::Warning(warning) => Some(warning),
                Notice::Failed(_) => None,
            })
            .collect()
    }

    fn cap_memory(&mut self, memory: usize) {
        self.host.install(Spec {
            budgets: Budgets {
                memory,
                ..Budgets::default()
            },
            ..spec(BLOCKS, &self.installed)
        });
    }

    fn hold(&mut self, stream: &str, bytes: usize) {
        self.started_with(stream, "held", &format!("hold {bytes}"));
    }

    fn started(&mut self, stream: &str, block: &str) -> Vec<FoldFailed> {
        self.started_with(stream, block, "cargo test")
    }

    fn started_with(&mut self, stream: &str, block: &str, command: &str) -> Vec<FoldFailed> {
        self.append(
            stream,
            "block-started",
            "0.2.0",
            json!({"block": block, "command": command}),
        );
        self.pull()
    }

    fn exited(&mut self, stream: &str, block: &str) -> Vec<FoldFailed> {
        self.append(
            stream,
            "block-exited",
            "0.2.0",
            json!({"block": block, "exitCode": 0, "durationMs": "812"}),
        );
        self.pull()
    }

    fn ask_fold(
        &mut self,
        package: &str,
        stream: &str,
        name: &str,
        args: Value,
    ) -> Result<Value, Unanswered> {
        self.host
            .query(
                package,
                stream,
                &format!("{BLOCKS}/{name}"),
                &args.to_string(),
            )
            .unwrap()
            .map(|answer| serde_json::from_str(&answer).unwrap())
    }

    fn ask(&mut self, stream: &str, name: &str, args: Value) -> Result<Value, Unanswered> {
        self.ask_fold(BLOCKS, stream, name, args)
    }

    fn busy(&mut self, stream: &str) -> bool {
        self.ask(stream, "session-busy", json!({})).unwrap() == json!(true)
    }

    fn blocks(&mut self, stream: &str) -> Vec<String> {
        let answer = self
            .ask(stream, "last-blocks", json!({"count": 100}))
            .unwrap();
        answer
            .as_array()
            .unwrap()
            .iter()
            .map(|block| block["block"].as_str().unwrap().to_owned())
            .collect()
    }

    fn advance(&self, by: Duration) {
        self.time.set(self.time.get() + by);
    }

    fn snapshot_seq(&self, fold: &str, stream: &str) -> Option<u64> {
        self.log
            .reader()
            .unwrap()
            .snapshot(stream, fold, &self.installed.hash)
            .unwrap()
            .map(|snapshot| snapshot.seq)
    }
}

fn spec(package: &str, installed: &Installed) -> Spec {
    Spec {
        package: package.into(),
        version: "0.2.0".into(),
        folds: vec![
            format!("{BLOCKS}/block-started"),
            format!("{BLOCKS}/block-exited"),
        ],
        installed: installed.clone(),
        budgets: Budgets::default(),
    }
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_query_loads_the_stream_and_catches_up_from_the_log() {
    let mut rig = Rig::new(Settings::default());
    for block in ["b-1", "b-2", "b-3"] {
        rig.started("session:1", block);
    }
    assert!(rig.host.loaded(BLOCKS).is_empty());
    assert_eq!(rig.blocks("session:1"), ["b-1", "b-2", "b-3"]);
    assert!(rig.busy("session:1"));
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn live_events_reach_only_loaded_streams() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    assert!(rig.busy("session:1"));
    rig.exited("session:1", "b-1");
    rig.started("session:2", "b-2");
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
    assert!(!rig.busy("session:1"));
    assert!(rig.busy("session:2"));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn an_event_already_caught_up_is_not_applied_twice() {
    let mut rig = Rig::new(Settings::default());
    rig.append(
        "session:1",
        "block-started",
        "0.2.0",
        json!({"block": "b-1", "command": "ls"}),
    );
    assert_eq!(rig.blocks("session:1"), ["b-1"]);
    rig.pull();
    assert_eq!(rig.blocks("session:1"), ["b-1"]);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_live_event_that_fails_to_upcast_stops_its_stream_as_replay_does() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    rig.busy("session:1");
    let row = rig.append(
        "session:1",
        "block-exited",
        "9.9.9",
        json!({"block": "b-1", "exitCode": 0, "durationMs": "1"}),
    );
    rig.started("session:1", "b-3");
    let stopped_at = |rig: &mut Rig| match rig.ask("session:1", "session-busy", json!({})) {
        Err(Unanswered::Stopped(failed)) => failed.seq,
        other => panic!("expected the stream to stop, got {other:?}"),
    };
    assert_eq!(stopped_at(&mut rig), row.seq);
    rig.host.shutdown().unwrap();
    let mut rig = rig.restart();
    assert_eq!(stopped_at(&mut rig), row.seq);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_failure_found_while_answering_a_query_is_reported() {
    let mut rig = Rig::new(Settings::default());
    let row = rig.append(
        "session:1",
        "block-started",
        "0.2.0",
        json!({"block": "b-1", "command": "refuse"}),
    );
    assert!(matches!(
        rig.ask("session:1", "session-busy", json!({})),
        Err(Unanswered::Stopped(_))
    ));
    let failures = rig.failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].seq, row.seq);
    assert!(rig.failures().is_empty());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_pull_reports_a_live_failure_once() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    rig.busy("session:1");
    let failures = rig.started_with("session:1", "b-2", "refuse");
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].stream, "session:1");
    assert!(rig.pull().is_empty());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_stream_is_snapshotted_every_n_events_and_a_restart_restores_it() {
    let settings = Settings {
        snapshot_every: 3,
        ..Settings::default()
    };
    let mut rig = Rig::new(settings);
    rig.started("session:1", "b-1");
    rig.blocks("session:1");
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), None);
    rig.started("session:1", "b-2");
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), None);
    rig.started("session:1", "b-3");
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), Some(3));
    rig.started("session:1", "b-4");
    rig.started("session:1", "b-5");
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), Some(3));
    let mut rig = rig.restart();
    assert_eq!(rig.blocks("session:1"), ["b-1", "b-2", "b-3", "b-4", "b-5"]);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn an_idle_stream_is_snapshotted_and_unloaded() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    rig.blocks("session:1");
    rig.advance(Duration::from_secs(4 * 60));
    rig.host.tick().unwrap();
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
    rig.advance(Duration::from_secs(60));
    rig.host.tick().unwrap();
    assert!(rig.host.loaded(BLOCKS).is_empty());
    assert_eq!(rig.host.memory(), 0);
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), Some(1));
    rig.started("session:1", "b-2");
    assert_eq!(rig.blocks("session:1"), ["b-1", "b-2"]);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn over_the_global_cap_the_least_recently_read_fold_unloads_first() {
    let load_both = |rig: &mut Rig| {
        rig.host.install(spec("t:copy", &rig.installed));
        rig.started("session:1", "b-1");
        rig.ask_fold("t:copy", "session:1", "session-busy", json!({}))
            .unwrap();
        rig.advance(Duration::from_secs(60));
        rig.busy("session:1");
    };
    let mut measured = Rig::new(Settings::default());
    load_both(&mut measured);
    let both = measured.host.memory();
    let mut rig = Rig::new(Settings {
        global_memory: both - 1,
        ..Settings::default()
    });
    load_both(&mut rig);
    rig.advance(Duration::from_secs(61));
    rig.host.tick().unwrap();
    assert!(rig.host.loaded("t:copy").is_empty());
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_fold_read_in_the_last_minute_stays_loaded_over_the_global_cap() {
    let settings = Settings {
        global_memory: 0,
        ..Settings::default()
    };
    let mut rig = Rig::new(settings);
    rig.started("session:1", "b-1");
    rig.busy("session:1");
    rig.advance(Duration::from_secs(30));
    rig.host.tick().unwrap();
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
    rig.advance(Duration::from_secs(31));
    rig.host.tick().unwrap();
    assert!(rig.host.loaded(BLOCKS).is_empty());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_failed_event_stops_only_its_stream() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    let row = rig.append(
        "session:2",
        "block-started",
        "0.2.0",
        json!({"block": "b-9", "command": "refuse"}),
    );
    let stopped = Unanswered::Stopped(FoldFailed {
        fold: BLOCKS.into(),
        stream: "session:2".into(),
        seq: row.seq,
        reason: "the host test asked this fold to refuse".into(),
    });
    assert_eq!(
        rig.ask("session:2", "session-busy", json!({})),
        Err(stopped.clone())
    );
    rig.started("session:2", "b-2");
    assert_eq!(
        rig.ask("session:2", "session-busy", json!({})),
        Err(stopped)
    );
    assert!(rig.busy("session:1"));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_live_failure_is_reported_and_the_other_streams_rebuild_after_a_trap() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    rig.started("session:2", "b-2");
    assert!(rig.busy("session:1"));
    assert!(rig.busy("session:2"));
    let failures = rig.started_with("session:2", "b-3", "trap");
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].stream, "session:2");
    assert!(
        failures[0].reason.contains("unreachable"),
        "{}",
        failures[0].reason
    );
    assert!(rig.host.loaded(BLOCKS).is_empty());
    rig.exited("session:1", "b-1");
    assert!(!rig.busy("session:1"));
    assert_eq!(rig.blocks("session:1"), ["b-1"]);
    assert!(matches!(
        rig.ask("session:2", "session-busy", json!({})),
        Err(Unanswered::Stopped(_))
    ));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn reinstalling_with_new_budgets_retries_a_stopped_stream() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    let tight = Spec {
        budgets: Budgets {
            call_fuel: 1_000,
            origins: Origins {
                call_fuel: Origin::Setting,
                ..Origins::default()
            },
            ..Budgets::default()
        },
        ..spec(BLOCKS, &rig.installed)
    };
    rig.host.install(tight);
    let Err(Unanswered::Stopped(failed)) = rig.ask("session:1", "session-busy", json!({})) else {
        panic!("a 1,000-fuel budget should stop the stream");
    };
    assert_eq!(
        failed.reason,
        "ran out of fuel: its budget of 1000 comes from your settings"
    );
    rig.host.install(spec(BLOCKS, &rig.installed));
    assert!(rig.busy("session:1"));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn an_old_event_is_upcast_while_catching_up() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    rig.append(
        "session:1",
        "block-exited",
        "0.1.0",
        json!({"block": "b-1", "exitCode": 3}),
    );
    assert_eq!(
        rig.ask("session:1", "last-blocks", json!({"count": 1}))
            .unwrap(),
        json!([{"block": "b-1", "command": "cargo test", "exitCode": 3}])
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn read_current_upcasts_an_old_row_and_writes_the_envelope() {
    let mut rig = Rig::new(Settings::default());
    let row = rig.append(
        "session:1",
        "block-exited",
        "0.1.0",
        json!({"block": "b-1", "exitCode": 3}),
    );
    let (seq, ts, id) = (row.seq, row.ts, row.id.to_string());
    let current = rig.host.read_current(row).unwrap().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(current.envelope()).unwrap(),
        json!({
            "id": id,
            "seq": seq,
            "ts": ts,
            "stream": "session:1",
            "source": BLOCKS,
            "causedBy": null,
            "type": "mozaic:blocks/block-exited",
            "version": "0.2.0",
            "payload": {"block": "b-1", "exitCode": 3, "durationMs": "0"},
        })
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn shutdown_snapshots_every_loaded_stream() {
    let mut rig = Rig::new(Settings::default());
    rig.started("session:1", "b-1");
    rig.started("session:2", "b-2");
    rig.busy("session:1");
    rig.busy("session:2");
    rig.host.shutdown().unwrap();
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), Some(1));
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:2"), Some(2));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_threaded_host_answers_and_snapshots_when_dropped() {
    let rig = Rig::new(Settings::default());
    let engine = engine().unwrap();
    let cache = Cache::new(rig.dir.path().join("folds"), engine.clone());
    let (folds, _failures) = mozaic_host::FoldHost::spawn(
        engine,
        cache,
        Arc::clone(&rig.log),
        Settings::default(),
        Duration::from_secs(60),
    )
    .unwrap();
    folds.install(spec(BLOCKS, &rig.installed)).wait().unwrap();
    let started = rig.append(
        "session:1",
        "block-started",
        "0.2.0",
        json!({"block": "b-1", "command": "ls"}),
    );
    let busy = |folds: &mozaic_host::FoldHost| {
        folds
            .query(BLOCKS, "session:1", "mozaic:blocks/session-busy", "{}")
            .wait()
            .unwrap()
            .unwrap()
    };
    assert_eq!(busy(&folds), "true");
    rig.append(
        "session:1",
        "block-exited",
        "0.2.0",
        json!({"block": "b-1", "exitCode": 0, "durationMs": "3"}),
    );
    assert_eq!(busy(&folds), "false");
    assert!(folds.memory().wait().unwrap() > 0);
    drop(folds);
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), Some(started.seq + 1));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_threaded_host_reports_a_live_failure_on_its_failures_channel() {
    let rig = Rig::new(Settings::default());
    let engine = engine().unwrap();
    let cache = Cache::new(rig.dir.path().join("folds"), engine.clone());
    let (folds, failures) = mozaic_host::FoldHost::spawn(
        engine,
        cache,
        Arc::clone(&rig.log),
        Settings::default(),
        Duration::from_secs(60),
    )
    .unwrap();
    folds.install(spec(BLOCKS, &rig.installed)).wait().unwrap();
    rig.append(
        "session:1",
        "block-started",
        "0.2.0",
        json!({"block": "b-1", "command": "ls"}),
    );
    folds
        .query(BLOCKS, "session:1", "mozaic:blocks/session-busy", "{}")
        .wait()
        .unwrap()
        .unwrap();
    let refused = rig.append(
        "session:1",
        "block-started",
        "0.2.0",
        json!({"block": "b-2", "command": "refuse"}),
    );
    let Notice::Failed(failed) = failures
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap()
    else {
        panic!("expected a failure");
    };
    assert_eq!(
        (failed.stream.as_str(), failed.seq),
        ("session:1", refused.seq)
    );
}

const MB: usize = 1 << 20;

fn sixteen_mb_cap() -> Rig {
    sixteen_mb_cap_with(Settings::default())
}

fn sixteen_mb_cap_with(settings: Settings) -> Rig {
    let mut rig = Rig::new(settings);
    rig.started("session:0", "b-0");
    rig.busy("session:0");
    let fresh = rig.host.memory() - rig.installed.code;
    assert!(fresh < 3 * MB, "a fresh fold uses {fresh} bytes");
    rig.host.shutdown().unwrap();
    rig.cap_memory(16 * MB);
    rig
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn streams_read_past_the_compaction_mark_are_snapshotted_and_the_fold_compacts() {
    let mut rig = sixteen_mb_cap();
    rig.hold("session:1", 6 * MB);
    rig.hold("session:2", 6 * MB);
    rig.busy("session:1");
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
    rig.busy("session:2");
    assert!(rig.host.loaded(BLOCKS).is_empty());
    assert_eq!(rig.host.memory(), 0);
    assert!(rig.snapshot_seq(BLOCKS, "session:1").is_some());
    assert!(rig.snapshot_seq(BLOCKS, "session:2").is_some());
    rig.busy("session:1");
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
    assert!(rig.host.take_notices().is_empty());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn passing_the_mark_again_within_a_minute_warns_once_instead_of_compacting() {
    let mut rig = sixteen_mb_cap();
    rig.hold("session:1", 6 * MB);
    rig.hold("session:2", 6 * MB);
    rig.busy("session:1");
    rig.busy("session:2");
    rig.advance(Duration::from_secs(30));
    rig.busy("session:1");
    rig.busy("session:2");
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1", "session:2"]);
    let warnings = rig.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].stream, None);
    assert!(
        warnings[0].reason.contains("bigger memory budget"),
        "{}",
        warnings[0].reason
    );
    rig.busy("session:1");
    assert!(rig.warnings().is_empty());
    rig.advance(Duration::from_secs(31));
    rig.busy("session:2");
    assert!(rig.host.loaded(BLOCKS).is_empty());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_stream_that_loads_alone_past_the_mark_warns_and_the_fold_is_not_compacted() {
    let mut rig = sixteen_mb_cap();
    rig.hold("session:1", 13 * MB);
    assert!(rig.ask("session:1", "session-busy", json!({})).is_ok());
    let warnings = rig.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].stream.as_deref(), Some("session:1"));
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
    rig.busy("session:1");
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_stream_that_hits_the_cap_beside_others_is_retried_alone() {
    let mut rig = sixteen_mb_cap();
    rig.hold("session:1", 5 * MB);
    rig.hold("session:2", 2 * MB);
    rig.busy("session:1");
    rig.busy("session:2");
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1", "session:2"]);
    rig.hold("session:2", 9 * MB);
    assert!(rig.failures().is_empty());
    assert_eq!(rig.host.loaded(BLOCKS), ["session:2"]);
    assert!(rig.ask("session:2", "session-busy", json!({})).is_ok());
    assert!(rig.ask("session:1", "session-busy", json!({})).is_ok());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_stream_that_hits_the_cap_alone_stops() {
    let mut rig = sixteen_mb_cap();
    rig.hold("session:1", 17 * MB);
    let Err(Unanswered::Stopped(failed)) = rig.ask("session:1", "session-busy", json!({})) else {
        panic!("a stream holding more than the cap should stop");
    };
    assert!(failed.reason.contains("memory cap"), "{}", failed.reason);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_threaded_host_ticks_while_its_queue_stays_busy() {
    let rig = Rig::new(Settings::default());
    let payloads: Vec<Value> = (0..20_000)
        .map(|block| json!({"block": format!("b-{block}"), "command": "ls"}))
        .collect();
    rig.log
        .append_all(payloads.iter().map(|payload| NewEvent {
            stream: "session:1",
            source: BLOCKS,
            caused_by: None,
            type_name: "mozaic:blocks/block-started",
            version: "0.2.0",
            payload,
        }))
        .wait()
        .unwrap();
    let engine = engine().unwrap();
    let cache = Cache::new(rig.dir.path().join("folds"), engine.clone());
    let (folds, _notices) = mozaic_host::FoldHost::spawn(
        engine,
        cache,
        Arc::clone(&rig.log),
        Settings {
            idle: Duration::ZERO,
            ..Settings::default()
        },
        Duration::from_millis(1),
    )
    .unwrap();
    folds.install(spec(BLOCKS, &rig.installed)).wait().unwrap();
    let loading = folds.query(BLOCKS, "session:1", "mozaic:blocks/session-busy", "{}");
    for _ in 0..50_000 {
        drop(folds.memory());
    }
    assert_eq!(folds.memory().wait().unwrap(), 0);
    assert!(loading.wait().unwrap().is_ok());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_snapshot_that_hits_the_cap_beside_others_is_retried_alone() {
    let mut rig = sixteen_mb_cap_with(Settings {
        snapshot_every: 1,
        ..Settings::default()
    });
    rig.hold("session:1", 11 * MB + MB / 2);
    rig.busy("session:1");
    for block in 0..20 {
        rig.started_with("session:2", &format!("b-{block}"), &"x".repeat(100 << 10));
    }
    rig.busy("session:2");
    assert!(rig.failures().is_empty());
    assert!(rig.snapshot_seq(BLOCKS, "session:2").is_some());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_query_that_hits_the_cap_beside_others_is_retried_alone() {
    let mut rig = sixteen_mb_cap();
    rig.hold("session:1", 11 * MB + MB / 2);
    rig.busy("session:1");
    rig.started_with("session:2", "b-1", &"x".repeat(MB));
    let answer = rig
        .ask("session:2", "last-blocks", json!({"count": 1}))
        .unwrap();
    assert_eq!(answer[0]["block"], "b-1");
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_query_that_traps_is_remembered_until_its_stream_changes() {
    let mut rig = Rig::new(Settings::default());
    let payloads: Vec<Value> = (0..2_000)
        .map(|block| json!({"block": format!("b-{block}"), "command": "ls"}))
        .collect();
    rig.log
        .append_all(payloads.iter().map(|payload| NewEvent {
            stream: "session:1",
            source: BLOCKS,
            caused_by: None,
            type_name: "mozaic:blocks/block-started",
            version: "0.2.0",
            payload,
        }))
        .wait()
        .unwrap();
    rig.host.install(Spec {
        budgets: Budgets {
            call_fuel: 500_000,
            ..Budgets::default()
        },
        ..spec(BLOCKS, &rig.installed)
    });
    let everything = json!({"count": 2_000});
    let broken = rig.ask("session:1", "last-blocks", everything.clone());
    let Err(Unanswered::Failed(reason)) = &broken else {
        panic!("asking for 2,000 blocks on 500,000 fuel should trap, got {broken:?}");
    };
    assert!(reason.contains("fuel"), "{reason}");
    assert_eq!(
        rig.ask("session:1", "last-blocks", everything.clone()),
        broken
    );
    assert_eq!(rig.host.loaded(BLOCKS), ["session:1"]);
    assert!(rig.busy("session:1"));
    rig.started("session:1", "b-new");
    assert_eq!(rig.ask("session:1", "last-blocks", everything), broken);
    assert!(rig.host.loaded(BLOCKS).is_empty());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn an_event_from_a_package_without_a_folds_wasm_is_refused() {
    let mut rig = Rig::new(Settings::default());
    let payload = json!({"turn": "t-1"});
    let stored = rig
        .log
        .append(NewEvent {
            stream: "session:1",
            source: "mozaic:agent",
            caused_by: None,
            type_name: "mozaic:agent/turn-started",
            version: "0.1.0",
            payload: &payload,
        })
        .wait()
        .unwrap();
    let row = StoredRow {
        seq: stored.seq,
        id: stored.id,
        ts: stored.ts,
        stream: "session:1".into(),
        source: "mozaic:agent".into(),
        caused_by: None,
        type_name: "mozaic:agent/turn-started".into(),
        version: "0.1.0".into(),
        payload: payload.to_string(),
    };
    assert_eq!(
        rig.host.read_current(row).unwrap(),
        Err("no folds.wasm is installed for `mozaic:agent`, so its events can't be upcast".into())
    );
}

fn three_blocks_then_restart(settings: Settings) -> Rig {
    let mut rig = Rig::new(Settings {
        snapshot_every: 3,
        ..settings
    });
    for block in ["b-1", "b-2", "b-3"] {
        rig.started("session:1", block);
    }
    rig.blocks("session:1");
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), Some(3));
    rig.host.shutdown().unwrap();
    let Rig { dir, log, .. } = rig;
    Rig::open(dir, log, settings)
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_bad_snapshot_falls_back_to_replaying_the_stream() {
    let rig = three_blocks_then_restart(Settings::default());
    rig.log
        .save_snapshot(mozaic_log::Snapshot {
            stream: "session:1".into(),
            fold: BLOCKS.into(),
            fold_hash: rig.installed.hash.clone(),
            seq: 3,
            state: b"not json".to_vec(),
        })
        .wait()
        .unwrap();
    let mut rig = rig;
    assert_eq!(rig.blocks("session:1"), ["b-1", "b-2", "b-3"]);
    assert!(rig.failures().is_empty());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_restore_that_runs_out_of_fuel_falls_back_to_replaying_the_stream() {
    let mut rig = three_blocks_then_restart(Settings::default());
    rig.host.install(Spec {
        budgets: Budgets {
            snapshot_fuel: 1_000,
            origins: Origins {
                snapshot_fuel: Origin::Setting,
                ..Origins::default()
            },
            ..Budgets::default()
        },
        ..spec(BLOCKS, &rig.installed)
    });
    assert_eq!(rig.blocks("session:1"), ["b-1", "b-2", "b-3"]);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn catching_up_n_events_takes_a_snapshot() {
    let mut rig = Rig::new(Settings {
        snapshot_every: 3,
        ..Settings::default()
    });
    for block in ["b-1", "b-2", "b-3", "b-4", "b-5"] {
        rig.started("session:1", block);
    }
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), None);
    rig.blocks("session:1");
    assert_eq!(rig.snapshot_seq(BLOCKS, "session:1"), Some(5));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_snapshot_that_runs_out_of_fuel_stops_its_stream() {
    let mut rig = Rig::new(Settings {
        snapshot_every: 1,
        ..Settings::default()
    });
    rig.host.install(Spec {
        budgets: Budgets {
            snapshot_fuel: 1_000,
            origins: Origins {
                snapshot_fuel: Origin::Setting,
                ..Origins::default()
            },
            ..Budgets::default()
        },
        ..spec(BLOCKS, &rig.installed)
    });
    rig.started("session:1", "b-1");
    let Err(Unanswered::Stopped(failed)) = rig.ask("session:1", "session-busy", json!({})) else {
        panic!("a snapshot on 1,000 fuel should stop the stream");
    };
    assert_eq!(
        failed.reason,
        "ran out of fuel: its budget of 1000 comes from your settings"
    );
    assert_eq!(rig.failures(), [failed]);
}
