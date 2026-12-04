use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::util::MatchDispatch;
use agent_client_protocol::v1::schema::{
    ClientCapabilities, InitializeRequest, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome, SessionNotification, SetSessionModeRequest,
};
use agent_client_protocol::v1::{SessionMessage, SessionSetup};
use agent_client_protocol::{Client, Lines};
use futures::task::noop_waker;

wit_bindgen::generate!({ world: "probe", path: "../wit" });

use mozaic::p2::{agent_process, bus};

struct Probe;

impl Guest for Probe {
    fn run(prompt: String, cwd: String) -> Result<String, String> {
        block_on_host(drive(prompt, cwd)).map_err(|error| error.to_string())
    }
}

export!(Probe);

fn block_on_host<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let waker = noop_waker();
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
        agent_process::wait_for_input(20);
    }
}

fn transport() -> Lines<impl futures::Sink<String, Error = std::io::Error>, impl futures::Stream<Item = std::io::Result<String>>> {
    let incoming = futures::stream::poll_fn(|_| match agent_process::try_read_line() {
        Some(line) => Poll::Ready(Some(Ok(line))),
        None if agent_process::closed() => Poll::Ready(None),
        None => Poll::Pending,
    });
    let outgoing = futures::sink::unfold((), |(), line: String| async move {
        agent_process::write_line(&line);
        Ok::<_, std::io::Error>(())
    });
    Lines::new(Box::pin(outgoing), incoming)
}

fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn capabilities() -> ClientCapabilities {
    let meta = serde_json::json!({ "terminal_output": true });
    ClientCapabilities::new().meta(meta.as_object().cloned())
}

async fn drive(prompt: String, cwd: String) -> agent_client_protocol::Result<String> {
    Client
        .v1()
        .name("mozaic-p2")
        .connect_with(transport(), async |cx| {
            let init = cx
                .send_request(InitializeRequest::new(ProtocolVersion::V1).client_capabilities(capabilities()))
                .block_task()
                .await?;
            bus::emit("initialize", &json(&init));

            cx.build_session(&cwd)
                .block_task()
                .run_until(async |SessionSetup { mut session, response, .. }| {
                    bus::emit("session/new", &json(&response));
                    if response.modes.as_ref().is_some_and(|m| m.available_modes.iter().any(|mode| mode.id.0.as_ref() == "default")) {
                        cx.send_request(SetSessionModeRequest::new(session.session_id().clone(), "default"))
                            .block_task()
                            .await?;
                        bus::emit("session/set_mode", "default");
                    }
                    session.send_prompt(&prompt)?;
                    let mut text = String::new();
                    loop {
                        match session.read_update().await? {
                            SessionMessage::Message(dispatch) => {
                                MatchDispatch::new(dispatch.into_raw())
                                    .if_notification(async |notification: SessionNotification| {
                                        bus::emit("session/update", &json(&notification.update));
                                        if let agent_client_protocol::v1::schema::SessionUpdate::AgentMessageChunk(chunk) = &notification.update {
                                            if let agent_client_protocol::v1::schema::ContentBlock::Text(t) = &chunk.content {
                                                text.push_str(&t.text);
                                            }
                                        }
                                        Ok(())
                                    })
                                    .await
                                    .if_request(async |request: RequestPermissionRequest, responder| {
                                        let option_id = bus::request_permission(&json(&request));
                                        let outcome = RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(option_id));
                                        responder.respond(RequestPermissionResponse::new(outcome))
                                    })
                                    .await
                                    .otherwise(async |other| {
                                        bus::emit("unhandled", &format!("{other:?}"));
                                        Ok(())
                                    })
                                    .await?;
                            }
                            SessionMessage::PromptResponse(response) => {
                                let response = response?;
                                bus::emit("session/prompt", &json(&response));
                                return Ok(text);
                            }
                            _ => {}
                        }
                    }
                })
                .await
        })
        .await
}
