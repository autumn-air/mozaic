use std::path::Path;

use crate::mozaic_catalog::{Extension, Source};

const DOWNLOADS: &str = "installed";

pub fn name(folder: &str) -> &str {
    Path::new(folder)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(folder)
}

pub fn downloaded(folder: &str) -> bool {
    Path::new(folder)
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|parent| parent == DOWNLOADS)
}

pub fn is_download(extension: &Extension) -> bool {
    extension.source == Source::Yours && downloaded(&extension.folder)
}

pub fn same(one: &str, other: &str) -> bool {
    if downloaded(one) || downloaded(other) {
        one == other
    } else {
        name(one) == name(other)
    }
}

pub fn asked_as(extension: &Extension) -> &str {
    if is_download(extension) {
        &extension.pkg
    } else {
        name(&extension.folder)
    }
}

pub fn changing<'a>(extensions: &'a [Extension], copy: &str) -> Option<&'a Extension> {
    let in_its_folder = |each: &&Extension| !is_download(each) && name(&each.folder) == copy;
    let by_package = |each: &&Extension| each.pkg.rsplit(':').next() == Some(copy);
    extensions
        .iter()
        .find(in_its_folder)
        .or_else(|| extensions.iter().find(by_package))
}
