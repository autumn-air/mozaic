#[allow(dead_code)]
mod events {
    include!("../../../p3-wit/generated/terminal_events.rs");
}

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{bail, ensure, Context};
use events::*;
use wasmtime::component::{Component, HasSelf, Linker};
use wasmtime::{Config, Engine, Store, Trap};

mod fold_world {
    wasmtime::component::bindgen!({ world: "fold", path: "../wit" });
}

mod reactor_world {
    wasmtime::component::bindgen!({ world: "reactor", path: "../wit" });
}

fn fold_fuel() -> u64 { std::env::var("FOLD_FUEL").ok().and_then(|v| v.parse().ok()).unwrap_or(50_000_000) }

fn fold_engine() -> anyhow::Result<Engine> {
    let mut config = Config::new();
    config.consume_fuel(true);
    config.cranelift_nan_canonicalization(true);
    config.relaxed_simd_deterministic(true);
    Ok(Engine::new(&config)?)
}

struct Fold {
    store: Store<()>,
    bindings: fold_world::Fold,
}

fn load_fold(engine: &Engine, path: &Path) -> anyhow::Result<Fold> {
    let component = Component::from_file(engine, path)?;
    let imports: Vec<String> = component.component_type().imports(engine).map(|(name, _)| name.to_owned()).collect();
    if !imports.is_empty() {
        bail!("refused: a fold may import nothing, but this one imports {}", imports.join(", "));
    }
    let mut store = Store::new(engine, ());
    store.set_fuel(fold_fuel())?;
    let bindings = fold_world::Fold::instantiate(&mut store, &component, &Linker::new(engine))?;
    Ok(Fold { store, bindings })
}

fn instantiate_without_check(engine: &Engine, path: &Path) -> anyhow::Result<()> {
    let component = Component::from_file(engine, path)?;
    let mut store = Store::new(engine, ());
    fold_world::Fold::instantiate(&mut store, &component, &Linker::new(engine))?;
    Ok(())
}

impl Fold {
    fn apply(&mut self, state: Option<&str>, event: &Event) -> anyhow::Result<String> {
        self.store.set_fuel(fold_fuel())?;
        let event = serde_json::to_string(event)?;
        self.bindings.call_fold(&mut self.store, state, &event)?.map_err(|e| anyhow::anyhow!("fold error: {e}"))
    }

    fn replay(&mut self, mut state: Option<String>, events: &[Event]) -> anyhow::Result<Option<String>> {
        for event in events {
            state = Some(self.apply(state.as_deref(), event)?);
        }
        Ok(state)
    }
}

#[derive(Default)]
struct ReactorHost {
    spawned: Vec<(String, Vec<String>, i32)>,
    emitted: Vec<(String, String)>,
}

impl reactor_world::mozaic::p5::process::Host for ReactorHost {
    fn spawn(&mut self, program: String, args: Vec<String>) -> Result<i32, String> {
        let status = Command::new(&program).args(&args).output().map_err(|e| e.to_string())?.status;
        let code = status.code().unwrap_or(-1);
        self.spawned.push((program, args, code));
        Ok(code)
    }
}

impl reactor_world::mozaic::p5::bus::Host for ReactorHost {
    fn emit(&mut self, kind: String, payload: String) {
        self.emitted.push((kind, payload));
    }
}

fn history() -> Vec<Event> {
    let started = |block: &str, command: &str| {
        Event::BlockStarted(BlockStarted { session: "s".into(), block: block.into(), command: command.into(), cwd: "/tmp".into(), started_at_ms: U64(1) })
    };
    let exited = |block: &str, code: i32| {
        Event::BlockExited(BlockExited { session: "s".into(), block: block.into(), exit_code: Some(code), duration_ms: U64(5), flags: BlockFlags::default() })
    };
    vec![
        started("b1", "ls"),
        Event::Renamed { value: "ignored by this fold".into() },
        exited("b1", 0),
        started("b2", "false"),
        exited("b2", 1),
        started("b3", "sleep 30"),
        Event::Cleared,
        exited("b3", 130),
    ]
}

struct Checks {
    passed: usize,
    failed: usize,
}

impl Checks {
    fn check(&mut self, name: &str, result: anyhow::Result<String>) {
        match result {
            Ok(detail) => {
                self.passed += 1;
                println!("✓ {name}\n    {detail}");
            }
            Err(error) => {
                self.failed += 1;
                println!("✗ {name}\n    {error:#}");
            }
        }
    }
}

