use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use anyhow::Context;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

const BATCH: Duration = Duration::from_millis(150);
const AT_MOST: usize = 256;

pub struct Watching {
    _watcher: RecommendedWatcher,
}

pub fn watch(path: &Path, changed: impl Fn() + Send + 'static) -> anyhow::Result<Watching> {
    let folder = path
        .parent()
        .with_context(|| format!("{} has no folder", path.display()))?;
    let name = path
        .file_name()
        .with_context(|| format!("{} names no file", path.display()))?
        .to_owned();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        let Ok(event) = event else {
            return;
        };
        let touched = event
            .paths
            .iter()
            .any(|path| path.file_name() == Some(name.as_os_str()));
        if touched && !matches!(event.kind, EventKind::Access(_)) {
            changed();
        }
    })?;
    watcher
        .watch(folder, RecursiveMode::NonRecursive)
        .with_context(|| format!("watching {}", folder.display()))?;
    Ok(Watching { _watcher: watcher })
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Batch {
    folders: BTreeSet<PathBuf>,
    everything: bool,
}

impl Batch {
    fn is_empty(&self) -> bool {
        !self.everything && self.folders.is_empty()
    }

    fn add(&mut self, folders: impl IntoIterator<Item = PathBuf>) {
        for folder in folders {
            if self.everything {
                return;
            }
            self.folders.insert(folder);
            if self.folders.len() > AT_MOST {
                self.overflow();
            }
        }
    }

    fn overflow(&mut self) {
        self.folders.clear();
        self.everything = true;
    }

    fn merge(&mut self, other: &Batch) {
        if other.everything {
            self.overflow();
        } else {
            self.add(other.folders.iter().cloned());
        }
    }

    fn take(&mut self, root: &Path) -> Vec<String> {
        let Batch {
            folders,
            everything,
        } = std::mem::take(self);
        if everything {
            return vec![root.display().to_string()];
        }
        folders
            .into_iter()
            .map(|folder| folder.display().to_string())
            .collect()
    }
}

fn folder_of(root: &Path, real: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(real)
        .or_else(|_| path.strip_prefix(root))
        .ok()
        .and_then(Path::parent)
        .filter(|inside| !inside.as_os_str().is_empty())
        .map_or_else(|| root.to_owned(), |inside| root.join(inside))
}

enum Heard {
    Paths(Vec<PathBuf>),
    Everything,
}

fn heard(event: notify::Result<Event>) -> Option<Heard> {
    match event {
        Ok(event) if event.need_rescan() => Some(Heard::Everything),
        Ok(event) if matches!(event.kind, EventKind::Access(_)) => None,
        Ok(event) => Some(Heard::Paths(event.paths)),
        Err(_) => Some(Heard::Everything),
    }
}

struct Subscriber {
    batch: Batch,
    changed: Box<dyn Fn() + Send>,
}

struct Root {
    path: PathBuf,
    pending: Arc<Mutex<Batch>>,
    subscribers: Mutex<HashMap<u64, Subscriber>>,
    next: AtomicU64,
    _watcher: RecommendedWatcher,
}

impl Root {
    fn start(path: &Path) -> anyhow::Result<Arc<Root>> {
        let real = path
            .canonicalize()
            .with_context(|| format!("watching {}", path.display()))?;
        let pending = Arc::new(Mutex::new(Batch::default()));
        let (due, waiting) = mpsc::channel();
        let mut watcher = notify::recommended_watcher({
            let (root, pending) = (path.to_owned(), Arc::clone(&pending));
            move |event| {
                let Some(heard) = heard(event) else {
                    return;
                };
                let mut batch = locked(&pending);
                let was_empty = batch.is_empty();
                match heard {
                    Heard::Everything => batch.overflow(),
                    Heard::Paths(paths) => {
                        batch.add(paths.iter().map(|changed| folder_of(&root, &real, changed)))
                    }
                }
                if was_empty && !batch.is_empty() {
                    due.send(()).unwrap_or_default();
                }
            }
        })?;
        watcher
            .watch(path, RecursiveMode::Recursive)
            .with_context(|| format!("watching {}", path.display()))?;
        let root = Arc::new(Root {
            path: path.to_owned(),
            pending,
            subscribers: Mutex::default(),
            next: AtomicU64::new(0),
            _watcher: watcher,
        });
        let batching = Arc::downgrade(&root);
        std::thread::Builder::new()
            .name("mozaic-host folder watch".into())
            .spawn(move || batch_until_dropped(&batching, &waiting))?;
        Ok(root)
    }

