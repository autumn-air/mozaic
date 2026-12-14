use std::sync::{Arc, Mutex, PoisonError};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Cell as AlacrittyCell;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term, TermDamage, TermMode};
use alacritty_terminal::vte::ansi::{Color, Processor, Rgb};

use crate::frame::{Cell, Cursor, Snapshot};
use crate::osc::{PreParser, Seen};
use crate::{Mode, MouseMode, Signal};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub line: i64,
    pub column: usize,
    pub signal: Signal,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fed {
    pub marks: Vec<Mark>,
    pub replies: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub foreground: (u8, u8, u8),
    pub background: (u8, u8, u8),
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            foreground: (0x4c, 0x4f, 0x69),
            background: (0xef, 0xf1, 0xf5),
        }
    }
}

pub trait VtEngine {
    fn feed(&mut self, bytes: &[u8]) -> Fed;
    fn resize(&mut self, columns: u16, rows: u16);
    fn mode(&self) -> Mode;
    fn snapshot(&mut self) -> Snapshot;
    fn screen(&self) -> Snapshot;
    fn row(&self, line: i64) -> Option<Vec<Cell>>;
    fn set_palette(&mut self, palette: Palette);
    fn synchronizing(&self) -> bool;
}

#[derive(Clone)]
struct Replies {
    bytes: Arc<Mutex<Vec<u8>>>,
    palette: Arc<Mutex<Palette>>,
}

impl EventListener for Replies {
    fn send_event(&self, event: Event) {
        let reply = match event {
            Event::PtyWrite(text) => text,
            Event::ColorRequest(index, format) => {
                let palette = *self.palette.lock().unwrap_or_else(PoisonError::into_inner);
                let (r, g, b) = match index {
                    256 => palette.foreground,
                    257 => palette.background,
                    _ => return,
                };
                format(Rgb { r, g, b })
            }
            _ => return,
        };
        self.bytes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(reply.as_bytes());
    }
}

const SPARE_LINES: usize = 1024;

pub struct Alacritty {
    term: Term<Replies>,
    processor: Processor,
    pre_parser: PreParser,
    replies: Replies,
    synchronizing: bool,
    scrollback: usize,
    trimmed: i64,
    prompt: Option<i64>,
    empty_input: bool,
    input_reported: bool,
}

impl Alacritty {
    pub fn new(columns: u16, rows: u16, scrollback: usize) -> Self {
        Self::with(columns, rows, scrollback, PreParser::default())
    }

    pub fn signed(columns: u16, rows: u16, scrollback: usize, token: &str) -> Self {
        Self::with(columns, rows, scrollback, PreParser::signed(token))
    }

    fn with(columns: u16, rows: u16, scrollback: usize, pre_parser: PreParser) -> Self {
        let replies = Replies {
            bytes: Arc::default(),
            palette: Arc::default(),
        };
        let config = Config {
            scrolling_history: scrollback + SPARE_LINES,
            ..Config::default()
        };
        let size = TermSize::new(usize::from(columns), usize::from(rows));
        Alacritty {
            term: Term::new(config, &size, replies.clone()),
            processor: Processor::new(),
            pre_parser,
            replies,
            synchronizing: false,
            scrollback,
            trimmed: 0,
            prompt: None,
            empty_input: false,
            input_reported: false,
        }
    }

    fn advance(&mut self, bytes: &[u8]) {
        for piece in bytes.chunks(SPARE_LINES) {
            self.processor.advance(&mut self.term, piece);
            self.trim();
        }
    }

    fn trim(&mut self) {
        let history = self.term.grid().history_size();
        if history > self.scrollback {
            self.trimmed += (history - self.scrollback) as i64;
            let grid = self.term.grid_mut();
            grid.update_history(self.scrollback);
            grid.update_history(self.scrollback + SPARE_LINES);
        }
    }

    fn line_id(&self) -> i64 {
        let grid = self.term.grid();
        self.trimmed + grid.history_size() as i64 + i64::from(grid.cursor.point.line.0)
    }

    fn live_top(&self, alt_screen: bool) -> u16 {
        let grid = self.term.grid();
        let Some(prompt) = self.prompt.filter(|_| !alt_screen) else {
            return 0;
        };
        let row = prompt - self.trimmed - grid.history_size() as i64 + grid.display_offset() as i64;
        let last = self.term.screen_lines() as i64 - 1;
        u16::try_from(row.clamp(0, last.max(0))).unwrap_or(0)
    }

    fn cells(&self, line: Line) -> Vec<Cell> {
        let row = &self.term.grid()[line];
        (0..self.term.columns())
            .map(|column| cell(&row[Column(column)]))
            .collect()
    }

