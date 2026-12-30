use std::fs::{File, Metadata};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};
use wasmtime::Engine;
use wasmtime::component::Component;

const ENDING: &str = ".cwasm";
const WASM_DIGITS: usize = 64;
const RUNTIME_DIGITS: usize = 16;
const MARKED_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const UNUSED_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn name(engine: &Engine, wasm: &[u8]) -> String {
    let mut runtime = DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut runtime);
    format!(
        "{:x}-{:016x}{ENDING}",
        Sha256::digest(wasm),
        runtime.finish()
    )
}

fn kept_name(name: &str) -> bool {
    let digits = |part: &str, count: usize| {
        part.len() == count
            && part
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    };
    name.strip_suffix(ENDING)
        .and_then(|stem| stem.split_once('-'))
        .is_some_and(|(wasm, runtime)| digits(wasm, WASM_DIGITS) && digits(runtime, RUNTIME_DIGITS))
}

fn idle(metadata: &Metadata) -> Option<Duration> {
    metadata.modified().ok()?.elapsed().ok()
}

fn used(file: &Path) -> std::io::Result<()> {
    let metadata = std::fs::symlink_metadata(file)?;
    if !metadata.is_file() || idle(&metadata).is_none_or(|idle| idle < MARKED_EVERY) {
        return Ok(());
    }
    File::options()
        .write(true)
        .open(file)?
        .set_modified(SystemTime::now())
}

fn kept(engine: &Engine, file: &Path) -> Option<Component> {
    let compiled = std::fs::read(file).ok()?;
    drop(used(file));
    unsafe { Component::deserialize(engine, compiled) }.ok()
}

fn keep(cache: &Path, file: &Path, compiled: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(cache)?;
    let mut written = tempfile::NamedTempFile::new_in(cache)?;
    written.write_all(compiled)?;
    written.persist(file)?;
    clear_unused(cache, file);
    Ok(())
}

fn unused(entry: &std::fs::DirEntry) -> bool {
    let named = entry.file_name().to_str().is_some_and(kept_name);
    named
        && entry.metadata().is_ok_and(|metadata| {
            metadata.is_file() && idle(&metadata).is_some_and(|idle| idle > UNUSED_FOR)
        })
}

fn clear_unused(cache: &Path, in_use: &Path) {
    if !std::fs::symlink_metadata(cache).is_ok_and(|metadata| metadata.is_dir()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(cache) else {
        return;
    };
    for entry in entries.flatten() {
        if Some(entry.file_name().as_os_str()) != in_use.file_name() && unused(&entry) {
            drop(std::fs::remove_file(entry.path()));
        }
    }
}

pub fn component(engine: &Engine, wasm: &[u8], cache: &Path) -> Result<Component, String> {
    let file = cache.join(name(engine, wasm));
    if let Some(component) = kept(engine, &file) {
        return Ok(component);
    }
    let broken = |error: wasmtime::Error| format!("it isn't a wasm component: {error:#}");
    let compiled = engine.precompile_component(wasm).map_err(broken)?;
    drop(keep(cache, &file, &compiled));
    unsafe { Component::deserialize(engine, compiled) }.map_err(broken)
}

#[cfg(test)]
#[path = "compiled_tests.rs"]
mod tests;
