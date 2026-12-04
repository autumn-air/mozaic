use anyhow::{Context, bail};

use crate::MouseMode;

const VERSION: u8 = 3;
const CURSOR_VISIBLE: u8 = 1;
const ALT_SCREEN: u8 = 2;
const FULL: u8 = 4;
const EMPTY_INPUT: u8 = 32;
const MOUSE_SHIFT: u8 = 3;
const MOUSE_BITS: u8 = 0b11;
const WRAPLINE: u16 = 0b1_0000;
const WIDE_CHAR_SPACER: u16 = 0b100_0000;
const LEADING_WIDE_CHAR_SPACER: u16 = 0b100_0000_0000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub c: char,
    pub zerowidth: Vec<char>,
    pub fg: u32,
    pub bg: u32,
    pub flags: u16,
}

const BACKGROUND: u32 = 257;

impl Cell {
    pub fn wrapped(&self) -> bool {
        self.flags & WRAPLINE != 0
    }

    pub fn spacer(&self) -> bool {
        self.flags & (WIDE_CHAR_SPACER | LEADING_WIDE_CHAR_SPACER) != 0
    }

    pub fn blank(&self) -> bool {
        self.c == ' '
            && self.zerowidth.is_empty()
            && self.bg == BACKGROUND
            && self.flags & !WRAPLINE == 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub line: u16,
    pub column: u16,
    pub visible: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub columns: u16,
    pub rows: u16,
    pub cursor: Cursor,
    pub alt_screen: bool,
    pub live_top: u16,
    pub mouse: MouseMode,
    pub empty_input: bool,
    pub input_reported: bool,
    pub lines: Vec<(u16, Vec<Cell>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub cells: u16,
    pub fg: u32,
    pub bg: u32,
    pub flags: u16,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub columns: u16,
    pub rows: u16,
    pub cursor: Cursor,
    pub alt_screen: bool,
    pub live_top: u16,
    pub mouse: MouseMode,
    pub empty_input: bool,
    pub full: bool,
    pub lines: Vec<(u16, Vec<Run>)>,
}

#[derive(Default)]
pub struct FrameEncoder {
    sent: Vec<Vec<Cell>>,
    cursor: Cursor,
    alt_screen: bool,
    live_top: u16,
    mouse: MouseMode,
    empty_input: bool,
}

impl FrameEncoder {
    pub fn encode(&mut self, snapshot: Snapshot) -> Option<Frame> {
        let full = self.sent.len() != usize::from(snapshot.rows)
            || self
                .sent
                .first()
                .is_some_and(|row| row.len() != usize::from(snapshot.columns));
        if full {
            self.sent = vec![Vec::new(); usize::from(snapshot.rows)];
        }
        let mut lines = Vec::new();
        for (line, cells) in snapshot.lines {
            let Some(sent) = self.sent.get_mut(usize::from(line)) else {
                continue;
            };
            if *sent != cells {
                lines.push((line, runs(&cells)));
                *sent = cells;
            }
        }
        let moved = self.cursor != snapshot.cursor
            || self.alt_screen != snapshot.alt_screen
            || self.live_top != snapshot.live_top
            || self.mouse != snapshot.mouse
            || self.empty_input != snapshot.empty_input
            || snapshot.input_reported;
        self.cursor = snapshot.cursor;
        self.alt_screen = snapshot.alt_screen;
        self.live_top = snapshot.live_top;
        self.mouse = snapshot.mouse;
        self.empty_input = snapshot.empty_input;
        (full || moved || !lines.is_empty()).then_some(Frame {
            columns: snapshot.columns,
            rows: snapshot.rows,
            cursor: snapshot.cursor,
            alt_screen: snapshot.alt_screen,
            live_top: snapshot.live_top,
            mouse: snapshot.mouse,
            empty_input: snapshot.empty_input,
            full,
            lines,
        })
    }
}

fn style(cell: &Cell) -> (u32, u32, u16) {
    (cell.fg, cell.bg, cell.flags & !WRAPLINE)
}

pub fn runs(cells: &[Cell]) -> Vec<Run> {
    cells
        .chunk_by(|a, b| style(a) == style(b))
        .map(|run| {
            let (fg, bg, flags) = style(&run[0]);
            let spacer = flags & (WIDE_CHAR_SPACER | LEADING_WIDE_CHAR_SPACER) != 0;
            let text = if spacer {
                String::new()
            } else {
                run.iter()
                    .flat_map(|cell| std::iter::once(cell.c).chain(cell.zerowidth.iter().copied()))
                    .collect()
            };
            Run {
                cells: u16::try_from(run.len()).unwrap_or(u16::MAX),
                fg,
                bg,
                flags,
                text,
            }
        })
        .collect()
}

fn mouse_bits(mouse: MouseMode) -> u8 {
    match mouse {
        MouseMode::Off => 0,
        MouseMode::Clicks => 1,
        MouseMode::Drag => 2,
        MouseMode::Motion => 3,
    }
}

fn mouse_mode(bits: u8) -> MouseMode {
    match bits {
        1 => MouseMode::Clicks,
        2 => MouseMode::Drag,
        3 => MouseMode::Motion,
        _ => MouseMode::Off,
    }
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_len(out: &mut Vec<u8>, len: usize) -> anyhow::Result<()> {
    put_u16(
        out,
        u16::try_from(len).context("more than 65,535 items in a frame field")?,
    );
    Ok(())
}

impl Frame {
    pub fn encode(&self) -> anyhow::Result<Vec<u8>> {
        let mut out = vec![VERSION];
        for value in [
            self.columns,
            self.rows,
            self.cursor.line,
            self.cursor.column,
        ] {
            put_u16(&mut out, value);
        }
        out.push(
            CURSOR_VISIBLE * u8::from(self.cursor.visible)
                + ALT_SCREEN * u8::from(self.alt_screen)
                + FULL * u8::from(self.full)
                + EMPTY_INPUT * u8::from(self.empty_input)
                + (mouse_bits(self.mouse) << MOUSE_SHIFT),
        );
        put_u16(&mut out, self.live_top);
        put_len(&mut out, self.lines.len())?;
        for (line, runs) in &self.lines {
            put_u16(&mut out, *line);
            put_len(&mut out, runs.len())?;
            for run in runs {
                put_u16(&mut out, run.cells);
                out.extend_from_slice(&run.fg.to_le_bytes());
                out.extend_from_slice(&run.bg.to_le_bytes());
                put_u16(&mut out, run.flags);
                put_len(&mut out, run.text.len())?;
                out.extend_from_slice(run.text.as_bytes());
            }
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> anyhow::Result<Frame> {
        let mut reader = Reader { bytes };
        let version = reader.u8()?;
        if version != VERSION {
            bail!("frame version {version}, expected {VERSION}");
        }
        let (columns, rows, line, column) =
            (reader.u16()?, reader.u16()?, reader.u16()?, reader.u16()?);
        let flags = reader.u8()?;
        let live_top = reader.u16()?;
        let mut lines = Vec::new();
        for _ in 0..reader.u16()? {
            let at = reader.u16()?;
            let mut runs = Vec::new();
            for _ in 0..reader.u16()? {
                let cells = reader.u16()?;
                let (fg, bg, flags) = (reader.u32()?, reader.u32()?, reader.u16()?);
                let length = usize::from(reader.u16()?);
                let text = String::from_utf8(reader.take(length)?.to_vec())
                    .context("run text isn't UTF-8")?;
                runs.push(Run {
                    cells,
                    fg,
                    bg,
                    flags,
                    text,
                });
            }
            lines.push((at, runs));
        }
        if !reader.bytes.is_empty() {
            bail!("{} bytes after the frame", reader.bytes.len());
        }
        Ok(Frame {
            columns,
            rows,
            cursor: Cursor {
                line,
                column,
                visible: flags & CURSOR_VISIBLE != 0,
            },
            alt_screen: flags & ALT_SCREEN != 0,
            live_top,
            mouse: mouse_mode((flags >> MOUSE_SHIFT) & MOUSE_BITS),
            empty_input: flags & EMPTY_INPUT != 0,
            full: flags & FULL != 0,
            lines,
        })
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> anyhow::Result<&'a [u8]> {
        if self.bytes.len() < count {
            bail!("frame truncated");
        }
        let (head, tail) = self.bytes.split_at(count);
        self.bytes = tail;
        Ok(head)
    }

    fn u8(&mut self) -> anyhow::Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> anyhow::Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into()?))
    }

    fn u32(&mut self) -> anyhow::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(c: char, fg: u32) -> Cell {
        Cell {
            c,
            fg,
            bg: 257,
            ..Cell::default()
        }
    }

    fn snapshot(lines: Vec<(u16, Vec<Cell>)>) -> Snapshot {
        Snapshot {
            columns: 4,
            rows: 2,
            cursor: Cursor::default(),
            alt_screen: false,
            live_top: 0,
            mouse: MouseMode::Off,
            empty_input: false,
            input_reported: false,
            lines,
        }
    }

    fn row(text: &str) -> Vec<Cell> {
        text.chars().map(|c| cell(c, 256)).collect()
    }

    #[test]
    fn same_style_cells_share_one_run_and_a_wrap_doesnt_split_one() {
        let mut cells = row("hi é");
        cells[1].flags = WRAPLINE;
        cells.push(cell('x', 1));
        assert_eq!(
            runs(&cells),
            [
                Run {
                    cells: 4,
                    fg: 256,
                    bg: 257,
                    flags: 0,
                    text: "hi é".into()
                },
                Run {
                    cells: 1,
                    fg: 1,
                    bg: 257,
                    flags: 0,
                    text: "x".into()
                },
            ]
        );
    }

    #[test]
    fn a_combining_mark_stays_with_its_cell() {
        let mut cells = row("e");
        cells[0].zerowidth = vec!['\u{301}'];
        assert_eq!(runs(&cells)[0].text, "e\u{301}");
    }

    #[test]
    fn rows_that_didnt_really_change_arent_sent_again() {
        let mut encoder = FrameEncoder::default();
        let first = encoder
            .encode(snapshot(vec![(0, row("ab  ")), (1, row("cd  "))]))
            .unwrap();
        assert!(first.full);
        assert_eq!(first.lines.len(), 2);
        let second = encoder.encode(snapshot(vec![(0, row("ab  ")), (1, row("ce  "))]));
        let second = second.unwrap();
        assert!(!second.full);
        assert_eq!(
            second
                .lines
                .iter()
                .map(|(line, _)| *line)
                .collect::<Vec<_>>(),
            [1]
        );
        assert_eq!(
            encoder.encode(snapshot(vec![(0, row("ab  ")), (1, row("ce  "))])),
            None
        );
    }

    #[test]
    fn a_cursor_move_alone_is_a_frame() {
        let mut encoder = FrameEncoder::default();
        encoder.encode(snapshot(vec![(0, row("ab  "))]));
        let mut moved = snapshot(vec![]);
        moved.cursor.column = 2;
        assert_eq!(encoder.encode(moved).unwrap().cursor.column, 2);
    }

    #[test]
    fn a_full_plain_screen_is_one_small_run_per_line() {
        let mut encoder = FrameEncoder::default();
        let lines = (0..50).map(|line| (line, row(&"a".repeat(200)))).collect();
        let frame = encoder
            .encode(Snapshot {
                columns: 200,
                rows: 50,
                lines,
                ..Snapshot::default()
            })
            .unwrap();
        let bytes = frame.encode().unwrap().len();
        assert!(bytes < 50 * (200 + 30), "{bytes} bytes");
    }

    #[test]
    fn truncated_and_padded_frames_are_refused() {
        let mut encoder = FrameEncoder::default();
        let bytes = encoder
            .encode(snapshot(vec![(0, row("ab  "))]))
            .unwrap()
            .encode()
            .unwrap();
        assert!(Frame::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut padded = bytes;
        padded.push(0);
        assert!(Frame::decode(&padded).is_err());
    }
}
