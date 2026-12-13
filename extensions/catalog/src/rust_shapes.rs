use crate::guide::{Item, Kind, Wit, split_top};

fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split(['-', '_']).filter(|word| !word.is_empty())
}

pub fn pascal(name: &str) -> String {
    words(name)
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

pub fn snake(name: &str) -> String {
    words(name).collect::<Vec<_>>().join("_")
}

fn generic<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.strip_prefix(name)?
        .strip_prefix('<')?
        .strip_suffix('>')
}

pub fn rust_type(wit: &str) -> String {
    let wit = wit.trim();
    if let Some(inner) = generic(wit, "option") {
        return format!("Option<{}>", rust_type(inner));
    }
    if let Some(inner) = generic(wit, "list") {
        return if inner.trim() == "u8" {
            "Bytes".to_owned()
        } else {
            format!("Vec<{}>", rust_type(inner))
        };
    }
    if let Some(inner) = generic(wit, "tuple") {
        let items: Vec<String> = split_top(inner)
            .iter()
            .map(|item| rust_type(item))
            .collect();
        return format!("({},)", items.join(", "));
    }
    if let Some(inner) = generic(wit, "result") {
        let parts = split_top(inner);
        let arm = |at: usize| match parts.get(at).map(String::as_str) {
            None | Some("_") => "()".to_owned(),
            Some(part) => rust_type(part),
        };
        return format!("WitResult<{}, {}>", arm(0), arm(1));
    }
    match wit {
        "bool" | "u8" | "u16" | "u32" | "s8" | "s16" | "s32" | "char" | "string" => match wit {
            "string" => "String".to_owned(),
            "s8" => "i8".to_owned(),
            "s16" => "i16".to_owned(),
            "s32" => "i32".to_owned(),
            other => other.to_owned(),
        },
        "u64" => "U64".to_owned(),
        "s64" => "S64".to_owned(),
        "f32" => "F32".to_owned(),
        "f64" => "F64".to_owned(),
        named => pascal(named),
    }
}

fn field_of(text: &str) -> Option<String> {
    let (name, ty) = text.split_once(':')?;
    Some(format!("{}: {}", snake(name.trim()), rust_type(ty)))
}

fn fields_of(params: &str) -> Vec<String> {
    split_top(params)
        .iter()
        .filter_map(|param| field_of(param))
        .collect()
}

fn record_line(item: &Item) -> String {
    let fields: Vec<String> = item
        .members
        .iter()
        .filter_map(|member| field_of(&member.text))
        .collect();
    format!("- `{} {{ {} }}`", pascal(&item.name), fields.join(", "))
}

fn heard(item: &Item) -> Vec<(String, String)> {
    let Some((path, names)) = item.text.rsplit_once(".{") else {
        return Vec::new();
    };
    let owner = path
        .split('/')
        .next()
        .filter(|owner| owner.contains(':'))
        .map(|owner| owner.replace([':', '-'], "_"));
    names
        .trim_end_matches('}')
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|entry| {
            let (name, alias) = entry.split_once(" as ").unwrap_or((entry, entry));
            let payload = match &owner {
                Some(owner) => format!("{owner}::{}", pascal(name)),
                None => pascal(name),
            };
            (snake(alias), payload)
        })
        .collect()
}

