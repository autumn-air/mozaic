use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{Context, anyhow, bail};
use mozaic_content::ContentStore;
use mozaic_host::{
    Asked, Budgets, Cache, Claim, CorePackage, Emitted, FoldHost, Notice, Outlets, Processes,
    PutContent, ReactorHost, ReactorNotice, ReactorSpec, ReadContent, ReadSettings, Role,
    SaveSettings, SendLive, SendNotify, Settings as HostSettings, ShowPanel, Spec, Unanswered,
    engine,
};
use mozaic_log::{Log, NewEvent, Reader, Stored, WriterState};
use mozaic_reply::Reply;
use mozaic_window::{
    AppOpens, DescribedSettings, HealthReport, OfferedContribution, OfferedSection, OfferedTool,
    Rail,
};
use mozaic_wit_json::U64;
use mozaic_witgen::Entry;
use serde_json::Value;

use crate::Paths;
use crate::environment::Variables;
use crate::extensions::{self, Extension, Loaded};
use crate::settings::{self, Opens, RailSide, Settings, YourPreset, layered, layered_settings};
use crate::tools;

const TICK: Duration = Duration::from_secs(60);
const HEALTH_DEADLINE: Duration = Duration::from_secs(1);
const INSTALL_DEADLINE: Duration = Duration::from_secs(10);

pub struct Core {
    answered: HashMap<String, CorePackage>,
    reactors: ReactorHost,
    folds: FoldHost,
    log: Arc<Log>,
    pub content: Arc<ContentStore>,
    cache: Cache,
    extensions: Mutex<Arc<Vec<Extension>>>,
    problems: Mutex<Vec<String>>,
    chosen: Chosen,
}

#[derive(Debug, Default)]
pub struct Reloaded {
    pub packages: Vec<String>,
    pub problems: Vec<String>,
    pub stopped: Vec<ReactorNotice>,
    pub tables: bool,
}

type Chosen = Arc<Mutex<HashMap<String, String>>>;

pub struct Notices {
    pub folds: Receiver<anyhow::Result<Notice>>,
    pub reactors: Receiver<anyhow::Result<ReactorNotice>>,
    pub stopped: Vec<ReactorNotice>,
}

pub struct Wiring {
    pub emitted: Emitted,
    pub live: SendLive,
    pub notify: SendNotify,
    pub show_panel: ShowPanel,
    pub save_settings: SaveSettings,
    pub processes: Arc<dyn Processes>,
    pub answered: HashMap<String, CorePackage>,
}

impl Core {
    pub async fn open(
        paths: &Paths,
        settings: &Settings,
        wiring: Wiring,
    ) -> anyhow::Result<(Self, Notices)> {
        let Wiring {
            emitted,
            live,
            notify,
            show_panel,
            save_settings,
            processes,
            answered,
        } = wiring;
        let log = Arc::new(Log::open(&paths.log())?);
        let content = Arc::new(ContentStore::open(&paths.content())?);
        let engine = engine()?;
        let cache = Cache::new(paths.folds(), engine.clone());
        let loaded = extensions::load(
            &paths.builtins,
            &paths.your_extensions(),
            &paths.wit,
            &cache,
        )?;
        for problem in &loaded.problems {
            eprintln!("mozaicd: {problem}");
        }
        let chosen = Chosen::default();
        let (folds, fold_notices) = FoldHost::spawn(
            engine.clone(),
            Cache::new(paths.folds(), engine.clone()),
            Arc::clone(&log),
            HostSettings::default(),
            TICK,
        )?;
        let (reactors, reactor_notices) = ReactorHost::spawn(
            engine.clone(),
            Cache::new(paths.folds(), engine),
            Arc::clone(&log),
            folds.reader().context("the fold host stopped")?,
            paths.logs(),
            Outlets {
                emitted,
                put_content: put_content(&content),
                read_content: read_content(&content),
                settings: read_settings(&chosen),
                live,
                notify,
                show_panel,
                save_settings,
                processes,
                core: answered.clone(),
            },
        )?;
        let core = Core {
            answered,
            reactors,
            folds,
            log,
            content,
            cache,
            extensions: Mutex::new(Arc::new(loaded.extensions)),
            problems: Mutex::new(loaded.problems),
            chosen,
        };
        for problem in core.apply(settings).await? {
            eprintln!("mozaicd: {problem}");
        }
        let stopped = core.start_reactors(paths, settings).await;
        Ok((
            core,
            Notices {
                folds: fold_notices,
                reactors: reactor_notices,
                stopped,
            },
        ))
    }

