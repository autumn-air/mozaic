use std::collections::BTreeSet;

use crate::adds::{self, Where};
use crate::folder;
use crate::gallery;
use crate::mozaic_catalog::{
    AboutRead, BuildingToolsNoted, Checkout, CommentsNoted, Extension, FeatureLine, FeaturesRead,
    Offered, PanelFound, Picture, Preview, Progress, ReadsNoted, ReviewComment, SavedScript,
    ShowsRead, Source, Stop, Template, UpdateReview,
};
use crate::newer;
use crate::offer::{self, Doing};
use crate::problems::{self, Kind, Unloaded};
use crate::scripts;
use crate::showme::{self, Kept, Line, Status};
use crate::store::{self, View};
use crate::store_page;
use crate::updates;
use crate::yours;
use mozaic_ui::{
    Action, ActivityLog, ActivityShows, Badge, Banner, Block, Choice, ChoiceOption, Code,
    EdgeStyle, Editor, Emphasis, Fact, Facts, FilterChip, FoldedText, Form, FormField, FormInput,
    Graph, GraphEdge, GraphNode, Grouping, Header, Image, ListEntry, Listing, Row, SectionHeading,
    Split, TextView, Tone,
};

const SHOW: &str = "mozaic:catalog/show";
const SHOW_ME: &str = "mozaic:catalog/show-me";
const SHOW_ME_LABEL: &str = "Show me";
const CUSTOMIZE: &str = "mozaic:devtools/customize";
const CHANGE_CORE: &str = "mozaic:devtools/change-core";
const OFFERS: &str = "offers";
const SOURCE: &str = "source";
const IMAGE: &str = "image";
const ACTIVITY: &str = "activity";
const LOG: &str = "log";
const AGENTS: &str = "agents";
pub(crate) const YOURS: &str = "yours";
const CUSTOMIZED: &str = "customized";
const CORE: &str = "core";
const PANELS: &str = "your-panels";
const DOWNLOADED: &str = "downloaded";
const DOWNLOADED_WORD: &str = "Downloaded";
const KEEP_PANEL: &str = "mozaic:catalog/keep-panel";
const LET_GO_PANEL: &str = "mozaic:catalog/let-go-panel";
const KEPT_WORD: &str = "Kept";
const UNKEPT_WORD: &str = "Not kept";
const NEEDS_YOU: &str = "needs-you";
const NEW: &str = ":new";
const ADD: &str = ":add";
const ADD_FROM: &str = ":add:";
const MAP: &str = ":map";
const NEW_EXTENSION: &str = "mozaic:devtools/make-extension";
const PREVIEW: &str = "mozaic:devtools/preview-extension";
const ADD_EXTENSION: &str = "mozaic:devtools/add-extension";
const BUILD_EXTENSION: &str = "mozaic:devtools/build-extension";
const REVIEWED: &str = "\nIt can\n";
const FIRST_TEMPLATE: &str = "sidebar-app";
const AUTHORS: &str = ":authors:";
const CHANGED: &str = ":changed:";
const UNDO: &str = ":undo:";
const TOOLS: &str = ":tools:";
const ADDS_SHOWN: usize = 5;
const BUILD: &str = "mozaic:devtools/build";
const FIX_LOAD: &str = "mozaic:devtools/fix-load";
const OPEN_FOLDER: &str = "mozaic:file/open-folder";
const PALETTE: [&str; 9] = [
    "purple", "orange", "cyan", "green", "yellow", "pink", "teal", "blue", "red",
];
const LEGEND: &str = "Each arrow points from an extension to one it uses: dashed where it hears that one's facts, solid where it only asks it, faint where it does without it. Click an extension for its page.";

pub(crate) fn name(pkg: &str) -> &str {
    pkg.rsplit(':').next().unwrap_or(pkg)
}

pub(crate) fn heading(value: &str) -> Block {
    Block::Heading {
        value: value.to_owned(),
    }
}

pub(crate) fn text(value: &str) -> Block {
    Block::Text {
        value: value.to_owned(),
    }
}

pub(crate) fn markdown(value: String) -> Block {
    Block::Markdown { value }
}

pub(crate) fn showing(label: String, pkg: Option<&str>) -> Action {
    Action {
        label,
        request: SHOW.to_owned(),
        payload: serde_json::json!({ "pkg": pkg }).to_string(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    }
}

pub(crate) fn choices(label: &str, options: &[(&str, &str)], chosen: &str) -> Block {
    Block::Tabs(Choice {
        label: label.to_owned(),
        options: options
            .iter()
            .map(|&(value, label)| ChoiceOption {
                value: value.to_owned(),
                label: label.to_owned(),
            })
            .collect(),
        chosen: chosen.to_owned(),
        sent: None,
    })
}

fn edges(extension: &Extension, installed: &BTreeSet<&str>) -> Vec<GraphEdge> {
    let heard: BTreeSet<&str> = extension
        .hears
        .iter()
        .filter_map(|heard| heard.split_once('/').map(|(pkg, _)| pkg))
        .collect();
    let used = extension.uses.iter().map(|used| used.pkg.as_str());
    let others: BTreeSet<&str> = heard
        .iter()
        .copied()
        .chain(used)
        .filter(|pkg| *pkg != extension.pkg && installed.contains(pkg))
        .collect();
    others
        .into_iter()
        .map(|pkg| GraphEdge {
            from: extension.pkg.clone(),
            to: pkg.to_owned(),
            style: if heard.contains(pkg) {
                EdgeStyle::Dashed
            } else {
                EdgeStyle::Solid
            },
            faint: extension
                .uses
                .iter()
                .any(|used| used.pkg == pkg && used.optional),
            label: None,
            ends: None,
            change: None,
        })
        .collect()
}

pub fn map(extensions: &[&Extension]) -> Block {
    let installed: BTreeSet<&str> = extensions
        .iter()
        .map(|extension| extension.pkg.as_str())
        .collect();
    Block::Graph(Graph {
        label: "Which extensions use which".to_owned(),
        nodes: extensions
            .iter()
            .map(|extension| GraphNode {
                id: extension.pkg.clone(),
                label: name(&extension.pkg).to_owned(),
                detail: Some(extension.version.clone()),
                tone: source_tone(extension),
                action: Some(showing(
                    format!("More about {}", name(&extension.pkg)),
                    Some(&extension.pkg),
                )),
                shape: None,
                change: None,
                at: None,
            })
            .collect(),
        edges: extensions
            .iter()
            .flat_map(|extension| edges(extension, &installed))
            .collect(),
    })
}

fn source_tone(extension: &Extension) -> Option<Tone> {
    match extension.source {
        Source::Shipped => None,
        Source::Yours if folder::is_download(extension) => None,
        Source::Yours | Source::Linked => Some(Tone::Info),
    }
}

fn kind(extension: &Extension) -> String {
    let whose = if extension.pkg.starts_with("mozaic:") {
        String::new()
    } else {
        format!(" · {}", extension.pkg)
    };
    match (extension.source, extension.replaces_shipped) {
        (Source::Shipped, _) => format!("Built in{whose}"),
        (Source::Linked, _) => format!("Linked{whose}"),
        (Source::Yours, _) if folder::is_download(extension) => {
            format!("{DOWNLOADED_WORD}{whose}")
        }
        (Source::Yours, true) => {
            format!("Your copy of the built-in {}", name(&extension.pkg))
        }
        (Source::Yours, false) => format!("Yours{whose}"),
    }
}

pub(crate) fn initials(title: &str) -> String {
    let mut words = title.split(['-', '_']).filter(|word| !word.is_empty());
    match (words.next(), words.next()) {
        (Some(first), Some(second)) => first
            .chars()
            .take(1)
            .chain(second.chars().take(1))
            .collect(),
        (Some(only), None) => only.chars().take(2).collect(),
        _ => "?".to_owned(),
    }
}

pub(crate) fn color_of(title: &str) -> &'static str {
    let sum: usize = title.bytes().map(usize::from).sum();
    PALETTE[sum % PALETTE.len()]
}

pub(crate) fn badge(text: &str, color: &str) -> Badge {
    Badge {
        text: text.to_owned(),
        tone: None,
        color: Some(color.to_owned()),
    }
}

fn offered_badge(progress: Option<&Progress>) -> Option<Badge> {
    progress
        .and_then(|progress| progress.upstream.as_ref())
        .map(|upstream| badge(yours::pr_word(upstream), "cyan"))
}

fn badges(extension: &Extension, progress: Option<&Progress>) -> Vec<Badge> {
    let whose = match extension.source {
        Source::Linked => Some(badge("Linked", "blue")),
        Source::Yours if folder::is_download(extension) => Some(badge(DOWNLOADED_WORD, "cyan")),
        Source::Yours if !extension.replaces_shipped => Some(badge("Yours", "teal")),
        Source::Yours | Source::Shipped => None,
    };
    let offered = offered_badge(progress);
    let in_store = progress
        .filter(|progress| progress.in_store && !extension.replaces_shipped)
        .map(|_| badge("In the store", "green"));
    extension
        .replaces_shipped
        .then(|| badge("Your copy", "purple"))
        .into_iter()
        .chain(whose)
        .chain(in_store)
        .chain(offered)
        .collect()
}

fn row_badge(extension: &Extension, progress: Option<&Progress>) -> Vec<Badge> {
    if let Some((tone, why)) = progress.and_then(yours::needs) {
        return vec![Badge {
            text: why.to_owned(),
            tone: Some(tone),
            color: None,
        }];
    }
    if let Some((tone, word)) = progress
        .filter(|_| extension.replaces_shipped)
        .and_then(yours::row_word)
    {
        return vec![Badge {
            text: word,
            tone: Some(tone),
            color: None,
        }];
    }
    if let Some((tone, word)) = progress
        .filter(|_| !extension.replaces_shipped)
        .and_then(yours::own_row_word)
    {
        return vec![Badge {
            text: word,
            tone: Some(tone),
            color: None,
        }];
    }
    let offered = offered_badge(progress);
    offered
        .into_iter()
        .chain(badges(extension, None))
        .take(1)
        .collect()
}

fn tags(extension: &Extension, place: Where, panel: bool) -> Vec<String> {
    let whose: &[&str] = match (extension.source, extension.replaces_shipped) {
        (Source::Shipped, _) => &[CORE],
        (Source::Yours, _) if folder::is_download(extension) => &[DOWNLOADED],
        (_, true) => &[YOURS, CUSTOMIZED, CORE],
        (_, false) => &[YOURS],
    };
    whose
        .iter()
        .copied()
        .chain(panel.then_some(PANELS))
        .chain([place.tag()])
        .map(str::to_owned)
        .collect()
}

const PANELS_RANK: usize = 2;
const DOWNLOADED_RANK: usize = 3;
const FIRST_PLACE_RANK: usize = 4;

fn rank(extension: &Extension, needs_you: bool, place: Where, panel: bool) -> usize {
    match (needs_you, extension.source) {
        (true, _) => 0,
        (false, Source::Yours) if folder::is_download(extension) => DOWNLOADED_RANK,
        (false, Source::Yours | Source::Linked) if panel => PANELS_RANK,
        (false, Source::Yours | Source::Linked) => 1,
        (false, Source::Shipped) => FIRST_PLACE_RANK + place.order(),
    }
}

fn is_before_built_in(entry: &ListEntry) -> bool {
    (0..FIRST_PLACE_RANK).any(|rank| entry.group.as_deref() == Some(group(rank)))
}

fn group(rank: usize) -> &'static str {
    match rank {
        0 => "Needs you",
        1 => "Yours",
        PANELS_RANK => "Your panels",
        DOWNLOADED_RANK => DOWNLOADED_WORD,
        placed => adds::ALL
            .get(placed - FIRST_PLACE_RANK)
            .map_or("Built in", |place| place.label()),
    }
}

fn entry(known: &Known, extension: &Extension, current: bool) -> ListEntry {
    let title = name(&extension.pkg);
    let progress = known.progress_of(extension);
    let place = known.place_of(extension);
    let needs = known.needs_of(extension);
    let ready = updates::is_ready(updates::own(extension, known.updates.updates));
    let badges = match known.stop_of(extension) {
        None if ready && needs.is_none() => vec![updates::badge()],
        Some(_) if progress.and_then(yours::needs).is_none() => vec![Badge {
            text: "Stopped".to_owned(),
            tone: Some(Tone::Bad),
            color: None,
        }],
        _ => row_badge(extension, progress),
    };
    let panel = known.is_panel(extension);
    let mut tags = tags(extension, place, panel);
    tags.extend(needs.map(|_| NEEDS_YOU.to_owned()));
    tags.extend(ready.then(|| updates::TAG.to_owned()));
    let (badges, actions, menu) = panel_parts(known, extension, badges);
    ListEntry {
        row: Row {
            tone: None,
            label: title.to_owned(),
            detail: None,
            panel: None,
            at: None,
        },
        actions,
        key: Some(extension.pkg.clone()),
        glyph: Some(initials(title)),
        color: Some(tint(extension)),
        current,
        open: Some(showing(format!("More about {title}"), Some(&extension.pkg))),
        rename: None,
        menu,
        workspace: None,
        icon: extension.icon.clone(),
        controls: Vec::new(),
        badges,
        edge: needs
            .map(|(tone, _)| tone)
            .or_else(|| progress.and_then(yours::edge)),
        tags,
        group: Some(group(rank(extension, needs.is_some(), place, panel)).to_owned()),
        mark: None,
        hint: sentence(extension, known.about_of(extension)),
        detail_lines: None,
        unfold: None,
    }
}

fn panel_parts(
    known: &Known,
    extension: &Extension,
    badges: Vec<Badge>,
) -> (Vec<Badge>, Vec<Action>, Vec<mozaic_ui::Entry>) {
    if !known.is_panel(extension) {
        return (badges, Vec::new(), Vec::new());
    }
    let sent = |label: &str, request: &str, emphasis| Action {
        label: label.to_owned(),
        request: request.to_owned(),
        payload: serde_json::json!({ "pkg": extension.pkg }).to_string(),
        strm: None,
        confirm: None,
        emphasis,
        icon: None,
        hint: None,
    };
    let let_go = mozaic_ui::Entry {
        label: "Let go".to_owned(),
        description: Some("Moves it to the Trash".to_owned()),
        current: false,
        does: mozaic_ui::Does::Request(mozaic_ui::Sent {
            request: LET_GO_PANEL.to_owned(),
            payload: serde_json::json!({ "pkg": extension.pkg }).to_string(),
        }),
        fold: None,
        shortcut: None,
    };
    let kept = known.is_kept(extension);
    let word = if kept { KEPT_WORD } else { UNKEPT_WORD };
    let plain = badges.iter().all(|badge| badge.text == "Yours");
    let badges = if plain {
        vec![Badge {
            text: word.to_owned(),
            tone: None,
            color: None,
        }]
    } else {
        badges
    };
    let actions = if kept {
        Vec::new()
    } else {
        vec![sent("Keep", KEEP_PANEL, Some(Emphasis::Quiet))]
    };
    (badges, actions, vec![let_go])
}

fn sentence(extension: &Extension, about: Option<&AboutRead>) -> Option<String> {
    about
        .and_then(|about| crate::about::first_sentence(&about.text))
        .or_else(|| extension.description.clone())
}

fn asks_to_fork(name: &str) -> String {
    format!(
        "Make your own copy of {name} to change? It builds on your Mac, and Mozaic trusts it as your own code from then on."
    )
}

fn unloaded_entry(known: &Known, problem: &Unloaded, current: bool) -> ListEntry {
    let whose = if problem.downloaded() {
        DOWNLOADED
    } else {
        YOURS
    };
    let ready = updates::is_ready(newer::of_unloaded(problem, known.updates.updates));
    ListEntry {
        hint: None,
        detail_lines: None,
        unfold: None,
        row: Row {
            tone: None,
            label: problem.name.clone(),
            detail: None,
            panel: None,
            at: None,
        },
        actions: Vec::new(),
        key: Some(problem.pkg.clone()),
        glyph: Some(initials(&problem.name)),
        color: Some(color_of(&problem.name).to_owned()),
        current,
        open: Some(showing(
            format!("More about {}", problem.name),
            Some(&problem.pkg),
        )),
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: None,
        controls: Vec::new(),
        badges: vec![Badge {
            text: problem.badge().to_owned(),
            tone: Some(Tone::Bad),
            color: None,
        }],
        edge: Some(Tone::Bad),
        tags: [whose, NEEDS_YOU]
            .into_iter()
            .chain(ready.then_some(updates::TAG))
            .map(str::to_owned)
            .collect(),
        group: Some(group(0).to_owned()),
        mark: None,
    }
}

const STOPPED_AT: usize = 2;
const FIX_STOPPED: &str = "mozaic:devtools/fix-stopped";

fn stopped_banner(extension: &Extension, stop: &Stop, customizable: bool) -> Banner {
    let name = name(&extension.pkg);
    let said = problems::stop_said(&stop.pkg, &stop.reason);
    let fix = (customizable && extension.source != Source::Shipped).then(|| Action {
        icon: Some("claude".to_owned()),
        confirm: folder::is_download(extension).then(|| asks_to_fork(name)),
        ..sending(
            "Fix it with your agent",
            FIX_STOPPED,
            serde_json::json!({ "name": folder::asked_as(extension), "said": said }),
        )
    });
    Banner {
        tone: Tone::Bad,
        title: format!("{name} stopped"),
        detail: Some(problems::stop_reason(&stop.reason)),
        output: None,
        details: Some(FoldedText {
            label: "Details".to_owned(),
            text: said,
        }),
        primary: fix,
        actions: Vec::new(),
    }
}

fn unloaded_banner(problem: &Unloaded, known: &Known) -> Banner {
    let customizable = known.customizable;
    let update = newer::of_unloaded(problem, known.updates.updates);
    let take_in = updates::take_in(update).filter(|_| customizable);
    let fix = (customizable && problem.kind != Kind::NeverRuns).then(|| Action {
        icon: Some("claude".to_owned()),
        confirm: problem.downloaded().then(|| asks_to_fork(&problem.name)),
        ..sending(
            "Fix it with your agent",
            FIX_LOAD,
            serde_json::json!({ "name": problem.name, "said": problem.said }),
        )
    });
    let open_folder = (!problem.downloaded()).then(|| {
        sending(
            "Open its folder",
            OPEN_FOLDER,
            serde_json::json!({ "path": problem.folder }),
        )
    });
    let (primary, then) = match take_in {
        Some(take_in) => (Some(take_in), fix),
        None => (fix, None),
    };
    Banner {
        tone: Tone::Bad,
        title: problem.title(),
        detail: Some(updates::why_off(
            &problem.reason,
            update,
            known.updates.checked,
        )),
        output: None,
        details: Some(FoldedText {
            label: "Details".to_owned(),
            text: problem.said.clone(),
        }),
        primary,
        actions: then.into_iter().chain(open_folder).collect(),
    }
}

fn unloaded_page(problem: &Unloaded, known: &Known) -> Vec<Block> {
    let running = problem.kind == Kind::DidntLoad
        && known
            .extensions
            .iter()
            .any(|extension| folder::same(&extension.folder, &problem.folder));
    let whose = if problem.downloaded() {
        DOWNLOADED_WORD
    } else {
        "Yours"
    };
    let mut blocks = vec![
        Block::Back(showing("All extensions".to_owned(), None)),
        Block::Header(Header {
            rename: None,
            title: problem.name.clone(),
            subtitle: Some(format!("{whose}, {}", problem.badge().to_lowercase())),
            description: None,
            glyph: Some(initials(&problem.name)),
            color: Some(color_of(&problem.name).to_owned()),
            icon: None,
            badges: Vec::new(),
            primary: None,
            actions: Vec::new(),
            menu: Vec::new(),
        }),
        Block::Banner(unloaded_banner(problem, known)),
    ];
    if running {
        blocks.push(text(
            "The version that loaded before is still running until this one loads.",
        ));
    }
    blocks
}

fn tint(extension: &Extension) -> String {
    extension
        .color
        .clone()
        .unwrap_or_else(|| color_of(name(&extension.pkg)).to_owned())
}

fn checkout_row(checkout: &Checkout) -> ListEntry {
    let (tone, detail) = match (&checkout.built, checkout.building) {
        (_, true) => (Tone::Info, "Building…".to_owned()),
        (Some(built), false) if built.ok => (Tone::Ok, built.said.clone()),
        (Some(built), false) => (Tone::Bad, built.said.clone()),
        (None, false) => (Tone::Idle, format!("From {}", checkout.folder)),
    };
    ListEntry {
        row: Row {
            tone: Some(tone),
            label: "Mozaic's own extensions".to_owned(),
            detail: Some(detail),
            panel: None,
            at: None,
        },
        actions: (!checkout.building)
            .then(|| Action {
                label: "Rebuild".to_owned(),
                request: BUILD.to_owned(),
                payload: "{}".to_owned(),
                strm: None,
                confirm: None,
                emphasis: None,
                icon: None,
                hint: None,
            })
            .into_iter()
            .collect(),
        key: None,
        glyph: None,
        color: None,
        current: false,
        open: None,
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: None,
        controls: Vec::new(),
        badges: Vec::new(),
        edge: None,
        tags: Vec::new(),
        group: Some("This checkout".to_owned()),
        mark: None,
        hint: None,
        detail_lines: None,
        unfold: None,
    }
}

pub(crate) fn chip(label: &str, tag: &str, tone: Option<Tone>) -> FilterChip {
    FilterChip {
        label: label.to_owned(),
        tag: tag.to_owned(),
        tone,
        sends: None,
    }
}

fn view_chip(label: &str, pkg: &str) -> FilterChip {
    FilterChip {
        label: label.to_owned(),
        tag: String::new(),
        tone: None,
        sends: Some(showing(label.to_owned(), Some(pkg))),
    }
}