fn folded(item: &Item) -> Vec<String> {
    let Some((_, names)) = item.text.rsplit_once(".{") else {
        return Vec::new();
    };
    names
        .trim_end_matches('}')
        .split(',')
        .map(|name| {
            name.trim()
                .split(" as ")
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

pub fn lines(wit: &Wit) -> Vec<String> {
    let mut lines = Vec::new();
    let folds: Vec<String> = wit.items("folds").iter().flat_map(folded).collect();
    let queries: Vec<&Item> = wit
        .items("queries")
        .iter()
        .filter(|item| item.kind == Kind::Func)
        .collect();
    if !folds.is_empty() || !queries.is_empty() {
        lines.push(
            "In `src/folds.rs`, `impl Fold for` your state, a struct that is `Default`, `Serialize`, and `Deserialize`:"
                .to_owned(),
        );
        lines.push(String::new());
        for fact in &folds {
            lines.push(format!(
                "- `fn {}(&mut self, event: Event<{}>) -> Result<(), String>`",
                snake(fact),
                pascal(fact)
            ));
        }
        for query in &queries {
            let params = fields_of(&query.text);
            let rest = if params.is_empty() {
                String::new()
            } else {
                format!(", {}", params.join(", "))
            };
            lines.push(format!(
                "- `fn {}(&self{rest}) -> {}Reply`, where `{}Reply` is `{}`",
                snake(&query.name),
                pascal(&query.name),
                pascal(&query.name),
                rust_type(query.returns())
            ));
        }
        lines.push(String::new());
    }
    let heard: Vec<(String, String)> = wit.items("reacts").iter().flat_map(heard).collect();
    let requests: Vec<&Item> = wit
        .items("requests")
        .iter()
        .filter(|item| item.kind == Kind::Func)
        .collect();
    if !heard.is_empty() || !requests.is_empty() {
        lines.push(
            "In `src/reactor.rs`, `impl Reactor for` your reactor, each returning `Result`:"
                .to_owned(),
        );
        lines.push(String::new());
        for (method, payload) in &heard {
            lines.push(format!(
                "- `fn {method}(&mut self, event: Event<{payload}>) -> Result<(), String>`"
            ));
        }
        for request in &requests {
            lines.push(format!(
                "- `fn {}(&mut self, event: Event<{}>) -> Result<Answer<{}Reply>, String>`, where `{}` holds `{}` and `{}Reply` is `{}`",
                snake(&request.name),
                pascal(&request.name),
                pascal(&request.name),
                pascal(&request.name),
                fields_of(&request.text).join(", "),
                pascal(&request.name),
                rust_type(request.returns())
            ));
        }
        lines.push(String::new());
    }
    let records: Vec<String> = ["facts", "types"]
        .iter()
        .flat_map(|interface| wit.items(interface))
        .filter(|item| item.kind == Kind::Record)
        .map(record_line)
        .collect();
    if !records.is_empty() {
        lines.push(
            "Each record is a struct of the same name with these public fields; `Event<T>` holds it as `event.payload`:"
                .to_owned(),
        );
        lines.push(String::new());
        lines.extend(records);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::read;

    #[test]
    fn wit_types_become_the_rust_types_witgen_writes() {
        for (wit, rust) in [
            ("string", "String"),
            ("u32", "u32"),
            ("u64", "U64"),
            ("s64", "S64"),
            ("s32", "i32"),
            ("f64", "F64"),
            ("list<u8>", "Bytes"),
            ("list<block>", "Vec<Block>"),
            ("option<list<string>>", "Option<Vec<String>>"),
            ("tuple<string, u32>", "(String, u32,)"),
            ("result<_, string>", "WitResult<(), String>"),
            ("branch-changed", "BranchChanged"),
        ] {
            assert_eq!(rust_type(wit), rust, "{wit}");
        }
    }

    const WIT: &str = "package me:notes@0.1.0;\n\ninterface facts {\n  /// A note.\n  record note-taken {\n    text: string,\n    at: option<u64>,\n  }\n}\n\ninterface folds {\n  use facts.{note-taken};\n}\n\ninterface reacts {\n  use mozaic:git/facts@0.1.0.{branch-changed};\n}\n\ninterface requests {\n  take-note: func(text: string, pinned: bool) -> string;\n}\n\ninterface queries {\n  notes: func(limit: u32) -> list<string>;\n}\n";

    #[test]
    fn the_fold_and_reactor_methods_to_write_and_each_records_fields_are_listed() {
        let text = lines(&read(WIT)).join("\n");
        for wanted in [
            "`fn note_taken(&mut self, event: Event<NoteTaken>) -> Result<(), String>`",
            "`fn notes(&self, limit: u32) -> NotesReply`, where `NotesReply` is `Vec<String>`",
            "`fn branch_changed(&mut self, event: Event<mozaic_git::BranchChanged>) -> Result<(), String>`",
            "`fn take_note(&mut self, event: Event<TakeNote>) -> Result<Answer<TakeNoteReply>, String>`, where `TakeNote` holds `text: String, pinned: bool` and `TakeNoteReply` is `String`",
            "`NoteTaken { text: String, at: Option<U64> }`",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
    }

    #[test]
    fn an_extension_with_nothing_to_fold_or_hear_has_no_methods() {
        assert!(lines(&read("package me:x@0.1.0;\n")).is_empty());
    }
}
