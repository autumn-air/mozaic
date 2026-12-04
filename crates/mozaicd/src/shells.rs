use std::sync::Arc;

use anyhow::anyhow;
use mozaic_host::{AnswerCore, Asked, Check, CorePackage};
use mozaic_pty::{End, Open, Restart, StopProcess, Write};
use mozaic_reply::Answer;
use mozaic_wit_json::{Request, WitResult};
use mozaic_witgen::{Catalog, WitPackage};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::mpsc;

use crate::server::State;
use crate::{extensions, input, terminals};

pub const PTY: &str = "mozaic:pty";
const WIT: &str = include_str!("../../../wit/pty.wit");
const COMMON: &str = include_str!("../../../wit/common.wit");

pub type Asking = mpsc::UnboundedReceiver<(Asked, Answer<Value>)>;

pub fn package() -> anyhow::Result<(CorePackage, Asking)> {
    let wit = WitPackage::parse(&[COMMON, WIT])?;
    let catalog = Arc::new(Catalog::new(&wit.resolve, wit.package)?);
    let version = catalog.version().to_owned();
    let check: Check = Arc::new(move |role, type_name, payload| {
        extensions::check(&catalog, PTY, role, type_name, payload)
    });
    let (asking, asked) = mpsc::unbounded_channel();
    let answer: AnswerCore = Arc::new(move |request| {
        let (answer, reply) = mozaic_reply::channel("the daemon's shells");
        if let Err(mpsc::error::SendError((_, answer))) = asking.send((request, answer)) {
            answer.send(Err(anyhow!("the daemon stopped answering shell requests")));
        }
        reply
    });
    Ok((
        CorePackage {
            version,
            check,
            answer,
        },
        asked,
    ))
}

pub async fn answer(state: Arc<State>, mut asked: Asking) {
    while let Some((request, answer)) = asked.recv().await {
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            let done = WitResult::from(handle(&state, request).await);
            answer.send(serde_json::to_value(done).map_err(anyhow::Error::from));
        });
    }
}

fn read<R: DeserializeOwned>(payload: Value) -> Result<R, String> {
    serde_json::from_value(payload).map_err(|error| error.to_string())
}

async fn handle(state: &Arc<State>, request: Asked) -> Result<(), String> {
    let stream = request.stream.as_str();
    let running = state.terminals.lock().await.get(stream).cloned();
    match request.type_name.as_str() {
        Open::TYPE => {
            let open: Open = read(request.payload)?;
            terminals::open(state, stream, (open.columns, open.rows), open.cwd)
                .await
                .map_err(|error| format!("opening a terminal: {error:#}"))
        }
        Write::TYPE => {
            let write: Write = read(request.payload)?;
            let terminal = running.ok_or_else(|| format!("no terminal is open on `{stream}`"))?;
            terminal.write(input::text(&write.text, write.paste, terminal.mode()));
            Ok(())
        }
        Restart::TYPE => {
            let restart: Restart = read(request.payload)?;
            terminals::restart(state, stream, restart.rebuild).await
        }
        End::TYPE => {
            if let Some(terminal) = running {
                terminal.end();
            }
            Ok(())
        }
        StopProcess::TYPE => {
            let stopping: StopProcess = read(request.payload)?;
            terminals::stop_process(state, stream, stopping.pid).await
        }
        other => Err(format!("{PTY} has no request `{other}`")),
    }
}
