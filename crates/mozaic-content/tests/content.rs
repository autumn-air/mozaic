use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mozaic_content::{ContentStore, Retention};
use tempfile::TempDir;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

struct Test {
    store: ContentStore,
    now: Arc<AtomicU64>,
    dir: TempDir,
}

impl Test {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let now = Arc::new(AtomicU64::new(1_700_000_000_000));
        let store = open(&dir, &now);
        Test { store, now, dir }
    }

    fn reopen(self) -> Self {
        let Test { store, now, dir } = self;
        drop(store);
        let store = open(&dir, &now);
        Test { store, now, dir }
    }

    fn advance(&self, by: u64) {
        self.now.fetch_add(by, Ordering::SeqCst);
    }

    fn read(&self, hash: &str, offset: u64, len: usize) -> Option<Vec<u8>> {
        self.store
            .reader()
            .unwrap()
            .read(hash, offset, len)
            .unwrap()
    }
}

fn open(dir: &TempDir, now: &Arc<AtomicU64>) -> ContentStore {
    let now = Arc::clone(now);
    ContentStore::open_with_clock(
        &dir.path().join("content.sqlite"),
        Arc::new(move || now.load(Ordering::SeqCst)),
    )
    .unwrap()
}

fn month() -> Retention {
    Retention {
        max_age_ms: 30 * DAY,
        max_size: u64::MAX,
    }
}

#[test]
fn stored_bytes_come_back_by_their_hash_in_ranges() {
    let test = Test::new();
    let stored = test
        .store
        .put("block-output", b"hello, content".to_vec())
        .wait()
        .unwrap();
    assert_eq!(stored.bytes, 14);
    assert_eq!(stored.hash.len(), 64);
    assert_eq!(test.read(&stored.hash, 0, 5).unwrap(), b"hello");
    assert_eq!(test.read(&stored.hash, 7, 100).unwrap(), b"content");
    assert_eq!(test.read(&stored.hash, 99, 4).unwrap(), b"");
    assert_eq!(test.read(&"0".repeat(64), 0, 4), None);
}

#[test]
fn the_same_bytes_are_stored_once() {
    let test = Test::new();
    let first = test
        .store
        .put("block-output", b"same".to_vec())
        .wait()
        .unwrap();
    let second = test
        .store
        .put("block-output", b"same".to_vec())
        .wait()
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(
        test.store.reader().unwrap().size("block-output").unwrap(),
        4
    );
}

#[test]
fn content_unread_for_longer_than_its_age_is_swept() {
    let test = Test::new();
    let old = test
        .store
        .put("block-output", b"old".to_vec())
        .wait()
        .unwrap();
    test.advance(20 * DAY);
    let fresh = test
        .store
        .put("block-output", b"fresh".to_vec())
        .wait()
        .unwrap();
    test.advance(11 * DAY);
    let swept = test.store.sweep("block-output", month()).wait().unwrap();
    assert_eq!(swept.deleted, 1);
    assert_eq!(test.read(&old.hash, 0, 8), None);
    assert!(test.read(&fresh.hash, 0, 8).is_some());
}

#[test]
fn opening_content_refreshes_its_age() {
    let test = Test::new();
    let opened = test
        .store
        .put("block-output", b"opened".to_vec())
        .wait()
        .unwrap();
    test.advance(25 * DAY);
    test.store.touch(&opened.hash).wait().unwrap();
    test.advance(25 * DAY);
    test.store.sweep("block-output", month()).wait().unwrap();
    assert!(test.read(&opened.hash, 0, 8).is_some());
}

#[test]
fn over_the_size_limit_the_least_recently_opened_goes_first() {
    let test = Test::new();
    let first = test.store.put("block-output", vec![1; 100]).wait().unwrap();
    test.advance(2 * HOUR);
    let second = test.store.put("block-output", vec![2; 100]).wait().unwrap();
    test.advance(2 * HOUR);
    test.store.touch(&first.hash).wait().unwrap();
    let third = test.store.put("block-output", vec![3; 100]).wait().unwrap();
    let swept = test
        .store
        .sweep(
            "block-output",
            Retention {
                max_age_ms: 30 * DAY,
                max_size: 250,
            },
        )
        .wait()
        .unwrap();
    assert_eq!(swept.deleted, 1);
    assert_eq!(test.read(&second.hash, 0, 1), None);
    assert!(test.read(&first.hash, 0, 1).is_some());
    assert!(test.read(&third.hash, 0, 1).is_some());
}

#[test]
fn a_sweep_only_touches_its_own_kind() {
    let test = Test::new();
    let other = test
        .store
        .put("tool-output", b"other".to_vec())
        .wait()
        .unwrap();
    test.advance(60 * DAY);
    test.store.sweep("block-output", month()).wait().unwrap();
    assert!(test.read(&other.hash, 0, 8).is_some());
}

#[test]
fn content_survives_reopening() {
    let test = Test::new();
    let stored = test
        .store
        .put("block-output", b"kept".to_vec())
        .wait()
        .unwrap();
    let test = test.reopen();
    assert_eq!(test.read(&stored.hash, 0, 4).unwrap(), b"kept");
}

#[test]
fn a_store_from_a_newer_build_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("content.sqlite");
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    let error = ContentStore::open(&path).err().unwrap();
    assert!(error.to_string().contains("newer"), "{error}");
}
