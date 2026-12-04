use crate::OutputLine;

pub const HEAD_BYTES: usize = 10 * 1024;
pub const TAIL_BYTES: usize = 40 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Excerpt {
    pub text: String,
    pub lines: u32,
    pub cut: u32,
}

pub fn page_lines(page: &[u8]) -> serde_json::Result<Vec<OutputLine>> {
    page.split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(serde_json::from_slice)
        .collect()
}

pub fn plain(rows: &[OutputLine]) -> String {
    logical(rows).join("\n")
}

pub fn excerpt(rows: &[OutputLine], dropped: u32) -> Excerpt {
    let lines = logical(rows);
    let head = fitting(lines.iter(), HEAD_BYTES);
    let rest = &lines[head..];
    let tail = fitting(rest.iter().rev(), TAIL_BYTES);
    let middle = &rest[..rest.len() - tail];
    let mut pieces = Vec::new();
    if dropped > 0 {
        pieces.push(format!(
            "… {} had already scrolled out of the terminal …",
            counted(dropped as usize)
        ));
    }
    pieces.extend(lines[..head].iter().cloned());
    if let [first, ..] = middle {
        if head == 0 {
            pieces.push(format!(
                "{}…",
                &first[..first.floor_char_boundary(HEAD_BYTES)]
            ));
        }
        pieces.push(format!("… {} cut …", counted(middle.len())));
        if let [.., last] = middle
            && tail == 0
        {
            let start = last.ceil_char_boundary(last.len().saturating_sub(TAIL_BYTES));
            pieces.push(format!("…{}", &last[start..]));
        }
    }
    pieces.extend(rest[rest.len() - tail..].iter().cloned());
    Excerpt {
        text: pieces.join("\n"),
        lines: total(lines.len(), dropped),
        cut: total(middle.len(), dropped),
    }
}

fn logical(rows: &[OutputLine]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for row in rows {
        for run in &row.runs {
            current.push_str(&run.text);
        }
        if !row.wrapped {
            lines.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    lines
}

fn fitting<'a>(lines: impl Iterator<Item = &'a String>, budget: usize) -> usize {
    let mut used = 0;
    lines
        .take_while(|line| {
            used += line.len() + 1;
            used <= budget
        })
        .count()
}

fn counted(lines: usize) -> String {
    if lines == 1 {
        "1 line".to_owned()
    } else {
        format!("{lines} lines")
    }
}

fn total(lines: usize, dropped: u32) -> u32 {
    u32::try_from(lines)
        .unwrap_or(u32::MAX)
        .saturating_add(dropped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StyledRun;

    #[test]
    fn a_page_reads_back_as_the_lines_it_kept() {
        let kept = [row("first", false), row("second", true)];
        let mut page = Vec::new();
        for line in &kept {
            page.extend(serde_json::to_vec(line).unwrap());
            page.push(b'\n');
        }
        assert_eq!(page_lines(&page).unwrap(), kept);
        assert!(page_lines(b"").unwrap().is_empty());
        assert!(page_lines(b"not json\n").is_err());
    }

    fn row(text: &str, wrapped: bool) -> OutputLine {
        OutputLine {
            runs: vec![StyledRun {
                text: text.to_owned(),
                fg: 0,
                bg: 0,
                flgs: 0,
                cells: 0,
            }],
            wrapped,
        }
    }

    fn rows(count: usize, width: usize) -> Vec<OutputLine> {
        (0..count)
            .map(|index| row(&format!("{index:0width$}"), false))
            .collect()
    }

    #[test]
    fn short_output_goes_whole_with_wrapped_rows_joined_and_trailing_blanks_dropped() {
        let output = [
            row("hello ", true),
            row("world", false),
            row("done", false),
            row("", false),
            row("  ", false),
        ];
        assert_eq!(
            excerpt(&output, 0),
            Excerpt {
                text: "hello world\ndone".into(),
                lines: 2,
                cut: 0,
            }
        );
    }

    #[test]
    fn long_output_keeps_its_start_and_end_and_says_how_much_was_cut() {
        let output = rows(10_000, 99);
        let kept = excerpt(&output, 0);
        let head = HEAD_BYTES / 100;
        let tail = TAIL_BYTES / 100;
        assert_eq!(
            (kept.lines, kept.cut),
            (10_000, (10_000 - head - tail) as u32)
        );
        let lines: Vec<&str> = kept.text.lines().collect();
        assert_eq!(lines.len(), head + 1 + tail);
        assert_eq!(lines[0], format!("{:099}", 0));
        assert_eq!(lines[head - 1], format!("{:099}", head - 1));
        assert_eq!(lines[head], format!("… {} lines cut …", kept.cut));
        assert_eq!(lines[head + 1], format!("{:099}", 10_000 - tail));
        assert_eq!(lines.last().unwrap(), &format!("{:099}", 9_999));
        assert!(kept.text.len() <= HEAD_BYTES + TAIL_BYTES + 100);
    }

    #[test]
    fn one_line_too_long_for_either_end_is_cut_inside_the_line() {
        let long = format!("{}é{}", "a".repeat(HEAD_BYTES - 1), "b".repeat(100_000));
        let kept = excerpt(&[row(&long, false)], 0);
        assert_eq!((kept.lines, kept.cut), (1, 1));
        let lines: Vec<&str> = kept.text.lines().collect();
        assert_eq!(lines[0], format!("{}…", "a".repeat(HEAD_BYTES - 1)));
        assert_eq!(lines[1], "… 1 line cut …");
        assert_eq!(lines[2], format!("…{}", "b".repeat(TAIL_BYTES)));
    }

    #[test]
    fn rows_that_scrolled_out_before_capture_are_noted_and_counted_as_cut() {
        let kept = excerpt(&[row("last words", false)], 3);
        assert_eq!(
            kept,
            Excerpt {
                text: "… 3 lines had already scrolled out of the terminal …\nlast words".into(),
                lines: 4,
                cut: 3,
            }
        );
    }
}