    fn snapshot_of(&self, lines: impl Iterator<Item = usize>) -> Snapshot {
        let grid = self.term.grid();
        let offset = grid.display_offset() as i32;
        let mode = *self.term.mode();
        let point = grid.cursor.point;
        let alt_screen = mode.contains(TermMode::ALT_SCREEN);
        Snapshot {
            columns: self.term.columns() as u16,
            rows: self.term.screen_lines() as u16,
            cursor: Cursor {
                line: u16::try_from(point.line.0.max(0)).unwrap_or(0),
                column: u16::try_from(point.column.0).unwrap_or(u16::MAX),
                visible: mode.contains(TermMode::SHOW_CURSOR),
            },
            alt_screen,
            live_top: self.live_top(alt_screen),
            mouse: self.mode().mouse,
            empty_input: self.empty_input,
            input_reported: false,
            lines: lines
                .map(|line| (line as u16, self.cells(Line(line as i32 - offset))))
                .collect(),
        }
    }
}

impl VtEngine for Alacritty {
    fn feed(&mut self, bytes: &[u8]) -> Fed {
        let mut marks = Vec::new();
        let mut start = 0;
        for (at, &byte) in bytes.iter().enumerate() {
            let Some(seen) = self.pre_parser.push(byte) else {
                continue;
            };
            self.advance(&bytes[start..=at]);
            start = at + 1;
            match seen {
                Seen::Signal(signal) => {
                    let line = self.line_id();
                    match signal {
                        Signal::PromptStart => self.prompt = Some(line),
                        Signal::EmptyInput(empty) => {
                            self.empty_input = empty;
                            self.input_reported = true;
                        }
                        Signal::OutputStart => self.empty_input = false,
                        _ => {}
                    }
                    marks.push(Mark {
                        line,
                        column: self.term.grid().cursor.point.column.0,
                        signal,
                    });
                }
                Seen::SyncBegin => {
                    self.processor.stop_sync(&mut self.term);
                    self.synchronizing = true;
                }
                Seen::SyncEnd => self.synchronizing = false,
            }
        }
        self.advance(&bytes[start..]);
        let replies = std::mem::take(
            &mut *self
                .replies
                .bytes
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        Fed { marks, replies }
    }

    fn resize(&mut self, columns: u16, rows: u16) {
        if usize::from(columns) != self.term.columns() {
            self.prompt = None;
        }
        self.term
            .resize(TermSize::new(usize::from(columns), usize::from(rows)));
    }

    fn mode(&self) -> Mode {
        let mode = *self.term.mode();
        Mode {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            line_feed_new_line: mode.contains(TermMode::LINE_FEED_NEW_LINE),
            mouse: if mode.contains(TermMode::MOUSE_MOTION) {
                MouseMode::Motion
            } else if mode.contains(TermMode::MOUSE_DRAG) {
                MouseMode::Drag
            } else if mode.contains(TermMode::MOUSE_REPORT_CLICK) {
                MouseMode::Clicks
            } else {
                MouseMode::Off
            },
            sgr_mouse: mode.contains(TermMode::SGR_MOUSE),
            alt_screen: mode.contains(TermMode::ALT_SCREEN),
            alternate_scroll: mode.contains(TermMode::ALTERNATE_SCROLL),
            show_cursor: mode.contains(TermMode::SHOW_CURSOR),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
        }
    }

    fn snapshot(&mut self) -> Snapshot {
        let damaged: Vec<usize> = match self.term.damage() {
            TermDamage::Full => (0..self.term.screen_lines()).collect(),
            TermDamage::Partial(lines) => lines.map(|damage| damage.line).collect(),
        };
        self.term.reset_damage();
        Snapshot {
            input_reported: std::mem::take(&mut self.input_reported),
            ..self.snapshot_of(damaged.into_iter())
        }
    }

    fn screen(&self) -> Snapshot {
        self.snapshot_of(0..self.term.screen_lines())
    }

    fn row(&self, line: i64) -> Option<Vec<Cell>> {
        let history = self.term.grid().history_size() as i64;
        let line = line - self.trimmed - history;
        (line >= -history && line < self.term.screen_lines() as i64)
            .then(|| self.cells(Line(line as i32)))
    }

    fn set_palette(&mut self, palette: Palette) {
        *self
            .replies
            .palette
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = palette;
    }

    fn synchronizing(&self) -> bool {
        self.synchronizing
    }
}

fn cell(cell: &AlacrittyCell) -> Cell {
    Cell {
        c: cell.c,
        zerowidth: cell.zerowidth().map(<[char]>::to_vec).unwrap_or_default(),
        fg: color(cell.fg),
        bg: color(cell.bg),
        flags: cell.flags.bits(),
    }
}

fn color(color: Color) -> u32 {
    match color {
        Color::Named(named) => named as u32,
        Color::Indexed(index) => 1 << 24 | u32::from(index),
        Color::Spec(rgb) => {
            2 << 24 | u32::from(rgb.r) << 16 | u32::from(rgb.g) << 8 | u32::from(rgb.b)
        }
    }
}
