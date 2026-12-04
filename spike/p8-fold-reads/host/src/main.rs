use std::collections::HashMap;
use std::hint::black_box;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store};

mod whole {
    wasmtime::component::bindgen!({ world: "whole", path: "../wit" });
}

mod queries {
    wasmtime::component::bindgen!({ world: "queries", path: "../wit" });
}

mod view {
    wasmtime::component::bindgen!({ world: "view", path: "../wit" });
}

mod model {
    #![allow(dead_code)]

    use serde::Deserialize;

    #[derive(Deserialize)]
    pub struct State {
        pub blocks: Vec<Block>,
    }

    #[derive(Deserialize)]
    pub struct Block {
        pub block: String,
        pub command: String,
        pub exit: Option<i32>,
    }

    #[derive(Deserialize)]
    pub struct View {
        pub running: Option<String>,
        pub blocks: usize,
    }
}

const FUEL: u64 = 1 << 40;
const EPOCH_TICKS: u64 = 1_000;

#[derive(Default)]
struct Memory {
    size: usize,
}

impl wasmtime::ResourceLimiter for Memory {
    fn memory_growing(&mut self, _current: usize, desired: usize, _maximum: Option<usize>) -> wasmtime::Result<bool> {
        self.size = self.size.max(desired);
        Ok(true)
    }

    fn table_growing(&mut self, _current: usize, _desired: usize, _maximum: Option<usize>) -> wasmtime::Result<bool> {
        Ok(true)
    }
}

#[derive(Clone, Copy)]
struct Limits {
    fuel: bool,
    epoch: bool,
}

static LIMITS: OnceLock<Limits> = OnceLock::new();

fn limits() -> Limits {
    *LIMITS.get_or_init(|| match std::env::var("P8_LIMITS").as_deref() {
        Ok("none") => Limits { fuel: false, epoch: false },
        Ok("epoch") => Limits { fuel: false, epoch: true },
        Ok("both") => Limits { fuel: true, epoch: true },
        _ => Limits { fuel: true, epoch: false },
    })
}

fn budget(store: &mut Store<Memory>) -> anyhow::Result<()> {
    let limits = limits();
    if limits.fuel {
        store.set_fuel(FUEL)?;
    }
    if limits.epoch {
        store.set_epoch_deadline(EPOCH_TICKS);
    }
    Ok(())
}
const COMPILES: u32 = 20;
const CATCH_UP: usize = 250;
const WHOLE_READS: usize = 200;
const QUERY_READS: usize = 2_000;
const VIEW_READS: usize = 10_000;

fn engine() -> anyhow::Result<Engine> {
    let mut config = Config::new();
    config.consume_fuel(limits().fuel);
    config.epoch_interruption(limits().epoch);
    config.cranelift_nan_canonicalization(true);
    config.relaxed_simd_deterministic(true);
    Ok(Engine::new(&config)?)
}

fn row(fold: &str, metric: &str, value: String) {
    println!("| {fold} | {metric} | {value} |");
}

fn kb(bytes: usize) -> String {
    format!("{:.1} KB", bytes as f64 / 1024.0)
}

fn micros(duration: Duration, per: usize) -> String {
    format!("{:.2} µs", duration.as_secs_f64() * 1e6 / per as f64)
}

