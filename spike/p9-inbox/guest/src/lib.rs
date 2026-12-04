use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::future::Future;
use std::pin::pin;
use std::task::{Poll, Waker};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::util::MatchDispatch;
use agent_client_protocol::v1::schema::{
    CancelNotification, ClientCapabilities, InitializeRequest, RequestPermissionRequest, SessionNotification,
};
use agent_client_protocol::v1::{SessionMessage, SessionSetup};
use agent_client_protocol::{Client, Lines};
use futures::executor::LocalPool;
use futures::future::Either;
use futures::task::LocalSpawnExt;
use serde::Deserialize;

wit_bindgen::generate!({ world: "reactor", path: "../wit" });

use mozaic::p9::host;

#[derive(Default)]
struct Inbox {
    events: VecDeque<(String, String)>,
    lines: VecDeque<String>,
    partial: Vec<u8>,
    closed: bool,
    waiting: Vec<Waker>,
}

impl Inbox {
    fn deliver(&mut self, message: Message) {
        match message {
            Message::Event(event) => self.events.push_back(event),
            Message::Output((_, bytes)) => {
                self.partial.extend(bytes);
                while let Some(end) = self.partial.iter().position(|byte| *byte == b'\n') {
                    let line: Vec<u8> = self.partial.drain(..=end).collect();
                    self.lines.push_back(String::from_utf8_lossy(&line[..end]).into_owned());
                }
            }
            Message::Exited(_) => self.closed = true,
        }
        for waker in self.waiting.drain(..) {
            waker.wake();
        }
    }
}

type Shared = Arc<Mutex<Inbox>>;

fn locked(inbox: &Shared) -> MutexGuard<'_, Inbox> {
    inbox.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Reactor {
    pool: LocalPool,
    inbox: Shared,
}

impl Reactor {
    fn start() -> Self {
        let pool = LocalPool::new();
        let inbox = Shared::default();
        let task = main(Arc::clone(&inbox));
        if pool.spawner().spawn_local(task).is_err() {
            host::emit("failed", "the reactor's task couldn't start");
        }
        Reactor { pool, inbox }
    }
}

thread_local! {
    static REACTOR: RefCell<Option<Reactor>> = const { RefCell::new(None) };
}

struct Probe;

impl Guest for Probe {
    fn handle(message: Message) {
        REACTOR.with_borrow_mut(|reactor| {
            let reactor = reactor.get_or_insert_with(Reactor::start);
            locked(&reactor.inbox).deliver(message);
            reactor.pool.run_until_stalled();
        });
    }
}

export!(Probe);

fn next_event(inbox: Shared) -> impl Future<Output = (String, String)> {
    futures::future::poll_fn(move |cx| {
        let mut inbox = locked(&inbox);
        match inbox.events.pop_front() {
            Some(event) => Poll::Ready(event),
            None => {
                inbox.waiting.push(cx.waker().clone());
                Poll::Pending
            }
        }
    })
}

fn transport(
    inbox: Shared,
    process: u32,
) -> Lines<impl futures::Sink<String, Error = std::io::Error>, impl futures::Stream<Item = std::io::Result<String>>> {
    let incoming = futures::stream::poll_fn(move |cx| {
        let mut inbox = locked(&inbox);
        if let Some(line) = inbox.lines.pop_front() {
            return Poll::Ready(Some(Ok(line)));
        }
        if inbox.closed {
            return Poll::Ready(None);
        }
        inbox.waiting.push(cx.waker().clone());
        Poll::Pending
    });
    let outgoing = futures::sink::unfold((), move |(), line: String| async move {
        let mut bytes = line.into_bytes();
        bytes.push(b'\n');
        host::write(process, &bytes);
        Ok::<_, std::io::Error>(())
    });
    Lines::new(Box::pin(outgoing), incoming)
}

fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

#[derive(Deserialize)]
struct Start {
    program: String,
    args: Vec<String>,
    cwd: String,
}

async fn main(inbox: Shared) {
    let (kind, payload) = next_event(Arc::clone(&inbox)).await;
    let start: Start = match serde_json::from_str(&payload) {
        Ok(start) if kind == "start" => start,
        _ => return host::emit("failed", "the first message has to be a start event"),
    };
    let process = host::spawn(&host::Command {
        program: start.program,
        args: start.args,
        cwd: start.cwd.clone(),
    });
    if let Err(error) = converse(inbox, process, start.cwd).await {
        host::emit("failed", &error.to_string());
    }
}

async fn converse(inbox: Shared, process: u32, cwd: String) -> agent_client_protocol::Result<()> {
    let capabilities = ClientCapabilities::new().meta(serde_json::json!({ "terminal_output": true }).as_object().cloned());
    Client
        .v1()
        .name("mozaic-p9")
        .connect_with(transport(Arc::clone(&inbox), process), async |cx| {
            cx.send_request(InitializeRequest::new(ProtocolVersion::V1).client_capabilities(capabilities))
                .block_task()
                .await?;
            host::emit("initialized", "");
            cx.build_session(&cwd)
                .block_task()
                .run_until(async |SessionSetup { mut session, response, .. }| {
                    host::emit("session-ready", &json(&response.session_id));
                    let session_id = session.session_id().clone();
                    loop {
                        let (kind, payload) = next_event(Arc::clone(&inbox)).await;
                        match kind.as_str() {
                            "prompt" => {
                                session.send_prompt(&payload)?;
                                loop {
                                    let update = pin!(session.read_update());
                                    let event = pin!(next_event(Arc::clone(&inbox)));
                                    match futures::future::select(update, event).await {
                                        Either::Left((update, _)) => match update? {
                                            SessionMessage::PromptResponse(response) => {
                                                host::emit("turn-finished", &json(&response?));
                                                break;
                                            }
                                            SessionMessage::Message(dispatch) => {
                                                MatchDispatch::new(dispatch.into_raw())
                                                    .if_notification(async |notification: SessionNotification| {
                                                        host::emit("update", &json(&notification.update));
                                                        Ok(())
                                                    })
                                                    .await
                                                    .if_request(async |request: RequestPermissionRequest, _responder| {
                                                        host::emit("permission-asked", &json(&request));
                                                        Ok::<(), agent_client_protocol::Error>(())
                                                    })
                                                    .await
                                                    .otherwise(async |other| {
                                                        host::emit("unhandled", &format!("{other:?}"));
                                                        Ok(())
                                                    })
                                                    .await?;
                                            }
                                            _ => {}
                                        },
                                        Either::Right(((kind, _), _)) if kind == "cancel" => {
                                            cx.send_notification(CancelNotification::new(session_id.clone()))?;
                                            host::emit("cancel-sent", "");
                                        }
                                        Either::Right(_) => {}
                                    }
                                }
                            }
                            "stop" => return Ok(()),
                            _ => {}
                        }
                    }
                })
                .await
        })
        .await
}
