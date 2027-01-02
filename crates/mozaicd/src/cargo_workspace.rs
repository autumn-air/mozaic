use std::path::Path;

use anyhow::Context;
use toml::{Table, Value};

use crate::Paths;

const HEADER: &str = "# Mozaic writes this file when it starts and before it builds one of your extensions, so edits here don't last.\n\n";

pub fn write_extensions_workspace(paths: &Paths) -> anyhow::Result<()> {
    write_workspace_in(paths, &paths.your_extensions())
}

pub fn write_workspace_in(paths: &Paths, dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let sdk = read_table(&paths.sdk.join("Cargo.toml"))?;
    let members = members(dir)?;
    write_if_changed(
        &dir.join("Cargo.toml"),
        &manifest(&sdk, &paths.sdk, &members)?,
    )?;
    let cargo = dir.join(".cargo");
    std::fs::create_dir_all(&cargo).with_context(|| format!("creating {}", cargo.display()))?;
    write_if_changed(&cargo.join("config.toml"), &config(paths)?)?;
    let lock = dir.join("Cargo.lock");
    let seed = paths.sdk.join("Cargo.lock");
    if !lock.exists() && seed.is_file() {
        std::fs::copy(&seed, &lock).with_context(|| format!("seeding {}", lock.display()))?;
    }
    Ok(())
}

pub fn has_extension_sources(paths: &Paths) -> bool {
    members(&paths.your_extensions()).is_ok_and(|members| !members.is_empty())
}

fn members(dir: &Path) -> anyhow::Result<Vec<String>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut members: Vec<String> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    members.sort();
    Ok(members)
}

fn manifest(sdk: &Table, root: &Path, members: &[String]) -> anyhow::Result<String> {
    let workspace = sdk
        .get("workspace")
        .and_then(Value::as_table)
        .context("Mozaic's Cargo.toml has no [workspace]")?;
    let mut dependencies = workspace
        .get("dependencies")
        .and_then(Value::as_table)
        .cloned()
        .unwrap_or_default();
    for (_, dependency) in dependencies.iter_mut() {
        if let Some(path) = dependency
            .as_table_mut()
            .and_then(|dependency| dependency.get_mut("path"))
            && let Some(relative) = path.as_str()
        {
            *path = Value::String(root.join(relative).display().to_string());
        }
    }
    let mut ours = Table::new();
    if let Some(resolver) = workspace.get("resolver") {
        ours.insert("resolver".into(), resolver.clone());
    }
    ours.insert(
        "members".into(),
        Value::Array(members.iter().cloned().map(Value::String).collect()),
    );
    if let Some(package) = workspace.get("package") {
        ours.insert("package".into(), package.clone());
    }
    ours.insert("dependencies".into(), Value::Table(dependencies));
    let mut out = Table::new();
    out.insert("workspace".into(), Value::Table(ours));
    if let Some(fold) = sdk.get("profile").and_then(|profile| profile.get("fold")) {
        let mut profile = Table::new();
        profile.insert("fold".into(), fold.clone());
        out.insert("profile".into(), Value::Table(profile));
    }
    Ok(format!("{HEADER}{}", toml::to_string(&out)?))
}

fn config(paths: &Paths) -> anyhow::Result<String> {
    let mut build = Table::new();
    build.insert(
        "target-dir".into(),
        Value::String(paths.cache.join("build").display().to_string()),
    );
    let mut env = Table::new();
    env.insert(
        "MOZAIC_SDK".into(),
        Value::String(paths.sdk.display().to_string()),
    );
    env.insert(
        "MOZAIC_EXTENSIONS".into(),
        Value::String(paths.your_extensions().display().to_string()),
    );
    env.insert(
        "MOZAIC_INSTALLED".into(),
        Value::String(paths.installed().display().to_string()),
    );
    let mut out = Table::new();
    out.insert("build".into(), Value::Table(build));
    out.insert("env".into(), Value::Table(env));
    Ok(format!("{HEADER}{}", toml::to_string(&out)?))
}

fn read_table(path: &Path) -> anyhow::Result<Table> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("reading {}", path.display()))
}

fn write_if_changed(path: &Path, contents: &str) -> anyhow::Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|current| current == contents) {
        return Ok(());
    }
    std::fs::write(path, contents).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    #[test]
    fn your_extensions_folder_becomes_a_workspace_on_mozaics_own_crates() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), &repo());
        let yours = paths.your_extensions();
        std::fs::create_dir_all(yours.join("mine/src")).unwrap();
        std::fs::write(
            yours.join("mine/Cargo.toml"),
            "[package]\nname = \"mine\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(yours.join("no-source")).unwrap();
        std::os::unix::fs::symlink(repo().join("extensions/git"), yours.join("linked")).unwrap();

        write_extensions_workspace(&paths).unwrap();

        let manifest = read_table(&yours.join("Cargo.toml")).unwrap();
        let workspace = manifest["workspace"].as_table().unwrap();
        assert_eq!(workspace["members"], Value::Array(vec!["mine".into()]));
        assert_eq!(
            workspace["dependencies"]["mozaic-reactor"]["path"].as_str(),
            Some(
                repo()
                    .join("crates/mozaic-reactor")
                    .display()
                    .to_string()
                    .as_str()
            )
        );
        let sdk = read_table(&repo().join("Cargo.toml")).unwrap();
        assert_eq!(
            workspace["dependencies"]["serde"],
            sdk["workspace"]["dependencies"]["serde"]
        );
        assert_eq!(manifest["profile"]["fold"]["opt-level"].as_str(), Some("s"));
        let config = read_table(&yours.join(".cargo/config.toml")).unwrap();
        assert_eq!(
            config["env"]["MOZAIC_EXTENSIONS"].as_str(),
            Some(yours.display().to_string().as_str())
        );
        assert_eq!(
            config["env"]["MOZAIC_INSTALLED"].as_str(),
            Some(paths.installed().display().to_string().as_str())
        );
        assert!(yours.join("Cargo.lock").is_file());
    }

    #[test]
    fn a_folder_without_extension_sources_gets_no_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path(), &repo());
        assert!(!has_extension_sources(&paths));
        std::fs::create_dir_all(paths.your_extensions().join("mine")).unwrap();
        std::fs::write(paths.your_extensions().join("mine/Cargo.toml"), "").unwrap();
        assert!(has_extension_sources(&paths));
    }
}
