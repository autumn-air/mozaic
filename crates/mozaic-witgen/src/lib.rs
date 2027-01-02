use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow, bail};
use semver::Version;
use wit_parser::{
    PackageId, PackageName, Record, Resolve, Type, TypeDefKind, TypeId, TypeOwner,
    UnresolvedPackageGroup,
};

mod catalog;
mod depends;
mod events;
mod history;
pub mod lints;
mod strategies;
pub mod uses;
mod validate;

pub use catalog::{Catalog, Entry};
pub use depends::Used;
pub use validate::{Invalid, Validator};

use uses::Uses;

pub const TS_RUNTIME: &str = "@mozaic/wit-json";
const RS_RUNTIME: &str = "mozaic_wit_json";
const NESTED_OPTION: &str =
    "option<option<T>> can't be told apart from option<T> in JSON null encoding";

pub struct Generated {
    pub stem: String,
    pub rust: String,
    pub typescript: String,
    pub strategies: String,
}

pub struct WitPackage {
    pub resolve: Resolve,
    pub package: PackageId,
    pub uses: Vec<Used>,
    pub resolved: BTreeMap<String, BTreeSet<Version>>,
}

impl WitPackage {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        Self::load_beside(
            path,
            &[path.parent().context("the WIT file has no folder")?],
        )
    }

    pub fn load_beside(path: &Path, packages: &[&Path]) -> anyhow::Result<Self> {
        Ok(Self::load_with_sources(path, packages)?.0)
    }

    pub fn load_text_beside(path: &Path, text: &str, packages: &[&Path]) -> anyhow::Result<Self> {
        let source = WitSource::parse(path, text)?;
        let others = wit_sources(packages)?;
        Self::load_among(&source, &others.iter().collect::<Vec<_>>(), &[])
    }

    pub fn load_among(
        source: &WitSource,
        others: &[&WitSource],
        for_others: &[&WitSource],
    ) -> anyhow::Result<Self> {
        Ok(Self::settled(source, others, for_others)?.0)
    }

    fn load_with_sources(path: &Path, packages: &[&Path]) -> anyhow::Result<(Self, Vec<PathBuf>)> {
        let source = WitSource::read(path)?;
        let others = wit_sources(packages)?;
        Self::settled(&source, &others.iter().collect::<Vec<_>>(), &[])
    }

    fn settled<'a>(
        source: &WitSource,
        others: &[&'a WitSource],
        for_others: &[&'a WitSource],
    ) -> anyhow::Result<(Self, Vec<PathBuf>)> {
        let WitSource {
            path, text, uses, ..
        } = source;
        let main = parse_text(path, text)?;
        let beside = |all: &[&'a WitSource]| -> Vec<&'a WitSource> {
            all.iter()
                .copied()
                .filter(|other| other.path != *path && !same_package(&other.name, &source.name))
                .collect()
        };
        let mut available = beside(others);
        let names = names_of(&available);
        let optional = depends::optional_packages(&main);
        let settled = depends::settled(text, &main, &names, &optional, uses);
        if let Some(out) = settled.out_of_range {
            return Err(out.into());
        }
        let main = if settled.text == *text {
            main
        } else {
            parse_text(path, &settled.text)?
        };
        let mut resolved: BTreeMap<String, BTreeSet<Version>> = BTreeMap::new();
        for name in main.main.foreign_deps.keys() {
            if let Some(version) = &name.version {
                let versions = resolved.entry(depends::package_of(name)).or_default();
                versions.insert(version.clone());
            }
        }
        available.extend(beside(for_others));
        let (sources, others): (Vec<PathBuf>, Vec<UnresolvedPackageGroup>) =
            used_by(&main, &available)?.into_iter().unzip();
        let mut resolve = Resolve::default();
        let package = resolve
            .push_groups(main, others)
            .map_err(|error| anyhow!("{error}"))
            .with_context(|| format!("reading {}", path.display()))?;
        let uses = depends::uses(&resolve, package, &optional, &settled.missing);
        Ok((
            WitPackage {
                resolve,
                package,
                uses,
                resolved,
            },
            sources,
        ))
    }

    pub fn validator(&self, interface: &str, name: &str) -> anyhow::Result<Validator> {
        let found = self.resolve.packages[self.package]
            .interfaces
            .get(interface)
            .and_then(|interface| self.resolve.interfaces[*interface].types.get(name))
            .with_context(|| format!("no type `{name}` in `interface {interface}`"))?;
        Validator::new(&self.resolve, Type::Id(*found))
    }

    pub fn validators(&self, interface: &str) -> anyhow::Result<Vec<(String, Validator)>> {
        let found = self.resolve.packages[self.package]
            .interfaces
            .get(interface)
            .with_context(|| format!("no `interface {interface}`"))?;
        self.resolve.interfaces[*found]
            .types
            .iter()
            .map(|(name, id)| Ok((name.clone(), Validator::new(&self.resolve, Type::Id(*id))?)))
            .collect()
    }

    pub fn named_fields(
        &self,
        interface: &str,
        name: &str,
        names: &[&str],
    ) -> anyhow::Result<Vec<(Vec<String>, String)>> {
        let found = self.resolve.packages[self.package]
            .interfaces
            .get(interface)
            .and_then(|interface| self.resolve.interfaces[*interface].types.get(name))
            .with_context(|| format!("no type `{name}` in `interface {interface}`"))?;
        let mut fields = Vec::new();
        named_in(
            &self.resolve,
            Type::Id(*found),
            &mut Vec::new(),
            names,
            &mut fields,
        );
        Ok(fields)
    }

    pub fn asks(&self) -> Vec<Used> {
        depends::asked(&self.resolve, self.package)
    }

    pub fn parse(sources: &[&str]) -> anyhow::Result<Self> {
        let mut resolve = Resolve::default();
        let mut package = None;
        for (index, source) in sources.iter().enumerate() {
            package = Some(resolve.push_str(format!("{index}.wit"), source)?);
        }
        let package = package.context("no WIT sources")?;
        Ok(WitPackage {
            resolve,
            package,
            uses: Vec::new(),
            resolved: BTreeMap::new(),
        })
    }

    fn name(&self) -> &PackageName {
        &self.resolve.packages[self.package].name
    }
}

fn named_in(
    resolve: &Resolve,
    ty: Type,
    path: &mut Vec<String>,
    names: &[&str],
    found: &mut Vec<(Vec<String>, String)>,
) {
    let Type::Id(id) = ty else {
        return;
    };
    let def = &resolve.types[id];
    if let Some(name) = def.name.as_deref().filter(|name| names.contains(name)) {
        found.push((path.clone(), name.to_owned()));
        return;
    }
    match &def.kind {
        TypeDefKind::Type(inner) | TypeDefKind::Option(inner) | TypeDefKind::List(inner) => {
            named_in(resolve, *inner, path, names, found);
        }
        TypeDefKind::Record(record) => {
            for field in &record.fields {
                path.push(camel(&field.name));
                named_in(resolve, field.ty, path, names, found);
                path.pop();
            }
        }
        _ => {}
    }
}

pub struct Declared {
    pub package: String,
    pub version: String,
    pub optional: Vec<String>,
}

pub fn declared(path: &Path, text: &str) -> anyhow::Result<Declared> {
    let group = parse_text(path, text)?;
    let name = &group.main.name;
    let version = name
        .version
        .as_ref()
        .with_context(|| format!("{}'s package line has no version", path.display()))?;
    Ok(Declared {
        package: depends::package_of(name),
        version: version.to_string(),
        optional: depends::optional_packages(&group),
    })
}

fn parse_text(path: &Path, text: &str) -> anyhow::Result<UnresolvedPackageGroup> {
    UnresolvedPackageGroup::parse(path, text)
        .map_err(|(map, error)| anyhow!("{}", error.render(&map)))
}

#[derive(Clone, Debug)]
pub struct WitSource {
    pub path: PathBuf,
    pub uses: Uses,
    text: String,
    name: PackageName,
}

impl WitSource {
    pub fn read(path: &Path) -> anyhow::Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Self::parse(path, &text)
    }

    fn parse(path: &Path, text: &str) -> anyhow::Result<Self> {
        let name = parse_text(path, text)?.main.name;
        Ok(Self::named(name, path, text, Uses::beside(path)?))
    }

    fn neighbor(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let name = parse_text(path, &text).ok()?.main.name;
        let uses = Uses::beside(path).unwrap_or_default();
        Some(Self::named(name, path, &text, uses))
    }

    fn named(name: PackageName, path: &Path, text: &str, uses: Uses) -> Self {
        WitSource {
            path: path.to_owned(),
            uses,
            text: text.to_owned(),
            name,
        }
    }

    pub fn package(&self) -> String {
        depends::package_of(&self.name)
    }

    pub fn version(&self) -> Option<&Version> {
        self.name.version.as_ref()
    }

    fn settled_among(
        &self,
        names: &[PackageName],
    ) -> anyhow::Result<(PathBuf, UnresolvedPackageGroup)> {
        let group = parse_text(&self.path, &self.text)?;
        let optional = depends::optional_packages(&group);
        let settled = depends::settled(&self.text, &group, names, &optional, &self.uses);
        let group = (settled.text != self.text)
            .then(|| parse_text(&self.path, &settled.text).ok())
            .flatten()
            .unwrap_or(group);
        Ok((self.path.clone(), group))
    }
}

