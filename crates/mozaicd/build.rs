use std::env;
use std::path::PathBuf;

#[path = "src/bin/mozaic/mcp/script/config.rs"]
mod config;

const ENGINE: &str = "src/bin/mozaic/mcp/script/quickjs.wasm";

fn main() -> wasmtime::Result<()> {
    println!("cargo::rerun-if-changed={ENGINE}");
    println!("cargo::rerun-if-changed=src/bin/mozaic/mcp/script/config.rs");
    let mut config = config::engine_config();
    config.target(&env::var("TARGET")?)?;
    let compiled = wasmtime::Engine::new(&config)?.precompile_component(&std::fs::read(ENGINE)?)?;
    let out = PathBuf::from(env::var("OUT_DIR")?);
    std::fs::write(out.join("quickjs.cwasm"), compiled)?;
    Ok(())
}
