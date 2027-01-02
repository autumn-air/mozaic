use std::fmt::Write;

use mozaic_design::{recipe, recipes as every_recipe};
use mozaic_ui_shapes::{Case, Shapes, Ty, UI_WIT, every_block, named_blocks, shapes};

use crate::guide::{self, Item, Kind, LIMIT, Wit};

pub const TABLES: &str = "tables";
pub const BLOCKS: &str = "blocks";
pub const RECIPES: &str = "recipes";

const LISTED_IN: &str = "tables";
const PLACE: &str = "place";
const ITEM: &str = "item";
const SHELL_COMMAND: &str = "shell-command";
const BUILT_IN: [&str; 19] = [
    "option", "list", "result", "tuple", "borrow", "own", "string", "bool", "char", "u8", "u16",
    "u32", "u64", "s8", "s16", "s32", "s64", "f32", "f64",
];

const TABLES_ASK: &str = "`mozaic guide tables <name>…`";
const TABLES_EXAMPLE: &str = "mozaic guide tables item shell-command";
const BLOCKS_ASK: &str = "`mozaic guide blocks <name>…`";
const BLOCKS_EXAMPLE: &str = "mozaic guide blocks code listing";
const RECIPES_ASK: &str = "`mozaic guide recipes <name>…`";
const RECIPES_EXAMPLE: &str = "mozaic guide recipes pr-tour";

const BLOCKS_HEAD: &str = "# Blocks an app can draw

What an app or a panel shows is the list of blocks its query answers, from the `section` interface of Mozaic's `wit/ui.wit`: `mozaic_ui::Block` in Rust, where a block's record, such as `Row` or `Action`, can be built with `..Default::default()` after the fields you set, so a field added later never breaks your extension (`Entry` too, since the enums and variants it holds, such as `tone` and `does`, mark a default case). They're written here as a sketch writes them, in JSON, such as `{ \"code\": { \"text\": \"fn main() {}\", \"language\": \"rust\" } }`, and named as ui.wit names them.
";

const RECIPES_HEAD: &str = "# Recipes for pages that read well

Each recipe lays out a page you'll make often, block by block, written as a sketch writes them; an app's query answers the same blocks. Follow one before you draw a page of that kind, then fix what `sketch_check`, or `mozaic_design::check` in your tests, still names.
";

pub struct Installed<'a> {
    pub name: &'a str,
    pub pkg: &'a str,
    pub manifest: &'a str,
}

struct Manifest<'a> {
    name: &'a str,
    pkg: &'a str,
    tables: toml::Table,
}

struct Table<'w> {
    written: &'w str,
    home: &'w str,
    record: &'w Item,
}

pub fn is_part(name: &str) -> bool {
    name == TABLES || name == BLOCKS || name == RECIPES
}

pub fn words(asked: Option<&str>) -> Vec<&str> {
    asked
        .unwrap_or_default()
        .split(|letter: char| letter.is_whitespace() || letter == ',')
        .filter(|word| !word.is_empty())
        .collect()
}

fn first_sentence(doc: &str) -> String {
    let flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.find(". ") {
        Some(at) => flat[..=at].to_owned(),
        None => flat,
    }
}

fn index_line(name: &str, doc: Option<&str>) -> String {
    match doc {
        Some(doc) => format!("- `{name}`: {}", first_sentence(doc)),
        None => format!("- `{name}`"),
    }
}

