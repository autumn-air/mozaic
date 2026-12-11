use mozaic_design::{check, reads};
use mozaic_ui::{Block, Stored};
use serde_json::Value;

const TAG: &str = "_tag";

fn block_of(index: usize, read: &Value) -> Block {
    match read.get(TAG).and_then(Value::as_str) {
        Some(kind) if !reads(kind) => Block::Stored(Stored {
            content: String::new(),
        }),
        _ => serde_json::from_value(read.clone())
            .unwrap_or_else(|error| panic!("blocks[{index}] isn't a block: {error}")),
    }
}

pub fn design_notes(blocks: &Value) -> Vec<String> {
    let list = blocks.as_array().expect("a panel's blocks are a list");
    let read: Vec<Block> = list
        .iter()
        .enumerate()
        .map(|(index, block)| block_of(index, block))
        .collect();
    check(&read)
        .into_iter()
        .map(|note| {
            format!(
                "{}: {}",
                note.at(|index| format!("blocks[{index}]")),
                note.message
            )
        })
        .collect()
}

pub fn reads_well(blocks: &Value) {
    let notes = design_notes(blocks);
    assert!(
        notes.is_empty(),
        "the design check has notes on this panel:\n{}",
        notes.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn action(label: &str) -> Value {
        json!({ "_tag": "action", "label": label, "request": "x/y", "payload": "{}" })
    }

    fn code(language: Option<&str>) -> Value {
        json!({ "_tag": "code", "text": "fn main() {}", "language": language })
    }

    #[test]
    fn a_panel_the_check_dislikes_gets_a_note_at_its_place() {
        let notes = design_notes(&json!([
            { "_tag": "text", "value": "Hello" },
            code(None)
        ]));
        assert_eq!(notes.len(), 1);
        assert!(
            notes[0].starts_with("blocks[1].code.language: "),
            "{notes:?}"
        );
    }

    #[test]
    fn a_panel_that_reads_well_has_none_and_passes() {
        let blocks = json!([
            { "_tag": "heading", "value": "Title" },
            code(Some("rust")),
            action("Run it"),
            { "_tag": "stored", "content": "abc" }
        ]);
        assert!(design_notes(&blocks).is_empty());
        reads_well(&blocks);
    }

    #[test]
    #[should_panic(expected = "blocks[0].code.language")]
    fn reading_well_fails_with_the_notes() {
        reads_well(&json!([code(None)]));
    }
}
