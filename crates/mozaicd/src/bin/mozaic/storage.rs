use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use mozaicd::{Limits, Paths, Settings, trashed};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::bump::package_in;
use crate::share::agreed;

const USAGE: &str =
    "usage: mozaic storage [--json] | mozaic storage clear-caches [--build] [--yes]";
const BUILT_IN_SWEPT: [&str; 2] = ["block-output", "file-text"];
const BUILD_FOLDERS: [&str; 3] = ["build", "warm-up", crate::pack::PACKING];
const TOP_FACT_TYPES: usize = 8;
const DAY_MS: u64 = 86_400_000;

#[derive(Debug, PartialEq, Serialize)]
pub struct Report {
    pub data: DataFolder,
    pub caches: Caches,
    pub retention: Retention,
    pub problems: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct DataFolder {
    pub path: String,
    pub content: Option<Content>,
    pub log: Option<Log>,
    pub window_bytes: u64,
    pub logs_bytes: u64,
    pub extensions_bytes: u64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Content {
    pub file_bytes: u64,
    pub items: u64,
    pub bytes: u64,
    pub kinds: Vec<Kind>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Kind {
    pub kind: String,
    pub items: u64,
    pub bytes: u64,
    pub oldest_read_ms: u64,
    pub newest_read_ms: u64,
    pub swept: bool,
    pub max_age_ms: u64,
    pub max_size: u64,
    pub due_items: u64,
    pub due_bytes: u64,
    pub oldest_kept_read_ms: Option<u64>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Log {
    pub file_bytes: u64,
    pub facts: u64,
    pub payload_bytes: u64,
    pub snapshots: u64,
    pub snapshot_bytes: u64,
    pub top_types: Vec<FactType>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct FactType {
    pub fact_type: String,
    pub count: u64,
    pub bytes: u64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Caches {
    pub path: String,
    pub engine_key: String,
    pub folds_current: Tally,
    pub folds_stale: Tally,
    pub build: Tally,
    pub extensions_bytes: u64,
    pub other_bytes: u64,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Retention {
    pub max_age_ms: u64,
    pub max_size: u64,
    pub next_sweep: Sweep,
    pub next_age_out_ms: Option<u64>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Sweep {
    pub by_age_items: u64,
    pub by_age_bytes: u64,
    pub by_size_bytes: u64,
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let paths = crate::folders::paths().map_err(|error| format!("{error:#}"))?;
    match args {
        [] => report(&paths, false),
        [flag] if flag == "--json" => report(&paths, true),
        [command, rest @ ..] if command == "clear-caches" => clear(&paths, rest),
        _ => Err(USAGE.to_owned()),
    }
}

fn report(paths: &Paths, json: bool) -> Result<ExitCode, String> {
    let report = gather(paths, &current_key()?, now_ms());
    if json {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|error| format!("writing the report: {error}"))?;
        println!("{text}");
    } else {
        print!("{}", render(&report, now_ms()));
    }
    Ok(ExitCode::SUCCESS)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn current_key() -> Result<String, String> {
    let engine = mozaic_host::engine().map_err(|error| format!("{error:#}"))?;
    let mut hasher = DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut hasher);
    Ok(format!("{:016x}", hasher.finish()))
}

fn open_read_only(path: &Path) -> Result<Option<Connection>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Connection::open_with_flags(path, flags)
        .map(Some)
        .map_err(|error| format!("opening {} to read: {error}", path.display()))
}

fn count(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn with_wal(path: &Path) -> u64 {
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    file_bytes(path) + file_bytes(&wal)
}

fn file_bytes(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |metadata| metadata.len())
}

fn folder_bytes(path: &Path) -> u64 {
    walk(path).iter().map(|(_, bytes)| bytes).sum()
}

fn walk(path: &Path) -> Vec<(PathBuf, u64)> {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return Vec::new();
    };
    if metadata.is_file() {
        return vec![(path.to_owned(), metadata.len())];
    }
    if !metadata.is_dir() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| walk(&entry.path()))
        .collect()
}

pub fn gather(paths: &Paths, key: &str, now: u64) -> Report {
    let mut problems = Vec::new();
    let settings = Settings::load(&paths.settings()).unwrap_or_else(|error| {
        problems.push(format!("{error:#}; showing the default retention"));
        Settings::default()
    });
    let kept = settings.retention.block_output;
    let max_age_ms = age_ms(kept.max_age.0);
    let max_size = kept.max_size.0;
    let swept = swept_kinds(paths);
    let content = settled(content_of(paths, &swept, &settings, now), &mut problems);
    let log = settled(log_of(paths), &mut problems);
    let (next_sweep, next_age_out_ms) = content
        .as_ref()
        .map_or((Sweep::default(), None), |content| {
            next_sweep(&content.kinds)
        });
    Report {
        data: DataFolder {
            path: paths.data.display().to_string(),
            content,
            log,
            window_bytes: folder_bytes(&paths.data.join("window")),
            logs_bytes: folder_bytes(&paths.logs()),
            extensions_bytes: folder_bytes(&paths.data.join("extensions")),
        },
        caches: caches_of(paths, key),
        retention: Retention {
            max_age_ms,
            max_size,
            next_sweep,
            next_age_out_ms,
        },
        problems,
    }
}

fn settled<T>(found: Result<Option<T>, String>, problems: &mut Vec<String>) -> Option<T> {
    found.unwrap_or_else(|problem| {
        problems.push(problem);
        None
    })
}

fn age_ms(age: std::time::Duration) -> u64 {
    u64::try_from(age.as_millis()).unwrap_or(u64::MAX)
}

fn swept_kinds(paths: &Paths) -> BTreeMap<String, Limits> {
    let mut kinds: BTreeMap<String, Limits> = BUILT_IN_SWEPT
        .map(|kind| (kind.to_owned(), Limits::default()))
        .into();
    let folders = [
        paths.installed(),
        paths.builtins.clone(),
        paths.sdk.join("extensions"),
        paths.your_extensions(),
    ];
    for folder in folders
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
    {
        kinds.extend(declared_kinds(&folder));
    }
    kinds
}

fn declared_kinds(folder: &Path) -> Vec<(String, Limits)> {
    let Ok(text) = std::fs::read_to_string(folder.join("mozaic.toml")) else {
        return Vec::new();
    };
    let Ok(manifest) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let Some(declared) = manifest
        .get("swept-content")
        .and_then(toml::Value::as_array)
    else {
        return Vec::new();
    };
    let Some(package) = package_in(folder) else {
        return Vec::new();
    };
    declared
        .iter()
        .filter_map(|table| {
            let kind = format!("{}/{}", package.name, table.get("kind")?.as_str()?);
            let limits = serde_json::to_value(table)
                .ok()
                .and_then(|table| Limits::declared(&table).ok())
                .unwrap_or_default();
            Some((kind, limits))
        })
        .collect()
}

fn content_of(
    paths: &Paths,
    swept: &BTreeMap<String, Limits>,
    settings: &Settings,
    now: u64,
) -> Result<Option<Content>, String> {
    let file = paths.content();
    let Some(db) = open_read_only(&file)? else {
        return Ok(None);
    };
    let cutoff_of =
        |max_age_ms: u64| i64::try_from(now.saturating_sub(max_age_ms)).unwrap_or(i64::MAX);
    let fallback = settings.retention.block_output;
    let mut cutoffs = String::from("CASE kind");
    let mut parameters: Vec<rusqlite::types::Value> =
        vec![cutoff_of(age_ms(fallback.max_age.0)).into()];
    for (kind, declared) in swept {
        let kept = settings.kept(kind, *declared);
        cutoffs += &format!(
            " WHEN ?{} THEN ?{}",
            parameters.len() + 1,
            parameters.len() + 2
        );
        parameters.push(kind.clone().into());
        parameters.push(cutoff_of(age_ms(kept.max_age.0)).into());
    }
    cutoffs += " ELSE ?1 END";
    let mut statement = db
        .prepare(&format!(
            "SELECT kind, COUNT(*), SUM(length(bytes)), MIN(read), MAX(read),
                    SUM(read < ({cutoffs})),
                    SUM(CASE WHEN read < ({cutoffs}) THEN length(bytes) ELSE 0 END),
                    MIN(CASE WHEN read >= ({cutoffs}) THEN read END)
             FROM content GROUP BY kind ORDER BY SUM(length(bytes)) DESC"
        ))
        .map_err(|error| format!("reading {}: {error}", file.display()))?;
    let mut kinds = Vec::new();
    let rows = statement
        .query_map(rusqlite::params_from_iter(parameters), |row| {
            Ok(Kind {
                kind: row.get(0)?,
                items: count(row.get(1)?),
                bytes: count(row.get(2)?),
                oldest_read_ms: count(row.get(3)?),
                newest_read_ms: count(row.get(4)?),
                swept: false,
                max_age_ms: 0,
                max_size: 0,
                due_items: count(row.get(5)?),
                due_bytes: count(row.get(6)?),
                oldest_kept_read_ms: row.get::<_, Option<i64>>(7)?.map(count),
            })
        })
        .map_err(|error| format!("reading {}: {error}", file.display()))?;
    for row in rows {
        let mut kind = row.map_err(|error| format!("reading {}: {error}", file.display()))?;
        let declared = swept.get(&kind.kind);
        let kept = settings.kept(&kind.kind, declared.copied().unwrap_or_default());
        kind.swept = declared.is_some();
        kind.max_age_ms = age_ms(kept.max_age.0);
        kind.max_size = kept.max_size.0;
        kinds.push(kind);
    }
    Ok(Some(Content {
        file_bytes: with_wal(&file),
        items: kinds.iter().map(|kind| kind.items).sum(),
        bytes: kinds.iter().map(|kind| kind.bytes).sum(),
        kinds,
    }))
}

fn log_of(paths: &Paths) -> Result<Option<Log>, String> {
    let file = paths.log();
    let Some(db) = open_read_only(&file)? else {
        return Ok(None);
    };
    let problem = |error: rusqlite::Error| format!("reading {}: {error}", file.display());
    let mut top_types = Vec::new();
    let mut statement = db
        .prepare(
            "SELECT type, COUNT(*), SUM(length(CAST(payload AS BLOB))) FROM events
             GROUP BY type ORDER BY 3 DESC",
        )
        .map_err(problem)?;
    let rows = statement
        .query_map([], |row| {
            Ok(FactType {
                fact_type: row.get(0)?,
                count: count(row.get(1)?),
                bytes: count(row.get(2)?),
            })
        })
        .map_err(problem)?;
    let (mut facts, mut payload_bytes) = (0, 0);
    for row in rows {
        let found = row.map_err(problem)?;
        facts += found.count;
        payload_bytes += found.bytes;
        if top_types.len() < TOP_FACT_TYPES {
            top_types.push(found);
        }
    }
    let (snapshots, snapshot_bytes): (i64, i64) = db
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(length(state)), 0) FROM snapshots",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(problem)?;
    Ok(Some(Log {
        file_bytes: with_wal(&file),
        facts,
        payload_bytes,
        snapshots: count(snapshots),
        snapshot_bytes: count(snapshot_bytes),
        top_types,
    }))
}

fn next_sweep(kinds: &[Kind]) -> (Sweep, Option<u64>) {
    let mut sweep = Sweep::default();
    let mut next: Option<u64> = None;
    for kind in kinds.iter().filter(|kind| kind.swept) {
        sweep.by_age_items += kind.due_items;
        sweep.by_age_bytes += kind.due_bytes;
        sweep.by_size_bytes += kind
            .bytes
            .saturating_sub(kind.due_bytes)
            .saturating_sub(kind.max_size);
        if let Some(read) = kind.oldest_kept_read_ms {
            let due = read.saturating_add(kind.max_age_ms);
            next = Some(next.map_or(due, |soonest| soonest.min(due)));
        }
    }
    (sweep, next)
}

fn caches_of(paths: &Paths, key: &str) -> Caches {
    let mut folds_current = Tally::default();
    let mut folds_stale = Tally::default();
    for entry in fold_entries(&paths.compiled) {
        let tally = if entry.key == key {
            &mut folds_current
        } else {
            &mut folds_stale
        };
        tally.bytes += entry.bytes;
        tally.files += u64::from(entry.compiled);
    }
    let build_folders = BUILD_FOLDERS.map(|name| paths.cache.join(name));
    let build = Tally {
        files: build_folders
            .iter()
            .map(|path| walk(path).len() as u64)
            .sum(),
        bytes: build_folders.iter().map(|path| folder_bytes(path)).sum(),
    };
    let named = [paths.compiled.clone(), paths.cache.join("extensions")]
        .into_iter()
        .chain(build_folders)
        .collect::<Vec<_>>();
    let other_bytes = std::fs::read_dir(&paths.cache)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !named.contains(path))
        .map(|path| folder_bytes(&path))
        .sum();
    Caches {
        path: paths.cache.display().to_string(),
        engine_key: key.to_owned(),
        folds_current,
        folds_stale,
        build,
        extensions_bytes: folder_bytes(&paths.cache.join("extensions")),
        other_bytes,
    }
}

struct FoldEntry {
    path: PathBuf,
    key: String,
    bytes: u64,
    compiled: bool,
}

fn fold_entries(folder: &Path) -> Vec<FoldEntry> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            let compiled = match path.extension()?.to_str()? {
                "cwasm" => true,
                "sha256" => false,
                _ => return None,
            };
            let (_, key) = path.file_stem()?.to_str()?.rsplit_once('-')?;
            Some(FoldEntry {
                key: key.to_owned(),
                bytes: metadata.len(),
                path,
                compiled,
            })
        })
        .collect()
}