fn whole_or_index(head: &str, whole: &str, index: &[String], ask: &str, example: &str) -> String {
    let text =
        format!("{head}\n{ask} prints only the ones you name, such as `{example}`.\n\n{whole}");
    if text.chars().count() <= LIMIT {
        return text;
    }
    let mut text = format!(
        "{head}\nAll of them are {} characters, more than one read holds. {ask} prints only the ones you name, such as `{example}`:\n\n",
        text.chars().count()
    );
    for line in index {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn tables_in(wit: &Wit) -> Vec<Table<'_>> {
    let mut tables: Vec<Table> = wit
        .items(LISTED_IN)
        .iter()
        .filter(|item| item.kind == Kind::Use)
        .filter_map(|item| item.text.split_once(".{"))
        .flat_map(|(home, names)| {
            names
                .trim_end_matches('}')
                .split(',')
                .filter_map(move |name| {
                    let name = name.trim();
                    let (record, written) = name.split_once(" as ").unwrap_or((name, name));
                    let record = wit
                        .items(home)
                        .iter()
                        .find(|item| item.kind == Kind::Record && item.name == record.trim())?;
                    Some(Table {
                        written: written.trim(),
                        home,
                        record,
                    })
                })
        })
        .collect();
    tables.sort_by(|one, other| one.written.cmp(other.written));
    tables
}

fn without_its_name(doc: &str, named: &str) -> String {
    let Some(rest) = doc
        .strip_prefix(named)
        .and_then(|rest| rest.strip_prefix(": "))
    else {
        return doc.to_owned();
    };
    let mut letters = rest.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}", first.to_uppercase(), letters.as_str())
    })
}

fn description(wit: &Wit, table: &Table) -> Option<String> {
    let named = format!("`[[{}]]`", table.written);
    let doc = table
        .record
        .doc
        .as_ref()
        .or_else(|| wit.interface_docs.iter().find(|line| line.contains(&named)))?;
    Some(without_its_name(doc, &named))
}

fn names_in(member: &str) -> impl Iterator<Item = &str> {
    member
        .trim_start_matches(|letter: char| letter.is_alphanumeric() || letter == '-')
        .split(|letter: char| !(letter.is_alphanumeric() || letter == '-'))
        .filter(|word| !word.is_empty() && !BUILT_IN.contains(word))
}

fn shaped<'w>(wit: &'w Wit, home: &str, name: &str) -> Option<&'w Item> {
    let is_shape = |item: &&Item| {
        item.name == name
            && matches!(
                item.kind,
                Kind::Record | Kind::Enum | Kind::Variant | Kind::Flags
            )
    };
    wit.items(home).iter().find(is_shape).or_else(|| {
        wit.interfaces
            .iter()
            .flat_map(|(_, items)| items)
            .find(is_shape)
    })
}

fn types_of<'w>(wit: &'w Wit, table: &Table<'w>) -> Vec<&'w Item> {
    let mut found: Vec<&Item> = Vec::new();
    let mut reading = vec![table.record];
    while !reading.is_empty() {
        let mut next = Vec::new();
        for item in reading {
            for name in item
                .members
                .iter()
                .flat_map(|member| names_in(&member.text))
            {
                if let Some(shape) = shaped(wit, table.home, name)
                    && !std::ptr::eq(shape, table.record)
                    && !found.iter().any(|seen| std::ptr::eq(*seen, shape))
                {
                    found.push(shape);
                    next.push(shape);
                }
            }
        }
        reading = next;
    }
    found
}

fn listed(items: Vec<String>) -> Option<String> {
    (!items.is_empty()).then(|| items.join(", "))
}

fn places(installed: &[Manifest]) -> Vec<String> {
    installed
        .iter()
        .flat_map(|manifest| {
            guide::tables_of(&manifest.tables, PLACE)
                .into_iter()
                .filter_map(|table| guide::text_of(table, "id"))
                .map(|id| format!("`{}/{id}`", manifest.pkg))
        })
        .collect()
}

fn shell_commands(installed: &[Manifest]) -> Vec<String> {
    installed
        .iter()
        .flat_map(|manifest| {
            guide::tables_of(&manifest.tables, SHELL_COMMAND)
                .into_iter()
                .filter_map(|table| guide::text_of(table, "name"))
                .map(|name| format!("`mozaic {name}` ({})", manifest.name))
        })
        .collect()
}

fn users(kind: &str, installed: &[Manifest]) -> Vec<String> {
    installed
        .iter()
        .filter(|manifest| !guide::tables_of(&manifest.tables, kind).is_empty())
        .map(|manifest| manifest.name.to_owned())
        .collect()
}

