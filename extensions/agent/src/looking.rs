use futures::future::{self, Either};
use futures::pin_mut;
use mozaic_reactor::{Command, Process};

use crate::finding::{
    among_recent, among_repositories, among_tracked, closest, in_folder, moved, ranked,
    relative_to, repository_roots, skipped, wanted,
};
use crate::mozaic_agent::{ContentRef, Touched, TurnFiles};
use crate::paths::without_line;

const WITHIN_MS: u32 = 8_000;
const PATH_KEYS: [&str; 3] = ["file_path", "notebook_path", "path"];
const LISTED: usize = 200_000;
const AT_ONCE: usize = 8;
const TURNS_BACK: u32 = 20;
const DEEP: &str = "3";
const WALK_DEEP: &str = "8";
const PRUNED: [&str; 7] = [
    "node_modules",
    "bin",
    "obj",
    "target",
    "dist",
    "build",
    ".?*",
];

pub const WITHIN: std::time::Duration = std::time::Duration::from_millis(WITHIN_MS as u64 + 2_000);

async fn printed(command: &Command) -> Option<Vec<String>> {
    let output = Process::run(command).await;
    output.succeeded().then_some(output.lines)
}

async fn git(args: &[&str], cwd: &str) -> Option<Vec<String>> {
    printed(&mozaic_reactor::git::command("git \"$@\"", args, cwd)).await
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
    printed(&Command::new("test", &["-e", path], "/"))
        .await
        .is_some()
}

enum Source {
    Repository(String, Vec<String>),
    Repositories(Vec<(String, Vec<String>)>),
    Nowhere,
}

struct Recent<'a> {
    stream: &'a str,
    turn: u32,
    loaded: Vec<Vec<String>>,
}

impl<'a> Recent<'a> {
    fn new(stream: &'a str, turn: u32) -> Self {
        Self {
            stream,
            turn,
            loaded: Vec::new(),
        }
    }

    fn among(&mut self, path: &str) -> Vec<String> {
        let turns = self.turn.min(TURNS_BACK) + 1;
        let (stream, turn, loaded) = (self.stream, self.turn, &mut self.loaded);
        among_recent(path, turns, |back| {
            while loaded.len() <= back as usize {
                loaded.push(touched(stream, turn - loaded.len() as u32));
            }
            loaded[back as usize].clone()
        })
    }
}

fn pruning() -> Vec<String> {
    let mut args = vec!["(".to_owned()];
    for (at, name) in PRUNED.iter().enumerate() {
        if at > 0 {
            args.push("-o".to_owned());
        }
        args.extend(["-name".to_owned(), (*name).to_owned()]);
    }
    args.extend([")".to_owned(), "-prune".to_owned()]);
    args
}

async fn found_by_find(folder: &str, depth: &str, tail: &[String]) -> Vec<String> {
    let mut args: Vec<String> = [folder, "-mindepth", "1", "-maxdepth", depth]
        .map(str::to_owned)
        .into();
    args.extend(tail.iter().cloned());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    printed(&Command::new("find", &args, folder))
        .await
        .unwrap_or_default()
}

async fn repositories_inside(folder: &str) -> Vec<String> {
    let mut tail: Vec<String> = ["-name", ".git", "-prune", "-print", "-o"]
        .map(str::to_owned)
        .into();
    tail.extend(pruning());
    let lines = found_by_find(folder, DEEP, &tail).await;
    repository_roots(&lines)
}

async fn tracked_in(root: &str) -> Option<Vec<String>> {
    git(
        &["ls-files", "--cached", "--others", "--exclude-standard"],
        root,
    )
    .await
}

async fn listed(folder: &str) -> Source {
    if let Some(root) = git(&["rev-parse", "--show-toplevel"], folder)
        .await
        .and_then(|lines| lines.into_iter().next())
    {
        let mut tracked = tracked_in(&root).await.unwrap_or_default();
        tracked.truncate(LISTED);
        return Source::Repository(root, tracked);
    }
    let mut repositories = Vec::new();
    let mut room = LISTED;
    let roots = repositories_inside(folder).await;
    for chunk in roots.chunks(AT_ONCE) {
        let listings = future::join_all(chunk.iter().map(|root| tracked_in(root))).await;
        for (root, listing) in chunk.iter().zip(listings) {
            let Some(mut tracked) = listing else {
                continue;
            };
            tracked.truncate(room);
            room -= tracked.len();
            repositories.push((root.clone(), tracked));
        }
        if room == 0 {
            break;
        }
    }
    if repositories.is_empty() {
        Source::Nowhere
    } else {
        Source::Repositories(repositories)
    }
}

