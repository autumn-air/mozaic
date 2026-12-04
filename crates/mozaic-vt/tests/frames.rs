use std::path::Path;

use mozaic_vt::{Alacritty, Cursor, Frame, FrameEncoder, MouseMode, Run, VtEngine};
use proptest::prelude::*;
use serde_json::json;

fn run() -> impl Strategy<Value = Run> {
    (
        any::<u16>(),
        any::<u32>(),
        any::<u32>(),
        any::<u16>(),
        ".{0,8}",
    )
        .prop_map(|(cells, fg, bg, flags, text)| Run {
            cells,
            fg,
            bg,
            flags,
            text,
        })
}

fn frame() -> impl Strategy<Value = Frame> {
    (
        any::<(u16, u16, u16, u16, bool, bool, bool, u16, bool)>(),
        prop_oneof![
            Just(MouseMode::Off),
            Just(MouseMode::Clicks),
            Just(MouseMode::Drag),
            Just(MouseMode::Motion)
        ],
        proptest::collection::vec((any::<u16>(), proptest::collection::vec(run(), 0..6)), 0..6),
    )
        .prop_map(
            |(
                (columns, rows, line, column, visible, alt_screen, full, live_top, empty_input),
                mouse,
                lines,
            )| {
                Frame {
                    columns,
                    rows,
                    cursor: Cursor {
                        line,
                        column,
                        visible,
                    },
                    alt_screen,
                    live_top,
                    mouse,
                    empty_input,
                    full,
                    lines,
                }
            },
        )
}

proptest! {
    #[test]
    fn every_frame_decodes_to_itself(frame in frame()) {
        prop_assert_eq!(Frame::decode(&frame.encode().unwrap()).unwrap(), frame);
    }
}

#[test]
fn the_app_decodes_the_same_frame() {
    let mut vt = Alacritty::new(24, 3, 0);
    vt.feed(
        "\x1b[1;31mred\x1b[0m \x1b[38;5;208midx\x1b[0m \x1b[38;2;10;20;30mrgb\x1b[0m\r\n中 e\u{301} 👍\r\n\x1b]133;A\x07\x1b[7mback\x1b[0m\x1b[?1002h\x1b]6973;empty-input;1\x07"
            .as_bytes(),
    );
    let frame = FrameEncoder::default().encode(vt.snapshot()).unwrap();
    let bytes = frame.encode().unwrap();
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let lines: Vec<_> = frame
        .lines
        .iter()
        .map(|(line, runs)| {
            json!({
                "line": line,
                "runs": runs
                    .iter()
                    .map(|run| json!({"cells": run.cells, "fg": run.fg, "bg": run.bg, "flags": run.flags, "text": run.text}))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let fixture = json!({
        "hex": hex,
        "frame": {
            "columns": frame.columns,
            "rows": frame.rows,
            "cursor": {"line": frame.cursor.line, "column": frame.cursor.column, "visible": frame.cursor.visible},
            "altScreen": frame.alt_screen,
            "liveTop": frame.live_top,
            "mouse": format!("{:?}", frame.mouse).to_lowercase(),
            "emptyInput": frame.empty_input,
            "full": frame.full,
            "lines": lines,
        },
    });
    mozaic_testing::golden(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/test/fixtures/frame.json"),
        &format!("{}\n", serde_json::to_string_pretty(&fixture).unwrap()),
    );
}