fn installed_line(kind: &str, installed: &[Manifest]) -> Option<String> {
    match kind {
        PLACE | ITEM => {
            listed(places(installed)).map(|places| format!("Places installed now: {places}."))
        }
        SHELL_COMMAND => {
            listed(shell_commands(installed)).map(|commands| format!("Installed now: {commands}."))
        }
        _ => listed(users(kind, installed)).map(|names| format!("Used now by: {names}.")),
    }
}

fn table_text(wit: &Wit, table: &Table, installed: &[Manifest]) -> String {
    let mut text = format!("## [[{}]]\n\n", table.written);
    if let Some(doc) = description(wit, table) {
        let _ = write!(text, "{doc}\n\n");
    }
    for member in &table.record.members {
        text.push_str(&guide::member_line(member));
        text.push('\n');
    }
    let types = types_of(wit, table);
    if !types.is_empty() {
        text.push_str("\nIts types:\n\n");
        for line in types.iter().flat_map(|item| guide::shape_lines(item)) {
            text.push_str(&line);
            text.push('\n');
        }
    }
    if let Some(line) = installed_line(table.written, installed) {
        let _ = write!(text, "\n{line}\n");
    }
    text
}

fn tables_head(docs: &str) -> String {
    format!(
        "# Tables a mozaic.toml can hold

Each is a record in Mozaic's `wit/ui.wit`, named in its `interface tables`, and written as it's named here, such as `[[item]]`. Mozaic checks every table against its record when the extension loads and says what's wrong. A field typed `request-name`, `query-name`, `setting-name`, or `bool-setting` names one of the extension's own, and the load says when it doesn't. Mozaic reads `[settings]`, `[uses]`, `[[section]]`, `[[tool]]`, `[[preset]]`, `not-tools`, `icon`, `color`, and `budgets` itself; {docs}/reference.md has them.
"
    )
}

