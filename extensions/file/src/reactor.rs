use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};

use mozaic_reactor::{Command, FolderWatch, Process, Restarted, Showing, Watch};
use mozaic_ui::{Action, TreeNode};
use mozaic_wit_json::{Answer, Event, U64};
use serde_json::json;

use crate::browse::{branch, short};
use crate::changes;
use crate::finding;
use crate::listings::{self, Listings, Stamp};
use crate::mozaic_file::{
    Append, AppendNote, AppendNoteReply, AppendReply, CloseFile, CloseFileReply, ContentRef, File,
    FileChanged, FileClosed, FileKept, FileOpened, FilePreviewed, FileSaved, FindFiles,
    FindFilesReply, FolderOpened, FolderPath, FoldersChanged, FollowRename, FollowRenameReply,
    Image, ImageReply, Keep, KeepReply, ListFolder, ListFolderReply, Load, LoadReply, Loaded,
    NewFile, NewFileReply, NewFolder, NewFolderReply, NotesPath, NotesPathReply, Open, OpenAt,
    OpenAtReply, OpenFile, OpenFileReply, OpenFolder, OpenFolderReply, OpenPath, OpenPathReply,
    OpenReply, OpenedFile, OpensAs, PACKAGE, Previewing, PutBack, PutBackReply, Reactor, Rename,
    RenameReply, Reveal, RevealReply, Save, SaveReply, Search, SearchFinished, SearchReply,
    SearchStarted, SetView, SetViewReply, Settings, Show, ShowReply, Table, TableReply, Trash,
    TrashReply, View, ViewChanged,
};
use crate::search;
use crate::{SHORTEST_SEARCH, TEXT, is_image};

const LISTED_AT_MOST: usize = 2_000;
const READ_AT_MOST: usize = 4_000;
const LOOKING_WITHIN: Duration = Duration::from_secs(10);
const FINDING_WITHIN: Duration = Duration::from_secs(20);
const LISTING_FOR: Duration = Duration::from_secs(10);
const LINKS: &str = r#"for each; do if [ -d "$each" ]; then kind=folder; else kind=file; fi; printf '%s\t%s\n' "$kind" "$(readlink "$each")"; done"#;
const SEARCHING_FOR: Duration = Duration::from_secs(20);
const SEARCH_WITHIN: Duration = Duration::from_secs(30);
const IMAGE: &str = "image";
const TRASH: &str = "/usr/bin/trash";
const FINDER: &str = "/usr/bin/open";
const HANDING_OVER_WITHIN: Duration = Duration::from_secs(30);
const LARGEST_IMAGE: u64 = 20 << 20;

type Watched = Rc<RefCell<HashMap<String, (String, u64, Watch)>>>;
type Followed = Rc<RefCell<Listings>>;
type Searching = Rc<RefCell<HashMap<String, (u64, Option<Process>)>>>;
type Recorded = Rc<RefCell<HashMap<String, (String, Option<String>)>>>;

#[derive(Default)]
pub struct Files {
    watched: Watched,
    listings: Followed,
    roots: HashMap<String, FolderWatch>,
    searching: Searching,
    searches: u64,
    recorded: Recorded,
}

fn modified(path: &str) -> Result<u64, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("couldn't read {path}: {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{path} isn't a file"));
    }
    Ok(metadata
        .modified()
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |at| u64::try_from(at.as_millis()).unwrap_or(u64::MAX)))
}

fn openable(path: &str) -> Result<(), String> {
    if !path.starts_with('/') {
        return Err(format!("{path} isn't an absolute path"));
    }
    modified(path).map(drop)
}

fn openable_folder(path: &str) -> Result<(), String> {
    if !path.starts_with('/') {
        return Err(format!("{path} isn't an absolute path"));
    }
    if !Path::new(path).is_dir() {
        return Err(format!("{path} isn't a folder"));
    }
    Ok(())
}

fn keep(bytes: &[u8]) -> Result<ContentRef, String> {
    keep_as(TEXT, bytes)
}

fn keep_as(kind: &str, bytes: &[u8]) -> Result<ContentRef, String> {
    mozaic_reactor::content::put(kind, bytes)
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("couldn't read {path}: {error}"))
}

fn loaded(path: &str) -> Result<Loaded, String> {
    let at = modified(path)?;
    Ok(Loaded {
        content: keep(&read(path)?)?,
        modified: U64(at),
    })
}

fn appended(path: &str, text: &str) -> Result<(), String> {
    let file = Path::new(path);
    if !file.is_absolute() {
        return Err(format!("“{path}” isn't a full path"));
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("making {}: {error}", folder.display()))?;
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut opened| std::io::Write::write_all(&mut opened, text.as_bytes()))
        .map_err(|error| format!("adding to {path}: {error}"))
}

fn notes_file(setting: &str, home: &str) -> String {
    let chosen = setting.trim();
    if chosen.is_empty() {
        return format!("{home}/Notes/Mozaic.md");
    }
    chosen
        .strip_prefix("~/")
        .map_or_else(|| chosen.to_owned(), |rest| format!("{home}/{rest}"))
}

