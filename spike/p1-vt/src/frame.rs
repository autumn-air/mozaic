use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::{Term, TermDamage, TermMode};
use alacritty_terminal::vte::ansi::Color;
use anyhow::{bail, Context};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub columns: u16,
    pub rows: u16,
    pub cursor_line: u16,
    pub cursor_column: u16,
    pub cursor_visible: bool,
    pub alt_screen: bool,
    pub full: bool,
    pub lines: Vec<LineUpdate>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineUpdate {
    pub line: u16,
    pub left: u16,
    pub cells: Vec<FrameCell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameCell {
    pub c: char,
    pub fg: u32,
    pub bg: u32,
    pub flags: u16,
}

impl LineUpdate {
    pub fn text(&self) -> String {
        self.cells.iter().map(|cell| cell.c).collect::<String>().trim_end().to_owned()
    }
}

#[derive(Default)]
pub struct FrameEncoder {
    previous: Vec<Vec<FrameCell>>,
}

impl FrameEncoder {
    pub fn capture<T: EventListener>(&mut self, term: &mut Term<T>) -> Frame {
        let (columns, rows) = (term.columns(), term.screen_lines());
        let full = self.previous.len() != rows || self.previous.first().is_some_and(|row| row.len() != columns);
        if full {
            self.previous = vec![Vec::new(); rows];
        }
        let damaged: Vec<usize> = match term.damage() {
            TermDamage::Full => (0..rows).collect(),
            TermDamage::Partial(lines) => lines.map(|d| d.line).collect(),
        };
        let grid = term.grid();
        let offset = grid.display_offset() as i32;
        let mut lines = Vec::new();
        for line in damaged {
            let row = &grid[Line(line as i32 - offset)];
            let cells: Vec<FrameCell> = (0..columns).map(|column| frame_cell(&row[Column(column)])).collect();
            if self.previous[line] != cells {
                self.previous[line] = cells.clone();
                lines.push(LineUpdate { line: line as u16, left: 0, cells });
            }
        }
        let cursor = grid.cursor.point;
        let mode = *term.mode();
        term.reset_damage();
        Frame {
            columns: columns as u16,
            rows: rows as u16,
            cursor_line: cursor.line.0.max(0) as u16,
            cursor_column: cursor.column.0 as u16,
            cursor_visible: mode.contains(TermMode::SHOW_CURSOR),
            alt_screen: mode.contains(TermMode::ALT_SCREEN),
            full,
            lines,
        }
    }
}

pub fn frame_cell(cell: &Cell) -> FrameCell {
    FrameCell { c: cell.c, fg: pack_color(cell.fg), bg: pack_color(cell.bg), flags: cell.flags.bits() }
}

fn pack_color(color: Color) -> u32 {
    match color {
        Color::Named(named) => named as u32,
        Color::Indexed(index) => 1 << 24 | index as u32,
        Color::Spec(rgb) => 2 << 24 | (rgb.r as u32) << 16 | (rgb.g as u32) << 8 | rgb.b as u32,
    }
}

const CURSOR_VISIBLE: u8 = 1;
const ALT_SCREEN: u8 = 2;
const FULL: u8 = 4;

pub fn encode(frame: &Frame) -> Vec<u8> {
    let mut out = Vec::new();
    for value in [frame.columns, frame.rows, frame.cursor_line, frame.cursor_column] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    let flags = CURSOR_VISIBLE * frame.cursor_visible as u8 + ALT_SCREEN * frame.alt_screen as u8 + FULL * frame.full as u8;
    out.push(flags);
    out.extend_from_slice(&(frame.lines.len() as u16).to_le_bytes());
    for line in &frame.lines {
        out.extend_from_slice(&line.line.to_le_bytes());
        out.extend_from_slice(&line.left.to_le_bytes());
        out.extend_from_slice(&(line.cells.len() as u16).to_le_bytes());
        for cell in &line.cells {
            out.extend_from_slice(&(cell.c as u32).to_le_bytes());
            out.extend_from_slice(&cell.fg.to_le_bytes());
            out.extend_from_slice(&cell.bg.to_le_bytes());
            out.extend_from_slice(&cell.flags.to_le_bytes());
        }
    }
    out
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> anyhow::Result<[u8; N]> {
        if self.bytes.len() < N {
            bail!("frame truncated");
        }
        let (head, tail) = self.bytes.split_at(N);
        self.bytes = tail;
        Ok(head.try_into()?)
    }

    fn u8(&mut self) -> anyhow::Result<u8> {
        Ok(self.take::<1>()?[0])
    }

    fn u16(&mut self) -> anyhow::Result<u16> {
        Ok(u16::from_le_bytes(self.take()?))
    }

    fn u32(&mut self) -> anyhow::Result<u32> {
        Ok(u32::from_le_bytes(self.take()?))
    }
}

pub fn decode(bytes: &[u8]) -> anyhow::Result<Frame> {
    let mut r = Reader { bytes };
    let (columns, rows, cursor_line, cursor_column) = (r.u16()?, r.u16()?, r.u16()?, r.u16()?);
    let flags = r.u8()?;
    let line_count = r.u16()?;
    let mut lines = Vec::with_capacity(line_count as usize);
    for _ in 0..line_count {
        let (line, left, cell_count) = (r.u16()?, r.u16()?, r.u16()?);
        let mut cells = Vec::with_capacity(cell_count as usize);
        for _ in 0..cell_count {
            let c = char::from_u32(r.u32()?).context("invalid char in frame")?;
            cells.push(FrameCell { c, fg: r.u32()?, bg: r.u32()?, flags: r.u16()? });
        }
        lines.push(LineUpdate { line, left, cells });
    }
    if !r.bytes.is_empty() {
        bail!("{} trailing bytes after frame", r.bytes.len());
    }
    Ok(Frame {
        columns,
        rows,
        cursor_line,
        cursor_column,
        cursor_visible: flags & CURSOR_VISIBLE != 0,
        alt_screen: flags & ALT_SCREEN != 0,
        full: flags & FULL != 0,
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Frame {
        let cell = |c| FrameCell { c, fg: 2 << 24 | 0x11_22_33, bg: 257, flags: 0b11 };
        Frame {
            columns: 80,
            rows: 24,
            cursor_line: 3,
            cursor_column: 7,
            cursor_visible: true,
            alt_screen: false,
            full: false,
            lines: vec![
                LineUpdate { line: 0, left: 0, cells: "hi é".chars().map(cell).collect() },
                LineUpdate { line: 23, left: 70, cells: vec![cell('🙂')] },
            ],
        }
    }

    #[test]
    fn frames_round_trip() {
        assert_eq!(decode(&encode(&sample())).unwrap(), sample());
    }

    #[test]
    fn truncated_and_padded_frames_are_rejected() {
        let bytes = encode(&sample());
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        let mut padded = bytes;
        padded.push(0);
        assert!(decode(&padded).is_err());
    }
}
