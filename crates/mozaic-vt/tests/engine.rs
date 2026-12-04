use mozaic_vt::{
    Alacritty, Frame, FrameEncoder, Mark, MouseMode, Palette, Signal, Snapshot, VtEngine,
};

fn vt() -> Alacritty {
    Alacritty::new(20, 4, 100)
}

fn text(snapshot: &Snapshot, line: u16) -> String {
    snapshot
        .lines
        .iter()
        .find(|(at, _)| *at == line)
        .map(|(_, cells)| cells.iter().map(|cell| cell.c).collect::<String>())
        .unwrap_or_default()
        .trim_end()
        .to_owned()
}

#[test]
fn a_mark_lands_where_the_prompt_is_drawn() {
    let mut vt = vt();
    let fed = vt.feed(b"ls\r\nout\r\n\x1b]133;A\x07$ \x1b]133;B\x07");
    assert_eq!(
        fed.marks,
        [
            Mark {
                line: 2,
                column: 0,
                signal: Signal::PromptStart
            },
            Mark {
                line: 2,
                column: 2,
                signal: Signal::InputStart
            },
        ]
    );
}

#[test]
fn a_mark_after_output_with_no_newline_keeps_its_column() {
    let mut vt = vt();
    let fed = vt.feed(b"\x1b]133;C\x07partial\x1b]133;D;0\x07");
    assert_eq!(
        fed.marks[1],
        Mark {
            line: 0,
            column: 7,
            signal: Signal::CommandFinished { exit: Some(0) }
        }
    );
}

#[test]
fn a_mark_inside_a_synchronized_update_lands_where_the_prompt_is_drawn() {
    let mut vt = vt();
    let fed = vt.feed(b"\x1b[?2026hls\r\nout\r\n\x1b]133;A\x07$ \x1b[?2026l");
    assert_eq!(fed.marks[0].line, 2, "{:?}", fed.marks);
}

#[test]
fn the_engine_says_when_an_update_is_being_synchronized() {
    let mut vt = vt();
    assert!(!vt.synchronizing());
    vt.feed(b"\x1b[?2026hhalf");
    assert!(vt.synchronizing());
    assert_eq!(vt.row(0).unwrap()[0].c, 'h');
    vt.feed(b" drawn\x1b[?2026l");
    assert!(!vt.synchronizing());
}

#[test]
fn terminal_queries_get_replies_to_write_back() {
    let mut vt = vt();
    assert!(vt.feed(b"\x1b[c").replies.starts_with(b"\x1b[?"));
    assert_eq!(vt.feed(b"\r\nab\x1b[6n").replies, b"\x1b[2;3R");
}

#[test]
fn color_queries_answer_with_the_palette() {
    let mut vt = vt();
    let reply = String::from_utf8(vt.feed(b"\x1b]11;?\x07").replies).unwrap();
    assert!(reply.contains("rgb:efef/f1f1/f5f5"), "{reply:?}");
    vt.set_palette(Palette {
        foreground: (0xc6, 0xd0, 0xf5),
        background: (0x30, 0x34, 0x46),
    });
    let reply = String::from_utf8(vt.feed(b"\x1b]11;?\x07").replies).unwrap();
    assert!(reply.contains("rgb:3030/3434/4646"), "{reply:?}");
}

#[test]
fn modes_follow_what_the_app_turns_on() {
    let mut vt = vt();
    assert_eq!(vt.mode().mouse, MouseMode::Off);
    vt.feed(b"\x1b[?1h\x1b[?1000h\x1b[?1006h\x1b[?1049h");
    let mode = vt.mode();
    assert!(mode.app_cursor);
    assert_eq!(mode.mouse, MouseMode::Clicks);
    assert!(mode.sgr_mouse);
    assert!(mode.alt_screen);
    assert!(!mode.bracketed_paste);
    vt.feed(b"\x1b[?2004h");
    assert!(vt.mode().bracketed_paste);
}

#[test]
fn snapshots_carry_changed_rows_and_the_screen_carries_all_of_them() {
    let mut vt = vt();
    vt.feed(b"one\r\ntwo");
    let snapshot = vt.snapshot();
    assert_eq!(text(&snapshot, 0), "one");
    assert_eq!(text(&snapshot, 1), "two");
    assert_eq!(snapshot.cursor.line, 1);
    assert_eq!(snapshot.cursor.column, 3);
    assert_eq!(vt.screen().lines.len(), 4);
}

