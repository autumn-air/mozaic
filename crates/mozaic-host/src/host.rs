use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use mozaic_log::{Log, Reader, Snapshot, StoredRow};
use wasmtime::Engine;

use crate::{Budgets, Cache, CurrentEvent, Failure, Installed, Loaded};

pub trait Clock {
    fn now(&self) -> Duration;
}

pub struct SystemClock(Instant);

impl Default for SystemClock {
    fn default() -> Self {
        SystemClock(Instant::now())
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub package: String,
    pub version: String,
    pub folds: Vec<String>,
    pub installed: Installed,
    pub budgets: Budgets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub snapshot_every: u64,
    pub idle: Duration,
    pub recent: Duration,
    pub global_memory: usize,
    pub page: usize,
    pub compact_percent: usize,
    pub compact_every: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            snapshot_every: 500,
            idle: Duration::from_secs(5 * 60),
            recent: Duration::from_secs(60),
            global_memory: 512 << 20,
            page: 500,
            compact_percent: 75,
            compact_every: Duration::from_secs(60),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldFailed {
    pub fold: String,
    pub stream: String,
    pub seq: u64,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldWarning {
    pub fold: String,
    pub stream: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Failed(FoldFailed),
    Warning(FoldWarning),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unanswered {
    Stopped(FoldFailed),
    Failed(String),
}

pub struct Host<C> {
    engine: Engine,
    cache: Cache,
    log: Arc<Log>,
    reader: Reader,
    clock: C,
    settings: Settings,
    folds: BTreeMap<String, Fold>,
    seen: u64,
    notices: Vec<Notice>,
}

struct Env<'a> {
    engine: &'a Engine,
    cache: &'a Cache,
    reader: &'a Reader,
    settings: Settings,
    now: Duration,
}

struct Fold {
    spec: Spec,
    live: Option<Live>,
    failed: HashMap<String, FoldFailed>,
    last_read: Duration,
    compacted: Option<Duration>,
    warned: bool,
    failed_queries: HashMap<(String, String, String), (u64, String)>,
}

struct Live {
    instance: Loaded,
    streams: HashMap<String, Stream>,
    held: usize,
    compactable: bool,
}

struct Stream {
    seq: u64,
    unsnapshotted: u64,
    last_read: Duration,
}

#[derive(Default)]
struct Outcome {
    snapshots: Vec<Snapshot>,
    failures: Vec<FoldFailed>,
    warnings: Vec<FoldWarning>,
}

pub(crate) fn package_of(type_name: &str) -> &str {
    type_name.split('/').next().unwrap_or(type_name)
}

impl<C: Clock> Host<C> {
    pub fn new(
        engine: Engine,
        cache: Cache,
        log: Arc<Log>,
        clock: C,
        settings: Settings,
    ) -> anyhow::Result<Self> {
        let reader = log.reader()?;
        let seen = log.committed();
        Ok(Host {
            engine,
            cache,
            log,
            reader,
            clock,
            settings,
            folds: BTreeMap::new(),
            seen,
            notices: Vec::new(),
        })
    }

    pub fn install(&mut self, spec: Spec) {
        if self
            .folds
            .get(&spec.package)
            .is_some_and(|fold| fold.spec == spec)
        {
            return;
        }
        self.folds.insert(
            spec.package.clone(),
            Fold {
                spec,
                live: None,
                failed: HashMap::new(),
                last_read: Duration::ZERO,
                compacted: None,
                warned: false,
                failed_queries: HashMap::new(),
            },
        );
    }

    pub fn read_current(&mut self, row: StoredRow) -> anyhow::Result<Result<CurrentEvent, String>> {
        let (env, folds) = self.split();
        match folds.get_mut(package_of(&row.type_name)) {
            None => Ok(Err(format!(
                "no folds.wasm is installed for `{}`, so its events can't be upcast",
                package_of(&row.type_name)
            ))),
            Some(fold) => {
                let current = fold.current(&env, row)?;
                if current.as_ref().is_err_and(Failure::poisons) {
                    fold.live = None;
                }
                Ok(current.map_err(Failure::into_reason))
            }
        }
    }

    pub fn pull(&mut self) -> anyhow::Result<()> {
        let committed = self.log.committed();
        if committed <= self.seen {
            return Ok(());
        }
        let types: Vec<String> = self
            .folds
            .values()
            .filter(|fold| {
                fold.live
                    .as_ref()
                    .is_some_and(|live| !live.streams.is_empty())
            })
            .flat_map(|fold| fold.spec.folds.iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut seen = self.seen;
        let mut outcome = Outcome::default();
        let (env, folds) = self.split();
        loop {
            #[expect(
                clippy::disallowed_methods,
                reason = "pulling reads raw rows, and each one is upcast before it's folded"
            )]
            let rows = env.reader.since(seen, &types, env.settings.page)?;
            let Some(last) = rows.last().map(|row| row.seq) else {
                break;
            };
            for row in rows {
                for fold in folds
                    .values_mut()
                    .filter(|fold| fold.spec.folds.contains(&row.type_name))
                {
                    fold.deliver(&env, row.clone(), &mut outcome)?;
                }
            }
            seen = last;
        }
        for fold in folds.values_mut() {
            fold.compact(&env, &mut outcome)?;
        }
        self.seen = seen.max(committed);
        self.finish(outcome)
    }

    pub fn query(
        &mut self,
        package: &str,
        stream: &str,
        name: &str,
        args: &str,
    ) -> anyhow::Result<Result<String, Unanswered>> {
        let (env, folds) = self.split();
        let fold = folds
            .get_mut(package)
            .with_context(|| format!("no fold is installed for `{package}`"))?;
        if let Some(failed) = fold.failed.get(stream) {
            return Ok(Err(Unanswered::Stopped(failed.clone())));
        }
        let mut outcome = Outcome::default();
        let answer = match fold.load_stream(&env, stream, &mut outcome)? {
            Err(failed) => Err(Unanswered::Stopped(failed)),
            Ok(()) => fold.answer(&env, stream, name, args, &mut outcome)?,
        };
        fold.compact(&env, &mut outcome)?;
        self.finish(outcome)?;
        Ok(answer)
    }

    pub fn tick(&mut self) -> anyhow::Result<()> {
        let mut outcome = Outcome::default();
        let (env, folds) = self.split();
        for fold in folds.values_mut() {
            fold.unload_idle(&env, &mut outcome)?;
        }
        let mut total: usize = folds.values().map(Fold::used).sum();
        let mut coldest: Vec<(Duration, String)> = folds
            .iter()
            .filter(|(_, fold)| {
                fold.live.is_some() && fold.last_read + env.settings.recent <= env.now
            })
            .map(|(package, fold)| (fold.last_read, package.clone()))
            .collect();
        coldest.sort();
        for (_, package) in coldest {
            if total <= env.settings.global_memory {
                break;
            }
            if let Some(fold) = folds.get_mut(&package) {
                total -= fold.used();
                fold.unload(&env, &mut outcome)?;
            }
        }
        self.finish(outcome)
    }

    pub fn shutdown(&mut self) -> anyhow::Result<()> {
        let mut outcome = Outcome::default();
        let (env, folds) = self.split();
        for fold in folds.values_mut() {
            fold.unload(&env, &mut outcome)?;
        }
        self.finish(outcome)
    }

    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    pub fn memory(&self) -> usize {
        self.folds.values().map(Fold::used).sum()
    }

    pub fn loaded(&self, package: &str) -> Vec<String> {
        let mut streams: Vec<String> = self
            .folds
            .get(package)
            .and_then(|fold| fold.live.as_ref())
            .map(|live| live.streams.keys().cloned().collect())
            .unwrap_or_default();
        streams.sort();
        streams
    }

    fn split(&mut self) -> (Env<'_>, &mut BTreeMap<String, Fold>) {
        let env = Env {
            engine: &self.engine,
            cache: &self.cache,
            reader: &self.reader,
            settings: self.settings,
            now: self.clock.now(),
        };
        (env, &mut self.folds)
    }

    fn finish(&mut self, outcome: Outcome) -> anyhow::Result<()> {
        self.notices
            .extend(outcome.failures.into_iter().map(Notice::Failed));
        self.notices
            .extend(outcome.warnings.into_iter().map(Notice::Warning));
        self.log.save_snapshots(outcome.snapshots).wait()
    }
}

impl Failure {
    fn into_reason(self) -> String {
        match self {
            Failure::Refused(reason) | Failure::Trapped(reason) | Failure::OverMemory(reason) => {
                reason
            }
        }
    }
}

impl Fold {
    fn instance(&mut self, env: &Env) -> anyhow::Result<&mut Live> {
        if self.live.is_none() {
            let component = env.cache.load(&self.spec.installed)?;
            let instance = Loaded::new(env.engine, &component, self.spec.budgets)?;
            self.live = Some(Live {
                instance,
                streams: HashMap::new(),
                held: 0,
                compactable: true,
            });
        }
        self.live.as_mut().context("the fold was just loaded")
    }

    fn used(&self) -> usize {
        self.live
            .as_ref()
            .map_or(0, |live| live.instance.memory() + self.spec.installed.code)
    }

    fn alone(&self) -> bool {
        self.live.as_ref().is_none_or(|live| live.held <= 1)
    }

    fn mark(&self, env: &Env) -> usize {
        self.spec.budgets.memory / 100 * env.settings.compact_percent
    }

    fn current(
        &mut self,
        env: &Env,
        mut row: StoredRow,
    ) -> anyhow::Result<Result<CurrentEvent, Failure>> {
        if row.version != self.spec.version {
            let upcast =
                self.instance(env)?
                    .instance
                    .upcast(&row.type_name, &row.version, &row.payload);
            match upcast {
                Ok(payload) => {
                    row.payload = payload;
                    row.version = self.spec.version.clone();
                }
                Err(failure) => return Ok(Err(failure)),
            }
        }
        Ok(Ok(CurrentEvent::new(row)?))
    }

    fn load_stream(
        &mut self,
        env: &Env,
        stream: &str,
        outcome: &mut Outcome,
    ) -> anyhow::Result<Result<(), FoldFailed>> {
        if self
            .live
            .as_ref()
            .is_some_and(|live| live.streams.contains_key(stream))
        {
            return Ok(Ok(()));
        }
        let caught_up = match self.catch_up(env, stream) {
            Ok(caught_up) => caught_up,
            Err(error) => {
                self.forget(stream);
                return Err(error);
            }
        };
        let (seq, unsnapshotted) = match caught_up {
            Ok(caught_up) => caught_up,
            Err((_, Failure::OverMemory(_))) if !self.alone() => {
                self.live = None;
                return self.load_stream(env, stream, outcome);
            }
            Err((at, failure)) => return Ok(Err(self.fail(stream, at, failure, outcome))),
        };
        let alone = self.alone();
        let mark = self.mark(env);
        let live = self.instance(env)?;
        live.streams.insert(
            stream.to_owned(),
            Stream {
                seq,
                unsnapshotted,
                last_read: env.now,
            },
        );
        let memory = live.instance.memory();
        if alone && memory > mark {
            live.compactable = false;
            outcome.warnings.push(FoldWarning {
                fold: self.spec.package.clone(),
                stream: Some(stream.to_owned()),
                reason: format!(
                    "loading it alone put the fold at {} MB, past its compaction mark of {} MB, so the fold won't be compacted",
                    memory >> 20,
                    mark >> 20
                ),
            });
        }
        if unsnapshotted >= env.settings.snapshot_every {
            self.snapshot(env, stream, outcome)?;
        }
        Ok(self.failed.get(stream).cloned().map_or(Ok(()), Err))
    }

    fn catch_up(
        &mut self,
        env: &Env,
        stream: &str,
    ) -> anyhow::Result<Result<(u64, u64), (u64, Failure)>> {
        self.instance(env)?.held += 1;
        let snapshot =
            env.reader
                .snapshot(stream, &self.spec.package, &self.spec.installed.hash)?;
        let mut seq = 0;
        if let Some(snapshot) = snapshot {
            match self
                .instance(env)?
                .instance
                .restore(stream, &snapshot.state)
            {
                Ok(()) => seq = snapshot.seq,
                Err(failure @ Failure::OverMemory(_)) => return Ok(Err((snapshot.seq, failure))),
                Err(Failure::Refused(_)) => {}
                Err(_) => {
                    self.live = None;
                    self.instance(env)?.held += 1;
                }
            }
        }
        let mut unsnapshotted = 0;
        loop {
            #[expect(
                clippy::disallowed_methods,
                reason = "catching up reads raw rows, and each one is upcast before it's folded"
            )]
            let rows = env
                .reader
                .after_types(stream, seq, &self.spec.folds, env.settings.page)?;
            if rows.is_empty() {
                break;
            }
            for row in rows {
                let at = row.seq;
                if let Err(failure) = self.fold_row(env, row)? {
                    return Ok(Err((at, failure)));
                }
                seq = at;
                unsnapshotted += 1;
            }
        }
        Ok(Ok((seq, unsnapshotted)))
    }