fn notes_path() -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME isn't set".to_owned())?;
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    Ok(notes_file(&settings.notes, &home))
}

fn image(path: &str) -> Result<ContentRef, String> {
    if !is_image(path) {
        return Err(format!("{path} isn't an image"));
    }
    openable(path)?;
    let size = std::fs::metadata(path)
        .map_err(|error| format!("couldn't read {path}: {error}"))?
        .len();
    if size > LARGEST_IMAGE {
        return Err(format!("{path} is over {} MB", LARGEST_IMAGE >> 20));
    }
    keep_as(IMAGE, &read(path)?)
}

fn shown(path: String, beside: Option<String>, line: Option<u32>) -> Result<(), String> {
    let showing = Showing {
        key: Some(path.clone()),
        beside,
        line,
    };
    let args = match line {
        Some(_) => json!({ "path": path, "preview": true }),
        None => json!({ "path": path }),
    };
    mozaic_reactor::show_panel(None, &args, showing)
}

fn opens_as() -> View {
    match mozaic_reactor::settings_or(Settings::defaults).opens_as {
        OpensAs::Read => View::Read,
        OpensAs::Edit => View::Edit,
    }
}

fn previews() -> bool {
    mozaic_reactor::settings_or(Settings::defaults).preview
}

fn opened(stream: &str) -> Result<OpenedFile, String> {
    mozaic_reactor::query(stream, &File {})?.ok_or_else(|| "this panel has no file open".to_owned())
}

async fn watching(watched: Watched, stream: String, watch: Watch) {
    while watch.changed().await {
        let Some((path, known, _)) = watched.borrow().get(&stream).cloned() else {
            return;
        };
        let Ok(now) = modified(&path) else {
            continue;
        };
        if now == known {
            continue;
        }
        if let Some(entry) = watched.borrow_mut().get_mut(&stream) {
            entry.1 = now;
        }
        if let Err(reason) = mozaic_reactor::live(&stream, &FileChanged { modified: U64(now) }) {
            eprintln!("couldn't say {path} changed: {reason}");
        }
    }
}

async fn following(listings: Followed, root: String, watch: FolderWatch) {
    while let Some(changed) = watch.changes().await {
        let due = listings.borrow_mut().due(&root, &changed, listings::stamp);
        for (stream, folders) in due {
            if let Err(reason) = mozaic_reactor::live(&stream, &FoldersChanged { folders }) {
                eprintln!("couldn't say what changed in {root}: {reason}");
            }
        }
    }
}

impl Files {
    fn follow(&mut self, stream: &str, folder: &str, stamp: Stamp) {
        let watching = self.listings.borrow_mut().listed(stream, folder, stamp);
        for root in watching.stop {
            if let Some(watch) = self.roots.remove(&root) {
                watch.stop();
            }
        }
        if let Some(root) = watching.start {
            let watch = FolderWatch::start(&root);
            self.roots.insert(root.clone(), watch);
            mozaic_reactor::spawn(following(Rc::clone(&self.listings), root, watch));
        }
    }

    fn watch(&self, stream: &str, path: &str, at: u64) {
        let mut watched = self.watched.borrow_mut();
        if let Some(seen) = watched.get_mut(stream)
            && seen.0 == path
        {
            seen.1 = at;
            return;
        }
        drop(watched);
        self.watch_anew(stream, path, at);
    }

    fn watch_anew(&self, stream: &str, path: &str, at: u64) {
        let mut watched = self.watched.borrow_mut();
        if let Some((_, _, watch)) = watched.remove(stream) {
            watch.stop();
        }
        let watch = Watch::start(path);
        watched.insert(stream.to_owned(), (path.to_owned(), at, watch));
        let watching = watching(Rc::clone(&self.watched), stream.to_owned(), watch);
        mozaic_reactor::spawn(watching);
    }

    fn put_back_now(&self, stream: &str, content: &ContentRef) -> Result<Loaded, String> {
        let file = opened(stream)?;
        changes::put_back(&file.path, &mozaic_reactor::content::read(content)?)?;
        let at = modified(&file.path)?;
        self.watch_anew(stream, &file.path, at);
        Ok(Loaded {
            content: content.clone(),
            modified: U64(at),
        })
    }

    fn save_now(
        &self,
        stream: &str,
        content: &ContentRef,
        base: Option<&str>,
    ) -> Result<Loaded, String> {
        let file = opened(stream)?;
        if !Path::new(&file.path).is_file() {
            return Err(format!(
                "{} was moved or deleted, so it wasn't saved",
                file.path
            ));
        }
        if let Some(base) = base
            && keep(&read(&file.path)?)?.hash != base
        {
            return Err(format!(
                "{} changed on disk since you started editing it",
                file.path
            ));
        }
        let bytes = mozaic_reactor::content::read(content)?;
        std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&file.path)
            .and_then(|mut opened| std::io::Write::write_all(&mut opened, &bytes))
            .map_err(|error| format!("couldn't save {}: {error}", file.path))?;
        let at = modified(&file.path)?;
        self.watch(stream, &file.path, at);
        Ok(Loaded {
            content: content.clone(),
            modified: U64(at),
        })
    }
}

