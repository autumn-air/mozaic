use std::time::Duration;

use alacritty_terminal::term::TermMode;
use p1_vt::blocks::Block;
use p1_vt::frame;
use p1_vt::keys::{Key, Mods};
use p1_vt::osc::Signal;
use p1_vt::session::Session;
use p1_vt::zsh_with_integration;

const WAIT: Duration = Duration::from_secs(10);

fn start(rows: u16) -> Session {
    let session = Session::spawn(zsh_with_integration(), 80, rows).unwrap();
    session.wait_until("first prompt", WAIT, |s| s.count(&Signal::InputStart) > 0).unwrap();
    session
}

fn prompt_lines(session: &Session) -> Vec<i64> {
    session.marks().iter().filter(|m| m.signal == Signal::PromptStart).map(|m| m.line).collect()
}

fn assert_prompt_drawn_at_every_mark(session: &Session) {
    for line in prompt_lines(session) {
        let text = session.line_text(line);
        assert!(text.starts_with("mz "), "prompt mark on line {line} points at {text:?}");
    }
}

#[test]
fn a_command_becomes_one_block_with_its_output_and_exit_code() {
    let s = start(24);
    let block = s.run("echo hi").unwrap();
    assert_eq!(block.command.as_deref(), Some("echo hi"));
    assert_eq!(block.exit, Some(0));
    assert_eq!(s.output(&block), vec!["hi"]);
    assert!(s.line_text(block.prompt_line).starts_with("mz ~ % echo hi"));
    assert_prompt_drawn_at_every_mark(&s);
}

#[test]
fn exit_codes_are_reported() {
    let s = start(24);
    assert_eq!(s.run("false").unwrap().exit, Some(1));
    assert_eq!(s.run("sh -c 'exit 3'").unwrap().exit, Some(3));
    assert_eq!(s.run("true").unwrap().exit, Some(0));
}

#[test]
fn output_without_a_trailing_newline_does_not_shift_the_next_prompt_mark() {
    let s = start(24);
    let block = s.run("printf foo").unwrap();
    assert_eq!(s.output(&block).first().map(String::as_str), Some("foo"));
    assert_prompt_drawn_at_every_mark(&s);
}

#[test]
fn marks_stay_on_the_right_lines_after_output_scrolls_into_history() {
    let s = start(10);
    let before = s.run("echo before").unwrap();
    let seq = s.run("seq 1 100").unwrap();
    let after = s.run("echo after").unwrap();
    let output = s.output(&seq);
    assert_eq!(output.len(), 100);
    assert_eq!((output[0].as_str(), output[99].as_str()), ("1", "100"));
    assert_eq!(s.output(&before), vec!["before"]);
    assert_eq!(s.output(&after), vec!["after"]);
    assert_prompt_drawn_at_every_mark(&s);
}

#[test]
fn command_text_survives_semicolons_and_backslashes() {
    let s = start(24);
    let block = s.run(r"echo a; print -r -- 'b\c'").unwrap();
    assert_eq!(block.command.as_deref(), Some(r"echo a; print -r -- 'b\c'"));
    assert_eq!(s.output(&block), vec!["a", r"b\c"]);
}

#[test]
fn cwd_follows_cd() {
    let s = start(24);
    s.run("cd /tmp").unwrap();
    let block = s.run("pwd").unwrap();
    assert_eq!(block.cwd.as_deref(), Some("/tmp"));
}

#[test]
fn empty_enter_makes_no_block() {
    let s = start(24);
    let prompts = s.count(&Signal::InputStart);
    s.key(Key::Enter, Mods::NONE).unwrap();
    s.wait_until("second prompt", WAIT, |s| s.count(&Signal::InputStart) > prompts).unwrap();
    assert!(s.blocks().is_empty());
}

#[test]
fn ctrl_c_interrupts_a_running_command() {
    let s = start(24);
    let prompts = s.count(&Signal::InputStart);
    s.type_text("sleep 30").unwrap();
    s.key(Key::Enter, Mods::NONE).unwrap();
    s.wait_until("sleep to start", WAIT, |s| s.blocks().iter().any(|b| !b.finished())).unwrap();
    s.key(Key::Char('c'), Mods::CTRL).unwrap();
    s.wait_until("prompt after ^C", WAIT, |s| s.count(&Signal::InputStart) > prompts).unwrap();
    assert_eq!(s.finished_blocks().last().and_then(|b| b.exit), Some(130));
}

#[test]
fn vim_runs_on_the_alternate_screen_and_takes_application_cursor_keys() {
    let s = start(24);
    let prompts = s.count(&Signal::InputStart);
    s.type_text("vim -u NONE -N").unwrap();
    s.key(Key::Enter, Mods::NONE).unwrap();
    s.wait_until("vim to open", WAIT, |s| s.mode().contains(TermMode::ALT_SCREEN) && s.screen()[1] == "~").unwrap();

    s.type_text("i").unwrap();
    s.wait_until("insert mode", WAIT, |s| s.screen().last().unwrap().contains("INSERT")).unwrap();
    s.type_text("abc").unwrap();
    s.key(Key::Escape, Mods::NONE).unwrap();
    s.wait_until("normal mode", WAIT, |s| !s.screen().last().unwrap().contains("INSERT")).unwrap();
    assert!(s.mode().contains(TermMode::APP_CURSOR), "vim should have enabled application cursor keys");
    s.key(Key::Left, Mods::NONE).unwrap();
    s.type_text("x").unwrap();
    s.wait_until("x to delete b", WAIT, |s| s.screen()[0] == "ac").unwrap();

    s.type_text(":q!").unwrap();
    s.key(Key::Enter, Mods::NONE).unwrap();
    s.wait_until("vim to exit", WAIT, |s| s.count(&Signal::InputStart) > prompts).unwrap();
    assert!(!s.mode().contains(TermMode::ALT_SCREEN));
    let block: Block = s.finished_blocks().pop().unwrap();
    assert_eq!((block.command.as_deref(), block.exit), (Some("vim -u NONE -N"), Some(0)));
    assert_prompt_drawn_at_every_mark(&s);
}

#[test]
fn frames_carry_only_damaged_lines_and_round_trip() {
    let s = start(24);
    let first = s.frame();
    assert!(first.full);
    assert_eq!(frame::decode(&frame::encode(&first)).unwrap(), first);

    s.run("echo framed").unwrap();
    let update = s.frame();
    assert!(!update.full);
    assert!(update.lines.len() < 24, "expected partial damage, got {} lines", update.lines.len());
    assert!(update.lines.iter().any(|l| l.text().ends_with("framed")));
    assert_eq!(frame::decode(&frame::encode(&update)).unwrap(), update);
}