#[derive(Debug)]
pub struct ClearPlan {
    stale: Vec<PathBuf>,
    stale_files: u64,
    stale_bytes: u64,
    build: Vec<PathBuf>,
    build_bytes: u64,
}

impl ClearPlan {
    fn is_empty(&self) -> bool {
        self.stale.is_empty() && self.build.is_empty()
    }
}

fn contains_data(paths: &Paths, root: &Path) -> bool {
    paths.data.starts_with(root)
}

pub fn plan_clear(paths: &Paths, key: &str, with_build: bool) -> Result<ClearPlan, String> {
    let roots = [&paths.compiled]
        .into_iter()
        .chain(with_build.then_some(&paths.cache));
    for root in roots {
        if contains_data(paths, root) {
            return Err(format!(
                "{} holds your data folder {}, so mozaic storage clear-caches won't touch it",
                root.display(),
                paths.data.display()
            ));
        }
    }
    let stale_entries: Vec<FoldEntry> = fold_entries(&paths.compiled)
        .into_iter()
        .filter(|entry| entry.key != key)
        .collect();
    let build: Vec<PathBuf> = if with_build {
        BUILD_FOLDERS
            .map(|name| paths.cache.join(name))
            .into_iter()
            .filter(|path| path.is_dir())
            .collect()
    } else {
        Vec::new()
    };
    Ok(ClearPlan {
        stale_files: stale_entries.iter().filter(|entry| entry.compiled).count() as u64,
        stale_bytes: stale_entries.iter().map(|entry| entry.bytes).sum(),
        stale: stale_entries.into_iter().map(|entry| entry.path).collect(),
        build_bytes: build.iter().map(|path| folder_bytes(path)).sum(),
        build,
    })
}