#[derive(Clone)]
struct Listed {
    name: String,
    folder: bool,
    link: bool,
    target: Option<String>,
}

fn resolved(folder: &str, target: &Path) -> String {
    let mut path = PathBuf::new();
    for part in Path::new(folder).join(target).components() {
        match part {
            Component::ParentDir => {
                path.pop();
            }
            Component::CurDir => {}
            other => path.push(other),
        }
    }
    path.display().to_string()
}

fn within(folder: &str, name: &str) -> String {
    if folder.ends_with('/') {
        format!("{folder}{name}")
    } else {
        format!("{folder}/{name}")
    }
}

fn node(folder: &str, beside: Option<&str>, listed: Listed) -> TreeNode {
    let Listed {
        name,
        folder: is_folder,
        link,
        target,
    } = listed;
    let inside = within(folder, &name);
    let target = target.unwrap_or_else(|| inside.clone());
    let hidden = name.starts_with('.').then_some(true);
    let link = link.then_some(true);
    if is_folder {
        return TreeNode {
            label: name,
            action: None,
            branch: Some(branch(&target, beside)),
            path: Some(inside),
            hidden,
            link,
            opens: None,
        };
    }
    TreeNode {
        action: Some(Action {
            label: format!("Open {name}"),
            request: format!("{PACKAGE}/open"),
            payload: json!({ "path": target, "beside": beside }).to_string(),
            strm: None,
            confirm: None,
            emphasis: None,
            icon: None,
            hint: None,
        }),
        opens: Some(target),
        label: name,
        branch: None,
        path: Some(inside),
        hidden,
        link,
    }
}

fn nodes(
    folder: &str,
    beside: Option<&str>,
    mut entries: Vec<Listed>,
    unseen: bool,
    left_out: &[String],
) -> Vec<TreeNode> {
    entries.retain(|entry| !left_out.contains(&entry.name));
    entries.sort_by_cached_key(|entry| (!entry.folder, entry.name.to_lowercase()));
    let more = entries.len().saturating_sub(LISTED_AT_MOST);
    entries.truncate(LISTED_AT_MOST);
    let mut listed: Vec<TreeNode> = entries
        .into_iter()
        .map(|entry| node(folder, beside, entry))
        .collect();
    if more > 0 || unseen {
        listed.push(TreeNode {
            label: if unseen {
                "and more".to_owned()
            } else {
                format!("and {more} more")
            },
            action: None,
            branch: None,
            path: None,
            hidden: None,
            link: None,
            opens: None,
        });
    }
    listed
}

fn unread(entries: &[Listed]) -> Vec<String> {
    entries
        .iter()
        .filter(|entry| entry.link && entry.target.is_none())
        .map(|entry| entry.name.clone())
        .collect()
}

fn links_read(entries: &mut [Listed], folder: &str, names: &[String], printed: &str) {
    for (name, line) in names.iter().zip(printed.lines()) {
        let Some((kind, target)) = line.split_once('\t') else {
            continue;
        };
        if let Some(entry) = entries.iter_mut().find(|entry| entry.name == *name) {
            entry.folder = kind == "folder";
            entry.target = (!target.is_empty()).then(|| resolved(folder, Path::new(target)));
        }
    }
}

async fn read_links(folder: &str, entries: &mut [Listed]) {
    let names = unread(entries);
    let args: Vec<&str> = ["-c", LINKS, "sh"]
        .into_iter()
        .chain(names.iter().map(String::as_str))
        .collect();
    let output = Process::run(&Command::new("/bin/sh", &args, folder)).await;
    links_read(entries, folder, &names, &output.text());
}

async fn files_under(
    folder: &str,
    left_out: &[String],
    show_hidden: bool,
) -> Result<ContentRef, String> {
    let process = Process::start(&finding::command(folder, left_out, show_hidden));
    mozaic_reactor::spawn(stop_if_slow(process));
    let mut listing = Vec::new();
    while let Some(chunk) = process.read().await {
        listing.extend(chunk);
    }
    let shown = short(folder, &std::env::var("HOME").unwrap_or_default());
    match process.exited().await {
        Some(0) => keep(&listing),
        Some(finding::TOO_MANY) => Err(format!("Too many files to search in {shown}")),
        None => Err(format!("Listing the files in {shown} took too long")),
        Some(_) => Err(format!("couldn't list the files in {shown}")),
    }
}

async fn stop_if_slow(process: Process) {
    mozaic_reactor::sleep(u32::try_from(LISTING_FOR.as_millis()).unwrap_or(u32::MAX)).await;
    if process.exit_code().is_none() {
        process.kill();
    }
}

