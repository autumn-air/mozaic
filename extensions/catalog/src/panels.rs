use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::mozaic_catalog::{Extension, PanelFound, Source};
use mozaic_wit_json::U64;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
pub const LET_GO_AFTER_DAYS: u64 = 14;
const FILES: [&str; 3] = ["mozaic.toml", "panel.wit", "src/panel.rs"];

pub fn is_panel_folder(folder: &Path) -> bool {
    folder.join("src/panel.rs").is_file() && !folder.join("Cargo.toml").is_file()
}

fn changed_ms(folder: &Path) -> Option<u64> {
    FILES
        .iter()
        .filter_map(|file| std::fs::metadata(folder.join(file)).ok()?.modified().ok())
        .filter_map(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
        .max()
}

pub fn found(extension: &Extension) -> Option<PanelFound> {
    if extension.source == Source::Shipped {
        return None;
    }
    let folder = Path::new(&extension.folder);
    if !is_panel_folder(folder) {
        return None;
    }
    Some(PanelFound {
        pkg: extension.pkg.clone(),
        changed: U64(changed_ms(folder)?),
    })
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

pub fn expired(now: u64, changed: u64, kept: bool) -> bool {
    !kept && now.saturating_sub(changed) > LET_GO_AFTER_DAYS * DAY_MS
}

pub fn folder_name(folder: &str) -> &str {
    Path::new(folder)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_is_let_go_after_14_days_unless_kept() {
        let day = DAY_MS;
        assert!(!expired(14 * day, 0, false));
        assert!(expired(14 * day + 1, 0, false));
        assert!(!expired(40 * day, 0, true));
        assert!(!expired(0, 5, false));
    }

    #[test]
    fn a_folder_with_a_panel_file_and_no_crate_is_a_panel_extension() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        assert!(!is_panel_folder(dir.path()));
        std::fs::write(dir.path().join("src/panel.rs"), "").unwrap();
        assert!(is_panel_folder(dir.path()));
        std::fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        assert!(!is_panel_folder(dir.path()));
    }
}
