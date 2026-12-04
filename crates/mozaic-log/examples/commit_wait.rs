#![expect(clippy::disallowed_methods)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use mozaic_log::{Durability, Log, NewEvent};
use serde_json::{Value, json};

const IN_A_ROW: usize = 200;
const BACKLOG_THREADS: usize = 50;
const BACKLOG_EACH: usize = 100;
const SUSTAINED: Duration = Duration::from_secs(60);
const SUSTAINED_RATE: u32 = 200;

struct Run {
    events: usize,
    samples: Vec<Duration>,
    elapsed: Duration,
}

fn measure(work: impl FnOnce() -> Vec<Duration>) -> Run {
    let start = Instant::now();
    let samples = work();
    Run {
        events: samples.len(),
        samples,
        elapsed: start.elapsed(),
    }
}

impl Run {
    fn of(self, events: usize) -> Run {
        Run { events, ..self }
    }
}

fn block_exited() -> Value {
    json!({"block": "b-7", "durationMs": "812", "exitCode": 0})
}

fn block_output(bytes: usize) -> Value {
    let lines: Vec<String> = (0..bytes / 80)
        .map(|line| format!("{line:>5} {}", "x".repeat(74)))
        .collect();
    json!({"block": "b-7", "lines": lines})
}

fn event<'a>(stream: &'a str, payload: &'a Value) -> NewEvent<'a> {
    NewEvent {
        stream,
        source: "mozaic:blocks",
        caused_by: None,
        type_name: "mozaic:blocks/block-exited",
        version: "0.2.0",
        payload,
    }
}

fn timed(log: &Log, stream: &str, payload: &Value) -> Duration {
    let start = Instant::now();
    log.append(event(stream, payload)).wait().unwrap();
    start.elapsed()
}

fn all_at_once(log: &Log, payload: &Value, calls: usize, each: usize) -> Vec<Duration> {
    (0..calls)
        .map(|_| {
            let start = Instant::now();
            log.append_all((0..each).map(|_| event("session:1", payload)))
                .wait()
                .unwrap();
            start.elapsed()
        })
        .collect()
}

fn in_a_row(log: &Log, payload: &Value, count: usize) -> Vec<Duration> {
    (0..count)
        .map(|_| timed(log, "session:1", payload))
        .collect()
}

fn emitters(
    log: &Log,
    stream: &str,
    payload: &Value,
    threads: usize,
    each: usize,
) -> Vec<Duration> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    (0..each)
                        .map(|_| timed(log, stream, payload))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect()
    })
}

fn while_replaying(log: &Log, payload: &Value) -> Vec<Duration> {
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let reader = log.reader().unwrap();
            while !done.load(Ordering::Relaxed) {
                reader
                    .after("replay:1", 0, BACKLOG_THREADS * BACKLOG_EACH)
                    .unwrap();
            }
        });
        let samples = in_a_row(log, payload, IN_A_ROW);
        done.store(true, Ordering::Relaxed);
        samples
    })
}

fn sustained(log: &Log, payload: &Value) -> Vec<Duration> {
    let interval = Duration::from_secs(1) / SUSTAINED_RATE;
    let start = Instant::now();
    let mut next = start;
    let mut samples = Vec::new();
    while start.elapsed() < SUSTAINED {
        if let Some(wait) = next.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        samples.push(timed(log, "session:1", payload));
        next += interval;
    }
    samples
}

fn report(durability: Durability, scenario: &str, mut run: Run) {
    run.samples.sort_unstable();
    let samples = &run.samples;
    let at = |quantile: f64| samples[((samples.len() - 1) as f64 * quantile) as usize].as_micros();
    let max = samples.last().map_or(0, Duration::as_micros);
    println!(
        "| {durability:?} | {scenario} | {} | {} | {} | {max} | {} |",
        run.events,
        at(0.5),
        at(0.99),
        run.elapsed.as_millis()
    );
}

fn main() -> anyhow::Result<()> {
    let small = block_exited();
    let large = block_output(16 * 1024);
    let medium = block_output(2 * 1024);
    println!("| durability | scenario | events | p50 µs per call | p99 µs | max µs | total ms |");
    println!("|---|---|---|---|---|---|---|");
    for durability in [
        Durability::Normal,
        Durability::Full,
        Durability::FullFsync,
        Durability::Batched,
    ] {
        let dir = tempfile::tempdir()?;
        let log = Log::open_with(&dir.path().join("log.sqlite"), durability)?;
        let scenario = |name: &str, run: Run| report(durability, name, run);
        scenario(
            "one emitter, 200 in a row",
            measure(|| in_a_row(&log, &small, IN_A_ROW)),
        );
        scenario(
            "one emitter, append_all of 50, 20 calls",
            measure(|| all_at_once(&log, &small, 20, 50)).of(1000),
        );
        scenario(
            "8 emitters × 100",
            measure(|| emitters(&log, "session:1", &small, 8, 100)),
        );
        scenario(
            "64 emitters × 20",
            measure(|| emitters(&log, "session:1", &small, 64, 20)),
        );
        scenario(
            "one emitter, 200 in a row, 16 KB payloads",
            measure(|| in_a_row(&log, &large, IN_A_ROW)),
        );
        emitters(&log, "replay:1", &small, BACKLOG_THREADS, BACKLOG_EACH);
        scenario(
            "one emitter while a reader replays 5,000",
            measure(|| while_replaying(&log, &small)),
        );
        scenario(
            "sustained 200/s for 60 s, 2 KB payloads",
            measure(|| sustained(&log, &medium)),
        );
    }
    Ok(())
}
