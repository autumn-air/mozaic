use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context;
use mozaic_witgen::{Validator, WitPackage};

pub const UI_WIT: &str = "ui.wit";
pub const REQUEST: &str = "request-name";
pub const QUERY: &str = "query-name";
pub const SETTING: &str = "setting-name";
pub const BOOL_SETTING: &str = "bool-setting";

const NAMES: [&str; 4] = [REQUEST, QUERY, SETTING, BOOL_SETTING];
const TABLES: &str = "tables";

const SHAPES: &str = "package mozaic:kit-shapes@0.1.0;
interface shapes {
  use mozaic:ui/section@0.1.0.{block, choice-option, entry, here, item, mark};
  use mozaic:ui/selection-action@0.1.0.{selection};
  use mozaic:ui/layout@0.1.0.{arrangement, docked};
  use mozaic:ui/streams@0.1.0.{stream-item};
  use mozaic:ui/input-mode@0.1.0.{field-attachment, bar-item};
  use mozaic:ui/rail-action@0.1.0.{rails};
  type choices = result<list<choice-option>, string>;
  type drawn = result<list<block>, string>;
  type text = string;
  type key = option<string>;
  record rail-args { rails: rails }
  record here-args { here: here }
  record path-args { path: string }
  record content-ref { hash: string, bytes: u64 }
  record viewer-args { path: string, content: content-ref }
  type marks = list<mark>;
  record count-args { count: u32 }
  record id-args { id: string }
  type stream-items = list<stream-item>;
  type entries = result<list<entry>, string>;
  type strings = list<string>;
  type bar-items = list<bar-item>;
  type attachments = list<field-attachment>;
  record selected-args { selection: selection, text: string }
  type noted = result<string, string>;
  record panel-args { panel: string }
  type targeted = result<item, string>;
  type flag = bool;
  type status = option<item>;
}";

pub type Named = Vec<(Vec<String>, String)>;

pub struct Kit {
    tables: BTreeMap<String, (Validator, Named)>,
    pub content: Validator,
    pub count: Validator,
    pub here_args: Validator,
    pub choices: Validator,
    pub drawn: Validator,
    pub text: Validator,
    pub key: Validator,
    pub rail_args: Validator,
    pub path_args: Validator,
    pub marks: Validator,
    pub viewer_args: Validator,
    pub count_args: Validator,
    pub id_args: Validator,
    pub stream_items: Validator,
    pub entries: Validator,
    pub strings: Validator,
    pub bar_items: Validator,
    pub arrangement: Validator,
    pub docked: Validator,
    pub attachments: Validator,
    pub selected_args: Validator,
    pub noted: Validator,
    pub panel_args: Validator,
    pub targeted: Validator,
    pub flag: Validator,
    pub status: Validator,
}

impl Kit {
    pub fn read(wit: &Path) -> anyhow::Result<Self> {
        let path = wit.join(UI_WIT);
        let ui = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        Self::parse(&ui).with_context(|| format!("reading {}", path.display()))
    }

    pub fn parse(ui: &str) -> anyhow::Result<Self> {
        let kit = WitPackage::parse(&[ui])?;
        let shapes = WitPackage::parse(&[ui, SHAPES])?;
        let tables = kit
            .validators(TABLES)?
            .into_iter()
            .map(|(kind, shape)| {
                let named = kit.named_fields(TABLES, &kind, &NAMES)?;
                Ok((kind, (shape, named)))
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Kit {
            tables,
            content: kit.validator("section", "content")?,
            count: kit.validator("section", "count")?,
            here_args: shapes.validator("shapes", "here-args")?,
            choices: shapes.validator("shapes", "choices")?,
            drawn: shapes.validator("shapes", "drawn")?,
            text: shapes.validator("shapes", "text")?,
            key: shapes.validator("shapes", "key")?,
            rail_args: shapes.validator("shapes", "rail-args")?,
            path_args: shapes.validator("shapes", "path-args")?,
            marks: shapes.validator("shapes", "marks")?,
            viewer_args: shapes.validator("shapes", "viewer-args")?,
            count_args: shapes.validator("shapes", "count-args")?,
            id_args: shapes.validator("shapes", "id-args")?,
            stream_items: shapes.validator("shapes", "stream-items")?,
            entries: shapes.validator("shapes", "entries")?,
            strings: shapes.validator("shapes", "strings")?,
            bar_items: shapes.validator("shapes", "bar-items")?,
            arrangement: shapes.validator("shapes", "arrangement")?,
            docked: shapes.validator("shapes", "docked")?,
            attachments: shapes.validator("shapes", "attachments")?,
            selected_args: shapes.validator("shapes", "selected-args")?,
            noted: shapes.validator("shapes", "noted")?,
            panel_args: shapes.validator("shapes", "panel-args")?,
            targeted: shapes.validator("shapes", "targeted")?,
            flag: shapes.validator("shapes", "flag")?,
            status: shapes.validator("shapes", "status")?,
        })
    }

    pub fn table(&self, kind: &str) -> Option<&Validator> {
        self.tables.get(kind).map(|(shape, _)| shape)
    }

    pub fn named(&self, kind: &str) -> &[(Vec<String>, String)] {
        self.tables
            .get(kind)
            .map_or(&[], |(_, named)| named.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kit_names_its_tables_as_theyre_written() {
        let kit = Kit::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wit")).unwrap();
        assert!(kit.table("item").is_some());
        assert!(kit.table("placed-item").is_none());
        assert!(kit.table("shell-command").is_some());
        assert!(kit.table("nonsense").is_none());
    }

    #[test]
    fn a_table_says_which_fields_name_the_extensions_own_requests_queries_and_settings() {
        let kit = Kit::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wit")).unwrap();
        let named = |kind: &str| -> Vec<(String, String)> {
            kit.named(kind)
                .iter()
                .map(|(path, name)| (path.join("."), name.clone()))
                .collect()
        };
        assert_eq!(
            named("item"),
            [
                ("query".to_owned(), QUERY.to_owned()),
                ("shownWhile".to_owned(), BOOL_SETTING.to_owned())
            ]
        );
        assert_eq!(
            named("setting-editor"),
            [
                ("request".to_owned(), REQUEST.to_owned()),
                ("settings".to_owned(), SETTING.to_owned())
            ]
        );
        assert!(named("theme").is_empty());
    }
}