fn roots_kept() -> Result<Vec<String>, String> {
    let workspaces =
        mozaic_reactor::query(mozaic_workspace::PACKAGE, &mozaic_workspace::Workspaces {})
            .map_err(|error| format!("couldn't check your workspaces' folders: {error}"))?;
    Ok(workspaces
        .into_iter()
        .flat_map(|workspace| workspace.folders)
        .chain(std::env::var("HOME").ok())
        .collect())
}

async fn handed_over(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Process::run(&Command::new(program, args, "/")).await;
    if output.succeeded() {
        Ok(())
    } else {
        Err(output.tail(3))
    }
}

async fn trashed(path: &str) -> Result<(), String> {
    let refused =
        |why: &str| format!("couldn't move {path} to the Trash. Nothing was deleted. {why}");
    handed_over(TRASH, &[path])
        .await
        .map_err(|why| refused(&why))?;
    match std::fs::symlink_metadata(path) {
        Ok(_) => Err(refused("It is still there.")),
        Err(_) => Ok(()),
    }
}

async fn revealed(path: &str) -> Result<(), String> {
    handed_over(FINDER, &["-R", path])
        .await
        .map_err(|why| format!("couldn't show {path} in Finder: {why}"))
}

fn later<R, W>(id: String, work: W) -> Result<Answer<R::Reply>, String>
where
    R: mozaic_wit_json::Request + 'static,
    R::Reply: From<Result<(), String>>,
    W: Future<Output = Result<(), String>> + 'static,
{
    mozaic_reactor::spawn(async move {
        let reply = R::Reply::from(work.await);
        if let Err(reason) = mozaic_reactor::reply::<R>(&id, &reply) {
            eprintln!("couldn't answer {id}: {reason}");
        }
    });
    Ok(Answer::Later(HANDING_OVER_WITHIN))
}

fn moved(path: &str, from: &str, to: &str) -> Option<String> {
    let rest = path.strip_prefix(from)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{to}{rest}"))
}

struct Outcome {
    places: Vec<mozaic_ui::CodePlace>,
    cut: bool,
    problem: Option<String>,
}

fn current(searching: &Searching, stream: &str, search: u64) -> bool {
    searching
        .borrow()
        .get(stream)
        .is_some_and(|(latest, _)| *latest == search)
}

async fn stop_after(process: Process, wait: Duration) {
    mozaic_reactor::sleep(u32::try_from(wait.as_millis()).unwrap_or(u32::MAX)).await;
    if process.exit_code().is_none() {
        process.kill();
    }
}

async fn searched_in(process: Process) -> (Vec<u8>, Option<i32>) {
    mozaic_reactor::spawn(stop_after(process, SEARCHING_FOR));
    let mut output = Vec::new();
    while let Some(chunk) = process.read().await {
        output.extend(chunk);
    }
    (output, process.exited().await)
}

fn record_found(
    recorded: &Recorded,
    stream: &str,
    id: &str,
    text: String,
    outcome: Outcome,
) -> Result<(), String> {
    let finished = SearchFinished {
        files: search::by_file(outcome.places),
        cut: outcome.cut,
        problem: outcome.problem,
    };
    let found = Some(serde_json::to_string(&finished).map_err(|error| error.to_string())?);
    let before = recorded
        .borrow_mut()
        .insert(stream.to_owned(), (text.clone(), found.clone()));
    if before == Some((text, found)) {
        return Ok(());
    }
    mozaic_reactor::emit(stream, &finished, Some(id))
}

async fn searched(
    searching: &Searching,
    stream: &str,
    search: u64,
    folders: &[String],
    text: &str,
) -> Option<Outcome> {
    let Settings {
        left_out,
        show_hidden,
        ..
    } = mozaic_reactor::settings_or(Settings::defaults);
    let mut outcome = Outcome {
        places: Vec::new(),
        cut: false,
        problem: None,
    };
    let mut seen = std::collections::HashSet::new();
    for folder in folders.iter().filter(|folder| Path::new(folder).is_dir()) {
        if !current(searching, stream, search) {
            return None;
        }
        let process = Process::start(&search::command(folder, text, &left_out, show_hidden));
        searching
            .borrow_mut()
            .insert(stream.to_owned(), (search, Some(process)));
        let (output, code) = searched_in(process).await;
        if !current(searching, stream, search) {
            return None;
        }
        match code {
            Some(0) => {}
            Some(search::NO_GIT) => outcome.problem = Some("Searching needs git".to_owned()),
            _ => outcome.cut = true,
        }
        let found = search::parsed(folder, text, &output);
        outcome.cut |= found.cut;
        outcome.places.extend(
            found
                .places
                .into_iter()
                .filter(|place| seen.insert((place.path.clone(), place.line))),
        );
        if outcome.places.len() >= search::MOST_PLACES {
            outcome.cut |= outcome.places.len() > search::MOST_PLACES;
            outcome.places.truncate(search::MOST_PLACES);
            break;
        }
    }
    if outcome.places.is_empty() && outcome.cut && outcome.problem.is_none() {
        outcome.problem = Some("Searching took too long".to_owned());
    }
    Some(outcome)
}