fn main() -> anyhow::Result<()> {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../out");
    let engine = fold_engine()?;
    let events = history();
    let mut checks = Checks { passed: 0, failed: 0 };

    checks.check("a pure fold loads with an empty linker", (|| {
        load_fold(&engine, &out.join("block-index.wasm"))?;
        Ok("imports: none".into())
    })());

    checks.check("one fact folds into state", (|| {
        let mut fold = load_fold(&engine, &out.join("block-index.wasm"))?;
        let state = fold.apply(None, &events[0])?;
        ensure!(state == r#"{"blocks":[{"block":"b1","command":"ls","exit":null}]}"#, "unexpected state {state}");
        Ok(state)
    })());

    checks.check("replaying the whole history gives the expected state", (|| {
        let mut fold = load_fold(&engine, &out.join("block-index.wasm"))?;
        let mut used = Vec::new();
        let mut state = None;
        for event in &events {
            state = Some(fold.apply(state.as_deref(), event)?);
            used.push(fold_fuel() - fold.store.get_fuel()?);
        }
        let state = state.context("no state")?;
        let expected = r#"{"blocks":[{"block":"b1","command":"ls","exit":0},{"block":"b2","command":"false","exit":1},{"block":"b3","command":"sleep 30","exit":130}]}"#;
        ensure!(state == expected, "unexpected state {state}");
        Ok(format!("{state}\n    fuel per event: {used:?}"))
    })());

    checks.check("snapshot + tail = full replay, at every split point", (|| {
        let mut fold = load_fold(&engine, &out.join("block-index.wasm"))?;
        let full = fold.replay(None, &events)?;
        for split in 0..=events.len() {
            let snapshot = fold.replay(None, &events[..split])?;
            let resumed = fold.replay(snapshot, &events[split..])?;
            ensure!(resumed == full, "split at {split} differs: {resumed:?}");
        }
        Ok(format!("{} split points agree", events.len() + 1))
    })());

    checks.check("replay is deterministic across fresh instances", (|| {
        let a = load_fold(&engine, &out.join("block-index.wasm"))?.replay(None, &events)?;
        let b = load_fold(&engine, &out.join("block-index.wasm"))?.replay(None, &events)?;
        ensure!(a == b, "fresh instances disagree");
        Ok("byte-identical states".into())
    })());

    let _ = std::fs::remove_file("/tmp/mozaic-p5-pwned");
    checks.check("a fold that imports spawn is refused at load", (|| {
        match load_fold(&engine, &out.join("rogue-spawn.wasm")) {
            Ok(_) => bail!("rogue-spawn loaded as a fold"),
            Err(error) => Ok(error.to_string()),
        }
    })());

    checks.check("even without the check, an empty linker can't instantiate it", (|| {
        match instantiate_without_check(&engine, &out.join("rogue-spawn.wasm")) {
            Ok(()) => bail!("rogue-spawn instantiated"),
            Err(error) => Ok(error.root_cause().to_string()),
        }
    })());

    checks.check("the rogue fold never ran: its side effect didn't happen", (|| {
        ensure!(!Path::new("/tmp/mozaic-p5-pwned").exists(), "/tmp/mozaic-p5-pwned exists");
        Ok("/tmp/mozaic-p5-pwned does not exist".into())
    })());

    checks.check("a fold that reads the clock (WASI) is refused at load", (|| {
        match load_fold(&engine, &out.join("rogue-wasi.wasm")) {
            Ok(_) => bail!("rogue-wasi loaded as a fold"),
            Err(error) => Ok(format!("{}…", error.to_string().chars().take(110).collect::<String>())),
        }
    })());

    checks.check("a fold stuck in a loop runs out of fuel instead of hanging replay", (|| {
        let mut fold = load_fold(&engine, &out.join("runaway.wasm"))?;
        let normal = fold.apply(None, &events[0])?;
        let started = Instant::now();
        let stuck = fold.apply(Some(&normal), &Event::Renamed { value: "loop".into() });
        let elapsed = started.elapsed();
        let error = stuck.err().context("the runaway fold returned")?;
        ensure!(matches!(error.downcast_ref::<Trap>(), Some(Trap::OutOfFuel)), "unexpected error: {error:#}");
        Ok(format!("trapped with OutOfFuel after {elapsed:.1?} ({} fuel)", fold_fuel()))
    })());

    checks.check("a reactor with the same events may spawn, through the reactor linker", (|| {
        let component = Component::from_file(&engine, out.join("reactor.wasm"))?;
        let mut linker = Linker::<ReactorHost>::new(&engine);
        reactor_world::Reactor::add_to_linker::<ReactorHost, HasSelf<ReactorHost>>(&mut linker, |host| host)?;
        let mut store = Store::new(&engine, ReactorHost::default());
        store.set_fuel(fold_fuel())?;
        let reactor = reactor_world::Reactor::instantiate(&mut store, &component, &linker)?;
        for event in &events {
            reactor.call_on_event(&mut store, &serde_json::to_string(event)?)?;
        }
        let host = store.data();
        ensure!(host.spawned.len() == 2, "expected 2 spawns, got {:?}", host.spawned);
        ensure!(host.emitted.len() == 2, "expected 2 notifications, got {:?}", host.emitted);
        Ok(format!("spawned {:?}; emitted {}", host.spawned.iter().map(|(p, a, c)| format!("{p} {} → {c}", a.join(" "))).collect::<Vec<_>>(), host.emitted[0].1))
    })());

    checks.check("the reactor itself is refused as a fold", (|| {
        match load_fold(&engine, &out.join("reactor.wasm")) {
            Ok(_) => bail!("reactor loaded as a fold"),
            Err(error) => Ok(error.to_string()),
        }
    })());

    println!("\n{} passed, {} failed", checks.passed, checks.failed);
    if checks.failed > 0 {
        std::process::exit(1);
    }
    Ok(())
}
