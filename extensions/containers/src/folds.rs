use std::path::Path;

use mozaic_ui::{Does, Entry, Item, Placing, Quiet, Sent};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_containers::{
    ChipReply, Container, Fold, PlacementReply, Reach, Runtime, RuntimePlaced, Server,
    ServerChipsReply, ServerClosed, ServerOpened, ShellPlaced, Upcasters, WhichRuntimeReply,
};

const SERVER_CHIP_SECONDS: u32 = 10;

#[derive(Default, Serialize, Deserialize)]
pub struct Placed {
    container: Option<Container>,
    #[serde(default)]
    runtime: Option<Runtime>,
    #[serde(default)]
    servers: Vec<Server>,
}

fn entry(label: &str, description: String, current: bool, request: &str) -> Entry {
    Entry {
        label: label.to_owned(),
        description: Some(description),
        current,
        does: Does::Request(Sent {
            request: request.to_owned(),
            payload: "{}".to_owned(),
        }),
        fold: None,
        shortcut: None,
    }
}

fn heading(label: &str, description: &str) -> Entry {
    Entry {
        label: label.to_owned(),
        description: Some(description.to_owned()),
        current: false,
        does: Does::Heading,
        fold: None,
        shortcut: None,
    }
}

fn sent(request: &str, payload: serde_json::Value) -> Does {
    Does::Request(Sent {
        request: request.to_owned(),
        payload: payload.to_string(),
    })
}

fn server_chip(server: &Server, container: &str) -> Item {
    let plain = |label: String, does: Does| Entry {
        label,
        description: None,
        current: false,
        does,
        fold: None,
        shortcut: None,
    };
    let mut menu = Vec::new();
    match (&server.reach, &server.address) {
        (Reach::Reachable, Some(address)) => {
            menu.push(plain(
                format!("Open {address} in Mozaic"),
                sent("open-server", serde_json::json!({ "address": address })),
            ));
            menu.push(plain(
                format!("Open {address} in your browser"),
                Does::Link {
                    value: format!("http://{address}"),
                },
            ));
        }
        (Reach::OnlyInside, _) => menu.push(heading(
            "Only inside the container",
            "It listens on 127.0.0.1; start it with --host to reach it from your Mac",
        )),
        _ => {
            menu.push(plain(
                format!("Add {} to Ports and rebuild…", server.port),
                sent("publish-port", serde_json::json!({ "port": server.port })),
            ));
            menu.push(heading(
                "Not published",
                "Docker can't publish a port on a running container",
            ));
        }
    }
    menu.push(plain(
        format!("Stop {}", server.name),
        sent("stop-server", serde_json::json!({ "pid": server.pid })),
    ));
    menu.push(heading("In the container", container));
    Item {
        text: format!("● {}", server.name),
        detail: Some(format!(":{}", server.port)),
        tone: None,
        menu,
        more: None,
        placing: Some(Placing {
            quiet: Some(Quiet::AfterSeconds {
                value: SERVER_CHIP_SECONDS,
            }),
            section: Some("Servers".to_owned()),
            inline: false,
            hover: Some(match &server.address {
                Some(address) => format!("{address}, in {container}"),
                None => format!(":{}, in {container}", server.port),
            }),
        }),
    }
}

impl Fold for Placed {
    fn shell_placed(&mut self, event: Event<ShellPlaced>) -> Result<(), String> {
        self.container = event.payload.container;
        self.servers.clear();
        Ok(())
    }

    fn runtime_placed(&mut self, event: Event<RuntimePlaced>) -> Result<(), String> {
        self.runtime = event.payload.runtime;
        Ok(())
    }

    fn placement(&self) -> PlacementReply {
        self.container.clone()
    }

    fn server_opened(&mut self, event: Event<ServerOpened>) -> Result<(), String> {
        let server = event.payload.server;
        self.servers
            .retain(|known| (known.pid, known.port) != (server.pid, server.port));
        self.servers.push(server);
        Ok(())
    }

    fn server_closed(&mut self, event: Event<ServerClosed>) -> Result<(), String> {
        let ServerClosed { pid, port } = event.payload;
        self.servers
            .retain(|known| (known.pid, known.port) != (pid, port));
        Ok(())
    }

    fn server_chips(&self) -> ServerChipsReply {
        let container = self
            .container
            .as_ref()
            .and_then(|container| Path::new(&container.folder).file_name())
            .map_or_else(
                || "the container".to_owned(),
                |name| format!("{}'s container", name.to_string_lossy()),
            );
        self.servers
            .iter()
            .map(|server| server_chip(server, &container))
            .collect()
    }

    fn which_runtime(&self) -> WhichRuntimeReply {
        self.runtime
    }

    fn chip(&self) -> ChipReply {
        let text = match (&self.container, self.runtime) {
            (Some(_), Some(Runtime::Apple)) => "Apple container",
            (Some(_), _) => "Docker",
            (None, _) => "This Mac",
        };
        let placed = self.container.is_some();
        Some(Item {
            text: text.to_owned(),
            detail: None,
            tone: None,
            menu: vec![entry(
                "This Mac",
                "A shell on your Mac".to_owned(),
                !placed,
                "use-mac",
            )],
            more: Some("more".to_owned()),
            placing: Some(Placing {
                quiet: (!placed).then_some(Quiet::MenuOnly),
                section: Some("Runs on".to_owned()),
                inline: true,
                hover: None,
            }),
        })
    }
}

impl Upcasters for Placed {}
