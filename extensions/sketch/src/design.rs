use mozaic_design::{check, reads};
use mozaic_ui::{Block, Stored};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::expand::BLOCKS;
use crate::mozaic_sketch::Problem;
use crate::reader::Read;

const TAG: &str = "_tag";
const SAID: &str = "design: ";
const MOST_CHECKED: usize = 150;

fn unmarked(read: &Value) -> Value {
    match read {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(key, _)| *key == TAG || !key.starts_with('_'))
                .map(|(key, value)| (key.clone(), unmarked(value)))
                .collect::<Map<String, Value>>(),
        ),
        Value::Array(values) => Value::Array(values.iter().map(unmarked).collect()),
        other => other.clone(),
    }
}

fn drawable(read: &Value) -> Option<Block> {
    serde_json::from_value(unmarked(read)).ok()
}

fn checked(read: &[Value], place: impl Fn(usize) -> String) -> Vec<Problem> {
    let (kept, blocks): (Vec<usize>, Vec<Block>) = read
        .iter()
        .take(MOST_CHECKED)
        .enumerate()
        .filter_map(|(index, block)| readable(block).map(|block| (index, block)))
        .unzip();
    check(&blocks)
        .into_iter()
        .map(|note| Problem {
            at: note.at(|index| place(kept[index])),
            message: note.message,
        })
        .collect()
}

fn passed_over() -> Block {
    Block::Stored(Stored {
        content: String::new(),
    })
}

fn readable(read: &Value) -> Option<Block> {
    match read.get(TAG).and_then(Value::as_str) {
        Some(kind) if !reads(kind) => Some(passed_over()),
        _ => Block::deserialize(read).ok().or_else(|| drawable(read)),
    }
}

fn options_checked(index: usize, block: &Value) -> Vec<Problem> {
    let Some(Value::Array(lists)) = block.get(BLOCKS) else {
        return Vec::new();
    };
    let tag = block[TAG].as_str().unwrap_or_default();
    lists
        .iter()
        .enumerate()
        .filter_map(|(option, list)| Some((option, list.as_array()?)))
        .flat_map(|(option, list)| {
            checked(list, |at| {
                format!("blocks[{index}].{tag}.options[{option}].blocks[{at}]")
            })
        })
        .collect()
}

pub fn notes(read: &Read) -> Vec<Problem> {
    let Some(blocks) = &read.blocks else {
        return Vec::new();
    };
    let mut notes = notes_of(blocks, &read.places, "blocks", read.problems.is_empty());
    for (at, place) in read.prototype_places.iter().enumerate() {
        notes.extend(notes_of(
            &place.blocks,
            &place.block_places,
            &format!("places[{at}].blocks"),
            false,
        ));
    }
    notes
}

fn notes_of(blocks: &[Value], places: &[usize], at: &str, options: bool) -> Vec<Problem> {
    let mut notes = checked(blocks, |index| {
        format!("{at}[{}]", places.get(index).copied().unwrap_or(index))
    });
    if options {
        notes.extend(
            blocks
                .iter()
                .enumerate()
                .flat_map(|(index, block)| options_checked(index, block)),
        );
    }
    notes
}

pub fn said(notes: Vec<Problem>) -> impl Iterator<Item = Problem> {
    notes.into_iter().map(|note| Problem {
        at: note.at,
        message: format!("{SAID}{}", note.message),
    })
}

#[cfg(test)]
mod tests {
    use mozaic_ui_shapes::shapes;
    use serde_json::json;

    use super::*;
    use crate::reader::read;

    fn notes_of(sketch: &Value) -> Vec<(String, String)> {
        notes(&read(shapes(), sketch.to_string().as_bytes()))
            .into_iter()
            .map(|note| (note.at, note.message))
            .collect()
    }

    #[test]
    fn a_note_names_its_place_in_the_file_even_past_a_block_with_a_problem() {
        let notes = notes_of(&json!({ "blocks": [
            { "sparkline": [1, 2] },
            { "code": { "text": "ls" } },
            { "markdown": "## Where\n\nIn the window." },
        ] }));
        let places: Vec<&str> = notes.iter().map(|(at, _)| at.as_str()).collect();
        assert_eq!(places, ["blocks[1].code.language", "blocks[2].markdown"]);
    }

    #[test]
    fn a_question_and_the_blocks_under_its_options_are_checked_as_they_draw() {
        let notes = notes_of(&json!({ "blocks": [
            { "heading": "1. Where notes go" },
            { "tabs": { "state": "notes", "label": "Notes", "options": [
                { "value": "a", "label": "A · Banner", "blocks": [{ "code": { "text": "x" } }] },
                { "value": "b", "label": "B · Reply" }
            ] } },
            { "action": { "label": "README.md", "request": "mozaic:file/show", "payload": {}, "terminal": "~/x" } },
        ] }));
        let places: Vec<&str> = notes.iter().map(|(at, _)| at.as_str()).collect();
        assert_eq!(
            places,
            [
                "blocks[1].tabs.options",
                "blocks[2].action.label",
                "blocks[1].tabs.options[0].blocks[0].code.language",
            ]
        );
    }

    #[test]
    fn every_recipe_reads_with_no_problem_and_no_design_note() {
        for recipe in mozaic_design::recipes() {
            for example in recipe.examples() {
                let value: Value = serde_json::from_str(example).unwrap_or_else(|error| {
                    panic!("{}'s example isn't JSON: {error}", recipe.name)
                });
                let sketch = if value.is_array() {
                    json!({ "blocks": value })
                } else {
                    value
                };
                let read = read(shapes(), sketch.to_string().as_bytes());
                assert!(
                    read.problems.is_empty(),
                    "{}: {:?}",
                    recipe.name,
                    read.problems
                );
                assert!(
                    notes(&read).is_empty(),
                    "{}: {:?}",
                    recipe.name,
                    notes(&read)
                );
            }
        }
    }

    #[test]
    fn an_options_question_with_pictures_is_checked_as_it_draws() {
        let notes = notes_of(&json!({ "blocks": [
            { "options": { "state": "where", "label": "Where", "options": [
                { "value": "a", "label": "Banner", "picture": { "path": "a.png", "alt": "A banner" } },
                { "value": "b", "label": "Reply" }
            ] } },
        ] }));
        let places: Vec<&str> = notes.iter().map(|(at, _)| at.as_str()).collect();
        assert_eq!(places, ["blocks[0].options.options"]);
    }

    #[test]
    fn a_reply_marks_each_note_as_design() {
        let said: Vec<Problem> = said(vec![Problem {
            at: "blocks[0].code.language".to_owned(),
            message: "a code block with no language".to_owned(),
        }])
        .collect();
        assert_eq!(said[0].message, "design: a code block with no language");
    }
}
