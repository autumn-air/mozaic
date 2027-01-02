use std::path::{Path, PathBuf};

use anyhow::Context;
use mozaicd::Paths;

const CHOICE: &str = ".config/mozaic/checkout-folders";
const INSTALLED_IN: &str = ".app/Contents/Resources/sdk/target/release";
const SOCKET: &str = "mozaicd.sock";
const MARK: &str = "made-by-installed-app";
const LOG: &str = "log.sqlite";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Shared,
    Separate,
}

#[derive(Debug, PartialEq)]
struct Folders {
    data: PathBuf,
    cache: PathBuf,
    config: PathBuf,
}

struct Input<'a> {
    env: &'a dyn Fn(&str) -> Option<PathBuf>,
    home: &'a Path,
    packaged: bool,
    choice: Option<&'a str>,
    found: Found,
}

#[derive(Clone, Copy)]
#[cfg_attr(test, derive(serde::Deserialize))]
struct Found {
    marked: bool,
    log: bool,
    config: bool,
}

impl Kind {
    fn folders(self, home: &Path) -> Folders {
        let (name, config) = match self {
            Kind::Shared => ("Mozaic", "mozaic"),
            Kind::Separate => ("Mozaic Dev", "mozaic-dev"),
        };
        Folders {
            data: home.join("Library/Application Support").join(name),
            cache: home.join("Library/Caches").join(name),
            config: home.join(".config").join(config),
        }
    }
}

impl Found {
    fn around(home: &Path) -> Self {
        let Folders { data, config, .. } = Kind::Shared.folders(home);
        Found {
            marked: data.join(MARK).exists(),
            log: data.join(LOG).exists(),
            config: ["settings.toml", "extensions"]
                .iter()
                .any(|name| config.join(name).exists()),
        }
    }
}

pub fn paths() -> anyhow::Result<Paths> {
    let paths = Paths::from_env()?;
    let choice = std::fs::read_to_string(paths.home.join(CHOICE)).ok();
    let Folders {
        data,
        cache,
        config,
    } = resolve(&Input {
        env: &|name| std::env::var_os(name).map(PathBuf::from),
        home: &paths.home,
        packaged: installed(&own_folder()?),
        choice: choice.as_deref(),
        found: Found::around(&paths.home),
    });
    Ok(Paths {
        data,
        compiled: cache.join("folds"),
        cache,
        config,
        ..paths
    })
}

fn own_folder() -> anyhow::Result<PathBuf> {
    let exe = std::env::current_exe().context("finding mozaic's own path")?;
    let real = exe.canonicalize().unwrap_or(exe);
    Ok(real.parent().context("mozaic has no folder")?.to_owned())
}

fn installed(folder: &Path) -> bool {
    folder.to_string_lossy().ends_with(INSTALLED_IN)
}

fn resolve(input: &Input) -> Folders {
    let Input { env, home, .. } = *input;
    let default = kind(input).folders(home);
    let data = env("MOZAIC_DATA_DIR")
        .or_else(|| socket_folder(input).filter(|folder| *folder != default.data));
    let cache = data
        .as_ref()
        .map_or(default.cache, |folder| folder.join("cache"));
    Folders {
        data: data.unwrap_or(default.data),
        cache: env("MOZAIC_CACHE_DIR").unwrap_or(cache),
        config: env("MOZAIC_CONFIG_DIR").unwrap_or(default.config),
    }
}

fn kind(input: &Input) -> Kind {
    socket_kind(input).unwrap_or_else(|| match input.choice.map(str::trim) {
        _ if input.packaged => Kind::Shared,
        Some("shared") => Kind::Shared,
        Some("separate") => Kind::Separate,
        _ => by_rule(input),
    })
}

fn by_rule(input: &Input) -> Kind {
    let Found {
        marked,
        log,
        config,
    } = input.found;
    let own_data = (input.env)("MOZAIC_DATA_DIR").is_some() || socket_folder(input).is_some();
    let shared = if own_data { config } else { log && !marked };
    if shared { Kind::Shared } else { Kind::Separate }
}

fn socket_kind(input: &Input) -> Option<Kind> {
    let folder = socket_folder(input)?;
    [Kind::Shared, Kind::Separate]
        .into_iter()
        .find(|kind| kind.folders(input.home).data == folder)
}