pub fn wit_sources(dirs: &[&Path]) -> anyhow::Result<Vec<WitSource>> {
    let mut sources = Vec::new();
    for dir in dirs {
        sources.extend(
            wit_files(dir)?
                .iter()
                .filter_map(|path| WitSource::neighbor(path)),
        );
    }
    Ok(sources)
}

pub fn package_line(text: &str) -> Option<String> {
    let line = text
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with("package "))?;
    let (line, _) = line.split_once(';')?;
    let group = parse_text(Path::new("package.wit"), &format!("{line};")).ok()?;
    Some(depends::package_of(&group.main.name))
}

fn names_of(sources: &[&WitSource]) -> Vec<PackageName> {
    sources.iter().map(|source| source.name.clone()).collect()
}

fn used_by(
    main: &UnresolvedPackageGroup,
    available: &[&WitSource],
) -> anyhow::Result<Vec<(PathBuf, UnresolvedPackageGroup)>> {
    let names = names_of(available);
    let mut wanted: Vec<PackageName> = main.main.foreign_deps.keys().cloned().collect();
    let mut used: Vec<(PathBuf, UnresolvedPackageGroup)> = Vec::new();
    while let Some(name) = wanted.pop() {
        if used.iter().any(|(_, group)| group.main.name == name) {
            continue;
        }
        if let Some(source) = available.iter().find(|source| source.name == name) {
            let (path, group) = source.settled_among(&names)?;
            wanted.extend(group.main.foreign_deps.keys().cloned());
            used.push((path, group));
        }
    }
    Ok(used)
}

fn wit_files(dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.retain(|path| path.extension().is_some_and(|extension| extension == "wit"));
    files.sort();
    Ok(files)
}

fn stem(name: &PackageName) -> String {
    format!("{}_{}", name.namespace, name.name).replace('-', "_")
}

fn same_package(a: &PackageName, b: &PackageName) -> bool {
    a.namespace == b.namespace && a.name == b.name
}

fn own_types(resolve: &Resolve, package: PackageId) -> impl Iterator<Item = TypeId> + '_ {
    resolve.packages[package]
        .interfaces
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "reacts" | "logs" | "tables"))
        .flat_map(move |(_, interface)| resolve.interfaces[*interface].types.values().copied())
}

pub fn repo_wit_dirs(repo: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut dirs = vec![repo.join("wit")];
    for parent in ["extensions", "fixtures/extensions"] {
        dirs.extend(extension_wit_dirs(&repo.join(parent))?);
    }
    Ok(dirs)
}

pub fn extension_wit_dirs(parent: &Path) -> anyhow::Result<Vec<PathBuf>> {
    Ok(with_history(wit_dirs_in(parent)?))
}

pub fn extension_wit_dirs_beside(yours: &Path, installed: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut dirs = wit_dirs_in(yours)?;
    let held: BTreeSet<String> = dirs
        .iter()
        .filter_map(|wit| packages_in(wit).ok())
        .flatten()
        .collect();
    let downloads = wit_dirs_in(installed).unwrap_or_default();
    dirs.extend(downloads.into_iter().filter(|wit| {
        packages_in(wit).is_ok_and(|packages| !packages.iter().any(|each| held.contains(each)))
    }));
    Ok(with_history(dirs))
}

fn packages_in(wit: &Path) -> anyhow::Result<Vec<String>> {
    Ok(wit_sources(&[wit])?
        .iter()
        .map(WitSource::package)
        .collect())
}

fn wit_dirs_in(parent: &Path) -> anyhow::Result<Vec<PathBuf>> {
    if !parent.is_dir() {
        return Ok(Vec::new());
    }
    let mut dirs = std::fs::read_dir(parent)
        .with_context(|| format!("reading {}", parent.display()))?
        .map(|entry| entry.map(|entry| entry.path().join("wit")))
        .collect::<Result<Vec<_>, _>>()?;
    dirs.retain(|wit| wit.is_dir());
    dirs.sort();
    Ok(dirs)
}

fn with_history(wits: Vec<PathBuf>) -> Vec<PathBuf> {
    wits.into_iter()
        .flat_map(|wit| {
            let history = wit.join("history");
            std::iter::once(wit).chain(history.is_dir().then_some(history))
        })
        .collect()
}

pub fn repo_build_script(repo: &str, wit: &str) -> anyhow::Result<()> {
    let dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").context("CARGO_MANIFEST_DIR isn't set")?,
    );
    let (repo, wit) = (dir.join(repo), dir.join(wit));
    println!("cargo::rerun-if-env-changed=MOZAIC_SDK");
    println!("cargo::rerun-if-env-changed=MOZAIC_EXTENSIONS");
    println!("cargo::rerun-if-env-changed=MOZAIC_INSTALLED");
    let dirs = wit_dirs_named_by(|name| std::env::var_os(name).map(PathBuf::from), &repo)?;
    build_script_beside(&wit, &dirs.iter().map(PathBuf::as_path).collect::<Vec<_>>())
}