    fn extensions(&self) -> Arc<Vec<Extension>> {
        Arc::clone(&locked(&self.extensions))
    }

    pub async fn reload(&self, paths: &Paths, settings: &Settings) -> anyhow::Result<Reloaded> {
        let mut loaded = extensions::load(
            &paths.builtins,
            &paths.your_extensions(),
            &paths.wit,
            &self.cache,
        )?;
        let before = self.extensions();
        loaded.keep_running(&before);
        let Loaded {
            extensions: loaded,
            problems: load_problems,
        } = loaded;
        *locked(&self.problems) = load_problems.clone();
        if let Some(gone) = before
            .iter()
            .find(|old| !loaded.iter().any(|new| new.package == old.package))
        {
            bail!(
                "{} is gone, and unloading an extension needs a restart",
                gone.package
            );
        }
        let mut packages: Vec<String> = loaded
            .iter()
            .filter(|new| !before.iter().any(|old| old.same_as(new)))
            .map(|new| new.package.clone())
            .collect();
        if packages.is_empty() {
            let tables = loaded.iter().any(|new| {
                before
                    .iter()
                    .any(|old| old.package == new.package && old.contributions != new.contributions)
            });
            if tables {
                *locked(&self.extensions) = Arc::new(loaded);
            }
            return Ok(Reloaded {
                packages,
                problems: load_problems,
                stopped: Vec::new(),
                tables,
            });
        }
        *locked(&self.extensions) = Arc::new(loaded);
        let mut problems = load_problems;
        let mut settings_problems = self.apply(settings).await?;
        let mut stopped = Vec::new();
        for extension in self.extensions().iter() {
            if !packages.contains(&extension.package) || runs_unchanged(&before, extension) {
                continue;
            }
            let Err(error) = self.install_reactor(paths, extension, settings).await else {
                continue;
            };
            let Some(old) = before.iter().find(|old| old.package == extension.package) else {
                stopped.push(couldnt_start(extension, &error));
                continue;
            };
            let problem = old_one_stays(extension, &error);
            locked(&self.problems).push(problem.clone());
            problems.push(problem);
            packages.retain(|package| *package != extension.package);
            settings_problems = self.put_back(old, settings).await?;
        }
        problems.extend(settings_problems);
        Ok(Reloaded {
            packages,
            problems,
            stopped,
            tables: true,
        })
    }

    async fn put_back(&self, old: &Extension, settings: &Settings) -> anyhow::Result<Vec<String>> {
        let extensions = self
            .extensions()
            .iter()
            .map(|extension| {
                if extension.package == old.package {
                    old.clone()
                } else {
                    extension.clone()
                }
            })
            .collect();
        *locked(&self.extensions) = Arc::new(extensions);
        self.apply_to(old, settings).await?;
        Ok(self.choose(settings))
    }

    pub async fn apply(&self, settings: &Settings) -> anyhow::Result<Vec<String>> {
        for extension in self.extensions().iter() {
            self.apply_to(extension, settings).await?;
        }
        Ok(self.choose(settings))
    }

