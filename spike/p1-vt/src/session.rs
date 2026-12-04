use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Processor, Rgb};
use anyhow::{bail, Context};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

use crate::blocks::{self, Block, Mark};
use crate::frame::{self, Frame, FrameCell, FrameEncoder};
use crate::keys::{self, Key, Mods};
use crate::osc::{OscScanner, Signal};

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

#[derive(Clone)]
pub struct PtyResponder {
    writer: SharedWriter,
}

impl EventListener for PtyResponder {
    fn send_event(&self, event: Event) {
        let reply = match event {
            Event::PtyWrite(text) => text,
            Event::ColorRequest(index, format) => format(default_color(index)),
            _ => return,
        };
        let mut writer = self.writer.lock().unwrap();
        let _ = writer.write_all(reply.as_bytes());
        let _ = writer.flush();
    }
}

fn default_color(index: usize) -> Rgb {
    match index {
        256 => Rgb { r: 0x4c, g: 0x4f, b: 0x69 },
        257 => Rgb { r: 0xef, g: 0xf1, b: 0xf5 },
        _ => Rgb { r: 0x80, g: 0x80, b: 0x80 },
    }
}

pub type CapturedOutput = Vec<Vec<FrameCell>>;
type Outputs = Arc<Mutex<std::collections::HashMap<usize, CapturedOutput>>>;

const MAX_CAPTURED_LINES: i64 = 5000;

pub struct Session {
    term: Arc<Mutex<Term<PtyResponder>>>,
    marks: Arc<Mutex<Vec<Mark>>>,
    outputs: Outputs,
    frames: Mutex<FrameEncoder>,
    closed: Arc<std::sync::atomic::AtomicBool>,
    writer: SharedWriter,
    child: Box<dyn Child + Send + Sync>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    _reader: JoinHandle<()>,
}

impl Session {
    pub fn spawn(command: CommandBuilder, columns: u16, rows: u16) -> anyhow::Result<Self> {
        let pair = native_pty_system().openpty(PtySize { rows, cols: columns, pixel_width: 0, pixel_height: 0 })?;
        let child = pair.slave.spawn_command(command)?;
        drop(pair.slave);
        let writer: SharedWriter = Arc::new(Mutex::new(pair.master.take_writer()?));
        let responder = PtyResponder { writer: writer.clone() };
        let size = TermSize::new(columns as usize, rows as usize);
        let term = Arc::new(Mutex::new(Term::new(Config::default(), &size, responder)));
        let marks = Arc::new(Mutex::new(Vec::new()));
        let outputs: Outputs = Arc::default();
        let closed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = spawn_reader(pair.master.try_clone_reader()?, term.clone(), marks.clone(), outputs.clone(), closed.clone());
        Ok(Self { term, marks, outputs, frames: Mutex::default(), closed, writer, child, master: Mutex::new(pair.master), _reader: reader })
    }

    pub fn write(&self, bytes: &[u8]) -> anyhow::Result<()> {
        let mut writer = self.writer.lock().unwrap();
        writer.write_all(bytes)?;
        Ok(writer.flush()?)
    }

    pub fn key(&self, key: Key, mods: Mods) -> anyhow::Result<()> {
        let mode = *self.term.lock().unwrap().mode();
        self.write(&keys::encode(key, mods, mode))
    }

    pub fn type_text(&self, text: &str) -> anyhow::Result<()> {
        text.chars().try_for_each(|c| self.key(Key::Char(c), Mods::NONE))
    }

    pub fn mode(&self) -> TermMode {
        *self.term.lock().unwrap().mode()
    }

    pub fn marks(&self) -> Vec<Mark> {
        self.marks.lock().unwrap().clone()
    }

    pub fn count(&self, signal: &Signal) -> usize {
        self.marks.lock().unwrap().iter().filter(|m| &m.signal == signal).count()
    }

    pub fn blocks(&self) -> Vec<Block> {
        blocks::assemble(&self.marks())
    }

    pub fn finished_blocks(&self) -> Vec<Block> {
        self.blocks().into_iter().filter(Block::finished).collect()
    }

    pub fn line_text(&self, absolute_line: i64) -> String {
        let term = self.term.lock().unwrap();
        let line = absolute_line - term.grid().history_size() as i64;
        row_text(&term, line as i32)
    }

    pub fn reset_frames(&self) {
        *self.frames.lock().unwrap() = FrameEncoder::default();
    }

