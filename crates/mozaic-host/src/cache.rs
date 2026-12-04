use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};
use wasmtime::Engine;
use wasmtime::component::Component;

pub struct Cache {
    dir: PathBuf,
    engine: Engine,
}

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
        Cache { dir, engine }
    }

    pub fn install(&self, wasm: &[u8]) -> anyhow::Result<Installed> {
        self.install_checked(wasm, "fold", |_| false, "can't import anything")
    }

    pub fn install_reactor(&self, wasm: &[u8]) -> anyhow::Result<Installed> {
        self.install_checked(
            wasm,
            "reactor",
            |import| import.starts_with("mozaic:reactor/") || import.starts_with("wasi:"),
            "can import only mozaic:reactor and WASI",
        )
    }

    fn install_checked(
        &self,
        wasm: &[u8],
        kind: &str,
        allowed: impl Fn(&str) -> bool,
        rule: &str,
    ) -> anyhow::Result<Installed> {
        let hash = sha256(wasm);
        let path = self.dir.join(format!("{hash}-{}.cwasm", self.engine_key()));
        if !intact(&path) {
            let component = Component::new(&self.engine, wasm)
                .map_err(anyhow::Error::from)
                .with_context(|| format!("compiling the {kind}"))?;
            let refused: Vec<String> = component
                .component_type()
                .imports(&self.engine)
                .map(|(name, _)| name.to_owned())
                .filter(|name| !allowed(name))
                .collect();
            if !refused.is_empty() {
                bail!(
                    "a {kind} {rule}, but this one imports {}",
                    refused.join(", ")
                );
            }
            std::fs::create_dir_all(&self.dir)
                .with_context(|| format!("creating {}", self.dir.display()))?;
            let compiled = component.serialize()?;
            self.write_atomically(&path, &compiled)?;
            self.write_atomically(&sum_path(&path), sha256(&compiled).as_bytes())?;
        }
        let code = usize::try_from(std::fs::metadata(&path)?.len())?;
        Ok(Installed { hash, code, path })
    }

    pub fn load(&self, installed: &Installed) -> anyhow::Result<Component> {
        if !intact(&installed.path) {
            bail!(
                "the compiled fold at {} doesn't match the hash recorded when it was written. Install the fold again",
                installed.path.display()
            );
        }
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
