use mozaic_ui::{Block, EmptyState, Table};

const SHOWN: usize = 1000;

fn rows(text: &str, separator: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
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

pub fn table(path: &str, text: &str) -> Vec<Block> {
    let separator = if path.to_ascii_lowercase().ends_with(".tsv") {
        '\t'
    } else {
        ','
    };
    let mut rows = rows(text, separator).into_iter();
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
    let mut blocks = vec![Block::Table(Table {
        columns,
        rows: rows.into_iter().take(SHOWN).collect(),
    })];
    if total > SHOWN {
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
            rows(text, ','),
            [
                vec!["name", "note"],
                vec!["Ada", "likes, commas"],
                vec!["Bo", "said \"hi\"\nthen left"],
            ]
        );
        assert_eq!(rows("a\tb\n1\t", '\t'), [vec!["a", "b"], vec!["1", ""]]);
        assert!(rows("", ',').is_empty());
    }

    #[test]
    fn a_table_heads_with_the_first_row_and_says_when_it_shows_only_some() {
        let blocks = table("/data/people.TSV", "name\tage\nAda\t36\n");
        let [Block::Table(shown)] = blocks.as_slice() else {
            panic!("{blocks:?}");
        };
        assert_eq!(shown.columns, ["name", "age"]);
        assert_eq!(shown.rows, [vec!["Ada", "36"]]);
        let long: String = std::iter::once("n\n".to_owned())
            .chain((0..1500).map(|n| format!("{n}\n")))
            .collect();
        let blocks = table("/data/long.csv", &long);
        assert!(matches!(&blocks[0], Block::Table(shown) if shown.rows.len() == SHOWN));
        assert!(
            matches!(&blocks[1], Block::Caption { value } if value == "The first 1,000 of 1,500 rows.")
        );
        assert_eq!(blocks.len(), 2);
        assert!(matches!(
            &table("/data/empty.csv", "")[0],
            Block::Empty(empty) if empty.title == "This file is empty"
                && empty.icon.as_deref() == Some("file")
                && empty.detail.as_deref() == Some("It has no header row or rows yet.")
        ));
    }
}