    fn deliver(&self) {
        let batch = std::mem::take(&mut *locked(&self.pending));
        for subscriber in locked(&self.subscribers).values_mut() {
            subscriber.batch.merge(&batch);
            (subscriber.changed)();
        }
    }
}

fn batch_until_dropped(root: &Weak<Root>, due: &Receiver<()>) {
    while due.recv().is_ok() {
        std::thread::sleep(BATCH);
        let Some(root) = root.upgrade() else {
            return;
        };
        root.deliver();
    }
}

#[derive(Clone, Default)]
pub struct Folders {
    roots: Arc<Mutex<HashMap<PathBuf, Weak<Root>>>>,
}

pub struct FolderWatching {
    root: Arc<Root>,
    id: u64,
}

impl FolderWatching {
    pub fn changes(&self) -> Vec<String> {
        locked(&self.root.subscribers)
            .get_mut(&self.id)
            .map(|subscriber| subscriber.batch.take(&self.root.path))
            .unwrap_or_default()
    }
}

impl Drop for FolderWatching {
    fn drop(&mut self) {
        locked(&self.root.subscribers).remove(&self.id);
    }
}

impl Folders {
    pub fn watch(
        &self,
        path: &Path,
        changed: impl Fn() + Send + 'static,
    ) -> anyhow::Result<FolderWatching> {
        let mut roots = locked(&self.roots);
        roots.retain(|_, root| root.strong_count() > 0);
        let root = match roots.get(path).and_then(Weak::upgrade) {
            Some(root) => root,
            None => {
                let root = Root::start(path)?;
                roots.insert(path.to_owned(), Arc::downgrade(&root));
                root
            }
        };
        let id = root.next.fetch_add(1, Ordering::Relaxed);
        locked(&root.subscribers).insert(
            id,
            Subscriber {
                batch: Batch::default(),
                changed: Box::new(changed),
            },
        );
        Ok(FolderWatching { root, id })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;

    const QUIET: Duration = Duration::from_millis(600);
    const PATIENCE: Duration = Duration::from_secs(30);

    #[test]
    #[ignore = "watches the real filesystem through FSEvents, which the real tier runs"]
    fn a_change_to_the_file_is_heard_and_a_change_beside_it_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.md");
        std::fs::write(&path, "one").unwrap();
        let (sent, heard) = mpsc::channel();
        let watching = watch(&path, move || sent.send(()).unwrap_or_default()).unwrap();
        while heard.recv_timeout(QUIET).is_ok() {}
        std::fs::write(dir.path().join("notes.md"), "beside").unwrap();
        assert!(heard.recv_timeout(QUIET).is_err());
        std::fs::write(&path, "two").unwrap();
        assert!(heard.recv_timeout(Duration::from_secs(5)).is_ok());
        let swapped = dir.path().join("plan.md.tmp");
        std::fs::write(&swapped, "three").unwrap();
        std::fs::rename(&swapped, &path).unwrap();
        assert!(heard.recv_timeout(Duration::from_secs(5)).is_ok());
        drop(watching);
        while heard.recv_timeout(QUIET).is_ok() {}
        std::fs::write(&path, "four").unwrap();
        assert!(heard.recv_timeout(QUIET).is_err());
    }

    fn batch(folders: &[&str]) -> Batch {
        Batch {
            folders: folders.iter().map(PathBuf::from).collect(),
            everything: false,
        }
    }

    #[test]
    fn a_changed_path_names_the_folder_holding_it_under_the_folder_watched() {
        let (root, real) = (Path::new("/tmp/repo"), Path::new("/private/tmp/repo"));
        let folder = |path: &str| folder_of(root, real, Path::new(path));
        assert_eq!(folder("/private/tmp/repo/src/main.rs"), root.join("src"));
        assert_eq!(folder("/tmp/repo/src/deep/a.rs"), root.join("src/deep"));
        assert_eq!(folder("/private/tmp/repo/README.md"), root);
        assert_eq!(folder("/private/tmp/repo"), root);
        assert_eq!(folder("/elsewhere/file"), root);
    }

