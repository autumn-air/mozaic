use std::path::Path;

use crate::mozaic_devtools::ClaudeTerminal;

pub const WINDOW: &str = "window";
pub const NOT_THE_WINDOW: &str = "Claude changes the window in Mozaic's checkout: set Core changes to checkout and Checkout to your Mozaic checkout in devtools' Settings, or send this as an issue";

pub fn folder_name(folder: &str) -> String {
    Path::new(folder).file_name().map_or_else(
        || folder.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub fn in_workspace(terminal: &ClaudeTerminal) -> String {
    format!("{} in the {} workspace", terminal.name, terminal.workspace)
}

pub fn subject(name: &str) -> String {
    if name == WINDOW {
        "Mozaic's window".to_owned()
    } else {
        name.to_owned()
    }
}

pub fn in_browser(url: &str) -> bool {
    url.contains("/issues/new?")
}

pub fn issue_number(url: &str) -> &str {
    url.rsplit('/').next().unwrap_or(url)
}

pub fn seconds(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms as f64 / 1000.0)
    }
}

pub fn in_days(days: u32) -> String {
    match days {
        1 => "1 day".to_owned(),
        many => format!("{many} days"),
    }
}
