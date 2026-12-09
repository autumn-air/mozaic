use std::collections::BTreeMap;

use mozaic_ui::{CodePlace, ReferencesFound};

use crate::lsp::Span;

pub const MOST_PLACES: usize = 100;
pub const MOST_LINE_UNITS: usize = 400;
pub const MOST_READ_BYTES: usize = 2 * 1024 * 1024;

pub fn ordered(asked: &str, mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| {
        (a.path != asked, &a.path, a.line, a.column).cmp(&(
            b.path != asked,
            &b.path,
            b.line,
            b.column,
        ))
    });
    spans.dedup();
    spans
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn slice(text: &str, from: usize, to: usize) -> String {
    let all = units(text);
    let to = to.min(all.len());
    String::from_utf16_lossy(all.get(from.min(to)..to).unwrap_or_default())
}

fn cut(text: &str) -> String {
    let line = text.trim_end_matches(['\r', '\n']);
    if line.encode_utf16().count() <= MOST_LINE_UNITS {
        return line.to_owned();
    }
    format!("{}…", slice(line, 0, MOST_LINE_UNITS))
}

fn is_name(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

fn name_around(text: &str, column: u32) -> String {
    let all = units(text);
    let at = (column as usize).saturating_sub(1).min(all.len());
    let start = all[..at]
        .iter()
        .rposition(|unit| !is_name(*unit))
        .map_or(0, |found| found + 1);
    let end = all[at..]
        .iter()
        .position(|unit| !is_name(*unit))
        .map_or(all.len(), |found| at + found);
    String::from_utf16_lossy(&all[start..end])
}

struct Lines<F> {
    read: F,
    left: usize,
    files: BTreeMap<String, Option<Vec<String>>>,
}

impl<F: Fn(&str) -> Option<String>> Lines<F> {
    fn new(read: F) -> Self {
        Lines {
            read,
            left: MOST_READ_BYTES,
            files: BTreeMap::new(),
        }
    }

    fn lines_of(&mut self, path: &str) -> Option<Vec<String>> {
        if self.left == 0 {
            return None;
        }
        let text = (self.read)(path)?;
        self.left = self.left.saturating_sub(text.len());
        Some(text.lines().map(str::to_owned).collect())
    }

    fn line(&mut self, path: &str, line: u32) -> Option<&str> {
        if !self.files.contains_key(path) {
            let lines = self.lines_of(path);
            self.files.insert(path.to_owned(), lines);
        }
        self.files
            .get(path)?
            .as_ref()?
            .get((line as usize).checked_sub(1)?)
            .map(String::as_str)
    }
}

fn word_of(
    spans: &[Span],
    asked: &str,
    line: u32,
    column: u32,
    lines: &mut Lines<impl Fn(&str) -> Option<String>>,
) -> String {
    let here = spans.iter().find(|span| {
        span.path == asked
            && span.line == line
            && span.column <= column
            && column < span.end.max(span.column + 1)
    });
    let text = lines.line(asked, line).unwrap_or_default().to_owned();
    match here {
        Some(span) if span.end > span.column => {
            slice(&text, span.column as usize - 1, span.end as usize - 1)
        }
        _ => name_around(&text, column),
    }
}

pub fn found(
    asked: &str,
    line: u32,
    column: u32,
    spans: Vec<Span>,
    read: impl Fn(&str) -> Option<String>,
) -> Option<ReferencesFound> {
    let spans = ordered(asked, spans);
    if spans.is_empty() {
        return None;
    }
    let mut lines = Lines::new(read);
    let word = word_of(&spans, asked, line, column, &mut lines);
    let total = u32::try_from(spans.len()).unwrap_or(u32::MAX);
    let places = spans
        .into_iter()
        .take(MOST_PLACES)
        .map(|span| CodePlace {
            text: lines
                .line(&span.path, span.line)
                .map(cut)
                .unwrap_or_default(),
            path: span.path,
            line: span.line,
            column: span.column,
            end: span.end,
        })
        .collect();
    Some(ReferencesFound {
        word,
        places,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(path: &str, line: u32, column: u32, end: u32) -> Span {
        Span {
            path: path.to_owned(),
            line,
            column,
            end,
        }
    }

    fn files(path: &str) -> Option<String> {
        match path {
            "/w/main.rs" => Some("fn main() {\n    greet();\n    greet();\n}\n".to_owned()),
            "/w/a.rs" => Some("pub fn greet() {}\n".to_owned()),
            "/w/é.rs" => Some("let é = greet;\n".to_owned()),
            _ => None,
        }
    }

    #[test]
    fn the_asked_file_comes_first_then_each_file_by_path_and_each_place_by_line() {
        let spans = vec![
            span("/w/z.rs", 1, 1, 2),
            span("/w/main.rs", 3, 5, 10),
            span("/w/a.rs", 1, 8, 13),
            span("/w/main.rs", 2, 5, 10),
            span("/w/main.rs", 2, 5, 10),
        ];
        let order: Vec<(String, u32)> = ordered("/w/main.rs", spans)
            .into_iter()
            .map(|span| (span.path, span.line))
            .collect();
        assert_eq!(
            order,
            [
                ("/w/main.rs".to_owned(), 2),
                ("/w/main.rs".to_owned(), 3),
                ("/w/a.rs".to_owned(), 1),
                ("/w/z.rs".to_owned(), 1),
            ]
        );
    }

    #[test]
    fn each_place_carries_its_lines_code_and_the_word_is_the_marked_part_where_you_asked() {
        let spans = vec![
            span("/w/a.rs", 1, 8, 13),
            span("/w/main.rs", 2, 5, 10),
            span("/w/main.rs", 3, 5, 10),
        ];
        let references = found("/w/main.rs", 3, 7, spans, files).unwrap();
        assert_eq!(references.word, "greet");
        assert_eq!(references.total, 3);
        let shown: Vec<(&str, u32, &str)> = references
            .places
            .iter()
            .map(|place| (place.path.as_str(), place.line, place.text.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("/w/main.rs", 2, "    greet();"),
                ("/w/main.rs", 3, "    greet();"),
                ("/w/a.rs", 1, "pub fn greet() {}"),
            ]
        );
        assert_eq!(
            (references.places[2].column, references.places[2].end),
            (8, 13)
        );
    }

    #[test]
    fn the_word_is_the_name_around_the_spot_when_no_place_is_there_and_columns_count_utf16() {
        let spans = vec![span("/w/a.rs", 1, 8, 13)];
        assert_eq!(
            found("/w/é.rs", 1, 10, spans.clone(), files).unwrap().word,
            "greet"
        );
        assert_eq!(found("/w/é.rs", 1, 5, spans, files).unwrap().word, "é");
    }

    #[test]
    fn none_is_found_when_the_server_names_no_place() {
        assert!(found("/w/main.rs", 2, 5, Vec::new(), files).is_none());
    }

    #[test]
    fn a_long_list_keeps_its_first_places_and_says_how_many_in_all() {
        let spans: Vec<Span> = (1..=MOST_PLACES as u32 + 40)
            .map(|line| span("/w/gone.rs", line, 1, 2))
            .collect();
        let references = found("/w/main.rs", 1, 1, spans, files).unwrap();
        assert_eq!(references.places.len(), MOST_PLACES);
        assert_eq!(references.total, MOST_PLACES as u32 + 40);
        assert_eq!(references.places[0].text, "");
    }

    #[test]
    fn files_stop_being_read_once_what_was_read_reaches_the_budget() {
        let read = std::cell::RefCell::new(Vec::new());
        let big = |path: &str| {
            read.borrow_mut().push(path.to_owned());
            Some(format!("greet\n{}", "x".repeat(MOST_READ_BYTES / 2)))
        };
        let spans: Vec<Span> = (0..5)
            .map(|file| span(&format!("/w/{file}.rs"), 1, 1, 6))
            .collect();
        let references = found("/w/0.rs", 1, 1, spans, big).unwrap();
        assert_eq!(read.borrow().len(), 2);
        let texts: Vec<&str> = references
            .places
            .iter()
            .map(|place| place.text.as_str())
            .collect();
        assert_eq!(texts, ["greet", "greet", "", "", ""]);
        assert_eq!(references.total, 5);
    }

    #[test]
    fn a_very_long_line_is_cut() {
        let long = format!("{}greet", "x".repeat(MOST_LINE_UNITS + 10));
        let read = |_: &str| Some(long.clone());
        let references = found("/w/min.js", 1, 1, vec![span("/w/min.js", 1, 1, 2)], read).unwrap();
        assert_eq!(
            references.places[0].text.encode_utf16().count(),
            MOST_LINE_UNITS + 1
        );
        assert!(references.places[0].text.ends_with('…'));
    }
}