    #[test]
    fn a_batch_names_each_folder_once_until_taken() {
        let mut heard = Batch::default();
        assert!(heard.is_empty());
        heard.add(batch(&["/repo/src", "/repo", "/repo/src"]).folders);
        assert!(!heard.is_empty());
        assert_eq!(heard.take(Path::new("/repo")), ["/repo", "/repo/src"]);
        assert!(heard.is_empty());
        assert!(heard.take(Path::new("/repo")).is_empty());
    }

    #[test]
    fn more_folders_than_a_batch_holds_or_a_rescan_name_just_the_folder_watched() {
        let flood = |count: usize| (0..count).map(|at| PathBuf::from(format!("/repo/target/{at}")));
        let mut heard = Batch::default();
        heard.add(flood(AT_MOST + 1));
        assert_eq!(heard.take(Path::new("/repo")), ["/repo"]);
        heard.add(flood(AT_MOST));
        assert_eq!(heard.take(Path::new("/repo")).len(), AT_MOST);
        heard.add(batch(&["/repo/src"]).folders);
        heard.overflow();
        heard.add(batch(&["/repo/docs"]).folders);
        assert_eq!(heard.take(Path::new("/repo")), ["/repo"]);
    }

    #[test]
    fn each_watcher_of_a_folder_gets_every_change_since_it_last_asked() {
        let (mut asked, mut waiting) = (Batch::default(), Batch::default());
        for heard in [batch(&["/repo/src"]), batch(&["/repo/docs"])] {
            asked.merge(&heard);
            waiting.merge(&heard);
            assert_eq!(asked.take(Path::new("/repo")).len(), 1);
        }
        assert_eq!(
            waiting.take(Path::new("/repo")),
            ["/repo/docs", "/repo/src"]
        );
        let flood = Batch {
            folders: BTreeSet::new(),
            everything: true,
        };
        waiting.merge(&flood);
        waiting.merge(&batch(&["/repo/docs"]));
        assert_eq!(waiting.take(Path::new("/repo")), ["/repo"]);
    }

    fn heard_within(heard: &mpsc::Receiver<()>, watching: &FolderWatching, folder: &Path) {
        let deadline = Instant::now() + PATIENCE;
        let wanted = folder.display().to_string();
        let mut seen = Vec::new();
        while Instant::now() < deadline {
            if heard.recv_timeout(Duration::from_millis(100)).is_ok() {
                seen.extend(watching.changes());
                if seen.contains(&wanted) {
                    return;
                }
            }
        }
        panic!("{wanted} wasn't among the changed folders: {seen:?}");
    }

    fn watched(folders: &Folders) -> usize {
        locked(&folders.roots)
            .values()
            .filter(|root| root.strong_count() > 0)
            .count()
    }

    #[test]
    #[ignore = "watches the real filesystem through FSEvents, which the real tier runs"]
    fn two_watchers_of_a_folder_share_one_watch_and_hear_which_folders_changed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        std::fs::create_dir_all(root.join("src")).unwrap();
        let folders = Folders::default();
        let (sent, heard) = mpsc::channel();
        let first = folders
            .watch(&root, move || sent.send(()).unwrap_or_default())
            .unwrap();
        let (sent, heard_too) = mpsc::channel();
        let second = folders
            .watch(&root, move || sent.send(()).unwrap_or_default())
            .unwrap();
        assert_eq!(watched(&folders), 1);
        while heard.recv_timeout(QUIET).is_ok() {}
        first.changes();
        second.changes();
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        heard_within(&heard, &first, &root.join("src"));
        heard_within(&heard_too, &second, &root.join("src"));
        std::fs::create_dir(root.join("docs")).unwrap();
        heard_within(&heard, &first, &root);
        drop((first, second));
        let deadline = Instant::now() + Duration::from_secs(2);
        while watched(&folders) > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(watched(&folders), 0);
    }
}