fn listed(path: &str) -> Result<(Vec<Listed>, bool), String> {
    let mut reading =
        std::fs::read_dir(path).map_err(|error| format!("couldn't read {path}: {error}"))?;
    let mut entries = Vec::new();
    for entry in reading.by_ref().take(READ_AT_MOST) {
        let entry = entry.map_err(|error| format!("couldn't read {path}: {error}"))?;
        let file_type = entry.file_type().ok();
        let link = file_type.is_some_and(|kind| kind.is_symlink());
        let at = entry.path();
        entries.push(Listed {
            name: entry.file_name().to_string_lossy().into_owned(),
            folder: if link {
                std::fs::metadata(&at).is_ok_and(|metadata| metadata.is_dir())
            } else {
                file_type.is_some_and(|kind| kind.is_dir())
            },
            link,
            target: link
                .then(|| std::fs::read_link(&at).ok())
                .flatten()
                .map(|target| resolved(path, &target)),
        });
    }
    Ok((entries, reading.next().is_some()))
}

impl Reactor for Files {
    fn open(&mut self, event: Event<Open>) -> Result<Answer<OpenReply>, String> {
        let Open { path, beside } = event.payload;
        if let Err(value) = openable(&path) {
            return Ok(Answer::Now(OpenReply::Err { value }));
        }
        shown(path, beside, None)?;
        Ok(Answer::Now(OpenReply::Ok { value: () }))
    }

    fn show(&mut self, event: Event<Show>) -> Result<Answer<ShowReply>, String> {
        let Event {
            stream, payload, ..
        } = event;
        if let Err(value) = openable(&payload.path) {
            return Ok(Answer::Now(ShowReply::Err { value }));
        }
        shown(payload.path, Some(stream), None)?;
        Ok(Answer::Now(ShowReply::Ok { value: () }))
    }

    fn open_at(&mut self, event: Event<OpenAt>) -> Result<Answer<OpenAtReply>, String> {
        let Event {
            stream, payload, ..
        } = event;
        let OpenAt { path, line } = payload;
        if let Err(value) = openable(&path) {
            return Ok(Answer::Now(OpenAtReply::Err { value }));
        }
        shown(path, Some(stream), Some(line))?;
        Ok(Answer::Now(OpenAtReply::Ok { value: () }))
    }