fn glob_escaped(name: &str) -> String {
    name.chars()
        .flat_map(|letter| {
            let escape = matches!(letter, '*' | '?' | '[' | '\\');
            escape.then_some('\\').into_iter().chain(Some(letter))
        })
        .collect()
}

async fn walked(path: &str, folder: &str) -> Vec<String> {
    let Some(name) = path.rsplit('/').next().filter(|name| !skipped(name)) else {
        return Vec::new();
    };
    let mut tail = pruning();
    tail.extend(
        ["-o", "-type", "f", "-name"]
            .map(str::to_owned)
            .into_iter()
            .chain([glob_escaped(name), "-print".to_owned()]),
    );
    let lines = found_by_find(folder, WALK_DEEP, &tail).await;
    let inside = relative_to(folder, &lines);
    let root = folder.trim_end_matches('/');
    let found = if path.starts_with('/') {
        moved(path, root, &inside).into_iter().collect()
    } else {
        among_tracked(path, folder, root, &inside)
    };
    ranked(folder, found)
}

async fn search(
    path: &str,
    recent: &mut Recent<'_>,
    folder: &str,
    source: &mut Option<Source>,
) -> Vec<String> {
    let found = recent.among(path);
    if !found.is_empty() {
        return found;
    }
    let here = in_folder(path, folder);
    if exists(&here).await {
        return vec![here];
    }
    if source.is_none() {
        *source = Some(listed(folder).await);
    }
    let found = match source.as_ref() {
        Some(Source::Repository(root, tracked)) => {
            return if path.starts_with('/') {
                moved(path, root, tracked).into_iter().collect()
            } else {
                among_tracked(path, folder, root, tracked)
            };
        }
        Some(Source::Repositories(repositories)) => among_repositories(path, folder, repositories),
        _ => Vec::new(),
    };
    if found.is_empty() {
        walked(path, folder).await
    } else {
        found
    }
}

async fn search_one(stream: &str, text: &str, folder: &str, turn: u32, home: &str) -> Vec<String> {
    let Some(path) = wanted(text, home) else {
        return Vec::new();
    };
    search(&path, &mut Recent::new(stream, turn), folder, &mut None).await
}

async fn search_each(
    stream: &str,
    texts: &[String],
    folder: &str,
    turn: u32,
    home: &str,
) -> Vec<Option<String>> {
    let mut recent = Recent::new(stream, turn);
    let mut source = None;
    let mut resolved = Vec::new();
    for text in texts {
        let found = match wanted(text, home) {
            Some(path) => search(&path, &mut recent, folder, &mut source).await,
            None => Vec::new(),
        };
        resolved.push(closest(folder, found));
    }
    resolved
}

pub async fn find(
    stream: &str,
    text: &str,
    folder: &str,
    turn: u32,
    home: &str,
) -> Result<Vec<String>, String> {
    let searching = search_one(stream, text, folder, turn, home);
    within(searching).await
}

pub async fn find_closest(
    stream: &str,
    texts: &[String],
    folder: &str,
    turn: u32,
    home: &str,
) -> Vec<Option<String>> {
    let searching = search_each(stream, texts, folder, turn, home);
    within(searching)
        .await
        .unwrap_or_else(|_| vec![None; texts.len()])
}

async fn within<T>(searching: impl std::future::Future<Output = T>) -> Result<T, String> {
    let timeout = mozaic_reactor::sleep(WITHIN_MS);
    pin_mut!(searching, timeout);
    match future::select(searching, timeout).await {
        Either::Left((found, _)) => Ok(found),
        Either::Right(_) => Err("Looking for that file took too long".to_owned()),
    }
}
