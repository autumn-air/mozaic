use std::collections::{HashMap, VecDeque};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use mozaic_catalog::{Extension, Source};

const DOWNLOADS: &str = "installed";
const MOST_LINKS: u32 = 40;
const HEALTHY_MS: u64 = 60_000;
const DELAYS_MS: [u64; 3] = [5_000, 30_000, 300_000];

pub fn downloaded(folder: &str) -> bool {
    Path::new(folder).parent().and_then(Path::file_name) == Some(OsStr::new(DOWNLOADS))
}

pub fn downloads(installed: &[Extension]) -> Vec<String> {
    installed
        .iter()
        .filter(|extension| extension.source != Source::Shipped && downloaded(&extension.folder))
        .map(|extension| extension.folder.clone())
        .collect()
}

pub fn to_rebuild(installed: &[Extension]) -> Vec<String> {
    installed
        .iter()
        .filter(|extension| extension.source != Source::Shipped && !downloaded(&extension.folder))
        .map(|extension| extension.folder.clone())
        .collect()
}

pub fn resolved(path: &Path, read_link: impl Fn(&Path) -> Option<PathBuf>) -> PathBuf {
    let mut result = if path.is_absolute() {
        PathBuf::from("/")
    } else {
        PathBuf::new()
    };
    let mut pending = segments(path);
    let mut links = 0;
    while let Some(segment) = pending.pop_front() {
        match segment.as_str() {
            "" | "." => {}
            ".." => {
                result.pop();
            }
            _ => {
                result.push(&segment);
                if let Some(target) = read_link(&result) {
                    links += 1;
                    if links > MOST_LINKS {
                        return path.to_path_buf();
                    }
                    result.pop();
                    if target.is_absolute() {
                        result = PathBuf::from("/");
                    }
                    for each in segments(&target).into_iter().rev() {
                        pending.push_front(each);
                    }
                }
            }
        }
    }
    result
}

fn segments(path: &Path) -> VecDeque<String> {
    path.to_string_lossy()
        .split('/')
        .map(str::to_owned)
        .collect()
}

pub fn key_of(folder: &str) -> String {
    resolved(Path::new(folder), |link| std::fs::read_link(link).ok())
        .to_string_lossy()
        .into_owned()
}

pub fn delay_after(failures: u32) -> u64 {
    let at = usize::try_from(failures.saturating_sub(1)).unwrap_or(usize::MAX);
    DELAYS_MS[at.min(DELAYS_MS.len() - 1)]
}

#[derive(Default)]
struct Backoff {
    failures: u32,
    retry_at: u64,
}

impl Backoff {
    fn exited(&mut self, started_at: u64, now: u64) {
        if now.saturating_sub(started_at) >= HEALTHY_MS {
            self.failures = 0;
        }
        self.failures += 1;
        self.retry_at = now + delay_after(self.failures);
    }

    fn due(&self, now: u64) -> bool {
        now >= self.retry_at
    }
}

struct Entry<P> {
    process: Option<(P, u64)>,
    backoff: Backoff,
}

pub struct Registry<P> {
    entries: HashMap<String, Entry<P>>,
    keys: HashMap<String, String>,
}

impl<P> Default for Registry<P> {
    fn default() -> Self {
        Registry {
            entries: HashMap::new(),
            keys: HashMap::new(),
        }
    }
}

impl<P: Copy> Registry<P> {
    pub fn due(&mut self, key: &str, now: u64, running: impl Fn(P) -> bool) -> bool {
        let Some(entry) = self.entries.get_mut(key) else {
            return true;
        };
        if let Some((process, started_at)) = entry.process
            && !running(process)
        {
            entry.process = None;
            entry.backoff.exited(started_at, now);
            eprintln!(
                "the build watch on {key} exited; trying again in {} s",
                delay_after(entry.backoff.failures) / 1000
            );
        }
        entry.process.is_none() && entry.backoff.due(now)
    }