    fn open_file(&mut self, event: Event<OpenFile>) -> Result<Answer<OpenFileReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = openable(&payload.path) {
            return Ok(Answer::Now(OpenFileReply::Err { value }));
        }
        let file = FileOpened {
            file: OpenedFile {
                path: payload.path,
                view: payload.view,
            },
        };
        mozaic_reactor::emit(&stream, &file, Some(&id))?;
        Ok(Answer::Now(OpenFileReply::Ok { value: () }))
    }

    fn open_path(&mut self, event: Event<OpenPath>) -> Result<Answer<OpenPathReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = openable(&payload.path) {
            return Ok(Answer::Now(OpenPathReply::Err { value }));
        }
        let file = OpenedFile {
            path: payload.path,
            view: payload.view.unwrap_or_else(opens_as),
        };
        if payload.preview == Some(true) && previews() {
            mozaic_reactor::emit(&stream, &FilePreviewed { file }, Some(&id))?;
        } else {
            mozaic_reactor::emit(&stream, &FileOpened { file }, Some(&id))?;
        }
        Ok(Answer::Now(OpenPathReply::Ok { value: () }))
    }

    fn open_folder(&mut self, event: Event<OpenFolder>) -> Result<Answer<OpenFolderReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = openable_folder(&payload.path) {
            return Ok(Answer::Now(OpenFolderReply::Err { value }));
        }
        let folder = FolderOpened {
            folder: payload.path,
        };
        mozaic_reactor::emit(&stream, &folder, Some(&id))?;
        Ok(Answer::Now(OpenFolderReply::Ok { value: () }))
    }

    fn keep(&mut self, event: Event<Keep>) -> Result<Answer<KeepReply>, String> {
        let Event { id, stream, .. } = event;
        if mozaic_reactor::query(&stream, &Previewing {})? {
            let path = opened(&stream)?.path;
            mozaic_reactor::emit(&stream, &FileKept { path }, Some(&id))?;
        }
        Ok(Answer::Now(KeepReply::Ok { value: () }))
    }

    fn load(&mut self, event: Event<Load>) -> Result<Answer<LoadReply>, String> {
        let stream = event.stream;
        let result = opened(&stream).and_then(|file| {
            let now = loaded(&file.path)?;
            self.watch(&stream, &file.path, now.modified.0);
            Ok(now)
        });
        Ok(Answer::Now(match result {
            Ok(value) => LoadReply::Ok { value },
            Err(value) => LoadReply::Err { value },
        }))
    }

    fn save(&mut self, event: Event<Save>) -> Result<Answer<SaveReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        Ok(Answer::Now(
            match self.save_now(&stream, &payload.content, payload.base.as_deref()) {
                Ok(value) => {
                    let saved = FileSaved {
                        content: payload.content,
                    };
                    mozaic_reactor::emit(&stream, &saved, Some(&id))?;
                    SaveReply::Ok { value }
                }
                Err(value) => SaveReply::Err { value },
            },
        ))
    }

    fn set_view(&mut self, event: Event<SetView>) -> Result<Answer<SetViewReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = opened(&stream) {
            return Ok(Answer::Now(SetViewReply::Err { value }));
        }
        mozaic_reactor::emit(&stream, &ViewChanged { view: payload.view }, Some(&id))?;
        Ok(Answer::Now(SetViewReply::Ok { value: () }))
    }

    fn image(&mut self, event: Event<Image>) -> Result<Answer<ImageReply>, String> {
        let reply = match image(&event.payload.path) {
            Ok(value) => ImageReply::Ok { value },
            Err(value) => ImageReply::Err { value },
        };
        Ok(Answer::Now(reply))
    }

    fn table(&mut self, event: Event<Table>) -> Result<Answer<TableReply>, String> {
        let Table { path, content } = event.payload;
        let reply = mozaic_reactor::content::read(&content).and_then(|bytes| {
            let (head, cut) = crate::table::head(&bytes);
            String::from_utf8(head.to_vec())
                .map_err(|_| format!("{path} isn't text"))
                .map(|text| crate::table::table(&path, &text, cut))
        });
        Ok(Answer::Now(match reply {
            Ok(value) => TableReply::Ok { value },
            Err(value) => TableReply::Err { value },
        }))
    }

    fn append(&mut self, event: Event<Append>) -> Result<Answer<AppendReply>, String> {
        let Append { path, text } = event.payload;
        let reply = match appended(&path, &text) {
            Ok(()) => AppendReply::Ok { value: () },
            Err(value) => AppendReply::Err { value },
        };
        Ok(Answer::Now(reply))
    }

    fn append_note(&mut self, event: Event<AppendNote>) -> Result<Answer<AppendNoteReply>, String> {
        let added = notes_path().and_then(|path| {
            appended(&path, &event.payload.text)?;
            Ok(path)
        });
        Ok(Answer::Now(added.into()))
    }

    fn notes_path(&mut self, _event: Event<NotesPath>) -> Result<Answer<NotesPathReply>, String> {
        Ok(Answer::Now(notes_path().into()))
    }

    fn list_folder(&mut self, event: Event<ListFolder>) -> Result<Answer<ListFolderReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let ListFolder { path, beside } = payload;
        let left_out = mozaic_reactor::settings_or(Settings::defaults).left_out;
        let stamp = listings::stamp(&path);
        let (mut entries, unseen) = match listed(&path) {
            Ok(read) => read,
            Err(value) => return Ok(Answer::Now(ListFolderReply::Err { value })),
        };
        self.follow(&stream, &path, stamp);
        if unread(&entries).is_empty() {
            let value = nodes(&path, beside.as_deref(), entries, unseen, &left_out);
            return Ok(Answer::Now(ListFolderReply::Ok { value }));
        }
        mozaic_reactor::spawn(async move {
            read_links(&path, &mut entries).await;
            let value = nodes(&path, beside.as_deref(), entries, unseen, &left_out);
            if let Err(reason) =
                mozaic_reactor::reply::<ListFolder>(&id, &ListFolderReply::Ok { value })
            {
                eprintln!("couldn't list {path}: {reason}");
            }
        });
        Ok(Answer::Later(LOOKING_WITHIN))
    }

    fn find_files(&mut self, event: Event<FindFiles>) -> Result<Answer<FindFilesReply>, String> {
        let Event { id, payload, .. } = event;
        let FindFiles { folder } = payload;
        if !Path::new(&folder).is_dir() {
            return Ok(Answer::Now(FindFilesReply::Err {
                value: format!("{folder} isn't a folder"),
            }));
        }
        let Settings {
            left_out,
            show_hidden,
            ..
        } = mozaic_reactor::settings_or(Settings::defaults);
        mozaic_reactor::spawn(async move {
            let reply = match files_under(&folder, &left_out, show_hidden).await {
                Ok(value) => FindFilesReply::Ok { value },
                Err(value) => FindFilesReply::Err { value },
            };
            if let Err(reason) = mozaic_reactor::reply::<FindFiles>(&id, &reply) {
                eprintln!("couldn't list the files in {folder}: {reason}");
            }
        });
        Ok(Answer::Later(FINDING_WITHIN))
    }

    fn put_back(&mut self, event: Event<PutBack>) -> Result<Answer<PutBackReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        Ok(Answer::Now(
            match self.put_back_now(&stream, &payload.content) {
                Ok(value) => {
                    let saved = FileSaved {
                        content: payload.content,
                    };
                    mozaic_reactor::emit(&stream, &saved, Some(&id))?;
                    PutBackReply::Ok { value }
                }
                Err(value) => PutBackReply::Err { value },
            },
        ))
    }

    fn new_file(&mut self, event: Event<NewFile>) -> Result<Answer<NewFileReply>, String> {
        let NewFile { folder, name } = event.payload;
        Ok(Answer::Now(changes::new_file(&folder, &name).into()))
    }

    fn new_folder(&mut self, event: Event<NewFolder>) -> Result<Answer<NewFolderReply>, String> {
        let NewFolder { folder, name } = event.payload;
        Ok(Answer::Now(changes::new_folder(&folder, &name).into()))
    }

    fn rename(&mut self, event: Event<Rename>) -> Result<Answer<RenameReply>, String> {
        let Rename { path, name } = event.payload;
        let renamed = roots_kept().and_then(|roots| changes::rename(&path, &name, &roots));
        Ok(Answer::Now(renamed.into()))
    }

    fn trash(&mut self, event: Event<Trash>) -> Result<Answer<TrashReply>, String> {
        let Event { id, payload, .. } = event;
        let Trash { path } = payload;
        if let Err(value) = roots_kept().and_then(|roots| changes::trashable(&path, &roots)) {
            return Ok(Answer::Now(TrashReply::Err { value }));
        }
        later::<Trash, _>(id, async move { trashed(&path).await })
    }

    fn reveal(&mut self, event: Event<Reveal>) -> Result<Answer<RevealReply>, String> {
        let Event { id, payload, .. } = event;
        let Reveal { path } = payload;
        if !path.starts_with('/') || std::fs::symlink_metadata(&path).is_err() {
            return Ok(Answer::Now(RevealReply::Err {
                value: format!("couldn't find {path}"),
            }));
        }
        later::<Reveal, _>(id, async move { revealed(&path).await })
    }

    fn follow_rename(
        &mut self,
        event: Event<FollowRename>,
    ) -> Result<Answer<FollowRenameReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let FollowRename { r#from, to } = payload;
        if let Some(file) = mozaic_reactor::query(&stream, &File {})?
            && let Some(path) = moved(&file.path, &r#from, &to)
        {
            let file = OpenedFile {
                path,
                view: file.view,
            };
            if mozaic_reactor::query(&stream, &Previewing {})? {
                mozaic_reactor::emit(&stream, &FilePreviewed { file }, Some(&id))?;
            } else {
                mozaic_reactor::emit(&stream, &FileOpened { file }, Some(&id))?;
            }
        }
        if let Some(folder) = mozaic_reactor::query(&stream, &FolderPath {})?
            && let Some(folder) = moved(&folder, &r#from, &to)
        {
            mozaic_reactor::emit(&stream, &FolderOpened { folder }, Some(&id))?;
        }
        Ok(Answer::Now(FollowRenameReply::Ok { value: () }))
    }

    fn search(&mut self, event: Event<Search>) -> Result<Answer<SearchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Search { folders, text } = payload;
        let text = text.replace(['\n', '\r', '\0'], " ").trim().to_owned();
        self.searches += 1;
        let search = self.searches;
        let before = self
            .searching
            .borrow_mut()
            .insert(stream.clone(), (search, None));
        if let Some((_, Some(process))) = before {
            process.kill();
        }
        let repeated = self
            .recorded
            .borrow()
            .get(&stream)
            .is_some_and(|(last, _)| *last == text);
        if !repeated {
            let started = SearchStarted { text: text.clone() };
            mozaic_reactor::emit(&stream, &started, Some(&id))?;
            self.recorded
                .borrow_mut()
                .insert(stream.clone(), (text.clone(), None));
        }
        if text.len() < SHORTEST_SEARCH {
            return Ok(Answer::Now(SearchReply::Ok { value: () }));
        }
        let searching = Rc::clone(&self.searching);
        let recorded = Rc::clone(&self.recorded);
        mozaic_reactor::spawn(async move {
            if let Some(outcome) = searched(&searching, &stream, search, &folders, &text).await
                && let Err(reason) = record_found(&recorded, &stream, &id, text, outcome)
            {
                eprintln!("couldn't keep what the search found: {reason}");
            }
            let reply = SearchReply::Ok { value: () };
            if let Err(reason) = mozaic_reactor::reply::<Search>(&id, &reply) {
                eprintln!("couldn't answer the search: {reason}");
            }
        });
        Ok(Answer::Later(SEARCH_WITHIN))
    }

    fn close_file(&mut self, event: Event<CloseFile>) -> Result<Answer<CloseFileReply>, String> {
        let closed = self.watched.borrow_mut().remove(&event.stream);
        if let Some((_, _, watch)) = closed {
            watch.stop();
        }
        let path = opened(&event.stream).ok().map(|file| file.path);
        mozaic_reactor::emit(&event.stream, &FileClosed { path }, Some(&event.id))?;
        Ok(Answer::Now(CloseFileReply::Ok { value: () }))
    }
}

