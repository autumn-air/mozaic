use mozaic_terminal::capture::{Capture, Captured, Piped, pages};
use mozaic_terminal::{OutputLine, StyledRun};
use mozaic_vt::{Alacritty, VtEngine};

struct Shell {
    vt: Alacritty,
    capture: Capture,
}

impl Shell {
    fn new(scrollback: usize) -> Self {
        Shell {
            vt: Alacritty::new(20, 4, scrollback),
            capture: Capture::default(),
        }
    }

    fn print(&mut self, bytes: &[u8]) -> Vec<Captured> {
        let fed = self.vt.feed(bytes);
        self.capture.marks(&fed.marks, &self.vt)
    }

    fn prompt(&mut self) -> Vec<Captured> {
        self.print(b"\x1b]7;file://host/tmp\x07\x1b]133;A\x07$ \x1b]133;B\x07")
    }

    fn run(&mut self, command: &str, output: &[u8], exit: i32) -> Vec<Captured> {
        let mut captured = self.prompt();
        captured.extend(
            self.print(format!("\x1b]633;E;{command}\x07{command}\r\n\x1b]133;C\x07").as_bytes()),
        );
        captured.extend(self.print(output));
        captured.extend(self.print(format!("\x1b]133;D;{exit}\x07").as_bytes()));
        captured
    }
}

fn run(text: &str, fg: u32, flags: u16) -> StyledRun {
    StyledRun {
        text: text.into(),
        fg,
        bg: 257,
        flgs: flags,
        cells: u16::try_from(text.chars().count()).unwrap(),
    }
}

fn styled_command(captured: &[Captured]) -> Option<Vec<StyledRun>> {
    captured.iter().find_map(|captured| match captured {
        Captured::BlockStarted { styled_command, .. } => Some(styled_command.clone()),
        _ => None,
    })?
}

fn submit(shell: &mut Shell, command: &str, drawn: &str) -> Vec<Captured> {
    shell.prompt();
    shell.print(format!("{drawn}\x1b]633;E;{command}\x07\r\n\x1b]133;C\x07").as_bytes())
}

fn text(line: &OutputLine) -> String {
    line.runs.iter().map(|run| run.text.as_str()).collect()
}

fn finished(captured: &[Captured]) -> (&Vec<OutputLine>, u32, Option<i32>) {
    captured
        .iter()
        .find_map(|captured| match captured {
            Captured::BlockFinished {
                lines,
                dropped,
                exit_code,
                ..
            } => Some((lines, *dropped, *exit_code)),
            _ => None,
        })
        .expect("a finished block")
}

#[test]
fn a_command_starts_a_block_and_its_finish_carries_the_output() {
    let mut shell = Shell::new(100);
    let captured = shell.run("echo hi", b"hi\r\n", 0);
    assert_eq!(captured[0], Captured::CwdChanged("/tmp".into()));
    assert_eq!(
        captured[1],
        Captured::BlockStarted {
            command: "echo hi".into(),
            cwd: "/tmp".into(),
            styled_command: Some(vec![run("echo hi", 256, 0)]),
        }
    );
    let (lines, dropped, exit_code) = finished(&captured);
    assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["hi"]);
    assert_eq!((dropped, exit_code), (0, Some(0)));
}

fn piped(captured: &[Captured]) -> Option<Piped> {
    captured.iter().find_map(|captured| match captured {
        Captured::BlockFinished { piped, .. } => piped.clone(),
        _ => None,
    })
}

#[test]
fn a_question_sent_as_a_command_starts_rides_on_that_block_only() {
    let mut shell = Shell::new(100);
    shell.prompt();
    shell
        .print(b"\x1b]633;E;ls | @ why?\x07\x1b]6973;piped;@;ls;why?\x07ls\r\n\x1b]133;C\x07a\r\n");
    let captured = shell.print(b"\x1b]133;D;0\x07");
    assert_eq!(
        piped(&captured),
        Some(Piped {
            prefix: "@".into(),
            command: "ls".into(),
            text: "why?".into(),
            cwd: "/tmp".into(),
        })
    );
    assert_eq!(piped(&shell.run("echo hi", b"hi\r\n", 0)), None);
}

#[test]
fn an_empty_enter_makes_no_block() {
    let mut shell = Shell::new(100);
    shell.prompt();
    let captured = shell.print(b"\r\n");
    assert!(captured.is_empty());
    assert!(shell.prompt().is_empty());
}

#[test]
fn output_with_no_trailing_newline_keeps_its_last_line() {
    let mut shell = Shell::new(100);
    let captured = shell.run("printf hi", b"hi", 0);
    let (lines, ..) = finished(&captured);
    assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["hi"]);
}

#[test]
fn the_cwd_is_reported_once_until_it_changes() {
    let mut shell = Shell::new(100);
    shell.run("true", b"", 0);
    let captured = shell.run("true", b"", 0);
    assert!(
        !captured
            .iter()
            .any(|captured| matches!(captured, Captured::CwdChanged(_)))
    );
}