pub fn clear_in(
    paths: &Paths,
    key: &str,
    with_build: bool,
    agree: impl FnOnce(&str, &str) -> bool,
) -> Result<ExitCode, String> {
    let plan = plan_clear(paths, key, with_build)?;
    if plan.is_empty() {
        println!("Nothing to clear: no compiled extensions are stale.");
        return Ok(ExitCode::SUCCESS);
    }
    println!("Clearing caches will move to the Trash:");
    if !plan.stale.is_empty() {
        println!(
            "  {} for another engine, {} (they recompile when an extension next loads)",
            plural(plan.stale_files, "compiled extension"),
            size(plan.stale_bytes)
        );
    }
    for folder in &plan.build {
        println!("  {}", folder.display());
    }
    if !plan.build.is_empty() {
        println!(
            "  {} of build cache: the next builds will be slow while it fills again",
            size(plan.build_bytes)
        );
    }
    let flag = if with_build { " --build" } else { "" };
    if !agree(
        "Move all of this to the Trash?",
        &format!("Run mozaic storage clear-caches{flag} --yes to do it."),
    ) {
        return Ok(ExitCode::from(1));
    }
    for line in apply(paths, &plan)? {
        println!("{line}");
    }
    Ok(ExitCode::SUCCESS)
}

fn apply(paths: &Paths, plan: &ClearPlan) -> Result<Vec<String>, String> {
    let mut done = Vec::new();
    if !plan.stale.is_empty() {
        let staging = paths
            .cache
            .join(format!("stale-folds-{}", std::process::id()));
        std::fs::create_dir_all(&staging)
            .map_err(|error| format!("{}: {error}", staging.display()))?;
        for file in &plan.stale {
            let name = file.file_name().unwrap_or_default();
            std::fs::rename(file, staging.join(name))
                .map_err(|error| format!("moving {}: {error}", file.display()))?;
        }
        let into = trashed(paths, &staging, "Mozaic stale compiled extensions")?;
        done.push(format!(
            "{} stale are in the Trash as {into}",
            plural(plan.stale_files, "compiled extension")
        ));
    }
    for folder in &plan.build {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let into = trashed(paths, folder, &format!("Mozaic {name}"))?;
        done.push(format!("{} is in the Trash as {into}", folder.display()));
    }
    Ok(done)
}

