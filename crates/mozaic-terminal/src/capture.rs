use mozaic_vt::{Cell, Mark, Signal, VtEngine};

use crate::{OutputLine, StyledRun};

pub const PAGE_LINES: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub enum Captured {
    CwdChanged(String),
    BlockStarted {
        command: String,
        cwd: String,
        styled_command: Option<Vec<StyledRun>>,
    },
    BlockFinished {
        exit_code: Option<i32>,
        lines: Vec<OutputLine>,
        dropped: u32,
        piped: Option<Piped>,
    },
    InputWanted {
        prefix: String,
        cwd: String,
    },
    Input {
        prefix: String,
        text: String,
        cwd: String,
    },
    Cleared {
        cwd: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piped {
    pub prefix: String,
    pub command: String,
    pub text: String,
    pub cwd: String,
}

#[derive(Default)]
pub struct Capture {
    cwd: String,
    command: Option<String>,
    prompted: bool,
    input: Option<(i64, usize)>,
    output_start: Option<i64>,
    next_piped: Option<Piped>,
    piped: Option<Piped>,
}

impl Capture {
    pub fn resumed(cwd: String, running: bool) -> Self {
        Capture {
            cwd,
            prompted: !running,
            output_start: running.then_some(0),
            ..Capture::default()
        }
    }

    pub fn marks(&mut self, marks: &[Mark], vt: &dyn VtEngine) -> Vec<Captured> {
        marks
            .iter()
            .filter_map(|mark| self.mark(mark, vt))
            .collect()
    }

    fn mark(&mut self, mark: &Mark, vt: &dyn VtEngine) -> Option<Captured> {
        match &mark.signal {
            Signal::Cwd(cwd) if *cwd != self.cwd => {
                self.cwd.clone_from(cwd);
                Some(Captured::CwdChanged(cwd.clone()))
            }
            Signal::PromptStart => {
                self.prompted = true;
                self.command = None;
                self.input = None;
                None
            }
            Signal::InputStart => {
                self.input = Some((mark.line, mark.column));
                None
            }
            Signal::CommandLine(command) => {
                self.command = Some(command.clone());
                None
            }
            Signal::OutputStart if self.prompted => {
                self.prompted = false;
                self.output_start = Some(mark.line);
                self.piped = self.next_piped.take();
                let command = self.command.take().unwrap_or_default();
                let styled_command = self
                    .input
                    .take()
                    .and_then(|input| styled_command(vt, input, &command));
                Some(Captured::BlockStarted {
                    command,
                    cwd: self.cwd.clone(),
                    styled_command,
                })
            }
            Signal::CommandFinished { exit } => {
                let start = self.output_start.take()?;
                let end = if mark.column == 0 {
                    mark.line
                } else {
                    mark.line + 1
                };
                let (lines, dropped) = capture(vt, start, end);
                Some(Captured::BlockFinished {
                    exit_code: *exit,
                    lines,
                    dropped,
                    piped: self.piped.take(),
                })
            }
            Signal::InputWanted(prefix) => Some(Captured::InputWanted {
                prefix: prefix.clone(),
                cwd: self.cwd.clone(),
            }),
            Signal::Input { prefix, text } => Some(Captured::Input {
                prefix: prefix.clone(),
                text: text.clone(),
                cwd: self.cwd.clone(),
            }),
            Signal::Piped {
                prefix,
                command,
                text,
            } => {
                self.next_piped = Some(Piped {
                    prefix: prefix.clone(),
                    command: command.clone(),
                    text: text.clone(),
                    cwd: self.cwd.clone(),
                });
                None
            }
            Signal::Clear => Some(Captured::Cleared {
                cwd: self.cwd.clone(),
            }),
            Signal::Cwd(_) | Signal::OutputStart | Signal::EmptyInput(_) => None,
        }
    }
}

fn capture(vt: &dyn VtEngine, start: i64, end: i64) -> (Vec<OutputLine>, u32) {
    let mut lines = Vec::new();
    let mut dropped = 0;
    for line in start..end {
        match vt.row(line) {
            Some(cells) => lines.push(output_line(&cells)),
            None => dropped += 1,
        }
    }
    (lines, dropped)
}

fn styled_command(
    vt: &dyn VtEngine,
    (line, column): (i64, usize),
    command: &str,
) -> Option<Vec<StyledRun>> {
    if command.is_empty() || command.contains('\n') {
        return None;
    }
    let mut wanted = command.chars().peekable();
    let mut cells = Vec::new();
    let (mut line, mut column) = (line, column);
    let mut row = vt.row(line)?;
    while wanted.peek().is_some() {
        let Some(cell) = row.get(column) else {
            if !row.last().is_some_and(Cell::wrapped) {
                return None;
            }
            line += 1;
            column = 0;
            row = vt.row(line)?;
            continue;
        };
        column += 1;
        if !cell.spacer() {
            for expected in std::iter::once(cell.c).chain(cell.zerowidth.iter().copied()) {
                if wanted.next() != Some(expected) {
                    return None;
                }
            }
        }
        cells.push(cell.clone());
    }
    cells.extend(row.get(column).filter(|cell| cell.spacer()).cloned());
    Some(styled(&cells))
}

fn styled(cells: &[Cell]) -> Vec<StyledRun> {
    mozaic_vt::runs(cells)
        .into_iter()
        .map(|run| StyledRun {
            text: run.text,
            fg: run.fg,
            bg: run.bg,
            flgs: run.flags,
            cells: run.cells,
        })
        .collect()
}

fn output_line(cells: &[Cell]) -> OutputLine {
    let wrapped = cells.last().is_some_and(Cell::wrapped);
    let kept = cells.len() - cells.iter().rev().take_while(|cell| cell.blank()).count();
    OutputLine {
        runs: styled(&cells[..kept]),
        wrapped,
    }
}

pub fn pages(lines: &[OutputLine]) -> serde_json::Result<Vec<Vec<u8>>> {
    lines
        .chunks(PAGE_LINES)
        .map(|page| {
            let mut bytes = Vec::new();
            for line in page {
                serde_json::to_writer(&mut bytes, line)?;
                bytes.push(b'\n');
            }
            Ok(bytes)
        })
        .collect()
}
