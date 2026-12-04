use crate::frame::{Frame, FrameCell};

const WRAPLINE: u16 = 0b1_0000;
const WIDE_CHAR_SPACER: u16 = 0b100_0000;
const LEADING_WIDE_CHAR_SPACER: u16 = 0b100_0000_0000;

const CURSOR_VISIBLE: u8 = 1;
const ALT_SCREEN: u8 = 2;
const FULL: u8 = 4;

fn style(cell: &FrameCell) -> (u32, u32, u16) {
    (cell.fg, cell.bg, cell.flags & !WRAPLINE)
}

pub struct Run {
    pub cells: usize,
    pub fg: u32,
    pub bg: u32,
    pub flags: u16,
    pub text: String,
}

pub fn runs(cells: &[FrameCell]) -> Vec<Run> {
    cells
        .chunk_by(|a, b| style(a) == style(b))
        .map(|run| {
            let (fg, bg, flags) = style(&run[0]);
            let text = if flags & (WIDE_CHAR_SPACER | LEADING_WIDE_CHAR_SPACER) != 0 { String::new() } else { run.iter().map(|cell| cell.c).collect() };
            Run { cells: run.len(), fg, bg, flags, text }
        })
        .collect()
}

pub fn encode(frame: &Frame) -> Vec<u8> {
    let mut out = vec![2u8];
    for value in [frame.columns, frame.rows, frame.cursor_line, frame.cursor_column] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.push(CURSOR_VISIBLE * frame.cursor_visible as u8 + ALT_SCREEN * frame.alt_screen as u8 + FULL * frame.full as u8);
    out.extend_from_slice(&(frame.lines.len() as u16).to_le_bytes());
    for line in &frame.lines {
        out.extend_from_slice(&line.line.to_le_bytes());
        let count_at = out.len();
        out.extend_from_slice(&0u16.to_le_bytes());
        let line_runs = runs(&line.cells);
        for run in &line_runs {
            out.extend_from_slice(&(run.cells as u16).to_le_bytes());
            out.extend_from_slice(&run.fg.to_le_bytes());
            out.extend_from_slice(&run.bg.to_le_bytes());
            out.extend_from_slice(&run.flags.to_le_bytes());
            out.extend_from_slice(&(run.text.len() as u16).to_le_bytes());
            out.extend_from_slice(run.text.as_bytes());
        }
        out[count_at..count_at + 2].copy_from_slice(&(line_runs.len() as u16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::LineUpdate;

    fn cell(c: char, fg: u32) -> FrameCell {
        FrameCell { c, fg, bg: 257, flags: 0 }
    }

    #[test]
    fn same_style_cells_share_one_run_with_utf8_text() {
        let cells = "hi é".chars().map(|c| cell(c, 256)).chain([cell('x', 1)]).collect();
        let frame = Frame { columns: 5, rows: 1, cursor_line: 0, cursor_column: 0, cursor_visible: true, alt_screen: false, full: true, lines: vec![LineUpdate { line: 0, left: 0, cells }] };
        let bytes = encode(&frame);
        let header = 1 + 8 + 1 + 2;
        let line_header = 2 + 2;
        let run_header = 2 + 4 + 4 + 2 + 2;
        assert_eq!(bytes.len(), header + line_header + run_header + "hi é".len() + run_header + 1);
        assert_eq!(u16::from_le_bytes([bytes[header + 2], bytes[header + 3]]), 2);
    }

    #[test]
    fn a_full_plain_screen_is_much_smaller_than_per_cell_encoding() {
        let lines = (0..50).map(|l| LineUpdate { line: l, left: 0, cells: (0..200).map(|_| cell('a', 256)).collect() }).collect();
        let frame = Frame { columns: 200, rows: 50, cursor_line: 0, cursor_column: 0, cursor_visible: true, alt_screen: false, full: true, lines };
        let runs = encode(&frame).len();
        let cells = crate::frame::encode(&frame).len();
        assert!(runs * 10 < cells, "runs {runs} bytes vs per-cell {cells} bytes");
    }
}
