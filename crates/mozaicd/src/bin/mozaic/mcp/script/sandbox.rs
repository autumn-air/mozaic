use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Engine as Wasmtime, ResourceLimiter, Store, Trap};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use super::config::engine_config;

wasmtime::component::bindgen!({
    path: "../../engines/script.wit",
    world: "engine",
    imports: { default: trappable },
});

static COMPILED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/quickjs.cwasm"));

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub time: Duration,
    pub memory: usize,
    pub calls: u32,
    pub characters: usize,
}

pub const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    memory: 128 << 20,
    calls: 100,
    characters: 25_000,
};

pub struct Called {
    pub answer: Result<String, String>,
    pub tool_ran: bool,
}

pub trait Tools: Send {
    fn call(&mut self, tool: &str, arguments: &str, left: Duration) -> Called;
}

#[derive(Debug)]
pub struct Ran {
    pub returned: Result<String, String>,
    pub tools: Vec<(String, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stopped {
    TooLong,
    TooManyCalls,
}

struct Guest {
    wasi: WasiCtx,
    table: ResourceTable,
    tools: Box<dyn Tools>,
    limits: Limits,
    deadline: Instant,
    calls: u32,
    ran: Vec<(String, u32)>,
    stopped: Option<Stopped>,
    out_of_memory: bool,
}

impl WasiView for Guest {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl ResourceLimiter for Guest {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let fits = desired <= self.limits.memory;
        self.out_of_memory |= !fits;
        Ok(fits)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        _desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(true)
    }
}

impl Guest {
    fn stop(&mut self, why: Stopped) -> wasmtime::Error {
        self.stopped = Some(why);
        wasmtime::Error::msg("the script was stopped")
    }

    fn count(&mut self, tool: &str) {
        match self.ran.iter_mut().find(|(name, _)| name == tool) {
            Some((_, times)) => *times += 1,
            None => self.ran.push((tool.to_owned(), 1)),
        }
    }
}

impl EngineImports for Guest {
    fn call(
        &mut self,
        tool: String,
        arguments: String,
    ) -> wasmtime::Result<Result<String, String>> {
        if self.calls == self.limits.calls {
            return Err(self.stop(Stopped::TooManyCalls));
        }
        self.calls += 1;
        let left = self.deadline.saturating_duration_since(Instant::now());
        let called = self.tools.call(&tool, &arguments, left);
        if called.tool_ran {
            self.count(&tool);
        }
        if Instant::now() >= self.deadline {
            return Err(self.stop(Stopped::TooLong));
        }
        Ok(called.answer)
    }
}

pub fn run(script: &str, limits: Limits, tools: impl Tools + 'static) -> Ran {
    match Sandbox::new(limits, Box::new(tools)) {
        Ok(sandbox) => sandbox.run(script),
        Err(error) => Ran {
            returned: Err(format!("the script engine didn't start: {error:#}")),
            tools: Vec::new(),
        },
    }
}

struct Sandbox {
    engine: Wasmtime,
    store: Store<Guest>,
}

impl Sandbox {
    fn new(limits: Limits, tools: Box<dyn Tools>) -> wasmtime::Result<Self> {
        let engine = Wasmtime::new(&engine_config())?;
        let guest = Guest {
            wasi: WasiCtx::builder().build(),
            table: ResourceTable::new(),
            tools,
            limits,
            deadline: Instant::now() + limits.time,
            calls: 0,
            ran: Vec::new(),
            stopped: None,
            out_of_memory: false,
        };
        let mut store = Store::new(&engine, guest);
        store.limiter(|guest| guest);
        store.set_epoch_deadline(1);
        Ok(Self { engine, store })
    }

    fn run(mut self, script: &str) -> Ran {
        let (finished, waiting) = mpsc::channel::<()>();
        let engine = self.engine.clone();
        let time = self.store.data().limits.time;
        let timer = std::thread::spawn(move || {
            if waiting.recv_timeout(time) == Err(RecvTimeoutError::Timeout) {
                engine.increment_epoch();
            }
        });
        let outcome = self.evaluate(script);
        drop(finished);
        let timer_stopped = timer.join();
        let guest = self.store.into_data();
        let returned = match outcome {
            _ if timer_stopped.is_err() => Err("the script's timer failed".to_owned()),
            Ok(Ok(json)) if guest.stopped.is_none() => Ok(json),
            Ok(Err(_)) | Err(_) if guest.out_of_memory => Err(format!(
                "the script used more than {} MB of memory",
                guest.limits.memory >> 20
            )),
            Ok(Ok(_)) => Err(why_stopped(&guest, None)),
            Ok(Err(failure)) => Err(located(failure)),
            Err(error) => Err(why_stopped(&guest, Some(&error))),
        };
        Ran {
            returned,
            tools: guest.ran,
        }
    }

    fn evaluate(&mut self, script: &str) -> wasmtime::Result<Result<String, Failure>> {
        let component = unsafe { Component::deserialize(&self.engine, COMPILED) }?;
        let mut linker = Linker::<Guest>::new(&self.engine);
        wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
        Engine::add_to_linker::<_, HasSelf<_>>(&mut linker, |guest| guest)?;
        let engine = Engine::instantiate(&mut self.store, &component, &linker)?;
        engine.call_run(&mut self.store, script)
    }
}

fn why_stopped(guest: &Guest, error: Option<&wasmtime::Error>) -> String {
    let too_long = format!(
        "the script ran longer than {} seconds",
        guest.limits.time.as_secs_f64()
    );
    match guest.stopped {
        Some(Stopped::TooManyCalls) => {
            format!("the script made more than {} calls", guest.limits.calls)
        }
        Some(Stopped::TooLong) => too_long,
        None => match error.and_then(|error| error.downcast_ref::<Trap>()) {
            Some(Trap::Interrupt) => too_long,
            Some(Trap::StackOverflow) => "the script ran out of stack".to_owned(),
            _ => format!(
                "the script engine stopped: {}",
                error.map_or_else(String::new, |error| format!("{error:#}"))
            ),
        },
    }
}

fn located(failure: Failure) -> String {
    match failure.line {
        Some(line) => format!("line {line}: {}", failure.message),
        None => failure.message,
    }
}

#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
