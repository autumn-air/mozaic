#[allow(dead_code)]
mod events {
    include!("../../generated/terminal_events.rs");
}

use anyhow::{bail, Context};
use events::*;

fn fixture() -> Fixture {
    let session = "s-1".to_owned();
    Fixture {
        events: vec![
            Event::BlockStarted(BlockStarted {
                session: session.clone(),
                block: "b-1".into(),
                command: "echo \"hi\" | tr a-z A-Z; printf 'tab\\t'".into(),
                cwd: "/Users/me/My Repo".into(),
                started_at_ms: U64(u64::MAX),
            }),
            Event::BlockExited(BlockExited {
                session: session.clone(),
                block: "b-1".into(),
                exit_code: Some(-2_147_483_648),
                duration_ms: U64(9_007_199_254_740_993),
                flags: BlockFlags { collapsed: true, pinned: false, has_error: true },
            }),
            Event::BlockExited(BlockExited {
                session: session.clone(),
                block: "b-2".into(),
                exit_code: None,
                duration_ms: U64(0),
                flags: BlockFlags::default(),
            }),
            Event::Output(OutputChunk { block: "b-1".into(), stream: StreamKind::Stderr, lines: vec!["".into(), "🙂 naïve ✓".into(), "\u{0}\u{1b}[31m".into()] }),
            Event::Output(OutputChunk { block: "b-1".into(), stream: StreamKind::Stdout, lines: vec![] }),
            Event::CwdChanged(CwdChanged {
                session: session.clone(),
                path: "/tmp".into(),
                source: CwdSource::Prompt,
                cursor: Some(Cursor { line: S64(i64::MIN), column: u32::MAX }),
            }),
            Event::CwdChanged(CwdChanged { session: session.clone(), path: "/".into(), source: CwdSource::Process { value: 4242 }, cursor: None }),
            Event::CwdChanged(CwdChanged { session: session.clone(), path: "~".into(), source: CwdSource::Manual { value: "typed".into() }, cursor: None }),
            Event::Sample(Sample {
                data: vec![0, 1, 127, 128, 255],
                ratio: 0.1 + 0.2,
                scale: F32(0.1),
                small: -128,
                medium: 65535,
                first: '🙂',
                span: (u32::MAX, i16::MIN),
                enabled: true,
            }),
            Event::Cleared,
            Event::Renamed { value: "build #2".into() },
        ],
        replies: vec![
            RunReply { outcome: WitResult::Ok { value: "b-9".into() }, ack: WitResult::Ok { value: () } },
            RunReply { outcome: WitResult::Err { value: RunError::SessionNotFound { value: "s-404".into() } }, ack: WitResult::Err { value: "nope".into() } },
            RunReply { outcome: WitResult::Err { value: RunError::SessionBusy }, ack: WitResult::Ok { value: () } },
        ],
    }
}

fn read(path: &str) -> anyhow::Result<Fixture> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {path}"))?;
    serde_json::from_str(&text).with_context(|| format!("Rust could not decode {path}"))
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["emit", out] => {
            std::fs::write(out, serde_json::to_string_pretty(&fixture())?)?;
            println!("rust: wrote {} events and {} replies to {out}", fixture().events.len(), fixture().replies.len());
        }
        ["check", path] => {
            let decoded = read(path)?;
            if decoded != fixture() {
                bail!("rust: {path} decodes to different values than the fixture\n{decoded:#?}");
            }
            println!("rust: {path} decodes to exactly the original fixture");
        }
        ["reencode", input, output] => {
            let decoded = read(input)?;
            std::fs::write(output, serde_json::to_string(&decoded)?)?;
            println!("rust: decoded and re-encoded {} events and {} replies from {input}", decoded.events.len(), decoded.replies.len());
        }
        ["reject", path] => {
            let text = std::fs::read_to_string(path)?;
            let cases: Vec<&str> = text.lines().collect();
            let accepted: Vec<_> = cases.iter().filter(|c| serde_json::from_str::<Event>(c).is_ok()).collect();
            println!("rust: rejected {} of {} invalid events", cases.len() - accepted.len(), cases.len());
            for case in &accepted {
                println!("rust: ACCEPTED {case}");
            }
            if !accepted.is_empty() {
                bail!("rust accepted invalid events");
            }
        }
        _ => bail!("usage: rust-side emit <out> | check <in> | reencode <in> <out> | reject <cases>"),
    }
    Ok(())
}