#[test]
fn colors_survive_and_trailing_blanks_dont() {
    let mut shell = Shell::new(100);
    let captured = shell.run("ls", b"\x1b[31mred\x1b[0m plain\r\n", 1);
    let (lines, _, exit_code) = finished(&captured);
    assert_eq!(exit_code, Some(1));
    let runs = &lines[0].runs;
    assert_eq!(runs[0].text, "red");
    assert_ne!(runs[0].fg, runs[1].fg);
    assert_eq!(text(&lines[0]), "red plain");
}

#[test]
fn a_line_the_terminal_wrapped_says_so() {
    let mut shell = Shell::new(100);
    let captured = shell.run("cat", b"abcdefghijklmnopqrstuvwxyz\r\n", 0);
    let (lines, ..) = finished(&captured);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].wrapped);
    assert!(!lines[1].wrapped);
}

#[test]
fn output_that_scrolled_out_of_scrollback_is_counted_as_dropped() {
    let mut shell = Shell::new(10);
    let output: String = (0..30).map(|line| format!("{line}\r\n")).collect();
    let captured = shell.run("seq 30", output.as_bytes(), 0);
    let (lines, dropped, _) = finished(&captured);
    assert_eq!(lines.len() as u32 + dropped, 30);
    assert!(dropped > 0);
    assert_eq!(text(lines.last().unwrap()), "29");
}

#[test]
fn output_is_paged_by_a_thousand_lines_as_json_lines() {
    let mut shell = Shell::new(5_000);
    let output: String = (0..2_500).map(|line| format!("{line}\r\n")).collect();
    let captured = shell.run("seq 2500", output.as_bytes(), 0);
    let (lines, ..) = finished(&captured);
    let pages = pages(lines).unwrap();
    assert_eq!(pages.len(), 3);
    let first: Vec<OutputLine> = String::from_utf8(pages[0].clone())
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(first.len(), 1_000);
    assert_eq!(text(&first[999]), "999");
}

#[test]
fn the_command_keeps_the_colors_it_was_drawn_in_and_stops_before_the_right_prompt() {
    let mut shell = Shell::new(100);
    let captured = submit(
        &mut shell,
        "ls ~",
        "\x1b[32mls\x1b[0m \x1b[4m~\x1b[0m\x1b[15Guser@host",
    );
    assert_eq!(
        styled_command(&captured),
        Some(vec![run("ls", 2, 0), run(" ", 256, 0), run("~", 256, 8)])
    );
}

#[test]
fn a_command_drawn_across_two_rows_is_read_from_both() {
    let mut shell = Shell::new(100);
    let command = "echo abcdefghijklmnop";
    let captured = submit(&mut shell, command, command);
    let runs = styled_command(&captured).unwrap();
    assert_eq!(
        runs.iter().map(|run| run.text.as_str()).collect::<String>(),
        command
    );
}

#[test]
fn a_wide_character_keeps_its_spacer() {
    let mut shell = Shell::new(100);
    let captured = submit(&mut shell, "echo 中", "echo 中");
    let runs = styled_command(&captured).unwrap();
    assert_eq!(runs.iter().map(|run| run.cells).sum::<u16>(), 7);
}

#[test]
fn a_command_that_isnt_drawn_as_typed_has_no_colors() {
    let mut shell = Shell::new(100);
    assert_eq!(
        styled_command(&submit(&mut shell, "echo hi", "echo ho")),
        None
    );
    assert_eq!(
        styled_command(&submit(&mut shell, "echo 'a\nb'", "echo 'a")),
        None
    );
}

#[test]
fn a_capture_resumed_at_a_prompt_starts_the_next_block_in_the_folder_it_had() {
    let mut shell = Shell::new(100);
    shell.capture = Capture::resumed("/tmp".into(), false);
    let captured = shell.print(b"\x1b]633;E;ls\x07ls\r\n\x1b]133;C\x07a\r\n\x1b]133;D;0\x07");
    assert_eq!(
        captured[0],
        Captured::BlockStarted {
            command: "ls".into(),
            cwd: "/tmp".into(),
            styled_command: None,
        }
    );
    assert_eq!(finished(&captured).2, Some(0));
}

#[test]
fn a_capture_resumed_mid_command_finishes_that_block_with_what_it_saw() {
    let mut shell = Shell::new(100);
    shell.capture = Capture::resumed("/tmp".into(), true);
    let captured = shell.print(b"late\r\n\x1b]133;D;3\x07");
    let (lines, _, exit_code) = finished(&captured);
    assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), ["late"]);
    assert_eq!(exit_code, Some(3));
    assert!(
        !captured
            .iter()
            .any(|each| matches!(each, Captured::BlockStarted { .. }))
    );
}