    async fn apply_to(&self, extension: &Extension, settings: &Settings) -> anyhow::Result<()> {
        let budgets = budgets(extension, settings);
        if extension.reactor.is_some() {
            self.reactors.set_fuel(
                &extension.package,
                budgets.call_fuel,
                budgets.origins.call_fuel,
            );
        }
        let Some(installed) = extension.folds.clone() else {
            return Ok(());
        };
        let installing = self.folds.install(Spec {
            package: extension.package.clone(),
            version: extension.version().to_owned(),
            folds: extension.catalog.folds().to_vec(),
            installed,
            budgets,
        });
        tokio::time::timeout(INSTALL_DEADLINE, installing)
            .await
            .with_context(|| format!("installing {}'s folds timed out", extension.package))?
    }

    pub fn problems(&self) -> Vec<String> {
        locked(&self.problems).clone()
    }

    pub fn installed(&self) -> Vec<mozaic_catalog::Extension> {
        let extensions = self.extensions();
        let packages: Vec<&str> = extensions
            .iter()
            .map(|extension| extension.package.as_str())
            .collect();
        extensions
            .iter()
            .map(|extension| {
                let mut listed = extension.listed();
                listed
                    .uses
                    .retain(|used| !used.installed || packages.contains(&used.pkg.as_str()));
                listed
            })
            .collect()
    }

    pub fn contributions(&self, kind: &str) -> Vec<OfferedContribution> {
        self.extensions()
            .iter()
            .flat_map(|extension| {
                extension
                    .contributions
                    .iter()
                    .filter(|(offered, _)| *offered == kind)
                    .map(|(_, table)| OfferedContribution {
                        pkg: extension.package.clone(),
                        table: table.clone(),
                    })
            })
            .collect()
    }

    pub fn your_presets(&self, paths: &Paths) -> Vec<OfferedContribution> {
        self.extensions()
            .iter()
            .flat_map(|extension| {
                let folder = paths.your_presets(&extension.package);
                let files: Vec<PathBuf> = std::fs::read_dir(&folder)
                    .into_iter()
                    .flatten()
                    .filter_map(|entry| Some(entry.ok()?.path()))
                    .filter(|path| {
                        path.extension()
                            .is_some_and(|extension| extension == "toml")
                    })
                    .collect();
                files.into_iter().filter_map(move |file| {
                    let stem = file.file_stem()?.to_string_lossy().into_owned();
                    let read = std::fs::read_to_string(&file)
                        .map_err(|error| error.to_string())
                        .and_then(|text| {
                            toml::from_str::<YourPreset>(&text).map_err(|error| error.to_string())
                        })
                        .and_then(|preset| {
                            extension.preset(
                                &format!("yours/{stem}"),
                                &preset.name,
                                preset.description.as_deref(),
                                &preset.settings,
                                true,
                            )
                        });
                    match read {
                        Ok(table) => Some(OfferedContribution {
                            pkg: extension.package.clone(),
                            table,
                        }),
                        Err(reason) => {
                            eprintln!("mozaicd: your preset {}: {reason}", file.display());
                            None
                        }
                    }
                })
            })
            .collect()
    }

    pub fn applied_preset(
        &self,
        text: &str,
        path: &Path,
        package: &str,
        preset: &str,
        paths: &Paths,
    ) -> anyhow::Result<String> {
        let table = self
            .contributions("preset")
            .into_iter()
            .chain(self.your_presets(paths))
            .filter(|offered| offered.pkg == package)
            .find_map(|offered| {
                let value: Value = serde_json::from_str(&offered.table).ok()?;
                (value["id"] == preset).then_some(value)
            })
            .with_context(|| format!("{package} has no preset `{preset}`"))?;
        let mut edited = text.to_owned();
        for setting in table["settings"].as_array().into_iter().flatten() {
            let key: Vec<String> = serde_json::from_value(setting["key"].clone())?;
            let value: Value = serde_json::from_str(setting["value"].as_str().unwrap_or("null"))?;
            edited = self.edit_setting(&edited, path, package, &key, &value)?;
        }
        Ok(edited)
    }

