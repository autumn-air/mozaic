use mozaic_catalog::Extension;
use mozaic_ui::{CommandInput, Does, Entry, FieldInput, ScratchKind, Sheet, SheetInput};

use crate::mozaic_scratch::RecentScratch;

const NOTE: &str = "note";

pub struct Offered {
    id: String,
    kind: ScratchKind,
}

pub fn offered(installed: Vec<Extension>) -> Vec<Offered> {
    installed
        .into_iter()
        .flat_map(|extension| {
            let pkg = extension.pkg;
            extension.scratches.into_iter().map(move |kind| Offered {
                id: format!("{pkg}/{}", kind.id),
                kind,
            })
        })
        .collect()
}

pub fn unran(command: &str, line: &str) -> String {
    let prefix = format!("{command} '");
    line.strip_prefix(&prefix)
        .and_then(|quoted| quoted.strip_suffix('\''))
        .map_or_else(|| line.to_owned(), |text| text.replace("'\\''", "'"))
}

fn input(kind: &ScratchKind, text: Option<&str>) -> Option<SheetInput> {
    match (kind.mode.as_deref(), &kind.command, text) {
        (Some(prefix), _, text) if prefix != NOTE => Some(SheetInput::Field(FieldInput {
            prefix: prefix.to_owned(),
            text: text.unwrap_or_default().to_owned(),
        })),
        (_, Some(command), text) => Some(SheetInput::Command(CommandInput {
            name: kind.name.clone(),
            command: command.clone(),
            example: kind.example.clone(),
            text: text.map(|text| unran(command, text)).unwrap_or_default(),
        })),
        (_, None, Some(text)) => Some(SheetInput::Typed {
            value: text.to_owned(),
        }),
        _ => None,
    }
}

fn opening(offered: &Offered, text: Option<&str>) -> Does {
    let Offered { id, kind } = offered;
    if kind.mode.as_deref() == Some(NOTE) {
        return Does::Note {
            value: kind.name.clone(),
        };
    }
    Does::Sheet(Sheet {
        title: kind.name.clone(),
        request: "start-scratch".to_owned(),
        payload: serde_json::json!({ "kind": id, "cwd": "" }).to_string(),
        panel: kind.panel.clone(),
        keep: Some("keep-scratch".to_owned()),
        dismiss: Some("close-scratch".to_owned()),
        input: input(kind, text),
    })
}

pub fn fresh(offered: &[Offered], recent: &[RecentScratch]) -> Vec<Entry> {
    let last = recent.first().map(|scratch| scratch.kind.as_str());
    let (used, rest): (Vec<&Offered>, Vec<&Offered>) = offered
        .iter()
        .partition(|offered| Some(offered.id.as_str()) == last);
    used.into_iter()
        .chain(rest)
        .map(|offered| Entry {
            label: offered.kind.name.clone(),
            description: Some(offered.kind.hint.clone()),
            current: false,
            does: opening(offered, None),
        })
        .collect()
}

pub fn earlier(offered: &[Offered], recent: &[RecentScratch]) -> Vec<Entry> {
    recent
        .iter()
        .filter_map(|scratch| {
            let known = offered.iter().find(|offered| offered.id == scratch.kind)?;
            let label = match &known.kind.command {
                Some(command) => unran(command, &scratch.text),
                None => scratch.text.clone(),
            };
            Some(Entry {
                label,
                description: Some(known.kind.name.clone()),
                current: false,
                does: opening(known, Some(&scratch.text)),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(id: &str, name: &str, mode: Option<&str>, command: Option<&str>) -> ScratchKind {
        ScratchKind {
            id: id.to_owned(),
            name: name.to_owned(),
            hint: format!("{name}, briefly"),
            panel: "mozaic:terminal".to_owned(),
            mode: mode.map(str::to_owned),
            command: command.map(str::to_owned),
            example: None,
            save: None,
            saves_to: None,
        }
    }

    fn offered() -> Vec<Offered> {
        [
            (
                "mozaic:agent/ask",
                kind("ask", "Ask Claude", Some("@"), None),
            ),
            ("mozaic:file/note", kind("note", "Note", Some(NOTE), None)),
            ("mozaic:terminal/shell", kind("shell", "Shell", None, None)),
            (
                "mozaic:terminal/http",
                kind("http", "HTTP / JSON", None, Some("mozaic http")),
            ),
        ]
        .into_iter()
        .map(|(id, kind)| Offered {
            id: id.to_owned(),
            kind,
        })
        .collect()
    }

    fn recent(kind: &str, text: &str) -> RecentScratch {
        RecentScratch {
            kind: kind.to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_new_scratch_of_each_kind_the_one_used_last_first_each_opening_as_it_should() {
        let entries = fresh(&offered(), &[recent("mozaic:terminal/shell", "ls")]);
        let labels: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
        assert_eq!(labels, ["Shell", "Ask Claude", "Note", "HTTP / JSON"]);
        assert!(matches!(&entries[2].does, Does::Note { value } if value == "Note"));
        let Does::Sheet(shell) = &entries[0].does else {
            panic!("a shell opens as a sheet")
        };
        assert_eq!(
            (
                shell.request.as_str(),
                shell.payload.as_str(),
                shell.keep.as_deref()
            ),
            (
                "start-scratch",
                r#"{"cwd":"","kind":"mozaic:terminal/shell"}"#,
                Some("keep-scratch")
            )
        );
        assert!(shell.input.is_none());
        let Does::Sheet(ask) = &entries[1].does else {
            panic!("asking Claude opens as a sheet")
        };
        assert!(
            matches!(&ask.input, Some(SheetInput::Field(field)) if field.prefix == "@" && field.text.is_empty())
        );
    }

    #[test]
    fn a_recent_scratch_opens_its_kind_again_with_what_you_ran_read_back_as_you_typed_it() {
        let recent = [
            recent("mozaic:terminal/http", "mozaic http 'GET :3000/it'\\''s'"),
            recent("mozaic:agent/ask", "why?"),
            recent("me:gone/kind", "lost"),
        ];
        let entries = earlier(&offered(), &recent);
        let labels: Vec<(&str, &str)> = entries
            .iter()
            .map(|entry| (entry.label.as_str(), entry.description.as_deref().unwrap()))
            .collect();
        assert_eq!(
            labels,
            [("GET :3000/it's", "HTTP / JSON"), ("why?", "Ask Claude")]
        );
        let Does::Sheet(http) = &entries[0].does else {
            panic!("HTTP opens as a sheet")
        };
        let Some(SheetInput::Command(input)) = &http.input else {
            panic!("HTTP starts in its command field")
        };
        assert_eq!(
            (input.command.as_str(), input.text.as_str()),
            ("mozaic http", "GET :3000/it's")
        );
    }
}
