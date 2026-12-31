use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mozaic_agent::{Prompt, PromptInNewClaude, PromptInNewClaudeReply, PromptReply, Prompted};
use mozaic_canvas::{DockPanel, DockSide, Docked, UndockPanel};
use mozaic_reactor::{FolderWatch, Restarted, Showing, Watch};
use mozaic_terminal::Cwd;
use mozaic_ui::{Block, Does, Entry, Sent};
use mozaic_ui_shapes::shapes;
use mozaic_wit_json::{Answer, Event, U64, WitResult};
use mozaic_workspace::{
    Panel as WorkspacePanel, PanelAdded, PanelName, PanelNames, PanelRenamed, RemovePanel,
    RemovePanelReply, Workspaces,
};
use serde_json::{Value, json};

use crate::auto::{self, Author, Decision, Press};
use crate::banner::banner;
use crate::design;
use crate::expand::{
    ALLOWED, Asking, Context, ONLY_A_SAMPLE, Terminal, Trust, allowed_key, button_of, draft_key,
    expand, next_key, note_key, unreadable_pictures,
};
use crate::mozaic_sketch::{
    AgentDrawn, Allow, AllowReply, AnswerPress, AnswerPressReply, Asking as AskingRequest,
    AskingReply, Blocks, BlocksReply, BuildPrototype, BuildPrototypeReply, Check, CheckReply,
    Choose, ChooseReply, Close, CloseReply, ContentRef, Decisions, Dismiss, DismissReply, Draft,
    DraftReply, Drawing, Drawn, DropPrototype, DropPrototypeReply, Home, How, Keep, KeepReply, Key,
    LetGo, LetGoReply, Link, LinkReply, Look, LookReply, Maker, Next, NextReply, Noop, NoopReply,
    Note, NoteReply, Open, OpenReply, PACKAGE, PanelPictured, PanelPicturedReply, Pick, PickReply,
    PicksSent, Pictured, PicturedReply, Pressed, PressedReply, Problem, PrototypeEnded,
    PrototypeMenu, PrototypeMenuReply, PrototypeShown, PrototypeStandIns, Reactor, Recent,
    RecentMenu, RecentMenuReply, RecentSketch, Remembered, Reopen, ReopenReply, See, SeePanel,
    SeePanelReply, SeeReply, Send as SendPicks, SendReply, Sent as SentBefore, SentPicks, Settings,
    Show, ShowReply, ShowUnanswered, ShowUnansweredReply, Shown, SketchAsks, SketchChecked,
    SketchDrawn, SketchFile, SketchKept, SketchLetGo, SketchMade, SketchMoved, SketchOpened,
    SketchPictures, SketchesListed, StandInAction, StandInActionReply, StateChanged, StateValue,
    Step, StepReply, Sweep, SweepReply, Taken, TerminalNamed,
};
use crate::names::{file_of, last_name, maker_said, place_address, place_in};
use crate::paths::cleaned;
use crate::picks;
use crate::pictures::Pictures;
use crate::prototype;
use crate::reader::{self, Binding, Read, Where};
use crate::seeing::{self, Seeing, SeeingPanels};
use crate::steps;
use crate::waiting;
use crate::{LARGEST, MOST_BLOCKS, MOST_KEPT, NO_BLOCKS};

const CLOSED_MAKER: &str = picks::CLOSED_LINE;
const DRAWING: &str = "sketch-drawing";
const RECENT: &str = "recent";
const YOURS: &str = "sketches";
const ENDINGS: [&str; 2] = [".sketch.json", ".json"];
const ENDING: &str = ".sketch.json";
const UNTITLED: &str = "sketch";
const LONGEST_NAME: usize = 60;
const MOST_TAKEN: usize = 999;
const RESUMING_APART_MS: u32 = 50;
const MOST_FILES: usize = 100;
const MOST_PROJECTS: usize = 20;
const MOST_SWEPT: usize = 1_000;
const MOST_RECENT_SHOWN: usize = 20;
const DAY_MS: u64 = 86_400_000;
const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 3_600_000;
const TERMINALS_EVERY_MS: u32 = 2_000;
const DOCK_TRIES: u32 = 120;
const DOCK_EVERY_MS: u32 = 250;
const ICON_KEY: &str = "#icon";
const MOST_TERMINALS: usize = 32;
const LONGEST_NOTE: usize = 2_000;
const LONGEST_DRAFT: usize = 5_000;
const SEND_WITHIN: Duration = Duration::from_secs(120);
const PRESS_WITHIN: Duration = Duration::from_secs(90);
const PATH_OR_SKETCH: &str = "give a sketch file's `path`, or a sketch's JSON as `sketch`";
const NOT_BOTH: &str = "give a sketch file's `path` or a sketch's JSON as `sketch`, not both";

thread_local! {
    static GENERATION: Cell<u64> = const { Cell::new(0) };
}

struct Watched {
    path: String,
    drawn: Option<Drawing>,
    watch: Watch,
    generation: u64,
    wants_terminals: bool,
    terminals: Vec<Terminal>,
    looking: bool,
    maker: Option<String>,
}

type Panels = Rc<RefCell<HashMap<String, Watched>>>;
type Kept = Rc<RefCell<HashMap<String, BTreeMap<String, String>>>>;
type Delivered = Rc<RefCell<HashMap<String, Option<SentPicks>>>>;
type Pending = Rc<RefCell<HashMap<String, Asking>>>;
type Questions = Rc<RefCell<HashMap<String, Question>>>;

struct Question {
    path: String,
    asking: Asking,
}

const GONE: &str = "That question was already answered, so nothing ran. Press the button again.";
const NOT_KEPT: &str = "Mozaic doesn't offer Always allow for this";

#[derive(Clone, Default)]
struct Sketches {
    panels: Panels,
    kept: Kept,
    delivered: Delivered,
    asking: Pending,
    questions: Questions,
}

#[derive(Default)]
struct Listings {
    last: HashMap<String, Vec<SketchFile>>,
    watches: HashMap<String, FolderWatch>,
}

type Listed = Rc<RefCell<Listings>>;

#[derive(Default)]
pub struct Sketcher {
    sketches: Sketches,
    seeing: Seeing,
    seeing_panels: SeeingPanels,
    listings: Listed,
}

struct Seen {
    drawing: Drawing,
    notes: Vec<Problem>,
    asks: bool,
    wants_terminals: bool,
    terminals: Vec<Terminal>,
}

struct Setting<'s> {
    remembered: &'s BTreeMap<String, String>,
    terminals: &'s [Terminal],
    home: Home,
    maker: Option<Terminal>,
    maker_gone: bool,
    maker_closed: bool,
    in_steps: bool,
    sent: Option<SentPicks>,
    asking: Option<&'s Asking>,
    read_untrusted: bool,
}

struct Loaded {
    read: Read,
    revision: String,
}

fn env_folder(name: &str) -> Result<PathBuf, String> {
    std::env::var(name)
        .map(PathBuf::from)
        .map_err(|_| format!("{name} isn't set"))
}

fn recent_folder() -> Result<PathBuf, String> {
    env_folder("MOZAIC_EXTENSION_DATA").map(|data| data.join(RECENT))
}

fn yours_folder() -> Result<PathBuf, String> {
    env_folder("MOZAIC_CONFIG_DIR").map(|config| config.join(YOURS))
}

fn located(path: &str, home: Option<&str>) -> Result<String, String> {
    let path = path.trim();
    let expanded = match (path.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => format!("{home}/{rest}"),
        _ => path.to_owned(),
    };
    if !expanded.starts_with('/') {
        return Err(format!("“{path}” isn't a full path"));
    }
    Ok(cleaned(Path::new(&expanded)).display().to_string())
}

fn located_here(path: &str) -> Result<String, String> {
    located(path, std::env::var("HOME").ok().as_deref())
}

const PANEL_ID: &str = "panel:";
const OPEN_LISTED: usize = 8;

fn panel_id(asked: &str) -> String {
    if asked.contains(':') {
        asked.to_owned()
    } else {
        format!("{PANEL_ID}{asked}")
    }
}

fn file_named(path: &str, name: &str) -> bool {
    let file = Path::new(path)
        .file_name()
        .and_then(|file| file.to_str())
        .unwrap_or_default();
    let bare = |text: &str| text.trim_end_matches(".sketch.json").to_lowercase();
    bare(file) == bare(name)
}

fn open_sketch(asked: &str, open: &[(String, String)]) -> Option<String> {
    let panel = panel_id(asked);
    let mut named: Vec<&String> = open
        .iter()
        .filter(|(_, path)| file_named(path, asked))
        .map(|(_, path)| path)
        .collect();
    named.sort();
    named.dedup();
    open.iter()
        .find(|(id, _)| *id == panel)
        .map(|(_, path)| path)
        .or(match named.as_slice() {
            [only] => Some(*only),
            _ => None,
        })
        .cloned()
}

fn not_open(asked: &str, open: &[(String, String)]) -> String {
    let mut paths: Vec<&str> = open.iter().map(|(_, path)| path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    let listed = if paths.is_empty() {
        "No sketch is open; show one with `sketch_show` first".to_owned()
    } else {
        format!(
            "Open now: {}",
            paths[..paths.len().min(OPEN_LISTED)].join(", ")
        )
    };
    format!(
        "“{asked}” isn't one open sketch: pass the sketch file's full path or its panel's id. {listed}"
    )
}

fn home_of(path: &Path, recent: Option<&Path>, yours: Option<&Path>) -> Home {
    if recent.is_some_and(|recent| path.starts_with(recent)) {
        Home::Recent
    } else if yours.is_some_and(|yours| path.starts_with(yours)) {
        Home::Yours
    } else {
        Home::Project
    }
}

fn repo_of(path: &Path) -> Option<String> {
    path.ancestors()
        .skip(1)
        .find(|folder| folder.join(".git").exists())
        .map(|folder| folder.display().to_string())
}

fn repo_of_folder(folder: &str) -> Option<String> {
    repo_of(&Path::new(folder).join("-"))
}

fn made_in(maker: &str) -> Option<String> {
    mozaic_reactor::query(maker, &Cwd {})
        .ok()
        .flatten()
        .and_then(|folder| repo_of_folder(&folder))
}

fn maker_asked(stream: &str, path: &str) -> Option<String> {
    (stream != PACKAGE)
        .then(|| stream.to_owned())
        .or_else(|| recent_entry(path).and_then(|recent| recent.maker))
}

fn gone_from_the_workspaces(panel: &str) -> bool {
    mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {}).is_ok_and(|workspaces| {
        !workspaces.is_empty()
            && !workspaces
                .iter()
                .any(|workspace| workspace.panels.iter().any(|each| each.panel == panel))
    })
}