fn wit_dirs_named_by(
    variable: impl Fn(&str) -> Option<PathBuf>,
    repo: &Path,
) -> anyhow::Result<Vec<PathBuf>> {
    let folder = |name| variable(name).unwrap_or_default();
    let mut dirs =
        extension_wit_dirs_beside(&folder("MOZAIC_EXTENSIONS"), &folder("MOZAIC_INSTALLED"))?;
    dirs.extend(repo_wit_dirs(
        variable("MOZAIC_SDK").as_deref().unwrap_or(repo),
    )?);
    Ok(dirs)
}

pub fn build_script(wit: &Path) -> anyhow::Result<()> {
    build_script_beside(wit, &[])
}

pub fn build_script_beside(wit: &Path, packages: &[&Path]) -> anyhow::Result<()> {
    let dir = wit.parent().context("the WIT file has no folder")?;
    let (generated, sources) = generate_with_sources(wit, packages)?;
    for watched in std::iter::once(dir.to_path_buf()).chain(sources) {
        println!("cargo::rerun-if-changed={}", watched.display());
    }
    let mut rust = generated.rust;
    if let Some(manifest) = dir.parent().map(|root| root.join("mozaic.toml"))
        && manifest.is_file()
    {
        println!("cargo::rerun-if-changed={}", manifest.display());
        let beside: Vec<&Path> = std::iter::once(dir)
            .chain(packages.iter().copied())
            .collect();
        let current = WitPackage::load_beside(wit, &beside)?;
        let text = std::fs::read_to_string(&manifest)
            .with_context(|| format!("reading {}", manifest.display()))?;
        rust.push_str(&settings_defaults(&current, &text)?);
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").context("OUT_DIR isn't set")?);
    std::fs::write(out.join("package.rs"), &rust)?;
    std::fs::write(out.join("package_strategies.rs"), &generated.strategies)?;
    Ok(())
}

pub fn settings_defaults(current: &WitPackage, manifest: &str) -> anyhow::Result<String> {
    let catalog = Catalog::new(&current.resolve, current.package)?;
    let Some(shape) = catalog.settings() else {
        return Ok(String::new());
    };
    let table: toml::Table = toml::from_str(manifest).context("reading mozaic.toml")?;
    let settings = table
        .get("settings")
        .cloned()
        .unwrap_or_else(|| toml::Value::Table(toml::Table::new()));
    let json = serde_json::to_value(settings)?;
    let defaults = shape
        .read_toml(&json)
        .map_err(|invalid| anyhow!("mozaic.toml's [settings]: {invalid}"))?;
    Ok(format!(
        "\npub const SETTINGS_DEFAULTS: &str = {:?};\n\nimpl Settings {{\n    pub fn defaults() -> Self {{\n        serde_json::from_str(SETTINGS_DEFAULTS)\n            .expect(\"mozaic.toml's [settings] were checked against this shape when it was built\")\n    }}\n}}\n",
        defaults.to_string()
    ))
}

pub fn generate(wit: &Path) -> anyhow::Result<Generated> {
    generate_beside(wit, &[])
}

pub fn generate_beside(wit: &Path, packages: &[&Path]) -> anyhow::Result<Generated> {
    Ok(generate_with_sources(wit, packages)?.0)
}

fn generate_with_sources(
    wit: &Path,
    packages: &[&Path],
) -> anyhow::Result<(Generated, Vec<PathBuf>)> {
    let dir = wit.parent().context("the WIT file has no folder")?;
    let beside: Vec<&Path> = std::iter::once(dir)
        .chain(packages.iter().copied())
        .collect();
    let (current, sources) = WitPackage::load_with_sources(wit, &beside)?;
    let history = history::load(
        &wit.with_file_name("history"),
        &current.name().name,
        &beside,
    )?;
    Ok((generate_package(&current, &history)?, sources))
}

pub struct Upcaster {
    pub type_name: String,
    pub from: String,
    pub method: String,
    pub stub: String,
}

pub fn upcasters(wit: &Path, packages: &[&Path]) -> anyhow::Result<Vec<Upcaster>> {
    let dir = wit.parent().context("the WIT file has no folder")?;
    let beside: Vec<&Path> = std::iter::once(dir)
        .chain(packages.iter().copied())
        .collect();
    let current = WitPackage::load_beside(wit, &beside)?;
    let history = history::load(
        &wit.with_file_name("history"),
        &current.name().name,
        &beside,
    )?;
    let Some(chain) = history::chain(&current, &history)? else {
        return Ok(Vec::new());
    };
    Ok(chain
        .upcasts
        .into_iter()
        .map(|upcast| Upcaster {
            type_name: upcast.type_name,
            from: upcast.from.to_string(),
            method: upcast.method,
            stub: upcast.stub,
        })
        .collect())
}

pub fn generate_package(current: &WitPackage, history: &[WitPackage]) -> anyhow::Result<Generated> {
    let chain = history::chain(current, history)?;
    let mut generated = generate_types(current, true)?;
    let name = current.name();
    generated.rust.push_str(&format!(
        "\npub const PACKAGE: &str = \"{}:{}\";\n",
        name.namespace, name.name
    ));
    let mut strategies = format!(
        "use proptest::strategy::Strategy as _;\n\nuse super::*;\n\n{}",
        package_strategies(current, true)?
    );
    if let Some(chain) = chain {
        generated.rust.push_str(&history_code(&chain)?);
        strategies.push_str(&history_strategies(&chain)?);
    }
    generated.strategies = format!("{}\n", strategies.trim_end());
    Ok(generated)
}

fn package_strategies(wit: &WitPackage, current: bool) -> anyhow::Result<String> {
    let events = events::read(&wit.resolve, wit.package)?;
    strategies::Strategies::new(&wit.resolve, wit.package).generate(&events, current)
}

fn history_strategies(chain: &history::Chain) -> anyhow::Result<String> {
    let mut rust = String::new();
    let mut old = Vec::new();
    for (module, wit) in &chain.modules {
        let body = package_strategies(wit, false)?;
        if body.contains("pub fn any_fact()") {
            old.push(module);
        }
        rust.push_str(&format!(
            "pub mod {module} {{\n    use proptest::strategy::Strategy as _;\n\n    use super::super::{module}::*;\n\n{}}}\n\n",
            indent(body.trim_end())
        ));
    }
    if !old.is_empty() {
        let arms: String = old
            .iter()
            .map(|module| {
                format!(
                    "\n        {module}::any_fact().prop_map(|(type_name, payload)| ({module}::VERSION, type_name, payload)),"
                )
            })
            .collect();
        rust.push_str(&format!(
            "pub fn any_old_fact() -> impl proptest::strategy::Strategy<Value = (&'static str, &'static str, serde_json::Value)> {{\n    proptest::prop_oneof![{arms}\n    ]\n}}\n"
        ));
    }
    Ok(rust)
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.is_empty() {
                "\n".to_owned()
            } else {
                format!("    {line}\n")
            }
        })
        .collect()
}