fn clear(paths: &Paths, args: &[String]) -> Result<ExitCode, String> {
    let (mut with_build, mut yes) = (false, false);
    for arg in args {
        match arg.as_str() {
            "--build" => with_build = true,
            "--yes" => yes = true,
            _ => return Err(USAGE.to_owned()),
        }
    }
    clear_in(paths, &current_key()?, with_build, |question, otherwise| {
        agreed(yes, question, otherwise)
    })
}

pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn limit(bytes: u64) -> String {
    match bytes {
        b if b > 0 && b.is_multiple_of(1 << 30) => format!("{} GB", b >> 30),
        b if b > 0 && b.is_multiple_of(1 << 20) => format!("{} MB", b >> 20),
        b => size(b),
    }
}

fn number(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn plural(value: u64, noun: &str) -> String {
    let s = if value == 1 { "" } else { "s" };
    format!("{} {noun}{s}", number(value))
}

fn ago(ms: u64, now: u64) -> String {
    let since = now.saturating_sub(ms);
    match since {
        s if s < 60_000 => "just now".to_owned(),
        s if s < 3_600_000 => format!("{} min ago", s / 60_000),
        s if s < DAY_MS => format!("{} h ago", s / 3_600_000),
        s => format!("{} days ago", s / DAY_MS),
    }
}

fn span(ms: u64) -> String {
    if ms.is_multiple_of(DAY_MS) {
        format!("{} days", ms / DAY_MS)
    } else if ms >= DAY_MS {
        format!("{:.1} days", ms as f64 / DAY_MS as f64)
    } else {
        format!("{} hours", ms / 3_600_000)
    }
}

fn aligned(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|at| {
            rows.iter()
                .filter_map(|row| row.get(at))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(at, cell)| format!("{cell:<width$}", width = widths[at]))
                .collect();
            format!("  {}\n", cells.join("  ").trim_end())
        })
        .collect()
}

