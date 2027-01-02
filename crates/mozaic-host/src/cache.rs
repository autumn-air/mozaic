use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};
use wasmtime::Engine;
use wasmtime::component::Component;

use crate::{loaded, reactors};

pub struct Cache {
    dir: PathBuf,
    engine: Engine,
    fitting: Mutex<HashSet<(Kind, String)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Fold,
    Reactor,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Fold => "fold",
            Kind::Reactor => "reactor",
        }
    }

    fn rule(self) -> &'static str {
        match self {
            Kind::Fold => "can't import anything",
            Kind::Reactor => "can import only mozaic:reactor and WASI",
        }
    }

    fn may_import(self, name: &str) -> bool {
        match self {
            Kind::Fold => false,
            Kind::Reactor => name.starts_with("mozaic:reactor/") || name.starts_with("wasi:"),
        }
    }

    fn fits(self, engine: &Engine, component: &Component) -> wasmtime::Result<()> {
        match self {
            Kind::Fold => loaded::fits(engine, component),
            Kind::Reactor => reactors::fits(engine, component),
        }
    }
}

#[derive(Debug)]
pub struct Misfit(String);

impl std::fmt::Display for Misfit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Misfit {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub hash: String,
    pub code: usize,
    path: PathBuf,
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Cache {
    pub fn new(dir: PathBuf, engine: Engine) -> Self {
        let cache = Cache {
            dir,
            engine,
            fitting: Mutex::default(),
        };
        cache.remove_stale().report();
        cache
    }

    fn remove_stale(&self) -> Removed {
        let key = self.engine_key();
        let mut removed = Removed::default();
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return removed;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_compiled_for_another_engine(&path, &key) {
                continue;
            }
            let bytes = entry.metadata().map_or(0, |metadata| metadata.len());
            if std::fs::remove_file(&path).is_ok() {
                removed.add(&path, bytes);
            }
        }
        removed
    }

    pub fn install(&self, wasm: &[u8]) -> anyhow::Result<Installed> {
        self.install_checked(Kind::Fold, wasm)
    }

    pub fn install_reactor(&self, wasm: &[u8]) -> anyhow::Result<Installed> {
        self.install_checked(Kind::Reactor, wasm)
    }

    fn install_checked(&self, kind: Kind, wasm: &[u8]) -> anyhow::Result<Installed> {
        let installed = self.compile(kind, wasm)?;
        let known = (kind, installed.hash.clone());
        if !self.fitting().contains(&known) {
            self.check(kind, &self.open(&installed)?)?;
            self.fitting().insert(known);
        }
        Ok(installed)
    }

    fn compile(&self, kind: Kind, wasm: &[u8]) -> anyhow::Result<Installed> {
        let hash = sha256(wasm);
        let path = self.dir.join(format!("{hash}-{}.cwasm", self.engine_key()));
        if !intact(&path) {
            let component = Component::new(&self.engine, wasm)
                .map_err(anyhow::Error::from)
                .with_context(|| format!("compiling the {}", kind.name()))?;
            self.check_imports(kind, &component)?;
            std::fs::create_dir_all(&self.dir)
                .with_context(|| format!("creating {}", self.dir.display()))?;
            let compiled = component.serialize()?;
            self.write_atomically(&path, &compiled)?;
            self.write_atomically(&sum_path(&path), sha256(&compiled).as_bytes())?;
        }
        let code = usize::try_from(std::fs::metadata(&path)?.len())?;
        Ok(Installed { hash, code, path })
    }

    fn check(&self, kind: Kind, component: &Component) -> anyhow::Result<()> {
        self.check_imports(kind, component)?;
        kind.fits(&self.engine, component)
            .map_err(|error| Misfit(format!("{error:#}")).into())
    }

    fn check_imports(&self, kind: Kind, component: &Component) -> anyhow::Result<()> {
        let refused: Vec<String> = component
            .component_type()
            .imports(&self.engine)
            .map(|(name, _)| name.to_owned())
            .filter(|name| !kind.may_import(name))
            .collect();
        if !refused.is_empty() {
            bail!(
                "a {} {}, but this one imports {}",
                kind.name(),
                kind.rule(),
                refused.join(", ")
            );
        }
        Ok(())
    }

    fn fitting(&self) -> MutexGuard<'_, HashSet<(Kind, String)>> {
        self.fitting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn load(&self, installed: &Installed) -> anyhow::Result<Component> {
        if !intact(&installed.path) {
            bail!(
                "the compiled fold at {} doesn't match the hash recorded when it was written. Install the fold again",
                installed.path.display()
            );
        }
        self.open(installed)
    }