fn maker_terminal(maker: &str) -> Option<Terminal> {
    if gone_from_the_workspaces(maker) {
        return None;
    }
    let folder = made_in(maker).or_else(|| mozaic_reactor::query(maker, &Cwd {}).ok().flatten())?;
    Some(Terminal {
        panel: maker.to_owned(),
        folder,
    })
}

fn recent_entry(path: &str) -> Option<RecentSketch> {
    mozaic_reactor::query(PACKAGE, &Recent {})
        .ok()?
        .into_iter()
        .find(|recent| recent.file.path == file_of(path))
}

fn home_at(path: &str) -> Home {
    home_of(
        Path::new(path),
        recent_folder().ok().as_deref(),
        yours_folder().ok().as_deref(),
    )
}

fn sketch_file(
    path: &str,
    title: &str,
    recent_project: impl FnOnce() -> Option<String>,
) -> SketchFile {
    let home = home_at(path);
    let project = match home {
        Home::Project => repo_of(Path::new(path)),
        Home::Recent => recent_project(),
        Home::Yours => None,
    };
    SketchFile {
        path: path.to_owned(),
        title: title.to_owned(),
        home,
        project,
    }
}

fn titled(path: &str) -> String {
    let stem = named_after(path).replace(['-', '_'], " ");
    let mut letters = stem.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn holds_a_web_page(read: &Read) -> bool {
    read.blocks
        .iter()
        .flatten()
        .any(|block| block["_tag"] == "web")
}

fn is_press_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn trust_of(home: Home) -> Trust {
    match home {
        Home::Yours => Trust::Own,
        Home::Recent => Trust::Agent,
        Home::Project => Trust::Project,
    }
}

fn kept_from_an_agent(path: &str) -> bool {
    let asked = AgentDrawn {
        path: file_of(path).to_owned(),
    };
    mozaic_reactor::query(PACKAGE, &asked).unwrap_or(true)
}

fn trust_at(path: &str, home: Home) -> Trust {
    if home == Home::Yours && kept_from_an_agent(path) {
        Trust::Agent
    } else {
        trust_of(home)
    }
}

fn settings() -> Settings {
    mozaic_reactor::settings_or(Settings::defaults)
}

fn project_sketches(project: &str) -> Result<PathBuf, String> {
    let folder = settings().project_folder;
    let relative = Path::new(&folder);
    if folder.trim().is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(format!(
            "Settings → Sketches puts a project's sketches in “{folder}”, which isn't a folder inside it"
        ));
    }
    Ok(Path::new(project).join(relative))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn modified_ms(path: &Path) -> Option<u64> {
    let since = std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?;
    u64::try_from(since.as_millis()).ok()
}

fn expired(now: u64, last: u64, days: u32) -> bool {
    days > 0 && now.saturating_sub(last) > u64::from(days) * DAY_MS
}

fn ago(elapsed: u64) -> String {
    match elapsed {
        under if under < MINUTE_MS => "just now".to_owned(),
        under if under < HOUR_MS => format!("{} min ago", under / MINUTE_MS),
        under if under < DAY_MS => format!("{} h ago", under / HOUR_MS),
        under if under < 2 * DAY_MS => "yesterday".to_owned(),
        over => format!("{} days ago", over / DAY_MS),
    }
}

fn named_after(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    ENDINGS
        .iter()
        .find_map(|ending| name.strip_suffix(ending))
        .unwrap_or(name)
        .to_owned()
}

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for letter in title.chars().flat_map(char::to_lowercase) {
        if letter.is_ascii_alphanumeric() {
            slug.push(letter);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= LONGEST_NAME {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        UNTITLED.to_owned()
    } else {
        slug.to_owned()
    }
}

fn revision(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn revision_on_disk(path: &str) -> Option<String> {
    let size = usize::try_from(std::fs::metadata(path).ok()?.len()).unwrap_or(usize::MAX);
    if size > LARGEST {
        return Some(format!("{size} bytes"));
    }
    std::fs::read(path).ok().map(|bytes| revision(&bytes))
}

fn loaded_bytes(bytes: &[u8]) -> Loaded {
    Loaded {
        read: reader::read(shapes(), bytes),
        revision: revision(bytes),
    }
}

fn loaded(address: &str) -> Result<Loaded, String> {
    let path = file_of(address);
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("couldn't read {path}: {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{path} isn't a file"));
    }
    let size = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
    if size > LARGEST {
        return Ok(Loaded {
            read: reader::too_large(size),
            revision: format!("{size} bytes"),
        });
    }
    let bytes = std::fs::read(path).map_err(|error| format!("couldn't read {path}: {error}"))?;
    let Loaded { read, revision } = loaded_bytes(&bytes);
    Ok(Loaded {
        read: prototype::viewed(address, read),
        revision,
    })
}

fn project_of(path: &str) -> Option<String> {
    sketch_file(path, "", || {
        recent_entry(path).and_then(|recent| recent.file.project)
    })
    .project
}

fn pictures_of(path: &str) -> Pictures {
    Pictures::new(path, project_of)
}

fn blocks_of(path: &str, read: Read) -> Vec<Block> {
    let Read {
        blocks,
        mut problems,
        state,
        ..
    } = read;
    let nothing = BTreeMap::new();
    let pictures = pictures_of(path);
    let (blocks, unresolved) = expand(
        blocks.unwrap_or_default(),
        &Context {
            pictures: &|written| pictures.fetch(written),
            initial: &state,
            remembered: &nothing,
            terminals: &[],
            home: None,
            trust: Trust::Own,
            asking: None,
            notes: false,
            read_untrusted: false,
        },
    );
    problems.extend(unresolved);
    let drawn = blocks
        .into_iter()
        .take(MOST_BLOCKS)
        .filter_map(|block| serde_json::from_value(block).ok());
    let problems = (!problems.is_empty()).then(|| banner(&problems));
    problems.into_iter().chain(drawn).collect()
}

fn blocks_at(path: &str) -> Result<Vec<Block>, String> {
    let path = located_here(path)?;
    Ok(blocks_of(&path, loaded(&path)?.read))
}

fn kept(blocks: &[u8]) -> Result<ContentRef, String> {
    mozaic_reactor::content::put(DRAWING, blocks)
}

fn drawn(
    path: &str,
    loaded: Loaded,
    previous: Option<&Drawing>,
    setting: &Setting,
) -> Result<Drawing, String> {
    let Loaded { read, revision } = loaded;
    let Read {
        title,
        blocks,
        mut problems,
        state,
        ..
    } = read;
    let (blocks, title) = match blocks {
        Some(blocks) => {
            let home = std::env::var("HOME").ok();
            let pictures = pictures_of(path);
            let context = Context {
                pictures: &|written| pictures.fetch(written),
                initial: &state,
                remembered: setting.remembered,
                terminals: setting.terminals,
                home: home.as_deref(),
                trust: trust_at(path, setting.home),
                asking: setting.asking,
                read_untrusted: setting.read_untrusted,
                notes: true,
            };
            let title = title
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| named_after(path));
            let sending = if setting.maker_closed {
                picks::send_to_closed(&blocks, &context, setting.sent.as_ref())
            } else if setting.maker.is_some() || setting.maker_gone {
                picks::send(
                    &blocks,
                    &context,
                    setting.maker.as_ref(),
                    setting.sent.as_ref(),
                )
            } else {
                Vec::new()
            };
            let (blocks, unresolved) = if setting.in_steps {
                steps::expand_in_steps(blocks, &context, sending)
            } else {
                let (mut blocks, unresolved) = expand(blocks, &context);
                blocks.extend(sending);
                (blocks, unresolved)
            };
            problems.extend(unresolved);
            let bytes = serde_json::to_vec(&blocks).map_err(|error| error.to_string())?;
            (kept(&bytes)?, title)
        }
        None => match previous {
            Some(before) => (before.blocks.clone(), before.title.clone()),
            None => (kept(NO_BLOCKS)?, named_after(path)),
        },
    };
    Ok(Drawing {
        title,
        blocks,
        revision,
        variants: Vec::new(),
        problems,
        waiting: None,
    })
}

fn saved(folder: &Path, title: Option<&str>, sketch: &str) -> Result<String, String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("making {}: {error}", folder.display()))?;
    let stem = slug(title.unwrap_or(UNTITLED));
    for taken in 1..=MOST_TAKEN {
        let name = if taken == 1 {
            format!("{stem}{ENDING}")
        } else {
            format!("{stem}-{taken}{ENDING}")
        };
        let path = folder.join(name);
        match std::fs::read(&path) {
            Ok(before) if before == sketch.as_bytes() => return Ok(path.display().to_string()),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {
                std::fs::write(&path, sketch)
                    .map_err(|error| format!("saving {}: {error}", path.display()))?;
                return Ok(path.display().to_string());
            }
            Err(error) => return Err(format!("reading {}: {error}", path.display())),
        }
    }
    Err(format!(
        "{} already holds {MOST_TAKEN} sketches named {stem}",
        folder.display()
    ))
}

struct Showed {
    shown: Shown,
    prototype: Option<Read>,
}

fn shown(
    stream: &str,
    path: Option<String>,
    sketch: Option<String>,
    beside: Option<String>,
) -> Result<Shown, String> {
    showing(stream, path, sketch, beside).map(|showed| showed.shown)
}

fn showing(
    stream: &str,
    path: Option<String>,
    sketch: Option<String>,
    beside: Option<String>,
) -> Result<Showed, String> {
    let (path, read) = match (path, sketch) {
        (Some(path), None) => {
            let path = located_here(&path)?;
            let Loaded { read, .. } = loaded(&path)?;
            (path, read)
        }
        (None, Some(sketch)) => {
            let read = read_json(&sketch)?;
            let path = saved(&recent_folder()?, read.title.as_deref(), &sketch)?;
            (path, read)
        }
        (Some(_), Some(_)) => return Err(NOT_BOTH.to_owned()),
        (None, None) => return Err(PATH_OR_SKETCH.to_owned()),
    };
    let asked_by = (stream != PACKAGE).then(|| stream.to_owned());
    let earlier = recent_entry(&path);
    let maker = asked_by
        .clone()
        .or_else(|| earlier.as_ref().and_then(|recent| recent.maker.clone()));
    if matches!(home_at(&path), Home::Recent) {
        let title = read
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| named_after(&path));
        let file = sketch_file(&path, &title, || {
            asked_by
                .as_deref()
                .and_then(made_in)
                .or_else(|| earlier.and_then(|recent| recent.file.project))
        });
        mozaic_reactor::emit(
            PACKAGE,
            &SketchMade {
                file,
                maker: maker.clone(),
            },
            None,
        )?;
    }
    let beside = asked_by
        .map(|asked| beside.clone().unwrap_or(asked))
        .or(beside);
    if read.extension_prototype {
        let shown = show_prototype(path, &read, maker.as_deref(), beside)?;
        return Ok(Showed {
            shown,
            prototype: Some(read),
        });
    }
    let showing = Showing {
        key: Some(path.clone()),
        beside,
        line: None,
    };
    mozaic_reactor::show_panel(
        None,
        &json!({ "path": path, "maker": maker, "pinned": null }),
        showing,
    )?;
    let problems = answered(&path, &read);
    Ok(Showed {
        shown: Shown { path, problems },
        prototype: None,
    })
}