pub fn render(report: &Report, now: u64) -> String {
    let mut out = String::new();
    let data = &report.data;
    out += &format!("Your data folder: {}\n\n", data.path);
    if let Some(content) = &data.content {
        out += &format!(
            "content.sqlite, {} on disk, {} in {}\n",
            size(content.file_bytes),
            size(content.bytes),
            plural(content.items, "item")
        );
        let mut rows = vec![vec![
            "kind".to_owned(),
            "size".to_owned(),
            "items".to_owned(),
            "oldest read".to_owned(),
            "newest read".to_owned(),
            "cleared by age and size".to_owned(),
        ]];
        rows.extend(content.kinds.iter().map(|kind| {
            vec![
                kind.kind.clone(),
                size(kind.bytes),
                number(kind.items),
                ago(kind.oldest_read_ms, now),
                ago(kind.newest_read_ms, now),
                if kind.swept { "yes" } else { "no" }.to_owned(),
            ]
        }));
        out += &aligned(&rows);
        out.push('\n');
    }
    if let Some(log) = &data.log {
        out += &format!(
            "log.sqlite, {} on disk, {} ({} of facts, {} of snapshots in {})\n",
            size(log.file_bytes),
            plural(log.facts, "fact"),
            size(log.payload_bytes),
            size(log.snapshot_bytes),
            plural(log.snapshots, "snapshot")
        );
        let mut rows = vec![vec![
            "biggest fact types".to_owned(),
            "size".to_owned(),
            "count".to_owned(),
        ]];
        rows.extend(log.top_types.iter().map(|found| {
            vec![
                found.fact_type.clone(),
                size(found.bytes),
                number(found.count),
            ]
        }));
        out += &aligned(&rows);
        out.push('\n');
    }
    out += &aligned(&[
        vec!["window profile".to_owned(), size(data.window_bytes)],
        vec!["extension logs".to_owned(), size(data.logs_bytes)],
        vec!["extension data".to_owned(), size(data.extensions_bytes)],
    ]);
    let caches = &report.caches;
    out += &format!("\nCaches: {}\n", caches.path);
    out += &aligned(&[
        vec![
            "compiled extensions, current".to_owned(),
            size(caches.folds_current.bytes),
            plural(caches.folds_current.files, "file"),
        ],
        vec![
            "compiled extensions, stale".to_owned(),
            size(caches.folds_stale.bytes),
            format!(
                "{}, safe to remove with mozaic storage clear-caches",
                plural(caches.folds_stale.files, "file")
            ),
        ],
        vec![
            "build cache".to_owned(),
            size(caches.build.bytes),
            "safe to remove with --build; the next builds are slow".to_owned(),
        ],
        vec![
            "extension caches".to_owned(),
            size(caches.extensions_bytes),
            "mozaic ext remove --forget clears one".to_owned(),
        ],
        vec!["other".to_owned(), size(caches.other_bytes)],
    ]);
    let kinds = data
        .content
        .as_ref()
        .map_or(&[][..], |content| &content.kinds[..]);
    out += &retention_text(&report.retention, kinds, now);
    for problem in &report.problems {
        out += &format!("\nCouldn't read part of it: {problem}\n");
    }
    out
}

fn retention_text(retention: &Retention, kinds: &[Kind], now: u64) -> String {
    let next = &retention.next_sweep;
    let due = next.by_age_bytes + next.by_size_bytes;
    let mut out = format!(
        "\nRetention, [retention.block-output] in settings.toml: {} and {} for each kind that is cleared, unless the kind has limits of its own\n",
        span(retention.max_age_ms),
        limit(retention.max_size)
    );
    for kind in kinds.iter().filter(|kind| {
        kind.swept && (kind.max_age_ms, kind.max_size) != (retention.max_age_ms, retention.max_size)
    }) {
        out += &format!(
            "  {}: {} and {}, [retention.\"{}\"] in settings.toml changes them\n",
            kind.kind,
            span(kind.max_age_ms),
            limit(kind.max_size),
            kind.kind
        );
    }
    out += &if due == 0 {
        "  The next sweep (hourly) will clear nothing.\n".to_owned()
    } else {
        format!(
            "  The next sweep (hourly) will clear about {}: {} ({}) too old, and about {} over the size limit.\n",
            size(due),
            plural(next.by_age_items, "item"),
            size(next.by_age_bytes),
            size(next.by_size_bytes)
        )
    };
    if let Some(at) = retention.next_age_out_ms {
        out += &format!(
            "  The next item to age out does so {}.\n",
            if at <= now {
                "at the next sweep".to_owned()
            } else {
                format!("in {}", span_until(at - now))
            }
        );
    }
    out
}

