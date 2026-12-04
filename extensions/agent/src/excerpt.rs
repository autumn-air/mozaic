use crate::mozaic_agent::Excerpt;

fn file_name(path: &str) -> &str {
    path.split('/')
        .rfind(|segment| !segment.is_empty())
        .unwrap_or(path)
}

pub fn excerpt_label(excerpt: &Excerpt) -> String {
    if let Some(source) = &excerpt.source {
        return source.clone();
    }
    if excerpt.path.is_empty() {
        return "selected text".to_owned();
    }
    let name = file_name(&excerpt.path);
    match (excerpt.first_line, excerpt.last_line) {
        (None, _) => name.to_owned(),
        (Some(first), Some(last)) if last != first => format!("lines {first}–{last} of {name}"),
        (Some(first), _) => format!("line {first} of {name}"),
    }
}