    pub fn saved_preset(
        &self,
        text: &str,
        path: &Path,
        package: &str,
        name: &str,
    ) -> anyhow::Result<String> {
        let extensions = self.extensions();
        let extension = extensions
            .iter()
            .find(|extension| extension.package == package)
            .with_context(|| format!("no installed extension is `{package}`"))?;
        let yours = Settings::parse(text, path)?.extension(&extension.package);
        let preset = YourPreset {
            name: name.trim().to_owned(),
            description: None,
            settings: layered_settings(&extension.manifest.settings, &yours),
        };
        extension
            .preset("yours", &preset.name, None, &preset.settings, true)
            .map_err(|reason| anyhow!("{reason}"))?;
        Ok(toml::to_string(&preset)?)
    }

    pub fn sections(&self) -> Vec<OfferedSection> {
        self.extensions()
            .iter()
            .flat_map(|extension| {
                let package = &extension.package;
                extension
                    .manifest
                    .sections
                    .iter()
                    .map(move |section| OfferedSection {
                        pkg: package.clone(),
                        section: section.id.clone(),
                        title: section.title.clone(),
                        icon: section.icon.clone().unwrap_or_default(),
                        query: format!("{package}/{}", section.query),
                        strm: section.stream.clone().unwrap_or_else(|| package.clone()),
                        opens: match section.opens {
                            Opens::Sidebar => AppOpens::Sidebar,
                            Opens::Dialog => AppOpens::Dialog,
                            Opens::Panel => AppOpens::Panel,
                            Opens::Popover => AppOpens::Popover,
                        },
                        badge: section
                            .badge
                            .as_ref()
                            .map(|badge| format!("{package}/{badge}")),
                        status: section
                            .status
                            .as_ref()
                            .map(|status| format!("{package}/{status}")),
                        rail: section.rail.map(|side| match side {
                            RailSide::Left => Rail::Left,
                            RailSide::Top => Rail::Top,
                            RailSide::Right => Rail::Right,
                        }),
                        here: section.here,
                    })
            })
            .collect()
    }

    pub fn described_settings(&self) -> Vec<DescribedSettings> {
        self.extensions()
            .iter()
            .filter_map(Extension::described)
            .chain([settings::own_described()])
            .collect()
    }

    pub fn tools(&self) -> Vec<OfferedTool> {
        self.extensions().iter().flat_map(tools::offered).collect()
    }

    pub fn settings_of(&self, package: &str) -> Option<String> {
        locked(&self.chosen).get(package).cloned()
    }

    pub fn edit_setting(
        &self,
        text: &str,
        path: &Path,
        package: &str,
        key: &[String],
        value: &Value,
    ) -> anyhow::Result<String> {
        if package == settings::OWN {
            return settings::with_own_setting(text, path, key, value);
        }
        let extensions = self.extensions();
        let extension = extensions
            .iter()
            .find(|extension| extension.package == package)
            .with_context(|| format!("no installed extension is `{package}`"))?;
        let refused = |reason: String| anyhow!("settings for `{package}`: {reason}");
        let (keys, toml) = extension.setting(key, value).map_err(refused)?;
        let edited = settings::with_setting(text, package, &keys, &toml)?;
        let yours = Settings::parse(&edited, path)?.extension(package);
        extension.settings(&yours).map_err(refused)?;
        Ok(edited)
    }

    fn choose(&self, settings: &Settings) -> Vec<String> {
        let extensions = self.extensions();
        let installed = |package: &str| {
            extensions
                .iter()
                .any(|extension| extension.package == package)
        };
        let mut problems: Vec<String> = settings
            .extensions
            .keys()
            .filter(|package| !installed(package))
            .map(|package| {
                format!("settings for `{package}`: no installed extension is named that")
            })
            .collect();
        let mut chosen = locked(&self.chosen);
        for extension in extensions.iter() {
            let package = &extension.package;
            let picked = extension
                .settings(&settings.extension(package))
                .or_else(|reason| {
                    problems.push(format!(
                        "settings for `{package}`: {reason}; using its defaults"
                    ));
                    extension.settings(&toml::Table::new())
                });
            match picked {
                Ok(Some(json)) => chosen.insert(extension.package.clone(), json),
                Ok(None) | Err(_) => chosen.remove(&extension.package),
            };
        }
        problems
    }