fn span_until(ms: u64) -> String {
    match ms {
        s if s < 3_600_000 => plural(s.div_ceil(60_000), "minute"),
        s if s < DAY_MS => plural(s / 3_600_000, "hour"),
        s => plural(s / DAY_MS, "day"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads;

    const NOW: u64 = 100 * DAY_MS;

    fn fixture() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let paths = Paths::under(&root, Path::new("/nonexistent-checkout"));
        std::fs::create_dir_all(&paths.compiled).unwrap();
        (dir, paths)
    }

    fn put(db: &Connection, kind: &str, size: usize, read_days_ago: u64) {
        let hash = format!("{kind}-{size}-{read_days_ago}-{}", db.last_insert_rowid());
        db.execute(
            "INSERT INTO content (hash, kind, bytes, size, stored, read) VALUES (?1, ?2, zeroblob(?3), ?3, 1, ?4)",
            rusqlite::params![hash, kind, size, NOW - read_days_ago * DAY_MS],
        )
        .unwrap();
    }

    fn content_db(paths: &Paths) -> Connection {
        let db = Connection::open(paths.content()).unwrap();
        db.execute_batch(
            "CREATE TABLE content (hash TEXT PRIMARY KEY, kind TEXT NOT NULL, bytes BLOB NOT NULL, size INTEGER NOT NULL, stored INTEGER NOT NULL, read INTEGER NOT NULL);
             CREATE INDEX content_by_kind_and_read ON content (kind, read);",
        )
        .unwrap();
        db
    }

    fn log_db(paths: &Paths) -> Connection {
        let db = Connection::open(paths.log()).unwrap();
        db.execute_batch(
            "CREATE TABLE events (seq INTEGER PRIMARY KEY, id TEXT, ts INTEGER, stream TEXT, source TEXT, caused_by TEXT, type TEXT, version TEXT, payload TEXT);
             CREATE TABLE snapshots (stream TEXT, fold TEXT, fold_hash TEXT, seq INTEGER, state BLOB);",
        )
        .unwrap();
        db
    }

    fn fact(db: &Connection, kind: &str, payload: &str) {
        db.execute(
            "INSERT INTO events (id, type, payload) VALUES (hex(randomblob(8)), ?1, ?2)",
            [kind, payload],
        )
        .unwrap();
    }

    fn compiled(paths: &Paths, hash: &str, key: &str, bytes: usize) {
        std::fs::write(
            paths.compiled.join(format!("{hash}-{key}.cwasm")),
            vec![0; bytes],
        )
        .unwrap();
        std::fs::write(paths.compiled.join(format!("{hash}-{key}.sha256")), "sum").unwrap();
    }

    fn kind<'a>(report: &'a Report, name: &str) -> &'a Kind {
        let content = report.data.content.as_ref().unwrap();
        content.kinds.iter().find(|kind| kind.kind == name).unwrap()
    }

    #[test]
    fn content_is_summed_by_kind_with_its_oldest_and_newest_read() {
        let (_dir, paths) = fixture();
        let db = content_db(&paths);
        put(&db, "mozaic:agent/tool-output", 1000, 40);
        put(&db, "mozaic:agent/tool-output", 3000, 2);
        put(&db, "mozaic:sketch/sketch-image", 500, 5);
        drop(db);
        let report = gather(&paths, "key", NOW);
        let output = kind(&report, "mozaic:agent/tool-output");
        assert_eq!((output.items, output.bytes), (2, 4000));
        assert_eq!(output.oldest_read_ms, NOW - 40 * DAY_MS);
        assert_eq!(output.newest_read_ms, NOW - 2 * DAY_MS);
        let content = report.data.content.as_ref().unwrap();
        assert_eq!((content.items, content.bytes), (3, 4500));
        assert_eq!(content.kinds[0].kind, "mozaic:agent/tool-output");
    }

    #[test]
    fn built_in_kinds_and_declared_ones_are_marked_swept_and_the_rest_are_not() {
        let (_dir, mut paths) = fixture();
        paths.builtins = paths.data.join("builtins");
        let db = content_db(&paths);
        put(&db, "block-output", 10, 1);
        put(&db, "mozaic:sketch/sketch-image", 10, 1);
        put(&db, "mozaic:demo/note", 10, 1);
        drop(db);
        let extension = paths.builtins.join("demo");
        std::fs::create_dir_all(extension.join("wit")).unwrap();
        std::fs::write(
            extension.join("wit/world.wit"),
            "package mozaic:demo@0.1.0;\n\nworld demo {}\n",
        )
        .unwrap();
        std::fs::write(
            extension.join("mozaic.toml"),
            "[[swept-content]]\nkind = \"note\"\n",
        )
        .unwrap();
        let report = gather(&paths, "key", NOW);
        assert!(kind(&report, "block-output").swept);
        assert!(kind(&report, "mozaic:demo/note").swept);
        assert!(!kind(&report, "mozaic:sketch/sketch-image").swept);
    }

    #[test]
    fn what_the_next_sweep_clears_follows_the_retention_settings() {
        let (_dir, paths) = fixture();
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(
            paths.settings(),
            "[retention.block-output]\nmax-age = \"10d\"\nmax-size = \"2KB\"\n",
        )
        .unwrap();
        let db = content_db(&paths);
        put(&db, "block-output", 1000, 30);
        put(&db, "block-output", 1500, 20);
        put(&db, "block-output", 2000, 8);
        put(&db, "block-output", 2000, 3);
        put(&db, "mozaic:sketch/sketch-image", 9000, 90);
        drop(db);
        let retention = gather(&paths, "key", NOW).retention;
        assert_eq!(retention.max_age_ms, 10 * DAY_MS);
        assert_eq!(retention.max_size, 2048);
        assert_eq!(
            retention.next_sweep,
            Sweep {
                by_age_items: 2,
                by_age_bytes: 2500,
                by_size_bytes: 1952,
            }
        );
        assert_eq!(
            retention.next_age_out_ms,
            Some(NOW - 8 * DAY_MS + 10 * DAY_MS)
        );
    }

    #[test]
    fn a_downloads_kinds_are_swept_and_your_copys_limits_win() {
        let (_dir, paths) = fixture();
        let theirs = downloads::installed(&paths.data, "kim:queue", "0.3.0");
        let declares = |folder: &Path, age: &str| {
            std::fs::write(
                folder.join("mozaic.toml"),
                format!("[[swept-content]]\nkind = \"note\"\nmax-age = \"{age}\"\n"),
            )
            .unwrap();
        };
        declares(&theirs, "7d");
        let limits = || age_ms(swept_kinds(&paths)["kim:queue/note"].max_age.unwrap().0);
        assert_eq!(limits(), 7 * DAY_MS);
        let yours = paths.your_extensions().join("queue");
        declares(&downloads::holding(&yours, "kim:queue", "0.4.0"), "3d");
        assert_eq!(limits(), 3 * DAY_MS);
    }

    fn extension_declaring(paths: &Paths, name: &str, swept: &str) {
        let extension = paths.builtins.join(name);
        std::fs::create_dir_all(extension.join("wit")).unwrap();
        std::fs::write(
            extension.join("wit/world.wit"),
            format!("package mozaic:{name}@0.1.0;\n\nworld {name} {{}}\n"),
        )
        .unwrap();
        std::fs::write(extension.join("mozaic.toml"), swept).unwrap();
    }

    #[test]
    fn a_kind_with_limits_of_its_own_is_counted_and_shown_by_them() {
        let (_dir, mut paths) = fixture();
        paths.builtins = paths.data.join("builtins");
        extension_declaring(
            &paths,
            "demo",
            "[[swept-content]]\nkind = \"picture\"\nmax-age = \"7d\"\nmax-size = \"1KB\"\n\n[[swept-content]]\nkind = \"note\"\n",
        );
        let db = content_db(&paths);
        put(&db, "mozaic:demo/picture", 600, 10);
        put(&db, "mozaic:demo/picture", 600, 2);
        put(&db, "mozaic:demo/picture", 600, 1);
        put(&db, "mozaic:demo/note", 600, 10);
        put(&db, "mozaic:demo/note", 600, 1);
        drop(db);
        let report = gather(&paths, "key", NOW);
        let picture = kind(&report, "mozaic:demo/picture");
        assert_eq!((picture.max_age_ms, picture.max_size), (7 * DAY_MS, 1024));
        assert_eq!((picture.due_items, picture.due_bytes), (1, 600));
        let note = kind(&report, "mozaic:demo/note");
        assert_eq!((note.max_age_ms, note.max_size), (30 * DAY_MS, 2 << 30));
        assert_eq!(note.due_items, 0);
        assert_eq!(
            report.retention.next_sweep,
            Sweep {
                by_age_items: 1,
                by_age_bytes: 600,
                by_size_bytes: 176,
            }
        );
        let text = render(&report, NOW);
        assert!(
            text.contains("mozaic:demo/picture: 7 days and 1.0 KB"),
            "{text}"
        );
        assert!(!text.contains("mozaic:demo/note: "), "{text}");
    }

    #[test]
    fn settings_change_a_kinds_limits_over_its_manifest() {
        let (_dir, mut paths) = fixture();
        paths.builtins = paths.data.join("builtins");
        extension_declaring(
            &paths,
            "demo",
            "[[swept-content]]\nkind = \"picture\"\nmax-age = \"7d\"\n",
        );
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(
            paths.settings(),
            "[retention.\"mozaic:demo/picture\"]\nmax-age = \"1d\"\n",
        )
        .unwrap();
        let db = content_db(&paths);
        put(&db, "mozaic:demo/picture", 600, 2);
        drop(db);
        let report = gather(&paths, "key", NOW);
        let picture = kind(&report, "mozaic:demo/picture");
        assert_eq!(picture.max_age_ms, DAY_MS);
        assert_eq!(picture.due_items, 1);
    }

    #[test]
    fn the_log_reports_its_biggest_fact_types_by_payload_bytes() {
        let (_dir, paths) = fixture();
        let db = log_db(&paths);
        fact(&db, "commands-offered", &"x".repeat(900));
        fact(&db, "commands-offered", &"x".repeat(900));
        fact(&db, "tool-called", &"x".repeat(500));
        fact(&db, "small", "x");
        db.execute(
            "INSERT INTO snapshots VALUES ('s', 'f', 'h', 1, zeroblob(64))",
            [],
        )
        .unwrap();
        drop(db);
        let log = gather(&paths, "key", NOW).data.log.unwrap();
        assert_eq!((log.facts, log.payload_bytes), (4, 2301));
        assert_eq!((log.snapshots, log.snapshot_bytes), (1, 64));
        let names: Vec<&str> = log
            .top_types
            .iter()
            .map(|found| found.fact_type.as_str())
            .collect();
        assert_eq!(names, ["commands-offered", "tool-called", "small"]);
        assert_eq!((log.top_types[0].count, log.top_types[0].bytes), (2, 1800));
    }

    #[test]
    fn the_report_never_writes_to_the_data_folder() {
        let (_dir, paths) = fixture();
        content_db(&paths);
        log_db(&paths);
        let before: Vec<(PathBuf, u64)> = walk(&paths.data);
        gather(&paths, "key", NOW);
        assert_eq!(walk(&paths.data), before);
    }

    #[test]
    fn a_missing_data_folder_gives_an_empty_report() {
        let (_dir, paths) = fixture();
        let report = gather(&paths, "key", NOW);
        assert!(report.data.content.is_none() && report.data.log.is_none());
        assert!(report.problems.is_empty());
    }

    #[test]
    fn compiled_extensions_split_into_current_and_stale_by_engine_key() {
        let (_dir, paths) = fixture();
        compiled(&paths, "aa", "current0current00", 100);
        compiled(&paths, "bb", "current0current00", 200);
        compiled(&paths, "cc", "older000older0000", 400);
        std::fs::write(paths.compiled.join("notes.txt"), "mine").unwrap();
        let caches = gather(&paths, "current0current00", NOW).caches;
        assert_eq!(
            caches.folds_current,
            Tally {
                files: 2,
                bytes: 306
            }
        );
        assert_eq!(
            caches.folds_stale,
            Tally {
                files: 1,
                bytes: 403
            }
        );
    }

    #[test]
    fn the_running_engine_key_matches_the_file_names_the_host_writes() {
        let (_dir, paths) = fixture();
        let cache = mozaic_host::Cache::new(paths.compiled.clone(), mozaic_host::engine().unwrap());
        cache
            .install(include_bytes!(
                "../../../../../fixtures/components/fold.wat"
            ))
            .unwrap();
        let caches = gather(&paths, &current_key().unwrap(), NOW).caches;
        assert_eq!(
            (caches.folds_current.files, caches.folds_stale.files),
            (1, 0)
        );
    }

    #[test]
    fn clearing_caches_moves_only_stale_compiled_extensions_to_the_trash() {
        let (_dir, paths) = fixture();
        compiled(&paths, "aa", "current0current00", 100);
        compiled(&paths, "cc", "older000older0000", 400);
        std::fs::create_dir_all(paths.cache.join("build")).unwrap();
        std::fs::write(paths.cache.join("build/output"), "built").unwrap();
        content_db(&paths);
        let code = clear_in(&paths, "current0current00", false, |_, _| true).unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(paths.compiled.join("aa-current0current00.cwasm").is_file());
        assert!(paths.compiled.join("aa-current0current00.sha256").is_file());
        assert!(!paths.compiled.join("cc-older000older0000.cwasm").exists());
        assert!(paths.cache.join("build/output").is_file());
        assert!(paths.content().is_file());
        let trashed = paths.home.join(".Trash/Mozaic stale compiled extensions");
        assert!(trashed.join("cc-older000older0000.cwasm").is_file());
        assert!(trashed.join("cc-older000older0000.sha256").is_file());
        assert_eq!(std::fs::read_dir(&paths.cache).unwrap().count(), 2);
    }

    #[test]
    fn declining_leaves_everything_where_it_was() {
        let (_dir, paths) = fixture();
        compiled(&paths, "cc", "older000older0000", 400);
        let mut asked = Vec::new();
        let code = clear_in(&paths, "current0current00", false, |question, otherwise| {
            asked.push((question.to_owned(), otherwise.to_owned()));
            false
        })
        .unwrap();
        assert_eq!(code, ExitCode::from(1));
        assert!(paths.compiled.join("cc-older000older0000.cwasm").is_file());
        assert!(!paths.home.join(".Trash").exists());
        assert_eq!(asked.len(), 1);
        assert!(asked[0].1.contains("mozaic storage clear-caches --yes"));
    }

    #[test]
    fn with_nothing_stale_nothing_is_asked() {
        let (_dir, paths) = fixture();
        compiled(&paths, "aa", "current0current00", 100);
        let code = clear_in(&paths, "current0current00", false, |_, _| {
            panic!("nothing to ask")
        })
        .unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn build_clears_the_build_cache_folders_only_when_asked() {
        let (_dir, paths) = fixture();
        for name in ["build", "warm-up", "packing", "extensions", "shipped"] {
            std::fs::create_dir_all(paths.cache.join(name)).unwrap();
            std::fs::write(paths.cache.join(name).join("file"), "x").unwrap();
        }
        let plan = plan_clear(&paths, "key", false).unwrap();
        assert!(plan.is_empty());
        clear_in(&paths, "key", true, |_, _| true).unwrap();
        assert!(!paths.cache.join("build").exists());
        assert!(!paths.cache.join("warm-up").exists());
        assert!(!paths.cache.join("packing").exists());
        assert!(paths.cache.join("extensions/file").is_file());
        assert!(paths.cache.join("shipped/file").is_file());
        assert!(paths.home.join(".Trash/Mozaic build/file").is_file());
        assert!(paths.home.join(".Trash/Mozaic warm-up/file").is_file());
    }

    #[test]
    fn clearing_refuses_a_cache_folder_that_is_or_holds_the_data_folder() {
        let (_dir, mut paths) = fixture();
        compiled(&paths, "cc", "older000older0000", 400);
        paths.compiled = paths.data.clone();
        assert!(
            plan_clear(&paths, "key", false)
                .unwrap_err()
                .contains("your data folder")
        );
        let (_other, mut paths) = fixture();
        paths.cache = paths.data.clone();
        assert!(
            plan_clear(&paths, "key", true)
                .unwrap_err()
                .contains("your data folder")
        );
        assert!(plan_clear(&paths, "key", false).is_ok());
    }

    #[test]
    fn json_carries_the_same_facts_as_the_text() {
        let (_dir, paths) = fixture();
        let db = content_db(&paths);
        put(&db, "block-output", 1000, 1);
        drop(db);
        compiled(&paths, "cc", "older000older0000", 400);
        let report = gather(&paths, "current0current00", NOW);
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["data"]["content"]["kinds"][0]["kind"], "block-output");
        assert_eq!(json["data"]["content"]["kinds"][0]["bytes"], 1000);
        assert_eq!(json["caches"]["folds_stale"]["files"], 1);
        assert_eq!(json["retention"]["max_size"], 2u64 << 30);
        let text = render(&report, NOW);
        assert!(text.contains("block-output"));
        assert!(text.contains("compiled extensions, stale"));
    }

    #[test]
    fn sizes_and_counts_read_plainly() {
        assert_eq!(size(999), "999 B");
        assert_eq!(size(2_446_295_040), "2.4 GB");
        assert_eq!(size(576_000_000), "576 MB");
        assert_eq!(number(170_784), "170,784");
        assert_eq!(plural(1, "fact"), "1 fact");
        assert_eq!(ago(NOW - 27 * DAY_MS, NOW), "27 days ago");
    }
}