pub fn tables(names: &[&str], installed: &[Installed], docs: &str) -> Result<String, String> {
    let wit = guide::read(UI_WIT);
    let tables = tables_in(&wit);
    let manifests: Vec<Manifest> = installed
        .iter()
        .map(|each| Manifest {
            name: each.name,
            pkg: each.pkg,
            tables: each.manifest.parse().unwrap_or_default(),
        })
        .collect();
    let text = |table: &Table| table_text(&wit, table, &manifests);
    if names.is_empty() {
        let whole: Vec<String> = tables.iter().map(text).collect();
        let index: Vec<String> = tables
            .iter()
            .map(|table| {
                index_line(
                    &format!("[[{}]]", table.written),
                    description(&wit, table).as_deref(),
                )
            })
            .collect();
        return Ok(whole_or_index(
            &tables_head(docs),
            &whole.join("\n"),
            &index,
            TABLES_ASK,
            TABLES_EXAMPLE,
        ));
    }
    let picked = names
        .iter()
        .map(|name| {
            let bare = name.trim_matches(|letter| letter == '[' || letter == ']');
            tables
                .iter()
                .find(|table| table.written == bare)
                .map(text)
                .ok_or_else(|| {
                    format!("no table is called {name}; `mozaic guide tables` lists them")
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(guide::fitted(picked.join("\n")))
}

fn block_doc<'s>(case: &'s Case, shapes: &'s Shapes) -> Option<&'s str> {
    case.doc.as_deref().or_else(|| match &case.ty {
        Some(Ty::Named(name)) => shapes.named(name)?.doc.as_deref(),
        _ => None,
    })
}

pub fn blocks(names: &[&str]) -> Result<String, String> {
    let shapes = shapes();
    if names.is_empty() {
        let index: Vec<String> = shapes
            .blocks()
            .iter()
            .map(|case| index_line(&case.name, block_doc(case, shapes)))
            .collect();
        return Ok(whole_or_index(
            BLOCKS_HEAD,
            every_block(shapes).trim_start(),
            &index,
            BLOCKS_ASK,
            BLOCKS_EXAMPLE,
        ));
    }
    named_blocks(shapes, names)
        .map(guide::fitted)
        .map_err(|error| format!("{error}; `mozaic guide blocks` lists them"))
}

pub fn recipes(names: &[&str]) -> Result<String, String> {
    if names.is_empty() {
        let index: Vec<String> = every_recipe()
            .iter()
            .map(|recipe| format!("- `{}`: {}.", recipe.name, recipe.purpose()))
            .collect();
        let whole: Vec<&str> = every_recipe().iter().map(|recipe| recipe.text).collect();
        return Ok(whole_or_index(
            RECIPES_HEAD,
            &whole.join("\n"),
            &index,
            RECIPES_ASK,
            RECIPES_EXAMPLE,
        ));
    }
    let picked = names
        .iter()
        .map(|name| {
            recipe(name).map(|recipe| recipe.text).ok_or_else(|| {
                format!("no recipe is called {name}; `mozaic guide recipes` lists them")
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(guide::fitted(picked.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TERMINAL: &str = r#"
[[place]]
id = "prompt.head"
scope = "terminal"
description = "The start of the prompt line."

[[place]]
id = "prompt.where"
scope = "terminal"
description = "After the folder."

[[panel]]
title = "Terminal"
query = "panel"
"#;

    const ASK_AND_RUN: &str = r#"
[[shell-command]]
name = "http"
request = "print-http"
"#;

    fn installed() -> Vec<Installed<'static>> {
        vec![
            Installed {
                name: "ask-and-run",
                pkg: "mozaic:ask-and-run",
                manifest: ASK_AND_RUN,
            },
            Installed {
                name: "terminal",
                pkg: "mozaic:terminal",
                manifest: TERMINAL,
            },
        ]
    }

    fn some(names: &[&str]) -> String {
        tables(names, &installed(), "/sdk/docs/extensions").unwrap()
    }

    #[test]
    fn named_tables_read_as_the_sketch_shows_them() {
        let text = some(&["item", "shell-command"]);
        assert!(text.starts_with("## [[item]]\n\n"), "{text}");
        let expected = [
            "- `place: string` The place, as `package/place`, such as `mozaic:terminal/prompt.where`.\n",
            "- `query: query-name` One of this extension's queries, answering what the place holds: an item, or a list of them drawn side by side.\n",
            "- `shown-while: option<bool-setting>` One of this extension's bool settings: the item shows only while it's on.\n",
            "- `order: option<u32>` Where it sits among the place's items; lower comes first.\n",
            "\nPlaces installed now: `mozaic:terminal/prompt.head`, `mozaic:terminal/prompt.where`.\n",
            "## [[shell-command]]\n\nA `mozaic <name>` command in your terminals, written `[[shell-command]]` in an extension's `mozaic.toml`.\n\n- `name: string` What you type after `mozaic`, such as `http`: lowercase letters, digits, and dashes.\n",
            "\nInstalled now: `mozaic http` (ask-and-run).\n",
        ];
        for line in expected {
            assert!(text.contains(line), "missing {line:?} in\n{text}");
        }
        assert!(text.find("## [[item]]") < text.find("## [[shell-command]]"));
    }

    #[test]
    fn a_table_lists_the_types_its_fields_name() {
        let text = some(&["place"]);
        assert!(text.contains("\nIts types:\n\n"), "{text}");
        assert!(
            text.contains("- `scope`: terminal | window | workspace | panel."),
            "{text}"
        );
        assert!(text.contains("- `holds`: item | blocks."), "{text}");
        let text = some(&["[[command]]"]);
        assert!(
            text.contains("- `command-ask { field: string, placeholder: string }`"),
            "{text}"
        );
    }

    #[test]
    fn a_table_without_a_doc_of_its_own_takes_the_line_of_ui_wit_that_names_it() {
        assert!(
            some(&["panel"])
                .starts_with("## [[panel]]\n\nA kind of panel an extension offers as `[[panel]]`")
        );
        assert!(
            some(&["viewer"]).starts_with("## [[viewer]]\n\nA reading view for some kinds of file")
        );
        assert!(
            some(&["panel-state"]).starts_with("## [[panel-state]]\n\nA dot an extension puts")
        );
    }

    #[test]
    fn a_doc_that_starts_with_the_tables_name_leaves_it_out() {
        let text = some(&["setting-also"]);
        assert!(
            text.starts_with("## [[setting-also]]\n\nOne of the extension's settings shown on another extension's tab"),
            "{text}"
        );
    }

    #[test]
    fn a_table_says_which_extensions_use_it_now() {
        assert!(some(&["panel"]).contains("\nUsed now by: terminal.\n"));
        assert!(!some(&["launcher"]).contains("Used now by"));
    }

    #[test]
    fn every_table_in_ui_wit_has_its_fields() {
        let wit = guide::read(UI_WIT);
        let tables = tables_in(&wit);
        assert!(tables.len() >= 26, "{}", tables.len());
        for table in &tables {
            assert!(!table.record.members.is_empty(), "{}", table.written);
            assert!(
                table
                    .record
                    .members
                    .iter()
                    .all(|member| member.text.contains(':')),
                "{}",
                table.written
            );
        }
    }

    #[test]
    fn an_unknown_table_is_refused_with_where_to_look() {
        let error = tables(&["nonsense"], &installed(), "/sdk").unwrap_err();
        assert!(error.contains("no table is called nonsense"), "{error}");
        assert!(
            error.contains("`mozaic guide tables` lists them"),
            "{error}"
        );
    }

    #[test]
    fn every_table_fits_one_read_whole_or_as_an_index() {
        let text = some(&[]);
        assert!(
            text.starts_with("# Tables a mozaic.toml can hold\n"),
            "{text}"
        );
        assert!(text.contains("/sdk/docs/extensions/reference.md"));
        assert!(text.chars().count() <= LIMIT);
        assert!(text.contains("`[[shell-command]]`") || text.contains("## [[shell-command]]"));
        assert!(text.contains("`mozaic guide tables item shell-command`"));
    }

    #[test]
    fn every_block_fits_one_read_whole_or_as_an_index() {
        let text = blocks(&[]).unwrap();
        assert!(text.starts_with("# Blocks an app can draw\n"), "{text}");
        assert!(text.chars().count() <= LIMIT);
        assert!(text.contains("- `code`: Code shown as it is") || text.contains("### `code`"));
        assert!(text.contains("`mozaic guide blocks code listing`"));
    }

    #[test]
    fn every_recipe_fits_one_read_and_one_can_be_named() {
        let text = recipes(&[]).unwrap();
        assert!(
            text.starts_with("# Recipes for pages that read well\n"),
            "{text}"
        );
        assert!(text.chars().count() <= LIMIT);
        assert!(text.contains("`mozaic guide recipes pr-tour`"));
        assert!(text.contains("## Recipe: a pull request tour"));
        let one = recipes(&["status"]).unwrap();
        assert!(one.starts_with("## Recipe: a status panel\n"), "{one}");
        let error = recipes(&["nonsense"]).unwrap_err();
        assert!(
            error.contains("`mozaic guide recipes` lists them"),
            "{error}"
        );
    }

    #[test]
    fn named_blocks_are_sketchs_text_for_those_blocks() {
        let text = blocks(&["code"]).unwrap();
        assert!(text.starts_with("### `code`\n"), "{text}");
        assert!(every_block(shapes()).contains(&text));
        let error = blocks(&["nonsense"]).unwrap_err();
        assert!(
            error.contains("`mozaic guide blocks` lists them"),
            "{error}"
        );
    }

    #[test]
    fn names_can_be_one_word_each_or_one_part_with_spaces_or_commas() {
        assert_eq!(words(Some("item shell-command")), ["item", "shell-command"]);
        assert_eq!(words(Some("item, place")), ["item", "place"]);
        assert!(words(None).is_empty());
        assert!(is_part("tables") && is_part("blocks") && is_part("recipes") && !is_part("git"));
    }
}
