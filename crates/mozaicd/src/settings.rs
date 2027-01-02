use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, bail};
use mozaic_host::{Budgets, Origin, Origins};
use mozaic_window::DescribedSettings;
use serde::{Deserialize, Deserializer};
use toml_edit::{DocumentMut, InlineTable, Item, Table, TableLike};

const TYPED_TABLES: [&str; 3] = ["section", "tool", "preset"];
const FOLDS: &str = "folds";
const FILE_TEXT: &str = "file-text";
pub const OWN: &str = "mozaic";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Settings {
    pub terminal: TerminalSettings,
    pub retention: RetentionSettings,
    pub folds: BTreeMap<String, Budget>,
    pub shortcuts: BTreeMap<String, String>,
    pub extensions: BTreeMap<String, toml::Table>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct TerminalSettings {
    pub keep_prompt_eol_mark: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct RetentionSettings {
    pub block_output: Kept,
    #[serde(flatten, deserialize_with = "kinds_with_limits")]
    pub kinds: BTreeMap<String, Limits>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Limits {
    pub max_age: Option<Age>,
    pub max_size: Option<Size>,
}

impl Limits {
    pub fn declared(table: &serde_json::Value) -> anyhow::Result<Self> {
        let limit = |kebab: &str, camel: &str| {
            let found = table.get(kebab).or_else(|| table.get(camel));
            found.filter(|value| !value.is_null()).cloned()
        };
        let mut limits = serde_json::Map::new();
        for (kebab, camel) in [("max-age", "maxAge"), ("max-size", "maxSize")] {
            if let Some(value) = limit(kebab, camel) {
                limits.insert(kebab.to_owned(), value);
            }
        }
        Ok(serde_json::from_value(limits.into())?)
    }
}

fn kinds_with_limits<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, Limits>, D::Error> {
    let kinds = BTreeMap::<String, Limits>::deserialize(deserializer)?;
    match kinds
        .keys()
        .find(|kind| !kind.contains('/') && *kind != FILE_TEXT)
    {
        Some(kind) => Err(serde::de::Error::custom(format!(
            "unknown field `{kind}`, expected `block-output`, `file-text`, or a kind named `<package>/<kind>`"
        ))),
        None => Ok(kinds),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Kept {
    pub max_age: Age,
    pub max_size: Size,
}

impl Default for Kept {
    fn default() -> Self {
        Kept {
            max_age: Age(Duration::from_secs(30 * 24 * 60 * 60)),
            max_size: Size(2 << 30),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Budget {
    pub call_fuel: Option<u64>,
    pub snapshot_fuel: Option<u64>,
    pub memory: Option<Size>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Manifest {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub budgets: Budget,
    #[serde(default)]
    pub settings: toml::Table,
    #[serde(default, rename = "section")]
    pub sections: Vec<Section>,
    #[serde(default, rename = "tool")]
    pub tools: Vec<Tool>,
    #[serde(default, rename = "preset")]
    pub presets: Vec<ShippedPreset>,
    #[serde(default)]
    pub not_tools: Vec<String>,
    #[serde(default)]
    pub uses: BTreeMap<String, String>,
    #[serde(skip)]
    pub tables: BTreeMap<String, Vec<toml::Table>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ShippedPreset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub settings: toml::Table,
}

#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct YourPreset {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub settings: toml::Table,
}

impl Manifest {
    pub fn tables(&self, kind: &str) -> &[toml::Table] {
        self.tables.get(kind).map_or(&[], Vec::as_slice)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Tool {
    pub function: String,
    #[serde(default)]
    pub stream: Option<String>,
    #[serde(default)]
    pub reads: bool,
    #[serde(default)]
    pub untrusted: bool,
    #[serde(default)]
    pub private: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Section {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub query: String,
    #[serde(default)]
    pub stream: Option<String>,
    #[serde(default)]
    pub opens: Opens,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub rail: Option<RailSide>,
    #[serde(default)]
    pub here: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Opens {
    #[default]
    Sidebar,
    Dialog,
    Panel,
    Popover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RailSide {
    Left,
    Top,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Age(pub Duration);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size(pub u64);

impl<'de> Deserialize<'de> for Age {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let (count, unit) = split(&text).map_err(serde::de::Error::custom)?;
        let seconds = match unit {
            "s" => 1,
            "m" => 60,
            "h" => 60 * 60,
            "d" => 24 * 60 * 60,
            _ => {
                return Err(serde::de::Error::custom(format!(
                    "`{text}` needs a unit: s, m, h, or d"
                )));
            }
        };
        Ok(Age(Duration::from_secs(count.saturating_mul(seconds))))
    }
}

impl<'de> Deserialize<'de> for Size {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let (count, unit) = split(&text).map_err(serde::de::Error::custom)?;
        let bytes: u64 = match unit {
            "B" => 1,
            "KB" => 1 << 10,
            "MB" => 1 << 20,
            "GB" => 1 << 30,
            _ => {
                return Err(serde::de::Error::custom(format!(
                    "`{text}` needs a unit: B, KB, MB, or GB"
                )));
            }
        };
        Ok(Size(count.saturating_mul(bytes)))
    }
}

fn split(text: &str) -> anyhow::Result<(u64, &str)> {
    let at = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    if at == 0 {
        bail!("`{text}` should start with a number");
    }
    Ok((text[..at].parse()?, &text[at..]))
}

impl Settings {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text, path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn parse(text: &str, path: &Path) -> anyhow::Result<Self> {
        toml::from_str(text).with_context(|| format!("reading {}", path.display()))
    }

    pub fn kept(&self, kind: &str, declared: Limits) -> Kept {
        let own = self.retention.kinds.get(kind).copied().unwrap_or_default();
        let fallback = self.retention.block_output;
        Kept {
            max_age: own.max_age.or(declared.max_age).unwrap_or(fallback.max_age),
            max_size: own
                .max_size
                .or(declared.max_size)
                .unwrap_or(fallback.max_size),
        }
    }

    pub fn budget(&self, extension: &str) -> Budget {
        self.folds.get(extension).cloned().unwrap_or_default()
    }

    pub fn extension(&self, extension: &str) -> toml::Table {
        self.extensions.get(extension).cloned().unwrap_or_default()
    }
}

impl Manifest {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("reading {}", path.display()))
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut read: toml::Table = toml::from_str(text)?;
        let kinds: Vec<String> = read
            .iter()
            .filter(|(key, value)| !TYPED_TABLES.contains(&key.as_str()) && tables_of(value))
            .map(|(key, _)| key.clone())
            .collect();
        let mut tables = BTreeMap::new();
        for kind in kinds {
            let Some(toml::Value::Array(rows)) = read.remove(&kind) else {
                continue;
            };
            let rows = rows
                .into_iter()
                .filter_map(|row| match row {
                    toml::Value::Table(row) => Some(row),
                    _ => None,
                })
                .collect();
            tables.insert(kind, rows);
        }
        let mut manifest: Manifest = toml::Value::Table(read).try_into()?;
        manifest.tables = tables;
        Ok(manifest)
    }
}

fn tables_of(value: &toml::Value) -> bool {
    value
        .as_array()
        .is_some_and(|rows| !rows.is_empty() && rows.iter().all(toml::Value::is_table))
}

pub fn layered(declared: &Budget, setting: &Budget) -> Budgets {
    let default = Budgets::default();
    let (call_fuel, call_origin) = pick(setting.call_fuel, declared.call_fuel, default.call_fuel);
    let (snapshot_fuel, snapshot_origin) = pick(
        setting.snapshot_fuel,
        declared.snapshot_fuel,
        default.snapshot_fuel,
    );
    let (memory, memory_origin) = pick(
        setting.memory.map(|size| size.0),
        declared.memory.map(|size| size.0),
        default.memory as u64,
    );
    Budgets {
        call_fuel,
        snapshot_fuel,
        memory: usize::try_from(memory).unwrap_or(usize::MAX),
        origins: Origins {
            call_fuel: call_origin,
            snapshot_fuel: snapshot_origin,
            memory: memory_origin,
        },
    }
}

pub fn layered_settings(declared: &toml::Table, yours: &toml::Table) -> toml::Table {
    let mut layered = declared.clone();
    for (key, value) in yours {
        let value = match (layered.get(key), value) {
            (Some(toml::Value::Table(declared)), toml::Value::Table(yours)) => {
                toml::Value::Table(layered_settings(declared, yours))
            }
            _ => value.clone(),
        };
        layered.insert(key.clone(), value);
    }
    layered
}

pub fn with_setting(
    text: &str,
    id: &str,
    key: &[String],
    value: &serde_json::Value,
) -> anyhow::Result<String> {
    let within = ["extensions".to_owned(), id.to_owned()];
    with_value(text, &[&within[..], key].concat(), value)
}

pub fn with_own_setting(
    text: &str,
    path: &Path,
    key: &[String],
    value: &serde_json::Value,
) -> anyhow::Result<String> {
    if key.first().is_some_and(|first| first == FOLDS) {
        bail!("fold budgets change in settings.toml itself, under [folds]");
    }
    let named: Vec<String> = key.iter().map(|part| kebab(part)).collect();
    let edited = with_value(text, &named, value)?;
    Settings::parse(&edited, path)?;
    Ok(edited)
}

pub fn renamed_tables(text: &str, renames: &[(String, String)]) -> anyhow::Result<Option<String>> {
    let mut document: DocumentMut = text.parse()?;
    let mut changed = false;
    for name in ["extensions", FOLDS] {
        let Some(table) = document.get_mut(name).and_then(Item::as_table_like_mut) else {
            continue;
        };
        for (former, package) in renames {
            if table.contains_key(package) {
                continue;
            }
            if let Some(moved) = table.remove(former) {
                table.insert(package, moved);
                changed = true;
            }
        }
    }
    Ok(changed.then(|| document.to_string()))
}

fn with_value(text: &str, key: &[String], value: &serde_json::Value) -> anyhow::Result<String> {
    let (last, tables) = key.split_last().context("no setting was named")?;
    let mut document: DocumentMut = text.parse()?;
    let mut table: &mut dyn TableLike = document.as_table_mut();
    for name in tables {
        table = child(table, name)?;
    }
    if value.is_null() {
        table.remove(last);
        return Ok(document.to_string());
    }
    let mut written = toml_value(value)?;
    match table.get_mut(last) {
        Some(item) => {
            if let Some(old) = item.as_value() {
                *written.decor_mut() = old.decor().clone();
            }
            *item = Item::Value(written);
        }
        None => drop(table.insert(last, Item::Value(written))),
    }
    Ok(document.to_string())
}

fn kebab(key: &str) -> String {
    key.chars()
        .flat_map(|c| {
            let dash = c.is_ascii_uppercase().then_some('-');
            dash.into_iter()
                .chain(std::iter::once(c.to_ascii_lowercase()))
        })
        .collect()
}

fn age_text(age: Age) -> String {
    let seconds = age.0.as_secs();
    let unit = [(24 * 60 * 60, "d"), (60 * 60, "h"), (60, "m")]
        .into_iter()
        .find(|(each, _)| seconds.is_multiple_of(*each));
    match unit {
        Some((each, unit)) => format!("{}{unit}", seconds / each),
        None => format!("{seconds}s"),
    }
}

fn size_text(size: Size) -> String {
    let unit = [(1 << 30, "GB"), (1 << 20, "MB"), (1 << 10, "KB")]
        .into_iter()
        .find(|(each, _)| size.0.is_multiple_of(*each));
    match unit {
        Some((each, unit)) => format!("{}{unit}", size.0 / each),
        None => format!("{}B", size.0),
    }
}

fn budget_values(budget: &Budget) -> serde_json::Value {
    let mut values = serde_json::Map::new();
    if let Some(fuel) = budget.call_fuel {
        values.insert("call-fuel".to_owned(), fuel.into());
    }
    if let Some(fuel) = budget.snapshot_fuel {
        values.insert("snapshot-fuel".to_owned(), fuel.into());
    }
    if let Some(memory) = budget.memory {
        values.insert("memory".to_owned(), size_text(memory).into());
    }
    values.into()
}

pub fn own_values(settings: &Settings) -> serde_json::Value {
    let kept = settings.retention.block_output;
    let budgets: serde_json::Map<String, serde_json::Value> = settings
        .folds
        .iter()
        .map(|(id, budget)| (id.clone(), budget_values(budget)))
        .collect();
    serde_json::json!({
        "terminal": {"keepPromptEolMark": settings.terminal.keep_prompt_eol_mark},
        "retention": {"blockOutput": {"maxAge": age_text(kept.max_age), "maxSize": size_text(kept.max_size)}},
        FOLDS: budgets,
        "shortcuts": settings.shortcuts,
    })
}

fn own_shape() -> serde_json::Value {
    let field = |key: &str, shape: serde_json::Value| serde_json::json!({"key": key, "name": kebab(key), "shape": shape});
    let group = |doc: &str, fields: Vec<serde_json::Value>| serde_json::json!({"kind": "group", "doc": doc, "fields": fields});
    let text = |doc: &str| serde_json::json!({"kind": "text", "doc": doc});
    group(
        "Mozaic itself: its terminals' prompt, how long what commands printed is kept, and each extension's budget.",
        vec![
            field(
                "terminal",
                group(
                    "Every terminal's shell.",
                    vec![field(
                        "keepPromptEolMark",
                        serde_json::json!({"kind": "switch", "doc": "Show zsh's % mark after output that doesn't end in a new line. Mozaic hides it unless this is on."}),
                    )],
                ),
            ),
            field(
                "retention",
                group(
                    "What Mozaic keeps.",
                    vec![field(
                        "blockOutput",
                        group(
                            "What each command printed, counted from when it was last opened.",
                            vec![
                                field(
                                    "maxAge",
                                    text("How long to keep it, like 30d, 12h, or 90m."),
                                ),
                                field(
                                    "maxSize",
                                    text(
                                        "How much to keep in all, like 2GB or 500MB; the least recently opened goes first.",
                                    ),
                                ),
                            ],
                        ),
                    )],
                ),
            ),
            serde_json::json!({
                "key": FOLDS,
                "name": "extension-budgets",
                "shape": {"kind": "other", "doc": "How much work and memory an extension may use, by its id, where you've set one; otherwise its mozaic.toml decides. Change these in settings.toml."},
            }),
        ],
    )
}

pub fn own_described() -> DescribedSettings {
    DescribedSettings {
        pkg: OWN.to_owned(),
        shape: own_shape().to_string(),
        defaults: own_values(&Settings::default()).to_string(),
    }
}

fn child<'a>(table: &'a mut dyn TableLike, name: &str) -> anyhow::Result<&'a mut dyn TableLike> {
    if !table.contains_key(name) {
        let mut created = Table::new();
        created.set_implicit(true);
        table.insert(name, Item::Table(created));
    }
    table
        .get_mut(name)
        .and_then(Item::as_table_like_mut)
        .with_context(|| format!("`{name}` isn't a table"))
}

fn toml_value(json: &serde_json::Value) -> anyhow::Result<toml_edit::Value> {
    use serde_json::Value as Json;
    Ok(match json {
        Json::Bool(flag) => (*flag).into(),
        Json::Number(number) => match number.as_i64() {
            Some(whole) => whole.into(),
            None => number
                .as_f64()
                .with_context(|| format!("TOML can't hold {number}"))?
                .into(),
        },
        Json::String(text) => text.as_str().into(),
        Json::Array(items) => toml_edit::Value::Array(
            items
                .iter()
                .map(toml_value)
                .collect::<anyhow::Result<toml_edit::Array>>()?,
        ),
        Json::Object(fields) => toml_edit::Value::InlineTable(
            fields
                .iter()
                .map(|(name, value)| Ok((name.as_str(), toml_value(value)?)))
                .collect::<anyhow::Result<InlineTable>>()?,
        ),
        Json::Null => bail!("TOML has no null"),
    })
}

pub fn write(path: &Path, text: &str) -> anyhow::Result<()> {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let dir = target
        .parent()
        .with_context(|| format!("{} has no folder", target.display()))?;
    std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    if let Ok(kept) = std::fs::metadata(&target) {
        file.as_file().set_permissions(kept.permissions())?;
    }
    file.write_all(text.as_bytes())?;
    file.persist(&target)
        .with_context(|| format!("writing {}", target.display()))?;
    Ok(())
}

fn pick(setting: Option<u64>, declared: Option<u64>, default: u64) -> (u64, Origin) {
    match (setting, declared) {
        (Some(value), _) => (value, Origin::Setting),
        (None, Some(value)) => (value, Origin::Declared),
        (None, None) => (default, Origin::Default),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn parse(text: &str) -> anyhow::Result<Settings> {
        Ok(toml::from_str(text)?)
    }

    const TERMINAL: &str = "[extensions.\"mozaic:terminal\"]\n";

    #[test]
    fn mozaics_own_keys_read_in_their_units_with_budgets_as_they_stand() {
        let settings = parse("[retention.block-output]\nmax-age = \"12h\"\n\n[folds.\"mozaic:git\"]\nmemory = \"512MB\"\n").unwrap();
        assert_eq!(
            own_values(&settings),
            json!({
                "terminal": {"keepPromptEolMark": false},
                "retention": {"blockOutput": {"maxAge": "12h", "maxSize": "2GB"}},
                "folds": {"mozaic:git": {"memory": "512MB"}},
                "shortcuts": {},
            })
        );
        let described = own_described();
        assert_eq!(described.pkg, "mozaic");
        let shape: serde_json::Value = serde_json::from_str(&described.shape).unwrap();
        assert_eq!(
            shape["fields"][1]["shape"]["fields"][0]["name"],
            "block-output"
        );
        assert_eq!(shape["fields"][2]["name"], "extension-budgets");
        assert_eq!(shape["fields"][2]["shape"]["kind"], "other");
    }

    #[test]
    fn mozaics_own_keys_save_to_their_own_tables_and_only_when_they_fit() {
        let path = Path::new("settings.toml");
        let key = |parts: &[&str]| {
            parts
                .iter()
                .map(|part| (*part).to_owned())
                .collect::<Vec<_>>()
        };
        let kept = "# mine\n[terminal]\nkeep-prompt-eol-mark = false\n";
        let on = with_own_setting(
            kept,
            path,
            &key(&["terminal", "keepPromptEolMark"]),
            &json!(true),
        )
        .unwrap();
        assert_eq!(on, "# mine\n[terminal]\nkeep-prompt-eol-mark = true\n");
        let aged = with_own_setting(
            "",
            path,
            &key(&["retention", "blockOutput", "maxAge"]),
            &json!("7d"),
        )
        .unwrap();
        assert_eq!(
            parse(&aged).unwrap().retention.block_output.max_age.0,
            Duration::from_secs(7 * 24 * 60 * 60)
        );
        assert!(
            with_own_setting(
                "",
                path,
                &key(&["retention", "blockOutput", "maxAge"]),
                &json!("a week")
            )
            .is_err()
        );
        assert!(with_own_setting("", path, &key(&["folds", "mozaic:git"]), &json!({})).is_err());
        let keyed = with_own_setting(
            "",
            path,
            &key(&["shortcuts", "new-terminal"]),
            &json!("Alt+CmdOrCtrl+T"),
        )
        .unwrap();
        assert_eq!(keyed, "[shortcuts]\nnew-terminal = \"Alt+CmdOrCtrl+T\"\n");
        assert_eq!(
            own_values(&parse(&keyed).unwrap())["shortcuts"],
            json!({"new-terminal": "Alt+CmdOrCtrl+T"})
        );
    }

    fn saved(text: &str, key: &[&str], value: serde_json::Value) -> anyhow::Result<String> {
        let key: Vec<String> = key.iter().map(|name| (*name).to_owned()).collect();
        with_setting(text, "mozaic:terminal", &key, &value)
    }

    #[test]
    fn a_saved_setting_starts_its_extensions_table() {
        assert_eq!(
            saved("", &["new-panel"], json!("one-shared")).unwrap(),
            format!("{TERMINAL}new-panel = \"one-shared\"\n")
        );
        assert_eq!(
            saved("", &["limits", "turns"], json!(2)).unwrap(),
            "[extensions.\"mozaic:terminal\".limits]\nturns = 2\n"
        );
    }

    #[test]
    fn a_saved_setting_keeps_your_comments_and_order() {
        let text = format!(
            "# mine\n[terminal]\nkeep-prompt-eol-mark = true\n\n{TERMINAL}# how new terminals start\nnew-panel = \"always-new\" # for now\nother = 1\n"
        );
        assert_eq!(
            saved(&text, &["new-panel"], json!("one-shared")).unwrap(),
            text.replace("\"always-new\"", "\"one-shared\"")
        );
        let inline = "extensions = { \"mozaic:terminal\" = { new-panel = \"always-new\" } }\n";
        assert_eq!(
            saved(inline, &["new-panel"], json!("one-shared")).unwrap(),
            inline.replace("\"always-new\"", "\"one-shared\"")
        );
    }

    #[test]
    fn a_saved_setting_with_no_value_is_taken_out() {
        let text = format!("{TERMINAL}new-panel = \"one-shared\"\n");
        assert_eq!(
            saved(&text, &["new-panel"], serde_json::Value::Null).unwrap(),
            TERMINAL
        );
    }

    #[test]
    fn a_setting_is_never_saved_inside_a_value() {
        let text = format!("{TERMINAL}new-panel = \"one-shared\"\n");
        assert_eq!(
            saved(&text, &["new-panel", "x"], json!(1))
                .unwrap_err()
                .to_string(),
            "`new-panel` isn't a table"
        );
    }

    #[test]
    fn writing_settings_keeps_a_link_into_your_dotfiles() {
        let dir = tempfile::tempdir().unwrap();
        let dotfiles = dir.path().join("dotfiles.toml");
        std::fs::write(&dotfiles, "old").unwrap();
        let config = dir.path().join("config");
        std::fs::create_dir(&config).unwrap();
        let link = config.join("settings.toml");
        std::os::unix::fs::symlink(&dotfiles, &link).unwrap();
        write(&link, "new").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&dotfiles).unwrap(), "new");
        let fresh = dir.path().join("fresh/settings.toml");
        write(&fresh, "made").unwrap();
        assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "made");
    }

    #[test]
    fn a_missing_file_is_the_defaults() {
        let settings = Settings::load(Path::new("/nonexistent/settings.toml")).unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(
            settings.retention.block_output.max_age.0,
            Duration::from_secs(30 * 24 * 60 * 60)
        );
        assert_eq!(settings.retention.block_output.max_size.0, 2 << 30);
    }

    #[test]
    fn your_extension_settings_layer_over_its_defaults_table_by_table() {
        let declared: toml::Table =
            toml::from_str("when-shell-moves = \"note\"\n[limits]\nturns = 5\nfiles = 9\n")
                .unwrap();
        let settings = parse("[extensions.\"mozaic:agent\"]\nlimits = { turns = 2 }\n").unwrap();
        let layered = layered_settings(&declared, &settings.extension("mozaic:agent"));
        assert_eq!(
            layered,
            toml::from_str::<toml::Table>(
                "when-shell-moves = \"note\"\n[limits]\nturns = 2\nfiles = 9\n"
            )
            .unwrap()
        );
        assert!(settings.extension("mozaic:git").is_empty());
    }

    #[test]
    fn ages_and_sizes_read_with_their_units() {
        let settings = parse(
            "[retention.block-output]\nmax-age = \"7d\"\nmax-size = \"512MB\"\n\n[folds.\"mozaic:git\"]\ncall-fuel = 200_000_000\nmemory = \"1GB\"\n",
        )
        .unwrap();
        assert_eq!(
            settings.retention.block_output.max_age.0,
            Duration::from_secs(7 * 24 * 60 * 60)
        );
        assert_eq!(settings.retention.block_output.max_size.0, 512 << 20);
        let git = settings.budget("mozaic:git");
        assert_eq!(git.call_fuel, Some(200_000_000));
        assert_eq!(git.memory, Some(Size(1 << 30)));
    }

    #[test]
    fn a_kind_without_a_limit_of_its_own_keeps_what_block_output_keeps() {
        let settings =
            parse("[retention.block-output]\nmax-age = \"12h\"\nmax-size = \"1GB\"\n").unwrap();
        let kept = settings.kept("mozaic:agent/tool-output", Limits::default());
        assert_eq!(kept, settings.retention.block_output);
        assert_eq!(settings.kept("file-text", Limits::default()), kept);
        assert_eq!(
            Settings::default().kept("block-output", Limits::default()),
            Kept::default()
        );
    }

    #[test]
    fn a_kind_keeps_what_its_manifest_declares_and_the_rest_from_block_output() {
        let declared = Limits::declared(&json!({"kind": "tool-image", "max-age": "7d"})).unwrap();
        let settings = parse("[retention.block-output]\nmax-size = \"1GB\"\n").unwrap();
        assert_eq!(
            settings.kept("mozaic:agent/tool-image", declared),
            Kept {
                max_age: Age(Duration::from_secs(7 * 24 * 60 * 60)),
                max_size: Size(1 << 30),
            }
        );
        let as_the_daemon_hears_it =
            Limits::declared(&json!({"kind": "x", "maxAge": "7d", "maxSize": null})).unwrap();
        assert_eq!(as_the_daemon_hears_it.max_age, declared.max_age);
        assert_eq!(as_the_daemon_hears_it.max_size, None);
        assert!(Limits::declared(&json!({"kind": "x", "max-age": "soon"})).is_err());
        assert_eq!(
            Limits::declared(&json!({"kind": "x"})).unwrap(),
            Limits::default()
        );
    }

    #[test]
    fn your_settings_for_a_kind_win_over_its_manifest() {
        let declared =
            Limits::declared(&json!({"kind": "tool-image", "max-age": "7d", "max-size": "500MB"}))
                .unwrap();
        let settings = parse(
            "[retention.\"mozaic:agent/tool-image\"]\nmax-age = \"1d\"\n\n[retention.block-output]\nmax-age = \"90d\"\n",
        )
        .unwrap();
        let kept = settings.kept("mozaic:agent/tool-image", declared);
        assert_eq!(kept.max_age.0, Duration::from_secs(24 * 60 * 60));
        assert_eq!(kept.max_size.0, 500 << 20);
        assert_eq!(
            settings
                .kept("mozaic:agent/tool-output", Limits::default())
                .max_age
                .0,
            Duration::from_secs(90 * 24 * 60 * 60)
        );
    }

    #[test]
    fn a_typo_is_refused_instead_of_ignored() {
        assert!(parse("[retention.blok-output]\nmax-age = \"1d\"\n").is_err());
        assert!(parse("[retention.\"mozaic:agent/tool-image\"]\nmax-ag = \"1d\"\n").is_err());
        assert!(parse("[terminal]\nkeep-prompt-eol = true\n").is_err());
        assert!(parse("[retention.block-output]\nmax-age = \"30 days\"\n").is_err());
    }

    #[test]
    fn a_section_opens_in_the_sidebar_unless_its_manifest_says_a_dialog_or_a_panel() {
        let section = |opens: &str| {
            Manifest::parse(&format!(
                "id = \"me.x\"\n[[section]]\nid = \"s\"\ntitle = \"S\"\nquery = \"q\"\n{opens}"
            ))
            .map(|manifest| manifest.sections[0].opens)
        };
        assert_eq!(section("").unwrap(), Opens::Sidebar);
        assert_eq!(section("opens = \"dialog\"").unwrap(), Opens::Dialog);
        assert_eq!(section("opens = \"panel\"").unwrap(), Opens::Panel);
        assert!(section("opens = \"floating\"").is_err());
    }

    #[test]
    fn not_tools_is_a_list_of_names_even_when_its_empty() {
        let not_tools = |line: &str| {
            Manifest::parse(&format!("{line}\n[[command]]\nid = \"c\"\n"))
                .map(|manifest| (manifest.not_tools, manifest.tables.len()))
        };
        assert_eq!(
            not_tools("not-tools = [\"items\", \"chip\"]").unwrap(),
            (vec!["items".to_owned(), "chip".to_owned()], 1)
        );
        assert_eq!(not_tools("not-tools = []").unwrap(), (Vec::new(), 1));
        assert!(not_tools("not-tools = \"items\"").is_err());
    }

    #[test]
    fn a_range_of_versions_is_part_of_the_manifest_so_editing_one_is_a_change() {
        let uses = |range: &str| {
            Manifest::parse(&format!("[uses]\n\"mozaic:agent\" = \"{range}\"\n")).unwrap()
        };
        assert_eq!(uses(">=0.13").uses["mozaic:agent"], ">=0.13");
        assert_ne!(uses(">=0.13"), uses(">=0.14"));
        assert!(Manifest::parse("").unwrap().uses.is_empty());
    }

    #[test]
    fn a_tool_can_say_it_returns_untrusted_or_private_text_and_says_neither_by_default() {
        let labels = |lines: &str| {
            Manifest::parse(&format!("[[tool]]\nfunction = \"look\"\n{lines}"))
                .map(|manifest| (manifest.tools[0].untrusted, manifest.tools[0].private))
        };
        assert_eq!(labels("").unwrap(), (false, false));
        assert_eq!(labels("untrusted = true").unwrap(), (true, false));
        assert_eq!(labels("private = true").unwrap(), (false, true));
        assert_eq!(
            labels("untrusted = false\nprivate = false").unwrap(),
            (false, false)
        );
        assert!(labels("private = \"yes\"").is_err());
        assert!(labels("sends-out = true").is_err());
    }

    #[test]
    fn your_setting_beats_the_manifest_which_beats_the_default() {
        let declared = Budget {
            call_fuel: Some(5),
            snapshot_fuel: Some(6),
            memory: None,
        };
        let setting = Budget {
            call_fuel: Some(7),
            ..Budget::default()
        };
        let budgets = layered(&declared, &setting);
        assert_eq!(
            (budgets.call_fuel, budgets.origins.call_fuel),
            (7, Origin::Setting)
        );
        assert_eq!(
            (budgets.snapshot_fuel, budgets.origins.snapshot_fuel),
            (6, Origin::Declared)
        );
        assert_eq!(
            (budgets.memory, budgets.origins.memory),
            (256 << 20, Origin::Default)
        );
    }
}