pub struct Known<'a> {
    pub extensions: &'a [Extension],
    pub progress: &'a [Progress],
    pub templates: &'a [Template],
    pub preview: Option<&'a Preview>,
    pub checkout: Option<&'a Checkout>,
    pub core_changes: Option<&'a str>,
    pub abouts: &'a [AboutRead],
    pub features: &'a [FeaturesRead],
    pub shown_me: &'a Kept,
    pub reads: &'a [ReadsNoted],
    pub comments: &'a [CommentsNoted],
    pub shows: &'a [ShowsRead],
    pub unloaded: &'a [Unloaded],
    pub stops: &'a [Stop],
    pub tools: Option<&'a BuildingToolsNoted>,
    pub panels: &'a [PanelFound],
    pub kept_panels: &'a [String],
    pub scripts: &'a [SavedScript],
    pub updates: updates::Noted<'a>,
    pub store: store_page::Known<'a>,
    pub customizable: bool,
}

#[derive(Clone, Copy)]
pub enum Part {
    Authors,
    Changes,
    Undo,
    Tools,
}

impl Part {
    fn prefix(self) -> &'static str {
        match self {
            Part::Authors => AUTHORS,
            Part::Changes => CHANGED,
            Part::Undo => UNDO,
            Part::Tools => TOOLS,
        }
    }

    fn split(pkg: &str) -> (Option<Part>, &str) {
        [Part::Authors, Part::Changes, Part::Undo, Part::Tools]
            .into_iter()
            .find_map(|part| {
                pkg.strip_prefix(part.prefix())
                    .map(|rest| (Some(part), rest))
            })
            .unwrap_or((None, pkg))
    }
}

pub fn part_pkg(part: Part, pkg: &str) -> String {
    format!("{}{pkg}", part.prefix())
}