fn generate_types(wit: &WitPackage, with_catalog: bool) -> anyhow::Result<Generated> {
    let (resolve, package) = (&wit.resolve, wit.package);
    let events = events::read(resolve, package)?;
    let mut generator = Generator::new(resolve, package);
    for id in own_types(resolve, package) {
        generator.emit(id)?;
    }
    for request in &events.requests {
        generator.emit_call(request, "requests")?;
    }
    for query in &events.queries {
        generator.emit_call(query, "queries")?;
    }
    if with_catalog {
        generator.emit_catalog(&events);
        generator.emit_fold(&events)?;
        generator.emit_reactor(&events);
    }
    Ok(generator.finish(stem(wit.name())))
}

fn history_code(chain: &history::Chain) -> anyhow::Result<String> {
    let mut rust = String::new();
    for (module, wit) in &chain.modules {
        let types = generate_types(wit, false)?.rust;
        rust.push_str(&format!("\npub mod {module} {{\n{}}}\n", indent(&types)));
    }
    let methods: String = chain
        .upcasts
        .iter()
        .map(|upcast| {
            format!(
                "\n    fn {}(old: {}) -> {};",
                upcast.method, upcast.old, upcast.new
            )
        })
        .collect();
    let newline = if methods.is_empty() { "" } else { "\n" };
    rust.push_str(&format!("\npub trait Upcasters {{{methods}{newline}}}\n"));
    let versions = chain
        .versions
        .iter()
        .map(|version| format!("\"{version}\""))
        .collect::<Vec<_>>()
        .join(", ");
    rust.push_str(&format!("\npub const VERSIONS: &[&str] = &[{versions}];\n"));
    let unknown = "Err(<serde_json::Error as serde::de::Error>::custom(format!(\"unknown version {version}\")))";
    if chain.upcasts.is_empty() {
        rust.push_str(&format!(
            "\npub fn upcast<U: Upcasters>(_type_name: &str, version: &str, payload: String) -> serde_json::Result<String> {{\n    if VERSIONS.contains(&version) {{\n        Ok(payload)\n    }} else {{\n        {unknown}\n    }}\n}}\n"
        ));
    } else {
        let arms: String = chain
            .upcasts
            .iter()
            .map(|upcast| {
                format!(
                    "            (\"{}\", \"{}\") => serde_json::to_string(&U::{}(serde_json::from_str(&payload)?))?,\n",
                    upcast.type_name, upcast.from, upcast.method
                )
            })
            .collect();
        rust.push_str(&format!(
            "\npub fn upcast<U: Upcasters>(type_name: &str, version: &str, mut payload: String) -> serde_json::Result<String> {{\n    let Some(start) = VERSIONS.iter().position(|known| *known == version) else {{\n        return {unknown};\n    }};\n    for from in &VERSIONS[start..] {{\n        payload = match (type_name, *from) {{\n{arms}            _ => payload,\n        }};\n    }}\n    Ok(payload)\n}}\n"
        ));
    }
    Ok(rust)
}

struct Generator<'a> {
    resolve: &'a Resolve,
    package: PackageId,
    emitted: HashSet<TypeId>,
    names: HashMap<String, &'a str>,
    ts: String,
    rs: String,
    ts_imports: RefCell<BTreeSet<&'static str>>,
    ts_packages: RefCell<BTreeMap<String, BTreeSet<String>>>,
    rs_imports: RefCell<BTreeSet<(String, String)>>,
    rs_packages: RefCell<BTreeMap<String, BTreeSet<String>>>,
}

fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split('-').filter(|w| !w.is_empty())
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn pascal(name: &str) -> String {
    let ident: String = words(name).map(capitalize).collect();
    if ident == "Self" { ident + "_" } else { ident }
}

fn camel(name: &str) -> String {
    let mut parts = words(name);
    let first = parts.next().unwrap_or_default().to_owned();
    first + &parts.map(capitalize).collect::<String>()
}

fn resolve_alias(resolve: &Resolve, ty: Type) -> Type {
    match ty {
        Type::Id(id) => match &resolve.types[id].kind {
            TypeDefKind::Type(inner) => resolve_alias(resolve, *inner),
            _ => ty,
        },
        other => other,
    }
}

fn is_byte(resolve: &Resolve, ty: Type) -> bool {
    matches!(resolve_alias(resolve, ty), Type::U8)
}

fn marks_default(docs: &wit_parser::Docs) -> bool {
    docs.contents
        .as_deref()
        .is_some_and(|text| text.lines().any(|line| line.trim() == "@default"))
}

fn can_default(resolve: &Resolve, ty: Type) -> bool {
    match ty {
        Type::Bool
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::S8
        | Type::S16
        | Type::S32
        | Type::S64
        | Type::F32
        | Type::F64
        | Type::String => true,
        Type::Char | Type::ErrorContext => false,
        Type::Id(id) => match &resolve.types[id].kind {
            TypeDefKind::Option(_) | TypeDefKind::List(_) | TypeDefKind::Flags(_) => true,
            TypeDefKind::Record(record) => record.fields.iter().all(|f| can_default(resolve, f.ty)),
            TypeDefKind::Enum(e) => e.cases.iter().any(|c| marks_default(&c.docs)),
            TypeDefKind::Variant(v) => v
                .cases
                .iter()
                .find(|c| marks_default(&c.docs))
                .is_some_and(|c| c.ty.is_none_or(|ty| can_default(resolve, ty))),
            TypeDefKind::Type(target) => can_default(resolve, *target),
            _ => false,
        },
    }
}

fn is_option(resolve: &Resolve, ty: Type) -> bool {
    matches!(resolve_alias(resolve, ty), Type::Id(id) if matches!(resolve.types[id].kind, TypeDefKind::Option(_)))
}

fn record_payload(resolve: &Resolve, ty: Type) -> Option<(TypeId, &Record)> {
    match resolve_alias(resolve, ty) {
        Type::Id(id) => match &resolve.types[id].kind {
            TypeDefKind::Record(record) => Some((id, record)),
            _ => None,
        },
        _ => None,
    }
}

fn interface_name(resolve: &Resolve, id: TypeId) -> &str {
    match resolve.types[id].owner {
        TypeOwner::Interface(interface) => {
            resolve.interfaces[interface].name.as_deref().unwrap_or("?")
        }
        _ => "?",
    }
}

fn use_target(resolve: &Resolve, id: TypeId) -> Option<TypeId> {
    match resolve.types[id].kind {
        TypeDefKind::Type(Type::Id(target))
            if resolve.types[target].owner != resolve.types[id].owner =>
        {
            Some(target)
        }
        _ => None,
    }
}

fn is_result(resolve: &Resolve, ty: Type) -> bool {
    matches!(resolve_alias(resolve, ty), Type::Id(id) if matches!(resolve.types[id].kind, TypeDefKind::Result(_)))
}

const NOT_RAW: &[&str] = &["self", "super", "crate"];

fn snake(name: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do",
        "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in",
        "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
        "return", "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe",
        "unsized", "use", "virtual", "where", "while", "yield",
    ];
    let ident = words(name).collect::<Vec<_>>().join("_").to_lowercase();
    if NOT_RAW.contains(&ident.as_str()) {
        ident + "_"
    } else if KEYWORDS.contains(&ident.as_str()) {
        format!("r#{ident}")
    } else {
        ident
    }
}

fn serde_rename(name: &str) -> String {
    if name.bytes().any(|byte| byte.is_ascii_uppercase()) || NOT_RAW.contains(&name) {
        format!("#[serde(rename = \"{}\")]\n    ", camel(name))
    } else {
        String::new()
    }
}

