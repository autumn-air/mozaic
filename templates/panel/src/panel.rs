use mozaic_ui::{AskAction, Asked, Block, Row};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::me_tally::{Fold, LineAdded, PACKAGE, Upcasters, ViewReply};

#[derive(Default, Serialize, Deserialize)]
pub struct Panel {
    lines: Vec<String>,
}

impl Fold for Panel {
    fn line_added(&mut self, event: Event<LineAdded>) -> Result<(), String> {
        self.lines.push(event.payload.text);
        Ok(())
    }

    fn view(&self) -> ViewReply {
        let mut blocks = vec![Block::Heading {
            value: format!("Tally: {}", self.lines.len()),
        }];
        blocks.extend(self.lines.iter().map(|line| {
            Block::Row(Row {
                label: line.clone(),
                ..Default::default()
            })
        }));
        blocks.push(Block::Ask(AskAction {
            label: "Add a line".to_owned(),
            asked: Asked {
                request: format!("{PACKAGE}/record-line-added"),
                payload: "{}".to_owned(),
                field: "text".to_owned(),
                placeholder: "A line to add".to_owned(),
            },
            strm: None,
            emphasis: None,
            open_lines: None,
            open_text: None,
            draft: None,
        }));
        blocks
    }
}

impl Upcasters for Panel {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_panel_lists_each_line_added_and_a_button_records_the_next_one() {
        let mut folded = mozaic_fold::folded!(Panel, crate::me_tally);
        assert_eq!(folded.ask("view", json!({}))[0]["value"], "Tally: 0");
        folded.fold("line-added", json!({"text": "first"}));
        let view = folded.ask("view", json!({}));
        assert_eq!(view[0]["value"], "Tally: 1");
        assert_eq!(view[1]["label"], "first");
        assert_eq!(view[2]["asked"]["request"], "me:tally/record-line-added");
        mozaic_test::reads_well(&view);
    }
}
