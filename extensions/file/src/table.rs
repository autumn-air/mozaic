use mozaic_ui::{Block, Table};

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

pub fn table(path: &str, text: &str) -> Vec<Block> {
    let separator = if path.to_ascii_lowercase().ends_with(".tsv") {
        '\t'
    } else {
        ','
    };
    let mut rows = rows(text, separator).into_iter();
    let Some(columns) = rows.next() else {
        return vec![Block::Text {
            value: "This file is empty.".to_owned(),
        }];
    };
    let rows: Vec<Vec<String>> = rows.collect();
    let mut blocks = Vec::new();
    if rows.len() > SHOWN {
        blocks.push(Block::Text {
            value: format!("Showing the first {SHOWN} of {} rows.", rows.len()),
        });
    }
    blocks.push(Block::Table(Table {
        columns,
        rows: rows.into_iter().take(SHOWN).collect(),
    }));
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
        assert!(
            matches!(&blocks[0], Block::Text { value } if value == "Showing the first 1000 of 1500 rows.")
        );
        assert!(matches!(&blocks[1], Block::Table(shown) if shown.rows.len() == SHOWN));
        assert!(matches!(
            &table("/data/empty.csv", "")[0],
            Block::Text { .. }
        ));
    }
}