fn left_out_when_unset(resolve: &Resolve, ty: Type) -> &'static str {
    if is_option(resolve, ty) {
        "#[serde(skip_serializing_if = \"Option::is_none\")]\n    "
    } else {
        ""
    }
}

impl<'a> Generator<'a> {
    fn new(resolve: &'a Resolve, package: PackageId) -> Self {
        Self {
            resolve,
            package,
            emitted: HashSet::new(),
            names: HashMap::new(),
            ts: String::new(),
            rs: String::new(),
            ts_imports: RefCell::default(),
            ts_packages: RefCell::default(),
            rs_imports: RefCell::default(),
            rs_packages: RefCell::default(),
        }
    }

    fn finish(self, stem: String) -> Generated {
        let ts_imports = self.ts_imports.into_inner();
        let mut typescript = String::from("import { Schema } from \"effect\"\n");
        if !ts_imports.is_empty() {
            let names = ts_imports.into_iter().collect::<Vec<_>>().join(", ");
            typescript.push_str(&format!("import {{ {names} }} from \"{TS_RUNTIME}\"\n"));
        }
        let ts_packages = self.ts_packages.into_inner();
        for (other, names) in &ts_packages {
            let names = names.iter().cloned().collect::<Vec<_>>().join(", ");
            typescript.push_str(&format!("import {{ {names} }} from \"./{other}.ts\"\n"));
        }
        for names in ts_packages.values() {
            let names = names.iter().cloned().collect::<Vec<_>>().join(", ");
            typescript.push_str(&format!("\nexport {{ {names} }}\n"));
        }
        typescript.push('\n');
        typescript.push_str(self.ts.trim_end());
        typescript.push('\n');

        let rs_imports = self.rs_imports.into_inner();
        let mut by_crate: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (krate, name) in &rs_imports {
            by_crate.entry(krate).or_default().push(name);
        }
        let mut rust = String::new();
        for (krate, names) in by_crate {
            rust.push_str(&format!("use {krate}::{{{}}};\n", names.join(", ")));
        }
        for (krate, names) in self.rs_packages.into_inner() {
            let names = names.into_iter().collect::<Vec<_>>().join(", ");
            rust.push_str(&format!("pub use {krate}::{{{names}}};\n"));
        }
        rust.push('\n');
        rust.push_str(self.rs.trim_end());
        rust.push('\n');

        Generated {
            stem,
            rust,
            typescript,
            strategies: String::new(),
        }
    }

    fn ts_runtime(&self, name: &'static str) -> String {
        self.ts_imports.borrow_mut().insert(name);
        name.into()
    }

    fn rs_runtime(&self, name: &'static str) -> String {
        self.rs_imports
            .borrow_mut()
            .insert((RS_RUNTIME.to_owned(), name.to_owned()));
        name.into()
    }

    fn serde_derives(&self) {
        let mut imports = self.rs_imports.borrow_mut();
        imports.insert(("serde".to_owned(), "Deserialize".to_owned()));
        imports.insert(("serde".to_owned(), "Serialize".to_owned()));
    }

    fn import_from_its_package(&mut self, id: TypeId, wit_name: &str) -> anyhow::Result<()> {
        let TypeOwner::Interface(interface) = self.resolve.types[id].owner else {
            bail!("`{wit_name}` belongs to no interface");
        };
        let owner = self.resolve.interfaces[interface]
            .package
            .context("an interface without a package")?;
        let other = stem(&self.resolve.packages[owner].name);
        let name = pascal(wit_name);
        self.claim(&name, wit_name, interface_name(self.resolve, id))?;
        self.rs_packages
            .borrow_mut()
            .entry(other.clone())
            .or_default()
            .insert(name.clone());
        self.ts_packages
            .borrow_mut()
            .entry(other)
            .or_default()
            .insert(name);
        Ok(())
    }

    fn named(&self, id: TypeId) -> Option<String> {
        self.resolve.types[id].name.as_deref().map(pascal)
    }

    fn dependencies(&self, ty: Type, out: &mut Vec<TypeId>) {
        let Type::Id(id) = ty else { return };
        if self.resolve.types[id].name.is_some() {
            out.push(id);
            return;
        }
        self.kind_dependencies(id, out);
    }

    fn kind_dependencies(&self, id: TypeId, out: &mut Vec<TypeId>) {
        match &self.resolve.types[id].kind {
            TypeDefKind::Record(r) => r.fields.iter().for_each(|f| self.dependencies(f.ty, out)),
            TypeDefKind::Variant(v) => v
                .cases
                .iter()
                .filter_map(|c| c.ty)
                .for_each(|t| self.dependencies(t, out)),
            TypeDefKind::Tuple(t) => t.types.iter().for_each(|t| self.dependencies(*t, out)),
            TypeDefKind::Option(t) | TypeDefKind::List(t) | TypeDefKind::Type(t) => {
                self.dependencies(*t, out)
            }
            TypeDefKind::Result(r) => {
                r.ok.iter()
                    .chain(r.err.iter())
                    .for_each(|t| self.dependencies(*t, out))
            }
            _ => {}
        }
    }

    fn owned_here(&self, id: TypeId) -> bool {
        matches!(self.resolve.types[id].owner,
            TypeOwner::Interface(interface) if self.resolve.interfaces[interface].package == Some(self.package))
    }

    fn claim(&mut self, name: &str, wit_name: &str, interface: &'a str) -> anyhow::Result<()> {
        const GENERATED: &[&str] = &[
            "AnyFact",
            "AnyFolded",
            "AnyOldFact",
            "AnyQuery",
            "Bytes",
            "Deserialize",
            "Fold",
            "Reactor",
            "Schema",
            "Serialize",
            "Upcasters",
            "WitBool",
            "WitResult",
            "WitString",
        ];
        if GENERATED.contains(&name) {
            bail!(
                "`{wit_name}` would be named `{name}`, which the generated code already uses; rename it"
            );
        }
        match self.names.insert(name.to_owned(), interface) {
            Some(other) => bail!(
                "`{wit_name}` is defined in both `{other}` and `{interface}`; type names must be unique within a package"
            ),
            None => Ok(()),
        }
    }

    fn push(&mut self, name: &str, ts: String, rs: String) {
        self.ts.push_str(&format!(
            "export const {name} = {ts}\nexport type {name} = typeof {name}.Type\n\n"
        ));
        self.rs.push_str(&format!("{rs}\n\n"));
    }

    fn record(
        &self,
        name: &str,
        fields: &[(&str, Type)],
        strict: bool,
    ) -> anyhow::Result<(String, String)> {
        self.serde_derives();
        let ts_fields = fields
            .iter()
            .map(|(field, ty)| Ok(format!("\n  {}: {},", camel(field), self.ts_field(*ty)?)))
            .collect::<anyhow::Result<String>>()?;
        let rs_fields = fields
            .iter()
            .map(|(field, ty)| {
                Ok(format!(
                    "\n    {}{}pub {}: {},",
                    serde_rename(field),
                    left_out_when_unset(self.resolve, *ty),
                    snake(field),
                    self.rs_type(*ty)?
                ))
            })
            .collect::<anyhow::Result<String>>()?;
        let newline = if fields.is_empty() { "" } else { "\n" };
        let default = if fields.iter().all(|(_, ty)| can_default(self.resolve, *ty)) {
            ", Default"
        } else {
            ""
        };
        let unknown = if strict { ", deny_unknown_fields" } else { "" };
        Ok((
            format!("Schema.Struct({{{ts_fields}{newline}}})"),
            format!(
                "#[derive(Clone, Debug{default}, PartialEq, Serialize, Deserialize)]\n#[serde(rename_all = \"camelCase\"{unknown})]\npub struct {name} {{{rs_fields}{newline}}}"
            ),
        ))
    }