fn show_prototype(
    path: String,
    read: &Read,
    maker: Option<&str>,
    beside: Option<String>,
) -> Result<Shown, String> {
    for index in prototype::opening(read) {
        let address = place_address(&path, index);
        let showing = Showing {
            key: Some(address.clone()),
            beside: beside.clone(),
            line: None,
        };
        let args = json!({ "path": address, "maker": maker, "pinned": null });
        mozaic_reactor::show_panel(None, &args, showing)?;
    }
    let stand_ins = prototype::stand_ins(&path, read);
    if prototype::has_stand_ins(&stand_ins) {
        mozaic_reactor::emit(PACKAGE, &PrototypeShown { shown: stand_ins }, None)?;
    } else {
        mozaic_reactor::emit(PACKAGE, &PrototypeEnded { path: path.clone() }, None)?;
    }
    for raise in prototype::raises(&path, read, maker) {
        waiting::send(raise);
    }
    let problems = answered(&path, read);
    Ok(Shown { path, problems })
}

fn read_json(sketch: &str) -> Result<Read, String> {
    if sketch.len() > LARGEST {
        return Err(format!("the sketch {}", reader::oversized(sketch.len())));
    }
    Ok(loaded_bytes(sketch.as_bytes()).read)
}

fn answered(path: &str, read: &Read) -> Vec<Problem> {
    let pictures = pictures_of(path);
    let mut problems = read.problems.clone();
    problems.extend(unreadable_pictures(
        read.blocks.as_deref().unwrap_or_default(),
        &|written| pictures.fetch(written),
    ));
    problems.extend(design::said(design::notes(read)));
    problems
}

fn checked(path: Option<String>, sketch: Option<String>) -> Result<Vec<Problem>, String> {
    match (path, sketch) {
        (Some(path), None) => {
            let path = located_here(&path)?;
            Ok(answered(&path, &loaded(&path)?.read))
        }
        (None, Some(sketch)) => {
            let read = read_json(&sketch)?;
            let notes = design::notes(&read);
            Ok(read
                .problems
                .into_iter()
                .chain(design::said(notes))
                .collect())
        }
        (Some(_), Some(_)) => Err(NOT_BOTH.to_owned()),
        (None, None) => Err(PATH_OR_SKETCH.to_owned()),
    }
}

fn listed_terminals(panel: &str) -> Vec<Terminal> {
    let Ok(workspaces) = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {}) else {
        return Vec::new();
    };
    let (mine, others): (Vec<_>, Vec<_>) = workspaces
        .into_iter()
        .partition(|workspace| workspace.panels.iter().any(|each| each.panel == panel));
    mine.into_iter()
        .chain(others)
        .flat_map(|workspace| workspace.panels)
        .filter(|each| each.kind == mozaic_terminal::PACKAGE)
        .take(MOST_TERMINALS)
        .filter_map(|each| {
            let folder = mozaic_reactor::query(&each.panel, &mozaic_terminal::Cwd {})
                .ok()
                .flatten()?;
            Some(Terminal {
                panel: each.panel,
                folder,
            })
        })
        .collect()
}

impl Sketches {
    fn remembered(&self, path: &str) -> BTreeMap<String, String> {
        if let Some(kept) = self.kept.borrow().get(path) {
            return kept.clone();
        }
        let kept: BTreeMap<String, String> = mozaic_reactor::query(
            PACKAGE,
            &Remembered {
                path: path.to_owned(),
            },
        )
        .unwrap_or_default()
        .into_iter()
        .map(|value| (value.key, value.value))
        .collect();
        self.kept.borrow_mut().insert(path.to_owned(), kept.clone());
        kept
    }

    fn sent_of(&self, path: &str) -> Option<SentPicks> {
        if let Some(sent) = self.delivered.borrow().get(path) {
            return sent.clone();
        }
        let sent = mozaic_reactor::query(
            PACKAGE,
            &SentBefore {
                path: path.to_owned(),
            },
        )
        .unwrap_or_default();
        self.delivered
            .borrow_mut()
            .insert(path.to_owned(), sent.clone());
        sent
    }

