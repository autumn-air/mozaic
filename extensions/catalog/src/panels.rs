use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::folder;
use crate::mozaic_catalog::{Extension, PanelFound, Source};
use mozaic_wit_json::U64;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
pub const LET_GO_AFTER_DAYS: u64 = 14;
const FILES: [&str; 3] = ["mozaic.toml", "panel.wit", "src/panel.rs"];
const FORKED: &str = "forked";

pub fn is_panel_folder(folder: &Path) -> bool {
    folder.join("src/panel.rs").is_file() && !folder.join("Cargo.toml").is_file()
}

fn is_fork(folder: &Path) -> bool {
    let forked = |line: &str| {
        line.split_once('=')
            .is_some_and(|(key, _)| key.trim() == FORKED)
    };
    std::fs::read_to_string(folder.join(".git/config"))
        .is_ok_and(|config| config.lines().any(forked))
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
    if extension.source == Source::Shipped || folder::is_download(extension) {
        return None;
    }
    let folder = Path::new(&extension.folder);
    if !is_panel_folder(folder) || is_fork(folder) {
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

pub fn removal(folder: &str) -> [&str; 4] {
    ["ext", "remove", folder_name(folder), "--yours"]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(folder: &Path) -> Extension {
        Extension {
            pkg: "kim:tally".into(),
            version: "0.1.0".into(),
            description: None,
            source: Source::Yours,
            replaces_shipped: false,
            folder: folder.display().to_string(),
            reactor: true,
            facts: Vec::new(),
            requests: Vec::new(),
            queries: Vec::new(),
            hears: Vec::new(),
            settings: false,
            apps: Vec::new(),
            scratches: Vec::new(),
            tools: Vec::new(),
            icon: None,
            color: None,
            uses: Vec::new(),
        }
    }

    #[test]
    fn a_panel_you_forked_is_never_swept_and_one_you_made_still_is() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join("src/panel.rs"), "").unwrap();
        let config = |text: &str| std::fs::write(dir.path().join(".git/config"), text).unwrap();
        let remote = "[remote \"upstream\"]\n\turl = https://github.com/kim/forked\n[branch \"forked\"]\n\tremote = upstream\n";
        let found_in = || found(&at(dir.path())).map(|panel| panel.pkg);
        assert_eq!(found_in().as_deref(), Some("kim:tally"));
        config(remote);
        assert_eq!(found_in().as_deref(), Some("kim:tally"));
        config(&format!(
            "{remote}[mozaic]\n\tforked = https://github.com/kim/tally\n"
        ));
        assert_eq!(found_in(), None);
    }

    #[test]
    fn a_downloaded_panel_is_never_swept() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("installed/kim-tally");
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("src/panel.rs"), "").unwrap();
        assert!(is_panel_folder(&folder));
        assert!(found(&at(&folder)).is_none());
    }

    #[test]
    fn letting_go_of_a_panel_removes_only_your_own_folder() {
        assert_eq!(
            removal("/c/extensions/tally"),
            ["ext", "remove", "tally", "--yours"]
        );
    }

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
