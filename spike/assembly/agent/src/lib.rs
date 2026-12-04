use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::util::MatchDispatch;
use agent_client_protocol::v1::schema::{
    ClientCapabilities, InitializeRequest, RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    SelectedPermissionOutcome, SessionNotification,
};
use agent_client_protocol::v1::{SessionMessage, SessionSetup};
use agent_client_protocol::{Client, Lines};
use futures::task::noop_waker;

wit_bindgen::generate!({ world: "agent", path: "../wit/agent.wit" });

use mozaic::agent::host;

struct Extension;

impl Guest for Extension {
    fn run(cwd: String) -> Result<(), String> {
        block_on_host(drive(cwd)).map_err(|error| error.to_string())
    }
}

export!(Extension);

fn block_on_host<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let waker = noop_waker();
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
        host::wait(20);
    }
}

fn transport() -> Lines<impl futures::Sink<String, Error = std::io::Error>, impl futures::Stream<Item = std::io::Result<String>>> {
    let incoming = futures::stream::poll_fn(|_| match host::try_read_line() {
        Some(line) => Poll::Ready(Some(Ok(line))),
        None if host::closed() => Poll::Ready(None),
        None => Poll::Pending,
    });
    let outgoing = futures::sink::unfold((), |(), line: String| async move {
        host::write_line(&line);
        Ok::<_, std::io::Error>(())
    });
    Lines::new(Box::pin(outgoing), incoming)
}

fn next_prompt() -> impl Future<Output = Option<String>> {
    futures::future::poll_fn(|_| match host::next_prompt() {
        Some(prompt) => Poll::Ready(Some(prompt)),
        None if host::closed() => Poll::Ready(None),
        None => Poll::Pending,
    })
}

fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn capabilities() -> ClientCapabilities {
    let meta = serde_json::json!({ "terminal_output": true });
    ClientCapabilities::new().meta(meta.as_object().cloned())
}

async fn drive(cwd: String) -> agent_client_protocol::Result<()> {
    Client
        .v1()
        .name("mozaic")
        .connect_with(transport(), async |cx| {
            let init = cx.send_request(InitializeRequest::new(ProtocolVersion::V1).client_capabilities(capabilities())).block_task().await?;
            host::emit("initialized", &json(&init));
            cx.build_session(&cwd)
                .block_task()
                .run_until(async |SessionSetup { mut session, response, .. }| {
                    host::emit("session", &json(&response));
                    while let Some(prompt) = next_prompt().await {
                        session.send_prompt(&prompt)?;
                        loop {
                            match session.read_update().await? {
                                SessionMessage::Message(dispatch) => {
                                    MatchDispatch::new(dispatch.into_raw())
                                        .if_notification(async |notification: SessionNotification| {
                                            host::emit("update", &json(&notification.update));
                                            Ok(())
                                        })
                                        .await
                                        .if_request(async |request: RequestPermissionRequest, responder| {
                                            let option_id = host::request_permission(&json(&request));
                                            let outcome = if option_id.is_empty() {
                                                RequestPermissionOutcome::Cancelled
                                            } else {
                                                RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(option_id))
                                            };
                                            responder.respond(RequestPermissionResponse::new(outcome))
                                        })
                                        .await
                                        .otherwise_ignore()?;
                                }
                                SessionMessage::PromptResponse(Ok(response)) => {
                                    host::emit("turn-finished", &json(&response));
                                    break;
                                }
                                SessionMessage::PromptResponse(Err(error)) => {
                                    host::emit("turn-failed", &serde_json::json!({ "error": error.to_string() }).to_string());
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                    Ok(())
                })
                .await
        })
        .await
}
