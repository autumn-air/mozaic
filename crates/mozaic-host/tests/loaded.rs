mod common;

use std::path::{Path, PathBuf};

use mozaic_host::{Budgets, Cache, Failure, Loaded, engine};
use serde_json::{Value, json};
use tempfile::TempDir;
use wasmtime::Engine;
use wasmtime::component::Component;

const FOLD: &[u8] = include_bytes!("../../../fixtures/components/fold.wat");

struct Fixture {
    engine: Engine,
    cache: Cache,
    dir: TempDir,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let engine = engine().unwrap();
    let cache = Cache::new(dir.path().join("folds"), engine.clone());
    Fixture { engine, cache, dir }
}

fn cached(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir.join("folds"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "cwasm")
        })
        .collect();
    paths.sort();
    paths
}

fn blocks(fixture: &Fixture, budgets: Budgets) -> Loaded {
    let installed = fixture
        .cache
        .install(&common::built("folds/blocks.wasm"))
        .unwrap();
    let component: Component = fixture.cache.load(&installed).unwrap();
    Loaded::new(&fixture.engine, &component, budgets).unwrap()
}

fn envelope(seq: u64, name: &str, payload: Value) -> String {
    json!({
        "id": format!("01JC{seq:022}"),
        "seq": seq,
        "ts": 1_793_893_530_000_u64 + seq,
        "stream": "session:1",
        "source": "mozaic:blocks",
        "causedBy": null,
        "type": format!("mozaic:blocks/{name}"),
        "version": "0.2.0",
        "payload": payload,
    })
    .to_string()
}

fn started(seq: u64, block: &str) -> String {
    envelope(
        seq,
        "block-started",
        json!({"block": block, "command": "cargo test"}),
    )
}

fn exited(seq: u64, block: &str) -> String {
    envelope(
        seq,
        "block-exited",
        json!({"block": block, "exitCode": 0, "durationMs": "812"}),
    )
}

fn ask(fold: &mut Loaded, name: &str, args: Value) -> Value {
    let answer = fold
        .query(
            "session:1",
            &format!("mozaic:blocks/{name}"),
            &args.to_string(),
        )
        .unwrap();
    serde_json::from_str(&answer).unwrap()
}

#[test]
fn installing_twice_compiles_once() {
    let fixture = fixture();
    let first = fixture.cache.install(FOLD).unwrap();
    let written = std::fs::metadata(&cached(fixture.dir.path())[0])
        .unwrap()
        .modified()
        .unwrap();
    let second = fixture.cache.install(FOLD).unwrap();
    assert_eq!(first, second);
    let paths = cached(fixture.dir.path());
    assert_eq!(paths.len(), 1);
    assert_eq!(
        std::fs::metadata(&paths[0]).unwrap().modified().unwrap(),
        written
    );
    fixture.cache.load(&second).unwrap();
}

#[test]
fn a_fold_that_imports_anything_is_refused() {
    let fixture = fixture();
    let error = fixture
        .cache
        .install(br#"(component (import "spawn" (func)))"#)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "a fold can't import anything, but this one imports spawn"
    );
}

