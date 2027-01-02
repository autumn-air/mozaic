use wasmtime::{Config, Engine};

mod cache;
mod current;
mod host;
mod loaded;
mod processes;
mod reactors;
mod service;
mod watching;

pub use cache::{Cache, Installed, Misfit};
pub use current::CurrentEvent;
pub use host::{
    Clock, FoldFailed, FoldWarning, Host, Notice, Settings, Spec, SystemClock, Unanswered,
};
pub use loaded::{Budgets, Failure, Loaded, Origin, Origins};
pub use processes::{
    Launch, ProcessEvent, ProcessOutput, Processes, RunningProcess, SystemProcesses, Tagged,
};
pub use reactors::{
    AnswerCore, Asked, Check, Claim, CorePackage, Emitted, Outlets, PutContent, ReactorHost,
    ReactorNotice, ReactorSpec, ReadContent, ReadSettings, Role, SaveSettings, SendLive,
    SendNotify, ShowPanel, WantedPanel, failed_reply, stderr_log,
};
pub use service::{FoldHost, FoldReader};

pub fn engine() -> anyhow::Result<Engine> {
    let mut config = Config::new();
    config.consume_fuel(true);
    config.cranelift_nan_canonicalization(true);
    config.relaxed_simd_deterministic(true);
    Ok(Engine::new(&config)?)
}
