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