#[test]
fn a_compiled_fold_that_changed_on_disk_is_refused() {
    let fixture = fixture();
    let installed = fixture.cache.install(FOLD).unwrap();
    let path = &cached(fixture.dir.path())[0];
    let mut bytes = std::fs::read(path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(path, bytes).unwrap();
    let error = fixture.cache.load(&installed).err().unwrap().to_string();
    assert!(
        error.ends_with(
            "doesn't match the hash recorded when it was written. Install the fold again"
        ),
        "{error}"
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_loaded_fold_folds_events_and_answers_queries() {
    let fixture = fixture();
    let mut fold = blocks(&fixture, Budgets::default());
    fold.apply("session:1", &started(1, "b-1")).unwrap();
    assert_eq!(ask(&mut fold, "session-busy", json!({})), json!(true));
    fold.apply("session:1", &exited(2, "b-1")).unwrap();
    assert_eq!(ask(&mut fold, "session-busy", json!({})), json!(false));
    assert_eq!(
        ask(&mut fold, "last-blocks", json!({"count": 1})),
        json!([{"block": "b-1", "command": "cargo test", "exitCode": 0}])
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_snapshot_restores_into_a_fresh_instance() {
    let fixture = fixture();
    let mut fold = blocks(&fixture, Budgets::default());
    for (seq, block) in [(1, "b-1"), (2, "b-2"), (3, "b-3")] {
        fold.apply("session:1", &started(seq, block)).unwrap();
    }
    let snapshot = fold.snapshot("session:1").unwrap();
    let mut fresh = blocks(&fixture, Budgets::default());
    fresh.restore("session:1", &snapshot).unwrap();
    assert_eq!(
        ask(&mut fresh, "last-blocks", json!({"count": 3})),
        ask(&mut fold, "last-blocks", json!({"count": 3}))
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn a_guest_error_is_refused_and_the_instance_keeps_working() {
    let fixture = fixture();
    let mut fold = blocks(&fixture, Budgets::default());
    let refuse = envelope(
        1,
        "block-started",
        json!({"block": "b-9", "command": "refuse"}),
    );
    assert_eq!(
        fold.apply("session:1", &refuse),
        Err(Failure::Refused(
            "the host test asked this fold to refuse".into()
        ))
    );
    fold.apply("session:1", &started(2, "b-1")).unwrap();
    assert_eq!(ask(&mut fold, "session-busy", json!({})), json!(true));
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn running_out_of_fuel_traps_and_poisons_the_instance() {
    let fixture = fixture();
    let budgets = Budgets {
        call_fuel: 1_000,
        ..Budgets::default()
    };
    let mut fold = blocks(&fixture, budgets);
    assert_eq!(
        fold.apply("session:1", &started(1, "b-1")),
        Err(Failure::Trapped(
            "ran out of fuel: its budget of 1000 is the default".into()
        ))
    );
    let Err(Failure::Trapped(reason)) = fold.snapshot("session:2") else {
        panic!("a poisoned instance answered");
    };
    assert!(
        reason.contains("cannot enter component instance"),
        "{reason}"
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn reaching_the_memory_cap_traps() {
    let fixture = fixture();
    let budgets = Budgets {
        memory: 2 << 20,
        ..Budgets::default()
    };
    let mut fold = blocks(&fixture, budgets);
    let failure = (1..100_000)
        .find_map(|seq| fold.apply("session:1", &started(seq, "b-1")).err())
        .expect("the fold never reached its cap");
    assert_eq!(
        failure,
        Failure::OverMemory("reached its memory cap of 2 MB, which is the default".into())
    );
    assert!(fold.memory() <= 2 << 20);
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn memory_reports_the_instance_growing() {
    let fixture = fixture();
    let mut fold = blocks(&fixture, Budgets::default());
    let fresh = fold.memory();
    for seq in 1..5_000 {
        fold.apply("session:1", &started(seq, "b-1")).unwrap();
    }
    assert!(fold.memory() > fresh, "{} <= {fresh}", fold.memory());
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn the_fold_upcasts_its_own_old_events() {
    let fixture = fixture();
    let mut fold = blocks(&fixture, Budgets::default());
    let upcast = fold
        .upcast(
            "mozaic:blocks/block-exited",
            "0.1.0",
            r#"{"block":"b-1","exitCode":2}"#,
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&upcast).unwrap(),
        json!({"block": "b-1", "exitCode": 2, "durationMs": "0"})
    );
}

#[test]
#[ignore = "loads target/folds/blocks.wasm, which the real tier builds"]
fn installs_racing_for_one_fold_all_leave_it_loadable() {
    let fixture = fixture();
    let wasm = common::built("folds/blocks.wasm");
    let installs: Vec<_> = std::thread::scope(|scope| {
        let racing: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    Cache::new(fixture.dir.path().join("folds"), fixture.engine.clone())
                        .install(&wasm)
                })
            })
            .collect();
        racing
            .into_iter()
            .map(|install| install.join().unwrap())
            .collect()
    });
    for installed in installs {
        fixture.cache.load(&installed.unwrap()).unwrap();
    }
    assert_eq!(cached(fixture.dir.path()).len(), 1);
}
