use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

pub enum Block {
    Text(String),
    Tool {
        id: Option<String>,
        name: String,
        input: Value,
    },
}

pub struct Reply {
    pub after: Duration,
    pub block: Block,
}

impl Reply {
    pub fn text(text: &str) -> Self {
        Reply {
            after: Duration::ZERO,
            block: Block::Text(text.to_owned()),
        }
    }

    pub fn tool(name: &str, input: Value) -> Self {
        Reply {
            after: Duration::ZERO,
            block: Block::Tool {
                id: None,
                name: name.to_owned(),
                input,
            },
        }
    }

    pub fn tool_as(id: &str, name: &str, input: Value) -> Self {
        Reply {
            after: Duration::ZERO,
            block: Block::Tool {
                id: Some(id.to_owned()),
                name: name.to_owned(),
                input,
            },
        }
    }

    #[must_use]
    pub fn after(self, after: Duration) -> Self {
        Reply { after, ..self }
    }
}

type Answer = Arc<dyn Fn(&Value) -> Reply + Send + Sync>;

pub struct FakeAnthropic {
    pub url: String,
    requests: Arc<Mutex<Vec<Value>>>,
}

impl FakeAnthropic {
    pub fn start(answer: impl Fn(&Value) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("binding the fake Anthropic API");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let answer: Answer = Arc::new(answer);
        let seen = Arc::clone(&requests);
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let (answer, seen) = (Arc::clone(&answer), Arc::clone(&seen));
                std::thread::spawn(move || drop(serve(connection, &answer, &seen)));
            }
        });
        FakeAnthropic { url, requests }
    }

    pub fn requests(&self) -> Vec<Value> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub fn tool_results(body: &Value) -> usize {
    body["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result")
        .count()
}

pub fn offers_tool(body: &Value, name: &str) -> bool {
    body["tools"]
        .as_array()
        .is_some_and(|tools| tools.iter().any(|tool| tool["name"] == name))
}

fn serve(connection: TcpStream, answer: &Answer, seen: &Mutex<Vec<Value>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(connection.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let path = target.split('?').next().unwrap_or("").to_owned();
    let mut length = 0;
    let mut chunked = false;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        let (name, value) = header.split_once(':').unwrap_or((header, ""));
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "transfer-encoding" => chunked = value.trim().eq_ignore_ascii_case("chunked"),
            _ => {}
        }
    }
    let body = if chunked {
        read_chunked(&mut reader)?
    } else {
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        body
    };
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let mut out = connection;
    match (method, path.as_str()) {
        ("POST", "/v1/messages/count_tokens") => {
            respond(&mut out, "200 OK", &json!({"input_tokens": 10}))
        }
        ("POST", "/v1/messages") => {
            seen.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(body.clone());
            let reply = if body["tools"]
                .as_array()
                .is_some_and(|tools| !tools.is_empty())
            {
                answer(&body)
            } else {
                Reply::text("ok")
            };
            std::thread::sleep(reply.after);
            if body["stream"] == true {
                stream(&mut out, &body, &reply.block)
            } else {
                respond(&mut out, "200 OK", &message(&body, &reply.block))
            }
        }
        ("HEAD", _) => {
            out.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
        }
        _ => respond(
            &mut out,
            "404 Not Found",
            &json!({"type": "error", "error": {"type": "not_found_error", "message": "not here"}}),
        ),
    }
}

fn read_chunked(reader: &mut impl BufRead) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut size = String::new();
        reader.read_line(&mut size)?;
        let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if size == 0 {
            let mut end = String::new();
            reader.read_line(&mut end)?;
            return Ok(body);
        }
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk)?;
        body.extend_from_slice(&chunk[..size]);
    }
}

fn respond(out: &mut TcpStream, status: &str, body: &Value) -> std::io::Result<()> {
    let body = body.to_string();
    write!(
        out,
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn content(body: &Value, block: &Block) -> (Value, &'static str) {
    match block {
        Block::Text(text) => (json!({"type": "text", "text": text}), "end_turn"),
        Block::Tool { id, name, input } => {
            let id = id
                .clone()
                .unwrap_or_else(|| format!("toolu_{:02}", tool_results(body) + 1));
            (
                json!({"type": "tool_use", "id": id, "name": name, "input": input}),
                "tool_use",
            )
        }
    }
}

fn message(body: &Value, block: &Block) -> Value {
    let (content, stop) = content(body, block);
    json!({
        "id": "msg_01", "type": "message", "role": "assistant", "model": body["model"],
        "content": [content], "stop_reason": stop, "stop_sequence": null,
        "usage": {"input_tokens": 10, "output_tokens": 5},
    })
}

fn stream(out: &mut TcpStream, body: &Value, block: &Block) -> std::io::Result<()> {
    out.write_all(
        b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
    )?;
    let mut send = |event: &str, data: Value| {
        let mut data = data;
        data["type"] = json!(event);
        write!(out, "event: {event}\ndata: {data}\n\n")
    };
    let (content, stop) = content(body, block);
    send(
        "message_start",
        json!({"message": {
            "id": "msg_01", "type": "message", "role": "assistant", "model": body["model"],
            "content": [], "stop_reason": null, "stop_sequence": null,
            "usage": {"input_tokens": 10, "output_tokens": 1},
        }}),
    )?;
    match block {
        Block::Text(text) => {
            send(
                "content_block_start",
                json!({"index": 0, "content_block": {"type": "text", "text": ""}}),
            )?;
            send(
                "content_block_delta",
                json!({"index": 0, "delta": {"type": "text_delta", "text": text}}),
            )?;
        }
        Block::Tool { input, .. } => {
            let mut start = content;
            start["input"] = json!({});
            send(
                "content_block_start",
                json!({"index": 0, "content_block": start}),
            )?;
            send(
                "content_block_delta",
                json!({"index": 0, "delta": {"type": "input_json_delta", "partial_json": input.to_string()}}),
            )?;
        }
    }
    send("content_block_stop", json!({"index": 0}))?;
    send(
        "message_delta",
        json!({"delta": {"stop_reason": stop, "stop_sequence": null}, "usage": {"output_tokens": 5}}),
    )?;
    send("message_stop", json!({}))
}
