use mozaic_ui::{Block, EmptyState, Table};

const SHOWN: usize = 1000;
const READ_AT_MOST: usize = 256 << 10;

fn rows(text: &str, separator: char, most: usize) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if rows.len() >= most {
            break;
        }
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            c if quoted => field.push(c),
            c if c == separator => row.push(std::mem::take(&mut field)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut grouped = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn head(bytes: &[u8]) -> (&[u8], bool) {
    if bytes.len() <= READ_AT_MOST {
        return (bytes, false);
    }
    let end = bytes[..READ_AT_MOST]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .unwrap_or(READ_AT_MOST);
    (&bytes[..end], true)
}

pub fn table(path: &str, text: &str, cut: bool) -> Vec<Block> {
    let separator = if path.to_ascii_lowercase().ends_with(".tsv") {
        '\t'
    } else {
        ','
    };
    let mut rows = rows(text, separator, if cut { SHOWN + 1 } else { usize::MAX }).into_iter();
    let Some(columns) = rows.next() else {
        return vec![Block::Empty(EmptyState {
            icon: Some("file".to_owned()),
            title: "This file is empty".to_owned(),
            detail: Some("It has no header row or rows yet.".to_owned()),
            action: None,
        })];
    };
    let rows: Vec<Vec<String>> = rows.collect();
    let total = rows.len();
    let sortable = (rows.len() > 1).then(|| (0..).take(columns.len()).collect());
    let mut blocks = vec![Block::Table(Table {
        sorted: None,
        cells: None,
        selectable: None,
        sortable,
        columns,
        rows: rows.into_iter().take(SHOWN).collect(),
    })];
    if cut {
        blocks.push(Block::Caption {
            value: format!(
                "The first {} rows of a file too large to show in full.",
                thousands(total.min(SHOWN))
            ),
        });
    } else if total > SHOWN {
        blocks.push(Block::Caption {
            value: format!(
                "The first {} of {} rows.",
                thousands(SHOWN),
                thousands(total)
            ),
        });
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_split_on_the_separator_and_quotes_keep_separators_quotes_and_lines() {
        let text = "name,note\r\nAda,\"likes, commas\"\nBo,\"said \"\"hi\"\"\nthen left\"\n";
        assert_eq!(
            rows(text, ',', usize::MAX),
            [
                vec!["name", "note"],
                vec!["Ada", "likes, commas"],
                vec!["Bo", "said \"hi\"\nthen left"],
            ]
        );
        assert_eq!(
            rows("a\tb\n1\t", '\t', usize::MAX),
            [vec!["a", "b"], vec!["1", ""]]
        );
        assert!(rows("", ',', usize::MAX).is_empty());
    }

    #[test]
    fn a_table_heads_with_the_first_row_and_says_when_it_shows_only_some() {
        let blocks = table("/data/people.TSV", "name\tage\nAda\t36\n", false);
        let [Block::Table(shown)] = blocks.as_slice() else {
            panic!("{blocks:?}");
        };
        assert_eq!(shown.columns, ["name", "age"]);
        assert_eq!(shown.rows, [vec!["Ada", "36"]]);
        assert_eq!(shown.sortable, None);
        let two = table("/data/two.csv", "name,age\nAda,36\nBo,4\n", false);
        assert!(matches!(&two[0], Block::Table(shown) if shown.sortable == Some(vec![0, 1])));
        let long: String = std::iter::once("n\n".to_owned())
            .chain((0..1500).map(|n| format!("{n}\n")))
            .collect();
        let blocks = table("/data/long.csv", &long, false);
        assert!(matches!(&blocks[0], Block::Table(shown) if shown.rows.len() == SHOWN));
        assert!(
            matches!(&blocks[1], Block::Caption { value } if value == "The first 1,000 of 1,500 rows.")
        );
        assert_eq!(blocks.len(), 2);
        assert!(matches!(
            &table("/data/empty.csv", "", false)[0],
            Block::Empty(empty) if empty.title == "This file is empty"
                && empty.icon.as_deref() == Some("file")
                && empty.detail.as_deref() == Some("It has no header row or rows yet.")
        ));
    }

    #[test]
    fn a_large_file_is_read_only_as_far_as_the_table_shows() {
        let small = b"a,b\n1,2\n";
        assert_eq!(head(small), (&small[..], false));
        let large = "x,y\n".repeat(READ_AT_MOST);
        let (cut, was_cut) = head(large.as_bytes());
        assert!(was_cut && cut.len() <= READ_AT_MOST && cut.ends_with(b"y"));
        let text = String::from_utf8_lossy(cut);
        let blocks = table("/data/big.csv", &text, true);
        assert!(matches!(&blocks[0], Block::Table(shown) if shown.rows.len() == SHOWN));
        assert!(matches!(
            &blocks[1],
            Block::Caption { value } if value == "The first 1,000 rows of a file too large to show in full."
        ));
    }
}