    pub fn closed(&self) -> bool {
        self.closed.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn take_output(&self, finished_mark: usize) -> Option<CapturedOutput> {
        self.outputs.lock().unwrap().remove(&finished_mark)
    }

    pub fn cells(&self, absolute_line: i64) -> Option<Vec<FrameCell>> {
        let term = self.term.lock().unwrap();
        let line = absolute_line - term.grid().history_size() as i64;
        if line < -(term.grid().history_size() as i64) || line >= term.screen_lines() as i64 {
            return None;
        }
        let row = &term.grid()[Line(line as i32)];
        Some((0..term.columns()).map(|c| frame::frame_cell(&row[Column(c)])).collect())
    }

    pub fn viewport_row(&self, absolute_line: i64) -> i64 {
        absolute_line - self.term.lock().unwrap().grid().history_size() as i64
    }

    pub fn output(&self, block: &Block) -> Vec<String> {
        block.output_lines().map(|line| self.line_text(line)).collect()
    }

    pub fn screen(&self) -> Vec<String> {
        let term = self.term.lock().unwrap();
        (0..term.screen_lines() as i32).map(|line| row_text(&term, line)).collect()
    }

    pub fn resize(&self, columns: u16, rows: u16) -> anyhow::Result<()> {
        self.master.lock().unwrap().resize(PtySize { rows, cols: columns, pixel_width: 0, pixel_height: 0 })?;
        self.term.lock().unwrap().resize(TermSize::new(columns as usize, rows as usize));
        Ok(())
    }

    pub fn frame(&self) -> Frame {
        self.frames.lock().unwrap().capture(&mut self.term.lock().unwrap())
    }

    pub fn wait_until(&self, what: &str, timeout: Duration, ready: impl Fn(&Session) -> bool) -> anyhow::Result<()> {
        let deadline = Instant::now() + timeout;
        while !ready(self) {
            if Instant::now() > deadline {
                bail!("timed out waiting for {what}\nscreen:\n{}", self.screen().join("\n"));
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    pub fn run(&self, command: &str) -> anyhow::Result<Block> {
        let prompts = self.count(&Signal::InputStart);
        self.type_text(command)?;
        self.key(Key::Enter, Mods::NONE)?;
        self.wait_until(command, Duration::from_secs(10), |s| s.count(&Signal::InputStart) > prompts)?;
        self.finished_blocks().pop().context("no finished block")
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn row_text(term: &Term<PtyResponder>, line: i32) -> String {
    let row = &term.grid()[Line(line)];
    (0..term.columns()).map(|c| row[Column(c)].c).collect::<String>().trim_end().to_owned()
}

fn spawn_reader(
    mut reader: Box<dyn Read + Send>,
    term: Arc<Mutex<Term<PtyResponder>>>,
    marks: Arc<Mutex<Vec<Mark>>>,
    outputs: Outputs,
    closed: Arc<std::sync::atomic::AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut processor: Processor = Processor::new();
        let mut scanner = OscScanner::default();
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            let n = match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let mut term = term.lock().unwrap();
            let mut marks = marks.lock().unwrap();
            let mut outputs = outputs.lock().unwrap();
            feed(&buf[..n], &mut scanner, &mut processor, &mut term, &mut marks, &mut outputs);
        }
        closed.store(true, std::sync::atomic::Ordering::Relaxed);
    })
}

fn capture(term: &Term<PtyResponder>, start: i64, end: i64) -> CapturedOutput {
    let history = term.grid().history_size() as i64;
    (start..end)
        .map(|absolute| absolute - history)
        .filter(|&line| line >= -history && line < term.screen_lines() as i64)
        .map(|line| {
            let row = &term.grid()[Line(line as i32)];
            (0..term.columns()).map(|c| frame::frame_cell(&row[Column(c)])).collect()
        })
        .collect()
}

fn feed(
    bytes: &[u8],
    scanner: &mut OscScanner,
    processor: &mut Processor,
    term: &mut Term<PtyResponder>,
    marks: &mut Vec<Mark>,
    outputs: &mut std::collections::HashMap<usize, CapturedOutput>,
) {
    let mut start = 0;
    for (i, &byte) in bytes.iter().enumerate() {
        if let Some(signal) = scanner.push(byte) {
            processor.advance(term, &bytes[start..=i]);
            start = i + 1;
            let grid = term.grid();
            let cursor = grid.cursor.point;
            let mark = Mark { line: grid.history_size() as i64 + cursor.line.0 as i64, column: cursor.column.0, signal };
            if matches!(mark.signal, Signal::CommandFinished { .. }) {
                if let Some(start) = marks.iter().rev().find(|m| m.signal == Signal::OutputStart).map(|m| m.line) {
                    let end = if mark.column == 0 { mark.line } else { mark.line + 1 };
                    outputs.insert(marks.len(), capture(term, start.max(end - MAX_CAPTURED_LINES), end));
                }
            }
            marks.push(mark);
        }
    }
    processor.advance(term, &bytes[start..]);
}
