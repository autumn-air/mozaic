use mozaic_ui::Selection;

const STREAM: &str = "thread:";

pub fn stream_of(subject: &str) -> String {
    format!("{STREAM}{subject}")
}

pub fn subject_of(selection: &Selection) -> String {
    if let Some(entry) = &selection.entry {
        let about = selection.about.as_deref().unwrap_or("window");
        return format!("{about}|{}|{entry}", selection.panel);
    }
    let shown = selection
        .key
        .as_deref()
        .or(selection.path.as_deref())
        .or(selection.url.as_deref())
        .unwrap_or(&selection.panel);
    shown.to_owned()
}

pub fn quote_of(selection: &Selection) -> Option<String> {
    let text = match selection.text.trim() {
        "" => selection.title.as_deref().unwrap_or("").trim(),
        selected => selected,
    };
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection() -> Selection {
        Selection {
            panel: "file:1".to_owned(),
            path: Some("/a.rs".to_owned()),
            first_line: Some(4),
            last_line: Some(4),
            text: "  resolve_path ".to_owned(),
            url: None,
            title: Some("a.rs".to_owned()),
            entry: None,
            about: Some("mozaic:file".to_owned()),
            key: Some("mozaic:file|/a.rs".to_owned()),
            picture: None,
        }
    }

    #[test]
    fn a_thread_is_on_what_the_panel_shows_not_the_panel() {
        let mut other = selection();
        other.panel = "file:2".to_owned();
        assert_eq!(subject_of(&selection()), subject_of(&other));
        assert_eq!(subject_of(&selection()), "mozaic:file|/a.rs");
    }

    #[test]
    fn an_answer_is_on_its_turn_in_its_terminal() {
        let mut turn = selection();
        turn.entry = Some("turn:3".to_owned());
        turn.about = Some("mozaic:agent".to_owned());
        turn.panel = "terminal:1".to_owned();
        assert_eq!(subject_of(&turn), "mozaic:agent|terminal:1|turn:3");
    }

    #[test]
    fn the_quote_is_the_selection_or_else_what_was_right_clicked() {
        assert_eq!(quote_of(&selection()).as_deref(), Some("resolve_path"));
        let mut bare = selection();
        bare.text = String::new();
        assert_eq!(quote_of(&bare).as_deref(), Some("a.rs"));
        bare.title = None;
        assert_eq!(quote_of(&bare), None);
    }
}