    fn open(&self, installed: &Installed) -> anyhow::Result<Component> {
        Ok(unsafe { Component::deserialize_file(&self.engine, &installed.path) }?)
    }

    fn write_atomically(&self, path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
        let mut partial = tempfile::NamedTempFile::new_in(&self.dir)
            .with_context(|| format!("creating a file in {}", self.dir.display()))?;
        partial
            .write_all(bytes)
            .with_context(|| format!("writing {}", partial.path().display()))?;
        partial
            .persist(path)
            .with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    fn engine_key(&self) -> String {
        let mut hasher = DefaultHasher::new();
        self.engine
            .precompile_compatibility_hash()
            .hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Removed {
    compiled: usize,
    bytes: u64,
}

impl Removed {
    fn add(&mut self, path: &Path, bytes: u64) {
        self.compiled += usize::from(path.extension().is_some_and(|ext| ext == COMPILED));
        self.bytes += bytes;
    }

    fn report(&self) {
        if self.compiled > 0 {
            eprintln!(
                "mozaic-host: removed {} stale compiled extension{}, {:.1} MB",
                self.compiled,
                if self.compiled == 1 { "" } else { "s" },
                self.bytes as f64 / f64::from(1u32 << 20)
            );
        }
    }
}

const COMPILED: &str = "cwasm";
const SUM: &str = "sha256";

fn is_compiled_for_another_engine(path: &Path, key: &str) -> bool {
    let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    if extension != COMPILED && extension != SUM {
        return false;
    }
    let Some((hash, other)) = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.split_once('-'))
    else {
        return false;
    };
    let hex = |text: &str, len: usize| {
        text.len() == len && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    hex(hash, 64) && hex(other, 16) && other != key
}

fn sum_path(path: &Path) -> PathBuf {
    path.with_extension("sha256")
}

fn intact(path: &Path) -> bool {
    let (Ok(compiled), Ok(sum)) = (std::fs::read(path), std::fs::read_to_string(sum_path(path)))
    else {
        return false;
    };
    sha256(&compiled) == sum
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLD: &str = include_str!("../../../fixtures/components/fold.wat");
    const REACTOR: &str = include_str!("../../../fixtures/components/reactor.wat");
    const EMPTY: &str = "(component)";

    fn cache() -> (tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("folds"), crate::engine().unwrap());
        (dir, cache)
    }

    fn reactor_importing(host_function: &str) -> String {
        let body = REACTOR.trim_end().strip_suffix(')').unwrap();
        format!("{body}(import \"mozaic:reactor/host@0.1.0\" (instance (export {host_function}))))")
    }

    fn misfit(installed: anyhow::Result<Installed>) -> String {
        let error = installed.unwrap_err();
        assert!(error.is::<Misfit>(), "{error:#}");
        format!("{error:#}")
    }

    fn named(key: &str, extension: &str) -> String {
        format!("{}-{key}.{extension}", "ab".repeat(32))
    }

    fn write(dir: &Path, name: &str, bytes: usize) {
        std::fs::write(dir.join(name), vec![0u8; bytes]).unwrap();
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn starting_removes_compiled_files_for_another_engine_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let folds = dir.path().join("folds");
        std::fs::create_dir_all(&folds).unwrap();
        let engine = crate::engine().unwrap();
        let key = Cache::new(folds.clone(), engine.clone()).engine_key();
        let old = "0123456789abcdef";
        assert_ne!(key, old);
        write(&folds, &named(old, "cwasm"), 1000);
        write(&folds, &named(old, "sha256"), 64);
        write(&folds, &named(&key, "cwasm"), 500);
        write(&folds, &named(&key, "sha256"), 64);
        write(&folds, "notes.txt", 5);
        write(&folds, &format!("short-{old}.cwasm"), 5);
        write(&folds, ".tmpAbC123", 5);
        assert_eq!(files(&folds).len(), 7);

        Cache::new(folds.clone(), engine);
        let kept = files(&folds);
        assert_eq!(kept.len(), 5);
        assert!(!kept.contains(&named(old, "cwasm")));
        assert!(!kept.contains(&named(old, "sha256")));
        assert!(kept.contains(&named(&key, "cwasm")));
        assert!(kept.contains(&named(&key, "sha256")));
        assert!(kept.contains(&"notes.txt".to_owned()));
    }

    #[test]
    fn what_was_removed_is_counted_by_compiled_file_and_by_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let folds = dir.path().join("folds");
        std::fs::create_dir_all(&folds).unwrap();
        let old = "0123456789abcdef";
        write(&folds, &named(old, "cwasm"), 1000);
        write(&folds, &named(old, "sha256"), 64);
        let cache = Cache {
            dir: folds,
            engine: crate::engine().unwrap(),
            fitting: Mutex::default(),
        };
        assert_eq!(
            cache.remove_stale(),
            Removed {
                compiled: 1,
                bytes: 1064
            }
        );
        assert_eq!(cache.remove_stale(), Removed::default());
    }

    #[test]
    fn a_missing_folder_has_nothing_to_remove() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("none"), crate::engine().unwrap());
        assert_eq!(cache.remove_stale(), Removed::default());
    }

    #[test]
    fn a_component_that_fits_its_world_installs_as_that_kind_only() {
        let (_dir, cache) = cache();
        cache.install(FOLD.as_bytes()).unwrap();
        cache.install_reactor(REACTOR.as_bytes()).unwrap();
        cache
            .install_reactor(
                reactor_importing("\"kill\" (func (param \"process\" u32))").as_bytes(),
            )
            .unwrap();
        assert!(misfit(cache.install_reactor(FOLD.as_bytes())).contains("`handle`"));
    }

    #[test]
    fn a_component_without_the_exports_is_refused_as_a_fold_and_as_a_reactor() {
        let (_dir, cache) = cache();
        assert!(misfit(cache.install(EMPTY.as_bytes())).contains("`apply`"));
        assert!(misfit(cache.install_reactor(EMPTY.as_bytes())).contains("`handle`"));
    }

    #[test]
    fn a_reactor_whose_host_function_has_another_type_or_isnt_there_is_refused_by_name() {
        let (_dir, cache) = cache();
        for (function, name) in [
            ("\"kill\" (func (param \"process\" string))", "`kill`"),
            ("\"fly\" (func)", "`fly`"),
        ] {
            let reason = misfit(cache.install_reactor(reactor_importing(function).as_bytes()));
            assert!(reason.contains("mozaic:reactor/host@0.1.0"), "{reason}");
            assert!(reason.contains(name), "{reason}");
        }
    }

    #[test]
    fn a_misfit_is_refused_again_when_its_compiled_file_is_already_there() {
        let (_dir, cache) = cache();
        let wrong = reactor_importing("\"kill\" (func (param \"process\" string))");
        for wasm in [EMPTY, &wrong] {
            let compiled = cache.compile(Kind::Reactor, wasm.as_bytes()).unwrap();
            assert!(intact(&compiled.path));
            misfit(cache.install_reactor(wasm.as_bytes()));
            misfit(cache.install_reactor(wasm.as_bytes()));
        }
        cache.compile(Kind::Fold, EMPTY.as_bytes()).unwrap();
        misfit(cache.install(EMPTY.as_bytes()));
    }

    #[test]
    fn an_export_with_another_type_is_refused_by_name() {
        let (_dir, cache) = cache();
        let fold = FOLD.replace("(list u8)", "(list s8)");
        assert!(misfit(cache.install(fold.as_bytes())).contains("`restore`"));
        let reactor = REACTOR.replace("\"restarted\"", "\"resumed\"");
        assert!(misfit(cache.install_reactor(reactor.as_bytes())).contains("`handle`"));
    }

    #[test]
    fn a_forbidden_import_leaves_nothing_compiled_and_is_refused_when_it_is_already_there() {
        let (_dir, cache) = cache();
        let refused = |installed: anyhow::Result<Installed>| {
            let error = installed.unwrap_err();
            assert!(!error.is::<Misfit>(), "{error:#}");
            assert!(
                error
                    .to_string()
                    .starts_with("a fold can't import anything"),
                "{error:#}"
            );
        };
        refused(cache.install(REACTOR.as_bytes()));
        assert!(!cache.dir.exists());
        cache.install_reactor(REACTOR.as_bytes()).unwrap();
        refused(cache.install(REACTOR.as_bytes()));
    }

    #[test]
    fn what_fits_is_remembered_by_kind_and_hash() {
        let (_dir, cache) = cache();
        let installed = cache.install(FOLD.as_bytes()).unwrap();
        cache.install(FOLD.as_bytes()).unwrap();
        cache.install_reactor(FOLD.as_bytes()).unwrap_err();
        assert_eq!(
            *cache.fitting(),
            HashSet::from([(Kind::Fold, installed.hash)])
        );
        let misfit = cache.compile(Kind::Fold, EMPTY.as_bytes()).unwrap();
        cache.fitting().insert((Kind::Fold, misfit.hash));
        cache.install(EMPTY.as_bytes()).unwrap();
    }
}