    fn picks_of(&self, path: &str) -> Result<(String, Vec<picks::Pick>), String> {
        let read = loaded(path)?.read;
        let remembered = self.remembered(path);
        let pictures = pictures_of(path);
        let context = Context {
            pictures: &|written| pictures.fetch(written),
            initial: &read.state,
            remembered: &remembered,
            terminals: &[],
            home: None,
            trust: Trust::Own,
            asking: None,
            notes: true,
            read_untrusted: false,
        };
        let title = read
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| named_after(path));
        let picks = picks::walked(&read.blocks.unwrap_or_default(), &context);
        Ok((title, picks))
    }

    async fn deliver(&self, id: &str, panel: &str, close: bool) -> Result<(), String> {
        let path = self.path_of(panel)?;
        let made = self
            .panels
            .borrow()
            .get(panel)
            .and_then(|watched| watched.maker.clone())
            .ok_or_else(|| {
                "this sketch wasn't made in a terminal to send its picks to".to_owned()
            })?;
        if gone_from_the_workspaces(&made) {
            return Err(CLOSED_MAKER.to_owned());
        }
        let maker = maker_terminal(&made);
        let (title, picks) = self.picks_of(&path)?;
        let before = self.sent_of(&path);
        let sending = picks::sending(&title, &picks, before.as_ref())
            .ok_or_else(|| "there's nothing new to send".to_owned())?;
        let (took, terminal) = match maker {
            Some(maker) => {
                let took = prompted(&maker, sending.text).await?;
                (took, maker.panel)
            }
            None => (started(panel, sending.text).await?, made),
        };
        let sent = SentPicks {
            terminal,
            at: U64(now_ms()),
            took,
            picks: sending.picks,
            notes: sending.notes,
            standing: sending.standing,
        };
        mozaic_reactor::emit(
            PACKAGE,
            &PicksSent {
                path: path.clone(),
                sent: sent.clone(),
            },
            Some(id),
        )?;
        self.delivered.borrow_mut().insert(path.clone(), Some(sent));
        waiting::clear(&path).await;
        for shown in self.showing(&path) {
            if let Err(reason) = self.redraw(&shown) {
                eprintln!("drawing {shown}'s sketch after its picks were sent: {reason}");
            }
        }
        if close {
            closed(panel).await?;
        }
        Ok(())
    }

    fn announce(&self, path: &str, maker: Option<&str>, revive: bool) {
        let Some(maker) = maker.filter(|maker| maker_terminal(maker).is_some()) else {
            return;
        };
        if self.sent_of(path).is_some() {
            return;
        }
        let earlier = waiting::showing(path);
        if earlier.is_none() && !revive {
            return;
        }
        let Ok(Loaded { read, .. }) = loaded(path) else {
            return;
        };
        let asking = steps::asking(&read.blocks.unwrap_or_default(), &self.remembered(path));
        if asking.total == 0 {
            if earlier.is_some() {
                waiting::clear_later(path);
            }
            return;
        }
        let sketch = read
            .title
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| named_after(path));
        let title = waiting::title(&sketch, &asking);
        if earlier.is_some_and(|earlier| earlier.title == title) {
            return;
        }
        waiting::send(waiting::raise(path, maker, title));
    }

    fn repoint(&self, id: &str, path: &str, maker: &str) -> Result<(), String> {
        let stale: Vec<String> = self
            .panels
            .borrow()
            .iter()
            .filter(|(_, watched)| watched.path == path)
            .filter(|(_, watched)| {
                watched
                    .maker
                    .as_deref()
                    .is_some_and(|before| before != maker && gone_from_the_workspaces(before))
            })
            .map(|(panel, _)| panel.clone())
            .collect();
        for panel in stale {
            let open = Open {
                path: path.to_owned(),
                maker: Some(maker.to_owned()),
                pinned: None,
            };
            self.opened(id, &panel, open)?;
        }
        Ok(())
    }

    fn open(&self) -> Vec<(String, String)> {
        self.panels
            .borrow()
            .iter()
            .map(|(panel, watched)| (panel.clone(), watched.path.clone()))
            .collect()
    }

    fn showing(&self, path: &str) -> Vec<String> {
        let mut shown: Vec<String> = self
            .panels
            .borrow()
            .iter()
            .filter(|(_, watched)| watched.path == path)
            .map(|(panel, _)| panel.clone())
            .collect();
        shown.sort();
        shown
    }

    fn seen(
        &self,
        panel: &str,
        path: &str,
        previous: Option<&Drawing>,
        maker: Option<&str>,
    ) -> Result<Seen, String> {
        let loaded = loaded(path)?;
        let notes = design::notes(&loaded.read);
        let wants_terminals = loaded.read.wants_terminals;
        let terminals = if wants_terminals {
            listed_terminals(panel)
        } else {
            Vec::new()
        };
        let remembered = self.remembered(path);
        let asks = !loaded.read.bindings.is_empty();
        let made_by = maker;
        let made = maker.filter(|_| asks);
        let asking = self.asking.borrow().get(path).cloned();
        let maker = made.and_then(maker_terminal);
        let maker_gone = made.is_some() && maker.is_none();
        let maker_closed = made.is_some_and(gone_from_the_workspaces);
        let sent = (made.is_some()).then(|| self.sent_of(path)).flatten();
        let home = home_of(
            Path::new(path),
            recent_folder().ok().as_deref(),
            yours_folder().ok().as_deref(),
        );
        let read_untrusted =
            trust_at(path, home) != Trust::Own && holds_a_web_page(&loaded.read) && {
                let author = Author {
                    revision: loaded.revision.clone(),
                    maker: made_by.map(str::to_owned),
                };
                auto::read_before(file_of(path), &author) != auto::Read::Nothing
            };
        let drawing = drawn(
            path,
            loaded,
            previous,
            &Setting {
                remembered: &remembered,
                terminals: &terminals,
                home,
                maker,
                maker_gone,
                maker_closed,
                in_steps: settings().decisions == Decisions::OneAtATime,
                sent,
                asking: asking.as_ref(),
                read_untrusted,
            },
        )?;
        Ok(Seen {
            drawing,
            notes,
            asks,
            wants_terminals,
            terminals,
        })
    }

    fn settled(&self, panel: &str, wants_terminals: bool, terminals: Vec<Terminal>) {
        let generation = {
            let mut panels = self.panels.borrow_mut();
            let Some(watched) = panels.get_mut(panel) else {
                return;
            };
            watched.wants_terminals = wants_terminals;
            watched.terminals = terminals;
            if !wants_terminals || watched.looking {
                return;
            }
            watched.looking = true;
            watched.generation
        };
        mozaic_reactor::spawn(looking(self.clone(), panel.to_owned(), generation));
    }

    fn redraw(&self, panel: &str) -> Result<(), String> {
        let Some((path, previous, maker)) = self.panels.borrow().get(panel).map(|watched| {
            (
                watched.path.clone(),
                watched.drawn.clone(),
                watched.maker.clone(),
            )
        }) else {
            return Ok(());
        };
        let Seen {
            drawing,
            notes,
            asks,
            wants_terminals,
            terminals,
        } = self.seen(panel, &path, previous.as_ref(), maker.as_deref())?;
        self.settled(panel, wants_terminals, terminals);
        if previous.as_ref() == Some(&drawing) {
            return Ok(());
        }
        mozaic_reactor::emit(
            panel,
            &SketchDrawn {
                drawing: drawing.clone(),
            },
            None,
        )?;
        mozaic_reactor::emit(panel, &SketchChecked { notes }, None)?;
        mozaic_reactor::emit(panel, &SketchAsks { asks }, None)?;
        if let Some(watched) = self.panels.borrow_mut().get_mut(panel) {
            watched.drawn = Some(drawing);
        }
        self.announce(&path, maker.as_deref(), false);
        Ok(())
    }

    fn revision_of(&self, panel: &str) -> Option<String> {
        let panels = self.panels.borrow();
        Some(panels.get(panel)?.drawn.as_ref()?.revision.clone())
    }

    fn watch(&self, panel: &str, path: &str, drawn: Option<Drawing>, maker: Option<String>) {
        let watch = Watch::start(file_of(path));
        let generation = GENERATION.replace(GENERATION.get() + 1);
        let watched = Watched {
            path: path.to_owned(),
            drawn,
            watch,
            generation,
            wants_terminals: false,
            terminals: Vec::new(),
            looking: false,
            maker,
        };
        if let Some(before) = self.panels.borrow_mut().insert(panel.to_owned(), watched) {
            before.watch.stop();
        }
        mozaic_reactor::spawn(watching(self.clone(), panel.to_owned(), watch));
    }

    fn path_of(&self, panel: &str) -> Result<String, String> {
        self.panels
            .borrow()
            .get(panel)
            .map(|watched| watched.path.clone())
            .ok_or_else(|| "this panel isn't showing a sketch".to_owned())
    }

    fn remember(
        &self,
        id: &str,
        panel: &str,
        key: &str,
        under: &str,
        remembers: impl Fn(&Binding) -> Option<Value>,
    ) -> Result<(), String> {
        let path = self.path_of(panel)?;
        let read = loaded(&path)?.read;
        let value = read
            .bindings
            .iter()
            .filter(|binding| binding.key == key)
            .find_map(remembers)
            .ok_or_else(|| {
                format!(
                    "the sketch doesn't remember `{key}` as that, or it doesn't have what you picked"
                )
            })?;
        self.keep_under(id, &path, under, &value)
    }

    fn redraw_showing(&self, path: &str, after: &str) {
        for shown in self.showing(path) {
            if let Err(reason) = self.redraw(&shown) {
                eprintln!("drawing {shown}'s sketch after {after}: {reason}");
            }
        }
    }

    fn asked(&self, panel: &str, asking: Asking) -> Result<(), String> {
        let path = self.path_of(panel)?;
        self.put(&path, asking);
        Ok(())
    }

    fn put(&self, path: &str, asking: Asking) {
        {
            let mut questions = self.questions.borrow_mut();
            questions.retain(|_, question| {
                question.path != path || question.asking.button != asking.button
            });
            questions.insert(
                asking.ticket.clone(),
                Question {
                    path: path.to_owned(),
                    asking: asking.clone(),
                },
            );
        }
        self.asking.borrow_mut().insert(path.to_owned(), asking);
        self.redraw_showing(path, "a button asked");
    }

    fn pressing(&self, panel: &str, asking: Asking, given: bool) -> Result<Press, String> {
        let unknown = || "that isn't a button this sketch has".to_owned();
        let (request, payload, _): (String, String, String) =
            serde_json::from_str(&asking.button).map_err(|_| unknown())?;
        if !is_press_id(&asking.id)
            || request != asking.request
            || (!given && payload != asking.payload)
        {
            return Err(unknown());
        }
        let shown = self.path_of(panel)?;
        let maker = self
            .panels
            .borrow()
            .get(panel)
            .and_then(|watched| watched.maker.clone());
        Ok(Press {
            panel: panel.to_owned(),
            path: file_of(&shown).to_owned(),
            author: Author {
                revision: self.revision_of(panel).unwrap_or_default(),
                maker,
            },
            project: trust_at(&shown, home_at(&shown)) != Trust::Agent,
            allowed: self
                .remembered(&shown)
                .contains_key(&allowed_key(&asking.button)),
            given,
            shown,
            asking,
        })
    }

    fn link_asks(&self, panel: &str) -> Result<Option<String>, String> {
        let shown = self.path_of(panel)?;
        if trust_at(&shown, home_at(&shown)) == Trust::Own {
            return Ok(None);
        }
        let author = Author {
            revision: self.revision_of(panel).unwrap_or_default(),
            maker: self
                .panels
                .borrow()
                .get(panel)
                .and_then(|watched| watched.maker.clone()),
        };
        Ok(auto::carried_out(&auto::read_before(
            file_of(&shown),
            &author,
        )))
    }

    fn held(&self, press: Press, why: String, lasting: bool) {
        let asking = Asking {
            detail: why,
            lasting,
            ..press.asking.clone()
        };
        self.put(&press.shown, asking.clone());
        if self.showing(&press.shown).is_empty() {
            waiting::send(auto::inbox_line(&press, &asking));
        } else {
            waiting::clear_later(&auto::inbox_key(&asking));
        }
    }

    fn answered(&self, event: &str, ticket: &str, how: How) -> Result<(), String> {
        let question = self
            .questions
            .borrow_mut()
            .remove(ticket)
            .ok_or_else(|| GONE.to_owned())?;
        if how == How::Always {
            if !question.asking.lasting {
                self.questions
                    .borrow_mut()
                    .insert(ticket.to_owned(), question);
                return Err(NOT_KEPT.to_owned());
            }
            let under = allowed_key(&question.asking.button);
            self.store(event, &question.path, &under, &json!(true))?;
        }
        self.cleared(&question);
        Ok(())
    }

    fn cleared(&self, question: &Question) {
        let showing = self
            .asking
            .borrow()
            .get(&question.path)
            .is_some_and(|asking| asking.ticket == question.asking.ticket);
        if showing {
            self.asking.borrow_mut().remove(&question.path);
            self.redraw_showing(&question.path, "a question was answered");
        }
        waiting::clear_later(&auto::inbox_key(&question.asking));
    }

    fn ticket_of(&self, path: &str, id: &str) -> Option<String> {
        self.questions
            .borrow()
            .iter()
            .find(|(_, question)| question.path == path && question.asking.id == id)
            .map(|(ticket, _)| ticket.clone())
    }

    fn dismissed(&self, panel: &str, id: &str) -> Result<(), String> {
        let path = self.path_of(panel)?;
        if let Some(ticket) = self.ticket_of(&path, id) {
            let question = self.questions.borrow_mut().remove(&ticket);
            if let Some(question) = question {
                self.cleared(&question);
            }
        }
        Ok(())
    }

    fn allowed(&self, event: &str, panel: &str, id: &str) -> Result<(), String> {
        let path = self.path_of(panel)?;
        let ticket = self
            .ticket_of(&path, id)
            .ok_or_else(|| NOT_KEPT.to_owned())?;
        self.answered(event, &ticket, How::Always)
    }

    fn keep_under(&self, id: &str, path: &str, under: &str, value: &Value) -> Result<(), String> {
        if under.starts_with(ALLOWED) {
            return Err("only Always allow this button remembers that".to_owned());
        }
        self.store(id, path, under, value)
    }

    fn store(&self, id: &str, path: &str, under: &str, value: &Value) -> Result<(), String> {
        let value = value.to_string();
        let before = self.remembered(path);
        if before.get(under) == Some(&value) {
            return Ok(());
        }
        if before.len() >= MOST_KEPT && !before.contains_key(under) {
            return Err(format!("a sketch remembers at most {MOST_KEPT} values"));
        }
        mozaic_reactor::emit(
            PACKAGE,
            &StateChanged {
                path: path.to_owned(),
                state: StateValue {
                    key: under.to_owned(),
                    value: value.clone(),
                },
            },
            Some(id),
        )?;
        self.kept
            .borrow_mut()
            .entry(path.to_owned())
            .or_default()
            .insert(under.to_owned(), value);
        for shown in self.showing(path) {
            if let Err(reason) = self.redraw(&shown) {
                eprintln!("drawing {shown}'s sketch after {under} changed: {reason}");
            }
        }
        Ok(())
    }

    fn follow_move(&self, from: &str, to: &str) -> Result<(), String> {
        let showing: Vec<(String, Option<Drawing>, Option<String>)> = self
            .panels
            .borrow()
            .iter()
            .filter(|(_, watched)| watched.path == from)
            .map(|(panel, watched)| (panel.clone(), watched.drawn.clone(), watched.maker.clone()))
            .collect();
        for (panel, drawn, maker) in showing {
            let title = drawn
                .as_ref()
                .map_or_else(|| named_after(to), |drawing| drawing.title.clone());
            let file = sketch_file(to, &title, || None);
            mozaic_reactor::emit(&panel, &SketchMoved { file }, None)?;
            self.watch(&panel, to, drawn, maker);
            self.redraw(&panel)?;
        }
        Ok(())
    }

    fn resume(&self, panel: &str) -> Result<(), String> {
        let Some(path) = mozaic_reactor::query(panel, &Key {})? else {
            return Ok(());
        };
        let before = mozaic_reactor::query(panel, &Drawn {})?;
        let maker = mozaic_reactor::query(panel, &Maker {})
            .ok()
            .flatten()
            .or_else(|| recent_entry(&path).and_then(|recent| recent.maker));
        self.watch(panel, &path, before, maker);
        self.redraw(panel)
    }

    fn back(&self, added: &WorkspacePanel) {
        if added.kind == PACKAGE && !self.panels.borrow().contains_key(&added.panel) {
            mozaic_reactor::spawn(resuming(self.clone(), vec![added.panel.clone()]));
        }
    }

    fn opened(&self, id: &str, stream: &str, open: Open) -> Result<(), String> {
        let Open {
            path,
            maker,
            pinned,
        } = open;
        let path = located_here(&path)?;
        let sender = maker
            .clone()
            .or_else(|| recent_entry(&path).and_then(|recent| recent.maker));
        let Seen {
            drawing,
            notes,
            asks,
            wants_terminals,
            terminals,
        } = self.seen(stream, &path, None, sender.as_deref())?;
        let file = sketch_file(&path, &drawing.title, || {
            recent_entry(&path)
                .and_then(|recent| recent.file.project)
                .or_else(|| maker.as_deref().and_then(made_in))
        });
        mozaic_reactor::emit(
            stream,
            &SketchOpened {
                file,
                maker,
                pinned,
            },
            Some(id),
        )?;
        mozaic_reactor::emit(
            stream,
            &SketchDrawn {
                drawing: drawing.clone(),
            },
            Some(id),
        )?;
        mozaic_reactor::emit(stream, &SketchChecked { notes }, Some(id))?;
        mozaic_reactor::emit(stream, &SketchAsks { asks }, Some(id))?;
        self.watch(stream, &path, Some(drawing), sender);
        self.settled(stream, wants_terminals, terminals);
        self.prototype_opened(id, stream, &path);
        Ok(())
    }

    fn prototype_opened(&self, id: &str, stream: &str, path: &str) {
        let Some(index) = place_in(path) else {
            return;
        };
        let Ok(Loaded { read, .. }) = loaded(path) else {
            return;
        };
        let own = read
            .prototype_places
            .get(index)
            .and_then(|place| place.icon.as_ref());
        if let Some(icon) = own.or(read.icon.as_ref()) {
            let remembered = StateChanged {
                path: path.to_owned(),
                state: StateValue {
                    key: ICON_KEY.to_owned(),
                    value: json!(icon).to_string(),
                },
            };
            if let Err(reason) = mozaic_reactor::emit(PACKAGE, &remembered, Some(id)) {
                eprintln!("remembering {path}'s icon: {reason}");
            }
        }
        if let Some(place) = read
            .prototype_places
            .get(index)
            .filter(|place| place.at == Where::Rail)
        {
            let side = match prototype::side_of(place) {
                "left" => DockSide::Left,
                _ => DockSide::Right,
            };
            mozaic_reactor::spawn(docked(stream.to_owned(), side));
        }
    }

    fn panels_of(&self, file: &str) -> Vec<(String, Option<String>)> {
        self.panels
            .borrow()
            .iter()
            .filter(|(_, watched)| file_of(&watched.path) == file)
            .map(|(panel, watched)| (panel.clone(), watched.maker.clone()))
            .collect()
    }

    fn close_unlisted(&self, file: &str, read: &Read) {
        let listed: HashSet<usize> = prototype::opening(read).into_iter().collect();
        let stale: Vec<String> = self
            .panels
            .borrow()
            .iter()
            .filter(|(_, watched)| {
                file_of(&watched.path) == file
                    && place_in(&watched.path).is_some_and(|index| !listed.contains(&index))
            })
            .map(|(panel, _)| panel.clone())
            .collect();
        let keep = prototype::inbox_keys(file, Some(read));
        let file = file.to_owned();
        mozaic_reactor::spawn(async move {
            for panel in stale {
                drop(
                    mozaic_reactor::request(
                        mozaic_workspace::PACKAGE,
                        &UndockPanel {
                            panel: panel.clone(),
                        },
                    )
                    .await,
                );
                if let Err(reason) = closed(&panel).await {
                    eprintln!("closing {panel}: {reason}");
                }
            }
            waiting::clear_unlisted(&prototype::inbox_prefix(&file), &keep).await;
        });
    }

    async fn finish(&self, file: &str, building: bool) -> Result<(), String> {
        let panels = self.panels_of(file);
        let maker = panels
            .iter()
            .find_map(|(_, maker)| maker.clone())
            .or_else(|| recent_entry(file).and_then(|recent| recent.maker));
        let told = match maker.as_deref().and_then(maker_terminal) {
            Some(terminal) => {
                let text = if building {
                    prototype::built_message(file)
                } else {
                    prototype::dropped_message(file)
                };
                prompted(&terminal, text).await.map(drop)
            }
            None if building => Err(
                "this prototype wasn't made in a terminal to tell that it's approved".to_owned(),
            ),
            None => Ok(()),
        };
        told?;
        for (panel, _) in &panels {
            drop(
                mozaic_reactor::request(
                    mozaic_workspace::PACKAGE,
                    &UndockPanel {
                        panel: panel.clone(),
                    },
                )
                .await,
            );
            if let Err(reason) = closed(panel).await {
                eprintln!("closing {panel}: {reason}");
            }
        }
        let read = loaded(file).ok().map(|loaded| loaded.read);
        for key in prototype::inbox_keys(file, read.as_ref()) {
            waiting::clear(&key).await;
        }
        mozaic_reactor::emit(
            PACKAGE,
            &PrototypeEnded {
                path: file.to_owned(),
            },
            None,
        )?;
        Ok(())
    }
}

