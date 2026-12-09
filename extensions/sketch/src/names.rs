pub fn last_name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub fn maker_said(project: Option<&str>, given: Option<&str>) -> String {
    given
        .or_else(|| project.map(last_name))
        .map_or_else(|| "Claude".to_owned(), |name| format!("Claude in {name}"))
}