fn started(index: usize) -> String {
    format!(r#"{{"type":"block-started","block":"b-{index}","command":"cargo test --workspace"}}"#)
}

fn exited(index: usize) -> String {
    format!(r#"{{"type":"block-exited","block":"b-{index}","exit":0}}"#)
}

fn events(from: usize, blocks: usize) -> Vec<String> {
    (from..from + blocks).flat_map(|index| [started(index), exited(index)]).collect()
}

fn timed(count: usize, mut read: impl FnMut() -> anyhow::Result<()>) -> anyhow::Result<Duration> {
    read()?;
    let start = Instant::now();
    for _ in 0..count {
        read()?;
    }
    Ok(start.elapsed())
}

trait World: Sized {
    fn start(store: &mut Store<Memory>, component: &Component, linker: &Linker<Memory>) -> wasmtime::Result<Self>;
    fn snapshot(&self, store: &mut Store<Memory>, stream: &str) -> wasmtime::Result<Vec<u8>>;
    fn close(&self, store: &mut Store<Memory>, stream: &str) -> wasmtime::Result<()>;
    fn apply(&self, store: &mut Store<Memory>, stream: &str, event: &str) -> wasmtime::Result<Result<Option<String>, String>>;
}

macro_rules! world {
    ($world:path, |$fold:ident, $store:ident, $stream:ident, $event:ident| $apply:expr) => {
        impl World for $world {
            fn start(store: &mut Store<Memory>, component: &Component, linker: &Linker<Memory>) -> wasmtime::Result<Self> {
                <$world>::instantiate(store, component, linker)
            }

            fn snapshot(&self, store: &mut Store<Memory>, stream: &str) -> wasmtime::Result<Vec<u8>> {
                self.mozaic_p8_state().call_snapshot(store, stream)
            }

            fn close(&self, store: &mut Store<Memory>, stream: &str) -> wasmtime::Result<()> {
                self.mozaic_p8_state().call_close(store, stream)
            }

            fn apply(&self, $store: &mut Store<Memory>, $stream: &str, $event: &str) -> wasmtime::Result<Result<Option<String>, String>> {
                let $fold = self;
                $apply
            }
        }
    };
}

world!(whole::Whole, |fold, store, stream, event| Ok(fold.call_apply(store, stream, event)?.map(|()| None)));
world!(queries::Queries, |fold, store, stream, event| Ok(fold.call_apply(store, stream, event)?.map(|()| None)));
world!(view::View, |fold, store, stream, event| fold.call_apply(store, stream, event));

struct Instance<F> {
    store: Store<Memory>,
    fold: F,
}

impl<F: World> Instance<F> {
    fn new(engine: &Engine, component: &Component) -> anyhow::Result<Self> {
        let mut store = Store::new(engine, Memory::default());
        store.limiter(|memory| memory);
        budget(&mut store)?;
        let fold = F::start(&mut store, component, &Linker::new(engine))?;
        Ok(Instance { store, fold })
    }

    fn apply(&mut self, stream: &str, event: &str) -> anyhow::Result<Option<String>> {
        budget(&mut self.store)?;
        self.fold.apply(&mut self.store, stream, event)?.map_err(anyhow::Error::msg)
    }

    fn snapshot(&mut self, stream: &str) -> anyhow::Result<Vec<u8>> {
        budget(&mut self.store)?;
        Ok(self.fold.snapshot(&mut self.store, stream)?)
    }

    fn close(&mut self, stream: &str) -> anyhow::Result<()> {
        budget(&mut self.store)?;
        Ok(self.fold.close(&mut self.store, stream)?)
    }

    fn memory(&self) -> String {
        format!("{:.2} MB", self.store.data().size as f64 / 1_048_576.0)
    }

    fn apply_all(&mut self, stream: &str, events: &[String]) -> anyhow::Result<Option<String>> {
        let mut latest = None;
        for event in events {
            latest = self.apply(stream, event)?.or(latest);
        }
        Ok(latest)
    }
}

impl Instance<queries::Queries> {
    fn query(&mut self, stream: &str, name: &str, args: &str) -> anyhow::Result<String> {
        budget(&mut self.store)?;
        self.fold.call_query(&mut self.store, stream, name, args)?.map_err(anyhow::Error::msg)
    }
}

fn sizes(engine: &Engine, paths: &[String]) -> anyhow::Result<()> {
    for path in paths {
        let fold = Path::new(path).file_stem().and_then(|stem| stem.to_str()).context("a .wasm path")?;
        let bytes = std::fs::read(path)?;
        let start = Instant::now();
        for _ in 0..COMPILES {
            Component::new(engine, &bytes)?;
        }
        let compile = start.elapsed() / COMPILES;
        let compiled = Component::new(engine, &bytes)?.serialize()?.len();
        row(fold, "component size", kb(bytes.len()));
        row(fold, "compiled code", kb(compiled));
        row(fold, "compile time", format!("{:.1} ms", compile.as_secs_f64() * 1e3));
    }
    Ok(())
}

fn reads(engine: &Engine, paths: &[String]) -> anyhow::Result<()> {
    let [whole, queries, view] = paths else {
        bail!("reads takes the whole, queries, and view components");
    };
    let whole = Component::from_file(engine, whole)?;
    let queries = Component::from_file(engine, queries)?;
    let view = Component::from_file(engine, view)?;
    for blocks in [100, 1_000, 10_000] {
        let history = events(0, blocks);
        let next = events(blocks, CATCH_UP);
        let mut a = Instance::<whole::Whole>::new(engine, &whole)?;
        let mut b = Instance::<queries::Queries>::new(engine, &queries)?;
        let mut c = Instance::<view::View>::new(engine, &view)?;
        a.apply_all("s", &history)?;
        b.apply_all("s", &history)?;
        let mut views = HashMap::from([("s", c.apply_all("s", &history)?.context("a view")?)]);

        let snapshot_size = a.snapshot("s")?.len();
        let snapshot_only = timed(WHOLE_READS, || {
            black_box(a.snapshot("s")?);
            Ok(())
        })?;
        let whole_read = timed(WHOLE_READS, || {
            let state: model::State = serde_json::from_slice(&a.snapshot("s")?)?;
            black_box(state.blocks.last().is_some_and(|block| block.exit.is_none()));
            Ok(())
        })?;
        let busy = timed(QUERY_READS, || {
            black_box(serde_json::from_str::<bool>(&b.query("s", "session-busy", "{}")?)?);
            Ok(())
        })?;
        let last = timed(QUERY_READS, || {
            let answer = b.query("s", "last-blocks", r#"{"count":10}"#)?;
            black_box(serde_json::from_str::<Vec<model::Block>>(&answer)?);
            Ok(())
        })?;
        let cached = timed(VIEW_READS, || {
            black_box(serde_json::from_str::<model::View>(&views["s"])?);
            Ok(())
        })?;

        let events = next.len() - 1;
        let mut pending = next.iter();
        let apply_whole = timed(events, || a.apply("s", pending.next().context("an event")?).map(drop))?;
        let mut pending = next.iter();
        let apply_queries = timed(events, || b.apply("s", pending.next().context("an event")?).map(drop))?;
        let mut pending = next.iter();
        let apply_view = timed(events, || {
            if let Some(latest) = c.apply("s", pending.next().context("an event")?)? {
                views.insert("s", latest);
            }
            Ok(())
        })?;

        let fold = format!("{blocks} blocks");
        row(&fold, "snapshot size", kb(snapshot_size));
        row(&fold, "a: snapshot only, per read", micros(snapshot_only, WHOLE_READS));
        row(&fold, "a: snapshot and decode, per read", micros(whole_read, WHOLE_READS));
        row(&fold, "b: session-busy, per read", micros(busy, QUERY_READS));
        row(&fold, "b: last 10 blocks, per read", micros(last, QUERY_READS));
        row(&fold, "c: decode the cached view, per read", micros(cached, VIEW_READS));
        row(&fold, "apply per event, whole world", micros(apply_whole, events));
        row(&fold, "apply per event, queries world", micros(apply_queries, events));
        row(&fold, "apply per event, view world", micros(apply_view, events));
    }
    Ok(())
}

fn trap(engine: &Engine, paths: &[String]) -> anyhow::Result<()> {
    let [whole] = paths else {
        bail!("trap takes the whole component");
    };
    let component = Component::from_file(engine, whole)?;
    let mut fold = Instance::<whole::Whole>::new(engine, &component)?;
    fold.apply_all("a", &events(0, 5))?;
    fold.apply_all("b", &events(0, 5))?;
    fold.store.set_fuel(100)?;
    let starved = fold.fold.apply(&mut fold.store, "a", &started(5));
    row("trap", "stream a, apply with 100 fuel", format!("{:?}", starved.map(|_| ()).map_err(|error| error.to_string())));
    let after = fold.apply("b", &started(5));
    row("trap", "stream b, apply afterwards with full fuel", format!("{:?}", after.map(|_| ()).map_err(|error| error.to_string())));
    let snapshot = fold.snapshot("b");
    row("trap", "stream b, snapshot afterwards", format!("{:?}", snapshot.map(|bytes| bytes.len()).map_err(|error| error.to_string())));
    Ok(())
}

fn fuel(engine: &Engine, paths: &[String]) -> anyhow::Result<()> {
    let [queries] = paths else {
        bail!("fuel takes the queries component");
    };
    let component = Component::from_file(engine, queries)?;
    let mut fold = Instance::<queries::Queries>::new(engine, &component)?;
    fold.apply_all("s", &events(0, 10_000))?;
    let mut used = |name: &str, call: &mut dyn FnMut(&mut Instance<queries::Queries>) -> anyhow::Result<()>| -> anyhow::Result<()> {
        call(&mut fold)?;
        let left = fold.store.get_fuel()?;
        let start = Instant::now();
        call(&mut fold)?;
        let elapsed = start.elapsed();
        let spent = FUEL - left;
        row("fuel", name, format!("{spent} fuel, {:.2} µs", elapsed.as_secs_f64() * 1e6));
        Ok(())
    };
    let mut next = 10_000;
    used("apply block-started", &mut |fold| {
        next += 1;
        fold.apply("s", &started(next)).map(drop)
    })?;
    used("session-busy", &mut |fold| fold.query("s", "session-busy", "{}").map(drop))?;
    used("last 10 blocks", &mut |fold| fold.query("s", "last-blocks", r#"{"count":10}"#).map(drop))?;
    used("whole snapshot, 10,000 blocks", &mut |fold| fold.snapshot("s").map(drop))?;
    Ok(())
}

fn memory(engine: &Engine, paths: &[String]) -> anyhow::Result<()> {
    let [whole] = paths else {
        bail!("memory takes the whole component");
    };
    let component = Component::from_file(engine, whole)?;
    let mut fold = Instance::<whole::Whole>::new(engine, &component)?;
    row("memory", "fresh instance", fold.memory());
    fold.apply_all("one", &events(0, 1_000))?;
    row("memory", "one stream, 1,000 blocks", fold.memory());
    fold.apply_all("one", &events(1_000, 9_000))?;
    row("memory", "one stream, 10,000 blocks", fold.memory());
    let snapshot = fold.snapshot("one")?.len();
    row("memory", &format!("after a snapshot of it ({})", kb(snapshot)), fold.memory());
    fold.apply_all("one", &events(10_000, 90_000))?;
    row("memory", "one stream, 100,000 blocks", fold.memory());
    let snapshot = fold.snapshot("one")?.len();
    row("memory", &format!("after a snapshot of it ({})", kb(snapshot)), fold.memory());
    fold.close("one")?;
    row("memory", "after closing it", fold.memory());
    fold.apply_all("two", &events(0, 10_000))?;
    row("memory", "then a new stream, 10,000 blocks", fold.memory());
    let mut many = Instance::<whole::Whole>::new(engine, &component)?;
    for stream in 0..100 {
        many.apply_all(&format!("s-{stream}"), &events(0, 1_000))?;
    }
    row("memory", "fresh instance, 100 streams of 1,000 blocks", many.memory());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, measure, paths @ ..] = args.as_slice() else {
        bail!("usage: host sizes|reads|trap <fold.wasm>...");
    };
    let engine = engine()?;
    if limits().epoch {
        let ticker = engine.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(1));
            ticker.increment_epoch();
        });
    }
    match measure.as_str() {
        "sizes" => sizes(&engine, paths),
        "reads" => reads(&engine, paths),
        "trap" => trap(&engine, paths),
        "fuel" => fuel(&engine, paths),
        "memory" => memory(&engine, paths),
        other => bail!("unknown measure `{other}`"),
    }
}