    fn emit_call(&mut self, call: &events::Call<'a>, interface: &'a str) -> anyhow::Result<()> {
        let mut deps = Vec::new();
        for param in call.params {
            self.dependencies(param.ty, &mut deps);
        }
        self.dependencies(call.reply, &mut deps);
        for dep in deps {
            self.emit(dep)?;
        }
        let name = pascal(call.name);
        self.claim(&name, call.name, interface)?;
        let fields: Vec<(&str, Type)> = call
            .params
            .iter()
            .map(|param| (param.name.as_str(), param.ty))
            .collect();
        let (ts, rs) = self.record(&name, &fields, true)?;
        self.push(&name, ts, rs);
        let reply = format!("{name}Reply");
        self.claim(&reply, &format!("{}-reply", call.name), interface)?;
        let ts = self.ts_type(call.reply)?;
        let rs = format!("pub type {reply} = {};", self.rs_type(call.reply)?);
        self.push(&reply, ts, rs);
        Ok(())
    }

    fn emit_catalog(&mut self, events: &events::Events) {
        let facts: Vec<(String, String)> = events
            .facts
            .iter()
            .map(|(name, _)| (events.type_name(name), pascal(name)))
            .collect();
        let calls = |calls: &[events::Call]| -> Vec<(String, String)> {
            calls
                .iter()
                .map(|call| (events.type_name(call.name), pascal(call.name)))
                .collect()
        };
        let live: Vec<(String, String)> = events
            .live
            .iter()
            .map(|(name, _)| (events.type_name(name), pascal(name)))
            .collect();
        let requests = calls(&events.requests);
        let queries = calls(&events.queries);
        for (role, records) in [("Fact", &facts), ("Live", &live)] {
            for (type_name, name) in records {
                self.rs.push_str(&format!(
                    "impl {RS_RUNTIME}::{role} for {name} {{\n    const TYPE: &'static str = \"{type_name}\";\n}}\n\n"
                ));
            }
        }
        for (role, calls) in [("Request", &requests), ("Query", &queries)] {
            for (type_name, name) in calls {
                self.rs.push_str(&format!(
                    "impl {RS_RUNTIME}::{role} for {name} {{\n    const TYPE: &'static str = \"{type_name}\";\n    type Reply = {name}Reply;\n}}\n\n"
                ));
            }
        }
        for (map, records) in [("facts", &facts), ("live", &live)] {
            if records.is_empty() {
                continue;
            }
            let entries: String = records
                .iter()
                .map(|(type_name, name)| format!("\n  \"{type_name}\": {name},"))
                .collect();
            self.ts.push_str(&format!(
                "export const {map} = {{{entries}\n}} as const\n\n"
            ));
        }
        for (map, field, calls) in [
            ("requests", "payload", &requests),
            ("queries", "args", &queries),
        ] {
            if calls.is_empty() {
                continue;
            }
            let entries: String = calls
                .iter()
                .map(|(type_name, name)| {
                    format!("\n  \"{type_name}\": {{ {field}: {name}, reply: {name}Reply }},")
                })
                .collect();
            self.ts.push_str(&format!(
                "export const {map} = {{{entries}\n}} as const\n\n"
            ));
        }
    }

    fn emit_fold(&mut self, events: &events::Events) -> anyhow::Result<()> {
        if events.folds.is_empty() {
            return Ok(());
        }
        let handlers: String = events
            .folds
            .iter()
            .map(|(name, _)| {
                format!(
                    "\n    fn {}(&mut self, event: {RS_RUNTIME}::Event<{}>) -> Result<(), String>;",
                    snake(name),
                    pascal(name)
                )
            })
            .collect();
        let mut readers = String::new();
        let mut arms = String::new();
        for query in &events.queries {
            let fields: Vec<String> = query
                .params
                .iter()
                .map(|param| snake(&param.name))
                .collect();
            let params = query
                .params
                .iter()
                .zip(&fields)
                .map(|(param, field)| Ok(format!(", {field}: {}", self.rs_type(param.ty)?)))
                .collect::<anyhow::Result<String>>()?;
            let (method, name) = (snake(query.name), pascal(query.name));
            readers.push_str(&format!("\n    fn {method}(&self{params}) -> {name}Reply;"));
            let decoded = if fields.is_empty() {
                format!("{RS_RUNTIME}::decode::<{name}>(args)?;")
            } else {
                format!("let asked: {name} = {RS_RUNTIME}::decode(args)?;")
            };
            let fields = fields
                .iter()
                .map(|field| format!("asked.{field}"))
                .collect::<Vec<_>>()
                .join(", ");
            arms.push_str(&format!(
                "        \"{}\" => {{\n            {decoded}\n            {RS_RUNTIME}::encode(&state.{method}({fields}))\n        }}\n",
                events.type_name(query.name)
            ));
        }
        self.rs.push_str(&format!(
            "pub trait Fold: Default + serde::Serialize + serde::de::DeserializeOwned {{{handlers}{readers}\n}}\n\n"
        ));
        let folds: String = events
            .folds
            .iter()
            .map(|(name, _)| {
                format!(
                    "        \"{}\" => state.{}(event.decode()?),\n",
                    events.type_name(name),
                    snake(name)
                )
            })
            .collect();
        self.rs.push_str(&format!(
            "pub fn apply<F: Fold>(state: &mut F, event: &str) -> Result<(), String> {{\n    let event = {RS_RUNTIME}::Event::parse(event)?;\n    match event.type_name.as_str() {{\n{folds}        other => Err(format!(\"this fold doesn't fold `{{other}}`\")),\n    }}\n}}\n\n"
        ));
        let (state, args) = if arms.is_empty() {
            ("_state", "_args")
        } else {
            ("state", "args")
        };
        self.rs.push_str(&format!(
            "pub fn query<F: Fold>({state}: &F, name: &str, {args}: &str) -> Result<String, String> {{\n    match name {{\n{arms}        other => Err(format!(\"this fold has no query `{{other}}`\")),\n    }}\n}}\n\n"
        ));
        Ok(())
    }