    async fn start_reactors(&self, paths: &Paths, settings: &Settings) -> Vec<ReactorNotice> {
        let mut stopped = Vec::new();
        for extension in self.extensions().iter() {
            if let Err(error) = self.install_reactor(paths, extension, settings).await {
                stopped.push(couldnt_start(extension, &error));
            }
        }
        stopped
    }

    async fn install_reactor(
        &self,
        paths: &Paths,
        extension: &Extension,
        settings: &Settings,
    ) -> anyhow::Result<()> {
        let Some(installed) = &extension.reactor else {
            return Ok(());
        };
        let env = folders(paths, extension)?;
        let budgets = budgets(extension, settings);
        let (catalog, package) = (Arc::clone(&extension.catalog), extension.package.clone());
        let claim = Claim::default();
        let installing = self.reactors.install(ReactorSpec {
            package: extension.package.clone(),
            version: extension.version().to_owned(),
            reacts: extension.catalog.reacts().to_vec(),
            requests: extension.catalog.requests().to_vec(),
            installed: installed.clone(),
            fuel: budgets.call_fuel,
            fuel_origin: budgets.origins.call_fuel,
            check: Arc::new(move |role, type_name, payload| {
                extensions::check(&catalog, &package, role, type_name, payload)
            }),
            env,
            logs: extension.catalog.logs().to_vec(),
            claim: claim.clone(),
        });
        ready(installing, &claim).await
    }

    pub fn reader(&self) -> anyhow::Result<Reader> {
        self.log.reader()
    }

    pub fn logs_fact(&self, source: &str, type_name: &str) -> bool {
        self.extensions().iter().any(|extension| {
            extension.package == source
                && matches!(extension.catalog.get(type_name), Some(Entry::Fact(_)))
        })
    }

    pub fn set_environment(&self, environment: Variables) {
        self.reactors.set_environment(environment);
    }

    pub async fn emit(
        &self,
        stream: &str,
        type_name: &str,
        payload: &Value,
    ) -> anyhow::Result<Stored> {
        let package = package_of(type_name);
        let (source, version) = if let Some(core) = self.answered.get(package) {
            (core.check)(Role::Fact, type_name, payload).map_err(anyhow::Error::msg)?;
            (package.to_owned(), core.version.clone())
        } else {
            let extensions = self.extensions();
            let extension = extensions
                .iter()
                .find(|extension| extension.package == package)
                .with_context(|| format!("no extension publishes `{type_name}`"))?;
            extension
                .check(Role::Fact, type_name, payload)
                .map_err(anyhow::Error::msg)?;
            (extension.package.clone(), extension.version().to_owned())
        };
        self.log
            .append(NewEvent {
                stream,
                source: &source,
                caused_by: None,
                type_name,
                version: &version,
                payload,
            })
            .await
    }

    pub async fn request(&self, asked: Asked) -> anyhow::Result<String> {
        self.reactors.request(asked).await
    }

    pub async fn ask(
        &self,
        stream: &str,
        query: &str,
        args: &str,
    ) -> anyhow::Result<Result<String, Unanswered>> {
        self.folds
            .query(package_of(query), stream, query, args)
            .await
    }

