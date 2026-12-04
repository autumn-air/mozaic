use mozaic_ui::Printed;

const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
const RESET: &str = "\x1b[0m";
const DIM: &str = "\x1b[2m";
const KEY: &str = "\x1b[34m";
const TEXT: &str = "\x1b[32m";
const NUMBER: &str = "\x1b[33m";
const WORD: &str = "\x1b[35m";
const GOOD: &str = "\x1b[1;32m";
const MOVED: &str = "\x1b[1;33m";
const BAD: &str = "\x1b[1;31m";

#[derive(Debug, PartialEq, Eq)]
pub struct Call {
    method: String,
    url: String,
    body: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct Response {
    status: u16,
    reason: String,
    kind: Option<String>,
    body: String,
}

impl Call {
    pub fn curl(&self) -> Vec<String> {
        let mut args: Vec<String> = ["-sS", "--stderr", "-", "-i", "-X", &self.method]
            .map(str::to_owned)
            .to_vec();
        if let Some(body) = &self.body {
            args.extend(
                [
                    "-H",
                    "content-type: application/json",
                    "--data-binary",
                    body,
                ]
                .map(str::to_owned),
            );
        }
        args.push(self.url.clone());
        args
    }
}

pub fn printed(ran: bool, said: &str, took_ms: u128, colored: bool) -> Result<Printed, String> {
    if !ran {
        return Ok(Printed {
            text: said.to_owned(),
            code: 2,
        });
    }
    let response = response(said)?;
    let paint = |color: &str| {
        if colored {
            color.to_owned()
        } else {
            String::new()
        }
    };
    let tone = match response.status {
        200..=299 => GOOD,
        300..=399 => MOVED,
        _ => BAD,
    };
    let about = [
        Some(format!("{took_ms} ms")),
        response.kind.clone(),
        Some(sized(response.body.len())),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let mut text = format!(
        "{}{} {}{} {}· {}{}\n",
        paint(tone),
        response.status,
        response.reason,
        paint(RESET),
        paint(DIM),
        about,
        paint(RESET)
    );
    if !response.body.is_empty() {
        text.push('\n');
        match pretty(&response.body, colored) {
            Some(json) => text.push_str(&json),
            None => text.push_str(response.body.trim_end()),
        }
        text.push('\n');
    }
    let code = u8::from(response.status >= 400);
    Ok(Printed { text, code })
}

pub fn parse(text: &str) -> Result<Call, String> {
    let text = text.trim();
    let (first, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let (method, rest) = if METHODS.contains(&first.to_uppercase().as_str()) {
        (first.to_uppercase(), rest.trim_start())
    } else {
        ("GET".to_owned(), text)
    };
    let (target, body) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    if target.is_empty() {
        return Err("say what to call, like GET http://localhost:3000/api/health".to_owned());
    }
    let url = if target.starts_with(':') {
        format!("http://localhost{target}")
    } else if target.contains("://") {
        target.to_owned()
    } else {
        format!("http://{target}")
    };
    let body = body.trim();
    Ok(Call {
        method,
        url,
        body: (!body.is_empty()).then(|| body.to_owned()),
    })
}

fn response(raw: &str) -> Result<Response, String> {
    let mut rest = raw;
    loop {
        let (head, body) = rest
            .split_once("\r\n\r\n")
            .or_else(|| rest.split_once("\n\n"))
            .unwrap_or((rest, ""));
        let mut lines = head.lines();
        let status_line = lines.next().ok_or("the server sent nothing")?;
        let mut words = status_line.splitn(3, ' ');
        words.next();
        let status: u16 = words
            .next()
            .and_then(|code| code.parse().ok())
            .ok_or_else(|| format!("“{status_line}” isn't an HTTP status line"))?;
        if (100..200).contains(&status) && !body.is_empty() {
            rest = body;
            continue;
        }
        let kind = lines.find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim().eq_ignore_ascii_case("content-type").then(|| {
                value
                    .trim()
                    .split(';')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            })
        });
        return Ok(Response {
            status,
            reason: words.next().unwrap_or_default().trim().to_owned(),
            kind,
            body: body.to_owned(),
        });
    }
}

fn sized(bytes: usize) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

fn pretty(text: &str, colored: bool) -> Option<String> {
    serde_json::from_str::<serde::de::IgnoredAny>(text).ok()?;
    let paint = |color: &'static str| if colored { color } else { "" };
    let reset = paint(RESET);
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0usize;
    let mut chars = text.trim().chars().peekable();
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut string = String::from('"');
                while let Some(inner) = chars.next() {
                    string.push(inner);
                    if inner == '\\' {
                        string.extend(chars.next());
                    } else if inner == '"' {
                        break;
                    }
                }
                let key = chars.clone().find(|next| !next.is_whitespace()) == Some(':');
                out.push_str(paint(if key { KEY } else { TEXT }));
                out.push_str(&string);
                out.push_str(reset);
            }
            '{' | '[' => {
                out.push(c);
                let closing = if c == '{' { '}' } else { ']' };
                if chars.clone().find(|next| !next.is_whitespace()) == Some(closing) {
                    while chars.next_if(|next| next.is_whitespace()).is_some() {}
                    chars.next();
                    out.push(closing);
                } else {
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                newline(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(',');
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            _ => {
                let mut word = String::from(c);
                while let Some(next) = chars.next_if(|next| !",:]} \t\r\n".contains(*next)) {
                    word.push(next);
                }
                let color = if c == '-' || c.is_ascii_digit() {
                    NUMBER
                } else {
                    WORD
                };
                out.push_str(paint(color));
                out.push_str(&word);
                out.push_str(reset);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_reads_like_you_would_say_it() {
        assert_eq!(
            parse("GET http://localhost:15001/api/health").unwrap(),
            Call {
                method: "GET".into(),
                url: "http://localhost:15001/api/health".into(),
                body: None
            }
        );
        assert_eq!(
            parse(":3000/users").unwrap().url,
            "http://localhost:3000/users"
        );
        assert_eq!(parse("example.com").unwrap().url, "http://example.com");
        assert_eq!(
            parse(r#"post :3000/users {"name": "Ada"}"#).unwrap(),
            Call {
                method: "POST".into(),
                url: "http://localhost:3000/users".into(),
                body: Some(r#"{"name": "Ada"}"#.into())
            }
        );
        assert!(parse("  ").is_err());
    }

    #[test]
    fn a_response_skips_continue_and_reads_its_status_type_and_body() {
        let raw = "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 404 Not Found\r\nContent-Type: application/json; charset=utf-8\r\n\r\n{\"error\":\"gone\"}";
        assert_eq!(
            response(raw).unwrap(),
            Response {
                status: 404,
                reason: "Not Found".into(),
                kind: Some("application/json".into()),
                body: "{\"error\":\"gone\"}".into(),
            }
        );
        assert!(response("nonsense").is_err());
    }

    #[test]
    fn a_response_prints_its_status_then_its_json_and_fails_from_400() {
        let raw =
            "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\n\r\n{\"error\":\"gone\"}";
        let shown = printed(true, raw, 12, false).unwrap();
        assert_eq!(
            shown.text,
            "404 Not Found · 12 ms · application/json · 16 B\n\n{\n  \"error\": \"gone\"\n}\n"
        );
        assert_eq!(shown.code, 1);
        let fine = printed(true, "HTTP/1.1 204 No Content\r\n\r\n", 3, false).unwrap();
        assert_eq!(
            (fine.text.as_str(), fine.code),
            ("204 No Content · 3 ms · 0 B\n", 0)
        );
        let failed = printed(false, "curl: (7) Failed to connect", 1, false).unwrap();
        assert_eq!(failed.code, 2);
    }

    #[test]
    fn curl_is_asked_for_headers_and_its_errors_on_stdout_and_sends_json_bodies() {
        let call = parse(r#"POST :3000/users {"name": "Ada"}"#).unwrap();
        assert_eq!(
            call.curl(),
            [
                "-sS",
                "--stderr",
                "-",
                "-i",
                "-X",
                "POST",
                "-H",
                "content-type: application/json",
                "--data-binary",
                r#"{"name": "Ada"}"#,
                "http://localhost:3000/users"
            ]
        );
    }

    #[test]
    fn json_is_indented_in_its_own_key_order() {
        assert_eq!(
            pretty(r#"{"z":1,"a":[true,null,"x,y"],"e":{},"n":-2.5e3}"#, false).unwrap(),
            "{\n  \"z\": 1,\n  \"a\": [\n    true,\n    null,\n    \"x,y\"\n  ],\n  \"e\": {},\n  \"n\": -2.5e3\n}"
        );
        assert_eq!(pretty("not json", false), None);
        assert_eq!(
            pretty(r#"{"k":"v"}"#, true).unwrap(),
            format!("{{\n  {KEY}\"k\"{RESET}: {TEXT}\"v\"{RESET}\n}}")
        );
    }

    #[test]
    fn sizes_read_in_bytes_kilobytes_or_megabytes() {
        assert_eq!(sized(512), "512 B");
        assert_eq!(sized(1536), "1.5 KB");
        assert_eq!(sized(3 * 1_048_576), "3.0 MB");
    }
}