impl Restarted for Files {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_go_to_the_file_you_chose_or_to_notes_mozaic_md_at_home() {
        assert_eq!(notes_file("", "/Users/me"), "/Users/me/Notes/Mozaic.md");
        assert_eq!(notes_file(" ~/log.md ", "/Users/me"), "/Users/me/log.md");
        assert_eq!(notes_file("/tmp/notes.md", "/Users/me"), "/tmp/notes.md");
    }

    fn entry(name: &str, folder: bool) -> Listed {
        Listed {
            name: name.to_owned(),
            folder,
            link: false,
            target: None,
        }
    }

    #[test]
    fn a_folder_lists_folders_first_then_files_by_name_leaving_out_what_settings_say() {
        let entries = [
            ("src", true),
            (".git", true),
            ("Docs", true),
            ("b.rs", false),
            ("A.md", false),
            (".env.example", false),
            (".DS_Store", false),
            ("target", true),
        ]
        .map(|(name, folder)| entry(name, folder))
        .to_vec();
        let left_out = [".git", ".DS_Store", "target"].map(ToOwned::to_owned);
        let listed = nodes("/repo", Some("terminal:1"), entries, false, &left_out);
        let names: Vec<(&str, bool, Option<bool>)> = listed
            .iter()
            .map(|node| (node.label.as_str(), node.branch.is_some(), node.hidden))
            .collect();
        assert_eq!(
            names,
            [
                ("Docs", true, None),
                ("src", true, None),
                (".env.example", false, Some(true)),
                ("A.md", false, None),
                ("b.rs", false, None),
            ]
        );
        let docs = listed[0].branch.as_ref().unwrap();
        assert_eq!(docs.request, "mozaic:file/list-folder");
        assert_eq!(
            docs.payload,
            json!({"path": "/repo/Docs", "beside": "terminal:1"}).to_string()
        );
        assert_eq!(listed[0].path.as_deref(), Some("/repo/Docs"));
        assert_eq!(listed[3].path.as_deref(), Some("/repo/A.md"));
        let readme = listed[3].action.as_ref().unwrap();
        assert_eq!(readme.request, "mozaic:file/open");
        assert_eq!(
            readme.payload,
            json!({"path": "/repo/A.md", "beside": "terminal:1"}).to_string()
        );
    }

