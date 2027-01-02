use std::path::{Path, PathBuf};

use anyhow::Context;
use sha2::{Digest, Sha256};

const SOCKET_BYTES: usize = 8;

#[derive(Clone, Debug)]
pub struct Paths {
    pub data: PathBuf,
    pub cache: PathBuf,
    pub compiled: PathBuf,
    pub builtins: PathBuf,
    pub wit: PathBuf,
    pub sdk: PathBuf,
    pub shell: PathBuf,
    pub login_shell: PathBuf,
    pub home: PathBuf,
    pub config: PathBuf,
    pub holder: PathBuf,
    pub bin: PathBuf,
}

impl Paths {
    pub fn from_env() -> anyhow::Result<Self> {
        let home = PathBuf::from(std::env::var_os("HOME").context("HOME isn't set")?);
        let exe = std::env::current_exe().context("finding mozaicd's own path")?;
        let beside = exe.parent().context("mozaicd has no folder")?;
        let (data, cache) = match std::env::var_os("MOZAIC_DATA_DIR") {
            Some(dir) => {
                let dir = PathBuf::from(dir);
                (dir.clone(), dir.join("cache"))
            }
            None => (
                home.join("Library/Application Support/Mozaic"),
                home.join("Library/Caches/Mozaic"),
            ),
        };
        let cache = from_env_or("MOZAIC_CACHE_DIR", cache);
        Ok(Paths {
            data,
            compiled: cache.join("folds"),
            cache,
            builtins: from_env_or("MOZAIC_BUILTINS", beside.join("../extensions")),
            wit: clean(from_env_or("MOZAIC_WIT", beside.join("../../wit"))),
            sdk: clean(from_env_or("MOZAIC_SDK", beside.join("../.."))),
            shell: clean(from_env_or("MOZAIC_SHELL", beside.join("../../shell/zsh"))),
            login_shell: from_env_or("SHELL", PathBuf::from("/bin/zsh")),
            config: from_env_or("MOZAIC_CONFIG_DIR", home.join(".config/mozaic")),
            holder: from_env_or("MOZAIC_PTY", beside.join("mozaic-pty")),
            bin: beside.to_owned(),
            home,
        })
    }

    pub fn under(dir: &Path, repo: &Path) -> Self {
        Paths {
            data: dir.to_owned(),
            cache: dir.join("cache"),
            compiled: dir.join("cache/folds"),
            builtins: repo.join("target/extensions"),
            wit: repo.join("wit"),
            sdk: repo.to_owned(),
            shell: repo.join("shell/zsh"),
            login_shell: PathBuf::from("/bin/sh"),
            home: dir.to_owned(),
            config: dir.join("config"),
            holder: repo.join("target/debug/mozaic-pty"),
            bin: repo.join("target/debug"),
        }
    }

    pub fn your_extensions(&self) -> PathBuf {
        self.config.join("extensions")
    }

    pub fn installed(&self) -> PathBuf {
        self.data.join(crate::installed::FOLDER)
    }

    pub fn socket(&self) -> PathBuf {
        self.data.join("mozaicd.sock")
    }

    pub fn lock(&self) -> PathBuf {
        self.data.join("daemon.lock")
    }

    pub fn log(&self) -> PathBuf {
        self.data.join("log.sqlite")
    }

    pub fn content(&self) -> PathBuf {
        self.data.join("content.sqlite")
    }

    pub fn logs(&self) -> PathBuf {
        self.data.join("logs")
    }

    pub fn settings(&self) -> PathBuf {
        self.config.join("settings.toml")
    }

    pub fn held(&self) -> PathBuf {
        self.data.join("pty")
    }

    pub fn holder_key(&self, stream: &str) -> PathBuf {
        let socket = self.holder_socket(stream);
        let name = socket.file_name().unwrap_or_default();
        self.data.join("pty-keys").join(name).with_extension("key")
    }

    pub fn holder_socket(&self, stream: &str) -> PathBuf {
        let digest = Sha256::digest(stream.as_bytes());
        let name: String = digest
            .iter()
            .take(SOCKET_BYTES)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.held().join(format!("{name}.sock"))
    }