    pub async fn health(&self) -> HealthReport {
        let pinged = tokio::time::timeout(HEALTH_DEADLINE, self.log.ping())
            .await
            .ok();
        let health = self.log.health_from(pinged);
        HealthReport {
            writer: match health.writer {
                WriterState::Ok => "ok",
                WriterState::Stuck => "stuck",
                WriterState::Stopped => "stopped",
            }
            .into(),
            last_seq: U64(health.last_seq),
            fold_memory: U64(self.folds.memory().await.unwrap_or(0) as u64),
        }
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the reactor host calls this on its own thread, not on tokio"
)]
fn put_content(content: &Arc<ContentStore>) -> PutContent {
    let content = Arc::clone(content);
    Arc::new(move |kind, bytes| content.put(kind, bytes).wait())
}

#[expect(
    clippy::disallowed_methods,
    reason = "the reactor host calls this on its own thread, not on tokio"
)]
fn read_content(content: &Arc<ContentStore>) -> ReadContent {
    let content = Arc::clone(content);
    Arc::new(move |hash| {
        let bytes = content.reader()?.read(hash, 0, usize::MAX)?;
        if bytes.is_some() {
            content.touch(hash).wait()?;
        }
        Ok(bytes)
    })
}

fn read_settings(chosen: &Chosen) -> ReadSettings {
    let chosen = Arc::clone(chosen);
    Arc::new(move |package| locked(&chosen).get(package).cloned())
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn budgets(extension: &Extension, settings: &Settings) -> Budgets {
    layered(
        &extension.manifest.budgets,
        &settings.budget(&extension.package),
    )
}

async fn ready(installing: Reply<()>, claim: &Claim) -> anyhow::Result<()> {
    let mut installing = installing.into_future();
    match tokio::time::timeout(INSTALL_DEADLINE, &mut installing).await {
        Ok(installed) => installed,
        Err(_) if claim.take() => bail!(
            "it wasn't ready within {} seconds",
            INSTALL_DEADLINE.as_secs()
        ),
        Err(_) => installing.await,
    }
}

fn couldnt_start(extension: &Extension, error: &anyhow::Error) -> ReactorNotice {
    let package = extension.package.clone();
    let reason = format!("it couldn't start: {error:#}");
    eprintln!("mozaicd: {package} stopped: {reason}");
    ReactorNotice::Failed { package, reason }
}

fn old_one_stays(extension: &Extension, error: &anyhow::Error) -> String {
    let what = if extension.yours {
        format!(
            "your extension in {} didn't load: its reactor",
            extension.root.display()
        )
    } else {
        format!("{}'s reactor", extension.package)
    };
    format!("{what} couldn't start: {error:#}; the version before it stays")
}

fn runs_unchanged(before: &[Extension], extension: &Extension) -> bool {
    before.iter().any(|old| {
        old.package == extension.package
            && old.root == extension.root
            && old.reactor.is_some()
            && old.reactor == extension.reactor
            && old.version() == extension.version()
            && old.catalog.reacts() == extension.catalog.reacts()
            && old.catalog.requests() == extension.catalog.requests()
            && old.catalog.logs() == extension.catalog.logs()
    })
}

fn folders(paths: &Paths, extension: &Extension) -> anyhow::Result<Vec<(String, String)>> {
    let (data, cache) = (
        paths.extension_data(&extension.package),
        paths.extension_cache(&extension.package),
    );
    for dir in [&data, &cache] {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    Ok([
        ("MOZAIC_EXTENSION", &extension.root),
        ("MOZAIC_EXTENSION_DATA", &data),
        ("MOZAIC_EXTENSION_CACHE", &cache),
        ("MOZAIC_SOCKET", &paths.socket()),
        ("MOZAIC_BIN", &paths.bin),
        ("MOZAIC_CONFIG_DIR", &paths.config),
        ("MOZAIC_CACHE_DIR", &paths.cache),
        ("MOZAIC_SDK", &paths.sdk),
        ("HOME", &paths.home),
    ]
    .into_iter()
    .map(|(name, dir)| (name.to_owned(), dir.display().to_string()))
    .collect())
}

fn package_of(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

#[cfg(test)]
#[path = "core_tests.rs"]
mod tests;
