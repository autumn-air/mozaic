use mozaic_catalog::{Extension, Source};

pub fn to_rebuild(installed: &[Extension]) -> Vec<String> {
    installed
        .iter()
        .filter(|extension| extension.source != Source::Shipped)
        .map(|extension| extension.folder.clone())
        .collect()
}

pub fn gone(folders: &[String], exists: impl Fn(&str) -> bool) -> Vec<String> {
    folders
        .iter()
        .filter(|folder| !exists(folder))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extension(source: &str, folder: &str) -> Extension {
        serde_json::from_value(serde_json::json!({
            "pkg": "mozaic:x", "version": "0.1.0", "description": null, "source": source,
            "replacesShipped": false, "folder": folder, "reactor": true, "facts": [],
            "requests": [], "queries": [], "hears": [], "settings": false, "apps": [],
            "scratches": [], "tools": [], "uses": []
        }))
        .unwrap()
    }

    #[test]
    fn every_folder_of_yours_is_rebuilt_linked_ones_by_the_path_mozaic_loads_from() {
        let installed = [
            extension("shipped", "/checkout/extensions/git"),
            extension("yours", "/config/extensions/mine"),
            extension("linked", "/config/extensions/queue"),
        ];
        assert_eq!(
            to_rebuild(&installed),
            ["/config/extensions/mine", "/config/extensions/queue"]
        );
    }

    #[test]
    fn a_folder_that_is_gone_is_dropped_and_one_that_is_there_stays() {
        let folders = [
            "/config/extensions/mine".to_owned(),
            "/config/extensions/old".to_owned(),
        ];
        let there = |folder: &str| folder.ends_with("mine");
        assert_eq!(gone(&folders, there), ["/config/extensions/old"]);
    }
}