    fn answer(
        &mut self,
        env: &Env,
        stream: &str,
        name: &str,
        args: &str,
        outcome: &mut Outcome,
    ) -> anyhow::Result<Result<String, Unanswered>> {
        self.last_read = env.now;
        let Some(live) = self.live.as_mut() else {
            return Ok(Err(Unanswered::Failed("the fold isn't loaded".into())));
        };
        let seq = live.streams.get_mut(stream).map(|entry| {
            entry.last_read = env.now;
            entry.seq
        });
        let key = (stream.to_owned(), name.to_owned(), args.to_owned());
        if let Some((at, reason)) = self.failed_queries.get(&key)
            && seq == Some(*at)
        {
            return Ok(Err(Unanswered::Failed(reason.clone())));
        }
        match live.instance.query(stream, name, args) {
            Ok(answer) => Ok(Ok(answer)),
            Err(Failure::Refused(reason)) => Ok(Err(Unanswered::Failed(reason))),
            Err(Failure::OverMemory(_)) if !self.alone() => {
                self.live = None;
                match self.load_stream(env, stream, outcome)? {
                    Err(failed) => Ok(Err(Unanswered::Stopped(failed))),
                    Ok(()) => self.answer(env, stream, name, args, outcome),
                }
            }
            Err(failure) => {
                self.live = None;
                let reason = failure.into_reason();
                if let Some(seq) = seq {
                    self.failed_queries
                        .retain(|(failed, ..), (at, _)| failed != stream || *at == seq);
                    self.failed_queries.insert(key, (seq, reason.clone()));
                }
                Ok(Err(Unanswered::Failed(reason)))
            }
        }
    }

