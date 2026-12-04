use std::path::Path;

use mozaic_host::{Budgets, Failure, Loaded, engine};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use serde_json::{Value, json};
use wasmtime::Engine;
use wasmtime::component::Component;

pub type Fact = (&'static str, Value);
pub type OldFact = (&'static str, &'static str, Value);

type Event = (usize, Fact);

const STREAMS: usize = 3;

fn stream(index: usize) -> String {
    format!("property:{index}")
}

fn events(
    facts: impl Strategy<Value = Fact>,
    count: std::ops::Range<usize>,
) -> impl Strategy<Value = Vec<Event>> {
    vec((0..STREAMS, facts), count)
}

fn asked(
    queries: impl Strategy<Value = Fact>,
    count: std::ops::Range<usize>,
) -> impl Strategy<Value = Vec<Event>> {
    vec((0..STREAMS, queries), count)
}

pub fn fixture_fold(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/folds")
        .join(format!("{name}.wasm"));
    std::fs::read(&path).unwrap_or_else(|_| {
        panic!(
            "{} is missing. Run scripts/build-wasm first",
            path.display()
        )
    })
}

pub fn extension_folds(name: &str) -> Vec<u8> {
    let path = std::env::var_os("MOZAIC_BUILT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
            std::path::PathBuf::from,
        )
        .join("extensions")
        .join(name)
        .join("folds.wasm");
    std::fs::read(&path).unwrap_or_else(|_| {
        panic!(
            "{} is missing. Run scripts/build-wasm first",
            path.display()
        )
    })
}

pub fn runs() -> u32 {
    std::env::var("MOZAIC_PROPERTY_RUNS")
        .ok()
        .and_then(|runs| runs.parse().ok())
        .unwrap_or(100)
}

pub struct Subject {
    engine: Engine,
    component: Component,
    package: String,
    version: String,
    folds: Vec<String>,
}

#[derive(Debug, PartialEq)]
enum State {
    Json(Value),
    Bytes(Vec<u8>),
}

fn failed(what: &str, failure: Failure) -> TestCaseError {
    TestCaseError::fail(format!("{what}: {failure:?}"))
}

impl Subject {
    pub fn new(
        wasm: &[u8],
        package: &str,
        version: &str,
        folds: &[String],
    ) -> anyhow::Result<Self> {
        let engine = engine()?;
        let component = Component::new(&engine, wasm)?;
        Ok(Subject {
            engine,
            component,
            package: package.into(),
            version: version.into(),
            folds: folds.to_vec(),
        })
    }

    fn fresh(&self) -> Result<Loaded, TestCaseError> {
        Loaded::new(&self.engine, &self.component, Budgets::default())
            .map_err(|error| TestCaseError::fail(format!("instantiating the fold: {error:#}")))
    }

    fn envelope(&self, seq: u64, stream: &str, type_name: &str, payload: &Value) -> String {
        json!({
            "id": format!("{seq:026}"),
            "seq": seq,
            "ts": 1_700_000_000_000_u64 + seq,
            "stream": stream,
            "source": self.package,
            "causedBy": null,
            "type": type_name,
            "version": self.version,
            "payload": payload,
        })
        .to_string()
    }

    fn apply(
        &self,
        fold: &mut Loaded,
        seq: u64,
        (index, (type_name, payload)): &Event,
    ) -> Result<(), TestCaseError> {
        let stream = stream(*index);
        fold.apply(&stream, &self.envelope(seq, &stream, type_name, payload))
            .map_err(|failure| {
                failed(
                    &format!("event {seq} (`{type_name}` on `{stream}`)"),
                    failure,
                )
            })
    }

    fn apply_all(
        &self,
        fold: &mut Loaded,
        first: u64,
        events: &[Event],
    ) -> Result<(), TestCaseError> {
        (first..)
            .zip(events)
            .try_for_each(|(seq, event)| self.apply(fold, seq, event))
    }

    fn state(fold: &mut Loaded, stream: &str) -> Result<State, TestCaseError> {
        let snapshot = fold
            .snapshot(stream)
            .map_err(|failure| failed(&format!("taking a snapshot of `{stream}`"), failure))?;
        Ok(match serde_json::from_slice(&snapshot) {
            Ok(value) => State::Json(value),
            Err(_) => State::Bytes(snapshot),
        })
    }

    fn states(fold: &mut Loaded) -> Result<Vec<State>, TestCaseError> {
        (0..STREAMS)
            .map(|index| Self::state(fold, &stream(index)))
            .collect()
    }
}

fn check<S: Strategy>(strategy: S, test: impl Fn(S::Value) -> Result<(), TestCaseError>) {
    let mut runner = TestRunner::new(Config {
        cases: runs(),
        failure_persistence: None,
        ..Config::default()
    });
    if let Err(error) = runner.run(&strategy, test) {
        panic!("{error}");
    }
}

fn ask(fold: &mut Loaded, (index, (name, args)): &Event) -> Result<String, Failure> {
    fold.query(&stream(*index), name, &args.to_string())
}

pub fn snapshot_plus_tail_equals_full_replay(
    subject: &Subject,
    facts: impl Strategy<Value = Fact>,
    queries: impl Strategy<Value = Fact>,
) {
    let case = (events(facts, 0..40), any::<Index>(), asked(queries, 1..4));
    check(case, |(events, split, queries)| {
        let split = split.index(events.len() + 1);
        let mut full = subject.fresh()?;
        subject.apply_all(&mut full, 1, &events)?;
        let mut head = subject.fresh()?;
        subject.apply_all(&mut head, 1, &events[..split])?;
        let mut resumed = subject.fresh()?;
        for index in 0..STREAMS {
            let stream = stream(index);
            let snapshot = head
                .snapshot(&stream)
                .map_err(|failure| failed(&format!("taking a snapshot of `{stream}`"), failure))?;
            resumed
                .restore(&stream, &snapshot)
                .map_err(|failure| failed(&format!("restoring `{stream}`"), failure))?;
        }
        subject.apply_all(&mut resumed, 1 + split as u64, &events[split..])?;
        prop_assert_eq!(
            Subject::states(&mut full)?,
            Subject::states(&mut resumed)?,
            "a snapshot at event {} plus the rest should match a full replay",
            split
        );
        for query in &queries {
            prop_assert_eq!(
                ask(&mut full, query),
                ask(&mut resumed, query),
                "the query `{}` after a snapshot at event {} plus the rest should match a full replay",
                query.1.0,
                split
            );
        }
        Ok(())
    });
}

pub fn every_sequence_folds(
    subject: &Subject,
    facts: impl Strategy<Value = Fact>,
    queries: impl Strategy<Value = Fact>,
) {
    check(
        (events(facts, 0..60), asked(queries, 0..4)),
        |(events, queries)| {
            let mut fold = subject.fresh()?;
            subject.apply_all(&mut fold, 1, &events)?;
            for query in &queries {
                ask(&mut fold, query)
                    .map_err(|failure| failed(&format!("the query `{}`", query.1.0), failure))?;
            }
            Subject::states(&mut fold)?;
            Ok(())
        },
    );
}

pub fn each_stream_folds_alone_and_closes_alone(
    subject: &Subject,
    facts: impl Strategy<Value = Fact>,
    queries: impl Strategy<Value = Fact>,
) {
    check(
        (events(facts, 0..40), asked(queries, 0..4)),
        |(events, queries)| {
            let mut shared = subject.fresh()?;
            subject.apply_all(&mut shared, 1, &events)?;
            shared
                .close(&stream(0))
                .map_err(|failure| failed("closing `property:0`", failure))?;
            let mut blank = subject.fresh()?;
            prop_assert_eq!(
                Subject::state(&mut shared, &stream(0))?,
                Subject::state(&mut blank, &stream(0))?,
                "closing `property:0` should forget it"
            );
            for index in 1..STREAMS {
                let mut alone = subject.fresh()?;
                for (seq, event) in (1..).zip(&events).filter(|(_, event)| event.0 == index) {
                    subject.apply(&mut alone, seq, event)?;
                }
                prop_assert_eq!(
                    Subject::state(&mut shared, &stream(index))?,
                    Subject::state(&mut alone, &stream(index))?,
                    "`{}` folded beside other streams should match it folded alone",
                    stream(index)
                );
                for query in queries.iter().filter(|query| query.0 == index) {
                    prop_assert_eq!(ask(&mut shared, query), ask(&mut alone, query));
                }
            }
            Ok(())
        },
    );
}

pub fn old_events_upcast_to_valid_current_ones(
    subject: &Subject,
    old: impl Strategy<Value = OldFact>,
    valid: impl Fn(&str, &Value) -> Result<(), String>,
) {
    check(vec(old, 1..20), |old| {
        let mut fold = subject.fresh()?;
        for (seq, (version, type_name, payload)) in (1..).zip(old) {
            let payload = payload.to_string();
            let what = format!("upcasting `{type_name}` from {version}");
            let upcast = fold
                .upcast(type_name, version, &payload)
                .map_err(|failure| failed(&what, failure))?;
            let again = fold
                .upcast(type_name, version, &payload)
                .map_err(|failure| failed(&what, failure))?;
            prop_assert_eq!(&upcast, &again, "{} should give the same event twice", what);
            let current: Value = serde_json::from_str(&upcast).map_err(|error| {
                TestCaseError::fail(format!("{what} gave invalid JSON: {error}"))
            })?;
            valid(type_name, &current).map_err(|reason| {
                TestCaseError::fail(format!("{what} gave an invalid event: {reason}"))
            })?;
            if subject.folds.iter().any(|folded| folded == type_name) {
                subject.apply(&mut fold, seq, &(0, (type_name, current)))?;
            }
        }
        Ok(())
    });
}
