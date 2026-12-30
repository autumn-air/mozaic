use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::Path;

use sha2::{Digest, Sha256};
use wasmtime::Engine;
use wasmtime::component::Component;

fn name(engine: &Engine, wasm: &[u8]) -> String {
    let mut runtime = DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut runtime);
    format!("{:x}-{:016x}.cwasm", Sha256::digest(wasm), runtime.finish())
}

fn kept(engine: &Engine, file: &Path) -> Option<Component> {
    let compiled = std::fs::read(file).ok()?;
    unsafe { Component::deserialize(engine, compiled) }.ok()
}

fn keep(cache: &Path, file: &Path, compiled: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(cache)?;
    let mut written = tempfile::NamedTempFile::new_in(cache)?;
    written.write_all(compiled)?;
    written.persist(file)?;
    Ok(())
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