pub enum Shown<'a> {
    Overview,
    Extension(&'a Extension),
    Unloaded(&'a Unloaded),
    Authors(&'a Extension),
    Changes(&'a Extension),
    Undo(&'a Extension),
    Tools(&'a Extension),
    ToolsAlone(String),
    Update(String),
    New,
    Add,
    AddFrom(String),
    Map,
    Kit,
    Store,
    StoreEntry(String),
    Script(String),
}

pub fn shown<'a>(
    pkg: Option<&str>,
    extensions: &'a [Extension],
    unloaded: &'a [Unloaded],
    customizable: bool,
) -> Shown<'a> {
    match store::view_of(pkg) {
        View::Store => return Shown::Store,
        View::Entry(link) => return Shown::StoreEntry(link.to_owned()),
        View::Installed => {}
    }
    match pkg {
        Some(NEW) if customizable => Shown::New,
        Some(ADD) if customizable => Shown::Add,
        Some(from) if customizable && from.starts_with(ADD_FROM) => {
            Shown::AddFrom(from[ADD_FROM.len()..].to_owned())
        }
        Some(MAP) => Shown::Map,
        Some(gallery::KIT) => Shown::Kit,
        Some(pkg) if pkg.starts_with(scripts::PREFIX) => {
            Shown::Script(pkg[scripts::PREFIX.len()..].to_owned())
        }
        Some(pkg) if pkg.starts_with(updates::PAGE) => {
            Shown::Update(pkg[updates::PAGE.len()..].to_owned())
        }
        Some(pkg) if problems::broken_name(pkg).is_some() => unloaded
            .iter()
            .find(|each| each.pkg == pkg)
            .map_or(Shown::Overview, Shown::Unloaded),
        Some(pkg) => {
            let (part, pkg) = Part::split(pkg);
            match (extensions.iter().find(|each| each.pkg == pkg), part) {
                (Some(found), Some(Part::Authors)) => Shown::Authors(found),
                (Some(found), Some(Part::Changes)) if found.replaces_shipped => {
                    Shown::Changes(found)
                }
                (Some(found), Some(Part::Undo)) if found.replaces_shipped => Shown::Undo(found),
                (Some(found), Some(Part::Tools))
                    if customizable
                        && (found.source == Source::Shipped || folder::is_download(found)) =>
                {
                    Shown::Tools(found)
                }
                (Some(found), _) => Shown::Extension(found),
                (None, Some(Part::Tools)) if customizable => Shown::ToolsAlone(pkg.to_owned()),
                (None, _) => Shown::Overview,
            }
        }
        None => Shown::Overview,
    }
}

impl<'a> Known<'a> {
    fn page_of(&self, update: &str) -> Shown<'a> {
        let named = self.updates.named(update);
        let whole = self
            .extensions
            .iter()
            .find(|extension| updates::own(extension, named).is_some());
        let off = self
            .unloaded
            .iter()
            .find(|problem| newer::of_unloaded(problem, named).is_some());
        let over = self
            .extensions
            .iter()
            .find(|extension| updates::of(extension, named).is_some());
        whole
            .map(Shown::Extension)
            .or_else(|| off.map(Shown::Unloaded))
            .or_else(|| over.map(Shown::Extension))
            .unwrap_or(Shown::Overview)
    }

    fn review_of(&self, update: &str) -> Option<&'a UpdateReview> {
        self.updates
            .review
            .filter(|review| self.customizable && review.name == update)
    }

    fn progress_of(&self, extension: &Extension) -> Option<&Progress> {
        yours::of(extension, self.progress)
    }

    fn comments_of(&self, progress: Option<&Progress>) -> &[ReviewComment] {
        progress
            .and_then(|progress| {
                self.comments
                    .iter()
                    .find(|noted| noted.folder == progress.folder)
            })
            .map_or(&[][..], |noted| noted.comments.as_slice())
    }

    fn about_of(&self, extension: &Extension) -> Option<&AboutRead> {
        self.abouts.iter().find(|about| about.pkg == extension.pkg)
    }

    fn features_of(&self, extension: &Extension) -> &[FeatureLine] {
        self.features
            .iter()
            .find(|read| read.pkg == extension.pkg)
            .map_or(&[], |read| read.features.as_slice())
    }

    fn installed_count(&self) -> usize {
        self.unloaded.len()
            + self.extensions.len()
            + self.scripts.len()
            + usize::from(self.checkout.is_some())
    }

    fn place_of(&self, extension: &Extension) -> Where {
        adds::place(self.shows.iter().find(|shows| shows.pkg == extension.pkg))
    }

    fn stop_of(&self, extension: &Extension) -> Option<&Stop> {
        self.stops.iter().find(|stop| stop.pkg == extension.pkg)
    }

    fn needs_of(&self, extension: &Extension) -> Option<(Tone, &'static str)> {
        self.progress_of(extension)
            .and_then(yours::needs)
            .or_else(|| self.stop_of(extension).map(|_| (Tone::Bad, "Stopped")))
    }

    fn rank_of(&self, extension: &Extension) -> usize {
        rank(
            extension,
            self.needs_of(extension).is_some(),
            self.place_of(extension),
            self.is_panel(extension),
        )
    }

    fn is_panel(&self, extension: &Extension) -> bool {
        !folder::is_download(extension)
            && self.panels.iter().any(|panel| panel.pkg == extension.pkg)
    }

    fn is_kept(&self, extension: &Extension) -> bool {
        self.kept_panels.contains(&extension.pkg)
    }
}

fn saved_entries(known: &Known, current: Option<&str>) -> Vec<ListEntry> {
    known
        .scripts
        .iter()
        .map(|script| {
            let current = current == Some(scripts::pkg_of(script).as_str());
            scripts::entry(script, current)
        })
        .collect()
}

fn list(known: &Known, extensions: &[&Extension], current: Option<&str>) -> Vec<Block> {
    let mut entries: Vec<ListEntry> = known
        .unloaded
        .iter()
        .map(|problem| unloaded_entry(known, problem, current == Some(problem.pkg.as_str())))
        .chain(extensions.iter().map(|extension| {
            let current = current == Some(extension.pkg.as_str());
            entry(known, extension, current)
        }))
        .chain(known.checkout.map(checkout_row))
        .collect();
    let before_built_in = entries
        .iter()
        .position(|entry| !is_before_built_in(entry))
        .unwrap_or(entries.len());
    entries.splice(
        before_built_in..before_built_in,
        saved_entries(known, current),
    );
    let saved = (!known.scripts.is_empty()).then(|| chip(scripts::GROUP, scripts::TAG, None));
    let updates = updates::filter(known.updates, known.extensions, known.unloaded);
    let heading = updates::heading(
        known.updates,
        known.extensions,
        known.unloaded,
        known.customizable,
    );
    let mut blocks = vec![
        store_page::tabs(&View::Installed, known.installed_count()),
        store_page::filter(
            "Search extensions",
            std::iter::once(chip("Needs you", NEEDS_YOU, Some(Tone::Bad)))
                .chain(updates)
                .chain([
                    chip("Yours", YOURS, None),
                    chip("Your copies", CUSTOMIZED, None),
                    chip("Your panels", PANELS, None),
                    chip(DOWNLOADED_WORD, DOWNLOADED, None),
                    chip("Panels", Where::Panels.tag(), None),
                    chip("Rail apps", Where::Rail.tag(), None),
                    chip("Prompt line", Where::PromptLine.tag(), None),
                    chip("Behind the scenes", Where::BehindTheScenes.tag(), None),
                ])
                .chain(saved)
                .collect(),
            vec![
                view_chip("How they fit together", MAP),
                view_chip(gallery::TITLE, gallery::KIT),
            ],
        ),
    ];
    blocks.extend(heading);
    blocks.push(Block::Listing(Listing {
        selectable: None,
        entries,
        grouping: Grouping::ByGroup,
        fold_in_front: false,
        empty: Some("No extension matches.".to_owned()),
        reorder: None,
        stacked: None,
        fold_groups: Some(true),
    }));
    blocks
}

fn fitting_together(sorted: &[&Extension]) -> [Block; 3] {
    [heading("How they fit together"), text(LEGEND), map(sorted)]
}

fn making() -> Block {
    Block::Primary(showing("New extension".to_owned(), Some(NEW)))
}

fn titled(template: &str) -> String {
    let words = template.replace('-', " ");
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn page_header(title: &str, subtitle: &str, description: &str, glyph: &str) -> Block {
    Block::Header(Header {
        rename: None,
        title: title.to_owned(),
        subtitle: Some(subtitle.to_owned()),
        description: Some(description.to_owned()),
        glyph: Some(glyph.to_owned()),
        color: Some("teal".to_owned()),
        icon: None,
        badges: Vec::new(),
        primary: None,
        actions: Vec::new(),
        menu: Vec::new(),
    })
}

pub(crate) fn sending(label: &str, request: &str, payload: serde_json::Value) -> Action {
    Action {
        label: label.to_owned(),
        request: request.to_owned(),
        payload: payload.to_string(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn new_page(templates: &[Template], tools: Option<&BuildingToolsNoted>) -> Vec<Block> {
    let first = templates
        .iter()
        .find(|template| template.name == FIRST_TEMPLATE)
        .or(templates.first());
    let name = FormField {
        name: "name".to_owned(),
        label: "Name".to_owned(),
        input: FormInput::Line {
            value: "Lowercase words with dashes, like pr-watch".to_owned(),
        },
        value: String::new(),
        segmented: None,
    };
    let template = first.map(|first| FormField {
        name: "template".to_owned(),
        label: "Start from".to_owned(),
        input: FormInput::Choice {
            value: templates
                .iter()
                .map(|template| ChoiceOption {
                    value: template.name.clone(),
                    label: titled(&template.name),
                })
                .collect(),
        },
        value: first.name.clone(),
        segmented: None,
    });
    let back = showing("All extensions".to_owned(), None);
    let offer = offer::banner(Doing::Making, tools, &back);
    let mut blocks = vec![
        Block::Back(back),
        page_header(
            "New extension",
            "Yours, from a template",
            "Before you make one, look through the list: when one already does the job, change it with your agent instead.",
            "+",
        ),
    ];
    blocks.extend(offer.map(Block::Banner));
    blocks.extend([
        Block::Form(Form {
            fields: std::iter::once(name).chain(template).collect(),
            buttons: vec![sending("Create", NEW_EXTENSION, serde_json::json!({}))],
            off: None,
            preview: None,
            anchor: None,
        }),
        text("Create builds it, then opens it in a workspace of its own with Claude ready."),
        Block::Action(showing("Add from a git URL…".to_owned(), Some(ADD))),
    ]);
    blocks
}

fn added(preview: &Preview) -> Banner {
    let built = preview.said.contains(REVIEWED);
    let (tone, title, primary) = match (preview.ok, preview.added, built) {
        (true, true, _) => (Tone::Ok, format!("Added from {}", preview.url), None),
        (true, false, false) => (
            Tone::Info,
            format!("Ready to build from {}", preview.url),
            Some(sending(
                "Build and review",
                BUILD_EXTENSION,
                serde_json::json!({ "url": preview.url }),
            )),
        ),
        (true, false, true) => (
            Tone::Info,
            format!("Ready to add from {}", preview.url),
            Some(sending(
                "Add it",
                ADD_EXTENSION,
                serde_json::json!({ "url": preview.url }),
            )),
        ),
        (false, _, _) => (Tone::Bad, format!("Couldn't add {}", preview.url), None),
    };
    Banner {
        details: None,
        tone,
        title,
        detail: None,
        output: Some(preview.said.clone()),
        primary,
        actions: Vec::new(),
    }
}

fn preview_banner(
    preview: &Preview,
    tools: Option<&BuildingToolsNoted>,
    back: &Action,
) -> Option<Banner> {
    let needs_tools = preview.needs_tools == Some(true);
    needs_tools
        .then(|| offer::banner(Doing::Adding, tools, back))
        .flatten()
        .or_else(|| (preview.ok || !needs_tools).then(|| added(preview)))
}

fn add_page(
    preview: Option<&Preview>,
    from: Option<&str>,
    tools: Option<&BuildingToolsNoted>,
) -> Vec<Block> {
    let previewed = preview.filter(|preview| from.is_none_or(|from| preview.url == from));
    let url = FormField {
        name: "url".to_owned(),
        label: "Its git URL".to_owned(),
        input: FormInput::Line {
            value: "https://github.com/…".to_owned(),
        },
        value: from
            .map(str::to_owned)
            .or_else(|| {
                preview
                    .filter(|preview| !preview.added)
                    .map(|preview| preview.url.clone())
            })
            .unwrap_or_default(),
        segmented: None,
    };
    let back = from.map_or_else(
        || showing("All extensions".to_owned(), None),
        |_| showing("Store".to_owned(), Some(&store::store_pkg())),
    );
    let banner = previewed.and_then(|preview| preview_banner(preview, tools, &back));
    vec![
        Block::Back(back),
        page_header(
            "Add an extension",
            "Someone else's, from a git URL",
            "Mozaic looks for a release its author built, checks the files, and shows what it can do. Nothing of it runs until you choose Add it. If there is no such release, it clones the source and shows its commit and build scripts first. Build and review then builds it.",
            "↓",
        ),
        Block::Form(Form {
            fields: vec![url],
            buttons: vec![sending("Check it", PREVIEW, serde_json::json!({}))],
            off: None,
        preview: None,
        anchor: None,
        }),
    ]
    .into_iter()
    .chain(banner.map(Block::Banner))
    .collect()
}

fn storefront(known: &Known, shown: &Shown) -> Vec<Block> {
    let (view, link) = match shown {
        Shown::StoreEntry(link) => (View::Entry(link), Some(link.as_str())),
        _ => (View::Store, None),
    };
    let mut blocks = vec![
        store_page::tabs(&view, known.installed_count()),
        store_page::filter("Search the store", Vec::new(), Vec::new()),
    ];
    blocks.extend(store_page::list(&known.store, link));
    blocks.push(Block::Split(Split {
        chosen: link.is_some(),
    }));
    blocks.extend(
        link.map(|link| store_page::entry_page(&known.store, link))
            .unwrap_or_default(),
    );
    blocks
}

pub fn section(known: &Known, shown: Shown, chosen: Option<&str>) -> Vec<Block> {
    if known.extensions.is_empty() {
        return vec![text("Mozaic is still loading its extensions.")];
    }
    let (shown, review) = match shown {
        Shown::Update(name) => (known.page_of(&name), known.review_of(&name)),
        shown => (shown, None),
    };
    let mut sorted: Vec<&Extension> = known.extensions.iter().collect();
    sorted.sort_by_key(|extension| (known.rank_of(extension), name(&extension.pkg)));
    let script_pkg = match &shown {
        Shown::Script(name) => Some(format!("{}{name}", scripts::PREFIX)),
        _ => None,
    };
    let current = match shown {
        Shown::Extension(extension)
        | Shown::Authors(extension)
        | Shown::Changes(extension)
        | Shown::Undo(extension)
        | Shown::Tools(extension) => Some(extension.pkg.as_str()),
        Shown::Unloaded(problem) => Some(problem.pkg.as_str()),
        Shown::Overview
        | Shown::ToolsAlone(_)
        | Shown::Update(_)
        | Shown::New
        | Shown::Add
        | Shown::AddFrom(_)
        | Shown::Map
        | Shown::Kit
        | Shown::Store
        | Shown::StoreEntry(_) => None,
        Shown::Script(_) => script_pkg.as_deref(),
    };
    if let Shown::Store | Shown::StoreEntry(_) = shown {
        return storefront(known, &shown);
    }
    let mut blocks: Vec<Block> = list(known, &sorted, current);
    if known.customizable {
        blocks.push(making());
    }
    blocks.push(Block::Split(Split {
        chosen: review.is_some() || !matches!(shown, Shown::Overview),
    }));
    if let Some(review) = review {
        blocks.extend(update_page(review, &shown, known.tools));
        return blocks;
    }
    match shown {
        Shown::Extension(shown) => {
            let mut page = extension(
                shown,
                known.customizable,
                known
                    .progress_of(shown)
                    .map(|progress| (progress, known.comments_of(Some(progress)))),
                known.about_of(shown),
                known.features_of(shown),
                known.shown_me,
                known.core_changes,
            );
            if let Some(reads) = crate::reads::banner(shown, known.reads) {
                page.insert(STOPPED_AT, Block::Banner(reads));
            }
            let update = updates::own(shown, known.updates.updates);
            if let Some(update) = updates::banner(name(&shown.pkg), update, known.customizable) {
                page.insert(STOPPED_AT, Block::Banner(update));
            }
            if let Some(stop) = known.stop_of(shown) {
                page.insert(
                    STOPPED_AT,
                    Block::Banner(stopped_banner(shown, stop, known.customizable)),
                );
            }
            blocks.extend(page);
        }
        Shown::Unloaded(problem) => blocks.extend(unloaded_page(problem, known)),
        Shown::Authors(shown) => {
            let update = updates::of(shown, known.updates.updates);
            blocks.extend(authors(
                shown,
                chosen,
                known.extensions,
                updates::about(update, known.updates.checked),
            ));
        }
        Shown::Changes(shown) => blocks.extend(changes_page(shown, known.progress_of(shown))),
        Shown::Undo(shown) => blocks.extend(undo_page(shown, known.progress_of(shown))),
        Shown::Tools(shown) => blocks.extend(tools_page(shown, known)),
        Shown::ToolsAlone(pkg) => blocks.extend(tools_page_alone(&pkg, known.tools)),
        Shown::New => blocks.extend(new_page(known.templates, known.tools)),
        Shown::Add => blocks.extend(add_page(known.preview, None, known.tools)),
        Shown::AddFrom(link) => blocks.extend(add_page(known.preview, Some(&link), known.tools)),
        Shown::Store | Shown::StoreEntry(_) | Shown::Update(_) => {}
        Shown::Script(name) => match known.scripts.iter().find(|one| one.name == name) {
            Some(script) => blocks.extend(scripts::page(script)),
            None => blocks.extend(scripts::gone()),
        },
        Shown::Map => {
            blocks.push(Block::Back(showing("All extensions".to_owned(), None)));
            blocks.extend(fitting_together(&sorted));
        }
        Shown::Kit => blocks.extend(gallery::page(chosen)),
        Shown::Overview => blocks.extend(fitting_together(&sorted)),
    }
    blocks
}

fn customizing(extension: &Extension, checkout: Option<&str>) -> Action {
    let download = folder::is_download(extension);
    let request = if checkout.is_some() && !download {
        CHANGE_CORE
    } else {
        CUSTOMIZE
    };
    Action {
        confirm: download.then(|| asks_to_fork(name(&extension.pkg))),
        ..sending(
            "Change it with your agent…",
            request,
            serde_json::json!({ "name": folder::asked_as(extension) }),
        )
    }
}

fn header(
    extension: &Extension,
    customizable: bool,
    progress: Option<&Progress>,
    about: Option<&AboutRead>,
    checkout: Option<&str>,
) -> Header {
    let title = name(&extension.pkg);
    let (primary, actions) = match progress {
        Some(_) if customizable => (Some(yours::change_it(extension)), Vec::new()),
        Some(_) => (None, Vec::new()),
        None => (
            (customizable
                && (extension.source == Source::Shipped || folder::is_download(extension)))
            .then(|| customizing(extension, checkout)),
            Vec::new(),
        ),
    };
    Header {
        rename: None,
        title: title.to_owned(),
        subtitle: Some(kind(extension)),
        description: Some(
            sentence(extension, about)
                .unwrap_or_else(|| "Its WIT package doesn't say what it does yet.".to_owned()),
        ),
        glyph: Some(initials(title)),
        color: Some(tint(extension)),
        icon: extension.icon.clone(),
        badges: badges(extension, progress),
        primary,
        actions,
        menu: progress.map_or_else(Vec::new, |progress| yours::menu(extension, progress)),
    }
}

pub(crate) fn fact(label: &str, value: String, tone: Option<Tone>) -> Fact {
    Fact {
        label: label.to_owned(),
        value,
        tone,
        quoted: None,
        detail: None,
        was: None,
        change: None,
        aside: None,
    }
}

fn about(extension: &Extension, updates: Vec<Fact>) -> Block {
    Block::Facts(Facts {
        title: "About".to_owned(),
        facts: [
            fact("Package", extension.pkg.clone(), None),
            fact("Version", extension.version.clone(), None),
            fact("Folder", extension.folder.clone(), None),
        ]
        .into_iter()
        .chain(updates)
        .collect(),
        rows: None,
    })
}

fn listening(extension: &Extension) -> Option<Block> {
    (!extension.hears.is_empty()).then(|| {
        Block::Facts(Facts {
            title: "What it listens to".to_owned(),
            facts: extension
                .hears
                .iter()
                .map(|heard| {
                    let (pkg, fact_name) = heard.split_once('/').unwrap_or(("", heard));
                    fact(fact_name, format!("from {}", name(pkg)), None)
                })
                .collect(),
            rows: None,
        })
    })
}

fn does_without(pkg: &str, extensions: &[Extension]) -> String {
    extensions
        .iter()
        .find(|extension| extension.pkg == pkg)
        .map_or_else(
            || "Does without it: it isn't installed".to_owned(),
            |other| {
                format!(
                    "Works with other versions; {} is installed, so parts that use it may not work",
                    other.version
                )
            },
        )
}

fn using(extension: &Extension, extensions: &[Extension]) -> Option<Block> {
    (!extension.uses.is_empty()).then(|| {
        Block::Facts(Facts {
            title: "What it uses".to_owned(),
            facts: extension
                .uses
                .iter()
                .map(|used| {
                    let (tone, how) = match (used.optional, used.installed) {
                        (false, _) => (None, "Needs it to work".to_owned()),
                        (true, true) => (None, "Uses it when it's there".to_owned()),
                        (true, false) => (Some(Tone::Warn), does_without(&used.pkg, extensions)),
                    };
                    fact(name(&used.pkg), how, tone)
                })
                .collect(),
            rows: None,
        })
    })
}

fn tabs(extension: &Extension, chosen: &str) -> Block {
    let all: Vec<(&str, &str)> = [
        (OFFERS, "Overview"),
        (SOURCE, "WIT"),
        (ACTIVITY, "Activity"),
    ]
    .into_iter()
    .chain(extension.reactor.then_some((LOG, "Log")))
    .chain([(AGENTS, "For agents")])
    .collect();
    choices("For extension authors", &all, chosen)
}

fn source(extension: &Extension) -> [Block; 2] {
    let file = extension.pkg.rsplit(':').next().unwrap_or(&extension.pkg);
    [
        text(
            "How other extensions talk to it, written in WIT: the facts it records, the requests it carries out, and the queries it answers, each with what it says about it.",
        ),
        Block::Editor(Editor {
            path: format!("{}/wit/{file}.wit", extension.folder),
            load: "read-wit".to_owned(),
            save: None,
            args: Some(serde_json::json!({ "folder": extension.folder }).to_string()),
            content_kind: "wit".to_owned(),
            changed: None,
            view: TextView::Read,
            set_view: None,
            image: None,
            wrap_lines: None,
            line_numbers: None,
            close_brackets: None,
            auto_save: None,
            continue_lists: None,
            tools: None,
        }),
    ]
}

fn for_agents(extension: &Extension) -> [Block; 2] {
    let title = name(&extension.pkg);
    let asked_as = if folder::is_download(extension) {
        &extension.pkg
    } else {
        title
    };
    [
        Block::Markdown {
            value: format!(
                "What your agent reads about {title} when it runs `mozaic guide {asked_as}`, made just now from its WIT and `mozaic.toml`."
            ),
        },
        Block::Editor(Editor {
            path: format!("{}/mozaic guide {title}.md", extension.folder),
            load: "read-guide".to_owned(),
            save: None,
            args: Some(serde_json::json!({ "name": extension.pkg }).to_string()),
            content_kind: "guide".to_owned(),
            changed: None,
            view: TextView::Read,
            set_view: None,
            image: None,
            wrap_lines: None,
            line_numbers: None,
            close_brackets: None,
            auto_save: None,
            continue_lists: None,
            tools: None,
        }),
    ]
}

fn activity(pkg: &str, shows: ActivityShows, about: &str) -> [Block; 2] {
    [
        text(about),
        Block::Activity(ActivityLog {
            pkg: pkg.to_owned(),
            shows,
        }),
    ]
}

fn changing_in_checkout(title: &str, root: &str) -> String {
    if root.is_empty() {
        format!(
            "Your agent changes {title} on a new branch of your Mozaic checkout, as Core changes says. Set Checkout in Settings first."
        )
    } else {
        format!(
            "Your agent changes {title} in {root}/extensions/{title}, on a new branch of your checkout, as Core changes says."
        )
    }
}

fn back_to(extension: &Extension) -> Block {
    Block::Back(showing(
        name(&extension.pkg).to_owned(),
        Some(&extension.pkg),
    ))
}

pub fn extension(
    extension: &Extension,
    customizable: bool,
    progress: Option<(&Progress, &[ReviewComment])>,
    about: Option<&AboutRead>,
    features: &[FeatureLine],
    answers: &Kept,
    checkout: Option<&str>,
) -> Vec<Block> {
    let title = name(&extension.pkg);
    let (progress, comments) = progress.map_or((None, &[][..]), |(progress, comments)| {
        (Some(progress), comments)
    });
    let mut blocks = vec![
        Block::Back(showing("All extensions".to_owned(), None)),
        Block::Header(header(extension, customizable, progress, about, checkout)),
    ];
    if let (None, Some(root), true, Source::Shipped) =
        (progress, checkout, customizable, extension.source)
    {
        blocks.push(text(&changing_in_checkout(title, root)));
    }
    if let Some(progress) = progress {
        if !yours::changed(progress) {
            blocks.push(text(&format!(
                "Your agent works in the terminal of the Extension: {} workspace. {title} rebuilds each time a file changes, so you can try it as you go.",
                folder::name(&extension.folder)
            )));
        }
        blocks.extend(yours::copy(extension, title, progress, comments));
    }
    let pictures = about.map_or(&[][..], |about| about.pictures.as_slice());
    let (first, rest) = pictures.split_at(pictures.len().min(1));
    let about_it: Vec<Block> = first
        .iter()
        .map(pictured)
        .chain(adds(extension, title, features, answers))
        .chain(rest.iter().map(pictured))
        .collect();
    if progress.is_some() && extension.replaces_shipped {
        blocks.push(Block::Section(SectionHeading {
            rename: None,
            title: format!("About {title}"),
            count: None,
            folds: u32::try_from(about_it.len()).ok(),
            closed: Some(true),
            sort: None,
            actions: Vec::new(),
            priority: None,
            remember: None,
            check: None,
        }));
    }
    blocks.extend(about_it);
    blocks.push(Block::Action(showing(
        "For extension authors ›".to_owned(),
        Some(&part_pkg(Part::Authors, &extension.pkg)),
    )));
    blocks
}

fn changes_page(extension: &Extension, progress: Option<&Progress>) -> Vec<Block> {
    let title = name(&extension.pkg);
    std::iter::once(back_to(extension))
        .chain(
            progress
                .into_iter()
                .flat_map(|progress| yours::changes(extension, title, progress)),
        )
        .collect()
}

fn tools_page(shown: &Extension, known: &Known) -> Vec<Block> {
    let back = showing(name(&shown.pkg).to_owned(), Some(&shown.pkg));
    let banner = offer::banner(Doing::Changing, known.tools, &back)
        .unwrap_or_else(|| offer::ready(Some(customizing(shown, None))));
    vec![
        Block::Back(back),
        Block::Header(header(shown, false, None, known.about_of(shown), None)),
        Block::Banner(banner),
    ]
}

fn tools_page_alone(pkg: &str, tools: Option<&BuildingToolsNoted>) -> Vec<Block> {
    let back = showing("All extensions".to_owned(), None);
    let banner = offer::banner(Doing::Changing, tools, &back).unwrap_or_else(|| offer::ready(None));
    vec![
        Block::Back(back),
        Block::Header(small_header(name(pkg).to_owned(), name(pkg), None)),
        Block::Banner(banner),
    ]
}

fn small_header(title: String, name: &str, extension: Option<&Extension>) -> Header {
    Header {
        rename: None,
        title,
        subtitle: None,
        description: None,
        glyph: Some(initials(name)),
        color: Some(extension.map_or_else(|| color_of(name).to_owned(), tint)),
        icon: extension.and_then(|extension| extension.icon.clone()),
        badges: Vec::new(),
        primary: None,
        actions: Vec::new(),
        menu: Vec::new(),
    }
}

fn update_page(
    review: &UpdateReview,
    page: &Shown,
    tools: Option<&BuildingToolsNoted>,
) -> Vec<Block> {
    let title = name(&review.name);
    let (extension, label, pkg) = match page {
        Shown::Extension(extension) => (
            Some(*extension),
            name(&extension.pkg),
            Some(extension.pkg.as_str()),
        ),
        Shown::Unloaded(problem) => (None, problem.name.as_str(), Some(problem.pkg.as_str())),
        _ => (None, "All extensions", None),
    };
    let back = showing(label.to_owned(), pkg);
    let banner = review
        .needs_tools
        .then(|| offer::banner(Doing::Adding, tools, &back))
        .flatten()
        .unwrap_or_else(|| {
            let open = showing("Open its page".to_owned(), pkg);
            updates::review_banner(title, review, open)
        });
    let header = Header {
        subtitle: updates::versions(review),
        ..small_header(format!("Update {title}"), title, extension)
    };
    vec![
        Block::Back(back),
        Block::Header(header),
        Block::Banner(banner),
    ]
    .into_iter()
    .chain(updates::comparing(review))
    .collect()
}

fn undo_page(extension: &Extension, progress: Option<&Progress>) -> Vec<Block> {
    let title = name(&extension.pkg);
    std::iter::once(back_to(extension))
        .chain(
            progress
                .into_iter()
                .flat_map(|_| yours::undo(extension, title)),
        )
        .collect()
}

pub fn authors(
    extension: &Extension,
    chosen: Option<&str>,
    extensions: &[Extension],
    updates: Vec<Fact>,
) -> Vec<Block> {
    let mut blocks = vec![back_to(extension), heading("For extension authors")];
    match chosen {
        Some(SOURCE) => {
            blocks.push(tabs(extension, SOURCE));
            blocks.extend(source(extension));
        }
        Some(ACTIVITY) => {
            blocks.push(tabs(extension, ACTIVITY));
            blocks.extend(activity(
                &extension.pkg,
                ActivityShows::Records,
                "The facts it logs, the requests it makes and is asked, and how it answers them, as they happen. Click one for its details.",
            ));
        }
        Some(LOG) if extension.reactor => {
            blocks.push(tabs(extension, LOG));
            blocks.extend(activity(
                &extension.pkg,
                ActivityShows::Log,
                "What it prints while it runs, as it prints it.",
            ));
        }
        Some(AGENTS) => {
            blocks.push(tabs(extension, AGENTS));
            blocks.extend(for_agents(extension));
        }
        _ => {
            blocks.push(tabs(extension, OFFERS));
            blocks.extend(offers(extension, extensions, updates));
            blocks.push(gallery::opening());
        }
    }
    blocks
}

fn pictured(picture: &Picture) -> Block {
    Block::Image(Image {
        alt: picture.alt.clone(),
        caption: picture.caption.clone(),
        width: None,
        content: None,
        format: None,
        path: Some(picture.path.clone()),
        load: Some(IMAGE.to_owned()),
    })
}

const ADDED_DETAIL_LINES: u32 = 2;

fn show_me_button(pkg: &str, id: &str) -> Action {
    Action {
        emphasis: Some(Emphasis::Quiet),
        ..sending(
            SHOW_ME_LABEL,
            SHOW_ME,
            serde_json::json!({ "pkg": pkg, "feature": id, "again": false }),
        )
    }
}

fn answer_badge(status: Status) -> (Vec<Badge>, Option<String>) {
    let quiet = |text: String, tone| Badge {
        text,
        tone: Some(tone),
        color: None,
    };
    match status {
        Status::Unasked => (Vec::new(), None),
        Status::Asking => (vec![quiet(showme::ASKING.to_owned(), Tone::Idle)], None),
        Status::Answered(at) => (
            vec![quiet(showme::ANSWERED.to_owned(), Tone::Idle)],
            Some(format!("{} {at}", showme::ANSWERED)),
        ),
        Status::Failed(why) => (
            vec![quiet("Not answered".to_owned(), Tone::Warn)],
            Some(why.to_owned()),
        ),
    }
}

fn added_entry(extension: &Extension, line: Line, answers: &Kept) -> ListEntry {
    let title = name(&extension.pkg);
    let (badges, hint) = answer_badge(answers.status(&extension.pkg, &line.id));
    ListEntry {
        row: Row {
            tone: None,
            label: line.label,
            detail: line.detail,
            panel: None,
            at: None,
        },
        actions: vec![show_me_button(&extension.pkg, &line.id)],
        key: None,
        glyph: Some(initials(title)),
        color: Some(tint(extension)),
        current: false,
        open: None,
        rename: None,
        menu: Vec::new(),
        workspace: None,
        icon: extension.icon.clone(),
        controls: Vec::new(),
        badges,
        edge: None,
        tags: Vec::new(),
        group: None,
        mark: None,
        hint,
        detail_lines: Some(ADDED_DETAIL_LINES),
        unfold: None,
    }
}

fn added_list(entries: Vec<ListEntry>) -> Block {
    Block::Listing(Listing {
        selectable: None,
        entries,
        grouping: Grouping::AsGiven,
        fold_in_front: false,
        empty: None,
        reorder: None,
        stacked: None,
        fold_groups: None,
    })
}

fn added_section(title: &str, count: Option<String>, folds: Option<u32>) -> Block {
    Block::Section(SectionHeading {
        rename: None,
        title: title.to_owned(),
        count,
        folds,
        closed: folds.map(|_| true),
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    })
}

fn adds(
    extension: &Extension,
    title: &str,
    features: &[FeatureLine],
    answers: &Kept,
) -> Vec<Block> {
    let rows = showme::lines(extension, title, features);
    if rows.is_empty() {
        return vec![text(
            "Nothing on screen of its own. It works through the extensions that build on it.",
        )];
    }
    let total = rows.len();
    let mut entries: Vec<ListEntry> = rows
        .into_iter()
        .map(|line| added_entry(extension, line, answers))
        .collect();
    let later = entries.split_off(entries.len().min(ADDS_SHOWN));
    let count = if later.is_empty() {
        total.to_string()
    } else {
        format!("{ADDS_SHOWN} of {total}")
    };
    let mut blocks = vec![
        added_section("What it adds", Some(count), None),
        added_list(entries),
    ];
    if !later.is_empty() {
        blocks.push(added_section(
            &format!("{} more", later.len()),
            None,
            Some(1),
        ));
        blocks.push(added_list(later));
    }
    blocks
}

fn hearing(extension: &Extension) -> Option<Block> {
    let facts: Vec<&str> = extension
        .facts
        .iter()
        .map(|fact| fact.name.as_str())
        .collect();
    (!facts.is_empty()).then(|| {
        Block::Code(Code {
            text: format!(
                "interface reacts {{\n  use {}/facts@{}.{{{}}};\n}}",
                extension.pkg,
                extension.version,
                facts.join(", ")
            ),
            language: Some("wit".to_owned()),
        })
    })
}

fn offers(extension: &Extension, extensions: &[Extension], updates: Vec<Fact>) -> Vec<Block> {
    let offered = [
        ("What it announces", &extension.facts),
        ("What it does when asked", &extension.requests),
        ("What it answers", &extension.queries),
    ];
    let mut blocks: Vec<Block> = offered
        .iter()
        .filter(|(_, items)| !items.is_empty())
        .flat_map(|(title, items)| {
            let lines: Vec<String> = items
                .iter()
                .map(|item: &Offered| {
                    let doc = item.doc.as_deref().unwrap_or("Not described yet.");
                    format!("- `{}`: {doc}", item.name)
                })
                .collect();
            [
                Block::Section(SectionHeading {
                    rename: None,
                    title: (*title).to_owned(),
                    count: Some(items.len().to_string()),
                    folds: Some(1),
                    closed: None,
                    sort: None,
                    actions: Vec::new(),
                    priority: None,
                    remember: None,
                    check: None,
                }),
                markdown(lines.join("\n")),
            ]
        })
        .collect();
    if blocks.is_empty() {
        blocks.push(text("It offers nothing for other extensions yet."));
    }
    blocks.extend(listening(extension));
    blocks.extend(using(extension, extensions));
    blocks.push(about(extension, updates));
    if let Some(code) = hearing(extension) {
        blocks.push(text("To hear its facts, add them to your WIT:"));
        blocks.push(code);
    }
    blocks
}

#[cfg(test)]
mod tests {
    use crate::mozaic_catalog::{ExtensionUpdate, UpdateStage, UpdateState, Used};
    use crate::updates::tests::{review, update};

    use super::*;

    static NO_ANSWERS: Kept = Kept {
        shown_me: Vec::new(),
        waiting: Vec::new(),
    };

    fn git() -> Extension {
        Extension {
            pkg: "mozaic:git".into(),
            version: "0.1.0".into(),
            description: Some("Follows each terminal's repo.".into()),
            source: Source::Yours,
            replaces_shipped: true,
            folder: "/me/extensions/git".into(),
            reactor: true,
            facts: vec![Offered {
                name: "repo-seen".into(),
                doc: Some("A terminal's repo.".into()),
            }],
            requests: Vec::new(),
            queries: vec![Offered {
                name: "current-repo".into(),
                doc: None,
            }],
            hears: vec!["mozaic:terminal/cwd-changed".into()],
            settings: false,
            apps: Vec::new(),
            scratches: Vec::new(),
            tools: vec!["current-repo".into()],
            icon: None,
            color: None,
            uses: vec![
                Used {
                    pkg: "mozaic:terminal".into(),
                    optional: false,
                    installed: true,
                },
                Used {
                    pkg: "mozaic:agent".into(),
                    optional: true,
                    installed: false,
                },
            ],
        }
    }

    fn labels(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .map(|block| match block {
                Block::Heading { value }
                | Block::Text { value }
                | Block::Markdown { value }
                | Block::Caption { value } => value.clone(),
                Block::Code(code) => format!(
                    "```{}\n{}",
                    code.language.clone().unwrap_or_default(),
                    code.text
                ),
                Block::Row(row) => {
                    format!("{} | {}", row.label, row.detail.clone().unwrap_or_default())
                }
                Block::Action(action) => format!("[{}] {}", action.label, action.payload),
                Block::Back(action) => format!("[‹ {}] {}", action.label, action.payload),
                Block::Primary(action) => format!("[{}!] {}", action.label, action.payload),
                Block::Bar(bar) => format!("[bar {}: {}%]", bar.label, bar.percent),
                Block::Checklist(checklist) => format!("[checklist: {}]", checklist.checks.len()),
                Block::Empty(empty) => format!("[empty {}]", empty.title),
                Block::Section(section) => format!(
                    "[section {}: {}]",
                    section.title,
                    section.count.clone().unwrap_or_default()
                ),
                Block::Split(split) => format!("[split {}]", split.chosen),
                Block::Pages(pages) => format!("[pages {}]", pages.titles.join(" / ")),
                Block::Header(header) => format!(
                    "[header {}: {} | {}{}]",
                    header.title,
                    header.subtitle.clone().unwrap_or_default(),
                    header
                        .badges
                        .iter()
                        .map(|badge| badge.text.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    header
                        .primary
                        .as_ref()
                        .map(|primary| format!(" | {}!", primary.label))
                        .unwrap_or_default()
                        + &header
                            .actions
                            .iter()
                            .map(|action| format!(" + {}", action.label))
                            .collect::<String>()
                ),
                Block::Banner(banner) => format!("[{:?} {}]", banner.tone, banner.title),
                Block::Facts(facts) => format!(
                    "[{}: {}]",
                    facts.title,
                    facts
                        .facts
                        .iter()
                        .map(|fact| format!("{} {}", fact.label, fact.value))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                Block::Filter(filter) => {
                    let chips: Vec<&str> = filter
                        .chips
                        .iter()
                        .map(|chip| chip.label.as_str())
                        .collect();
                    format!("[{}: {}]", filter.placeholder, chips.join(" / "))
                }
                Block::Ask(ask) => format!("[{}…] {}", ask.label, ask.asked.field),
                Block::Listing(listing) => listing
                    .entries
                    .iter()
                    .map(|entry| entry.row.label.clone())
                    .collect::<Vec<_>>()
                    .join(" | "),
                Block::Tree(tree) => tree.label.clone(),
                Block::FileTree(tree) => tree.label.clone(),
                Block::Choice(choice) => format!("{}: {}", choice.label, choice.chosen),
                Block::Form(form) => {
                    let fields: Vec<&str> = form
                        .fields
                        .iter()
                        .map(|field| field.label.as_str())
                        .collect();
                    format!("[form] {}", fields.join(" / "))
                }
                Block::Menu(item) => format!("[{} ▾]", item.text),
                Block::Tabs(tabs) => {
                    let options: Vec<&str> = tabs
                        .options
                        .iter()
                        .map(|option| option.label.as_str())
                        .collect();
                    format!("{}: {} ({})", tabs.label, options.join(" / "), tabs.chosen)
                }
                Block::Editor(editor) => format!("[editor] {}", editor.path),
                Block::Table(table) => format!("[table] {}", table.columns.join(" | ")),
                Block::Output(output) => format!("[output] {} pages", output.pages.len()),
                Block::Terminal(_) => "[terminal]".to_owned(),
                Block::Prose(prose) => prose.text.clone(),
                Block::Diff(diff) => format!("[diff] {}", diff.path),
                Block::Steps(steps) => format!("[{} {}]", steps.items.len(), steps.many),
                Block::Toggle(toggle) => format!("[{}: {}]", toggle.label, toggle.on),
                Block::Picks(picks) => format!("[picks {}]", picks.chosen.join(", ")),
                Block::Meter(meter) => format!("[{} / {}]", meter.used.0, meter.size.0),
                Block::Activity(activity) => format!("[{:?} of {}]", activity.shows, activity.pkg),
                Block::Web(page) => format!("[web {}]", page.url),
                Block::Stored(stored) => format!("[stored {}]", stored.content),
                Block::Made(made) => {
                    format!("[made {}]", made.label.as_deref().unwrap_or_default())
                }
                Block::Board(board) => format!("[board {}: {}]", board.label, board.columns.len()),
                Block::Popover(popover) => format!("[{} ▾]", popover.text),
                Block::Include(include) => format!("[include {}]", include.query),
                Block::Progress(progress) => format!("[progress {}]", progress.label),
                Block::Image(image) => format!("[image {}]", image.alt),
                Block::Opened(opened) => format!("[opened {}]", opened.panels.len()),
                Block::Headline(headline) => format!("[headline {}]", headline.title),
                Block::Card(card) => format!("[card holding {}]", card.holds),
                Block::Event(event) => format!("[event {}]", event.text),
                Block::Graph(graph) => format!(
                    "[graph {}: {}]",
                    graph.nodes.len(),
                    graph
                        .edges
                        .iter()
                        .map(|edge| format!("{}->{}", name(&edge.from), name(&edge.to)))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
                Block::CodePlaces(code) => format!("[code places {}]", code.places.len()),
                Block::Stats { value } => format!("[stats {}]", value.len()),
                Block::Excerpt(excerpt) => format!("[excerpt {}]", excerpt.path),
                Block::Group(group) => format!("[group holding {}]", group.holds),
                Block::Chart(chart) => format!("[chart {}]", chart.title),
                Block::Shortcut { value } => format!("[keys {value}]"),
                Block::Breadcrumbs { value } => format!("[trail of {}]", value.len()),
                Block::Conflict(conflict) => format!("[conflict {}]", conflict.path),
                Block::Options(options) => format!("[options {}]", options.options.len()),
            })
            .collect()
    }

    fn picture(file: &str) -> crate::mozaic_catalog::Picture {
        crate::mozaic_catalog::Picture {
            path: format!("/x/git/screenshots/{file}.png"),
            alt: file.into(),
            caption: None,
        }
    }

    fn feature(id: &str, date: &str) -> FeatureLine {
        FeatureLine {
            id: id.into(),
            date: date.into(),
            title: format!("Title {id}"),
            how: format!("How {id}"),
        }
    }

    fn header_of(blocks: &[Block]) -> &Header {
        blocks
            .iter()
            .find_map(|block| match block {
                Block::Header(header) => Some(header),
                _ => None,
            })
            .expect("a header")
    }

    #[test]
    fn a_page_leads_with_its_one_sentence_and_its_picture_before_what_it_adds() {
        let about = AboutRead {
            pkg: "mozaic:git".into(),
            text: "Shows the branch you're on. It also does more.\n\nAnd a second paragraph."
                .into(),
            pictures: vec![picture("chip"), picture("second")],
        };
        let features = [feature("new", "2026-12-09"), feature("old", "2026-11-01")];
        let blocks = extension(
            &git(),
            true,
            None,
            Some(&about),
            &features,
            &Kept::default(),
            None,
        );
        assert_eq!(
            header_of(&blocks).description.as_deref(),
            Some("Shows the branch you're on.")
        );
        assert!(
            !blocks
                .iter()
                .any(|block| matches!(block, Block::Markdown { .. }))
        );
        let kinds: Vec<&str> = blocks
            .iter()
            .map(|block| match block {
                Block::Image(_) => "image",
                Block::Section(_) => "section",
                Block::Listing(_) => "listing",
                _ => "other",
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "other", "other", "image", "section", "listing", "image", "other"
            ]
        );
        let Block::Image(image) = &blocks[2] else {
            panic!("an image")
        };
        assert_eq!(image.path.as_deref(), Some("/x/git/screenshots/chip.png"));
        assert_eq!(image.load.as_deref(), Some("image"));
    }

    #[test]
    fn what_it_adds_is_one_row_per_feature_newest_first_and_folds_after_five() {
        let dates = [
            "2026-01-01",
            "2026-02-01",
            "2026-03-01",
            "2026-04-01",
            "2026-05-01",
            "2026-06-01",
            "2026-07-01",
        ];
        let features = crate::adds::newest_first(
            dates
                .iter()
                .enumerate()
                .map(|(at, date)| feature(&at.to_string(), date))
                .collect(),
        );
        let blocks = extension(&git(), true, None, None, &features, &Kept::default(), None);
        let listings: Vec<&Listing> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Listing(listing) => Some(listing),
                _ => None,
            })
            .collect();
        let rows = |listing: &Listing| -> Vec<(String, Option<String>)> {
            listing
                .entries
                .iter()
                .map(|entry| (entry.row.label.clone(), entry.row.detail.clone()))
                .collect()
        };
        assert_eq!(
            rows(listings[0]),
            [
                ("Title 6".to_owned(), Some("How 6".to_owned())),
                ("Title 5".to_owned(), Some("How 5".to_owned())),
                ("Title 4".to_owned(), Some("How 4".to_owned())),
                ("Title 3".to_owned(), Some("How 3".to_owned())),
                ("Title 2".to_owned(), Some("How 2".to_owned())),
            ]
        );
        assert_eq!(
            rows(listings[1]),
            [
                ("Title 1".to_owned(), Some("How 1".to_owned())),
                ("Title 0".to_owned(), Some("How 0".to_owned())),
            ]
        );
        let sections: Vec<String> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Section(section) => Some(format!(
                    "{} {} {:?} {:?}",
                    section.title,
                    section.count.as_deref().unwrap_or_default(),
                    section.folds,
                    section.closed
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            sections,
            [
                "What it adds 5 of 7 None None",
                "2 more  Some(1) Some(true)"
            ]
        );
    }

    #[test]
    fn what_it_adds_rows_show_two_lines_of_how_and_a_button_for_the_rest() {
        let features = crate::adds::newest_first(vec![feature("0", "2026-01-01")]);
        let blocks = extension(&git(), true, None, None, &features, &Kept::default(), None);
        let Some(Block::Listing(listing)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Listing(_)))
        else {
            panic!("a listing")
        };
        assert_eq!(listing.entries[0].detail_lines, Some(2));
    }

    #[test]
    fn every_what_it_adds_line_has_a_quiet_show_me_that_asks_for_its_feature() {
        let features = [feature("one", "2026-12-02"), feature("two", "2026-12-01")];
        let blocks = extension(&git(), true, None, None, &features, &Kept::default(), None);
        let Some(Block::Listing(listing)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Listing(_)))
        else {
            panic!("a listing")
        };
        let asks: Vec<(&str, &str, &str, Option<Emphasis>)> = listing
            .entries
            .iter()
            .flat_map(|entry| {
                entry.actions.iter().map(|action| {
                    (
                        action.label.as_str(),
                        action.request.as_str(),
                        action.payload.as_str(),
                        action.emphasis,
                    )
                })
            })
            .collect();
        assert_eq!(listing.entries.len(), 2);
        assert_eq!(
            asks,
            [
                (
                    "Show me",
                    "mozaic:catalog/show-me",
                    r#"{"again":false,"feature":"one","pkg":"mozaic:git"}"#,
                    Some(Emphasis::Quiet)
                ),
                (
                    "Show me",
                    "mozaic:catalog/show-me",
                    r#"{"again":false,"feature":"two","pkg":"mozaic:git"}"#,
                    Some(Emphasis::Quiet)
                ),
            ]
        );
    }

    #[test]
    fn plain_rows_have_a_show_me_too() {
        let with_settings = Extension {
            settings: true,
            apps: vec!["git".into()],
            ..git()
        };
        let blocks = extension(
            &with_settings,
            true,
            None,
            None,
            &[],
            &Kept::default(),
            None,
        );
        let Some(Block::Listing(listing)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Listing(_)))
        else {
            panic!("a listing")
        };
        let asked: Vec<&str> = listing
            .entries
            .iter()
            .map(|entry| entry.actions[0].payload.as_str())
            .collect();
        assert_eq!(
            asked,
            [
                r#"{"again":false,"feature":"app-git","pkg":"mozaic:git"}"#,
                r#"{"again":false,"feature":"tool-current-repo","pkg":"mozaic:git"}"#,
                r#"{"again":false,"feature":"settings","pkg":"mozaic:git"}"#,
            ]
        );
    }

    #[test]
    fn a_line_says_quietly_when_your_agent_is_asked_has_answered_or_could_not() {
        let features = [
            feature("asked", "2026-12-04"),
            feature("kept", "2026-12-03"),
            feature("failed", "2026-12-02"),
            feature("fresh", "2026-12-01"),
        ];
        let mut answers = Kept::default();
        answers.asked("mozaic:git", "asked");
        answers.answered(crate::showme::answered(
            "mozaic:git",
            "kept",
            "/k.sketch.json",
            "Dec 15, 17:05",
        ));
        answers.failed("mozaic:git", "failed", "Your agent stopped: no sign-in");
        let blocks = extension(&git(), true, None, None, &features, &answers, None);
        let Some(Block::Listing(listing)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Listing(_)))
        else {
            panic!("a listing")
        };
        let said: Vec<String> = listing
            .entries
            .iter()
            .map(|entry| {
                let badges: Vec<String> = entry
                    .badges
                    .iter()
                    .map(|badge| format!("{} {:?}", badge.text, badge.tone))
                    .collect();
                format!("{} | {:?}", badges.join(", "), entry.hint)
            })
            .collect();
        assert_eq!(
            said,
            [
                "Asking your agent… Some(Idle) | None",
                "Answered Some(Idle) | Some(\"Answered Dec 15, 17:05\")",
                "Not answered Some(Warn) | Some(\"Your agent stopped: no sign-in\")",
                " | None",
            ]
        );
    }

    #[test]
    fn an_extension_without_features_lists_what_it_adds_as_plain_rows() {
        let with_settings = Extension {
            settings: true,
            apps: vec!["git".into()],
            ..git()
        };
        let blocks = extension(
            &with_settings,
            true,
            None,
            None,
            &[],
            &Kept::default(),
            None,
        );
        let Some(Block::Listing(listing)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Listing(_)))
        else {
            panic!("a listing")
        };
        let rows: Vec<(&str, Option<&str>)> = listing
            .entries
            .iter()
            .map(|entry| (entry.row.label.as_str(), entry.row.detail.as_deref()))
            .collect();
        assert_eq!(
            rows,
            [
                ("git", Some("Sidebar app")),
                ("current repo", Some("A tool your agent can use")),
                ("Settings", Some("Press ⌘, and pick git")),
            ]
        );
    }

    #[test]
    fn an_extensions_page_says_what_it_adds_in_plain_words_and_points_authors_to_their_page() {
        assert_eq!(
            labels(&extension(
                &git(),
                true,
                None,
                None,
                &[],
                &Kept::default(),
                None
            )),
            [
                "[‹ All extensions] {\"pkg\":null}",
                "[header git: Your copy of the built-in git | Your copy]",
                "[section What it adds: 1]",
                "current repo",
                "[For extension authors ›] {\"pkg\":\":authors:mozaic:git\"}",
            ]
        );
        let quiet = Extension {
            tools: Vec::new(),
            ..git()
        };
        assert_eq!(
            labels(&extension(
                &quiet,
                true,
                None,
                None,
                &[],
                &Kept::default(),
                None
            ))[2],
            "Nothing on screen of its own. It works through the extensions that build on it."
        );
    }

    #[test]
    fn a_shipped_page_offers_a_change_and_a_copys_page_one_next_step_and_its_own_summary() {
        let shipped = Extension {
            source: Source::Shipped,
            replaces_shipped: false,
            folder: "/Applications/Mozaic.app/extensions/git".into(),
            ..git()
        };
        assert_eq!(
            labels(&extension(
                &shipped,
                true,
                None,
                None,
                &[],
                &Kept::default(),
                None
            ))[1],
            "[header git: Built in |  | Change it with your agent…!]"
        );
        let copied = labels(&extension(
            &git(),
            true,
            Some((&unchanged(), &[])),
            None,
            &[],
            &NO_ANSWERS,
            None,
        ));
        assert_eq!(
            copied[1],
            "[header git: Your copy of the built-in git | Your copy | Change it with your agent…!]"
        );
        assert_eq!(
            copied[2],
            "Your agent works in the terminal of the Extension: git workspace. git rebuilds each time a file changes, so you can try it as you go."
        );
        assert_eq!(copied[3], "[section Your change: step 4 of 7]");
        assert_eq!(copied[4], "[checklist: 7]");
        assert_eq!(copied[5], "[group holding 1]");
        assert_eq!(copied[6], "[Open beside your agent ›] {\"name\":\"git\"}");
        assert_eq!(copied[7], "[section About git: ]");
        let changed = labels(&extension(
            &git(),
            true,
            Some((&with_changes(), &[])),
            None,
            &[],
            &NO_ANSWERS,
            None,
        ));
        assert_eq!(
            changed[1],
            "[header git: Your copy of the built-in git | Your copy | Change it with your agent…!]"
        );
        assert_eq!(
            changed[2..],
            [
                "[section Your change: step 4 of 7]",
                "[checklist: 7]",
                "[Make a PR…] {\"name\":\"git\"}",
                "[group holding 1]",
                "[Open beside your agent ›] {\"name\":\"git\"}",
                "[See your changes] {\"pkg\":\":changed:mozaic:git\"}",
                "[section About git: ]",
                "[section What it adds: 1]",
                "current repo",
                "[For extension authors ›] {\"pkg\":\":authors:mozaic:git\"}",
            ]
        );
    }

    #[test]
    fn a_copys_about_folds_closed_over_its_picture_what_it_adds_and_the_other_pictures() {
        let blocks = extension(
            &git(),
            true,
            Some((&with_changes(), &[])),
            None,
            &[],
            &Kept::default(),
            None,
        );
        let at = blocks
            .iter()
            .position(
                |block| matches!(block, Block::Section(section) if section.title == "About git"),
            )
            .unwrap();
        let Block::Section(about) = &blocks[at] else {
            unreachable!()
        };
        assert_eq!(about.closed, Some(true));
        assert_eq!(
            usize::try_from(about.folds.unwrap()).unwrap(),
            blocks.len() - at - 2
        );
        let Block::Section(change) = &blocks[2] else {
            panic!("the steps")
        };
        assert_eq!(
            (change.title.as_str(), change.closed),
            ("Your change", None)
        );
        assert_eq!(change.folds, Some(4));
    }

    #[test]
    fn a_shipped_page_has_no_steps_and_no_folded_about() {
        let shipped = Extension {
            source: Source::Shipped,
            replaces_shipped: false,
            folder: "/Applications/Mozaic.app/extensions/git".into(),
            ..git()
        };
        let blocks = extension(&shipped, true, None, None, &[], &Kept::default(), None);
        assert!(!blocks.iter().any(|block| matches!(block, Block::Section(section) if section.title.starts_with("About") || section.title == "Your change")));
    }

    #[test]
    fn an_offered_copy_wears_its_pr_word_on_its_page_as_in_the_list() {
        let offered = Progress {
            upstream: Some(crate::mozaic_catalog::Upstream {
                url: "https://github.com/autumn-air/mozaic/pull/142".into(),
                said: Some("Waiting for review".into()),
                number: None,
                state: None,
            }),
            ..with_changes()
        };
        assert_eq!(
            labels(&extension(
                &git(),
                true,
                Some((&offered, &[])),
                None,
                &[],
                &NO_ANSWERS,
                None
            ))[1],
            "[header git: Your copy of the built-in git | Your copy, PR open | Change it with your agent…!]"
        );
    }

    fn outcome(said: &str) -> Option<crate::mozaic_catalog::Outcome> {
        Some(crate::mozaic_catalog::Outcome {
            ok: true,
            said: said.into(),
            output: None,
        })
    }

    fn unchanged() -> Progress {
        Progress {
            folder: "/me/extensions/git".into(),
            building: false,
            built: outcome("Built in 219 ms"),
            tested: outcome("test result: ok. 5 passed"),
            changes: Some(Vec::new()),
            newer: Some(Vec::new()),
            upstream: None,
            kept: None,
            made: None,
            kept_for: None,
            reviewed: false,
            ready: None,
            listed: None,
            in_store: false,
            unpushed: None,
        }
    }

    fn with_changes() -> Progress {
        Progress {
            changes: Some(vec![crate::mozaic_catalog::ChangedFile {
                path: "src/prompt.rs".into(),
                patch: mozaic_common::ContentRef {
                    hash: "patch".into(),
                    bytes: mozaic_wit_json::U64(1),
                },
                added: 9,
                removed: 3,
            }]),
            ..unchanged()
        }
    }

    #[test]
    fn the_authors_page_has_plain_headings_and_the_interface_activity_and_log_behind_tabs() {
        let tabs = "For extension authors: Overview / WIT / Activity / Log / For agents";
        assert_eq!(
            labels(&authors(&git(), None, &[], Vec::new())),
            [
                "[‹ git] {\"pkg\":\"mozaic:git\"}".to_owned(),
                "For extension authors".to_owned(),
                format!("{tabs} (offers)"),
                "[section What it announces: 1]".to_owned(),
                "- `repo-seen`: A terminal's repo.".to_owned(),
                "[section What it answers: 1]".to_owned(),
                "- `current-repo`: Not described yet.".to_owned(),
                "[What it listens to: cwd-changed from terminal]".to_owned(),
                "[What it uses: terminal Needs it to work, agent Does without it: it isn't installed]".to_owned(),
                "[About: Package mozaic:git, Version 0.1.0, Folder /me/extensions/git]".to_owned(),
                "To hear its facts, add them to your WIT:".to_owned(),
                "```wit\ninterface reacts {\n  use mozaic:git/facts@0.1.0.{repo-seen};\n}".to_owned(),
                r#"[Blocks and components ›] {"pkg":":kit"}"#.to_owned(),
            ]
        );
        assert_eq!(
            labels(&authors(&git(), Some("elsewhere"), &[], Vec::new())),
            labels(&authors(&git(), None, &[], Vec::new()))
        );
        let quiet = Extension {
            facts: Vec::new(),
            queries: Vec::new(),
            ..git()
        };
        assert_eq!(
            labels(&authors(&quiet, None, &[], Vec::new()))[3],
            "It offers nothing for other extensions yet."
        );
        assert_eq!(
            labels(&authors(&git(), Some(ACTIVITY), &[], Vec::new()))[2..],
            [
                format!("{tabs} (activity)"),
                "The facts it logs, the requests it makes and is asked, and how it answers them, as they happen. Click one for its details.".to_owned(),
                "[Records of mozaic:git]".to_owned(),
            ]
        );
        assert_eq!(
            labels(&authors(&git(), Some(LOG), &[], Vec::new()))[2..],
            [
                format!("{tabs} (log)"),
                "What it prints while it runs, as it prints it.".to_owned(),
                "[Log of mozaic:git]".to_owned(),
            ]
        );
        assert_eq!(
            labels(&authors(&git(), Some(SOURCE), &[], Vec::new()))[2..],
            [
                format!("{tabs} (source)"),
                "How other extensions talk to it, written in WIT: the facts it records, the requests it carries out, and the queries it answers, each with what it says about it.".to_owned(),
                "[editor] /me/extensions/git/wit/git.wit".to_owned(),
            ]
        );
        let folds_only = Extension {
            reactor: false,
            ..git()
        };
        assert_eq!(
            labels(&authors(&folds_only, Some(LOG), &[], Vec::new()))[2],
            "For extension authors: Overview / WIT / Activity / For agents (offers)"
        );
    }

    #[test]
    fn the_for_agents_tab_shows_what_mozaic_guide_prints_for_the_extension() {
        let shown = authors(&git(), Some(AGENTS), &[], Vec::new());
        assert_eq!(
            labels(&shown)[2..],
            [
                "For extension authors: Overview / WIT / Activity / Log / For agents (agents)".to_owned(),
                "What your agent reads about git when it runs `mozaic guide git`, made just now from its WIT and `mozaic.toml`.".to_owned(),
                "[editor] /me/extensions/git/mozaic guide git.md".to_owned(),
            ]
        );
        let Some(Block::Editor(editor)) = shown.last() else {
            panic!("the tab ends with the guide");
        };
        assert_eq!(editor.load, "read-guide");
        assert_eq!(editor.args.as_deref(), Some("{\"name\":\"mozaic:git\"}"));
        assert_eq!(editor.view, TextView::Read);
        assert_eq!(editor.save, None);
    }

    #[test]
    fn changes_and_undo_are_pages_of_a_copy_only_and_authors_are_a_page_of_any_extension() {
        let all = [git()];
        assert!(matches!(
            shown(Some(":authors:mozaic:git"), &all, &[], false),
            Shown::Authors(_)
        ));
        assert!(matches!(
            shown(Some(":changed:mozaic:git"), &all, &[], false),
            Shown::Changes(_)
        ));
        assert!(matches!(
            shown(Some(":undo:mozaic:git"), &all, &[], false),
            Shown::Undo(_)
        ));
        let shipped = [Extension {
            replaces_shipped: false,
            ..git()
        }];
        assert!(matches!(
            shown(Some(":undo:mozaic:git"), &shipped, &[], false),
            Shown::Extension(_)
        ));
        assert!(matches!(
            shown(Some(":authors:mozaic:gone"), &all, &[], false),
            Shown::Overview
        ));
        let undo = undo_page(&git(), Some(&unchanged()));
        assert_eq!(
            labels(&undo),
            [
                "[‹ git] {\"pkg\":\"mozaic:git\"}",
                "Undo your changes to git",
                "Your copy of git, with the changes you made, moves to the Trash, and the built-in git runs again. You can take it back out of the Trash.",
                "[Move my copy to the Trash] {\"name\":\"git\"}",
            ]
        );
    }

    #[test]
    fn a_shipped_extension_can_be_changed_when_the_extension_builder_is_installed() {
        let shipped = Extension {
            source: Source::Shipped,
            replaces_shipped: false,
            folder: "/Applications/Mozaic.app/extensions/git".into(),
            ..git()
        };
        let primary = |extension: &Extension, customizable: bool| {
            header(extension, customizable, None, None, None)
                .primary
                .map(|action| format!("{} {}", action.label, action.payload))
        };
        assert_eq!(
            primary(&shipped, true).as_deref(),
            Some(r#"Change it with your agent… {"name":"git"}"#)
        );
        assert_eq!(primary(&shipped, false), None);
        assert_eq!(primary(&git(), true), None);
    }

    #[test]
    fn with_core_changes_on_checkout_a_shipped_page_changes_it_there_and_says_where() {
        let shipped = Extension {
            source: Source::Shipped,
            replaces_shipped: false,
            folder: "/Applications/Mozaic.app/extensions/git".into(),
            ..git()
        };
        let asked = |checkout: Option<&str>| {
            header(&shipped, true, None, None, checkout)
                .primary
                .map(|action| format!("{} {} {}", action.label, action.request, action.payload))
        };
        assert_eq!(
            asked(None).as_deref(),
            Some(r#"Change it with your agent… mozaic:devtools/customize {"name":"git"}"#)
        );
        assert_eq!(
            asked(Some("/Users/me/source/mozaic")).as_deref(),
            Some(r#"Change it with your agent… mozaic:devtools/change-core {"name":"git"}"#)
        );
        let said = |checkout: Option<&str>| {
            labels(&extension(
                &shipped,
                true,
                None,
                None,
                &[],
                &Kept::default(),
                checkout,
            ))[2]
                .clone()
        };
        assert_eq!(
            said(Some("/Users/me/source/mozaic")),
            "Your agent changes git in /Users/me/source/mozaic/extensions/git, on a new branch of your checkout, as Core changes says."
        );
        assert_eq!(
            said(Some("")),
            "Your agent changes git on a new branch of your Mozaic checkout, as Core changes says. Set Checkout in Settings first."
        );
        assert!(
            !labels(&extension(
                &shipped,
                true,
                None,
                None,
                &[],
                &Kept::default(),
                None
            ))
            .iter()
            .any(|line| line.contains("Core changes"))
        );
        assert_eq!(
            header(
                &git(),
                true,
                Some(&unchanged()),
                None,
                Some("/Users/me/source/mozaic")
            )
            .primary
            .map(|action| action.request)
            .as_deref(),
            Some("mozaic:devtools/change-copy")
        );
    }

    #[test]
    fn the_map_points_from_each_extension_to_the_installed_ones_it_uses() {
        let terminal = Extension {
            pkg: "mozaic:terminal".into(),
            hears: Vec::new(),
            uses: Vec::new(),
            ..git()
        };
        let agent = Extension {
            pkg: "mozaic:agent".into(),
            hears: Vec::new(),
            uses: vec![Used {
                pkg: "mozaic:terminal".into(),
                optional: false,
                installed: true,
            }],
            ..git()
        };
        let all = [git(), terminal, agent];
        let Block::Graph(graph) = map(&all.iter().collect::<Vec<_>>()) else {
            panic!("a graph")
        };
        let arrows: Vec<(&str, &str, EdgeStyle, bool)> = graph
            .edges
            .iter()
            .map(|edge| (edge.from.as_str(), edge.to.as_str(), edge.style, edge.faint))
            .collect();
        assert_eq!(
            arrows,
            [
                ("mozaic:git", "mozaic:agent", EdgeStyle::Solid, true),
                ("mozaic:git", "mozaic:terminal", EdgeStyle::Dashed, false),
                ("mozaic:agent", "mozaic:terminal", EdgeStyle::Solid, false),
            ]
        );
        assert_eq!(graph.nodes[0].label, "git");
        let shown = &graph.nodes[2].action.as_ref().unwrap().payload;
        assert_eq!(shown, r#"{"pkg":"mozaic:agent"}"#);
        let listed = labels(&section(&known(&all), Shown::Overview, None));
        assert!(
            listed
                .last()
                .is_some_and(|last| last.starts_with("[graph 3:"))
        );
    }

    #[test]
    fn the_list_puts_yours_first_with_what_they_are_then_core_each_opening_its_page() {
        let shipped = |pkg: &str| Extension {
            pkg: pkg.into(),
            source: Source::Shipped,
            replaces_shipped: false,
            ..git()
        };
        let own = Extension {
            pkg: "me:pr-watch".into(),
            replaces_shipped: false,
            ..git()
        };
        let linked = Extension {
            pkg: "me:failed-commands".into(),
            source: Source::Linked,
            replaces_shipped: false,
            ..git()
        };
        let all = [
            shipped("mozaic:terminal"),
            git(),
            own,
            shipped("mozaic:agent"),
            linked,
        ];
        let blocks = section(&known(&all), Shown::Overview, None);
        let Some(listing) = blocks.iter().find_map(|block| match block {
            Block::Listing(listing) => Some(listing),
            _ => None,
        }) else {
            panic!("a listing")
        };
        type Listed<'a> = (
            &'a str,
            Option<&'a str>,
            Vec<&'a str>,
            Vec<&'a str>,
            &'a str,
        );
        let rows: Vec<Listed> = listing
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.row.label.as_str(),
                    entry.group.as_deref(),
                    entry
                        .badges
                        .iter()
                        .map(|badge| badge.text.as_str())
                        .collect(),
                    entry.tags.iter().map(String::as_str).collect(),
                    entry.open.as_ref().map_or("", |open| open.payload.as_str()),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "failed-commands",
                    Some("Yours"),
                    vec!["Linked"],
                    vec!["yours", "behind-the-scenes"],
                    r#"{"pkg":"me:failed-commands"}"#
                ),
                (
                    "git",
                    Some("Yours"),
                    vec!["Your copy"],
                    vec!["yours", "customized", "core", "behind-the-scenes"],
                    r#"{"pkg":"mozaic:git"}"#
                ),
                (
                    "pr-watch",
                    Some("Yours"),
                    vec!["Yours"],
                    vec!["yours", "behind-the-scenes"],
                    r#"{"pkg":"me:pr-watch"}"#
                ),
                (
                    "agent",
                    Some("Behind the scenes"),
                    vec![],
                    vec!["core", "behind-the-scenes"],
                    r#"{"pkg":"mozaic:agent"}"#
                ),
                (
                    "terminal",
                    Some("Behind the scenes"),
                    vec![],
                    vec!["core", "behind-the-scenes"],
                    r#"{"pkg":"mozaic:terminal"}"#
                ),
            ]
        );
        assert_eq!(listing.entries[0].glyph.as_deref(), Some("fc"));
        assert_eq!(listing.entries[1].glyph.as_deref(), Some("gi"));
        assert!(matches!(blocks[0], Block::Tabs(_)));
        assert!(matches!(blocks[1], Block::Filter(_)));
        assert!(matches!(blocks[3], Block::Split(Split { chosen: false })));
        assert!(listing.entries.iter().all(|entry| !entry.current));
    }

    fn shipped(pkg: &str) -> Extension {
        Extension {
            pkg: pkg.into(),
            source: Source::Shipped,
            replaces_shipped: false,
            description: Some("From its WIT.".into()),
            ..git()
        }
    }

    fn shows(pkg: &str, panels: u32, prompt_line: u32, rail: u32, palette: u32) -> ShowsRead {
        ShowsRead {
            pkg: pkg.into(),
            panels,
            prompt_line,
            rail,
            palette,
        }
    }

    fn the_listing(blocks: &[Block]) -> &Listing {
        blocks
            .iter()
            .find_map(|block| match block {
                Block::Listing(listing) => Some(listing),
                _ => None,
            })
            .expect("a listing")
    }

    fn panel_found(pkg: &str) -> PanelFound {
        PanelFound {
            pkg: pkg.into(),
            changed: mozaic_wit_json::U64(0),
        }
    }

    #[test]
    fn a_panel_extension_of_yours_lists_under_your_panels_with_keep_and_let_go_until_you_keep_it() {
        let panel = Extension {
            pkg: "me:tally".into(),
            replaces_shipped: false,
            folder: "/me/extensions/tally".into(),
            ..git()
        };
        let other = Extension {
            pkg: "me:pr-watch".into(),
            replaces_shipped: false,
            folder: "/me/extensions/pr-watch".into(),
            ..git()
        };
        let all = [shipped("mozaic:web"), other, panel];
        let found = [panel_found("me:tally")];
        let row_of = |blocks: &[Block], label: &str| {
            the_listing(blocks)
                .entries
                .iter()
                .find(|entry| entry.row.label == label)
                .cloned()
                .unwrap()
        };
        let unkept = Known {
            panels: &found,
            ..known(&all)
        };
        let blocks = section(&unkept, Shown::Overview, None);
        let groups: Vec<(String, String)> = the_listing(&blocks)
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.row.label.clone(),
                    entry.group.clone().unwrap_or_default(),
                )
            })
            .collect();
        assert_eq!(
            groups,
            [
                ("pr-watch".to_owned(), "Yours".to_owned()),
                ("tally".to_owned(), "Your panels".to_owned()),
                ("web".to_owned(), "Behind the scenes".to_owned()),
            ]
        );
        let tally = row_of(&blocks, "tally");
        assert_eq!(tally.badges[0].text, "Not kept");
        assert_eq!(tally.actions.len(), 1);
        assert_eq!(tally.actions[0].label, "Keep");
        assert_eq!(tally.actions[0].request, "mozaic:catalog/keep-panel");
        assert_eq!(tally.actions[0].payload, r#"{"pkg":"me:tally"}"#);
        assert_eq!(tally.menu[0].label, "Let go");
        assert!(tally.tags.contains(&"your-panels".to_owned()));
        assert!(row_of(&blocks, "pr-watch").actions.is_empty());
        let kept_names = ["me:tally".to_owned()];
        let kept = Known {
            panels: &found,
            kept_panels: &kept_names,
            ..known(&all)
        };
        let tally = row_of(&section(&kept, Shown::Overview, None), "tally");
        assert_eq!(tally.badges[0].text, "Kept");
        assert!(tally.actions.is_empty());
        assert_eq!(tally.menu[0].label, "Let go");
    }

    #[test]
    fn core_extensions_are_grouped_by_where_you_see_them_after_yours_and_those_needing_you() {
        let own = Extension {
            pkg: "me:pr-watch".into(),
            replaces_shipped: false,
            folder: "/me/extensions/pr-watch".into(),
            ..git()
        };
        let all = [
            shipped("mozaic:claude"),
            shipped("mozaic:git"),
            own,
            shipped("mozaic:web"),
            shipped("mozaic:attention"),
            shipped("mozaic:terminal"),
        ];
        let seen = [
            shows("mozaic:terminal", 1, 3, 0, 1),
            shows("mozaic:web", 1, 0, 0, 0),
            shows("mozaic:git", 0, 2, 0, 0),
            shows("mozaic:attention", 0, 0, 1, 0),
            shows("mozaic:claude", 0, 0, 0, 0),
        ];
        let known = Known {
            shown_me: &NO_ANSWERS,
            reads: &[],
            comments: &[],
            shows: &seen,
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let rows: Vec<(&str, &str)> = the_listing(&blocks)
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.row.label.as_str(),
                    entry.group.as_deref().unwrap_or_default(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("pr-watch", "Yours"),
                ("terminal", "Panels"),
                ("web", "Panels"),
                ("attention", "Apps on the rail"),
                ("git", "Prompt line and ⌘P"),
                ("claude", "Behind the scenes"),
            ]
        );
    }

    #[test]
    fn a_row_is_its_name_and_one_badge_with_no_sentence() {
        let all = [shipped("mozaic:web"), git()];
        let abouts = [AboutRead {
            pkg: "mozaic:web".into(),
            text: "Shows a web page in a panel. Click a chip.\n\nMore.".into(),
            pictures: Vec::new(),
        }];
        let known = Known {
            abouts: &abouts,
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let lines: Vec<(&str, Option<&str>, Vec<&str>)> = the_listing(&blocks)
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.row.label.as_str(),
                    entry.row.detail.as_deref(),
                    entry
                        .badges
                        .iter()
                        .map(|badge| badge.text.as_str())
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            lines,
            [("git", None, vec!["Your copy"]), ("web", None, vec![]),]
        );
    }

    #[test]
    fn the_extensions_list_folds_its_groups_and_each_row_says_its_sentence_when_pointed_at() {
        let all = [shipped("mozaic:web"), git()];
        let abouts = [AboutRead {
            pkg: "mozaic:web".into(),
            text: "Shows a web page in a panel. Click a chip.\n\nMore.".into(),
            pictures: Vec::new(),
        }];
        let known = Known {
            abouts: &abouts,
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let listing = the_listing(&blocks);
        assert_eq!(listing.fold_groups, Some(true));
        let hints: Vec<(&str, Option<&str>)> = listing
            .entries
            .iter()
            .map(|entry| (entry.row.label.as_str(), entry.hint.as_deref()))
            .collect();
        assert_eq!(
            hints,
            [
                ("git", git().description.as_deref()),
                ("web", Some("Shows a web page in a panel."))
            ]
        );
    }

    #[test]
    fn a_page_s_own_lists_do_not_fold() {
        let all = [git()];
        let blocks = extension(&all[0], true, None, None, &[], &Kept::default(), None);
        for block in &blocks {
            if let Block::Listing(listing) = block {
                assert_eq!(listing.fold_groups, None);
            }
        }
    }

    #[test]
    fn a_row_has_one_badge_the_first_that_applies() {
        let building = Progress {
            folder: "/me/extensions/git".into(),
            building: true,
            built: None,
            tested: None,
            changes: None,
            newer: None,
            upstream: None,
            kept: None,
            made: None,
            kept_for: None,
            reviewed: false,
            ready: None,
            listed: None,
            in_store: false,
            unpushed: None,
        };
        let offered = Progress {
            building: false,
            upstream: Some(crate::mozaic_catalog::Upstream {
                url: "u".into(),
                said: Some("open".into()),
                number: None,
                state: None,
            }),
            ..building.clone()
        };
        let failing = Progress {
            tested: Some(crate::mozaic_catalog::Outcome {
                ok: false,
                said: "1 failed".into(),
                output: None,
            }),
            ..building.clone()
        };
        let texts = |progress: &Progress| {
            let entry = entry(
                &Known {
                    progress: std::slice::from_ref(progress),
                    ..known(&[git()])
                },
                &git(),
                false,
            );
            entry
                .badges
                .iter()
                .map(|badge| (badge.text.clone(), badge.tone))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            texts(&building),
            [("Building".to_owned(), Some(Tone::Info))]
        );
        assert_eq!(texts(&offered), [("PR open".to_owned(), Some(Tone::Info))]);
        assert_eq!(
            texts(&Progress {
                building: true,
                ..failing
            }),
            [("Tests failed".to_owned(), Some(Tone::Bad))]
        );
    }

    #[test]
    fn one_of_yours_wears_in_the_store_on_its_header_and_to_push_or_in_the_store_on_its_row() {
        let own = Extension {
            source: Source::Yours,
            replaces_shipped: false,
            ..git()
        };
        let progress = Progress {
            folder: "/me/extensions/git".into(),
            building: false,
            built: None,
            tested: None,
            changes: None,
            newer: None,
            upstream: None,
            kept: None,
            made: None,
            kept_for: None,
            reviewed: false,
            ready: None,
            listed: None,
            in_store: true,
            unpushed: None,
        };
        let row = |progress: &Progress| {
            entry(
                &Known {
                    progress: std::slice::from_ref(progress),
                    ..known(std::slice::from_ref(&own))
                },
                &own,
                false,
            )
            .badges
            .iter()
            .map(|badge| (badge.text.clone(), badge.tone))
            .collect::<Vec<_>>()
        };
        assert_eq!(
            row(&progress),
            [("In the store".to_owned(), Some(Tone::Ok))]
        );
        let waiting = Progress {
            unpushed: Some(2),
            ..progress.clone()
        };
        assert_eq!(row(&waiting), [("2 to push".to_owned(), Some(Tone::Info))]);
        let header = badges(&own, Some(&progress));
        assert!(
            header.iter().any(
                |badge| badge.text == "In the store" && badge.color.as_deref() == Some("green")
            )
        );
        let before = badges(
            &own,
            Some(&Progress {
                in_store: false,
                ..progress
            }),
        );
        assert!(before.iter().all(|badge| badge.text != "In the store"));
    }

    #[test]
    fn a_copy_whose_pr_was_asked_for_changes_says_so_on_its_row_with_a_warn_edge() {
        let copy = Extension {
            source: Source::Yours,
            replaces_shipped: true,
            folder: "/me/extensions/git".into(),
            ..git()
        };
        let progress = |state: crate::mozaic_catalog::PrState| Progress {
            folder: "/me/extensions/git".into(),
            building: false,
            built: None,
            tested: None,
            changes: None,
            newer: None,
            upstream: Some(crate::mozaic_catalog::Upstream {
                url: "https://github.com/autumn-air/mozaic/pull/142".into(),
                said: None,
                number: Some(142),
                state: Some(state),
            }),
            kept: None,
            made: None,
            kept_for: None,
            reviewed: true,
            ready: None,
            listed: None,
            in_store: false,
            unpushed: None,
        };
        let row = |progress: &Progress| {
            let listed = entry(
                &Known {
                    progress: std::slice::from_ref(progress),
                    ..known(std::slice::from_ref(&copy))
                },
                &copy,
                false,
            );
            (
                listed
                    .badges
                    .iter()
                    .map(|badge| (badge.text.clone(), badge.tone))
                    .collect::<Vec<_>>(),
                listed.edge,
            )
        };
        assert_eq!(
            row(&progress(crate::mozaic_catalog::PrState::ChangesRequested)),
            (
                vec![("Changes asked".to_owned(), Some(Tone::Warn))],
                Some(Tone::Warn)
            )
        );
        assert_eq!(
            row(&progress(crate::mozaic_catalog::PrState::Waiting)).1,
            None
        );
    }

    #[test]
    fn the_count_of_comments_on_a_page_comes_from_what_devtools_noted_for_its_folder() {
        let noted = |folder: &str, count: usize| CommentsNoted {
            folder: folder.to_owned(),
            comments: (0..count)
                .map(|at| ReviewComment {
                    id: at.to_string(),
                    author: "maintainer".to_owned(),
                    body: "Why?".to_owned(),
                    path: None,
                    line: None,
                    url: String::new(),
                    draft: None,
                    posted: false,
                    skipped: false,
                })
                .collect(),
        };
        let all = [
            noted("/me/extensions/web", 1),
            noted("/me/extensions/git", 2),
        ];
        let progress = Progress {
            folder: "/me/extensions/git".into(),
            building: false,
            built: None,
            tested: None,
            changes: None,
            newer: None,
            upstream: None,
            kept: None,
            made: None,
            kept_for: None,
            reviewed: false,
            ready: None,
            listed: None,
            in_store: false,
            unpushed: None,
        };
        let known = Known {
            comments: &all,
            ..known(&[])
        };
        assert_eq!(known.comments_of(Some(&progress)).len(), 2);
        assert!(known.comments_of(None).is_empty());
    }

    #[test]
    fn the_filter_offers_yours_problems_and_each_place_to_look() {
        let all = [shipped("mozaic:web")];
        let blocks = section(&known(&all), Shown::Overview, None);
        assert_eq!(
            labels(&blocks)[..2],
            [
                "Extensions: Installed · 1 / Store (installed)",
                "[Search extensions: Needs you / Yours / Your copies / Your panels / Downloaded / Panels / Rail apps / Prompt line / Behind the scenes / How they fit together / Blocks and components]"
            ]
        );
    }

    fn known(extensions: &[Extension]) -> Known<'_> {
        Known {
            extensions,
            progress: &[],
            templates: &[],
            preview: None,
            checkout: None,
            core_changes: None,
            abouts: &[],
            features: &[],
            shown_me: &NO_ANSWERS,
            reads: &[],
            comments: &[],
            shows: &[],
            unloaded: &[],
            stops: &[],
            tools: None,
            panels: &[],
            kept_panels: &[],
            scripts: &[],
            updates: updates::Noted::default(),
            store: no_store(),
            customizable: false,
        }
    }

    fn no_store() -> store_page::Known<'static> {
        store_page::Known {
            stores: &[],
            fetched: None,
            abouts: &[],
            customizable: false,
        }
    }

    #[test]
    fn one_of_yours_that_needs_you_comes_first_saying_why() {
        let shipped = Extension {
            pkg: "mozaic:agent".into(),
            source: Source::Shipped,
            replaces_shipped: false,
            ..git()
        };
        let own = Extension {
            pkg: "me:pr-watch".into(),
            replaces_shipped: false,
            folder: "/me/extensions/pr-watch".into(),
            ..git()
        };
        let failing = Progress {
            folder: "/me/extensions/git".into(),
            building: false,
            built: None,
            tested: Some(crate::mozaic_catalog::Outcome {
                ok: false,
                said: "1 failed".into(),
                output: None,
            }),
            changes: None,
            newer: None,
            upstream: None,
            kept: None,
            made: None,
            kept_for: None,
            reviewed: false,
            ready: None,
            listed: None,
            in_store: false,
            unpushed: None,
        };
        let all = [shipped, own, git()];
        let known = Known {
            extensions: &all,
            progress: std::slice::from_ref(&failing),
            templates: &[],
            preview: None,
            checkout: None,
            core_changes: None,
            abouts: &[],
            features: &[],
            shown_me: &NO_ANSWERS,
            reads: &[],
            comments: &[],
            shows: &[],
            unloaded: &[],
            stops: &[],
            tools: None,
            panels: &[],
            kept_panels: &[],
            scripts: &[],
            updates: updates::Noted::default(),
            store: no_store(),
            customizable: true,
        };
        let blocks = section(&known, Shown::Overview, None);
        let Some(listing) = blocks.iter().find_map(|block| match block {
            Block::Listing(listing) => Some(listing),
            _ => None,
        }) else {
            panic!("a listing")
        };
        let rows: Vec<(&str, &str, Option<Tone>, &str)> = listing
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.row.label.as_str(),
                    entry.group.as_deref().unwrap_or_default(),
                    entry.edge,
                    entry.badges.first().map_or("", |badge| badge.text.as_str()),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("git", "Needs you", Some(Tone::Bad), "Tests failed"),
                ("pr-watch", "Yours", None, "Yours"),
                ("agent", "Behind the scenes", None, ""),
            ]
        );
        assert!(listing.entries[0].tags.iter().any(|tag| tag == NEEDS_YOU));
    }

    fn queue_didnt_load() -> Unloaded {
        crate::problems::read(&[
            "your extension in /me/extensions/queue didn't load: /me/extensions/queue/wit should hold the extension's one package, but it has 0 .wit files".to_owned(),
        ])
        .remove(0)
    }

    #[test]
    fn an_extension_that_didnt_load_goes_first_under_needs_you_with_a_red_edge() {
        let all = [git()];
        let unloaded = [queue_didnt_load()];
        let known = Known {
            unloaded: &unloaded,
            customizable: true,
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let Some(listing) = blocks.iter().find_map(|block| match block {
            Block::Listing(listing) => Some(listing),
            _ => None,
        }) else {
            panic!("a listing")
        };
        let first = &listing.entries[0];
        assert_eq!(first.row.label, "queue");
        assert_eq!(first.badges[0].text, "Didn't load");
        assert_eq!(first.group.as_deref(), Some("Needs you"));
        assert_eq!(first.edge, Some(Tone::Bad));
        assert!(first.tags.iter().any(|tag| tag == NEEDS_YOU));
        assert_eq!(
            first.open.as_ref().unwrap().payload,
            r#"{"pkg":":broken:queue"}"#
        );
    }

    #[test]
    fn its_page_opens_on_a_banner_with_what_broke_why_and_how_to_fix_it() {
        let all = [git()];
        let unloaded = [queue_didnt_load()];
        let known = Known {
            unloaded: &unloaded,
            customizable: true,
            ..known(&all)
        };
        let shown = shown(Some(":broken:queue"), &all, &unloaded, true);
        assert!(matches!(shown, Shown::Unloaded(_)));
        let blocks = section(&known, shown, None);
        let Some(banner) = blocks.iter().find_map(|block| match block {
            Block::Banner(banner) => Some(banner),
            _ => None,
        }) else {
            panic!("a banner")
        };
        assert_eq!(banner.tone, Tone::Bad);
        assert_eq!(banner.title, "queue didn't load");
        assert_eq!(
            banner.detail.as_deref(),
            Some("Its wit folder has no .wit files; it should hold the extension's one package.")
        );
        assert_eq!(banner.output, None);
        let details = banner.details.as_ref().unwrap();
        assert_eq!(details.label, "Details");
        assert!(
            details
                .text
                .starts_with("your extension in /me/extensions/queue didn't load")
        );
        let fix = banner.primary.as_ref().unwrap();
        assert_eq!(fix.label, "Fix it with your agent");
        assert_eq!(fix.request, "mozaic:devtools/fix-load");
        assert_eq!(banner.actions[0].label, "Open its folder");
        assert_eq!(banner.actions[0].request, "mozaic:file/open-folder");
        assert_eq!(
            banner.actions[0].payload,
            r#"{"path":"/me/extensions/queue"}"#
        );
    }

    fn queue_turned_off(ending: &str) -> Unloaded {
        crate::problems::read(&[format!(
            "your extension in /me/extensions/queue didn't load: it works with mozaic:agent >=0.13, <0.15, and 0.15.0 is running{ending}"
        )])
        .remove(0)
    }

    #[test]
    fn an_extension_that_is_turned_off_says_so_in_the_list_and_on_its_page() {
        let sentence = "It works with mozaic:agent >=0.13, <0.15, and 0.15.0 is running.";
        let cases = [
            (
                "",
                "queue is turned off",
                "Turned off",
                "Yours, turned off",
                sentence.to_owned(),
            ),
            (
                "; the one that came with Mozaic runs instead",
                "Your copy of queue is turned off",
                "Turned off",
                "Yours, turned off",
                format!("{sentence} The one that came with Mozaic runs instead."),
            ),
            (
                "; the download under it runs instead",
                "Your copy of queue is turned off",
                "Turned off",
                "Yours, turned off",
                format!("{sentence} The download under it runs instead."),
            ),
            (
                "; it keeps running as it was until Mozaic restarts",
                "queue turns off when Mozaic restarts",
                "Turning off",
                "Yours, turning off",
                format!("{sentence} It keeps running as it was until Mozaic restarts."),
            ),
        ];
        let running = Extension {
            pkg: "me:queue".into(),
            folder: "/me/extensions/queue".into(),
            ..git()
        };
        let all = [running];
        for (ending, title, badge, subtitle, detail) in cases {
            let unloaded = [queue_turned_off(ending)];
            let known = Known {
                unloaded: &unloaded,
                customizable: true,
                ..known(&all)
            };
            let blocks = section(&known, Shown::Unloaded(&unloaded[0]), None);
            let first = &the_listing(&blocks).entries[0];
            assert_eq!(first.badges[0].text, badge);
            assert_eq!(first.group.as_deref(), Some("Needs you"));
            let header = blocks.iter().find_map(|block| match block {
                Block::Header(header) => header.subtitle.as_deref(),
                _ => None,
            });
            assert_eq!(header, Some(subtitle));
            let Some(Block::Banner(banner)) = blocks.last() else {
                panic!("nothing after the banner: {:?}", labels(&blocks))
            };
            assert_eq!(banner.title, title);
            assert_eq!(banner.detail.as_deref(), Some(detail.as_str()));
            assert_eq!(
                banner.primary.as_ref().unwrap().label,
                "Fix it with your agent"
            );
            assert_eq!(banner.actions[0].label, "Open its folder");
            assert_eq!(banner.details.as_ref().unwrap().text, unloaded[0].said);
        }
    }

    #[test]
    fn what_it_uses_tells_an_optional_extension_at_another_version_from_a_missing_one() {
        let used = |all: &[Extension]| {
            let blocks = section(&known(all), Shown::Authors(&all[0]), None);
            blocks
                .iter()
                .find_map(|block| match block {
                    Block::Facts(facts) if facts.title == "What it uses" => facts
                        .facts
                        .iter()
                        .find(|fact| fact.label == "agent")
                        .map(|fact| (fact.value.clone(), fact.tone)),
                    _ => None,
                })
                .expect("what it uses")
        };
        assert_eq!(
            used(&[git()]),
            (
                "Does without it: it isn't installed".to_owned(),
                Some(Tone::Warn)
            )
        );
        let agent = Extension {
            version: "0.15.0".into(),
            ..shipped("mozaic:agent")
        };
        assert_eq!(
            used(&[git(), agent]),
            (
                "Works with other versions; 0.15.0 is installed, so parts that use it may not work"
                    .to_owned(),
                Some(Tone::Warn)
            )
        );
    }

    fn git_stopped() -> Stop {
        Stop {
            pkg: "mozaic:git".into(),
            reason: "it crashed (x) and couldn't start again: no memory".into(),
        }
    }

    fn listing_rows(blocks: &[Block]) -> Vec<(String, String, Option<Tone>, String)> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Listing(listing) => Some(listing),
                _ => None,
            })
            .flat_map(|listing| {
                listing.entries.iter().map(|entry| {
                    (
                        entry.row.label.clone(),
                        entry.group.clone().unwrap_or_default(),
                        entry.edge,
                        entry
                            .badges
                            .first()
                            .map_or(String::new(), |badge| badge.text.clone()),
                    )
                })
            })
            .collect()
    }

    #[test]
    fn an_extension_that_stopped_goes_first_under_needs_you_with_a_red_edge() {
        let all = [git()];
        let stops = [git_stopped()];
        let known = Known {
            stops: &stops,
            customizable: true,
            ..known(&all)
        };
        let rows = listing_rows(&section(&known, Shown::Overview, None));
        assert_eq!(
            rows[0],
            (
                "git".into(),
                "Needs you".into(),
                Some(Tone::Bad),
                "Stopped".into()
            )
        );
    }

    #[test]
    fn its_page_opens_on_a_banner_saying_what_stopped_why_and_with_the_line_folded() {
        let all = [git()];
        let stops = [git_stopped()];
        let known = Known {
            stops: &stops,
            customizable: true,
            ..known(&all)
        };
        let blocks = section(&known, shown(Some("mozaic:git"), &all, &[], true), None);
        let Some(banner) = blocks.iter().find_map(|block| match block {
            Block::Banner(banner) => Some(banner),
            _ => None,
        }) else {
            panic!("a banner")
        };
        assert_eq!(banner.tone, Tone::Bad);
        assert_eq!(banner.title, "git stopped");
        assert_eq!(
            banner.detail.as_deref(),
            Some("It crashed, and then couldn't start again.")
        );
        let details = banner.details.as_ref().unwrap();
        assert_eq!(details.label, "Details");
        assert_eq!(
            details.text,
            "mozaic:git stopped: it crashed (x) and couldn't start again: no memory"
        );
        let fix = banner.primary.as_ref().unwrap();
        assert_eq!(fix.request, "mozaic:devtools/fix-stopped");
        assert_eq!(
            fix.payload,
            r#"{"name":"git","said":"mozaic:git stopped: it crashed (x) and couldn't start again: no memory"}"#
        );
    }

    #[test]
    fn a_shipped_extension_that_stopped_offers_no_fix_and_one_that_runs_again_has_no_banner() {
        let shipped = [Extension {
            source: Source::Shipped,
            replaces_shipped: false,
            ..git()
        }];
        let stops = [git_stopped()];
        let stopped = Known {
            stops: &stops,
            customizable: true,
            ..known(&shipped)
        };
        let blocks = section(
            &stopped,
            shown(Some("mozaic:git"), &shipped, &[], true),
            None,
        );
        let banner = blocks.iter().find_map(|block| match block {
            Block::Banner(banner) => Some(banner),
            _ => None,
        });
        assert!(banner.unwrap().primary.is_none());
        let running = Known {
            customizable: true,
            ..known(&shipped)
        };
        let blocks = section(
            &running,
            shown(Some("mozaic:git"), &shipped, &[], true),
            None,
        );
        assert!(!blocks.iter().any(|block| matches!(block, Block::Banner(_))));
        assert!(listing_rows(&blocks).iter().all(|row| row.1 != "Needs you"));
    }

    #[test]
    fn an_added_extensions_page_has_the_reads_line_below_its_header_and_a_shipped_ones_has_none() {
        let reads = [ReadsNoted {
            folder: "/me/extensions/git".into(),
            tools: 2,
            confirmed: false,
        }];
        let all = [git()];
        let known = Known {
            reads: &reads,
            customizable: true,
            ..known(&all)
        };
        let blocks = section(&known, shown(Some("mozaic:git"), &all, &[], true), None);
        let titles: Vec<&str> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Banner(banner) => Some(banner.title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(titles, ["2 read tools · your agent asks first"]);
        let none = Known {
            customizable: true,
            ..self::known(&all)
        };
        let blocks = section(&none, shown(Some("mozaic:git"), &all, &[], true), None);
        assert!(!blocks.iter().any(|block| matches!(block, Block::Banner(_))));
    }

    fn kim_git() -> Extension {
        Extension {
            pkg: "kim:git".into(),
            replaces_shipped: false,
            folder: "/data/installed/kim-git".into(),
            ..git()
        }
    }

    fn yours_named_kim_git() -> Extension {
        Extension {
            pkg: "me:kim-git".into(),
            replaces_shipped: false,
            folder: "/me/extensions/kim-git".into(),
            ..git()
        }
    }

    const ASKS_TO_FORK: &str = "Make your own copy of git to change? It builds on your Mac, and Mozaic trusts it as your own code from then on.";

    fn banner_of(blocks: &[Block]) -> &Banner {
        blocks
            .iter()
            .find_map(|block| match block {
                Block::Banner(banner) => Some(banner),
                _ => None,
            })
            .expect("a banner")
    }

    #[test]
    fn a_download_has_its_own_group_badge_and_filter_after_your_panels_and_is_never_yours() {
        let panel = Extension {
            pkg: "me:tally".into(),
            replaces_shipped: false,
            folder: "/me/extensions/tally".into(),
            ..git()
        };
        let all = [
            shipped("mozaic:agent"),
            kim_git(),
            yours_named_kim_git(),
            panel,
        ];
        let found = [panel_found("me:tally"), panel_found("kim:git")];
        let failed = [Progress {
            folder: "/me/extensions/kim-git".into(),
            built: Some(crate::mozaic_catalog::Outcome {
                ok: false,
                said: "Its last build failed".into(),
                output: None,
            }),
            ..unchanged()
        }];
        let known = Known {
            panels: &found,
            progress: &failed,
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let rows: Vec<(String, String, String)> = listing_rows(&blocks)
            .into_iter()
            .map(|(label, group, _, badge)| (label, group, badge))
            .collect();
        let row = |label: &str, group: &str, badge: &str| {
            (label.to_owned(), group.to_owned(), badge.to_owned())
        };
        assert_eq!(
            rows,
            [
                row("kim-git", "Needs you", "Its last build failed"),
                row("tally", "Your panels", "Not kept"),
                row("git", "Downloaded", "Downloaded"),
                row("agent", "Behind the scenes", ""),
            ]
        );
        let download = &the_listing(&blocks).entries[2];
        assert_eq!(download.tags, ["downloaded", "behind-the-scenes"]);
        assert!(download.actions.is_empty() && download.menu.is_empty());
        assert!(
            labels(&blocks)[1].contains("Your panels / Downloaded / Panels"),
            "{}",
            labels(&blocks)[1]
        );
    }

    #[test]
    fn saved_scripts_come_after_downloads() {
        let extensions = [shipped("mozaic:agent"), kim_git()];
        let kept = [SavedScript {
            name: "cards".into(),
            description: "Lists cards".into(),
            language: "javascript".into(),
            extension: None,
            script: "return 1;".into(),
            uses: Vec::new(),
            changes: Vec::new(),
            inputs: Vec::new(),
            by: "Claude".into(),
        }];
        let known = Known {
            scripts: &kept,
            ..known(&extensions)
        };
        let groups: Vec<String> = listing_rows(&section(&known, Shown::Overview, None))
            .into_iter()
            .map(|(_, group, ..)| group)
            .collect();
        assert_eq!(groups, ["Downloaded", "Saved scripts", "Behind the scenes"]);
    }

    #[test]
    fn a_downloads_page_says_so_and_changing_it_asks_to_make_your_own_copy_first() {
        let all = [kim_git(), yours_named_kim_git()];
        let progress = [Progress {
            folder: "/me/extensions/kim-git".into(),
            ..unchanged()
        }];
        for core_changes in [None, Some("/Users/me/source/mozaic")] {
            let known = Known {
                progress: &progress,
                core_changes,
                customizable: true,
                ..known(&all)
            };
            let blocks = section(&known, shown(Some("kim:git"), &all, &[], true), None);
            let header = header_of(&blocks);
            assert_eq!(header.subtitle.as_deref(), Some("Downloaded · kim:git"));
            assert_eq!(header.badges[0].text, "Downloaded");
            assert!(header.menu.is_empty());
            let change = header.primary.as_ref().unwrap();
            assert_eq!(change.label, "Change it with your agent…");
            assert_eq!(change.request, "mozaic:devtools/customize");
            assert_eq!(change.payload, r#"{"name":"kim:git"}"#);
            assert_eq!(change.confirm.as_deref(), Some(ASKS_TO_FORK));
            let drawn = serde_json::to_string(&blocks).unwrap();
            assert!(!drawn.contains("rebuilds each time a file changes"));
            assert!(!drawn.contains("as Core changes says"));
        }
        let known = Known {
            customizable: false,
            ..known(&all)
        };
        let blocks = section(&known, shown(Some("kim:git"), &all, &[], false), None);
        assert!(header_of(&blocks).primary.is_none());
    }

    #[test]
    fn a_download_that_stopped_is_fixed_in_your_own_copy_after_asking_and_by_its_full_name() {
        let all = [kim_git()];
        let stops = [Stop {
            pkg: "kim:git".into(),
            ..git_stopped()
        }];
        let known = Known {
            stops: &stops,
            customizable: true,
            ..known(&all)
        };
        let blocks = section(&known, shown(Some("kim:git"), &all, &[], true), None);
        let fix = banner_of(&blocks).primary.as_ref().unwrap();
        assert_eq!(fix.label, "Fix it with your agent");
        assert_eq!(fix.request, "mozaic:devtools/fix-stopped");
        assert!(fix.payload.starts_with(r#"{"name":"kim:git","#));
        assert_eq!(fix.confirm.as_deref(), Some(ASKS_TO_FORK));
    }

    #[test]
    fn a_fork_that_stopped_is_fixed_in_its_own_folder_and_names_its_workspace() {
        let all = [Extension {
            folder: "/me/extensions/kim-git-fork".into(),
            ..kim_git()
        }];
        let stops = [Stop {
            pkg: "kim:git".into(),
            ..git_stopped()
        }];
        let progress = [Progress {
            folder: "/me/extensions/kim-git-fork".into(),
            ..unchanged()
        }];
        let known = Known {
            stops: &stops,
            progress: &progress,
            customizable: true,
            ..known(&all)
        };
        let blocks = section(&known, shown(Some("kim:git"), &all, &[], true), None);
        assert_eq!(
            header_of(&blocks).subtitle.as_deref(),
            Some("Yours · kim:git")
        );
        assert!(
            labels(&blocks)
                .iter()
                .any(|line| line.contains("the Extension: kim-git-fork workspace. git rebuilds")),
            "{:?}",
            labels(&blocks)
        );
        let fix = banner_of(&blocks).primary.as_ref().unwrap();
        assert!(fix.payload.starts_with(r#"{"name":"kim-git-fork","#));
        assert_eq!(fix.confirm, None);
    }

    fn kim_git_line(reason: &str) -> String {
        format!("your extension in /data/installed/kim-git didn't load: {reason}")
    }

    #[test]
    fn a_download_that_didnt_load_has_its_own_page_beside_a_folder_of_yours_with_its_name() {
        let all = [git()];
        let unloaded = crate::problems::read(&[
            kim_git_line("parsing mozaic.toml: bad key"),
            "your extension in /me/extensions/kim-git didn't load: parsing mozaic.toml: bad key"
                .to_owned(),
        ]);
        assert_eq!(unloaded.len(), 2);
        let known = Known {
            unloaded: &unloaded,
            customizable: true,
            ..known(&all)
        };
        let entries = the_listing(&section(&known, Shown::Overview, None))
            .entries
            .clone();
        let tags: Vec<&str> = entries[..2]
            .iter()
            .map(|entry| entry.tags[0].as_str())
            .collect();
        assert_eq!(tags, ["downloaded", "yours"]);
        assert!(
            entries[..2]
                .iter()
                .all(|entry| entry.group.as_deref() == Some("Needs you"))
        );
        let opened = |at: usize| {
            let open = entries[at].open.as_ref().unwrap();
            let payload: serde_json::Value = serde_json::from_str(&open.payload).unwrap();
            let pkg = payload["pkg"].as_str().unwrap().to_owned();
            section(&known, shown(Some(&pkg), &all, &unloaded, true), None)
        };
        let blocks = opened(0);
        assert_eq!(
            header_of(&blocks).subtitle.as_deref(),
            Some("Downloaded, didn't load")
        );
        let banner = banner_of(&blocks);
        let fix = banner.primary.as_ref().unwrap();
        assert_eq!(fix.request, "mozaic:devtools/fix-load");
        assert!(fix.payload.starts_with(r#"{"name":"kim-git","#));
        assert_eq!(
            fix.confirm.as_deref(),
            Some(ASKS_TO_FORK.replace("of git", "of kim-git").as_str())
        );
        assert!(banner.actions.is_empty());
        let blocks = opened(1);
        assert_eq!(
            header_of(&blocks).subtitle.as_deref(),
            Some("Yours, didn't load")
        );
        assert_eq!(banner_of(&blocks).primary.as_ref().unwrap().confirm, None);
        assert_eq!(banner_of(&blocks).actions[0].label, "Open its folder");
    }

    #[test]
    fn a_download_keeps_running_only_when_it_is_that_download_that_runs() {
        let line = [kim_git_line("parsing mozaic.toml: bad key")];
        let unloaded = crate::problems::read(&line);
        for (running, says) in [(kim_git(), true), (yours_named_kim_git(), false)] {
            let all = [running];
            let known = Known {
                unloaded: &unloaded,
                ..known(&all)
            };
            let blocks = section(&known, Shown::Unloaded(&unloaded[0]), None);
            let still = labels(&blocks)
                .iter()
                .any(|line| line.contains("is still running until this one loads"));
            assert_eq!(still, says);
        }
    }

    #[test]
    fn a_download_out_of_range_says_downloaded_turned_off() {
        let unloaded = crate::problems::read(&[kim_git_line(
            "it works with mozaic:agent <0.15, and 0.15.0 is running",
        )]);
        let all = [git()];
        let known = Known {
            unloaded: &unloaded,
            ..known(&all)
        };
        let blocks = section(&known, Shown::Unloaded(&unloaded[0]), None);
        assert_eq!(
            header_of(&blocks).subtitle.as_deref(),
            Some("Downloaded, turned off")
        );
    }

    #[test]
    fn a_download_that_can_never_run_offers_no_fix() {
        for reason in [
            "Mozaic ships kim:git now, so this download is off; mozaic ext remove kim:git takes it away",
            "it holds kim:log, but its folder is named for another package",
        ] {
            let unloaded = crate::problems::read(&[kim_git_line(reason)]);
            let all = [git()];
            let known = Known {
                unloaded: &unloaded,
                customizable: true,
                ..known(&all)
            };
            let blocks = section(&known, Shown::Unloaded(&unloaded[0]), None);
            assert!(banner_of(&blocks).primary.is_none(), "{reason}");
        }
    }

    #[test]
    fn a_downloads_page_for_agents_names_the_guide_by_its_package() {
        let blocks = authors(&kim_git(), Some(AGENTS), &[], Vec::new());
        assert!(
            labels(&blocks)
                .iter()
                .any(|line| line.contains("`mozaic guide kim:git`")),
            "{:?}",
            labels(&blocks)
        );
    }

    #[test]
    fn once_it_loads_again_the_row_and_the_banner_are_gone_and_its_page_is_the_overview() {
        let all = [git()];
        let loaded = Known {
            customizable: true,
            ..known(&all)
        };
        assert!(matches!(
            shown(Some(":broken:queue"), &all, &[], true),
            Shown::Overview
        ));
        let blocks = section(&loaded, Shown::Overview, None);
        assert!(!blocks.iter().any(|block| matches!(block, Block::Banner(_))));
        let labels: Vec<String> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Listing(listing) => Some(listing),
                _ => None,
            })
            .flat_map(|listing| listing.entries.iter().map(|entry| entry.row.label.clone()))
            .collect();
        assert!(!labels.contains(&"queue".to_owned()));
    }

    #[test]
    fn new_and_add_are_pages_only_where_extensions_can_be_built() {
        let all = [git()];
        assert!(matches!(shown(Some(NEW), &all, &[], true), Shown::New));
        assert!(matches!(shown(Some(ADD), &all, &[], true), Shown::Add));
        assert!(matches!(
            shown(Some(NEW), &all, &[], false),
            Shown::Overview
        ));
        assert!(matches!(
            shown(Some("mozaic:git"), &all, &[], false),
            Shown::Extension(_)
        ));
        assert!(matches!(
            shown(Some("mozaic:gone"), &all, &[], true),
            Shown::Overview
        ));
        let customizing = Known {
            customizable: true,
            ..known(&all)
        };
        let listed = labels(&section(&customizing, Shown::Overview, None));
        assert_eq!(
            listed[3..5],
            [r#"[New extension!] {"pkg":":new"}"#, "[split false]"]
        );
        assert!(
            !labels(&section(&known(&all), Shown::Overview, None))
                .iter()
                .any(|label| label.starts_with("[New extension"))
        );
    }

    #[test]
    fn blocks_and_components_open_as_their_own_page_beside_the_list() {
        let all = [git()];
        assert!(matches!(
            shown(Some(gallery::KIT), &all, &[], false),
            Shown::Kit
        ));
        let page = labels(&section(&known(&all), Shown::Kit, Some("card")));
        let split = page.iter().position(|label| label == "[split true]");
        let after = &page[split.expect("a chosen split") + 1..];
        assert_eq!(
            after[..2],
            [
                r#"[‹ All extensions] {"pkg":null}"#,
                "Blocks and components"
            ]
        );
        assert!(
            after.iter().any(|label| label.ends_with("(card)")),
            "{after:?}"
        );
    }

    #[test]
    fn how_they_fit_together_opens_from_show_as_its_own_page() {
        let all = [git()];
        let listed = labels(&section(&known(&all), Shown::Overview, None));
        assert_eq!(listed[3], "[split false]");
        let blocks = section(&known(&all), Shown::Overview, None);
        let Block::Filter(filter) = &blocks[1] else {
            panic!("a filter")
        };
        let views: Vec<(&str, &str)> = filter
            .chips
            .iter()
            .filter_map(|chip| Some((chip.label.as_str(), chip.sends.as_ref()?.payload.as_str())))
            .filter(|(_, payload)| payload.contains(":map") || payload.contains(":kit"))
            .collect();
        assert_eq!(
            views,
            [
                ("How they fit together", r#"{"pkg":":map"}"#),
                ("Blocks and components", r#"{"pkg":":kit"}"#),
            ]
        );
        assert!(matches!(shown(Some(MAP), &all, &[], false), Shown::Map));
        let page = labels(&section(&known(&all), Shown::Map, None));
        let split = page.iter().position(|label| label == "[split true]");
        let after = &page[split.expect("a chosen split") + 1..];
        assert_eq!(
            after[..2],
            [
                r#"[‹ All extensions] {"pkg":null}"#,
                "How they fit together"
            ]
        );
        assert!(
            after
                .last()
                .is_some_and(|last| last.starts_with("[graph 1:"))
        );
    }

    #[test]
    fn a_new_extension_is_named_and_starts_from_the_sidebar_app_unless_you_pick_another() {
        let templates = [
            Template {
                name: "data-panel".into(),
            },
            Template {
                name: "sidebar-app".into(),
            },
        ];
        let page = new_page(&templates, None);
        let Some(Block::Form(form)) = page.iter().find(|block| matches!(block, Block::Form(_)))
        else {
            panic!("a form")
        };
        let fields: Vec<(&str, &str)> = form
            .fields
            .iter()
            .map(|field| (field.name.as_str(), field.value.as_str()))
            .collect();
        assert_eq!(fields, [("name", ""), ("template", "sidebar-app")]);
        let FormInput::Choice { value: options } = &form.fields[1].input else {
            panic!("a choice")
        };
        let options: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
        assert_eq!(options, ["Data panel", "Sidebar app"]);
        assert_eq!(form.buttons[0].request, NEW_EXTENSION);
        let Some(Block::Form(bare)) = new_page(&[], None)
            .into_iter()
            .find(|block| matches!(block, Block::Form(_)))
        else {
            panic!("a form")
        };
        assert_eq!(bare.fields.len(), 1);
        assert!(matches!(
            page.last(),
            Some(Block::Action(action)) if action.label == "Add from a git URL…" && action.payload == r#"{"pkg":":add"}"#
        ));
    }

    #[test]
    fn adding_checks_the_url_first_then_offers_to_add_what_it_found() {
        let preview = |ok: bool, added: bool| Preview {
            url: "https://github.com/kim/github-prs".into(),
            ok,
            added,
            said: "github-prs 0.3.0".into(),
            needs_tools: None,
        };
        let banner = |page: Vec<Block>| {
            page.into_iter().find_map(|block| match block {
                Block::Banner(banner) => Some((
                    banner.tone,
                    banner.title,
                    banner.primary.map(|primary| primary.payload),
                )),
                _ => None,
            })
        };
        assert_eq!(banner(add_page(None, None, None)), None);
        assert_eq!(
            banner(add_page(Some(&preview(true, false)), None, None)),
            Some((
                Tone::Info,
                "Ready to build from https://github.com/kim/github-prs".into(),
                Some(r#"{"url":"https://github.com/kim/github-prs"}"#.into())
            ))
        );
        let request = |preview: &Preview| {
            add_page(Some(preview), None, None)
                .into_iter()
                .find_map(|block| match block {
                    Block::Banner(banner) => banner.primary.map(|primary| primary.request),
                    _ => None,
                })
        };
        assert_eq!(
            request(&preview(true, false)).as_deref(),
            Some(BUILD_EXTENSION)
        );
        let reviewed = Preview {
            said: "Building it runs code\ngithub-prs 0.3.0\nIt can\n  notify".into(),
            ..preview(true, false)
        };
        assert_eq!(request(&reviewed).as_deref(), Some(ADD_EXTENSION));
        assert_eq!(
            banner(add_page(Some(&reviewed), None, None)).map(|shown| shown.1),
            Some("Ready to add from https://github.com/kim/github-prs".to_owned())
        );
        let prebuilt = Preview {
            said: "kim:github-prs 0.3.0, from release v0.3.0 of https://github.com/kim/github-prs\n  Its author built these files. They say they used commit 1a2b3c4d5e6f.\n  Mozaic hasn't checked the files against that source.\n  6 files, 1.4 MB, sha256 5e55e55e\nkim:github-prs 0.3.0\nIt can\n  only keep its own records and answer what it's asked".into(),
            ..preview(true, false)
        };
        assert_eq!(request(&prebuilt).as_deref(), Some(ADD_EXTENSION));
        assert_eq!(
            banner(add_page(Some(&preview(true, true)), None, None)),
            Some((
                Tone::Ok,
                "Added from https://github.com/kim/github-prs".into(),
                None
            ))
        );
        assert_eq!(
            banner(add_page(Some(&preview(false, false)), None, None))
                .unwrap()
                .0,
            Tone::Bad
        );
        let Some(Block::Form(form)) = add_page(Some(&preview(true, false)), None, None)
            .into_iter()
            .find(|block| matches!(block, Block::Form(_)))
        else {
            panic!("a form")
        };
        assert_eq!(form.fields[0].value, "https://github.com/kim/github-prs");
        assert_eq!(form.buttons[0].request, PREVIEW);
    }

    fn lacking(missing: &[&str]) -> BuildingToolsNoted {
        BuildingToolsNoted {
            missing: missing.iter().map(|&name| name.to_owned()).collect(),
            setting_up: false,
        }
    }

    fn banners(blocks: &[Block]) -> Vec<(usize, &str)> {
        blocks
            .iter()
            .enumerate()
            .filter_map(|(at, block)| match block {
                Block::Banner(banner) => Some((at, banner.title.as_str())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_new_extension_shows_what_is_missing_above_its_form() {
        let page = new_page(&[], Some(&lacking(&["Rust"])));
        assert_eq!(banners(&page), [(2, "Making extensions needs Rust")]);
        assert!(matches!(page[3], Block::Form(_)));
        assert!(banners(&new_page(&[], Some(&lacking(&[])))).is_empty());
    }

    #[test]
    fn what_is_missing_takes_the_place_of_the_add_pages_banner_when_the_next_step_needs_it() {
        let url = "https://github.com/kim/github-prs";
        let preview = |ok: bool, needs_tools: Option<bool>| Preview {
            url: url.into(),
            ok,
            added: false,
            said: "github-prs 0.3.0".into(),
            needs_tools,
        };
        let titles = |preview: &Preview, missing: &[&str]| -> Vec<String> {
            let page = add_page(Some(preview), Some(url), Some(&lacking(missing)));
            banners(&page)
                .into_iter()
                .map(|(_, title)| title.to_owned())
                .collect()
        };
        let offered = ["Building this extension needs Rust"];
        let ready = [format!("Ready to build from {url}")];
        assert_eq!(titles(&preview(true, Some(true)), &["Rust"]), offered);
        assert_eq!(titles(&preview(true, Some(true)), &[]), ready);
        assert_eq!(titles(&preview(true, None), &["Rust"]), ready);
        assert_eq!(titles(&preview(false, Some(true)), &["Rust"]), offered);
        assert!(titles(&preview(false, Some(true)), &[]).is_empty());
        assert_eq!(
            titles(&preview(false, None), &["Rust"]),
            [format!("Couldn't add {url}")]
        );
        let page = add_page(
            Some(&preview(true, Some(true))),
            Some(url),
            Some(&lacking(&["Rust"])),
        );
        let Some(Block::Banner(offer)) = page.last() else {
            panic!("an offer")
        };
        assert_eq!(
            offer.actions.last().map(|action| action.payload.as_str()),
            Some(r#"{"pkg":":store"}"#)
        );
    }

    #[test]
    fn changing_a_shipped_extension_without_rust_has_a_page_that_ends_with_the_button_again() {
        let all = [shipped("mozaic:git")];
        let asked = Some(":tools:mozaic:git");
        let opened = shown(asked, &all, &[], true);
        assert!(matches!(opened, Shown::Tools(_)));
        assert!(matches!(
            shown(asked, &all, &[], false),
            Shown::Extension(_)
        ));
        let copy = [git()];
        assert!(matches!(
            shown(asked, &copy, &[], true),
            Shown::Extension(_)
        ));

        let page = |missing: &[&str]| {
            let noted = lacking(missing);
            let known = Known {
                customizable: true,
                tools: Some(&noted),
                ..known(&all)
            };
            let blocks = section(&known, shown(asked, &all, &[], true), None);
            let Some(Block::Banner(banner)) = blocks.last() else {
                panic!("a banner")
            };
            let back = blocks.iter().find_map(|block| match block {
                Block::Back(back) => Some(back.payload.clone()),
                _ => None,
            });
            (back.unwrap(), banner.clone())
        };
        let (back, offer) = page(&["Rust"]);
        assert_eq!(back, r#"{"pkg":"mozaic:git"}"#);
        assert_eq!(offer.title, "Changing extensions needs Rust");
        assert_eq!(offer.actions[1].payload, r#"{"pkg":"mozaic:git"}"#);
        let (_, ready) = page(&[]);
        assert_eq!(ready.title, "Ready to build");
        let again = ready.primary.unwrap();
        assert_eq!(again.label, "Change it with your agent…");
        assert_eq!(again.request, CUSTOMIZE);
        assert_eq!(again.payload, r#"{"name":"git"}"#);
    }

    #[test]
    fn adding_from_the_store_fills_in_the_link_and_shows_only_that_links_check() {
        let link = "https://github.com/jlee/pr-board";
        let other = Preview {
            url: "https://github.com/kim/github-prs".into(),
            ok: true,
            added: false,
            said: "github-prs 0.3.0".into(),
            needs_tools: None,
        };
        let blocks = add_page(Some(&other), Some(link), None);
        let Some(Block::Form(form)) = blocks.iter().find(|block| matches!(block, Block::Form(_)))
        else {
            panic!("a form")
        };
        assert_eq!(form.fields[0].value, link);
        assert!(!blocks.iter().any(|block| matches!(block, Block::Banner(_))));
        let all = [git()];
        let customizable = |pkg: &str| shown(Some(pkg), &all, &[], true);
        assert!(
            matches!(customizable(&format!(":add:{link}")), Shown::AddFrom(from) if from == link)
        );
        assert!(matches!(
            shown(Some(&format!(":add:{link}")), &all, &[], false),
            Shown::Overview
        ));
        assert!(matches!(customizable(":store"), Shown::Store));
        assert!(
            matches!(customizable(&format!(":store:{link}")), Shown::StoreEntry(from) if from == link)
        );
    }

    #[test]
    fn the_app_leads_with_a_view_dropdown_and_the_store_replaces_the_installed_list() {
        let all = [git()];
        let stores = [crate::mozaic_catalog::Store {
            url: "a".into(),
            entries: vec![crate::mozaic_catalog::StoreEntry {
                name: "pr-board".into(),
                link: "https://github.com/jlee/pr-board".into(),
                summary: "Your pull requests.".into(),
            }],
            failed: None,
        }];
        let with_store = Known {
            store: store_page::Known {
                stores: &stores,
                fetched: Some("Dec 5, 14:03"),
                abouts: &[],
                customizable: false,
            },
            ..known(&all)
        };
        let installed = section(&with_store, Shown::Overview, None);
        let tabbed = |blocks: &[Block]| match &blocks[0] {
            Block::Tabs(tabs) => (
                tabs.chosen.clone(),
                tabs.sent.as_ref().map(|sent| sent.request.clone()),
            ),
            _ => panic!("tabs"),
        };
        let filtering = |blocks: &[Block]| match &blocks[1] {
            Block::Filter(filter) => (
                filter.current.clone(),
                filter
                    .chips
                    .iter()
                    .filter_map(|chip| chip.sends.as_ref().map(|sent| sent.payload.clone()))
                    .collect::<Vec<_>>(),
            ),
            _ => panic!("a filter"),
        };
        assert_eq!(
            filtering(&installed),
            (
                None,
                vec![
                    r#"{"pkg":":map"}"#.to_owned(),
                    r#"{"pkg":":kit"}"#.to_owned()
                ]
            )
        );
        assert_eq!(
            tabbed(&installed),
            ("installed".to_owned(), Some("pick-view".to_owned()))
        );
        let store = section(&with_store, Shown::Store, None);
        assert_eq!(filtering(&store), (None, Vec::<String>::new()));
        assert_eq!(
            tabbed(&store),
            ("store".to_owned(), Some("pick-view".to_owned()))
        );
        assert!(store.iter().any(|block| matches!(
            block,
            Block::Listing(listing) if listing.entries[0].row.label == "pr-board"
        )));
        assert!(!store.iter().any(|block| matches!(
            block,
            Block::Listing(listing) if listing.entries[0].row.label == "git"
        )));
        assert!(labels(&store).contains(&"[split false]".to_owned()));
        let opened = section(
            &with_store,
            Shown::StoreEntry("https://github.com/jlee/pr-board".into()),
            None,
        );
        assert!(labels(&opened).contains(&"[split true]".to_owned()));
        assert!(opened.iter().any(|block| matches!(block, Block::Header(_))));
    }

    #[test]
    fn the_store_a_saved_choice_names_opens_the_store_tab() {
        let all = [git()];
        let stored = store::store_pkg();
        assert!(matches!(
            shown(Some(&stored), &all, &[], false),
            Shown::Store
        ));
        assert!(matches!(
            shown(
                Some(&store::entry_pkg("https://github.com/jlee/pr-board")),
                &all,
                &[],
                false
            ),
            Shown::StoreEntry(_)
        ));
        let blocks = section(&known(&all), Shown::Store, None);
        let Block::Tabs(tabs) = &blocks[0] else {
            panic!("tabs")
        };
        assert_eq!(tabs.chosen, "store");
    }

    #[test]
    fn an_extension_can_name_its_icon_and_color_and_the_checkout_lists_last() {
        let tuned = Extension {
            icon: Some("bolt".into()),
            color: Some("pink".into()),
            ..git()
        };
        let checkout = Checkout {
            folder: "/me/mozaic".into(),
            building: false,
            built: Some(crate::mozaic_catalog::Outcome {
                ok: false,
                said: "Failed: error[E0425]".into(),
                output: None,
            }),
        };
        let all = [tuned];
        let known = Known {
            checkout: Some(&checkout),
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let Some(listing) = blocks.iter().find_map(|block| match block {
            Block::Listing(listing) => Some(listing),
            _ => None,
        }) else {
            panic!("a listing")
        };
        let first = &listing.entries[0];
        assert_eq!(
            (first.icon.as_deref(), first.color.as_deref()),
            (Some("bolt"), Some("pink"))
        );
        let last = listing.entries.last().unwrap();
        assert_eq!(
            (
                last.row.label.as_str(),
                last.row.tone,
                last.row.detail.as_deref(),
                last.group.as_deref(),
                last.actions[0].request.as_str()
            ),
            (
                "Mozaic's own extensions",
                Some(Tone::Bad),
                Some("Failed: error[E0425]"),
                Some("This checkout"),
                BUILD
            )
        );
        let building = Checkout {
            building: true,
            ..checkout
        };
        assert!(checkout_row(&building).actions.is_empty());
    }

    #[test]
    fn a_list_of_nothing_says_mozaic_is_still_loading() {
        assert_eq!(
            labels(&section(&known(&[]), Shown::Overview, None)),
            ["Mozaic is still loading its extensions."]
        );
    }

    #[test]
    fn saved_scripts_sit_in_their_own_group_after_yours_and_their_page_opens() {
        let extensions = [shipped("mozaic:agent")];
        let kept = [SavedScript {
            name: "cards".into(),
            description: "Lists cards".into(),
            language: "javascript".into(),
            extension: None,
            script: "return 1;".into(),
            uses: Vec::new(),
            changes: Vec::new(),
            inputs: Vec::new(),
            by: "Claude".into(),
        }];
        let known = Known {
            scripts: &kept,
            ..known(&extensions)
        };
        let shown = shown(Some(":script:cards"), &extensions, &[], false);
        let blocks = section(&known, shown, None);
        let Some(Block::Listing(listing)) = blocks.get(2) else {
            panic!("{blocks:?}");
        };
        let groups: Vec<&str> = listing
            .entries
            .iter()
            .filter_map(|entry| entry.group.as_deref())
            .collect();
        assert_eq!(groups[0], "Saved scripts");
        let drawn = serde_json::to_string(&blocks).unwrap();
        assert!(drawn.contains("Installed · 2"), "{drawn}");
        assert!(listing.entries[0].current);
        assert!(
            serde_json::to_string(&blocks)
                .unwrap()
                .contains("return 1;"),
            "{blocks:?}"
        );
    }

    #[test]
    fn a_removed_scripts_page_says_so_and_leads_back() {
        let extensions = [shipped("mozaic:agent")];
        let known = known(&extensions);
        let shown = shown(Some(":script:cards"), &extensions, &[], false);
        let drawn = serde_json::to_string(&section(&known, shown, None)).unwrap();
        assert!(drawn.contains("All extensions"), "{drawn}");
        assert!(drawn.contains("This saved script was removed."), "{drawn}");
    }

    fn noted(updates: &[ExtensionUpdate]) -> updates::Noted<'_> {
        updates::Noted {
            checked: "Jan 1, 09:12",
            updates,
            review: None,
        }
    }

    fn kim_gits_update() -> ExtensionUpdate {
        update("kim:git", "/data/installed/kim-git", UpdateState::Ready)
    }

    fn kim_gits_fork() -> Extension {
        Extension {
            folder: "/me/extensions/git".into(),
            ..kim_git()
        }
    }

    const UPDATES_CHIP: &str = "Needs you / Updates / Yours";

    fn updates_heading(blocks: &[Block]) -> Option<&SectionHeading> {
        blocks.iter().find_map(|block| match block {
            Block::Section(section) if section.title.is_empty() => Some(section),
            _ => None,
        })
    }

    #[test]
    fn the_list_counts_updates_above_it_marks_their_rows_and_filters_them() {
        let all = [shipped("mozaic:agent"), kim_git(), yours_named_kim_git()];
        let updates = [
            kim_gits_update(),
            update("kim-git", "/me/extensions/kim-git", UpdateState::Current),
        ];
        let known = Known {
            updates: noted(&updates),
            customizable: true,
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        assert!(labels(&blocks)[1].contains(UPDATES_CHIP), "{blocks:?}");
        let Block::Section(heading) = &blocks[2] else {
            panic!("{blocks:?}");
        };
        assert_eq!(
            heading.count.as_deref(),
            Some("1 update · checked Jan 1, 09:12")
        );
        let again = &heading.actions[0];
        assert_eq!(again.label, "Check for updates");
        assert_eq!(again.request, "mozaic:devtools/check-updates");
        assert_eq!(again.icon.as_deref(), Some("update"));
        assert!(matches!(blocks[3], Block::Listing(_)));
        let rows: Vec<(&str, &str, Option<Tone>, bool)> = the_listing(&blocks)
            .entries
            .iter()
            .map(|entry| {
                let badge = entry.badges.first();
                (
                    entry.row.label.as_str(),
                    badge.map_or("", |badge| badge.text.as_str()),
                    badge.and_then(|badge| badge.tone),
                    entry.tags.iter().any(|tag| tag == updates::TAG),
                )
            })
            .collect();
        assert!(
            rows.contains(&("git", "Update", Some(Tone::Info), true)),
            "{rows:?}"
        );
        assert!(
            rows.iter()
                .all(|(label, badge, _, tagged)| *label == "git" || *badge != "Update" && !tagged),
            "{rows:?}"
        );
    }

    #[test]
    fn without_an_entry_or_an_update_or_devtools_there_is_less_to_show() {
        let all = [kim_git()];
        let nothing = section(&known(&all), Shown::Overview, None);
        assert!(updates_heading(&nothing).is_none());
        let current = [ExtensionUpdate {
            state: UpdateState::Current,
            ..kim_gits_update()
        }];
        let known = Known {
            updates: noted(&current),
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        assert!(!labels(&blocks)[1].contains("Updates"));
        let heading = updates_heading(&blocks).unwrap();
        assert_eq!(
            heading.count.as_deref(),
            Some("up to date · checked Jan 1, 09:12")
        );
        assert!(heading.actions.is_empty());
    }

    #[test]
    fn a_row_that_needs_you_says_that_and_still_counts_as_an_update() {
        let all = [kim_git()];
        let updates = [kim_gits_update()];
        let stops = [Stop {
            pkg: "kim:git".into(),
            ..git_stopped()
        }];
        let known = Known {
            stops: &stops,
            updates: noted(&updates),
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let entry = &the_listing(&blocks).entries[0];
        assert_eq!(entry.badges[0].text, "Stopped");
        assert!(entry.tags.iter().any(|tag| tag == updates::TAG));
    }

    #[test]
    fn a_row_whose_build_failed_keeps_that_badge_when_an_update_is_out() {
        let all = [yours_named_kim_git()];
        let updates = [update(
            "kim-git",
            "/me/extensions/kim-git",
            UpdateState::Ready,
        )];
        let failing = [Progress {
            folder: "/me/extensions/kim-git".into(),
            built: Some(crate::mozaic_catalog::Outcome {
                ok: false,
                said: "error[E0308]".into(),
                output: None,
            }),
            ..unchanged()
        }];
        let known = Known {
            progress: &failing,
            updates: noted(&updates),
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        let entry = &the_listing(&blocks).entries[0];
        assert!(
            entry.badges.iter().all(|badge| badge.text != "Update"),
            "{:?}",
            entry.badges
        );
        assert!(entry.tags.iter().any(|tag| tag == updates::TAG));
    }

    #[test]
    fn a_shipped_or_linked_extension_in_a_folder_of_the_same_name_has_no_update() {
        let yours = [update("git", "/me/extensions/git", UpdateState::Ready)];
        let linked = Extension {
            source: Source::Linked,
            folder: "/code/git".into(),
            ..shipped("me:git")
        };
        let shipped = Extension {
            folder: "/app/extensions/git".into(),
            ..shipped("mozaic:git")
        };
        for other in [shipped, linked] {
            assert_eq!(updates::own(&other, &yours), None);
            assert_eq!(updates::of(&other, &yours), None);
        }
        let added = kim_gits_fork();
        assert_eq!(updates::own(&added, &yours), Some(&yours[0]));
    }

    #[test]
    fn a_page_says_an_update_is_out_below_that_it_stopped_and_above_what_your_agent_can_read() {
        let all = [kim_git()];
        let updates = [kim_gits_update()];
        let stops = [Stop {
            pkg: "kim:git".into(),
            ..git_stopped()
        }];
        let reads = [ReadsNoted {
            folder: "/data/installed/kim-git".into(),
            tools: 2,
            confirmed: false,
        }];
        let known = Known {
            stops: &stops,
            reads: &reads,
            updates: noted(&updates),
            ..known(&all)
        };
        let blocks = section(&known, Shown::Extension(&all[0]), None);
        let header = blocks
            .iter()
            .position(|block| matches!(block, Block::Header(_)))
            .unwrap();
        let titles: Vec<&str> = blocks[header + 1..]
            .iter()
            .map_while(|block| match block {
                Block::Banner(banner) => Some(banner.title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(titles[..2], ["git stopped", "git 0.4.0 is out"]);
        assert_eq!(titles.len(), 3, "{titles:?}");
    }

    #[test]
    fn a_forks_page_tells_of_the_download_under_it_only_in_about_and_it_isnt_counted() {
        let all = [kim_gits_fork()];
        let updates = [kim_gits_update()];
        let known = Known {
            updates: noted(&updates),
            ..known(&all)
        };
        let list = section(&known, Shown::Overview, None);
        assert_eq!(
            updates_heading(&list).unwrap().count.as_deref(),
            Some("up to date · checked Jan 1, 09:12")
        );
        assert!(!labels(&list)[1].contains("Updates"));
        assert!(
            the_listing(&list).entries[0]
                .tags
                .iter()
                .all(|tag| tag != updates::TAG)
        );
        let page = labels(&section(&known, Shown::Extension(&all[0]), None));
        assert!(
            !page.iter().any(|label| label.contains("is out")),
            "{page:?}"
        );
        let authors = labels(&section(&known, Shown::Authors(&all[0]), None));
        assert!(
            authors.iter().any(|label| label.ends_with(
                "From https://github.com/kim/github-prs, Updates 0.4.0 of the download under it is out]"
            )),
            "{authors:?}"
        );
    }

    #[test]
    fn a_download_that_loaded_because_your_fork_didnt_has_the_whole_page() {
        let all = [kim_git()];
        let unloaded = problems::read(&[
            "your extension in /me/extensions/git didn't load: its reactor couldn't start"
                .to_owned(),
        ]);
        let updates = [kim_gits_update()];
        let known = Known {
            unloaded: &unloaded,
            updates: noted(&updates),
            ..known(&all)
        };
        let list = section(&known, Shown::Overview, None);
        assert_eq!(
            updates_heading(&list).unwrap().count.as_deref(),
            Some("1 update · checked Jan 1, 09:12")
        );
        let tagged: Vec<bool> = the_listing(&list)
            .entries
            .iter()
            .map(|entry| entry.tags.iter().any(|tag| tag == updates::TAG))
            .collect();
        assert_eq!(tagged, [false, true]);
        let page = section(&known, Shown::Extension(&all[0]), None);
        assert_eq!(banner_of(&page).title, "git 0.4.0 is out");
        let broken = labels(&section(&known, Shown::Unloaded(&unloaded[0]), None));
        assert!(
            !broken.iter().any(|label| label.contains("is out")),
            "{broken:?}"
        );
    }

    #[test]
    fn a_download_that_is_off_says_an_update_is_out_in_the_banner_that_says_why_it_is_off() {
        let all = [shipped("mozaic:agent")];
        let unloaded = problems::read(&[
            "your extension in /data/installed/kim-git didn't load: it works with mozaic:agent >=0.13, <0.15, and 0.15.0 is running".to_owned(),
        ]);
        let updates = [kim_gits_update()];
        let known = Known {
            unloaded: &unloaded,
            updates: noted(&updates),
            ..known(&all)
        };
        let list = section(&known, Shown::Overview, None);
        assert!(labels(&list)[1].contains(UPDATES_CHIP));
        assert!(
            the_listing(&list).entries[0]
                .tags
                .iter()
                .any(|tag| tag == updates::TAG)
        );
        let page = section(&known, Shown::Unloaded(&unloaded[0]), None);
        let titles: Vec<&str> = page
            .iter()
            .filter_map(|block| match block {
                Block::Banner(banner) => Some(banner.title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(titles, ["kim-git is turned off"]);
        assert!(
            banner_of(&page)
                .detail
                .as_ref()
                .unwrap()
                .ends_with("is running. 0.4.0 is out.")
        );
    }

    #[test]
    fn the_page_of_one_that_is_off_says_what_mozaic_knows_of_a_newer_version() {
        let newer = "it works with Mozaic >=0.3, and this is Mozaic 0.2.0";
        let pinned = "it's pinned at v0.3.0; mozaic ext update kim:queue --rev <tag> moves it";
        let states = [
            (UpdateState::Ready, None, " 0.4.0 is out.".to_owned()),
            (
                UpdateState::Waits,
                Some(newer),
                format!(" 0.4.0 is out, but it doesn't fit either: {newer}."),
            ),
            (
                UpdateState::Current,
                None,
                " There was no newer version on Jan 1, 09:12.".to_owned(),
            ),
            (
                UpdateState::Held,
                Some(pinned),
                format!(" Mozaic didn't look for a newer version: {pinned}."),
            ),
            (
                UpdateState::Failed,
                Some("timed out"),
                " Mozaic couldn't look for a newer version: timed out.".to_owned(),
            ),
            (
                UpdateState::Failed,
                Some("It has no release."),
                " Mozaic couldn't look for a newer version: It has no release.".to_owned(),
            ),
            (UpdateState::Unchecked, None, String::new()),
        ];
        let reasons = [
            (
                "it works with mozaic:agent <0.15, and 0.15.0 is running",
                "It works with mozaic:agent <0.15, and 0.15.0 is running.",
                "It works with mozaic:agent <0.15, and 0.15.0 is running.",
            ),
            (
                "parsing mozaic.toml: bad key",
                "parsing mozaic.toml: bad key.",
                "parsing mozaic.toml: bad key",
            ),
        ];
        let all = [shipped("mozaic:agent")];
        for (line, before_more, alone) in reasons {
            let off = problems::read(&[format!(
                "your extension in /me/extensions/queue didn't load: {line}"
            )]);
            for (state, said, more) in &states {
                let updates = [ExtensionUpdate {
                    said: said.map(str::to_owned),
                    ..update("queue", "/me/extensions/queue", *state)
                }];
                let known = Known {
                    unloaded: &off,
                    updates: noted(&updates),
                    customizable: true,
                    ..known(&all)
                };
                let page = section(&known, Shown::Unloaded(&off[0]), None);
                let banners: Vec<&Banner> = page
                    .iter()
                    .filter_map(|block| match block {
                        Block::Banner(banner) => Some(banner),
                        _ => None,
                    })
                    .collect();
                let [banner] = banners.as_slice() else {
                    panic!("{banners:?}")
                };
                let detail = if more.is_empty() {
                    alone.to_owned()
                } else {
                    format!("{before_more}{more}")
                };
                assert_eq!(banner.detail.as_ref(), Some(&detail), "{state:?}");
                let buttons: Vec<&str> = banner
                    .primary
                    .iter()
                    .chain(&banner.actions)
                    .map(|action| action.label.as_str())
                    .collect();
                let as_today = ["Fix it with your agent", "Open its folder"];
                if *state == UpdateState::Ready {
                    assert_eq!(buttons, ["Update…", as_today[0], as_today[1]]);
                    assert_eq!(
                        pressed(banner),
                        Some((
                            "Update…",
                            "mozaic:devtools/preview-extension-update",
                            r#"{"name":"queue"}"#
                        ))
                    );
                } else {
                    assert_eq!(buttons, as_today, "{state:?}");
                }
            }
        }
    }

    #[test]
    fn without_devtools_the_page_of_one_that_is_off_says_an_update_is_out_and_only_opens_its_folder()
     {
        let all = [shipped("mozaic:agent")];
        let off = problems::read(&[
            "your extension in /me/extensions/queue didn't load: bad key".to_owned(),
        ]);
        let updates = [update("queue", "/me/extensions/queue", UpdateState::Ready)];
        let known = Known {
            unloaded: &off,
            updates: noted(&updates),
            ..known(&all)
        };
        let page = section(&known, Shown::Unloaded(&off[0]), None);
        let banner = banner_of(&page);
        assert_eq!(banner.detail.as_deref(), Some("bad key. 0.4.0 is out."));
        assert_eq!(banner.primary, None);
        assert_eq!(banner.actions.len(), 1);
        assert_eq!(banner.actions[0].label, "Open its folder");
    }

    #[test]
    fn an_update_of_an_extension_that_is_nowhere_isnt_drawn_or_counted() {
        let all = [shipped("mozaic:agent")];
        let updates = [kim_gits_update()];
        let known = Known {
            updates: noted(&updates),
            ..known(&all)
        };
        let blocks = section(&known, Shown::Overview, None);
        assert!(!labels(&blocks)[1].contains("Updates"));
        assert_eq!(
            updates_heading(&blocks).unwrap().count.as_deref(),
            Some("up to date · checked Jan 1, 09:12")
        );
    }

    fn updating<'a>(
        all: &'a [Extension],
        updates: &'a [ExtensionUpdate],
        review: &'a UpdateReview,
    ) -> Known<'a> {
        Known {
            updates: updates::Noted {
                review: Some(review),
                ..noted(updates)
            },
            customizable: true,
            ..known(all)
        }
    }

    fn beside(known: &Known, asked: &str) -> Vec<Block> {
        let shown = shown(
            Some(asked),
            known.extensions,
            known.unloaded,
            known.customizable,
        );
        let blocks = section(known, shown, None);
        let at = blocks
            .iter()
            .position(|block| matches!(block, Block::Split(split) if split.chosen))
            .expect("a page beside the list");
        blocks[at + 1..].to_vec()
    }

    fn pressed(banner: &Banner) -> Option<(&str, &str, &str)> {
        banner.primary.as_ref().map(|action| {
            (
                action.label.as_str(),
                action.request.as_str(),
                action.payload.as_str(),
            )
        })
    }

    #[test]
    fn an_update_page_says_each_stage_and_offers_only_the_next_step() {
        let all = [kim_git()];
        let updates = [kim_gits_update()];
        let reviewed = Some("It can\n  new: notify");
        let named = r#"{"name":"kim:git"}"#;
        let by_id = r#"{"id":"bb","name":"kim:git"}"#;
        let open = Some((
            "Open its page",
            "mozaic:catalog/show",
            r#"{"pkg":"kim:git"}"#,
        ));
        for (stage, tone, title, detail, output, button) in [
            (
                UpdateStage::Looking,
                Tone::Info,
                "Downloading 0.4.0…",
                Some("Nothing runs until you choose Update."),
                None,
                None,
            ),
            (
                UpdateStage::AsksToBuild,
                Tone::Info,
                "Ready to build 0.4.0",
                None,
                reviewed,
                Some((
                    "Build and review",
                    "mozaic:devtools/build-extension-update",
                    by_id,
                )),
            ),
            (
                UpdateStage::Building,
                Tone::Info,
                "Building 0.4.0…",
                Some("The first build takes a few minutes."),
                None,
                None,
            ),
            (
                UpdateStage::AsksToUpdate,
                Tone::Info,
                "Ready to update to 0.4.0",
                None,
                reviewed,
                Some(("Update", "mozaic:devtools/update-extension", by_id)),
            ),
            (
                UpdateStage::Updating,
                Tone::Info,
                "Updating to 0.4.0…",
                None,
                None,
                None,
            ),
            (
                UpdateStage::Updated,
                Tone::Ok,
                "Updated to 0.4.0",
                Some("Mozaic loads it within a few seconds."),
                None,
                open,
            ),
            (
                UpdateStage::Current,
                Tone::Ok,
                "git is up to date",
                None,
                None,
                open,
            ),
            (
                UpdateStage::Failed,
                Tone::Bad,
                "Couldn't update git",
                reviewed,
                None,
                Some((
                    "Try again",
                    "mozaic:devtools/preview-extension-update",
                    named,
                )),
            ),
        ] {
            let review = review("kim:git", stage);
            let page = beside(&updating(&all, &updates, &review), ":update:kim:git");
            assert!(
                matches!(&page[0], Block::Back(back) if back.payload == r#"{"pkg":"kim:git"}"#)
            );
            let header = header_of(&page);
            assert_eq!(header.title, "Update git");
            assert_eq!(header.subtitle.as_deref(), Some("0.3.0 → 0.4.0"));
            assert!(header.primary.is_none());
            let banner = banner_of(&page);
            assert_eq!((banner.tone, banner.title.as_str()), (tone, title));
            assert_eq!(banner.detail.as_deref(), detail, "{title}");
            assert_eq!(banner.output.as_deref(), output, "{title}");
            assert_eq!(pressed(banner), button, "{title}");
            assert_eq!(page.len(), 3, "{title}");
        }
    }

    #[test]
    fn an_update_page_without_a_version_or_with_a_link_says_what_it_knows() {
        let all = [kim_git()];
        let updates = [kim_gits_update()];
        let looking = UpdateReview {
            latest: None,
            ..review("kim:git", UpdateStage::Looking)
        };
        let page = beside(&updating(&all, &updates, &looking), ":update:kim:git");
        assert_eq!(header_of(&page).subtitle.as_deref(), Some("0.3.0"));
        assert_eq!(banner_of(&page).title, "Downloading the newest version…");
        let link = "https://github.com/kim/git/compare/aa...bb";
        let linked = UpdateReview {
            link: Some(link.to_owned()),
            ..review("kim:git", UpdateStage::AsksToUpdate)
        };
        let page = beside(&updating(&all, &updates, &linked), ":update:kim:git");
        let Some(Block::Action(action)) = page.last() else {
            panic!("a link")
        };
        assert_eq!(action.label, "See what changed on GitHub");
        assert_eq!(action.request, "mozaic:web/show");
        assert_eq!(action.payload, format!(r#"{{"url":"{link}"}}"#));
    }

    #[test]
    fn an_update_of_what_isnt_listed_has_its_page_and_leads_back_to_all_of_them() {
        let all = [kim_git()];
        let gone = UpdateReview {
            have: String::new(),
            latest: None,
            ..review("jar", UpdateStage::Failed)
        };
        let page = beside(&updating(&all, &[], &gone), ":update:jar");
        assert!(matches!(&page[0], Block::Back(back) if back.label == "All extensions"));
        assert_eq!(header_of(&page).title, "Update jar");
        assert_eq!(header_of(&page).subtitle, None);
        assert_eq!(banner_of(&page).title, "Couldn't update jar");
    }

    #[test]
    fn what_building_an_update_misses_takes_the_banners_place_until_it_is_there() {
        let all = [kim_git()];
        let updates = [kim_gits_update()];
        let title = |stage: UpdateStage, needs_tools: bool, missing: &[&str]| {
            let review = UpdateReview {
                needs_tools,
                ..review("kim:git", stage)
            };
            let tools = lacking(missing);
            let known = Known {
                tools: Some(&tools),
                ..updating(&all, &updates, &review)
            };
            let page = beside(&known, ":update:kim:git");
            let banner = banner_of(&page).clone();
            assert_eq!(banners(&page).len(), 1);
            banner
        };
        let offer = title(UpdateStage::AsksToBuild, true, &["Rust"]);
        assert_eq!(offer.title, "Building this extension needs Rust");
        let not_now = offer.actions.last().unwrap();
        assert_eq!(not_now.label, "Not now");
        assert_eq!(not_now.payload, r#"{"pkg":"kim:git"}"#);
        for (stage, needs_tools, missing, says) in [
            (
                UpdateStage::AsksToBuild,
                true,
                &[][..],
                "Ready to build 0.4.0",
            ),
            (
                UpdateStage::AsksToBuild,
                false,
                &["Rust"],
                "Ready to build 0.4.0",
            ),
            (
                UpdateStage::Failed,
                true,
                &["git"],
                "Building this extension needs more tools",
            ),
            (UpdateStage::Failed, true, &[], "Couldn't update git"),
        ] {
            assert_eq!(title(stage, needs_tools, missing).title, says);
        }
    }

    #[test]
    fn an_update_page_is_the_ordinary_page_unless_the_review_is_about_that_extension() {
        let all = [kim_git(), yours_named_kim_git()];
        let updates = [
            kim_gits_update(),
            update("kim-git", "/me/extensions/kim-git", UpdateState::Ready),
        ];
        let title = |known: &Known, asked: &str| header_of(&beside(known, asked)).title.clone();
        let review = review("kim-git", UpdateStage::AsksToUpdate);
        let reviewing = updating(&all, &updates, &review);
        assert_eq!(title(&reviewing, ":update:kim-git"), "Update kim-git");
        let ordinary = beside(&reviewing, ":update:kim:git");
        assert_eq!(header_of(&ordinary).title, "git");
        assert_eq!(banner_of(&ordinary).title, "git 0.4.0 is out");
        let unreviewed = Known {
            updates: noted(&updates),
            customizable: true,
            ..known(&all)
        };
        assert_eq!(title(&unreviewed, ":update:kim-git"), "kim-git");
        let without_devtools = Known {
            customizable: false,
            ..reviewing
        };
        assert_eq!(title(&without_devtools, ":update:kim-git"), "kim-git");
        let marked = the_listing(&section(
            &unreviewed,
            shown(Some(":update:kim:git"), &all, &[], true),
            None,
        ))
        .entries
        .iter()
        .filter(|entry| entry.current)
        .map(|entry| entry.key.clone().unwrap())
        .collect::<Vec<_>>();
        assert_eq!(marked, ["kim:git"]);
        let nowhere = section(
            &unreviewed,
            shown(Some(":update:kim:jar"), &all, &[], true),
            None,
        );
        assert!(
            !nowhere
                .iter()
                .any(|block| matches!(block, Block::Header(_)))
        );
    }

    #[test]
    fn a_fork_has_the_ordinary_page_for_the_download_under_it_and_one_that_is_off_has_its_own() {
        let fork = [kim_gits_fork()];
        let updates = [kim_gits_update()];
        let review = review("kim:git", UpdateStage::Updated);
        let under = Known {
            updates: noted(&updates),
            customizable: true,
            ..known(&fork)
        };
        assert_eq!(header_of(&beside(&under, ":update:kim:git")).title, "git");

        let all = [git()];
        let off = problems::read(&[kim_git_line(
            "it works with mozaic:agent <0.15, and 0.15.0 is running",
        )]);
        let broken = Known {
            unloaded: &off,
            ..updating(&all, &updates, &review)
        };
        let page = beside(&broken, ":update:kim:git");
        assert_eq!(header_of(&page).title, "Update git");
        let pkg = serde_json::json!({ "pkg": off[0].pkg }).to_string();
        assert_eq!(pressed(banner_of(&page)).unwrap().2, pkg);
        let ordinary = Known {
            updates: noted(&updates),
            ..broken
        };
        let page = beside(&ordinary, ":update:kim:git");
        assert_eq!(banners(&page)[0].1, off[0].title());
        assert_eq!(banners(&page).len(), 1);
        assert_eq!(pressed(banner_of(&page)).unwrap().0, "Update…");
    }

    #[test]
    fn changing_a_download_without_rust_has_a_page_too_loaded_or_not() {
        let missing = lacking(&["Rust"]);
        let there = lacking(&[]);
        let page = |all: &[Extension], tools: &BuildingToolsNoted| {
            let known = Known {
                customizable: true,
                tools: Some(tools),
                ..known(all)
            };
            beside(&known, ":tools:kim:git")
        };
        let loaded = [kim_git()];
        let blocks = page(&loaded, &missing);
        assert_eq!(header_of(&blocks).title, "git");
        assert_eq!(banner_of(&blocks).title, "Changing extensions needs Rust");
        let blocks = page(&loaded, &there);
        let again = banner_of(&blocks).primary.as_ref().unwrap();
        assert_eq!(again.request, CUSTOMIZE);
        assert_eq!(again.payload, r#"{"name":"kim:git"}"#);
        assert_eq!(again.confirm.as_deref(), Some(ASKS_TO_FORK));

        let none = [git()];
        let blocks = page(&none, &missing);
        assert_eq!(header_of(&blocks).title, "git");
        assert_eq!(banner_of(&blocks).title, "Changing extensions needs Rust");
        assert_eq!(pressed(banner_of(&page(&none, &there))), None);
        assert!(matches!(
            shown(Some(":tools:kim:git"), &none, &[], false),
            Shown::Overview
        ));
    }
}