    pub fn running_holder(&self, stream: &str) -> Option<PathBuf> {
        [
            self.holder_socket(stream),
            self.former_holder_socket(stream),
        ]
        .into_iter()
        .find(|socket| socket.exists())
    }

    pub fn former_holder_socket(&self, stream: &str) -> PathBuf {
        let name = stream
            .split_once(':')
            .map_or(stream, |(_, id)| id)
            .replace(['/', ':'], "-");
        self.held().join(format!("{name}.sock"))
    }

    pub fn presets(&self) -> PathBuf {
        self.config.join("presets")
    }

    pub fn folds(&self) -> PathBuf {
        self.compiled.clone()
    }

    pub fn extension_data(&self, package: &str) -> PathBuf {
        self.data.join("extensions").join(folder_of(package))
    }

    pub fn extension_cache(&self, package: &str) -> PathBuf {
        self.cache.join("extensions").join(folder_of(package))
    }

    pub fn your_presets(&self, package: &str) -> PathBuf {
        self.presets().join(folder_of(package))
    }
}

pub fn folder_of(package: &str) -> String {
    package.replace(':', "-")
}

fn clean(path: PathBuf) -> PathBuf {
    path.canonicalize().unwrap_or(path)
}

fn from_env_or(key: &str, default: PathBuf) -> PathBuf {
    std::env::var_os(key).map_or(default, PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUN_LEN: usize = 104;

    #[test]
    fn a_shells_holder_socket_has_a_short_name_of_its_own_that_fits_macos_under_a_long_home() {
        let data = "/Users/someone.with-a-long-name/Library/Application Support/Mozaic";
        let paths = Paths::under(Path::new(data), Path::new("/repo"));
        let panel = "panel:2f1c8a6e-04b1-4d3a-9c58-6b2f0e9d7a41";
        let socket = paths.holder_socket(panel);
        let name = socket.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(name.len(), 2 * SOCKET_BYTES + ".sock".len());
        assert_eq!(socket, paths.holder_socket(panel));
        assert_ne!(
            socket,
            paths.holder_socket("panel:2f1c8a6e-04b1-4d3a-9c58-6b2f0e9d7a42")
        );
        assert!(socket.as_os_str().len() < SUN_LEN, "{}", socket.display());
        assert!(paths.former_holder_socket(panel).as_os_str().len() >= SUN_LEN);
    }

    #[test]
    fn a_shells_key_is_kept_outside_the_folder_the_holders_clean_up() {
        let paths = Paths::under(Path::new("/data"), Path::new("/repo"));
        let key = paths.holder_key("terminal:01ABC");
        assert_eq!(key.extension().unwrap(), "key");
        assert!(!key.starts_with(paths.held()));
        assert_eq!(
            key.file_stem(),
            paths.holder_socket("terminal:01ABC").file_stem()
        );
    }

    #[test]
    fn a_running_shell_is_found_under_its_short_name_or_else_its_former_one() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), Path::new("/repo"));
        std::fs::create_dir_all(paths.held()).unwrap();
        let stream = "terminal:01ABC";
        assert_eq!(paths.running_holder(stream), None);
        std::fs::write(paths.former_holder_socket(stream), "").unwrap();
        assert_eq!(
            paths.running_holder(stream),
            Some(paths.former_holder_socket(stream))
        );
        std::fs::write(paths.holder_socket(stream), "").unwrap();
        assert_eq!(
            paths.running_holder(stream),
            Some(paths.holder_socket(stream))
        );
    }

    #[test]
    fn a_shell_started_before_short_names_is_found_by_its_streams_id() {
        let paths = Paths::under(Path::new("/d"), Path::new("/repo"));
        let name = |stream: &str| {
            paths
                .former_holder_socket(stream)
                .file_name()
                .unwrap()
                .to_owned()
        };
        assert_eq!(name("terminal:01ABC"), "01ABC.sock");
        assert_eq!(name("panel:2f1c"), "2f1c.sock");
        assert_eq!(name("bare"), "bare.sock");
    }
}
