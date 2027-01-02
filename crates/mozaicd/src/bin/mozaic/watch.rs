use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mozaicd::BUILDING;
use notify::{Event, EventKind, RecursiveMode, Watcher};
use serde_json::json;

use crate::build::{Problems, Profile, Report, built, shown, warnings};

const QUIET: Duration = Duration::from_millis(200);
const OUTPUTS: [&str; 3] = [BUILDING, "folds.wasm", "reactor.wasm"];
const SKIPPED: [&str; 2] = ["target", ".git"];

pub fn watch(
    folder: &Path,
    into: &Path,
    report: Report,
    profile: Profile,
) -> Result<ExitCode, String> {
    let (changed, changes) = mpsc::channel();
    let (watched, output) = (folder.to_owned(), into.to_owned());
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        let Ok(event) = event else {
            return;
        };
        let source = |path: &PathBuf| is_source(path, &watched, &output);
        if !matches!(event.kind, EventKind::Access(_)) && event.paths.iter().any(source) {
            changed.send(()).ok();
        }
    })
    .map_err(|error| format!("watching {}: {error}", folder.display()))?;
    watcher
        .watch(folder, RecursiveMode::Recursive)
        .map_err(|error| format!("watching {}: {error}", folder.display()))?;
    if report == Report::Human {
        println!("watching {}; Ctrl-C stops", folder.display());
    }
    loop {
        once(folder, into, report, profile);
        if changes.recv().is_err() {
            return Ok(ExitCode::SUCCESS);
        }
        while changes.recv_timeout(QUIET).is_ok() {}
    }
}

pub fn once(folder: &Path, into: &Path, report: Report, profile: Profile) -> bool {
    let started = Instant::now();
    if report == Report::Json {
        println!("{}", json!({ "started": { "folder": folder } }));
    }
    let outcome = built(folder, into, report, profile, None);
    let built_ms = elapsed_ms(started);
    if report == Report::Human && outcome.is_ok() {
        println!("built {} in {built_ms} ms", into.display());
    }
    let warnings = if outcome.is_ok() {
        warnings(folder)
    } else {
        Vec::new()
    };
    match (report, &outcome) {
        (Report::Json, _) => {
            let problems = match &outcome {
                Ok(()) => &warnings,
                Err(Problems(problems)) => problems,
            };
            let finished = json!({ "succeeded": outcome.is_ok(), "problems": problems, "ms": elapsed_ms(started) });
            println!("{}", json!({ "finished": finished }));
        }
        (Report::Human, Ok(())) => {
            for warning in &warnings {
                eprintln!("mozaic build: warning: {}", shown(warning));
            }
        }
        (Report::Human, Err(Problems(problems))) => {
            for problem in problems {
                eprintln!("mozaic build: {}", problem.message);
            }
        }
    }
    outcome.is_ok()
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn is_source(path: &Path, folder: &Path, into: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(folder) else {
        return false;
    };
    let first = inside.components().next().map(|part| part.as_os_str());
    let skipped = first.is_some_and(|part| SKIPPED.iter().any(|name| part == *name));
    let output = path.parent() == Some(into)
        && path
            .file_name()
            .is_some_and(|name| OUTPUTS.iter().any(|output| name == *output));
    !skipped && !output && (into == folder || !path.starts_with(into))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_to_the_source_starts_a_build() {
        let (folder, into) = (Path::new("/yours/git"), Path::new("/yours/git"));
        let source = |path: &str| is_source(Path::new(path), folder, into);
        assert!(source("/yours/git/src/lib.rs"));
        assert!(source("/yours/git/mozaic.toml"));
        assert!(!source("/yours/git/folds.wasm"));
        assert!(!source("/yours/git/.building"));
        assert!(!source("/yours/git/target/debug/x"));
        assert!(!source("/yours/git/.git/index"));
        assert!(!source("/yours/other/src/lib.rs"));
        assert!(source("/yours/git/src/folds.wasm"));
        let elsewhere =
            |path: &str| is_source(Path::new(path), folder, Path::new("/yours/git/out"));
        assert!(!elsewhere("/yours/git/out/mozaic.toml"));
    }
}