fn in_a_workspace(panel: &str) -> bool {
    mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {}).is_ok_and(|workspaces| {
        workspaces
            .iter()
            .any(|workspace| workspace.panels.iter().any(|each| each.panel == panel))
    })
}

async fn docked(panel: String, side: DockSide) {
    for _ in 0..DOCK_TRIES {
        mozaic_reactor::sleep(DOCK_EVERY_MS).await;
        if !in_a_workspace(&panel) {
            continue;
        }
        let already = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Docked {})
            .is_ok_and(|docking| docking.panels.iter().any(|each| each.panel == panel));
        if already {
            return;
        }
        let dock = DockPanel {
            panel: panel.clone(),
            kind: PACKAGE.to_owned(),
            side,
        };
        if let Ok(mozaic_canvas::DockPanelReply::Ok { .. }) =
            mozaic_reactor::request(mozaic_workspace::PACKAGE, &dock).await
        {
            return;
        }
    }
}

async fn prompted(maker: &Terminal, text: String) -> Result<Taken, String> {
    let prompt = Prompt {
        text,
        cwd: maker.folder.clone(),
        attachment: None,
        excerpts: Vec::new(),
    };
    match mozaic_reactor::request(&maker.panel, &prompt).await? {
        PromptReply::Ok { value } => Ok(match value {
            Prompted::Started => Taken::Started,
            Prompted::Steered => Taken::Steered,
            Prompted::Queued => Taken::Queued,
        }),
        PromptReply::Err { value } => Err(value),
    }
}

async fn started(panel: &str, text: String) -> Result<Taken, String> {
    let prompt = PromptInNewClaude {
        text,
        cwd: std::env::var("HOME").unwrap_or_default(),
        attachment: None,
        excerpts: Vec::new(),
    };
    match mozaic_reactor::request(panel, &prompt).await? {
        PromptInNewClaudeReply::Ok { .. } => Ok(Taken::Started),
        PromptInNewClaudeReply::Err { value } => Err(value),
    }
}

async fn closed(panel: &str) -> Result<(), String> {
    let workspace = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {})?
        .into_iter()
        .find(|workspace| workspace.panels.iter().any(|each| each.panel == panel))
        .map(|workspace| workspace.workspace)
        .ok_or_else(|| "this panel isn't in a workspace".to_owned())?;
    let removed = RemovePanel {
        workspace,
        panel: panel.to_owned(),
    };
    match mozaic_reactor::request(mozaic_workspace::PACKAGE, &removed).await? {
        RemovePanelReply::Ok { .. } => Ok(()),
        RemovePanelReply::Err { value } => Err(value),
    }
}

async fn deciding(sketches: Sketches, id: String, press: Press) {
    let decided = match auto::decide(&press).await {
        Decision::Run => sketches
            .dismissed(&press.panel, &press.asking.id)
            .map(|()| true),
        Decision::Ask { why, lasting } => {
            sketches.held(press, why, lasting);
            Ok(false)
        }
    };
    let reply = match decided {
        Ok(value) => PressedReply::Ok { value },
        Err(value) => PressedReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<Pressed>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

async fn watching(sketches: Sketches, panel: String, watch: Watch) {
    while watch.changed().await {
        if let Err(reason) = sketches.redraw(&panel) {
            eprintln!("drawing {panel}'s sketch again: {reason}");
        }
    }
}

async fn looking(sketches: Sketches, panel: String, generation: u64) {
    loop {
        mozaic_reactor::sleep(TERMINALS_EVERY_MS).await;
        let before = {
            let mut panels = sketches.panels.borrow_mut();
            let Some(watched) = panels
                .get_mut(&panel)
                .filter(|watched| watched.generation == generation)
            else {
                return;
            };
            if !watched.wants_terminals {
                watched.looking = false;
                return;
            }
            watched.terminals.clone()
        };
        if listed_terminals(&panel) != before
            && let Err(reason) = sketches.redraw(&panel)
        {
            eprintln!("drawing {panel}'s sketch for its terminals: {reason}");
        }
    }
}

async fn resuming(sketches: Sketches, shown: Vec<String>) {
    for panel in shown {
        mozaic_reactor::sleep(RESUMING_APART_MS).await;
        if let Err(reason) = sketches.resume(&panel) {
            eprintln!("picking up {panel}'s sketch again: {reason}");
        }
    }
}

fn sketches_in(folder: &Path, home: Home, project: Option<&str>) -> Vec<SketchFile> {
    let Ok(names) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<String> = names
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(ENDING))
        .map(|name| folder.join(name).display().to_string())
        .collect();
    paths.sort();
    paths.truncate(MOST_FILES);
    paths
        .into_iter()
        .map(|path| SketchFile {
            title: titled(&path),
            path,
            home,
            project: project.map(str::to_owned),
        })
        .collect()
}

fn list_folder(
    listings: &Listed,
    folder: &Path,
    home: Home,
    project: Option<&str>,
) -> Result<(), String> {
    let name = folder.display().to_string();
    let files = sketches_in(folder, home, project);
    let changed = listings.borrow().last.get(&name) != Some(&files);
    if changed {
        mozaic_reactor::emit(
            PACKAGE,
            &SketchesListed {
                folder: name.clone(),
                home,
                project: project.map(str::to_owned),
                files: files.clone(),
            },
            None,
        )?;
        listings.borrow_mut().last.insert(name.clone(), files);
    }
    if folder.is_dir() && !listings.borrow().watches.contains_key(&name) {
        let watch = FolderWatch::start(&name);
        listings.borrow_mut().watches.insert(name.clone(), watch);
        mozaic_reactor::spawn(following(
            Rc::clone(listings),
            name,
            home,
            project.map(str::to_owned),
            watch,
        ));
    }
    Ok(())
}

async fn following(
    listings: Listed,
    folder: String,
    home: Home,
    project: Option<String>,
    watch: FolderWatch,
) {
    while watch.changes().await.is_some() {
        if let Err(reason) = list_folder(&listings, Path::new(&folder), home, project.as_deref()) {
            eprintln!("listing the sketches in {folder}: {reason}");
        }
    }
}

fn repos_near(extra: Option<&str>) -> Vec<String> {
    let folders = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {})
        .unwrap_or_default()
        .into_iter()
        .flat_map(|workspace| workspace.folders);
    let mut repos: Vec<String> = folders
        .chain(extra.map(str::to_owned))
        .filter_map(|folder| repo_of_folder(&folder))
        .collect();
    repos.sort();
    repos.dedup();
    repos.truncate(MOST_PROJECTS);
    repos
}

