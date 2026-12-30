use std::time::Duration;

wit_bindgen::generate!({
    path: "../script.wit",
    world: "engine",
});

struct Engine;

impl Guest for Engine {
    fn run(script: String) -> Result<String, Failure> {
        let mut returned = "null".to_owned();
        for (number, line) in (1u32..).zip(script.lines()) {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            returned = run_line(line).map_err(|message| Failure {
                message,
                line: Some(number),
            })?;
        }
        Ok(returned)
    }
}

export!(Engine);

fn run_line(line: &str) -> Result<String, String> {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let said = |error: std::io::Error| error.to_string();
    match word {
        "!loop" => loop {
            std::hint::black_box(0);
        },
        "!grow" => {
            let mut kept = Vec::new();
            loop {
                kept.push(std::hint::black_box(vec![1u8; 8 << 20]));
            }
        }
        "!sleep" => {
            std::thread::sleep(Duration::from_secs(3600));
            Ok("null".to_owned())
        }
        "!read" => std::fs::read_to_string(rest).map_err(said),
        "!connect" => std::net::TcpStream::connect(rest)
            .map(|_| "\"connected\"".to_owned())
            .map_err(said),
        "!environment" => Ok(format!("{}", std::env::vars().count())),
        tool => call(tool, if rest.is_empty() { "{}" } else { rest }),
    }
}
