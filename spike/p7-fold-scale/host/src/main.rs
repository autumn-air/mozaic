use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store};

wasmtime::component::bindgen!({ world: "fold", path: "../wit" });

const FUEL: u64 = 1 << 40;

fn engine() -> anyhow::Result<Engine> {
    let mut config = Config::new();
    config.consume_fuel(true);
    config.cranelift_nan_canonicalization(true);
    config.relaxed_simd_deterministic(true);
    Ok(Engine::new(&config)?)
}

fn peak_rss() -> u64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    usage.ru_maxrss as u64
}

fn mb(bytes: f64) -> String {
    format!("{:.2} MB", bytes / 1_048_576.0)
}

fn kb(bytes: f64) -> String {
    format!("{:.1} KB", bytes / 1024.0)
}

fn micros(duration: Duration, per: usize) -> String {
    format!("{:.1} µs", duration.as_secs_f64() * 1e6 / per as f64)
}

fn row(variant: &str, metric: &str, value: String) {
    println!("| {variant} | {metric} | {value} |");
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

struct Instance {
    store: Store<()>,
    fold: Fold,
}

impl Instance {
    fn new(engine: &Engine, pre: &FoldPre<()>) -> anyhow::Result<Self> {
        let mut store = Store::new(engine, ());
        store.set_fuel(FUEL)?;
        let fold = pre.instantiate(&mut store)?;
        Ok(Instance { store, fold })
    }

    fn apply(&mut self, stream: &str, event: &str) -> anyhow::Result<()> {
        self.store.set_fuel(FUEL)?;
        self.fold.call_apply(&mut self.store, stream, event)?.map_err(anyhow::Error::msg)
    }

    fn snapshot(&mut self, stream: &str) -> anyhow::Result<Vec<u8>> {
        self.store.set_fuel(FUEL)?;
        Ok(self.fold.call_snapshot(&mut self.store, stream)?)
    }

    fn restore(&mut self, stream: &str, state: &[u8]) -> anyhow::Result<()> {
        self.store.set_fuel(FUEL)?;
        self.fold.call_restore(&mut self.store, stream, state)?.map_err(anyhow::Error::msg)
    }

    fn fold(&mut self, state: Option<&[u8]>, event: &str) -> anyhow::Result<Vec<u8>> {
        self.store.set_fuel(FUEL)?;
        self.fold.call_fold(&mut self.store, state, event)?.map_err(anyhow::Error::msg)
    }

    fn fold_all(&mut self, state: Option<&[u8]>, events: &[String]) -> anyhow::Result<Vec<u8>> {
        self.store.set_fuel(FUEL)?;
        self.fold.call_fold_all(&mut self.store, state, events)?.map_err(anyhow::Error::msg)
    }
}

fn prepare(engine: &Engine, component: &Component) -> anyhow::Result<FoldPre<()>> {
    Ok(FoldPre::new(Linker::new(engine).instantiate_pre(component)?)?)
}

fn extensions(variant: &str, engine: &Engine, bytes: &[u8], count: usize) -> anyhow::Result<()> {
    let base = peak_rss();
    let start = Instant::now();
    let components = (0..count)
        .map(|_| Component::new(engine, bytes))
        .collect::<wasmtime::Result<Vec<_>>>()?;
    let compile = start.elapsed();
    let compiled = peak_rss();
    let mut instances = Vec::with_capacity(count);
    for component in &components {
        let mut instance = Instance::new(engine, &prepare(engine, component)?)?;
        for event in events(0, 5) {
            instance.apply("s", &event)?;
        }
        instances.push(instance);
    }
    let live = peak_rss();
    row(variant, "component size", kb(bytes.len() as f64));
    row(variant, "compiled code per extension", kb(components[0].serialize()?.len() as f64));
    row(variant, "compile time per extension", format!("{:.1} ms", compile.as_secs_f64() * 1e3 / count as f64));
    row(variant, &format!("memory per extension, compiled ({count} extensions)"), mb((compiled - base) as f64 / count as f64));
    row(variant, "memory per extension, plus one live instance", mb((live - base) as f64 / count as f64));
    Ok(())
}

fn precompiled(variant: &str, engine: &Engine, bytes: &[u8], count: usize) -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("p7-{variant}-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let compiled = Component::new(engine, bytes)?.serialize()?;
    let paths = (0..count)
        .map(|index| {
            let path = dir.join(format!("{index}.cwasm"));
            std::fs::write(&path, &compiled)?;
            Ok(path)
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    drop(compiled);
    let base = peak_rss();
    let start = Instant::now();
    let components = paths
        .iter()
        .map(|path| unsafe { Component::deserialize_file(engine, path) })
        .collect::<wasmtime::Result<Vec<_>>>()?;
    let load = start.elapsed();
    let loaded = peak_rss();
    let mut instances = Vec::with_capacity(count);
    for component in &components {
        let mut instance = Instance::new(engine, &prepare(engine, component)?)?;
        for event in events(0, 5) {
            instance.apply("s", &event)?;
        }
        instances.push(instance);
    }
    let live = peak_rss();
    std::fs::remove_dir_all(&dir)?;
    row(variant, "precompiled: load time per extension", micros(load, count));
    row(variant, &format!("precompiled: memory per extension, loaded ({count} extensions)"), mb((loaded - base) as f64 / count as f64));
    row(variant, "precompiled: memory per extension, plus one live instance", mb((live - base) as f64 / count as f64));
    Ok(())
}

fn instances(variant: &str, engine: &Engine, bytes: &[u8], count: usize) -> anyhow::Result<()> {
    let pre = prepare(engine, &Component::new(engine, bytes)?)?;
    drop(Instance::new(engine, &pre)?);
    let base = peak_rss();
    let start = Instant::now();
    let mut all = Vec::with_capacity(count);
    for _ in 0..count {
        all.push(Instance::new(engine, &pre)?);
    }
    let instantiate = start.elapsed();
    for instance in &mut all {
        for event in events(0, 5) {
            instance.apply("s", &event)?;
        }
    }
    let live = peak_rss();
    row(variant, "instantiate time per instance", micros(instantiate, count));
    row(variant, &format!("memory per instance, 10 events each ({count} instances)"), kb((live - base) as f64 / count as f64));
    Ok(())
}

fn streams(variant: &str, engine: &Engine, bytes: &[u8], count: usize) -> anyhow::Result<()> {
    let pre = prepare(engine, &Component::new(engine, bytes)?)?;
    let mut instance = Instance::new(engine, &pre)?;
    instance.apply("warm", &started(0))?;
    let base = peak_rss();
    for stream in 0..count {
        for event in events(0, 5) {
            instance.apply(&format!("s-{stream}"), &event)?;
        }
    }
    let live = peak_rss();
    row(variant, &format!("memory per stream in one instance, 10 events each ({count} streams)"), kb((live - base) as f64 / count as f64));
    Ok(())
}

fn state(variant: &str, engine: &Engine, bytes: &[u8]) -> anyhow::Result<()> {
    let pre = prepare(engine, &Component::new(engine, bytes)?)?;
    const CATCH_UP: usize = 250;
    for blocks in [100, 1_000, 10_000] {
        let mut eager = Instance::new(engine, &pre)?;
        for event in events(0, blocks) {
            eager.apply("s", &event)?;
        }
        let next = events(blocks, CATCH_UP);
        let start = Instant::now();
        for event in &next {
            eager.apply("s", event)?;
        }
        let eager_cost = start.elapsed();
        let snapshot = eager.snapshot("s")?;
        let mut pure = Instance::new(engine, &pre)?;
        let mut held = pure.fold_all(None, &events(0, blocks))?;
        let start = Instant::now();
        for event in next.iter().take(20) {
            held = pure.fold(Some(&held), event)?;
        }
        let pure_cost = start.elapsed();
        let mut batch = Instance::new(engine, &pre)?;
        let base = batch.fold_all(None, &events(0, blocks))?;
        let start = Instant::now();
        batch.fold_all(Some(&base), &next)?;
        let batch_cost = start.elapsed();
        let start = Instant::now();
        let mut fresh = Instance::new(engine, &pre)?;
        fresh.fold_all(Some(&base), &next)?;
        let ephemeral = start.elapsed();
        let start = Instant::now();
        let mut restored = Instance::new(engine, &pre)?;
        restored.restore("s", &snapshot)?;
        let restore = start.elapsed();
        let label = format!("{blocks} blocks");
        row(variant, &format!("{label}: snapshot size"), kb(snapshot.len() as f64));
        row(variant, &format!("{label}: kept in instance, per event"), micros(eager_cost, next.len()));
        row(variant, &format!("{label}: passed in and out, per event"), micros(pure_cost, 20));
        row(variant, &format!("{label}: batch of {} events, warm instance", next.len()), format!("{:.2} ms", batch_cost.as_secs_f64() * 1e3));
        row(variant, &format!("{label}: batch of {} events, fresh instance each time", next.len()), format!("{:.2} ms", ephemeral.as_secs_f64() * 1e3));
        row(variant, &format!("{label}: instantiate and restore a snapshot"), format!("{:.2} ms", restore.as_secs_f64() * 1e3));
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, wasm, measure, rest @ ..] = args.as_slice() else {
        bail!("usage: host <fold.wasm> extensions|precompiled|instances|streams|state [count]");
    };
    let count: usize = rest.first().map(|n| n.parse()).transpose()?.unwrap_or(100);
    let variant = Path::new(wasm).file_stem().and_then(|stem| stem.to_str()).context("a .wasm path")?;
    let bytes = std::fs::read(wasm)?;
    let engine = engine()?;
    match measure.as_str() {
        "extensions" => extensions(variant, &engine, &bytes, count),
        "precompiled" => precompiled(variant, &engine, &bytes, count),
        "instances" => instances(variant, &engine, &bytes, count),
        "streams" => streams(variant, &engine, &bytes, count),
        "state" => state(variant, &engine, &bytes),
        other => bail!("unknown measure `{other}`"),
    }
}