    fn fold_row(&mut self, env: &Env, row: StoredRow) -> anyhow::Result<Result<(), Failure>> {
        let event = match self.current(env, row)? {
            Ok(event) => event,
            Err(failure) => return Ok(Err(failure)),
        };
        Ok(self
            .instance(env)?
            .instance
            .apply(event.stream(), event.envelope()))
    }

    fn deliver(&mut self, env: &Env, row: StoredRow, outcome: &mut Outcome) -> anyhow::Result<()> {
        let (stream, at) = (row.stream.clone(), row.seq);
        let behind = self
            .live
            .as_ref()
            .and_then(|live| live.streams.get(&stream))
            .is_some_and(|entry| entry.seq < at);
        if !behind {
            return Ok(());
        }
        match self.fold_row(env, row)? {
            Ok(()) => {}
            Err(Failure::OverMemory(_)) if !self.alone() => {
                self.live = None;
                drop(self.load_stream(env, &stream, outcome)?);
                return Ok(());
            }
            Err(failure) => {
                self.fail(&stream, at, failure, outcome);
                return Ok(());
            }
        }
        let due = self
            .live
            .as_mut()
            .and_then(|live| live.streams.get_mut(&stream))
            .is_some_and(|entry| {
                entry.seq = at;
                entry.unsnapshotted += 1;
                entry.unsnapshotted >= env.settings.snapshot_every
            });
        if due {
            self.snapshot(env, &stream, outcome)?;
        }
        Ok(())
    }

