use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::{clear_unused, keep, kept_name};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn file(dir: &Path, name: &str, age: u32) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, "compiled").unwrap();
    aged(&path, age);
    path
}

fn aged(path: &Path, days: u32) {
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - DAY * days)
        .unwrap();
}

fn cache_name(digit: char) -> String {
    format!(
        "{}-{}.cwasm",
        digit.to_string().repeat(64),
        digit.to_string().repeat(16)
    )
}

#[test]
fn only_the_names_it_writes_count_as_its_own() {
    assert!(kept_name(&cache_name('a')));
    assert!(kept_name(&cache_name('0')));
    for name in [
        "notes.txt".to_owned(),
        ".tmpAb12Cd".to_owned(),
        cache_name('a').to_uppercase(),
        cache_name('a').replace(".cwasm", ".wasm"),
        cache_name('g'),
        format!("x{}", cache_name('a')),
        format!("{}.bak", cache_name('a')),
        cache_name('a')[1..].to_owned(),
        cache_name('a').replace('-', "_"),
    ] {
        assert!(!kept_name(&name), "{name}");
    }
}

#[test]
fn writing_a_new_one_clears_those_unused_for_30_days() {
    let cache = tempfile::tempdir().unwrap();
    let old = file(cache.path(), &cache_name('a'), 31);
    let recent = file(cache.path(), &cache_name('b'), 29);
    let other = file(cache.path(), "notes.txt", 400);
    let writing = file(cache.path(), ".tmpAb12Cd", 400);
    let new = cache.path().join(cache_name('c'));
    keep(cache.path(), &new, b"compiled").unwrap();
    assert!(!old.exists());
    for stays in [&recent, &other, &writing, &new] {
        assert!(stays.exists(), "{}", stays.display());
    }
}

#[test]
fn the_one_in_use_stays_however_old() {
    let cache = tempfile::tempdir().unwrap();
    let used = file(cache.path(), &cache_name('a'), 90);
    clear_unused(cache.path(), &used);
    assert!(used.exists());
}

#[test]
fn a_folder_or_a_link_named_like_one_is_left_alone() {
    let cache = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let folder = cache.path().join(cache_name('a'));
    std::fs::create_dir(&folder).unwrap();
    let inside = file(&folder, &cache_name('b'), 90);
    let target = file(outside.path(), &cache_name('d'), 90);
    let link = cache.path().join(cache_name('d'));
    std::os::unix::fs::symlink(&target, &link).unwrap();
    clear_unused(cache.path(), &cache.path().join(cache_name('c')));
    assert!(inside.exists());
    assert!(target.exists());
    assert!(link.symlink_metadata().is_ok());
}

#[test]
fn a_cache_folder_thats_a_link_is_never_cleared() {
    let real = tempfile::tempdir().unwrap();
    let beside = tempfile::tempdir().unwrap();
    let old = file(real.path(), &cache_name('a'), 90);
    let link = beside.path().join("cache");
    std::os::unix::fs::symlink(real.path(), &link).unwrap();
    clear_unused(&link, &link.join(cache_name('c')));
    assert!(old.exists());
}

#[test]
fn clearing_a_folder_thats_gone_does_nothing() {
    let cache = tempfile::tempdir().unwrap();
    let gone = cache.path().join("never-made");
    clear_unused(&gone, &gone.join(cache_name('c')));
    assert!(!gone.exists());
}

#[test]
fn running_a_kept_one_counts_as_using_it() {
    let cache = tempfile::tempdir().unwrap();
    let used_long_ago = file(cache.path(), &cache_name('a'), 90);
    super::used(&used_long_ago).unwrap();
    clear_unused(cache.path(), &cache.path().join(cache_name('c')));
    assert!(used_long_ago.exists());
}
