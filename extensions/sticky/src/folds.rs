use mozaic_ui::{Block, Does, Editor, Entry, Sent, SubEntry, TextView};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_sticky::{
    Fold, NameReply, NoteColored, NoteMenuReply, NoteOpened, NoteReply, NoteSaved, PathReply,
    TintReply, Upcasters,
};
use crate::{COLORS, TEXT};

const UNNAMED: &str = "Sticky note";
const OPENING: &str = "Opening…";
const COLOR: &str = "Color";
const FIRST_COLOR: &str = "yellow";
const SET_COLOR: &str = "set-color";

#[derive(Default, Serialize, Deserialize)]
pub struct Notes {
    path: Option<String>,
    first_line: String,
    color: Option<String>,
}

fn named(name: &str) -> Option<String> {
    Some(name.to_owned())
}

fn editor(path: &str) -> Editor {
    Editor {
        path: path.to_owned(),
        load: "load".to_owned(),
        save: named("save"),
        args: None,
        content_kind: TEXT.to_owned(),
        changed: named("note-changed"),
        view: TextView::Edit,
        set_view: None,
        image: None,
        wrap_lines: named("wrap-lines"),
        line_numbers: named("line-numbers"),
        close_brackets: named("close-brackets"),
        continue_lists: named("continue-lists"),
        tools: None,
        auto_save: named("autosave"),
    }
}

fn color_name(color: &str) -> String {
    let mut letters = color.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn swatch(color: &str, chosen: &str) -> SubEntry {
    SubEntry {
        label: color_name(color),
        description: None,
        current: color == chosen,
        sent: Sent {
            request: SET_COLOR.to_owned(),
            payload: serde_json::json!({ "color": color }).to_string(),
        },
        swatch: Some(color.to_owned()),
    }
}

impl Fold for Notes {
    fn note_opened(&mut self, event: Event<NoteOpened>) -> Result<(), String> {
        let NoteOpened { path, first_line } = event.payload;
        self.path = Some(path);
        self.first_line = first_line;
        Ok(())
    }

    fn note_saved(&mut self, event: Event<NoteSaved>) -> Result<(), String> {
        self.first_line = event.payload.first_line;
        Ok(())
    }

    fn note_colored(&mut self, event: Event<NoteColored>) -> Result<(), String> {
        self.color = Some(event.payload.color);
        Ok(())
    }

    fn tint(&self) -> TintReply {
        self.color.clone()
    }

    fn note_menu(&self) -> NoteMenuReply {
        let chosen = self.color.as_deref().unwrap_or(FIRST_COLOR);
        vec![Entry {
            label: COLOR.to_owned(),
            description: Some(color_name(chosen)),
            current: false,
            does: Does::Submenu {
                value: COLORS.iter().map(|color| swatch(color, chosen)).collect(),
            },
            fold: None,
            shortcut: None,
        }]
    }

    fn path(&self) -> PathReply {
        self.path.clone()
    }

    fn name(&self) -> NameReply {
        if self.first_line.is_empty() {
            UNNAMED.to_owned()
        } else {
            self.first_line.clone()
        }
    }

    fn note(&self) -> NoteReply {
        match &self.path {
            Some(path) => vec![Block::Editor(editor(path))],
            None => vec![Block::Text {
                value: OPENING.to_owned(),
            }],
        }
    }
}

impl Upcasters for Notes {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_note_is_its_file_in_the_editor_saving_as_you_type_and_continuing_lists() {
        let mut folded = mozaic_fold::folded!(Notes, crate::mozaic_sticky);
        assert_eq!(folded.ask("note", json!({}))[0]["value"], OPENING);
        assert_eq!(folded.ask("path", json!({})), serde_json::Value::Null);
        folded.fold(
            "note-opened",
            json!({"path": "/home/Notes/Stickies/sticky-1.md", "firstLine": ""}),
        );
        assert_eq!(
            folded.ask("path", json!({})),
            "/home/Notes/Stickies/sticky-1.md"
        );
        let note = folded.ask("note", json!({}));
        assert_eq!(note[0]["_tag"], "editor");
        assert_eq!(note[0]["path"], "/home/Notes/Stickies/sticky-1.md");
        assert_eq!(note[0]["view"], "edit");
        assert_eq!(note[0]["contentKind"], TEXT);
        assert_eq!(note[0]["changed"], "note-changed");
        assert_eq!(note[0]["continueLists"], "continue-lists");
        assert_eq!(note[0]["autoSave"], "autosave");
        assert_eq!(note[0]["setView"], serde_json::Value::Null);
    }

    #[test]
    fn a_sticky_note_starts_yellow_and_its_menu_picks_any_palette_color() {
        let mut folded = mozaic_fold::folded!(Notes, crate::mozaic_sticky);
        assert_eq!(folded.ask("tint", json!({})), serde_json::Value::Null);
        let menu = folded.ask("note-menu", json!({}));
        assert_eq!(menu[0]["label"], COLOR);
        assert_eq!(menu[0]["description"], "Yellow");
        let picks = menu[0]["does"]["value"].as_array().unwrap();
        assert_eq!(picks.len(), COLORS.len());
        assert_eq!(picks[2]["label"], "Yellow");
        assert_eq!(picks[2]["current"], true);
        assert_eq!(picks[2]["swatch"], "yellow");
        assert_eq!(picks[3]["sent"]["request"], SET_COLOR);
        assert_eq!(picks[3]["sent"]["payload"], r#"{"color":"green"}"#);
        folded.fold("note-colored", json!({"color": "green"}));
        assert_eq!(folded.ask("tint", json!({})), "green");
        let menu = folded.ask("note-menu", json!({}));
        assert_eq!(menu[0]["description"], "Green");
        assert_eq!(menu[0]["does"]["value"][2]["current"], false);
        assert_eq!(menu[0]["does"]["value"][3]["current"], true);
    }

    #[test]
    fn a_note_is_named_for_its_first_line_or_sticky_note_while_it_has_none() {
        let mut folded = mozaic_fold::folded!(Notes, crate::mozaic_sticky);
        assert_eq!(folded.ask("name", json!({})), UNNAMED);
        folded.fold(
            "note-opened",
            json!({"path": "/notes/a.md", "firstLine": "Groceries"}),
        );
        assert_eq!(folded.ask("name", json!({})), "Groceries");
        folded.fold("note-saved", json!({"firstLine": "Call Sam"}));
        assert_eq!(folded.ask("name", json!({})), "Call Sam");
        folded.fold("note-saved", json!({"firstLine": ""}));
        assert_eq!(folded.ask("name", json!({})), UNNAMED);
    }
}