    fn snapshot(&mut self, env: &Env, stream: &str, outcome: &mut Outcome) -> anyhow::Result<()> {
        let Some(live) = self.live.as_mut() else {
            return Ok(());
        };
        let Some(entry) = live.streams.get_mut(stream) else {
            return Ok(());
        };
        if entry.unsnapshotted == 0 {
            return Ok(());
        }
        let seq = entry.seq;
        match live.instance.snapshot(stream) {
            Ok(state) => {
                entry.unsnapshotted = 0;
                outcome.snapshots.push(Snapshot {
                    stream: stream.to_owned(),
                    fold: self.spec.package.clone(),
                    fold_hash: self.spec.installed.hash.clone(),
                    seq,
                    state,
                });
            }
            Err(Failure::OverMemory(_)) if !self.alone() => {
                self.live = None;
                if self.load_stream(env, stream, outcome)?.is_ok() {
                    self.snapshot(env, stream, outcome)?;
                }
            }
            Err(failure) => {
                self.fail(stream, seq, failure, outcome);
            }
        }
        Ok(())
    }

    fn compact(&mut self, env: &Env, outcome: &mut Outcome) -> anyhow::Result<()> {
        let mark = self.mark(env);
        let Some(live) = self.live.as_ref() else {
            return Ok(());
        };
        if !live.compactable || live.instance.memory() <= mark {
            return Ok(());
        }
        if self
            .compacted
            .is_some_and(|at| env.now < at + env.settings.compact_every)
        {
            if !self.warned {
                self.warned = true;
                outcome.warnings.push(FoldWarning {
                    fold: self.spec.package.clone(),
                    stream: None,
                    reason: format!(
                        "the fold passed its compaction mark of {} MB again within {} s of compacting: the streams being read need a bigger memory budget",
                        mark >> 20,
                        env.settings.compact_every.as_secs()
                    ),
                });
            }
            return Ok(());
        }
        let streams: Vec<String> = live.streams.keys().cloned().collect();
        for stream in streams {
            self.snapshot(env, &stream, outcome)?;
        }
        self.live = None;
        self.compacted = Some(env.now);
        self.warned = false;
        Ok(())
    }