    #[test]
    fn a_link_is_marked_and_opens_where_it_points() {
        let linked = Listed {
            name: ".zshrc".to_owned(),
            folder: false,
            link: true,
            target: Some(resolved("/Users/me", Path::new("dotfiles/../dots/zshrc"))),
        };
        let shared = Listed {
            name: "shared".to_owned(),
            folder: true,
            link: true,
            target: Some(resolved("/Users/me", Path::new("/Volumes/shared"))),
        };
        let listed = nodes("/Users/me", None, vec![linked, shared], false, &[]);
        assert_eq!(listed[0].label, "shared");
        assert_eq!(listed[0].link, Some(true));
        assert_eq!(listed[0].path.as_deref(), Some("/Users/me/shared"));
        assert_eq!(
            listed[0].branch.as_ref().unwrap().payload,
            json!({"path": "/Volumes/shared", "beside": null}).to_string()
        );
        assert_eq!(listed[1].link, Some(true));
        assert_eq!(listed[1].hidden, Some(true));
        assert_eq!(listed[1].path.as_deref(), Some("/Users/me/.zshrc"));
        assert_eq!(
            listed[1].action.as_ref().unwrap().payload,
            json!({"path": "/Users/me/dots/zshrc", "beside": null}).to_string()
        );
        assert_eq!(listed[0].opens, None);
        assert_eq!(listed[1].opens.as_deref(), Some("/Users/me/dots/zshrc"));
    }

    #[test]
    fn links_the_sandbox_cant_read_are_read_from_what_readlink_printed() {
        let link = |name: &str| Listed {
            link: true,
            ..entry(name, false)
        };
        let mut entries = vec![link("dots"), entry("README.md", false), link(".zshrc")];
        let names = unread(&entries);
        assert_eq!(names, ["dots", ".zshrc"]);
        links_read(
            &mut entries,
            "/Users/me",
            &names,
            "folder\t/Volumes/dots\nfile\tdots/zshrc\n",
        );
        assert!(entries[0].folder);
        assert_eq!(entries[0].target.as_deref(), Some("/Volumes/dots"));
        assert!(!entries[2].folder);
        assert_eq!(entries[2].target.as_deref(), Some("/Users/me/dots/zshrc"));
        assert!(unread(&entries).is_empty());
    }

    #[test]
    fn a_long_folder_lists_its_first_entries_then_how_many_more() {
        let entries = (0..LISTED_AT_MOST + 3)
            .map(|at| entry(&format!("{at:05}.log"), false))
            .collect();
        let listed = nodes("/", None, entries, false, &[]);
        assert_eq!(listed.len(), LISTED_AT_MOST + 1);
        assert_eq!(listed[0].path.as_deref(), Some("/00000.log"));
        let last = listed.last().unwrap();
        assert_eq!(last.label, "and 3 more");
        assert!(last.action.is_none() && last.path.is_none());
    }

    #[test]
    fn a_folder_read_only_in_part_says_there_is_more() {
        let listed = nodes("/", None, vec![entry("a.log", false)], true, &[]);
        assert_eq!(listed.last().unwrap().label, "and more");
        assert_eq!(listed.len(), 2);
    }
}