fn scan(listings: &Listed, extra: Option<&str>) -> Result<(), String> {
    let yours = yours_folder()?;
    if let Err(error) = std::fs::create_dir_all(&yours) {
        eprintln!("making {}: {error}", yours.display());
    }
    list_folder(listings, &yours, Home::Yours, None)?;
    for repo in repos_near(extra) {
        let Ok(folder) = project_sketches(&repo) else {
            continue;
        };
        list_folder(listings, &folder, Home::Project, Some(&repo))?;
    }
    Ok(())
}

fn inside_recent(path: &str) -> Result<(), String> {
    if Path::new(path).starts_with(recent_folder()?) {
        Ok(())
    } else {
        Err(format!(
            "{path} isn't a recent sketch: only the sketches Claude drew from JSON can be kept or let go"
        ))
    }
}

fn moved(from: &Path, to: &Path) -> Result<(), String> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to).map_err(|error| format!("copying to {}: {error}", to.display()))?;
    std::fs::remove_file(from).map_err(|error| format!("removing {}: {error}", from.display()))
}

fn free_in(folder: &Path, name: &str) -> Result<PathBuf, String> {
    let stem = name.strip_suffix(ENDING).unwrap_or(name);
    (1..=MOST_TAKEN)
        .map(|taken| match taken {
            1 => folder.join(format!("{stem}{ENDING}")),
            _ => folder.join(format!("{stem}-{taken}{ENDING}")),
        })
        .find(|path| path.symlink_metadata().is_err())
        .ok_or_else(|| {
            format!(
                "{} already holds {MOST_TAKEN} sketches named {stem}",
                folder.display()
            )
        })
}

fn keeping_place(from: &str) -> Result<(PathBuf, Home, Option<String>), String> {
    let name = last_name(from);
    let Some(project) = recent_entry(from).and_then(|recent| recent.file.project) else {
        return Ok((free_in(&yours_folder()?, name)?, Home::Yours, None));
    };
    let folder = project_sketches(&project)?;
    let to = folder.join(name);
    if to.exists() {
        return Err(format!(
            "{} already has a sketch called {name}, so this one stays in Recent sketches",
            folder.display()
        ));
    }
    Ok((to, Home::Project, Some(project)))
}

fn keeping(
    stream: &str,
    path: Option<String>,
    sketches: &Sketches,
    listings: &Listed,
) -> Result<String, String> {
    let from = match path {
        Some(path) => located_here(&path)?,
        None => mozaic_reactor::query(stream, &Key {})?
            .ok_or_else(|| "give the sketch's `path`".to_owned())?,
    };
    inside_recent(&from)?;
    let (to, home, project) = keeping_place(&from)?;
    let waiting_for = waiting::showing(&from)
        .and_then(|_| recent_entry(&from))
        .and_then(|recent| recent.maker);
    let folder = to.parent().map(Path::to_path_buf).unwrap_or_default();
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("making {}: {error}", folder.display()))?;
    moved(Path::new(&from), &to)?;
    let to = to.display().to_string();
    mozaic_reactor::emit(
        PACKAGE,
        &SketchKept {
            was: from.clone(),
            now: to.clone(),
        },
        None,
    )?;
    sketches.follow_move(&from, &to)?;
    if let Some(maker) = waiting_for {
        waiting::clear_later(&from);
        sketches.announce(&to, Some(&maker), true);
    }
    list_folder(listings, &folder, home, project.as_deref())?;
    Ok(to)
}

fn letting_go(path: &str) -> Result<(), String> {
    let path = located_here(path)?;
    inside_recent(&path)?;
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("removing {path}: {error}")),
    }
    waiting::clear_later(&path);
    mozaic_reactor::emit(PACKAGE, &SketchLetGo { path }, None)
}

fn sweeping(listings: &Listed) -> Result<(), String> {
    let days = settings().recent_days;
    let now = now_ms();
    let known = mozaic_reactor::query(PACKAGE, &Recent {})?;
    let mut seen = HashSet::new();
    let names = std::fs::read_dir(recent_folder()?)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .take(MOST_SWEPT);
    for entry in names {
        let path = entry.path();
        let name = path.display().to_string();
        if !name.ends_with(ENDING) {
            continue;
        }
        let last = modified_ms(&path).unwrap_or(now);
        if expired(now, last, days) {
            letting_go(&name)?;
        }
        seen.insert(name);
    }
    for recent in &known {
        let path = &recent.file.path;
        if !seen.contains(path) && !Path::new(path).exists() {
            waiting::clear_later(path);
            mozaic_reactor::emit(PACKAGE, &SketchLetGo { path: path.clone() }, None)?;
        }
    }
    scan(listings, None)
}

fn maker_name(recent: &RecentSketch, given: &[PanelName]) -> String {
    let named = recent.maker.as_deref().and_then(|maker| {
        given
            .iter()
            .find(|each| each.panel == maker)
            .map(|each| each.name.as_str())
    });
    maker_said(recent.file.project.as_deref(), named)
}

fn recent_entries() -> Result<Vec<Entry>, String> {
    let now = now_ms();
    let given =
        mozaic_reactor::query(mozaic_workspace::PACKAGE, &PanelNames {}).unwrap_or_default();
    Ok(mozaic_reactor::query(PACKAGE, &Recent {})?
        .iter()
        .take(MOST_RECENT_SHOWN)
        .map(|recent| Entry {
            label: recent.file.title.clone(),
            description: Some(format!(
                "{} · {}",
                maker_name(recent, &given),
                ago(now.saturating_sub(recent.at.0))
            )),
            current: false,
            does: Does::Request(Sent {
                request: "show".to_owned(),
                payload: json!({ "path": recent.file.path }).to_string(),
            }),
            fold: None,
            shortcut: None,
        })
        .collect())
}

impl Restarted for Sketcher {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        for (_, watched) in self.sketches.panels.borrow_mut().drain() {
            watched.watch.stop();
        }
        self.sketches.kept.borrow_mut().clear();
        self.sketches.delivered.borrow_mut().clear();
        let Ok(workspaces) = mozaic_reactor::query(mozaic_workspace::PACKAGE, &Workspaces {})
        else {
            return Ok(());
        };
        let mut shown: Vec<String> = workspaces
            .into_iter()
            .flat_map(|workspace| workspace.panels)
            .filter(|panel| panel.kind == PACKAGE)
            .map(|panel| panel.panel)
            .collect();
        shown.sort();
        shown.dedup();
        mozaic_reactor::spawn(resuming(self.sketches.clone(), shown));
        for (_, watch) in self.listings.borrow_mut().watches.drain() {
            watch.stop();
        }
        self.listings.borrow_mut().last.clear();
        scan(&self.listings, None)
    }
}

impl Reactor for Sketcher {
    fn panel_added(&mut self, event: Event<PanelAdded>) -> Result<(), String> {
        self.sketches.back(&event.payload.panel);
        Ok(())
    }

    fn panel_renamed(&mut self, event: Event<PanelRenamed>) -> Result<(), String> {
        let PanelRenamed { panel, name } = event.payload;
        mozaic_reactor::emit(
            PACKAGE,
            &TerminalNamed {
                terminal: panel,
                name,
            },
            Some(&event.id),
        )
    }

