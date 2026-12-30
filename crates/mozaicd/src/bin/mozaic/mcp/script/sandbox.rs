use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Engine as Wasmtime, ResourceLimiter, Store, Trap};
use wasmtime_wasi::runtime::in_tokio;
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use super::compiled;
use super::config::engine_config;

wasmtime::component::bindgen!({
    path: "../../engines/script.wit",
    world: "engine",
    imports: { default: trappable },
    exports: { default: async },
});

static COMPILED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/quickjs.cwasm"));

const ELEMENT: usize = 16;
const PARTS: usize = 64;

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
    held: usize,
    calls: u32,
    ran: Vec<(String, u32)>,
    stopped: Option<Stopped>,
    out_of_memory: bool,
    started: bool,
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
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(self.holds(desired.saturating_sub(current)))
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(self.holds(desired.saturating_sub(current).saturating_mul(ELEMENT)))
    }

    fn instances(&self) -> usize {
        PARTS
    }

    fn tables(&self) -> usize {
        PARTS
    }

    fn memories(&self) -> usize {
        PARTS
    }
}

impl Guest {
    fn holds(&mut self, more: usize) -> bool {
        let held = self.held.saturating_add(more);
        let fits = held <= self.limits.memory;
        if fits {
            self.held = held;
        }
        self.out_of_memory |= !fits;
        fits
    }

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
        let tools = &mut self.tools;
        let called = tokio::task::block_in_place(|| tools.call(&tool, &arguments, left));
        if called.tool_ran {
            self.count(&tool);
        }
        if Instant::now() >= self.deadline {
            return Err(self.stop(Stopped::TooLong));
        }
        Ok(called.answer)
    }
}

pub struct Code {
    engine: Wasmtime,
    component: Component,
}

const WASI: [&str; 6] = [
    "wasi:cli/",
    "wasi:clocks/",
    "wasi:filesystem/",
    "wasi:io/",
    "wasi:random/",
    "wasi:sockets/",
];
const RANDOM_BYTES: u64 = 1 << 20;
const HANDLES: usize = 1_000;

impl Code {
    pub fn built_in() -> wasmtime::Result<Self> {
        let engine = Wasmtime::new(&engine_config())?;
        let component = unsafe { Component::deserialize(&engine, COMPILED) }?;
        Ok(Self { engine, component })
    }

    pub fn added(wasm: &[u8], cache: &Path) -> Result<Self, String> {
        let engine = Wasmtime::new(&engine_config()).map_err(|error| format!("{error:#}"))?;
        let component = compiled::component(&engine, wasm, cache)?;
        if let Some((name, _)) = component
            .component_type()
            .imports(&engine)
            .find(|(name, _)| !allowed(name))
        {
            return Err(format!(
                "it asks for `{name}`, and a script engine gets only Mozaic's `call`, and WASI with no folders, network or environment"
            ));
        }
        Ok(Self { engine, component })
    }
}

fn allowed(import: &str) -> bool {
    matches!(import, "call" | "failure") || WASI.iter().any(|wasi| import.starts_with(wasi))
}

pub fn run(code: &Code, script: &str, limits: Limits, tools: impl Tools + 'static) -> Ran {
    Sandbox::new(&code.engine, limits, Box::new(tools)).run(&code.component, script)
}

struct Sandbox {
    engine: Wasmtime,
    store: Store<Guest>,
}

impl Sandbox {
    fn new(engine: &Wasmtime, limits: Limits, tools: Box<dyn Tools>) -> Self {
        let mut table = ResourceTable::new();
        table.set_max_capacity(HANDLES);
        let guest = Guest {
            wasi: WasiCtx::builder()
                .allow_tcp(false)
                .allow_udp(false)
                .max_random_size(RANDOM_BYTES)
                .build(),
            table,
            tools,
            limits,
            deadline: Instant::now() + limits.time,
            held: 0,
            calls: 0,
            ran: Vec::new(),
            stopped: None,
            out_of_memory: false,
            started: false,
        };
        let mut store = Store::new(engine, guest);
        store.limiter(|guest| guest);
        store.set_epoch_deadline(1);
        Self {
            engine: engine.clone(),
            store,
        }
    }

    fn run(mut self, component: &Component, script: &str) -> Ran {
        let (finished, waiting) = mpsc::channel::<()>();
        let engine = self.engine.clone();
        let time = self.store.data().limits.time;
        let timer = std::thread::spawn(move || {
            if waiting.recv_timeout(time) == Err(RecvTimeoutError::Timeout) {
                engine.increment_epoch();
            }
        });
        let left = self
            .store
            .data()
            .deadline
            .saturating_duration_since(Instant::now());
        let outcome =
            in_tokio(async { tokio::time::timeout(left, self.evaluate(component, script)).await });
        drop(finished);
        let timer_stopped = timer.join();
        let mut guest = self.store.into_data();
        let outcome = outcome.unwrap_or_else(|_| {
            guest.stopped.get_or_insert(Stopped::TooLong);
            Err(wasmtime::Error::msg("the script was stopped"))
        });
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

    async fn evaluate(
        &mut self,
        component: &Component,
        script: &str,
    ) -> wasmtime::Result<Result<String, Failure>> {
        let mut linker = Linker::<Guest>::new(&self.engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
        Engine::add_to_linker::<_, HasSelf<_>>(&mut linker, |guest| guest)?;
        let engine = Engine::instantiate_async(&mut self.store, component, &linker).await?;
        self.store.data_mut().started = true;
        engine.call_run(&mut self.store, script).await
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
                "the script engine {}: {}",
                if guest.started {
                    "stopped"
                } else {
                    "didn't start"
                },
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
