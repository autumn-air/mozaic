use wasmtime::component::{Component, Linker};
use wasmtime::{Engine, ResourceLimiter, Store, Trap};

mod world {
    wasmtime::component::bindgen!({ world: "fold", path: "../../wit/fold.wit" });
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    #[default]
    Default,
    Declared,
    Setting,
}

impl std::fmt::Display for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Origin::Default => "is the default",
            Origin::Declared => "comes from its mozaic.toml",
            Origin::Setting => "comes from your settings",
        })
    }
}

pub(crate) fn out_of_fuel(fuel: u64, origin: Origin) -> String {
    format!("ran out of fuel: its budget of {fuel} {origin}")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Origins {
    pub call_fuel: Origin,
    pub snapshot_fuel: Origin,
    pub memory: Origin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budgets {
    pub call_fuel: u64,
    pub snapshot_fuel: u64,
    pub memory: usize,
    pub origins: Origins,
}

impl Default for Budgets {
    fn default() -> Self {
        Budgets {
            call_fuel: 100_000_000,
            snapshot_fuel: 1_000_000_000,
            memory: 256 << 20,
            origins: Origins::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Refused(String),
    Trapped(String),
    OverMemory(String),
}

impl Failure {
    pub fn poisons(&self) -> bool {
        !matches!(self, Failure::Refused(_))
    }
}

struct Limits {
    cap: usize,
    origin: Origin,
    size: usize,
    over: bool,
}

impl Limits {
    fn grow(&mut self, bytes: usize) -> wasmtime::Result<bool> {
        if self.size.saturating_add(bytes) > self.cap {
            self.over = true;
            wasmtime::bail!(
                "reached its memory cap of {} MB, which {}",
                self.cap >> 20,
                self.origin
            );
        }
        self.size += bytes;
        Ok(true)
    }
}

impl ResourceLimiter for Limits {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.grow(desired.saturating_sub(current))
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.grow(
            desired
                .saturating_sub(current)
                .saturating_mul(size_of::<usize>()),
        )
    }
}

pub(crate) fn fits(engine: &Engine, component: &Component) -> wasmtime::Result<()> {
    world::FoldPre::new(Linker::<Limits>::new(engine).instantiate_pre(component)?).map(drop)
}

pub struct Loaded {
    store: Store<Limits>,
    fold: world::Fold,
    budgets: Budgets,
}

impl Loaded {
    pub fn new(engine: &Engine, component: &Component, budgets: Budgets) -> anyhow::Result<Self> {
        let mut store = Store::new(
            engine,
            Limits {
                cap: budgets.memory,
                origin: budgets.origins.memory,
                size: 0,
                over: false,
            },
        );
        store.limiter(|limits| limits);
        store.set_fuel(budgets.call_fuel)?;
        let fold = world::Fold::instantiate(&mut store, component, &Linker::new(engine))?;
        Ok(Loaded {
            store,
            fold,
            budgets,
        })
    }

    pub fn memory(&self) -> usize {
        self.store.data().size
    }

    pub fn apply(&mut self, stream: &str, event: &str) -> Result<(), Failure> {
        self.call(self.call_budget(), |fold, store| {
            fold.call_apply(store, stream, event)
        })
    }

    pub fn query(&mut self, stream: &str, name: &str, args: &str) -> Result<String, Failure> {
        self.call(self.call_budget(), |fold, store| {
            fold.call_query(store, stream, name, args)
        })
    }

    pub fn snapshot(&mut self, stream: &str) -> Result<Vec<u8>, Failure> {
        self.call(self.snapshot_budget(), |fold, store| {
            fold.call_snapshot(store, stream)
        })
    }

    pub fn restore(&mut self, stream: &str, state: &[u8]) -> Result<(), Failure> {
        self.call(self.snapshot_budget(), |fold, store| {
            fold.call_restore(store, stream, state)
        })
    }

    pub fn close(&mut self, stream: &str) -> Result<(), Failure> {
        self.call(self.call_budget(), |fold, store| {
            fold.call_close(store, stream).map(Ok)
        })
    }

    pub fn upcast(
        &mut self,
        type_name: &str,
        version: &str,
        payload: &str,
    ) -> Result<String, Failure> {
        self.call(self.call_budget(), |fold, store| {
            fold.call_upcast(store, type_name, version, payload)
        })
    }

    fn call_budget(&self) -> (u64, Origin) {
        (self.budgets.call_fuel, self.budgets.origins.call_fuel)
    }

    fn snapshot_budget(&self) -> (u64, Origin) {
        (
            self.budgets.snapshot_fuel,
            self.budgets.origins.snapshot_fuel,
        )
    }

    fn call<T>(
        &mut self,
        (fuel, origin): (u64, Origin),
        call: impl FnOnce(&world::Fold, &mut Store<Limits>) -> wasmtime::Result<Result<T, String>>,
    ) -> Result<T, Failure> {
        self.store
            .set_fuel(fuel)
            .map_err(|error| Failure::Trapped(error.to_string()))?;
        self.store.data_mut().over = false;
        match call(&self.fold, &mut self.store) {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(reason)) => Err(Failure::Refused(reason)),
            Err(error) if self.store.data().over => {
                Err(Failure::OverMemory(error.root_cause().to_string()))
            }
            Err(error) => Err(Failure::Trapped(match error.downcast_ref::<Trap>() {
                Some(Trap::OutOfFuel) => out_of_fuel(fuel, origin),
                Some(trap) => trap.to_string(),
                None => error.root_cause().to_string(),
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(cap: usize) -> Limits {
        Limits {
            cap,
            origin: Origin::Default,
            size: 0,
            over: false,
        }
    }

    #[test]
    fn growing_a_table_counts_against_the_memory_cap() {
        let mut limits = limits(1 << 20);
        assert!(limits.table_growing(0, 1 << 20, None).is_err());
        assert!(limits.over);
    }

    #[test]
    fn every_memory_and_table_adds_up_to_one_size() {
        let mut limits = limits(1 << 20);
        assert!(limits.memory_growing(0, 600 << 10, None).unwrap());
        assert!(limits.memory_growing(0, 300 << 10, None).unwrap());
        assert_eq!(limits.size, 900 << 10);
        assert!(limits.table_growing(0, 20_000, None).is_err());
        assert_eq!(limits.size, 900 << 10);
    }
}