    fn show(&mut self, event: Event<Show>) -> Result<Answer<ShowReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Show {
            path,
            sketch,
            beside,
        } = payload;
        Ok(Answer::Now(match showing(&stream, path, sketch, beside) {
            Ok(Showed {
                shown: value,
                prototype,
            }) => {
                if stream != PACKAGE {
                    let path = file_of(&value.path);
                    auto::saw_written(&stream, path, || revision_on_disk(path));
                }
                let maker = maker_asked(&stream, &value.path);
                if stream != PACKAGE
                    && !gone_from_the_workspaces(&stream)
                    && let Err(reason) = self.sketches.repoint(&id, &value.path, &stream)
                {
                    eprintln!("pointing {} at {stream}: {reason}", value.path);
                }
                self.sketches.announce(&value.path, maker.as_deref(), true);
                if let Some(read) = &prototype {
                    self.sketches.close_unlisted(&value.path, read);
                }
                ShowReply::Ok { value }
            }
            Err(value) => ShowReply::Err { value },
        }))
    }

    fn see(&mut self, event: Event<See>) -> Result<Answer<SeeReply>, String> {
        let Event { id, payload, .. } = event;
        let asked = payload.path.trim();
        let open = self.sketches.open();
        let path = match located_here(asked)
            .ok()
            .or_else(|| open_sketch(asked, &open))
        {
            Some(path) => path,
            None => {
                return Ok(Answer::Now(SeeReply::Err {
                    value: not_open(asked, &open),
                }));
            }
        };
        if self.sketches.showing(&path).is_empty() {
            return Ok(Answer::Now(SeeReply::Err {
                value: format!("no panel shows {path}; show it with `sketch_show` first"),
            }));
        }
        self.seeing.asked(&id, &path)?;
        Ok(Answer::Later(seeing::WITHIN))
    }

    fn see_panel(&mut self, event: Event<SeePanel>) -> Result<Answer<SeePanelReply>, String> {
        let Event { id, payload, .. } = event;
        let asked = payload.panel.trim();
        if asked.is_empty() {
            return Ok(Answer::Now(SeePanelReply::Err {
                value: "name a panel: an open panel's id, or a sidebar app's `app:` id".to_owned(),
            }));
        }
        let panel = located_here(asked)
            .ok()
            .or_else(|| open_sketch(asked, &self.sketches.open()))
            .and_then(|path| self.sketches.showing(&path).into_iter().next())
            .unwrap_or_else(|| panel_id(asked));
        self.seeing_panels.asked(&id, &panel, payload.width)?;
        Ok(Answer::Later(seeing::WITHIN))
    }

    fn panel_pictured(
        &mut self,
        event: Event<PanelPictured>,
    ) -> Result<Answer<PanelPicturedReply>, String> {
        let PanelPictured {
            panel,
            width,
            picture,
            why,
        } = event.payload;
        self.seeing_panels.taken(&panel, width, picture, why)?;
        Ok(Answer::Now(PanelPicturedReply::Ok { value: () }))
    }

    fn pictured(&mut self, event: Event<Pictured>) -> Result<Answer<PicturedReply>, String> {
        let Pictured {
            path,
            canvas,
            narrow,
            why,
        } = event.payload;
        self.seeing
            .taken(&path, SketchPictures { canvas, narrow }, why)?;
        Ok(Answer::Now(PicturedReply::Ok { value: () }))
    }

    fn check(&mut self, event: Event<Check>) -> Result<Answer<CheckReply>, String> {
        let Check { path, sketch } = event.payload;
        Ok(Answer::Now(match checked(path, sketch) {
            Ok(value) => CheckReply::Ok { value },
            Err(value) => CheckReply::Err { value },
        }))
    }

    fn reopen(&mut self, event: Event<Reopen>) -> Result<Answer<ReopenReply>, String> {
        let Event {
            stream, payload, ..
        } = event;
        Ok(Answer::Now(
            match shown(&stream, Some(payload.path), None, None) {
                Ok(value) => ReopenReply::Ok { value },
                Err(value) => ReopenReply::Err { value },
            },
        ))
    }

    fn pressed(&mut self, event: Event<Pressed>) -> Result<Answer<PressedReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Pressed {
            id: pressed,
            request,
            payload: sent,
            strm,
            what,
            detail,
            button,
            given,
        } = payload;
        let asking = Asking {
            id: pressed,
            request,
            payload: sent,
            strm,
            what,
            detail,
            button,
            ticket: id.clone(),
            lasting: false,
        };
        let press = match self.sketches.pressing(&stream, asking, given) {
            Ok(press) => press,
            Err(value) => return Ok(Answer::Now(PressedReply::Err { value })),
        };
        mozaic_reactor::spawn(deciding(self.sketches.clone(), id, press));
        Ok(Answer::Later(PRESS_WITHIN))
    }

    fn answer_press(
        &mut self,
        event: Event<AnswerPress>,
    ) -> Result<Answer<AnswerPressReply>, String> {
        let Event { id, payload, .. } = event;
        let answered = self.sketches.answered(&id, &payload.ticket, payload.how);
        Ok(Answer::Now(match answered {
            Ok(()) => AnswerPressReply::Ok { value: () },
            Err(value) => AnswerPressReply::Err { value },
        }))
    }

    fn link(&mut self, event: Event<Link>) -> Result<Answer<LinkReply>, String> {
        let Event { stream, .. } = event;
        Ok(Answer::Now(match self.sketches.link_asks(&stream) {
            Ok(value) => LinkReply::Ok { value },
            Err(value) => LinkReply::Err { value },
        }))
    }

    fn show_unanswered(
        &mut self,
        event: Event<ShowUnanswered>,
    ) -> Result<Answer<ShowUnansweredReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let shown = located_here(&payload.path).and_then(|path| {
            let blocks = loaded(&path)?.read.blocks.unwrap_or_default();
            let step = steps::first_unanswered(&blocks, &self.sketches.remembered(&path));
            self.sketches
                .keep_under(&id, &path, steps::STEP_KEY, &json!(step))?;
            shown(&stream, Some(path), None, None)
        });
        Ok(Answer::Now(match shown {
            Ok(value) => ShowUnansweredReply::Ok { value },
            Err(value) => ShowUnansweredReply::Err { value },
        }))
    }

    fn open(&mut self, event: Event<Open>) -> Result<Answer<OpenReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        Ok(Answer::Now(
            match self.sketches.opened(&id, &stream, payload) {
                Ok(()) => OpenReply::Ok { value: () },
                Err(value) => OpenReply::Err { value },
            },
        ))
    }

    fn blocks(&mut self, event: Event<Blocks>) -> Result<Answer<BlocksReply>, String> {
        Ok(Answer::Now(match blocks_at(&event.payload.path) {
            Ok(value) => BlocksReply::Ok { value },
            Err(value) => BlocksReply::Err { value },
        }))
    }

    fn keep(&mut self, event: Event<Keep>) -> Result<Answer<KeepReply>, String> {
        let Event {
            stream, payload, ..
        } = event;
        Ok(Answer::Now(
            match keeping(&stream, payload.path, &self.sketches, &self.listings) {
                Ok(value) => KeepReply::Ok { value },
                Err(value) => KeepReply::Err { value },
            },
        ))
    }

    fn let_go(&mut self, event: Event<LetGo>) -> Result<Answer<LetGoReply>, String> {
        Ok(Answer::Now(match letting_go(&event.payload.path) {
            Ok(()) => LetGoReply::Ok { value: () },
            Err(value) => LetGoReply::Err { value },
        }))
    }

    fn sweep(&mut self, _event: Event<Sweep>) -> Result<Answer<SweepReply>, String> {
        Ok(Answer::Now(match sweeping(&self.listings) {
            Ok(()) => SweepReply::Ok { value: () },
            Err(value) => SweepReply::Err { value },
        }))
    }

    fn look(&mut self, event: Event<Look>) -> Result<Answer<LookReply>, String> {
        Ok(Answer::Now(
            match scan(&self.listings, event.payload.cwd.as_deref()) {
                Ok(()) => LookReply::Ok { value: () },
                Err(value) => LookReply::Err { value },
            },
        ))
    }

    fn prototype_menu(
        &mut self,
        _event: Event<PrototypeMenu>,
    ) -> Result<Answer<PrototypeMenuReply>, String> {
        Ok(Answer::Now(
            match mozaic_reactor::query(PACKAGE, &PrototypeStandIns {}) {
                Ok(listed) => PrototypeMenuReply::Ok {
                    value: prototype::menu(&listed),
                },
                Err(value) => PrototypeMenuReply::Err { value },
            },
        ))
    }

    fn stand_in_action(
        &mut self,
        _event: Event<StandInAction>,
    ) -> Result<Answer<StandInActionReply>, String> {
        Ok(Answer::Now(StandInActionReply::Ok {
            value: prototype::SAMPLE.to_owned(),
        }))
    }

    fn recent_menu(
        &mut self,
        _event: Event<RecentMenu>,
    ) -> Result<Answer<RecentMenuReply>, String> {
        Ok(Answer::Now(match recent_entries() {
            Ok(value) => RecentMenuReply::Ok { value },
            Err(value) => RecentMenuReply::Err { value },
        }))
    }

    fn close(&mut self, event: Event<Close>) -> Result<Answer<CloseReply>, String> {
        if let Some(watched) = self.sketches.panels.borrow_mut().remove(&event.stream) {
            watched.watch.stop();
        }
        Ok(Answer::Now(CloseReply::Ok { value: () }))
    }

    fn pick(&mut self, event: Event<Pick>) -> Result<Answer<PickReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Pick { key, values } = payload;
        let remembered = self
            .sketches
            .remember(&id, &stream, &key, &key, |binding| binding.picked(&values));
        Ok(Answer::Now(match remembered {
            Ok(()) => PickReply::Ok { value: () },
            Err(value) => PickReply::Err { value },
        }))
    }

    fn choose(&mut self, event: Event<Choose>) -> Result<Answer<ChooseReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Choose { key, chosen } = payload;
        let remembered = self.sketches.remember(&id, &stream, &key, &key, |binding| {
            binding.accepts_choice(&chosen).then(|| json!(chosen))
        });
        Ok(Answer::Now(match remembered {
            Ok(()) => ChooseReply::Ok { value: () },
            Err(value) => ChooseReply::Err { value },
        }))
    }

    fn note(&mut self, event: Event<Note>) -> Result<Answer<NoteReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Note { key, text } = payload;
        let text = text.trim();
        let remembered = if text.chars().count() > LONGEST_NOTE {
            Err(format!("a note can be at most {LONGEST_NOTE} characters"))
        } else {
            self.sketches
                .remember(&id, &stream, &key, &note_key(&key), |_| Some(json!(text)))
        };
        Ok(Answer::Now(match remembered {
            Ok(()) => NoteReply::Ok { value: () },
            Err(value) => NoteReply::Err { value },
        }))
    }

    fn draft(&mut self, event: Event<Draft>) -> Result<Answer<DraftReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Draft { key, chosen, text } = payload;
        let remembered = if text.chars().count() > LONGEST_DRAFT {
            Err(format!("a draft can be at most {LONGEST_DRAFT} characters"))
        } else {
            self.sketches
                .remember(&id, &stream, &key, &draft_key(&key, &chosen), |binding| {
                    binding.accepts_choice(&chosen).then(|| json!(text.trim()))
                })
        };
        Ok(Answer::Now(match remembered {
            Ok(()) => DraftReply::Ok { value: () },
            Err(value) => DraftReply::Err { value },
        }))
    }

    fn asking(&mut self, event: Event<AskingRequest>) -> Result<Answer<AskingReply>, String> {
        let Event {
            id: event,
            stream,
            payload,
            ..
        } = event;
        let AskingRequest {
            id,
            request,
            payload: sent,
            strm,
            what,
            detail,
        } = payload;
        let button = button_of(&request, &sent, strm.as_deref().unwrap_or_default());
        let asked = if is_press_id(&id) {
            self.sketches.asked(
                &stream,
                Asking {
                    id,
                    request,
                    payload: sent,
                    strm,
                    what,
                    detail,
                    button,
                    ticket: event,
                    lasting: false,
                },
            )
        } else {
            Err("that isn't a button this sketch has".to_owned())
        };
        Ok(Answer::Now(match asked {
            Ok(()) => AskingReply::Ok { value: () },
            Err(value) => AskingReply::Err { value },
        }))
    }

    fn dismiss(&mut self, event: Event<Dismiss>) -> Result<Answer<DismissReply>, String> {
        let Event {
            stream, payload, ..
        } = event;
        let dismissed = self.sketches.dismissed(&stream, &payload.id);
        Ok(Answer::Now(match dismissed {
            Ok(()) => DismissReply::Ok { value: () },
            Err(value) => DismissReply::Err { value },
        }))
    }

    fn allow(&mut self, event: Event<Allow>) -> Result<Answer<AllowReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let allowed = if is_press_id(&payload.id) {
            self.sketches.allowed(&id, &stream, &payload.id)
        } else {
            Err("that isn't a button this sketch has".to_owned())
        };
        Ok(Answer::Now(match allowed {
            Ok(()) => AllowReply::Ok { value: () },
            Err(value) => AllowReply::Err { value },
        }))
    }

    fn send(&mut self, event: Event<SendPicks>) -> Result<Answer<SendReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let sketches = self.sketches.clone();
        mozaic_reactor::spawn(async move {
            let reply = WitResult::from(sketches.deliver(&id, &stream, payload.close).await);
            if let Err(reason) = mozaic_reactor::reply::<SendPicks>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(SEND_WITHIN))
    }

    fn build_prototype(
        &mut self,
        event: Event<BuildPrototype>,
    ) -> Result<Answer<BuildPrototypeReply>, String> {
        let Event { id, payload, .. } = event;
        let sketches = self.sketches.clone();
        mozaic_reactor::spawn(async move {
            let reply = WitResult::from(sketches.finish(&payload.path, true).await);
            if let Err(reason) = mozaic_reactor::reply::<BuildPrototype>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(SEND_WITHIN))
    }

    fn drop_prototype(
        &mut self,
        event: Event<DropPrototype>,
    ) -> Result<Answer<DropPrototypeReply>, String> {
        let Event { id, payload, .. } = event;
        let sketches = self.sketches.clone();
        mozaic_reactor::spawn(async move {
            let reply = WitResult::from(sketches.finish(&payload.path, false).await);
            if let Err(reason) = mozaic_reactor::reply::<DropPrototype>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(SEND_WITHIN))
    }

    fn noop(&mut self, _: Event<Noop>) -> Result<Answer<NoopReply>, String> {
        Ok(Answer::Now(pretended()))
    }

    fn next(&mut self, event: Event<Next>) -> Result<Answer<NextReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Next { key, chosen } = payload;
        let moved = self.sketches.path_of(&stream).and_then(|path| {
            let read = loaded(&path)?.read;
            let blocks = read.blocks.unwrap_or_default();
            if !steps::is_step(&chosen, &blocks) {
                return Err(format!("the sketch has no step named `{chosen}`"));
            }
            let remembered = self.sketches.remembered(&path);
            let pictures = pictures_of(&path);
            let context = Context {
                pictures: &|written| pictures.fetch(written),
                initial: &read.state,
                remembered: &remembered,
                terminals: &[],
                home: None,
                trust: Trust::Own,
                asking: None,
                notes: true,
                read_untrusted: false,
            };
            if let Some(taken) = steps::taking(&blocks, &key, &context) {
                self.sketches.keep_under(&id, &path, &key, &taken)?;
                self.sketches
                    .keep_under(&id, &path, &next_key(&key), &taken)?;
            }
            self.sketches
                .keep_under(&id, &path, steps::STEP_KEY, &json!(chosen))
        });
        Ok(Answer::Now(match moved {
            Ok(()) => NextReply::Ok { value: () },
            Err(value) => NextReply::Err { value },
        }))
    }

    fn step(&mut self, event: Event<Step>) -> Result<Answer<StepReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let Step { chosen } = payload;
        let moved = self.sketches.path_of(&stream).and_then(|path| {
            let blocks = loaded(&path)?.read.blocks.unwrap_or_default();
            if !steps::is_step(&chosen, &blocks) {
                return Err(format!("the sketch has no step named `{chosen}`"));
            }
            self.sketches
                .keep_under(&id, &path, steps::STEP_KEY, &json!(chosen))
        });
        Ok(Answer::Now(match moved {
            Ok(()) => StepReply::Ok { value: () },
            Err(value) => StepReply::Err { value },
        }))
    }
}