    fn unload_idle(&mut self, env: &Env, outcome: &mut Outcome) -> anyhow::Result<()> {
        let Some(live) = self.live.as_ref() else {
            return Ok(());
        };
        let idle: Vec<String> = live
            .streams
            .iter()
            .filter(|(_, entry)| entry.last_read + env.settings.idle <= env.now)
            .map(|(stream, _)| stream.clone())
            .collect();
        for stream in idle {
            self.snapshot(env, &stream, outcome)?;
            self.forget(&stream);
        }
        if self
            .live
            .as_ref()
            .is_some_and(|live| live.streams.is_empty())
        {
            self.live = None;
        }
        Ok(())
    }

    fn unload(&mut self, env: &Env, outcome: &mut Outcome) -> anyhow::Result<()> {
        let streams: Vec<String> = self
            .live
            .as_ref()
            .map(|live| live.streams.keys().cloned().collect())
            .unwrap_or_default();
        for stream in streams {
            self.snapshot(env, &stream, outcome)?;
        }
        self.live = None;
        Ok(())
    }

    fn fail(
        &mut self,
        stream: &str,
        seq: u64,
        failure: Failure,
        outcome: &mut Outcome,
    ) -> FoldFailed {
        let poisoned = failure.poisons();
        let failed = FoldFailed {
            fold: self.spec.package.clone(),
            stream: stream.to_owned(),
            seq,
            reason: failure.into_reason(),
        };
        self.failed.insert(stream.to_owned(), failed.clone());
        outcome.failures.push(failed.clone());
        if poisoned {
            self.live = None;
        } else {
            self.forget(stream);
        }
        failed
    }

    fn forget(&mut self, stream: &str) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        live.streams.remove(stream);
        if live.instance.close(stream).is_err() {
            self.live = None;
        }
    }
}