    fn emit_reactor(&mut self, events: &events::Events) {
        let handlers: Vec<(String, String, String, Option<String>)> = events
            .reacts
            .iter()
            .map(|heard| {
                (
                    snake(heard.method),
                    heard.rust.clone(),
                    heard.type_name.clone(),
                    None,
                )
            })
            .chain(events.requests.iter().map(|request| {
                (
                    snake(request.name),
                    pascal(request.name),
                    events.type_name(request.name),
                    Some(format!("{}Reply", pascal(request.name))),
                )
            }))
            .collect();
        if handlers.is_empty() {
            return;
        }
        let methods: String = handlers
            .iter()
            .map(|(method, payload, _, reply)| {
                let returns = match reply {
                    Some(reply) => format!("{RS_RUNTIME}::Answer<{reply}>"),
                    None => "()".to_owned(),
                };
                format!(
                    "\n    fn {method}(&mut self, event: {RS_RUNTIME}::Event<{payload}>) -> Result<{returns}, String>;"
                )
            })
            .collect();
        self.rs
            .push_str(&format!("pub trait Reactor {{{methods}\n}}\n\n"));
        let arms: String = handlers
            .iter()
            .map(|(method, _, type_name, reply)| {
                let answered = if reply.is_some() {
                    "?.encode().map(Some)"
                } else {
                    ".map(|()| None)"
                };
                format!("        \"{type_name}\" => reactor.{method}(event.decode()?){answered},\n")
            })
            .collect();
        self.rs.push_str(&format!(
            "pub fn react<R: Reactor>(reactor: &mut R, event: &str) -> Result<Option<{RS_RUNTIME}::Answer<String>>, String> {{\n    let event = {RS_RUNTIME}::Event::parse(event)?;\n    match event.type_name.as_str() {{\n{arms}        other => Err(format!(\"this reactor doesn't react to `{{other}}`\")),\n    }}\n}}\n\n"
        ));
    }

