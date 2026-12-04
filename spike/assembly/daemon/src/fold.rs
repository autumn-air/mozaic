use std::path::Path;

use anyhow::bail;
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store};

mod bindings {
    wasmtime::component::bindgen!({ world: "fold", path: "../wit/blocks.wit" });
}

const FUEL_PER_EVENT: u64 = 500_000_000;

pub struct Fold {
    store: Store<()>,
    bindings: bindings::Fold,
}

impl Fold {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let mut config = Config::new();
        config.consume_fuel(true);
        config.cranelift_nan_canonicalization(true);
        config.relaxed_simd_deterministic(true);
        let engine = Engine::new(&config)?;
        let component = Component::from_file(&engine, path)?;
        let imports: Vec<String> = component.component_type().imports(&engine).map(|(name, _)| name.to_owned()).collect();
        if !imports.is_empty() {
            bail!("refused: a fold may import nothing, but this one imports {}", imports.join(", "));
        }
        let mut store = Store::new(&engine, ());
        store.set_fuel(FUEL_PER_EVENT)?;
        let bindings = bindings::Fold::instantiate(&mut store, &component, &Linker::new(&engine))?;
        Ok(Self { store, bindings })
    }

    pub fn apply(&mut self, state: Option<&str>, event: &str) -> anyhow::Result<String> {
        self.store.set_fuel(FUEL_PER_EVENT)?;
        self.bindings.call_fold(&mut self.store, state, event)?.map_err(|error| anyhow::anyhow!("fold rejected the event: {error}"))
    }
}
