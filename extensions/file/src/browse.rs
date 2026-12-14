use mozaic_ui::Branch;
use serde_json::json;

use crate::mozaic_file::PACKAGE;

pub fn branch(path: &str, beside: Option<&str>) -> Branch {
    Branch {
        request: format!("{PACKAGE}/list-folder"),
        payload: json!({ "path": path, "beside": beside }).to_string(),
        lists: Some(path.to_owned()),
    }
}

pub fn inside(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/') || folder.ends_with('/'))
}

pub fn short(path: &str, home: &str) -> String {
    match path.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("~{rest}")
        }
        _ => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_shows_as_a_tilde_and_nothing_else_does() {
        assert_eq!(short("/Users/me/source/Acme", "/Users/me"), "~/source/Acme");
        assert_eq!(short("/Users/me", "/Users/me"), "~");
        assert_eq!(short("/Users/mery/x", "/Users/me"), "/Users/mery/x");
        assert_eq!(short("/tmp/x", ""), "/tmp/x");
    }
}