    fn emit(&mut self, id: TypeId) -> anyhow::Result<()> {
        if !self.emitted.insert(id) {
            return Ok(());
        }
        let def = &self.resolve.types[id];
        let wit_name = def.name.clone().context("only named types are emitted")?;
        if !self.owned_here(id) {
            return self.import_from_its_package(id, &wit_name);
        }
        let mut deps = Vec::new();
        self.kind_dependencies(id, &mut deps);
        for dep in deps {
            self.emit(dep)?;
        }
        if use_target(self.resolve, id)
            .is_some_and(|target| self.resolve.types[target].name == def.name)
        {
            return Ok(());
        }
        let name = pascal(&wit_name);
        self.claim(&name, &wit_name, interface_name(self.resolve, id))?;
        let (ts, rs) = match &def.kind {
            TypeDefKind::Record(record) => {
                let fields: Vec<(&str, Type)> = record
                    .fields
                    .iter()
                    .map(|f| (f.name.as_str(), f.ty))
                    .collect();
                self.record(&name, &fields, false)?
            }
            TypeDefKind::Variant(variant) => {
                self.serde_derives();
                let mut ts_cases = Vec::new();
                let mut rs_cases = Vec::new();
                for case in &variant.cases {
                    let tag = camel(&case.name);
                    let case_name = format!("{}{}", serde_rename(&case.name), pascal(&case.name));
                    match case.ty {
                        None => {
                            ts_cases.push(format!("  Schema.TaggedStruct(\"{tag}\", {{}}),"));
                            let marked = if marks_default(&case.docs) {
                                "#[default]\n    "
                            } else {
                                ""
                            };
                            rs_cases.push(format!("    {marked}{case_name},"));
                        }
                        Some(ty) => match record_payload(self.resolve, ty) {
                            Some((payload, _)) => {
                                let record = self
                                    .named(payload)
                                    .context("record payloads must be named")?;
                                ts_cases.push(format!(
                                    "  Schema.TaggedStruct(\"{tag}\", {record}.fields),"
                                ));
                                rs_cases.push(format!("    {case_name}({record}),"));
                            }
                            None => {
                                ts_cases.push(format!(
                                    "  Schema.TaggedStruct(\"{tag}\", {{ value: {} }}),",
                                    self.ts_type(ty)?
                                ));
                                rs_cases.push(format!(
                                    "    {case_name} {{ value: {} }},",
                                    self.rs_type(ty)?
                                ));
                            }
                        },
                    }
                }
                let default_impl = variant
                    .cases
                    .iter()
                    .find(|case| marks_default(&case.docs))
                    .filter(|case| case.ty.is_some_and(|ty| can_default(self.resolve, ty)))
                    .map(|case| {
                        let case_name = pascal(&case.name);
                        let value = match case.ty {
                            None => unreachable!(),
                            Some(ty) if record_payload(self.resolve, ty).is_some() => {
                                format!("{name}::{case_name}(Default::default())")
                            }
                            Some(_) => {
                                format!("{name}::{case_name} {{ value: Default::default() }}")
                            }
                        };
                        format!(
                            "\n\nimpl Default for {name} {{\n    fn default() -> Self {{\n        {value}\n    }}\n}}"
                        )
                    })
                    .unwrap_or_default();
                let default = if variant
                    .cases
                    .iter()
                    .any(|case| case.ty.is_none() && marks_default(&case.docs))
                {
                    ", Default"
                } else {
                    ""
                };
                (
                    format!("Schema.Union([\n{}\n])", ts_cases.join("\n")),
                    format!(
                        "#[derive(Clone, Debug{default}, PartialEq, Serialize, Deserialize)]\n#[serde(tag = \"_tag\", rename_all = \"camelCase\")]\npub enum {name} {{\n{}\n}}{default_impl}",
                        rs_cases.join("\n")
                    ),
                )
            }
            TypeDefKind::Enum(e) => {
                self.serde_derives();
                let default = if e.cases.iter().any(|c| marks_default(&c.docs)) {
                    ", Default"
                } else {
                    ""
                };
                (
                    format!(
                        "Schema.Literals([{}])",
                        e.cases
                            .iter()
                            .map(|c| format!("\"{}\"", camel(&c.name)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    format!(
                        "#[derive(Clone, Copy, Debug{default}, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(rename_all = \"camelCase\")]\npub enum {name} {{\n{}\n}}",
                        e.cases
                            .iter()
                            .map(|c| {
                                let marked = if marks_default(&c.docs) {
                                    "#[default]\n    "
                                } else {
                                    ""
                                };
                                format!("    {marked}{}{},", serde_rename(&c.name), pascal(&c.name))
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                )
            }
            TypeDefKind::Flags(flags) => {
                self.serde_derives();
                let bool_schema = self.ts_runtime("WitBool");
                (
                    format!(
                        "Schema.Struct({{\n{}\n}})",
                        flags
                            .flags
                            .iter()
                            .map(|f| format!("  {}: {bool_schema},", camel(&f.name)))
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                    format!(
                        "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(rename_all = \"camelCase\")]\npub struct {name} {{\n{}\n}}",
                        flags
                            .flags
                            .iter()
                            .map(|f| {
                                format!(
                                    "    {}pub {}: bool,",
                                    serde_rename(&f.name),
                                    snake(&f.name)
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                )
            }
            TypeDefKind::Type(target) => {
                let ts = self.ts_type(*target)?;
                let ts = if matches!(target, Type::Id(_)) {
                    ts
                } else {
                    format!("{ts}.pipe(Schema.brand(\"{name}\"))")
                };
                (ts, format!("pub type {name} = {};", self.rs_type(*target)?))
            }
            TypeDefKind::Option(_)
            | TypeDefKind::List(_)
            | TypeDefKind::Tuple(_)
            | TypeDefKind::Result(_) => (
                self.ts_inline(id)?,
                format!("pub type {name} = {};", self.rs_inline(id)?),
            ),
            other => bail!(
                "`{wit_name}`: {} has no JSON encoding yet",
                kind_name(other)
            ),
        };
        self.push(&name, ts, rs);
        Ok(())
    }

    fn ts_type(&self, ty: Type) -> anyhow::Result<String> {
        Ok(match ty {
            Type::Bool => self.ts_runtime("WitBool"),
            Type::U8 => self.ts_runtime("U8"),
            Type::U16 => self.ts_runtime("U16"),
            Type::U32 => self.ts_runtime("U32"),
            Type::U64 => self.ts_runtime("U64"),
            Type::S8 => self.ts_runtime("S8"),
            Type::S16 => self.ts_runtime("S16"),
            Type::S32 => self.ts_runtime("S32"),
            Type::S64 => self.ts_runtime("S64"),
            Type::F32 => self.ts_runtime("F32"),
            Type::F64 => self.ts_runtime("F64"),
            Type::Char => self.ts_runtime("Char"),
            Type::String => self.ts_runtime("WitString"),
            Type::ErrorContext => bail!("error-context has no JSON encoding"),
            Type::Id(id) => match self.named(id) {
                Some(name) => name,
                None => self.ts_inline(id)?,
            },
        })
    }

    fn ts_field(&self, ty: Type) -> anyhow::Result<String> {
        match resolve_alias(self.resolve, ty) {
            Type::Id(id) => match &self.resolve.types[id].kind {
                TypeDefKind::Option(inner) if !is_option(self.resolve, *inner) => Ok(format!(
                    "{}({})",
                    self.ts_runtime("OptionalField"),
                    self.ts_type(*inner)?
                )),
                _ => self.ts_type(ty),
            },
            _ => self.ts_type(ty),
        }
    }

    fn ts_inline(&self, id: TypeId) -> anyhow::Result<String> {
        Ok(match &self.resolve.types[id].kind {
            TypeDefKind::Option(inner) if is_option(self.resolve, *inner) => bail!(NESTED_OPTION),
            TypeDefKind::Option(inner) => format!("Schema.NullOr({})", self.ts_type(*inner)?),
            TypeDefKind::List(inner) if is_byte(self.resolve, *inner) => self.ts_runtime("Bytes"),
            TypeDefKind::List(inner) => format!("Schema.Array({})", self.ts_type(*inner)?),
            TypeDefKind::Tuple(t) => format!(
                "Schema.Tuple([{}])",
                t.types
                    .iter()
                    .map(|t| self.ts_type(*t))
                    .collect::<anyhow::Result<Vec<_>>>()?
                    .join(", ")
            ),
            TypeDefKind::Result(r) => {
                let arm = |t: Option<Type>| {
                    t.map(|t| self.ts_type(t))
                        .unwrap_or_else(|| Ok("Schema.Null".into()))
                };
                format!(
                    "Schema.Union([Schema.TaggedStruct(\"ok\", {{ value: {} }}), Schema.TaggedStruct(\"err\", {{ value: {} }})])",
                    arm(r.ok)?,
                    arm(r.err)?
                )
            }
            TypeDefKind::Type(t) => self.ts_type(*t)?,
            other => bail!("anonymous {} has no JSON encoding", kind_name(other)),
        })
    }

    fn rs_type(&self, ty: Type) -> anyhow::Result<String> {
        Ok(match ty {
            Type::Bool => "bool".into(),
            Type::U8 => "u8".into(),
            Type::U16 => "u16".into(),
            Type::U32 => "u32".into(),
            Type::U64 => self.rs_runtime("U64"),
            Type::S8 => "i8".into(),
            Type::S16 => "i16".into(),
            Type::S32 => "i32".into(),
            Type::S64 => self.rs_runtime("S64"),
            Type::F32 => self.rs_runtime("F32"),
            Type::F64 => self.rs_runtime("F64"),
            Type::Char => "char".into(),
            Type::String => "String".into(),
            Type::ErrorContext => bail!("error-context has no JSON encoding"),
            Type::Id(id) => match self.named(id) {
                Some(name) => name,
                None => self.rs_inline(id)?,
            },
        })
    }

    fn rs_inline(&self, id: TypeId) -> anyhow::Result<String> {
        Ok(match &self.resolve.types[id].kind {
            TypeDefKind::Option(inner) => format!("Option<{}>", self.rs_type(*inner)?),
            TypeDefKind::List(inner) if is_byte(self.resolve, *inner) => self.rs_runtime("Bytes"),
            TypeDefKind::List(inner) => format!("Vec<{}>", self.rs_type(*inner)?),
            TypeDefKind::Tuple(t) => format!(
                "({},)",
                t.types
                    .iter()
                    .map(|t| self.rs_type(*t))
                    .collect::<anyhow::Result<Vec<_>>>()?
                    .join(", ")
            ),
            TypeDefKind::Result(r) => {
                let arm = |t: Option<Type>| {
                    t.map(|t| self.rs_type(t))
                        .unwrap_or_else(|| Ok("()".into()))
                };
                let ok = arm(r.ok)?;
                let err = arm(r.err)?;
                format!("{}<{ok}, {err}>", self.rs_runtime("WitResult"))
            }
            TypeDefKind::Type(t) => self.rs_type(*t)?,
            other => bail!("anonymous {} has no JSON encoding", kind_name(other)),
        })
    }
}

fn kind_name(kind: &TypeDefKind) -> &'static str {
    match kind {
        TypeDefKind::Resource | TypeDefKind::Handle(_) => "resource",
        TypeDefKind::Future(_) => "future",
        TypeDefKind::Stream(_) => "stream",
        TypeDefKind::Map(..) => "map",
        TypeDefKind::FixedLengthList(..) => "fixed-length list",
        _ => "this type",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_reads_the_wit_of_yours_and_of_downloads_from_the_folders_it_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let wit = |folder: &str, package: &str| {
            let wit = dir.path().join(folder).join("wit");
            std::fs::create_dir_all(&wit).unwrap();
            std::fs::write(wit.join("own.wit"), format!("package {package}@0.1.0;")).unwrap();
            wit
        };
        let mine = wit("extensions/mine", "me:mine");
        let theirs = wit("installed/kim-queue", "kim:queue");
        let shared = |repo: &str| dir.path().join(repo).join("wit");
        let named = |told: &[(&str, &str)]| {
            let variable = |name: &str| {
                told.iter()
                    .find(|(each, _)| *each == name)
                    .map(|(_, folder)| dir.path().join(folder))
            };
            wit_dirs_named_by(variable, &dir.path().join("repo")).unwrap()
        };
        let extensions = ("MOZAIC_EXTENSIONS", "extensions");
        let installed = ("MOZAIC_INSTALLED", "installed");
        assert_eq!(named(&[]), [shared("repo")]);
        assert_eq!(named(&[extensions]), [mine.clone(), shared("repo")]);
        assert_eq!(
            named(&[extensions, installed, ("MOZAIC_SDK", "sdk")]),
            [mine, theirs.clone(), shared("sdk")]
        );
        wit("extensions/queue", "kim:queue");
        assert!(!named(&[extensions, installed]).contains(&theirs));
    }
}
