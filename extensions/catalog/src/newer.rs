use crate::folder;
use crate::mozaic_catalog::{ExtensionUpdate, UpdateState};
use crate::problems::Unloaded;

pub const PREVIEW: &str = "mozaic:devtools/preview-extension-update";
pub const UPDATE_LABEL: &str = "Update…";

pub fn in_folder<'a>(folder: &str, updates: &'a [ExtensionUpdate]) -> Option<&'a ExtensionUpdate> {
    updates
        .iter()
        .find(|update| folder::same(&update.folder, folder))
}

pub fn of_unloaded<'a>(
    problem: &Unloaded,
    updates: &'a [ExtensionUpdate],
) -> Option<&'a ExtensionUpdate> {
    in_folder(&problem.folder, updates)
}

pub fn ready(update: Option<&ExtensionUpdate>) -> Option<&ExtensionUpdate> {
    update.filter(|update| update.state == UpdateState::Ready)
}

pub fn newest(update: &ExtensionUpdate) -> &str {
    update.latest.as_deref().unwrap_or("A newer version")
}