fn pretended() -> NoopReply {
    NoopReply::Err {
        value: ONLY_A_SAMPLE.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_in_a_sample_answers_that_it_is_only_a_sample() {
        assert!(matches!(
            pretended(),
            NoopReply::Err { value } if value == "Only a sample"
        ));
    }

    #[test]
    fn a_recent_sketch_expires_after_its_days_and_zero_days_keeps_it_for_good() {
        let day = DAY_MS;
        assert!(!expired(15 * day, 2 * day, 14));
        assert!(expired(17 * day, 2 * day, 14));
        assert!(!expired(1_000 * day, 0, 0));
    }

    #[test]
    fn how_long_ago_a_sketch_was_made_reads_in_the_biggest_unit() {
        assert_eq!(ago(20_000), "just now");
        assert_eq!(ago(4 * MINUTE_MS + 9), "4 min ago");
        assert_eq!(ago(3 * HOUR_MS), "3 h ago");
        assert_eq!(ago(30 * HOUR_MS), "yesterday");
        assert_eq!(ago(5 * DAY_MS), "5 days ago");
    }

    #[test]
    fn a_sketch_with_no_title_is_named_after_its_file() {
        assert_eq!(
            titled("/r/attention-settings.sketch.json"),
            "Attention settings"
        );
        assert_eq!(titled("/r/acme_stack.sketch.json"), "Acme stack");
    }

    #[test]
    fn a_kept_sketch_moves_and_never_replaces_one() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let from = dir.path().join("a.sketch.json");
        let to = dir.path().join("b.sketch.json");
        std::fs::write(&from, "one").expect("written");
        moved(&from, &to).expect("moved");
        assert!(!from.exists());
        assert_eq!(std::fs::read_to_string(&to).expect("read"), "one");
    }

    #[test]
    fn sketches_in_a_folder_are_the_files_that_end_in_sketch_json_by_name() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        for name in ["b.sketch.json", "a-flow.sketch.json", "notes.md", "c.json"] {
            std::fs::write(dir.path().join(name), "{}").expect("written");
        }
        let found = sketches_in(dir.path(), Home::Yours, None);
        let titles: Vec<&str> = found.iter().map(|file| file.title.as_str()).collect();
        assert_eq!(titles, ["A flow", "B"]);
        assert!(found.iter().all(|file| matches!(file.home, Home::Yours)));
        assert!(sketches_in(&dir.path().join("none"), Home::Yours, None).is_empty());
    }

    #[test]
    fn a_sketch_drawn_in_place_is_its_blocks_under_a_banner_naming_its_problems() {
        let fine = reader::read(
            shapes(),
            br#"{"blocks": [{"heading": "Status Codes"}, {"text": "Nine codes"}]}"#,
        );
        assert!(matches!(
            blocks_of("/sketches/fine.sketch.json", fine).as_slice(),
            [Block::Heading { value }, Block::Text { .. }] if value == "Status Codes"
        ));
        let wrong = reader::read(
            shapes(),
            br#"{"blocks": [{"heading": "Status Codes"}, {"nonsense": 1}]}"#,
        );
        assert!(matches!(
            blocks_of("/sketches/wrong.sketch.json", wrong).as_slice(),
            [Block::Banner(banner), Block::Heading { .. }] if banner.title == "This sketch has a problem"
        ));
        let broken = reader::read(shapes(), b"{");
        assert!(matches!(
            blocks_of("/sketches/broken.sketch.json", broken).as_slice(),
            [Block::Banner(_)]
        ));
    }

    #[test]
    fn a_path_is_full_with_home_spelled_out_and_dots_resolved() {
        assert_eq!(
            located(" ~/notes/../flow.sketch.json ", Some("/Users/me")),
            Ok("/Users/me/flow.sketch.json".to_owned())
        );
        assert_eq!(
            located("/repo/./.mozaic/sketches/a.sketch.json", None),
            Ok("/repo/.mozaic/sketches/a.sketch.json".to_owned())
        );
        assert!(located("flow.sketch.json", Some("/Users/me")).is_err());
        assert!(located("~/flow.sketch.json", None).is_err());
    }

    #[test]
    fn a_sketch_lives_in_recent_yours_or_its_project() {
        let recent = Path::new("/data/mozaic-sketch/recent");
        let yours = Path::new("/Users/me/.config/mozaic/sketches");
        let home = |path: &str| home_of(Path::new(path), Some(recent), Some(yours));
        assert_eq!(
            home("/data/mozaic-sketch/recent/flow.sketch.json"),
            Home::Recent
        );
        assert_eq!(
            home("/Users/me/.config/mozaic/sketches/acme.sketch.json"),
            Home::Yours
        );
        assert_eq!(
            home("/repo/.mozaic/sketches/attention.sketch.json"),
            Home::Project
        );
    }

    #[test]
    fn a_project_is_the_nearest_folder_holding_git() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let repo = dir.path().join("repo");
        let sketches = repo.join(".mozaic/sketches");
        std::fs::create_dir_all(&sketches).expect("folders");
        std::fs::write(repo.join(".git"), "gitdir: elsewhere").expect("a worktree's .git");
        let sketch = sketches.join("flow.sketch.json");
        assert_eq!(repo_of(&sketch), Some(repo.display().to_string()));
        assert_eq!(repo_of(&dir.path().join("loose.sketch.json")), None);
    }

    #[test]
    fn a_sketch_is_named_for_its_title_or_its_file() {
        assert_eq!(
            named_after("/r/attention-settings.sketch.json"),
            "attention-settings"
        );
        assert_eq!(named_after("/r/plain.json"), "plain");
        assert_eq!(named_after("/r/notes.md"), "notes.md");
        assert_eq!(
            slug("How a right-click reaches an extension!"),
            "how-a-right-click-reaches-an-extension"
        );
        assert_eq!(slug("  ✨  "), "sketch");
        assert_eq!(slug(&"long ".repeat(40)).len(), LONGEST_NAME - 1);
    }

    #[test]
    fn a_shown_sketch_is_saved_once_under_a_free_name() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let folder = dir.path().join("recent");
        let first = saved(&folder, Some("Flow"), "{\"blocks\": []}").expect("saved");
        assert!(first.ends_with("/recent/flow.sketch.json"), "{first}");
        let again = saved(&folder, Some("Flow"), "{\"blocks\": []}").expect("saved");
        assert_eq!(again, first);
        let other = saved(
            &folder,
            Some("Flow"),
            "{\"blocks\": [{\"heading\": \"x\"}]}",
        )
        .expect("saved");
        assert!(other.ends_with("/recent/flow-2.sketch.json"), "{other}");
        assert_eq!(
            std::fs::read_to_string(&other).expect("written"),
            "{\"blocks\": [{\"heading\": \"x\"}]}"
        );
    }

    #[test]
    fn a_revision_changes_with_the_bytes() {
        assert_eq!(revision(b"{}"), revision(b"{}"));
        assert_ne!(revision(b"{}"), revision(b"{ }"));
        assert_eq!(revision(b"").len(), 16);
    }
}
