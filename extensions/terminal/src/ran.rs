use mozaic_terminal::Block;

pub const MOST: u32 = 50;
pub const STOPPED_BY_YOU: [i32; 2] = [130, 143];

pub fn status(block: &Block) -> String {
    if !block.finished {
        return "still running".into();
    }
    let seconds = block.duration_ms.0 as f64 / 1000.0;
    let ended = match (block.stopped, block.exit_code) {
        (true, _) => "stopped".to_owned(),
        (false, Some(code)) => format!("exit {code}"),
        (false, None) => "ended".to_owned(),
    };
    format!("{ended} after {seconds:.1}s, {} lines", block.lines)
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;

    #[test]
    fn a_command_reads_as_how_it_ended_and_how_long_it_took() {
        let block = Block {
            block: U64(7),
            session: U64(1),
            command: "npm test".into(),
            cwd: "/repo".into(),
            finished: true,
            stopped: false,
            exit_code: Some(1),
            duration_ms: U64(4300),
            lines: 12,
            dropped: 0,
            pages: Vec::new(),
            styled_command: None,
            started_at: U64(0),
        };
        assert_eq!(status(&block), "exit 1 after 4.3s, 12 lines");
        assert_eq!(
            status(&Block {
                stopped: true,
                ..block.clone()
            }),
            "stopped after 4.3s, 12 lines"
        );
        assert_eq!(
            status(&Block {
                finished: false,
                ..block
            }),
            "still running"
        );
    }
}