fn socket_folder(input: &Input) -> Option<PathBuf> {
    if (input.env)("MOZAIC_DATA_DIR").is_some() {
        return None;
    }
    let socket = (input.env)("MOZAIC_SOCKET").filter(|socket| socket.ends_with(SOCKET))?;
    socket.parent().map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde::Deserialize;

    use super::*;

    const CASES: &str = include_str!("../../../../../fixtures/checkout-folders.json");
    const SUN_LEN: usize = 104;

    #[derive(Deserialize)]
    struct Case {
        name: String,
        resolvers: Vec<String>,
        input: Given,
        answer: Answer,
    }

    #[derive(Deserialize)]
    struct Given {
        env: HashMap<String, PathBuf>,
        home: PathBuf,
        packaged: bool,
        choice: Option<String>,
        found: Found,
    }

    #[derive(Deserialize)]
    struct Answer {
        kind: String,
        data: PathBuf,
        cache: PathBuf,
        config: PathBuf,
    }

    #[test]
    fn the_command_line_answers_every_case_it_shares_with_the_window() {
        let cases: Vec<Case> = serde_json::from_str(CASES).unwrap();
        let mine: Vec<Case> = cases
            .into_iter()
            .filter(|case| case.resolvers.iter().any(|resolver| resolver == "cli"))
            .collect();
        assert!(!mine.is_empty());
        for Case {
            name,
            input,
            answer,
            ..
        } in mine
        {
            let input = Input {
                env: &|variable| input.env.get(variable).cloned(),
                home: &input.home,
                packaged: input.packaged,
                choice: input.choice.as_deref(),
                found: input.found,
            };
            let expected = match answer.kind.as_str() {
                "shared" => Kind::Shared,
                "separate" => Kind::Separate,
                other => panic!("{name}: no kind is called {other}"),
            };
            assert_eq!(kind(&input), expected, "{name}");
            assert_eq!(
                resolve(&input),
                Folders {
                    data: answer.data,
                    cache: answer.cache,
                    config: answer.config,
                },
                "{name}"
            );
        }
    }

    #[test]
    fn your_settings_are_in_use_once_there_is_a_settings_file_or_an_extension() {
        for name in ["settings.toml", "extensions"] {
            let home = tempfile::tempdir().unwrap();
            let config = home.path().join(".config/mozaic");
            std::fs::create_dir_all(&config).unwrap();
            std::fs::write(config.join("checkout-folders"), "shared\n").unwrap();
            assert!(!Found::around(home.path()).config, "{name}");
            std::fs::create_dir(config.join(name)).unwrap();
            assert!(Found::around(home.path()).config, "{name}");
        }
    }

    #[test]
    fn a_command_is_installed_only_when_it_runs_from_inside_an_app() {
        for folder in [
            "/Applications/Mozaic.app/Contents/Resources/sdk/target/release",
            "/Users/me/Old Apps/Mozaic 2.app/Contents/Resources/sdk/target/release",
        ] {
            assert!(installed(Path::new(folder)), "{folder}");
        }
        for folder in [
            "/Users/me/mozaic/target/release",
            "/Users/me/mozaic/target/debug",
            "/Applications/Mozaic.app/Contents/Resources/sdk/target/debug",
            "/Users/me/app/Contents/Resources/sdk/target/release",
            "/Applications/Mozaic.app/Contents/Resources/sdk/target/release/deps",
        ] {
            assert!(!installed(Path::new(folder)), "{folder}");
        }
    }

    #[test]
    fn a_shells_holder_socket_fits_macos_in_mozaic_devs_folder_under_a_long_home() {
        let home = Path::new("/Users/someone.with-a-long-name");
        let data = Kind::Separate.folders(home).data;
        let paths = Paths::under(&data, Path::new("/repo"));
        let socket = paths.holder_socket("panel:2f1c8a6e-04b1-4d3a-9c58-6b2f0e9d7a41");
        assert!(
            socket.starts_with(
                "/Users/someone.with-a-long-name/Library/Application Support/Mozaic Dev"
            )
        );
        assert!(socket.as_os_str().len() < SUN_LEN, "{}", socket.display());
    }
}