    pub fn started(&mut self, folder: &str, key: &str, process: P, now: u64) -> Option<P> {
        self.keys.insert(folder.to_owned(), key.to_owned());
        let entry = self.entries.entry(key.to_owned()).or_insert_with(|| Entry {
            process: None,
            backoff: Backoff::default(),
        });
        entry.process.replace((process, now)).map(|(old, _)| old)
    }

    pub fn key(&self, folder: &str) -> Option<String> {
        self.keys.get(folder).cloned()
    }

    pub fn learned(&mut self, folder: &str, real: &str) -> Option<P> {
        let before = self.keys.insert(folder.to_owned(), real.to_owned())?;
        if before == real {
            return None;
        }
        if self.keys.values().any(|other| *other == before) {
            return None;
        }
        let moved = self.entries.remove(&before)?;
        match self.entries.get_mut(real) {
            Some(there) if there.process.is_some() => moved.process.map(|(process, _)| process),
            Some(there) => {
                there.process = moved.process;
                None
            }
            None => {
                self.entries.insert(real.to_owned(), moved);
                None
            }
        }
    }

    pub fn stopped(&mut self, folder: &str) -> Option<P> {
        let key = self.keys.remove(folder)?;
        if self.keys.values().any(|other| *other == key) {
            return None;
        }
        self.entries
            .remove(&key)
            .and_then(|entry| entry.process.map(|(process, _)| process))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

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
    fn a_download_is_never_rebuilt() {
        let folder = "/Library/Application Support/Mozaic/installed/kim-queue";
        let mine = "/config/extensions/installed";
        assert!(downloaded(folder));
        assert!(!downloaded(mine));
        assert_eq!(
            to_rebuild(&[
                extension("yours", folder),
                extension("linked", folder),
                extension("yours", mine)
            ]),
            [mine]
        );
        assert_eq!(
            downloads(&[
                extension("shipped", "/app/installed/git"),
                extension("yours", folder),
                extension("yours", mine)
            ]),
            [folder]
        );
    }

    fn links(pairs: &[(&str, &str)]) -> impl Fn(&Path) -> Option<PathBuf> {
        let table: HashMap<PathBuf, PathBuf> = pairs
            .iter()
            .map(|(from, to)| (PathBuf::from(from), PathBuf::from(to)))
            .collect();
        move |path| table.get(path).cloned()
    }

    #[test]
    fn a_link_resolves_to_the_folder_it_points_to_whatever_path_it_is_known_by() {
        let read = links(&[
            ("/config/extensions/queue", "/sketches/queue/extension"),
            ("/tmp", "private/tmp"),
            ("/config/extensions/near", "../../sketches/queue/extension"),
        ]);
        let target = PathBuf::from("/sketches/queue/extension");
        assert_eq!(
            resolved(Path::new("/config/extensions/queue"), &read),
            target
        );
        assert_eq!(
            resolved(Path::new("/config/extensions/near"), &read),
            target
        );
        assert_eq!(
            resolved(Path::new("/sketches/queue/extension"), &read),
            target
        );
        assert_eq!(
            resolved(Path::new("/tmp/x/../y"), &read),
            PathBuf::from("/private/tmp/y")
        );
    }

    #[test]
    fn a_link_that_loops_stays_as_it_was_given() {
        let read = links(&[("/a", "/b"), ("/b", "/a")]);
        assert_eq!(resolved(Path::new("/a"), &read), PathBuf::from("/a"));
    }

    #[test]
    fn a_real_symlink_is_matched_by_the_folder_it_points_to() {
        let root = std::env::temp_dir().join(format!("devtools-watched-{}", std::process::id()));
        let target = root.join("sketches/queue/extension");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::create_dir_all(root.join("config/extensions")).unwrap();
        let link = root.join("config/extensions/queue");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let through_link = key_of(link.to_str().unwrap());
        let through_target = key_of(target.to_str().unwrap());
        let canonical = target.canonicalize().unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(through_link, through_target);
        assert_eq!(PathBuf::from(through_link), canonical);
    }

    #[derive(Default)]
    struct Spawns(RefCell<Vec<(String, u64)>>);

    fn poll(
        registry: &mut Registry<u32>,
        spawns: &Spawns,
        folder: &str,
        now: u64,
        running: impl Fn(u32) -> bool,
    ) {
        let key = key_of_test(folder);
        if registry.due(&key, now, running) {
            let next = u32::try_from(spawns.0.borrow().len()).unwrap();
            spawns.0.borrow_mut().push((folder.to_owned(), now));
            registry.started(folder, &key, next, now);
        }
    }

    fn key_of_test(folder: &str) -> String {
        resolved(
            Path::new(folder),
            links(&[("/config/extensions/queue", "/sketches/queue/extension")]),
        )
        .to_string_lossy()
        .into_owned()
    }

    #[test]
    fn a_linked_folder_starts_one_watch_however_many_times_it_is_polled() {
        let (mut registry, spawns) = (Registry::default(), Spawns::default());
        for tick in 0..20 {
            for folder in ["/config/extensions/queue", "/sketches/queue/extension"] {
                poll(&mut registry, &spawns, folder, tick * 5_000, |_| true);
            }
        }
        assert_eq!(spawns.0.borrow().len(), 1);
    }

    #[test]
    fn a_watch_that_keeps_exiting_is_restarted_after_growing_delays_not_every_poll() {
        let (mut registry, spawns) = (Registry::default(), Spawns::default());
        for tick in 0..400 {
            poll(&mut registry, &spawns, "/mine", tick * 5_000, |_| false);
        }
        let at: Vec<u64> = spawns.0.borrow().iter().map(|(_, at)| *at).collect();
        assert_eq!(at[..5], [0, 10_000, 45_000, 350_000, 655_000]);
        assert_eq!(at.len(), 9);
    }

    #[test]
    fn a_watch_that_ran_for_a_while_starts_over_with_the_short_delay() {
        let (mut registry, spawns) = (Registry::default(), Spawns::default());
        poll(&mut registry, &spawns, "/mine", 0, |_| true);
        poll(&mut registry, &spawns, "/mine", 120_000, |_| false);
        poll(&mut registry, &spawns, "/mine", 125_000, |_| true);
        assert_eq!(spawns.0.borrow().len(), 2);
        assert_eq!(spawns.0.borrow()[1].1, 125_000);
    }

    #[test]
    fn a_folder_known_by_a_second_name_ends_with_one_watch() {
        let mut registry = Registry::<u32>::default();
        registry.started("/config/extensions/queue", "/config/extensions/queue", 1, 0);
        registry.started("/sketches/queue", "/sketches/queue", 2, 0);
        assert_eq!(registry.learned("/sketches/queue", "/real/queue"), None);
        let loser = registry.learned("/config/extensions/queue", "/real/queue");
        assert_eq!(loser, Some(1));
        assert_eq!(
            registry.key("/config/extensions/queue").as_deref(),
            Some("/real/queue")
        );
        assert!(!registry.due("/real/queue", 0, |_| true));
    }

    #[test]
    fn learning_the_real_folder_keeps_a_running_watch() {
        let mut registry = Registry::<u32>::default();
        registry.started("/config/extensions/queue", "/config/extensions/queue", 1, 0);
        assert_eq!(
            registry.learned("/config/extensions/queue", "/real/queue"),
            None
        );
        assert!(!registry.due("/real/queue", 5_000, |_| true));
        assert!(registry.due("/config/extensions/queue", 5_000, |_| true));
    }

    #[test]
    fn stopping_a_folder_forgets_its_watch_even_when_the_link_is_gone() {
        let mut registry = Registry::<u32>::default();
        registry.started("/config/extensions/queue", "/sketches/q", 7, 0);
        assert_eq!(registry.stopped("/config/extensions/queue"), Some(7));
        assert!(registry.due("/sketches/q", 0, |_| true));
    }
}