#[test]
fn a_clear_that_changes_nothing_sends_no_rows() {
    let mut vt = vt();
    let mut encoder = FrameEncoder::default();
    vt.feed(b"one\r\ntwo");
    encoder.encode(vt.snapshot()).unwrap();
    vt.feed(b"\x1b[J");
    assert_eq!(encoder.encode(vt.snapshot()), None);
}

#[test]
fn a_wide_character_takes_two_cells_and_its_spacer_has_no_text() {
    let mut vt = vt();
    vt.feed("日x".as_bytes());
    let mut encoder = FrameEncoder::default();
    let frame = encoder.encode(vt.snapshot()).unwrap();
    let (_, runs) = frame.lines.iter().find(|(line, _)| *line == 0).unwrap();
    assert_eq!(runs[0].text, "日");
    assert_eq!(runs[1].text, "");
    assert_eq!(runs[1].cells, 1);
    assert!(runs[2].text.starts_with('x'));
}

#[test]
fn a_combining_mark_travels_with_its_base_character() {
    let mut vt = vt();
    vt.feed("e\u{301}".as_bytes());
    let row = vt.row(0).unwrap();
    assert_eq!(row[0].c, 'e');
    assert_eq!(row[0].zerowidth, ['\u{301}']);
    let mut encoder = FrameEncoder::default();
    let frame = encoder.encode(vt.snapshot()).unwrap();
    let decoded = Frame::decode(&frame.encode().unwrap()).unwrap();
    assert!(decoded.lines[0].1[0].text.starts_with("e\u{301}"));
}

#[test]
fn rows_scrolled_into_history_are_still_readable_by_line() {
    let mut vt = vt();
    vt.feed(b"a\r\nb\r\nc\r\nd\r\ne\r\nf");
    let row: String = vt.row(0).unwrap().iter().map(|cell| cell.c).collect();
    assert_eq!(row.trim_end(), "a");
    assert_eq!(vt.row(6), None);
}

fn line_text(vt: &Alacritty, line: i64) -> Option<String> {
    vt.row(line).map(|cells| {
        cells
            .iter()
            .map(|cell| cell.c)
            .collect::<String>()
            .trim_end()
            .to_owned()
    })
}

#[test]
fn a_marked_line_keeps_its_id_after_scrollback_fills() {
    let mut vt = Alacritty::new(20, 4, 50);
    for line in 0..100 {
        vt.feed(format!("before {line}\r\n").as_bytes());
    }
    let marked = vt.feed(b"\x1b]133;C\x07marked\r\n").marks[0].line;
    for line in 0..30 {
        vt.feed(format!("after {line}\r\n").as_bytes());
    }
    assert_eq!(line_text(&vt, marked).as_deref(), Some("marked"));
    assert_eq!(line_text(&vt, marked + 1).as_deref(), Some("after 0"));
}

#[test]
fn a_line_trimmed_from_scrollback_is_gone() {
    let mut vt = Alacritty::new(20, 4, 10);
    let marked = vt.feed(b"\x1b]133;C\x07marked\r\n").marks[0].line;
    for line in 0..30 {
        vt.feed(format!("after {line}\r\n").as_bytes());
    }
    assert_eq!(line_text(&vt, marked), None);
}

#[test]
fn ids_stay_exact_when_one_feed_scrolls_more_than_a_thousand_lines() {
    let mut vt = Alacritty::new(20, 4, 50);
    let flood: String = (0..5_000).map(|line| format!("flood {line}\r\n")).collect();
    vt.feed(flood.as_bytes());
    let marked = vt.feed(b"\x1b]133;C\x07marked\r\n").marks[0].line;
    let flood: String = (0..20).map(|line| format!("after {line}\r\n")).collect();
    vt.feed(flood.as_bytes());
    assert_eq!(line_text(&vt, marked).as_deref(), Some("marked"));
}

#[test]
fn a_resize_sends_a_full_frame_at_the_new_size() {
    let mut vt = vt();
    let mut encoder = FrameEncoder::default();
    vt.feed(b"hello");
    encoder.encode(vt.snapshot()).unwrap();
    vt.resize(30, 6);
    let frame = encoder.encode(vt.snapshot()).unwrap();
    assert!(frame.full);
    assert_eq!((frame.columns, frame.rows), (30, 6));
}

