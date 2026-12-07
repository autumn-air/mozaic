use futures::future::{self, Either};
use futures::pin_mut;
use mozaic_reactor::{Command, Process};

use crate::finding::{among_touched, among_tracked, in_folder, moved, wanted};
use crate::mozaic_agent::{ContentRef, Touched, TurnFiles};
use crate::paths::without_line;

const WITHIN_MS: u32 = 8_000;
const PATH_KEYS: [&str; 3] = ["file_path", "notebook_path", "path"];
const LISTED: usize = 200_000;

pub const WITHIN: std::time::Duration = std::time::Duration::from_millis(WITHIN_MS as u64 + 2_000);

async fn printed(program: &str, args: &[&str], cwd: &str) -> Option<Vec<String>> {
    let output = Process::run(&Command::new(program, args, cwd)).await;
    output.succeeded().then_some(output.lines)
}

fn named_in(input: &ContentRef) -> Option<String> {
    let bytes = mozaic_reactor::content::read(input).ok()?;
    let input: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    PATH_KEYS
        .iter()
        .find_map(|key| input[key].as_str())
        .filter(|path| path.starts_with('/'))
        .map(|path| without_line(path).to_owned())
}

fn touched(stream: &str, turn: u32) -> Vec<String> {
    let Ok(Touched { mut paths, inputs }) = mozaic_reactor::query(stream, &TurnFiles { turn })
    else {
        return Vec::new();
    };
    for path in inputs.iter().filter_map(named_in) {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

async fn exists(path: &str) -> bool {
    printed("test", &["-e", path], "/").await.is_some()
}

async fn repository(folder: &str) -> Option<(String, Vec<String>)> {
    let root = printed("git", &["rev-parse", "--show-toplevel"], folder)
        .await?
        .into_iter()
        .next()?;
    let mut tracked = printed(
        "git",
        &["ls-files", "--cached", "--others", "--exclude-standard"],
        &root,
    )
    .await?;
    tracked.truncate(LISTED);
    Some((root, tracked))
}

async fn search(stream: &str, text: &str, folder: &str, turn: u32, home: &str) -> Vec<String> {
    let Some(path) = wanted(text, home) else {
        return Vec::new();
    };
    let edited = touched(stream, turn);
    let found = among_touched(&path, &edited);
    if !found.is_empty() {
        return found;
    }
    let here = in_folder(&path, folder);
    if exists(&here).await {
        return vec![here];
    }
    let Some((root, tracked)) = repository(folder).await else {
        return Vec::new();
    };
    if path.starts_with('/') {
        return moved(&path, &root, &tracked).into_iter().collect();
    }
    among_tracked(&path, folder, &root, &tracked)
}

pub async fn find(
    stream: &str,
    text: &str,
    folder: &str,
    turn: u32,
    home: &str,
) -> Result<Vec<String>, String> {
    let searching = search(stream, text, folder, turn, home);
    let timeout = mozaic_reactor::sleep(WITHIN_MS);
    pin_mut!(searching, timeout);
    match future::select(searching, timeout).await {
        Either::Left((found, _)) => Ok(found),
        Either::Right(_) => Err("Looking for that file took too long".to_owned()),
    }
}
