use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::shape::{Case, Def, Field, Named, Shapes, Ty};

const PARTS: &str = "\n## Parts of blocks\n\nWhat the blocks' fields hold, by name.\n";

const DEFAULT_MARK: &str = "@default";

const PAGE_HEAD: &str = "# Blocks an app can draw

This page is made from Mozaic's [`wit/ui.wit`](../../wit/ui.wit), so don't edit it by hand: change the doc comments there, then run `UPDATE_GOLDEN=1 cargo test -p mozaic-ui-shapes`.

What an app or a panel shows is the list of blocks its query answers, from the `section` interface of `ui.wit`: `mozaic_ui::Block` in Rust, where a block's record, such as `Row` or `Action`, can be built with `..Default::default()` after the fields you set, so a field added later never breaks your extension. They're written here as a sketch writes them, in JSON, such as `{ \"code\": { \"text\": \"fn main() {}\", \"language\": \"rust\" } }`, and named as `ui.wit` names them. `mozaic guide blocks <name>…` prints the ones you name. The [reference](reference.md#blocks-an-app-can-draw) says how an app uses them.
";

fn article(name: &str) -> &'static str {
    if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

fn described(ty: &Ty, shapes: &Shapes) -> String {
    match ty {
        Ty::Named(name) if !is_enum(name, shapes) => format!("{} `{name}`", article(name)),
        Ty::Bool | Ty::String | Ty::Named(_) => listed(ty, shapes),
        Ty::U8 | Ty::U16 | Ty::U32 | Ty::U64 | Ty::S8 | Ty::S16 | Ty::S32 | Ty::S64 => {
            "a whole number".to_owned()
        }
        Ty::F32 | Ty::F64 => "a number".to_owned(),
        Ty::Char => "one letter".to_owned(),
        Ty::Option(inner) => described(inner, shapes),
        Ty::List(item) => format!("a list of {}", listed(item, shapes)),
        Ty::Tuple(items) => format!(
            "a list of {}",
            items
                .iter()
                .map(|item| described(item, shapes))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn is_enum(name: &str, shapes: &Shapes) -> bool {
    matches!(
        shapes.named(name).map(|named| &named.def),
        Some(Def::Enum(_))
    )
}

fn listed(ty: &Ty, shapes: &Shapes) -> String {
    match ty {
        Ty::Bool => "true or false".to_owned(),
        Ty::U8 | Ty::U16 | Ty::U32 | Ty::U64 | Ty::S8 | Ty::S16 | Ty::S32 | Ty::S64 => {
            "whole numbers".to_owned()
        }
        Ty::F32 | Ty::F64 => "numbers".to_owned(),
        Ty::Char => "letters".to_owned(),
        Ty::String => "text".to_owned(),
        Ty::Option(inner) => listed(inner, shapes),
        Ty::List(item) => format!("lists of {}", listed(item, shapes)),
        Ty::Tuple(items) => format!(
            "lists of {}",
            items
                .iter()
                .map(|item| listed(item, shapes))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Ty::Named(name) => match shapes.named(name).map(|named| &named.def) {
            Some(Def::Enum(cases)) => format!(
                "one of {}",
                cases
                    .iter()
                    .map(|case| format!("`{}`", case.name))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => format!("`{name}`"),
        },
    }
}

fn said(doc: Option<&str>) -> String {
    doc.map(|doc| {
        doc.split_whitespace()
            .filter(|word| *word != DEFAULT_MARK)
            .collect::<Vec<_>>()
            .join(" ")
    })
    .unwrap_or_default()
}

fn field_line(text: &mut String, field: &Field, shapes: &Shapes) {
    let optional = if matches!(field.ty, Ty::Option(_)) {
        ", optional"
    } else {
        ""
    };
    let doc = said(field.doc.as_deref());
    let _ = write!(
        text,
        "- `{}` ({}{optional})",
        field.name,
        described(&field.ty, shapes)
    );
    if !doc.is_empty() {
        let _ = write!(text, ": {doc}");
    }
    text.push('\n');
}

fn paragraph(text: &mut String, doc: Option<&str>) {
    let doc = said(doc);
    if !doc.is_empty() {
        let _ = writeln!(text, "{doc}\n");
    }
}

fn record_of<'t, 's>(ty: &'t Ty, shapes: &'s Shapes) -> Option<(&'t str, &'s Named, &'s [Field])> {
    let Ty::Named(name) = ty else {
        return None;
    };
    let named = shapes.named(name)?;
    match &named.def {
        Def::Record(fields) => Some((name, named, fields)),
        _ => None,
    }
}

fn block(text: &mut String, case: &Case, shapes: &Shapes, printed: &mut BTreeMap<String, String>) {
    let _ = writeln!(text, "\n### `{}`\n", case.name);
    paragraph(text, case.doc.as_deref());
    let Some(ty) = &case.ty else {
        let _ = writeln!(text, "Holds nothing: `\"{}\"`.", case.name);
        return;
    };
    let Some((name, named, fields)) = record_of(ty, shapes) else {
        let _ = writeln!(
            text,
            "`{{ \"{}\": … }}`, holding {}.",
            case.name,
            described(ty, shapes)
        );
        return;
    };
    if let Some(first) = printed.get(name) {
        let _ = writeln!(
            text,
            "`{{ \"{}\": {{ … }} }}`, with the fields of `{first}` above.",
            case.name
        );
        return;
    }
    printed.insert(name.to_owned(), case.name.clone());
    paragraph(text, named.doc.as_deref());
    let _ = writeln!(text, "`{{ \"{}\": {{ … }} }}`, with:\n", case.name);
    for field in fields {
        field_line(text, field, shapes);
    }
}

fn named_in(ty: &Ty, names: &mut BTreeSet<String>) {
    match ty {
        Ty::Named(name) => {
            names.insert(name.clone());
        }
        Ty::Option(inner) | Ty::List(inner) => named_in(inner, names),
        Ty::Tuple(items) => items.iter().for_each(|item| named_in(item, names)),
        _ => {}
    }
}

fn held(named: &Named, names: &mut BTreeSet<String>) {
    match &named.def {
        Def::Record(fields) => fields.iter().for_each(|field| named_in(&field.ty, names)),
        Def::Variant(cases) => cases
            .iter()
            .filter_map(|case| case.ty.as_ref())
            .for_each(|ty| named_in(ty, names)),
        Def::Enum(_) => {}
    }
}

fn without_enums(names: &mut BTreeSet<String>, shapes: &Shapes) {
    names.retain(|name| {
        !matches!(
            shapes.named(name).map(|named| &named.def),
            Some(Def::Enum(_)) | None
        )
    });
}

fn parts(shapes: &Shapes) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (name, named) in &shapes.types {
        if *name != shapes.root {
            held(named, &mut names);
        }
    }
    shapes
        .blocks()
        .iter()
        .filter_map(|case| case.ty.as_ref())
        .filter(|ty| record_of(ty, shapes).is_none())
        .for_each(|ty| named_in(ty, &mut names));
    names.remove(&shapes.root);
    without_enums(&mut names, shapes);
    names
}

fn parts_of(cases: &[&Case], shapes: &Shapes) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut next = BTreeSet::new();
    cases
        .iter()
        .filter_map(|case| case.ty.as_ref())
        .for_each(|ty| named_in(ty, &mut next));
    while let Some(name) = next.pop_first() {
        if name == shapes.root || !found.insert(name.clone()) {
            continue;
        }
        if let Some(named) = shapes.named(&name) {
            held(named, &mut next);
        }
    }
    without_enums(&mut found, shapes);
    found
}

fn part(text: &mut String, name: &str, shapes: &Shapes) {
    let Some(named) = shapes.named(name) else {
        return;
    };
    let _ = writeln!(text, "\n### `{name}`\n");
    paragraph(text, named.doc.as_deref());
    match &named.def {
        Def::Record(fields) => {
            for field in fields {
                field_line(text, field, shapes);
            }
        }
        Def::Variant(cases) => {
            text.push_str("One of:\n\n");
            for case in cases {
                let holds = match &case.ty {
                    Some(ty) => format!(
                        "`{{ \"{}\": … }}`, holding {}",
                        case.name,
                        described(ty, shapes)
                    ),
                    None => format!("`\"{}\"`", case.name),
                };
                let doc = said(case.doc.as_deref());
                if doc.is_empty() {
                    let _ = writeln!(text, "- {holds}");
                } else {
                    let _ = writeln!(text, "- {holds}: {doc}");
                }
            }
        }
        Def::Enum(_) => {}
    }
}

pub fn every_block(shapes: &Shapes) -> String {
    let mut text = String::new();
    let mut printed = BTreeMap::new();
    for case in shapes.blocks() {
        block(&mut text, case, shapes, &mut printed);
    }
    text.push_str(PARTS);
    let headed = |name: &String| printed.get(name).is_some_and(|case| case == name);
    for name in parts(shapes).iter().filter(|name| !headed(name)) {
        part(&mut text, name, shapes);
    }
    text
}

fn contents(shapes: &Shapes) -> String {
    shapes
        .blocks()
        .iter()
        .map(|case| format!("[`{0}`](#{0})", case.name))
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn blocks_page(shapes: &Shapes) -> String {
    format!(
        "{PAGE_HEAD}\n{}\n\n## Blocks\n{}",
        contents(shapes),
        every_block(shapes)
    )
}

pub fn named_blocks(shapes: &Shapes, names: &[&str]) -> Result<String, String> {
    let known = parts(shapes);
    let mut cases = Vec::new();
    let mut asked_parts = Vec::new();
    for name in names {
        match shapes.blocks().iter().find(|case| case.name == *name) {
            Some(case) => cases.push(case),
            None if known.contains(*name) => asked_parts.push(*name),
            None => return Err(format!("no block or part of one is called {name}")),
        }
    }
    let mut text = String::new();
    let mut printed = BTreeMap::new();
    for case in &cases {
        block(&mut text, case, shapes, &mut printed);
    }
    for name in &asked_parts {
        part(&mut text, name, shapes);
    }
    let used: Vec<String> = parts_of(&cases, shapes)
        .into_iter()
        .filter(|name| !printed.contains_key(name) && !asked_parts.contains(&name.as_str()))
        .collect();
    if !used.is_empty() {
        text.push_str(PARTS);
        for name in &used {
            part(&mut text, name, shapes);
        }
    }
    Ok(text.trim_start().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::shapes;

    #[test]
    fn every_block_is_in_the_text() {
        let shapes = shapes();
        let text = every_block(shapes);
        for case in shapes.blocks() {
            assert!(
                text.contains(&format!("\n### `{}`\n", case.name)),
                "{} isn't in the text",
                case.name
            );
        }
    }

    #[test]
    fn a_block_lists_its_fields_and_a_part_its_own() {
        let text = every_block(shapes());
        assert!(text.contains("### `code`\n\nCode shown as it is"));
        assert!(text.contains("- `language` (text, optional): Its language"));
        assert!(text.contains("\n### `list-entry`\n"));
        assert!(text.contains("- `grouping` (one of `as-given`, `by-workspace`, `by-group`)"));
        assert!(text.contains("- `{ \"request\": … }`, holding a `sent`"));
        assert!(text.contains("- `buttons` (a list of `action`)"));
        assert!(text.contains("- `primary` (an `action`, optional)"));
        assert!(text.contains("`{ \"back\": { … } }`, with the fields of `action` above."));
        assert!(!text.contains("\n### `action`\n\n- `label`"));
    }

    #[test]
    fn a_record_a_block_holds_in_a_list_is_described_as_a_part() {
        let text = every_block(shapes());
        assert!(text.contains("\n### `stat`\n"), "{text}");
        assert!(text.contains("- `change` (text, optional)"));
        assert!(text.contains("- `tone` (one of"));
    }

    #[test]
    fn named_blocks_print_only_those_with_the_parts_they_use() {
        let text = named_blocks(shapes(), &["code"]).unwrap();
        assert!(text.starts_with("### `code`\n"), "{text}");
        assert!(!text.contains("### `markdown`"));
        assert!(!text.contains("## Parts of blocks"));
        let text = named_blocks(shapes(), &["listing"]).unwrap();
        assert!(text.starts_with("### `listing`\n"), "{text}");
        assert!(text.contains("## Parts of blocks"));
        assert!(text.contains("\n### `list-entry`\n"));
        assert!(!text.contains("\n### `block`\n"));
    }

    #[test]
    fn a_record_printed_as_a_blocks_fields_is_not_printed_again_as_a_part() {
        let text = named_blocks(shapes(), &["primary"]).unwrap();
        assert!(text.contains("`{ \"primary\": { … } }`, with:"), "{text}");
        assert!(!text.contains("\n### `action`\n"), "{text}");
    }

    #[test]
    fn a_part_can_be_asked_for_by_name_and_an_unknown_name_is_refused() {
        let text = named_blocks(shapes(), &["list-entry"]).unwrap();
        assert!(text.starts_with("### `list-entry`\n"), "{text}");
        assert!(text.contains("`unfold`"), "{text}");
        let error = named_blocks(shapes(), &["nonsense"]).unwrap_err();
        assert!(error.contains("nonsense"), "{error}");
    }
}