#[test]
fn the_live_area_starts_at_the_latest_prompt() {
    let mut vt = vt();
    assert_eq!(vt.snapshot().live_top, 0);
    vt.feed(b"$ ls\r\nout\r\n\x1b]133;A\x07$ ");
    assert_eq!(vt.snapshot().live_top, 2);
    vt.feed(b"\r\n\x1b]133;A\x07$ ");
    assert_eq!(vt.screen().live_top, 3);
}

#[test]
fn the_live_area_starts_at_the_top_once_its_prompt_scrolls_off() {
    let mut vt = vt();
    vt.feed(b"\r\n\x1b]133;A\x07$ yes\r\n");
    assert_eq!(vt.snapshot().live_top, 1);
    vt.feed(b"y\r\ny\r\ny\r\ny\r\n");
    assert_eq!(vt.snapshot().live_top, 0);
}

#[test]
fn the_alternate_screen_is_all_live() {
    let mut vt = vt();
    vt.feed(b"\r\n\r\n\x1b]133;A\x07$ vim\r\n\x1b[?1049h");
    assert_eq!(vt.snapshot().live_top, 0);
    vt.feed(b"\x1b[?1049l");
    assert_eq!(vt.snapshot().live_top, 2);
}

#[test]
fn a_moved_live_area_sends_a_frame_even_with_no_changed_rows() {
    let mut vt = vt();
    let mut encoder = FrameEncoder::default();
    vt.feed(b"\x1b]133;A\x07");
    encoder.encode(vt.snapshot()).unwrap();
    vt.feed(b"\r\n\x1b[A\x1b]133;A\x07");
    assert_eq!(encoder.encode(vt.snapshot()), None);
    vt.feed(b"\x1b[B\x1b]133;A\x07\x1b[A");
    let frame = encoder.encode(vt.snapshot()).unwrap();
    assert_eq!((frame.live_top, frame.lines.len()), (1, 0));
}

#[test]
fn a_frame_says_when_the_shell_waits_on_an_empty_input() {
    let mut vt = vt();
    let mut encoder = FrameEncoder::default();
    vt.feed(b"\x1b]133;A\x07$ \x1b]6973;empty-input;1\x07");
    assert!(encoder.encode(vt.snapshot()).unwrap().empty_input);
    assert_eq!(encoder.encode(vt.snapshot()), None);
    vt.feed(b"\x1b]6973;empty-input;1\x07");
    let again = encoder.encode(vt.snapshot()).unwrap();
    assert!(again.empty_input && again.lines.is_empty());
    vt.feed(b"l\x1b]6973;empty-input;0\x07");
    assert!(!encoder.encode(vt.snapshot()).unwrap().empty_input);
}

#[test]
fn a_running_command_never_has_an_empty_input() {
    let mut vt = vt();
    vt.feed(b"\x1b]6973;empty-input;1\x07\x1b]133;C\x07");
    assert!(!vt.snapshot().empty_input);
}

#[test]
fn a_frame_says_when_the_app_asks_for_the_mouse() {
    let mut vt = vt();
    let mut encoder = FrameEncoder::default();
    encoder.encode(vt.snapshot()).unwrap();
    vt.feed(b"\x1b[?1000h");
    let frame = encoder.encode(vt.snapshot()).unwrap();
    assert_eq!((frame.mouse, frame.lines.len()), (MouseMode::Clicks, 0));
    vt.feed(b"\x1b[?1000l");
    assert_eq!(encoder.encode(vt.snapshot()).unwrap().mouse, MouseMode::Off);
}

#[test]
fn rewrapping_forgets_the_prompt_until_the_next_one() {
    let mut vt = vt();
    vt.feed(b"\r\n\x1b]133;A\x07$ sleep 9\r\n");
    assert_eq!(vt.snapshot().live_top, 1);
    vt.resize(20, 6);
    assert_eq!(vt.snapshot().live_top, 1);
    vt.resize(30, 6);
    assert_eq!(vt.snapshot().live_top, 0);
    vt.feed(b"\r\n\x1b]133;A\x07$ ");
    assert_eq!(vt.snapshot().live_top, 3);
}
