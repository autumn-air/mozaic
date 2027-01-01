use std::path::Path;

use mozaic_agent::{Provider, ProviderReady, SessionMeta};
use mozaic_attention::{Dismiss, DismissReply, Severity, Signal, Signals};
use mozaic_sketch::{
    Allow, Asking, Check, Choose, Close, Dismiss as DismissCard, Drawing, Drawn, Home, Keep, Key,
    LetGo, Maker, Name, Next, Noop, Note, Open, Panel, PanelPictured, PanelWanted, PanelsWanted,
    Pick, PicksSent, Pictured, PicturesWanted, Recent, RecentMenu, Remembered, See, SeePanel,
    SeeReply, Send as SendPicks, Show, ShowUnanswered, Shown, SketchChecked, SketchDrawn,
    SketchKept, SketchLetGo, SketchMade, SketchMoved, SketchOpened, SketchPictures, Sketches,
    SketchesListed, StateChanged, StateValue, Step, Sweep, Wanted,
};
use mozaic_terminal::{SessionReason, SessionStarted};
use mozaic_test::{Rig, until};
use mozaic_ui::{Block, Does, Here};
use mozaic_wit_json::WitResult;
use mozaic_workspace::{Panel as WorkspacePanel, PanelAdded, WorkspaceCreated};
use serde_json::{Value, json};

const PACKAGE: &str = "mozaic:sketch";
const CLAUDE: &str = "panel:claude";
const PANEL: &str = "panel:sketch";
const LARGEST: usize = 256 * 1024;
const MOST_BLOCKS: usize = 2_000;
const DEFAULT_FUEL: u64 = 100_000_000;
const QUICK_BUILD_FUEL: u64 = DEFAULT_FUEL * 10;

fn rig() -> Rig {
    Rig::new(&["extensions/sketch"])
}

fn rig_with_terminal() -> Rig {
    Rig::new(&["extensions/sketch", "extensions/terminal"])
}

fn all_at_once() -> &'static str {
    "[extensions.\"mozaic:sketch\"]\ndecisions = \"all-at-once\"\n"
}

fn rig_all_at_once() -> Rig {
    Rig::with_settings(&["extensions/sketch"], all_at_once())
}

fn rig_with_terminal_all_at_once() -> Rig {
    Rig::with_settings(&["extensions/sketch", "extensions/terminal"], all_at_once())
}

fn terminal_in(rig: &Rig, folder: &Path) {
    rig.log(
        CLAUDE,
        &SessionStarted {
            shell: "zsh".to_owned(),
            cwd: folder.display().to_string(),
            reason: SessionReason::Started,
        },
    );
}

fn repo_in(rig: &Rig) -> std::path::PathBuf {
    let repo = rig.dir().join("source/mozaic");
    std::fs::create_dir_all(repo.join("app")).expect("folders");
    std::fs::create_dir(repo.join(".git")).expect("a repo");
    repo
}

fn here(folders: &[&Path]) -> Here {
    Here {
        workspace: Some("w".to_owned()),
        panels: Vec::new(),
        chosen: None,
        home: rig_home(),
        folders: Some(
            folders
                .iter()
                .map(|folder| folder.display().to_string())
                .collect(),
        ),
    }
}

fn rig_home() -> String {
    "/nowhere".to_owned()
}

fn shown(rig: &Rig, path: Option<&str>, sketch: Option<&str>) -> Shown {
    let show = Show {
        path: path.map(str::to_owned),
        sketch: sketch.map(str::to_owned),
        beside: None,
    };
    match rig.request(CLAUDE, &show) {
        WitResult::Ok { value } => value,
        WitResult::Err { value } => panic!("show failed: {value}"),
    }
}

fn opened(rig: &Rig, panel: &str, path: &str) {
    let open = Open {
        path: path.to_owned(),
        maker: Some(CLAUDE.to_owned()),
        pinned: None,
    };
    assert_eq!(rig.request(panel, &open), WitResult::Ok { value: () });
}

fn drawing(rig: &Rig, panel: &str) -> Drawing {
    rig.query(panel, &Drawn {})
        .expect("the panel drew its sketch")
}

fn drawn_blocks(rig: &Rig, drawing: &Drawing) -> Vec<Block> {
    serde_json::from_str(&rig.read(&drawing.blocks.hash)).expect("the drawing decodes as blocks")
}

fn sketch_text(title: &str, blocks: &Value) -> String {
    serde_json::to_string_pretty(&json!({ "sketch": 1, "title": title, "blocks": blocks }))
        .expect("a sketch encodes")
}

fn explanation() -> String {
    sketch_text(
        "How a right-click reaches an extension",
        &json!([
            { "markdown": "A right-click asks every extension's **selection actions**." },
            { "table": { "columns": ["Step", "Where"], "rows": [["Right-click", "TextMenuHost"]] } },
            { "code": { "text": "[[selection-action]]", "language": "toml" } },
        ]),
    )
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_sketch_shown_as_json_is_saved_as_recent_and_opens_beside_the_panel_it_was_asked_on() {
    let rig = rig();
    let text = explanation();
    let shown = shown(&rig, None, Some(&text));
    assert!(shown.problems.is_empty(), "{:?}", shown.problems);
    assert!(
        shown
            .path
            .ends_with("/recent/how-a-right-click-reaches-an-extension.sketch.json"),
        "{}",
        shown.path
    );
    assert_eq!(std::fs::read_to_string(&shown.path).expect("saved"), text);
    let [wanted] = rig.shown_panels().try_into().expect("one panel shown");
    assert_eq!(wanted.kind, "mozaic:sketch");
    assert_eq!(wanted.key.as_deref(), Some(shown.path.as_str()));
    assert_eq!(wanted.beside.as_deref(), Some(CLAUDE));
    let args: Value = serde_json::from_str(&wanted.args).expect("args are JSON");
    assert_eq!(
        args,
        json!({ "path": shown.path, "maker": CLAUDE, "pinned": null })
    );

    opened(&rig, PANEL, &shown.path);
    let [opening]: [SketchOpened; 1] = rig.facts(PANEL).try_into().expect("one opened");
    assert_eq!(opening.file.home, Home::Recent);
    assert_eq!(opening.maker.as_deref(), Some(CLAUDE));
    let drawing = drawing(&rig, PANEL);
    let blocks = drawn_blocks(&rig, &drawing);
    assert!(matches!(
        blocks.as_slice(),
        [Block::Markdown { .. }, Block::Table(_), Block::Code(_)]
    ));
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    assert!(
        matches!(panel.as_slice(), [Block::Made(_), Block::Stored(stored)] if stored.content == drawing.blocks.hash)
    );
    assert_eq!(
        rig.query(PANEL, &Name {}),
        "How a right-click reaches an extension"
    );
    assert_eq!(rig.query(PANEL, &Key {}), Some(shown.path));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_sketch_shown_by_its_path_is_keyed_by_it_so_showing_it_again_brings_the_same_panel_in_front() {
    let rig = rig();
    let dir = tempfile::tempdir().expect("a temporary folder");
    let repo = dir.path().join("repo");
    let folder = repo.join(".mozaic/sketches");
    std::fs::create_dir_all(&folder).expect("folders");
    std::fs::create_dir(repo.join(".git")).expect("a repo");
    let path = folder.join("flow.sketch.json");
    std::fs::write(&path, explanation()).expect("written");
    let path = path.display().to_string();
    for _ in 0..2 {
        assert_eq!(shown(&rig, Some(&path), None).path, path);
    }
    let keys: Vec<Option<String>> = rig
        .shown_panels()
        .into_iter()
        .map(|panel| panel.key)
        .collect();
    assert_eq!(keys, [Some(path.clone()), Some(path.clone())]);
    opened(&rig, PANEL, &path);
    let [opening]: [SketchOpened; 1] = rig.facts(PANEL).try_into().expect("one opened");
    assert_eq!(opening.file.home, Home::Project);
    assert_eq!(opening.file.project, Some(repo.display().to_string()));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn what_is_wrong_with_a_sketch_is_answered_and_drawn_at_its_place() {
    let rig = rig();
    let text = sketch_text(
        "Broken",
        &json!([{ "heading": "Fine" }, { "facts": { "facts": [] } }]),
    );
    let shown = shown(&rig, None, Some(&text));
    let problems: Vec<(String, String)> = shown
        .problems
        .iter()
        .map(|problem| (problem.at.clone(), problem.message.clone()))
        .collect();
    assert_eq!(
        problems,
        [("blocks[1].facts.title".to_owned(), "missing".to_owned())]
    );
    opened(&rig, PANEL, &shown.path);
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    let [Block::Made(_), Block::Banner(banner), Block::Stored(_)] = panel.as_slice() else {
        panic!("expected a banner over the drawing, found {panel:?}");
    };
    assert_eq!(
        banner.output.as_deref(),
        Some("blocks[1].facts.title: missing")
    );
    assert!(matches!(
        drawn_blocks(&rig, &drawing(&rig, PANEL)).as_slice(),
        [Block::Heading { .. }]
    ));
    let neither = Show {
        path: None,
        sketch: None,
        beside: None,
    };
    assert!(matches!(
        rig.request(CLAUDE, &neither),
        WitResult::Err { .. }
    ));
    let relative = Show {
        path: Some("flow.sketch.json".to_owned()),
        sketch: None,
        beside: None,
    };
    assert!(matches!(
        rig.request(CLAUDE, &relative),
        WitResult::Err { .. }
    ));
}

fn faked_structure() -> String {
    sketch_text(
        "A tour",
        &json!([
            { "markdown": "**What changed:**\n\nThe banner names who is on a run." },
            { "markdown": "The page asks for open runs:" },
            { "action": { "label": "settings-page.component.ts", "request": "mozaic:file/show", "payload": {} } },
            { "code": { "text": "if (this.runProtected.length) {}" } },
        ]),
    )
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn design_notes_are_answered_after_problems_and_draw_no_banner() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&faked_structure()));
    let said: Vec<(&str, &str)> = shown
        .problems
        .iter()
        .map(|problem| (problem.at.as_str(), &problem.message[..30]))
        .collect();
    assert_eq!(
        said,
        [
            ("blocks[0].markdown", "design: a bold first line stan"),
            ("blocks[1] to blocks[3]", "design: a sentence, a button n"),
            ("blocks[3].code.language", "design: a code block with no l"),
        ]
    );
    opened(&rig, PANEL, &shown.path);
    let [checked]: [SketchChecked; 1] = rig.facts(PANEL).try_into().expect("one check");
    assert_eq!(checked.notes.len(), 3);
    assert!(!checked.notes[0].message.starts_with("design:"));
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    assert!(
        matches!(panel.as_slice(), [Block::Made(_), Block::Stored(_)]),
        "the design notes are for the agent only, found {panel:?}"
    );

    std::fs::write(&shown.path, explanation()).expect("saved again");
    until("the sketch to be checked again", || {
        (rig.facts::<SketchChecked>(PANEL).len() == 2).then_some(())
    });
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    assert!(
        matches!(panel.as_slice(), [Block::Made(_), Block::Stored(_)]),
        "{panel:?}"
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn checking_a_sketch_answers_its_problems_and_design_notes_without_showing_it() {
    let rig = rig();
    let text = sketch_text(
        "Checked",
        &json!([{ "facts": { "facts": [] } }, { "code": { "text": "ls" } }]),
    );
    let check = |path: Option<String>, sketch: Option<String>| {
        rig.request(PACKAGE, &Check { path, sketch })
    };
    let WitResult::Ok { value: problems } = check(None, Some(text.clone())) else {
        panic!("the check failed");
    };
    let places: Vec<&str> = problems.iter().map(|problem| problem.at.as_str()).collect();
    assert_eq!(places, ["blocks[0].facts.title", "blocks[1].code.language"]);
    assert!(problems[1].message.starts_with("design: "));
    assert!(rig.shown_panels().is_empty());
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("checked.sketch.json");
    std::fs::write(&path, &text).expect("written");
    assert_eq!(
        check(Some(path.display().to_string()), None),
        WitResult::Ok { value: problems }
    );
    assert!(matches!(check(None, None), WitResult::Err { .. }));
    assert!(matches!(
        check(Some("checked.sketch.json".to_owned()), Some(text)),
        WitResult::Err { .. }
    ));
}

fn options_sketch(repo: &Path) -> String {
    let folder = repo.join(".mozaic/sketches");
    std::fs::create_dir_all(folder.join("mocks")).expect("folders");
    std::fs::write(folder.join("mocks/banner.png"), PNG).expect("a png");
    pictures_sketch(
        repo,
        "options.sketch.json",
        &json!([
            { "heading": "1. Where the notes show" },
            { "options": { "state": "where", "label": "Notes", "recommended": "both", "built": "reply", "options": [
                { "value": "both", "label": "Banner and reply", "pros": ["Seen"], "picture": { "path": "mocks/banner.png", "alt": "A banner" } },
                { "value": "reply", "label": "Only the reply", "picture": { "path": "mocks/missing.png", "alt": "Nothing" } }
            ] } },
        ]),
    )
}

fn options_in(blocks: &[Block]) -> Option<&mozaic_ui::Options> {
    blocks.iter().find_map(|block| match block {
        Block::Options(options) => Some(options),
        _ => None,
    })
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn an_options_question_draws_its_cards_with_their_pictures() {
    let rig = rig_all_at_once();
    let repo = repo_in(&rig);
    let path = options_sketch(&repo);
    let shown = shown(&rig, Some(&path), None);
    let places: Vec<&str> = shown
        .problems
        .iter()
        .map(|problem| problem.at.as_str())
        .collect();
    assert_eq!(places, ["blocks[1].options.options[1].picture.path"]);
    opened(&rig, PANEL, &path);
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    let options = options_in(&blocks).expect("the options are drawn");
    assert_eq!(options.chosen.as_deref(), Some("both"));
    assert_eq!(options.recommended.as_deref(), Some("both"));
    assert_eq!(options.built.as_deref(), Some("reply"));
    assert!(options.sent.is_some());
    let png = rig.put("sketch-image", PNG);
    let drawn = options.options[0]
        .picture
        .as_ref()
        .and_then(|picture| picture.content.as_deref());
    assert_eq!(drawn, Some(png.hash.as_str()));
    assert!(options.options[1].picture.is_none());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn an_options_question_asked_one_at_a_time_shows_its_cards_not_a_list() {
    let rig = rig();
    let repo = repo_in(&rig);
    let path = options_sketch(&repo);
    opened(&rig, PANEL, &path);
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert!(options_in(&blocks).is_some(), "{blocks:?}");
    assert!(!blocks.iter().any(|block| matches!(block, Block::Picks(_))));
}

fn seen_with(rig: &Rig, path: &str, canvas: Option<&str>, narrow: Option<&str>) -> SeeReply {
    seen_asking(rig, path, path, canvas, narrow, None)
}

fn seen_asking(
    rig: &Rig,
    asked: &str,
    path: &str,
    canvas: Option<&str>,
    narrow: Option<&str>,
    why: Option<&str>,
) -> SeeReply {
    let see = See {
        path: asked.to_owned(),
    };
    let pictured = Pictured {
        path: path.to_owned(),
        canvas: canvas.map(str::to_owned),
        narrow: narrow.map(str::to_owned),
        why: why.map(str::to_owned),
    };
    let (seen, taken) = rig.request_answered_after::<_, PicturesWanted, _>(
        (CLAUDE, &see),
        PACKAGE,
        (PACKAGE, &pictured),
    );
    assert_eq!(taken, WitResult::Ok { value: () });
    seen
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn seeing_a_sketch_answers_the_pictures_the_window_takes_of_its_panel() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&explanation()));
    let see = See {
        path: shown.path.clone(),
    };
    let WitResult::Err { value } = rig.request(CLAUDE, &see) else {
        panic!("a sketch no panel shows can't be pictured");
    };
    assert!(value.starts_with("no panel shows"), "{value}");

    opened(&rig, PANEL, &shown.path);
    let seen = seen_with(
        &rig,
        &shown.path,
        Some("/pictures/wide.png"),
        Some("/pictures/narrow.png"),
    );
    assert_eq!(
        seen,
        WitResult::Ok {
            value: SketchPictures {
                canvas: Some("/pictures/wide.png".to_owned()),
                narrow: Some("/pictures/narrow.png".to_owned()),
            }
        }
    );
    assert!(rig.query(PACKAGE, &Wanted {}).is_empty());

    let WitResult::Err { value } = seen_with(&rig, &shown.path, None, None) else {
        panic!("the window took no pictures");
    };
    assert!(value.contains("couldn't take pictures"), "{value}");
}

fn panel_seen_with(
    rig: &Rig,
    panel: &str,
    width: Option<u32>,
    picture: Option<&str>,
) -> WitResult<String, String> {
    panel_seen_asking(rig, panel, panel, width, picture, None)
}

fn panel_seen_asking(
    rig: &Rig,
    asked: &str,
    panel: &str,
    width: Option<u32>,
    picture: Option<&str>,
    why: Option<&str>,
) -> WitResult<String, String> {
    let see = SeePanel {
        panel: asked.to_owned(),
        width,
    };
    let pictured = PanelPictured {
        panel: panel.to_owned(),
        width,
        picture: picture.map(str::to_owned),
        why: why.map(str::to_owned),
    };
    let (seen, taken) = rig.request_answered_after::<_, PanelWanted, _>(
        (CLAUDE, &see),
        PACKAGE,
        (PACKAGE, &pictured),
    );
    assert_eq!(taken, WitResult::Ok { value: () });
    seen
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn seeing_a_panel_answers_the_picture_the_window_takes_of_it() {
    let rig = rig();
    let WitResult::Err { value } = rig.request(
        CLAUDE,
        &SeePanel {
            panel: " ".to_owned(),
            width: None,
        },
    ) else {
        panic!("no panel is named");
    };
    assert!(value.contains("name a panel"), "{value}");

    assert_eq!(
        panel_seen_with(
            &rig,
            "app:mozaic:extensions",
            Some(400),
            Some("/pictures/apps.png")
        ),
        WitResult::Ok {
            value: "/pictures/apps.png".to_owned()
        }
    );
    assert!(rig.query(PACKAGE, &PanelsWanted {}).is_empty());

    let WitResult::Err { value } = panel_seen_with(&rig, "panel:nowhere", None, None) else {
        panic!("the window took no picture");
    };
    assert!(value.contains("couldn't take a picture"), "{value}");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_sketch_is_seen_by_its_panels_id_or_its_files_name_as_well_as_its_path() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&explanation()));
    opened(&rig, PANEL, &shown.path);
    let file = Path::new(&shown.path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let name = file.trim_end_matches(".sketch.json").to_owned();
    for asked in [PANEL, "sketch", &file, &name] {
        let seen = seen_asking(&rig, asked, &shown.path, Some("/wide.png"), None, None);
        assert!(matches!(seen, WitResult::Ok { .. }), "{asked}: {seen:?}");
    }
    for asked in [PANEL, "sketch", &file, &shown.path] {
        let seen = panel_seen_asking(&rig, asked, PANEL, None, Some("/panel.png"), None);
        assert!(matches!(seen, WitResult::Ok { .. }), "{asked}: {seen:?}");
    }
    let WitResult::Err { value } = rig.request(
        CLAUDE,
        &See {
            path: "nothing-like-it".to_owned(),
        },
    ) else {
        panic!("no open sketch has that name");
    };
    assert!(value.contains("full path or its panel's id"), "{value}");
    assert!(value.contains(&shown.path), "{value}");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn why_the_window_took_no_picture_is_what_the_agent_hears() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&explanation()));
    opened(&rig, PANEL, &shown.path);
    let why = "The window gave back an empty picture";
    let failed = WitResult::Err {
        value: why.to_owned(),
    };
    assert_eq!(
        seen_asking(&rig, &shown.path, &shown.path, None, None, Some(why)),
        failed
    );
    assert_eq!(
        panel_seen_asking(&rig, PANEL, PANEL, None, None, Some(why)),
        WitResult::Err {
            value: why.to_owned()
        }
    );
}

fn largest() -> String {
    let block = |index: usize| match index % 4 {
        0 => {
            json!({ "markdown": format!("Step {index}: the reactor reads the file, expands it, and keeps it.") })
        }
        1 => {
            json!({ "facts": { "title": "Ports", "facts": [{ "label": "web", "value": "4201" }] } })
        }
        2 => {
            json!({ "table": { "columns": ["A", "B"], "rows": [["one", "two"], ["three", "four"]] } })
        }
        _ => json!({ "id": format!("row-{index}"), "row": { "label": "A row", "tone": "ok" } }),
    };
    let compact = |blocks: &[Value]| json!({ "title": "Largest", "blocks": blocks }).to_string();
    let mut blocks: Vec<Value> = (0..MOST_BLOCKS).map(block).collect();
    let padding = LARGEST.saturating_sub(compact(&blocks).len() + 64);
    blocks[0] = json!({ "markdown": "x".repeat(padding) });
    let text = compact(&blocks);
    assert!(
        text.len() <= LARGEST && text.len() > LARGEST - 1024,
        "{}",
        text.len()
    );
    text
}

fn largest_budget() -> u64 {
    if mozaic_test::quick_build() {
        QUICK_BUILD_FUEL
    } else {
        DEFAULT_FUEL
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn the_largest_sketch_draws_within_a_third_of_sketchs_budget() {
    let rig = Rig::with_settings(
        &["extensions/sketch"],
        &format!(
            "[folds.\"mozaic:sketch\"]\ncall-fuel = {}\n",
            largest_budget()
        ),
    );
    let text = largest();
    let shown = shown(&rig, None, Some(&text));
    assert!(
        shown
            .problems
            .iter()
            .all(|problem| problem.message.starts_with("design: ")),
        "{:?}",
        shown.problems
    );
    opened(&rig, PANEL, &shown.path);
    assert_eq!(drawn_blocks(&rig, &drawing(&rig, PANEL)).len(), MOST_BLOCKS);
}

fn saved_again(path: &Path, text: &str) {
    let swapped = path.with_extension("json.tmp");
    std::fs::write(&swapped, text).expect("written");
    std::fs::rename(&swapped, path).expect("swapped in");
}

#[test]
#[ignore = "watches the real filesystem through FSEvents, which the real tier runs"]
fn saving_the_file_draws_it_again_and_broken_json_keeps_what_was_drawn() {
    let rig = rig();
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("flow.sketch.json");
    std::fs::write(&path, explanation()).expect("written");
    let shown_path = path.display().to_string();
    opened(&rig, PANEL, &shown_path);
    let first = drawing(&rig, PANEL);

    let more = sketch_text(
        "How a right-click reaches an extension",
        &json!([{ "heading": "One more row" }, { "markdown": "Drawn again." }]),
    );
    saved_again(&path, &more);
    let again = rig.wait_for(PANEL, |drawn: &SketchDrawn| {
        drawn.drawing.revision != first.revision
    });
    assert!(again.drawing.problems.is_empty());
    assert!(matches!(
        drawn_blocks(&rig, &again.drawing).as_slice(),
        [Block::Heading { .. }, Block::Markdown { .. }]
    ));

    saved_again(&path, "{ \"blocks\": [ { \"heading\": ");
    let broken = rig.wait_for(PANEL, |drawn: &SketchDrawn| {
        !drawn.drawing.problems.is_empty()
    });
    assert_eq!(broken.drawing.blocks, again.drawing.blocks);
    assert!(broken.drawing.problems[0].message.starts_with("isn't JSON"));
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    assert!(matches!(
        panel.as_slice(),
        [Block::Made(_), Block::Banner(_), Block::Stored(_)]
    ));
}

fn kept(rig: &Rig, stream: &str, path: Option<&str>) -> WitResult<String, String> {
    rig.request(
        stream,
        &Keep {
            path: path.map(str::to_owned),
        },
    )
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn keeping_a_recent_sketch_moves_it_into_the_repo_of_the_terminal_that_made_it() {
    let rig = rig_with_terminal();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo.join("app"));
    let text = explanation();
    let shown = shown(&rig, None, Some(&text));
    let [made]: [SketchMade; 1] = rig.facts(PACKAGE).try_into().expect("one made");
    assert_eq!(made.file.home, Home::Recent);
    assert_eq!(made.file.project, Some(repo.display().to_string()));
    assert_eq!(made.maker.as_deref(), Some(CLAUDE));

    opened(&rig, PANEL, &shown.path);
    let [opening]: [SketchOpened; 1] = rig.facts(PANEL).try_into().expect("one opened");
    assert_eq!(opening.file.project, Some(repo.display().to_string()));
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    let [Block::Made(bar), Block::Stored(_)] = panel.as_slice() else {
        panic!("expected the bar over the drawing, found {panel:?}");
    };
    assert!(!bar.tinted && !bar.live);
    assert_eq!(bar.maker.as_deref(), Some(CLAUDE));
    let [keep] = bar.actions.as_slice() else {
        panic!("expected Keep, found {:?}", bar.actions);
    };
    assert_eq!(keep.label, "Keep in mozaic");

    let WitResult::Ok { value: now } = kept(&rig, PANEL, Some(&shown.path)) else {
        panic!("keeping failed");
    };
    let expected = repo.join(".mozaic/sketches/how-a-right-click-reaches-an-extension.sketch.json");
    assert_eq!(now, expected.display().to_string());
    assert_eq!(std::fs::read_to_string(&expected).expect("moved"), text);
    assert!(!Path::new(&shown.path).exists());
    let [event]: [SketchKept; 1] = rig.facts(PACKAGE).try_into().expect("one kept");
    assert_eq!((event.was, event.now), (shown.path.clone(), now.clone()));
    assert!(rig.query(PACKAGE, &Recent {}).is_empty());

    let [moved]: [SketchMoved; 1] = rig.facts(PANEL).try_into().expect("one moved");
    assert_eq!(moved.file.path, now);
    assert_eq!(moved.file.home, Home::Project);
    assert_eq!(rig.query(PANEL, &Key {}), Some(now.clone()));
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    let [Block::Made(bar), Block::Stored(_)] = panel.as_slice() else {
        panic!("expected the bar over the drawing, found {panel:?}");
    };
    assert_eq!(bar.maker.as_deref(), Some(CLAUDE));
    assert!(bar.actions.is_empty());

    let listings: Vec<SketchesListed> = rig.facts(PACKAGE);
    let projects = listings
        .iter()
        .find(|listed| listed.home == Home::Project)
        .expect("the project's sketches listed");
    assert_eq!(projects.project, Some(repo.display().to_string()));
    let blocks: Vec<Block> = rig.query(
        PACKAGE,
        &Sketches {
            here: here(&[&repo.join("app")]),
        },
    );
    let Block::Listing(listing) = &blocks[1] else {
        panic!("expected a listing, found {blocks:?}");
    };
    let groups: Vec<_> = listing
        .entries
        .iter()
        .map(|entry| entry.group.clone().expect("a group"))
        .collect();
    assert_eq!(groups, ["In mozaic"]);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn keeping_never_replaces_a_sketch_already_in_the_project_or_of_a_file_that_isnt_recent() {
    let rig = rig_with_terminal();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo);
    let text = explanation();
    let first = shown(&rig, None, Some(&text)).path;
    assert!(matches!(
        kept(&rig, PACKAGE, Some(&first)),
        WitResult::Ok { .. }
    ));
    let again = shown(&rig, None, Some(&text)).path;
    assert_eq!(again, first);
    let WitResult::Err { value } = kept(&rig, PACKAGE, Some(&again)) else {
        panic!("a second keep replaced the first");
    };
    assert!(value.contains("already has a sketch"), "{value}");
    assert!(Path::new(&again).exists());
    assert_eq!(rig.query(PACKAGE, &Recent {}).len(), 1);

    let outside = rig_with_terminal();
    terminal_in(&outside, outside.dir());
    let elsewhere = outside.dir().join("loose.sketch.json");
    std::fs::write(&elsewhere, &text).expect("written");
    let WitResult::Err { value } = kept(&outside, PACKAGE, Some(&elsewhere.display().to_string()))
    else {
        panic!("kept a sketch that isn't recent");
    };
    assert!(value.contains("isn't a recent sketch"), "{value}");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn keeping_a_sketch_drawn_outside_a_repo_moves_it_to_yours_and_it_still_asks_first() {
    let rig = rig_with_terminal_all_at_once();
    terminal_in(&rig, rig.dir());
    let yours = rig.dir().join("config/sketches");
    std::fs::create_dir_all(&yours).expect("folders");
    let taken = yours.join("acting.sketch.json");
    std::fs::write(&taken, "mine").expect("written");
    let shown = shown(&rig, None, Some(&acting()));
    opened(&rig, PANEL, &shown.path);
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    let [Block::Made(bar), Block::Stored(_)] = panel.as_slice() else {
        panic!("expected the bar over the drawing, found {panel:?}");
    };
    let [keep] = bar.actions.as_slice() else {
        panic!("expected Keep, found {:?}", bar.actions);
    };
    assert_eq!(keep.label, "Keep in Yours");

    let WitResult::Ok { value: now } = kept(&rig, PANEL, None) else {
        panic!("keeping failed");
    };
    let expected = yours.join("acting-2.sketch.json");
    assert_eq!(now, expected.display().to_string());
    assert_eq!(std::fs::read_to_string(&taken).expect("left"), "mine");
    assert_eq!(std::fs::read_to_string(&expected).expect("moved"), acting());
    assert!(!Path::new(&shown.path).exists());
    assert!(rig.query(PACKAGE, &Recent {}).is_empty());
    let [moved]: [SketchMoved; 1] = rig.facts(PANEL).try_into().expect("one moved");
    assert_eq!(
        (moved.file.path.as_str(), moved.file.home),
        (now.as_str(), Home::Yours)
    );
    assert_eq!(rig.query(PANEL, &Key {}), Some(now.clone()));
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    let [Block::Made(bar), Block::Stored(_)] = panel.as_slice() else {
        panic!("expected the bar over the drawing, found {panel:?}");
    };
    assert_eq!(bar.label.as_deref(), Some("Yours"));
    assert!(bar.actions.is_empty());

    let asks = |panel: &str| requests_of(&drawn_blocks(&rig, &drawing(&rig, panel)))[0].clone();
    assert_eq!(asks(PANEL), "mozaic:sketch/press");
    opened(&rig, "panel:again", &now);
    assert_eq!(asks("panel:again"), "mozaic:sketch/press");
    let recased = yours.join("ACTING-2.sketch.json").display().to_string();
    if Path::new(&recased).exists() {
        opened(&rig, "panel:recased", &recased);
        assert_eq!(asks("panel:recased"), "mozaic:sketch/press");
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_panel_with_no_path_keeps_its_own_sketch() {
    let rig = rig_with_terminal();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo);
    let shown = shown(&rig, None, Some(&explanation()));
    opened(&rig, PANEL, &shown.path);
    let WitResult::Ok { value } = kept(&rig, PANEL, None) else {
        panic!("keeping failed");
    };
    assert!(value.starts_with(&repo.display().to_string()), "{value}");
}

fn aged(path: &str, days: u64) {
    let file = std::fs::File::options()
        .write(true)
        .open(path)
        .expect("opened");
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
    file.set_modified(then).expect("aged");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn sweeping_lets_go_of_recent_sketches_older_than_the_setting_and_of_ones_deleted_by_hand() {
    let rig = rig();
    let old = shown(
        &rig,
        None,
        Some(&sketch_text("Old", &json!([{ "heading": "a" }]))),
    )
    .path;
    let fresh = shown(
        &rig,
        None,
        Some(&sketch_text("Fresh", &json!([{ "heading": "b" }]))),
    )
    .path;
    let gone = shown(
        &rig,
        None,
        Some(&sketch_text("Gone", &json!([{ "heading": "c" }]))),
    )
    .path;
    aged(&old, 20);
    aged(&fresh, 13);
    std::fs::remove_file(&gone).expect("deleted");
    assert_eq!(rig.query(PACKAGE, &Recent {}).len(), 3);

    assert_eq!(rig.request(PACKAGE, &Sweep {}), WitResult::Ok { value: () });
    let mut let_go: Vec<String> = rig
        .facts::<SketchLetGo>(PACKAGE)
        .into_iter()
        .map(|event| event.path)
        .collect();
    let_go.sort();
    let mut expected = vec![old.clone(), gone];
    expected.sort();
    assert_eq!(let_go, expected);
    assert!(!Path::new(&old).exists());
    assert!(Path::new(&fresh).exists());
    let recent = rig.query(PACKAGE, &Recent {});
    let [only] = recent.as_slice() else {
        panic!("expected one recent sketch, found {recent:?}");
    };
    assert_eq!(only.file.path, fresh);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn letting_go_deletes_only_a_recent_sketch() {
    let rig = rig();
    let path = shown(&rig, None, Some(&explanation())).path;
    let other = rig.dir().join("mine.sketch.json");
    std::fs::write(&other, explanation()).expect("written");
    let refused = rig.request(
        PACKAGE,
        &LetGo {
            path: other.display().to_string(),
        },
    );
    assert!(matches!(refused, WitResult::Err { .. }));
    assert!(other.exists());
    let done = rig.request(PACKAGE, &LetGo { path: path.clone() });
    assert_eq!(done, WitResult::Ok { value: () });
    assert!(!Path::new(&path).exists());
    assert!(rig.query(PACKAGE, &Recent {}).is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn your_own_sketches_are_listed_and_a_plain_bar_draws_them() {
    let rig = rig();
    let yours = rig.dir().join("config/sketches");
    std::fs::create_dir_all(&yours).expect("folders");
    std::fs::write(yours.join("acme-stack.sketch.json"), explanation()).expect("written");
    std::fs::write(yours.join("notes.txt"), "not a sketch").expect("written");
    assert_eq!(rig.request(PACKAGE, &Sweep {}), WitResult::Ok { value: () });
    let listed: Vec<SketchesListed> = rig.facts(PACKAGE);
    let [listing] = listed.as_slice() else {
        panic!("expected one listing, found {listed:?}");
    };
    assert_eq!(listing.home, Home::Yours);
    let titles: Vec<&str> = listing
        .files
        .iter()
        .map(|file| file.title.as_str())
        .collect();
    assert_eq!(titles, ["Acme stack"]);

    assert_eq!(rig.request(PACKAGE, &Sweep {}), WitResult::Ok { value: () });
    assert_eq!(rig.facts::<SketchesListed>(PACKAGE).len(), 1);

    let path = yours.join("acme-stack.sketch.json").display().to_string();
    opened(&rig, PANEL, &path);
    let [opening]: [SketchOpened; 1] = rig.facts(PANEL).try_into().expect("one opened");
    assert_eq!(opening.file.home, Home::Yours);
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    let Block::Made(bar) = &panel[0] else {
        panic!("expected the bar first, found {panel:?}");
    };
    assert!(!bar.tinted);
    assert_eq!(bar.maker, None);
    assert_eq!(bar.label.as_deref(), Some("Yours"));
    assert!(bar.actions.is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn recent_sketches_in_the_palette_open_their_sketch_and_reopening_one_keeps_its_maker() {
    let rig = rig_with_terminal();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo);
    let path = shown(&rig, None, Some(&explanation())).path;
    let WitResult::Ok { value: entries } = rig.request(PACKAGE, &RecentMenu {}) else {
        panic!("the menu failed");
    };
    let [entry] = entries.as_slice() else {
        panic!("expected one entry, found {entries:?}");
    };
    assert_eq!(entry.label, "How a right-click reaches an extension");
    assert_eq!(
        entry.description.as_deref(),
        Some("Claude in mozaic · just now")
    );
    let Does::Request(sent) = &entry.does else {
        panic!("expected a request, found {:?}", entry.does);
    };
    assert_eq!(sent.request, "show");
    let payload: Value = serde_json::from_str(&sent.payload).expect("JSON");
    assert_eq!(payload, json!({ "path": path }));

    let again = Show {
        path: Some(path.clone()),
        sketch: None,
        beside: None,
    };
    let reopened = rig.request(PACKAGE, &again);
    assert!(matches!(reopened, WitResult::Ok { .. }));
    let wanted = rig.shown_panels().pop().expect("a panel shown");
    assert_eq!(wanted.beside, None);
    let args: Value = serde_json::from_str(&wanted.args).expect("args are JSON");
    assert_eq!(args["maker"], CLAUDE);
    assert_eq!(rig.query(PACKAGE, &Recent {}).len(), 1);
}

fn remembering() -> String {
    serde_json::to_string_pretty(&json!({
        "title": "Acme stack",
        "state": { "ready": ["redirect"] },
        "blocks": [
            { "picks": { "state": "ready", "label": "Ready when", "many": true, "options": [
                { "value": "redirect", "label": "Sign-in redirects" },
                { "value": "health", "label": "Health is green" },
            ] } },
            { "choice": { "state": "env", "label": "Environment", "options": [
                { "value": "dev", "label": "Dev", "blocks": [{ "text": "Local stack" }] },
                { "value": "prod", "label": "Prod", "blocks": [{ "text": "Real data" }] },
            ] } },
            { "action": { "label": "Restart finance-ui", "request": "mozaic:terminal/run",
                "payload": { "command": "acme restart finance-ui" }, "terminal": "~/source/acme/acme-stack" } },
        ],
    }))
    .expect("a sketch encodes")
}

fn picks_of(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .find_map(|block| match block {
            Block::Picks(list) => Some(list.chosen.clone()),
            _ => None,
        })
        .expect("a checklist")
}

fn chosen_of(blocks: &[Block]) -> (String, Option<String>) {
    let at = blocks
        .iter()
        .position(|block| matches!(block, Block::Choice(_)))
        .expect("a dropdown");
    let Block::Choice(choice) = &blocks[at] else {
        unreachable!("found a dropdown");
    };
    let under = match blocks.get(at + 2) {
        Some(Block::Text { value }) => Some(value.clone()),
        _ => None,
    };
    (choice.chosen.clone(), under)
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_checklist_and_a_dropdown_remember_what_you_pick_and_draw_it_again_at_once() {
    let rig = rig_all_at_once();
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    let first = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(picks_of(&first), ["redirect"]);
    assert_eq!(
        chosen_of(&first),
        ("dev".to_owned(), Some("Local stack".to_owned()))
    );
    assert!(matches!(first.last(), Some(Block::Action(_))));

    let both = Pick {
        key: "ready".to_owned(),
        values: vec!["redirect".to_owned(), "health".to_owned()],
    };
    assert_eq!(rig.request(PANEL, &both), WitResult::Ok { value: () });
    let ticked = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(picks_of(&ticked), ["redirect", "health"]);

    let prod = Choose {
        key: "env".to_owned(),
        chosen: "prod".to_owned(),
    };
    assert_eq!(rig.request(PANEL, &prod), WitResult::Ok { value: () });
    let switched = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(
        chosen_of(&switched),
        ("prod".to_owned(), Some("Real data".to_owned()))
    );
    assert_eq!(picks_of(&switched), ["redirect", "health"]);

    let facts: Vec<StateChanged> = rig.facts(PACKAGE);
    let keys: Vec<(&str, &str)> = facts
        .iter()
        .map(|fact| (fact.state.key.as_str(), fact.state.value.as_str()))
        .collect();
    assert_eq!(
        keys,
        [("ready", r#"["redirect","health"]"#), ("env", r#""prod""#)]
    );
    assert_eq!(rig.request(PANEL, &both), WitResult::Ok { value: () });
    assert_eq!(rig.facts::<StateChanged>(PACKAGE).len(), 2);
    let kept = rig.query(
        PACKAGE,
        &Remembered {
            path: shown.path.clone(),
        },
    );
    assert_eq!(kept.len(), 2);

    opened(&rig, "panel:again", &shown.path);
    let again = drawn_blocks(&rig, &drawing(&rig, "panel:again"));
    assert_eq!(picks_of(&again), ["redirect", "health"]);
    assert_eq!(chosen_of(&again).0, "prod");
}

fn acting() -> String {
    serde_json::to_string_pretty(&json!({
        "title": "Acting",
        "blocks": [
            { "action": { "label": "Switch", "request": "mozaic:git/switch-branch", "payload": { "branch": "dev" } } },
            { "action": { "label": "Show", "request": "mozaic:file/show", "payload": { "path": "/tmp/a" } } },
        ],
    }))
    .expect("a sketch encodes")
}

fn requests_of(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Action(action) => Some(action.request.clone()),
            _ => None,
        })
        .collect()
}

fn card_of(blocks: &[Block]) -> Option<String> {
    blocks.iter().find_map(|block| match block {
        Block::Banner(banner) => Some(banner.title.clone()),
        _ => None,
    })
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_button_in_a_sketch_an_agent_drew_asks_under_itself_and_cant_be_allowed_unexamined() {
    let rig = rig_all_at_once();
    let shown = shown(&rig, None, Some(&acting()));
    opened(&rig, PANEL, &shown.path);
    let first = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(
        requests_of(&first),
        ["mozaic:sketch/press", "mozaic:file/show"]
    );
    assert_eq!(card_of(&first), None);
    let Some(Block::Action(pressed)) = first.first() else {
        panic!("a button");
    };
    let relay: Value = serde_json::from_str(&pressed.payload).expect("JSON");
    let id = relay["id"].as_str().expect("an id").to_owned();

    let asking = Asking {
        id: id.clone(),
        request: "mozaic:git/switch-branch".to_owned(),
        payload: "{\"branch\":\"dev\"}".to_owned(),
        strm: None,
        what: "mozaic:git/switch-branch".to_owned(),
        detail: "Your agent drew this panel, so Mozaic asks first.".to_owned(),
    };
    assert_eq!(rig.request(PANEL, &asking), WitResult::Ok { value: () });
    let asked = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(
        card_of(&asked).as_deref(),
        Some("This panel wants to run mozaic:git/switch-branch.")
    );
    assert_eq!(
        rig.request(PANEL, &DismissCard { id: id.clone() }),
        WitResult::Ok { value: () }
    );
    assert_eq!(card_of(&drawn_blocks(&rig, &drawing(&rig, PANEL))), None);

    let nonsense = Asking {
        id: "nonsense".to_owned(),
        ..asking
    };
    assert!(matches!(
        rig.request(PANEL, &nonsense),
        WitResult::Err { .. }
    ));
    let refused = rig.request(
        PANEL,
        &Allow {
            id: "nonsense".to_owned(),
        },
    );
    assert!(matches!(refused, WitResult::Err { .. }));
    let unexamined = rig.request(PANEL, &Allow { id });
    assert!(
        matches!(unexamined, WitResult::Err { .. }),
        "{unexamined:?}"
    );
    let then = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(
        requests_of(&then),
        ["mozaic:sketch/press", "mozaic:file/show"]
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_pick_cant_remember_that_a_button_is_always_allowed() {
    let rig = rig_all_at_once();
    let first = shown(&rig, None, Some(&acting()));
    opened(&rig, PANEL, &first.path);
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    let Some(Block::Action(pressed)) = blocks.first() else {
        panic!("a button");
    };
    let relay: Value = serde_json::from_str(&pressed.payload).expect("JSON");
    let key = format!("_allowed#{}", relay["id"].as_str().expect("an id"));
    let picking = sketch_text(
        "Picks",
        &json!([{ "picks": { "state": key, "options": ["yes"] } }]),
    );
    let second = shown(&rig, None, Some(&picking));
    opened(&rig, "panel:picking", &second.path);
    let picked = rig.request(
        "panel:picking",
        &Pick {
            key,
            values: vec!["yes".to_owned()],
        },
    );
    assert!(matches!(picked, WitResult::Err { .. }), "{picked:?}");
}

fn prototype() -> String {
    serde_json::to_string_pretty(&json!({
        "title": "Sidebar",
        "blocks": [
            { "heading": "1. Layout" },
            { "text": "How apps share a sidebar" },
            { "tabs": { "state": "layout", "label": "Layout", "options": [
                { "value": "one", "label": "One at a time", "blocks": [{ "text": "One shows" }] },
                { "value": "tiled", "label": "Tiled", "blocks": [{ "text": "Tiles show" }] },
            ] } },
            { "heading": "2. Also" },
            { "picks": { "state": "also", "many": true, "options": [
                { "value": "keys", "label": "Keys", "description": "A key per button" },
            ] } },
            { "text": "That is all" },
        ],
    }))
    .expect("a sketch encodes")
}

fn texts_of(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Text { value } | Block::Markdown { value } => Some(value.clone()),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_prototype_asks_one_question_at_a_time_and_remembers_the_step_after_a_restart() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&prototype()));
    opened(&rig, PANEL, &shown.path);
    let first = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert!(matches!(first[0], Block::Tabs(_)));
    assert_eq!(texts_of(&first), ["How apps share a sidebar", "One shows"]);

    let tiled = Pick {
        key: "layout".to_owned(),
        values: vec!["tiled".to_owned()],
    };
    assert_eq!(rig.request(PANEL, &tiled), WitResult::Ok { value: () });
    let picked = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(
        texts_of(&picked),
        ["How apps share a sidebar", "Tiles show"]
    );

    let later = Step {
        chosen: "1".to_owned(),
    };
    assert_eq!(rig.request(PANEL, &later), WitResult::Ok { value: () });
    let second = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert!(texts_of(&second).is_empty());
    assert!(second.iter().any(|block| matches!(block, Block::Picks(_))));

    opened(&rig, "panel:again", &shown.path);
    let again = drawn_blocks(&rig, &drawing(&rig, "panel:again"));
    assert!(again.iter().any(|block| matches!(block, Block::Picks(_))));

    let review = Step {
        chosen: "review".to_owned(),
    };
    assert_eq!(rig.request(PANEL, &review), WitResult::Ok { value: () });
    let last = drawn_blocks(&rig, &drawing(&rig, PANEL));
    let picks: Vec<(String, String)> = last
        .iter()
        .filter_map(|block| match block {
            Block::Facts(facts) => Some(facts.facts.iter()),
            _ => None,
        })
        .flatten()
        .map(|fact| (fact.label.clone(), fact.value.clone()))
        .collect();
    assert_eq!(
        picks,
        [
            ("Layout".to_owned(), "Tiled".to_owned()),
            ("Also".to_owned(), "nothing ticked".to_owned()),
        ]
    );
    assert_eq!(texts_of(&last), ["That is all"]);

    let nowhere = Step {
        chosen: "7".to_owned(),
    };
    assert!(matches!(
        rig.request(PANEL, &nowhere),
        WitResult::Err { .. }
    ));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn next_keeps_the_option_showing_as_an_answer_and_leaves_an_answered_question_alone() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&prototype()));
    opened(&rig, PANEL, &shown.path);
    let kept = |rig: &Rig| {
        rig.query(
            PACKAGE,
            &Remembered {
                path: shown.path.clone(),
            },
        )
        .into_iter()
        .map(|value| (value.key, value.value))
        .collect::<Vec<_>>()
    };
    let next = Next {
        key: "layout".to_owned(),
        chosen: "1".to_owned(),
    };
    assert_eq!(rig.request(PANEL, &next), WitResult::Ok { value: () });
    let first = kept(&rig);
    assert!(first.contains(&("layout".to_owned(), r#""one""#.to_owned())));
    assert!(first.contains(&("layout#next".to_owned(), r#""one""#.to_owned())));
    assert!(first.contains(&("#step".to_owned(), r#""1""#.to_owned())));

    let tiled = Pick {
        key: "layout".to_owned(),
        values: vec!["tiled".to_owned()],
    };
    assert_eq!(rig.request(PANEL, &tiled), WitResult::Ok { value: () });
    assert_eq!(rig.request(PANEL, &next), WitResult::Ok { value: () });
    let later = kept(&rig);
    assert!(later.contains(&("layout".to_owned(), r#""tiled""#.to_owned())));

    let ticked = Next {
        key: "also".to_owned(),
        chosen: "review".to_owned(),
    };
    assert_eq!(rig.request(PANEL, &ticked), WitResult::Ok { value: () });
    assert!(kept(&rig).contains(&("also".to_owned(), "[]".to_owned())));

    let nowhere = Next {
        key: "layout".to_owned(),
        chosen: "9".to_owned(),
    };
    assert!(matches!(
        rig.request(PANEL, &nowhere),
        WitResult::Err { .. }
    ));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_press_in_a_sample_answers_only_a_sample() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&prototype()));
    opened(&rig, PANEL, &shown.path);
    assert_eq!(
        rig.request(PANEL, &Noop {}),
        WitResult::Err {
            value: "Only a sample".to_owned()
        }
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_prototype_made_in_a_terminal_offers_to_send_only_on_its_review() {
    let rig = rig_with_terminal();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo);
    let shown = shown(&rig, None, Some(&prototype()));
    opened(&rig, PANEL, &shown.path);
    let sends = |blocks: &[Block]| {
        blocks
            .iter()
            .filter(|block| matches!(block, Block::Primary(send) if send.request == "mozaic:sketch/send"))
            .count()
    };
    for step in ["0", "1"] {
        let moved = Step {
            chosen: step.to_owned(),
        };
        assert_eq!(rig.request(PANEL, &moved), WitResult::Ok { value: () });
        assert_eq!(
            sends(&drawn_blocks(&rig, &drawing(&rig, PANEL))),
            0,
            "step {step}"
        );
    }
    let review = Step {
        chosen: "review".to_owned(),
    };
    assert_eq!(rig.request(PANEL, &review), WitResult::Ok { value: () });
    assert_eq!(sends(&drawn_blocks(&rig, &drawing(&rig, PANEL))), 1);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_panel_with_no_picks_is_drawn_as_a_page_whatever_the_setting() {
    let rig = rig();
    let shown = shown(&rig, None, Some(&explanation()));
    opened(&rig, PANEL, &shown.path);
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert!(blocks.iter().all(|block| !matches!(block, Block::Tabs(_))));
    assert_eq!(blocks.len(), 3);
}

fn note_under(blocks: &[Block]) -> String {
    let at = blocks
        .iter()
        .position(|block| matches!(block, Block::Choice(_)))
        .expect("a dropdown");
    match blocks.get(at + 3) {
        Some(Block::Ask(ask)) if ask.label == "Note" && ask.open_lines == Some(3) => {
            ask.open_text.clone().unwrap_or_default()
        }
        other => panic!("expected a note field under the dropdown, found {other:?}"),
    }
}

fn noted(key: &str, text: &str) -> Note {
    Note {
        key: key.to_owned(),
        text: text.to_owned(),
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_note_under_a_pick_is_remembered_drawn_changed_and_taken_away() {
    let rig = rig_all_at_once();
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    let first = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(note_under(&first), "");
    assert!(first.iter().any(|block| matches!(block, Block::Ask(_))));

    let said = noted("env", "  only for terminals  ");
    assert_eq!(rig.request(PANEL, &said), WitResult::Ok { value: () });
    let with = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(note_under(&with), "only for terminals");
    let facts: Vec<StateChanged> = rig.facts(PACKAGE);
    assert_eq!(facts[0].state.key, "env#note");
    assert_eq!(facts[0].state.value, r#""only for terminals""#);

    assert_eq!(
        rig.request(PANEL, &noted("env", "")),
        WitResult::Ok { value: () }
    );
    let without = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(note_under(&without), "");

    opened(&rig, "panel:again", &shown.path);
    assert_eq!(
        note_under(&drawn_blocks(&rig, &drawing(&rig, "panel:again"))),
        ""
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_note_for_a_pick_the_file_does_not_have_or_too_long_is_refused() {
    let rig = rig_all_at_once();
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    assert!(matches!(
        rig.request(PANEL, &noted("nope", "hello")),
        WitResult::Err { .. }
    ));
    assert!(matches!(
        rig.request(PANEL, &noted("env", &"x".repeat(2_001))),
        WitResult::Err { .. }
    ));
    assert_eq!(rig.facts::<StateChanged>(PACKAGE).len(), 0);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_sketch_made_in_a_terminal_ends_with_a_button_that_sends_its_picks_to_that_agent() {
    let rig = rig_with_terminal_all_at_once();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo);
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    assert_eq!(
        rig.request(PANEL, &noted("env", "keep it")),
        WitResult::Ok { value: () }
    );
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    let [.., Block::Primary(send), Block::Action(close)] = blocks.as_slice() else {
        panic!(
            "expected Send my picks and Send and close last, found {:?}",
            blocks.last()
        );
    };
    assert_eq!(send.label, "Send my picks");
    assert_eq!(send.request, "mozaic:sketch/send");
    assert_eq!(send.payload, r#"{"close":false}"#);
    assert_eq!(send.strm, None);
    assert_eq!(close.label, "Send and close");
    assert_eq!(close.payload, r#"{"close":true}"#);
    let _ = repo;
}

const LIVE: &str = "panel:live";

fn rig_with_a_workspace_holding(terminal: &str) -> Rig {
    let rig = Rig::with_settings(
        &[
            "extensions/sketch",
            "extensions/terminal",
            "extensions/workspace",
        ],
        all_at_once(),
    );
    rig.log(
        "mozaic:workspace",
        &WorkspaceCreated {
            workspace: "w".into(),
            name: "w".into(),
            glyph: "W".into(),
            color: "blue".into(),
        },
    );
    rig.log(
        "mozaic:workspace",
        &PanelAdded {
            workspace: "w".into(),
            panel: WorkspacePanel {
                panel: terminal.into(),
                kind: "mozaic:terminal".into(),
            },
        },
    );
    let repo = repo_in(&rig);
    for terminal in [CLAUDE, terminal] {
        rig.log(
            terminal,
            &SessionStarted {
                shell: "zsh".to_owned(),
                cwd: repo.display().to_string(),
                reason: SessionReason::Started,
            },
        );
    }
    rig
}

fn send_button(rig: &Rig) -> Option<mozaic_ui::Action> {
    drawn_blocks(rig, &drawing(rig, PANEL))
        .into_iter()
        .find_map(|block| match block {
            Block::Primary(send) if send.label == "Send my picks" => Some(send),
            _ => None,
        })
}

const CLOSED_LINE: &str =
    "The terminal this sketch was made in is closed. Ask your agent to show it again.";

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn send_is_drawn_quiet_with_why_for_a_terminal_that_is_no_longer_in_any_workspace_and_does_nothing()
{
    let rig = rig_with_a_workspace_holding(LIVE);
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    let button = send_button(&rig).expect("Send my picks is still drawn");
    assert_eq!(button.emphasis, Some(mozaic_ui::Emphasis::Quiet));
    assert_eq!(button.hint.as_deref(), Some(CLOSED_LINE));
    assert!(
        drawn_blocks(&rig, &drawing(&rig, PANEL))
            .iter()
            .any(|block| matches!(block, Block::Text { value } if value == CLOSED_LINE))
    );
    let send = SendPicks { close: false };
    let WitResult::Err { value } = rig.request(PANEL, &send) else {
        panic!("the picks went to a closed terminal");
    };
    assert_eq!(value, CLOSED_LINE);
    assert!(rig.facts::<PicksSent>(PACKAGE).is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn showing_a_sketch_from_a_terminal_that_is_there_points_a_closed_maker_at_it() {
    let rig = rig_with_a_workspace_holding(LIVE);
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    let show = Show {
        path: Some(shown.path.clone()),
        sketch: None,
        beside: None,
    };
    assert!(matches!(rig.request(LIVE, &show), WitResult::Ok { .. }));
    assert_eq!(rig.query(PANEL, &Maker {}), Some(LIVE.to_owned()));
    let button = send_button(&rig).expect("Send my picks is drawn");
    assert_eq!(button.emphasis, None);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn sending_when_the_agent_cannot_take_the_picks_answers_the_problem_and_keeps_the_button() {
    let rig = rig_with_terminal_all_at_once();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo);
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    let send = SendPicks { close: true };
    assert!(matches!(rig.request(PANEL, &send), WitResult::Err { .. }));
    assert!(rig.facts::<PicksSent>(PACKAGE).is_empty());
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert!(matches!(blocks.last(), Some(Block::Action(_))));
    assert!(
        blocks
            .iter()
            .any(|block| matches!(block, Block::Primary(_)))
    );
    assert!(blocks.iter().all(|block| !matches!(block, Block::Row(_))));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_sketch_whose_terminal_is_gone_keeps_its_send_button_and_one_with_no_picks_has_none() {
    let rig = rig_all_at_once();
    let made = shown(&rig, None, Some(&remembering()));
    let open = Open {
        path: made.path.clone(),
        maker: None,
        pinned: None,
    };
    assert_eq!(rig.request(PANEL, &open), WitResult::Ok { value: () });
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert!(
        blocks
            .iter()
            .any(|block| matches!(block, Block::Primary(_)))
    );

    let rig = rig_with_terminal_all_at_once();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo);
    let plain = shown(&rig, None, Some(&explanation()));
    opened(&rig, PANEL, &plain.path);
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert!(
        blocks
            .iter()
            .all(|block| !matches!(block, Block::Primary(_)))
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_pick_the_file_does_not_offer_is_refused_and_remembers_nothing() {
    let rig = rig_all_at_once();
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    let unknown_key = Pick {
        key: "nope".to_owned(),
        values: Vec::new(),
    };
    let unknown_option = Pick {
        key: "ready".to_owned(),
        values: vec!["gone".to_owned()],
    };
    let wrong_kind = Choose {
        key: "ready".to_owned(),
        chosen: "health".to_owned(),
    };
    assert!(matches!(
        rig.request(PANEL, &unknown_key),
        WitResult::Err { .. }
    ));
    assert!(matches!(
        rig.request(PANEL, &unknown_option),
        WitResult::Err { .. }
    ));
    assert!(matches!(
        rig.request(PANEL, &wrong_kind),
        WitResult::Err { .. }
    ));
    assert!(matches!(
        rig.request(CLAUDE, &unknown_key),
        WitResult::Err { .. }
    ));
    assert_eq!(rig.facts::<StateChanged>(PACKAGE).len(), 0);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_button_for_a_terminal_that_is_not_open_is_left_out_and_the_banner_says_so() {
    let rig = rig_all_at_once();
    let shown = shown(&rig, None, Some(&remembering()));
    opened(&rig, PANEL, &shown.path);
    let drawing = drawing(&rig, PANEL);
    assert_eq!(drawing.problems.len(), 1);
    assert_eq!(drawing.problems[0].at, "blocks[2].action.terminal");
    assert!(
        drawing.problems[0]
            .message
            .starts_with("no terminal is open in ~/source/acme/acme-stack")
    );
    assert!(shown.problems.is_empty());
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    assert!(matches!(
        panel.as_slice(),
        [Block::Made(_), Block::Banner(_), Block::Stored(_)]
    ));
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nthe rest of a render";
const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"/>";

fn pictures_sketch(repo: &Path, name: &str, blocks: &Value) -> String {
    let folder = repo.join(".mozaic/sketches");
    std::fs::create_dir_all(&folder).expect("folders");
    let path = folder.join(name);
    std::fs::write(&path, sketch_text("Pictures", blocks)).expect("written");
    path.display().to_string()
}

fn images_of(blocks: &[Block]) -> Vec<&mozaic_ui::Image> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Image(image) => Some(image),
            _ => None,
        })
        .collect()
}

fn problems_of(drawing: &Drawing) -> Vec<(String, String)> {
    drawing
        .problems
        .iter()
        .map(|problem| (problem.at.clone(), problem.message.clone()))
        .collect()
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_sketch_shows_pictures_from_its_folder_and_its_project_through_the_content_store() {
    let rig = rig();
    let repo = repo_in(&rig);
    let folder = repo.join(".mozaic/sketches");
    std::fs::create_dir_all(folder.join("shots")).expect("folders");
    std::fs::write(folder.join("shots/bar.png"), PNG).expect("a png");
    std::fs::create_dir_all(repo.join("docs")).expect("folders");
    std::fs::write(repo.join("docs/flow.svg"), SVG).expect("an svg");
    let full = repo.join("docs/flow.svg").display().to_string();
    let path = pictures_sketch(
        &repo,
        "pictures.sketch.json",
        &json!([
            { "heading": "Two renders" },
            { "image": { "path": "shots/bar.png", "alt": "The sketch bar", "caption": "Tinted", "width": 480 } },
            { "image": { "path": "../../docs/flow.svg", "alt": "The flow" } },
            { "image": { "path": full, "alt": "The flow again", "caption": "By full path" } },
        ]),
    );
    let shown = shown(&rig, Some(&path), None);
    assert!(shown.problems.is_empty(), "{:?}", shown.problems);
    opened(&rig, PANEL, &path);
    let drawing = drawing(&rig, PANEL);
    assert!(drawing.problems.is_empty(), "{:?}", drawing.problems);
    let blocks = drawn_blocks(&rig, &drawing);
    let images = images_of(&blocks);
    assert_eq!(images.len(), 3);
    let png = rig.put("sketch-image", PNG);
    let svg = rig.put("sketch-image", SVG.as_bytes());
    assert_eq!(images[0].alt, "The sketch bar");
    assert_eq!(images[0].caption.as_deref(), Some("Tinted"));
    assert_eq!(images[0].width, Some(480));
    assert_eq!(images[0].content.as_deref(), Some(png.hash.as_str()));
    assert_eq!(images[0].format, Some(mozaic_ui::ImageFormat::Png));
    assert_eq!(images[1].content.as_deref(), Some(svg.hash.as_str()));
    assert_eq!(images[1].format, Some(mozaic_ui::ImageFormat::Svg));
    assert_eq!(images[2].content, images[1].content);
    assert_eq!(rig.read(&svg.hash), SVG);
    assert!(images.iter().all(|image| image.load.is_none()));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_picture_outside_its_folder_and_project_missing_too_big_or_not_a_picture_is_named_in_the_banner()
 {
    let rig = rig();
    let repo = repo_in(&rig);
    let folder = repo.join(".mozaic/sketches");
    std::fs::create_dir_all(&folder).expect("folders");
    let elsewhere = rig.dir().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("folders");
    std::fs::write(elsewhere.join("secret.png"), PNG).expect("a png");
    std::fs::write(folder.join("fine.png"), PNG).expect("a png");
    std::fs::write(folder.join("page.png"), "<html>not a picture</html>").expect("a page");
    std::fs::write(folder.join("huge.png"), vec![0_u8; (5 << 20) + 1]).expect("a big file");
    let outside = elsewhere.join("secret.png").display().to_string();
    let path = pictures_sketch(
        &repo,
        "wrong.sketch.json",
        &json!([
            { "image": { "path": "fine.png", "alt": "Fine" } },
            { "image": { "path": "../../../elsewhere/secret.png", "alt": "Outside" } },
            { "image": { "path": outside, "alt": "Outside by full path" } },
            { "image": { "path": "gone.png", "alt": "Gone" } },
            { "image": { "path": "huge.png", "alt": "Huge" } },
            { "image": { "path": "page.png", "alt": "Not a picture" } },
            { "image": { "path": "fine.png" } },
        ]),
    );
    let shown = shown(&rig, Some(&path), None);
    let said = |problems: &[mozaic_sketch::Problem]| -> Vec<(String, String)> {
        problems
            .iter()
            .map(|problem| (problem.at.clone(), problem.message.clone()))
            .collect()
    };
    assert_eq!(
        said(&shown.problems)
            .iter()
            .map(|(at, _)| at.as_str())
            .collect::<Vec<_>>(),
        [
            "blocks[6].image.alt",
            "blocks[1].image.path",
            "blocks[2].image.path",
            "blocks[3].image.path",
            "blocks[4].image.path",
            "blocks[5].image.path",
        ]
    );
    opened(&rig, PANEL, &path);
    let drawing = drawing(&rig, PANEL);
    let problems = problems_of(&drawing);
    let messages: Vec<&str> = problems
        .iter()
        .map(|(_, message)| message.as_str())
        .collect();
    assert!(
        messages[1].starts_with("“../../../elsewhere/secret.png” is outside this sketch's folder")
    );
    assert!(messages[2].contains("is outside this sketch's folder and its project"));
    assert!(messages[3].starts_with("“gone.png” isn't there: "));
    assert_eq!(
        messages[4],
        "“huge.png” is 5.0 MB, and a picture in a sketch is at most 5 MB"
    );
    assert_eq!(
        messages[5],
        "“page.png” isn't a PNG, JPEG, GIF, or SVG picture"
    );
    let panel: Vec<Block> = rig.query(PANEL, &Panel {});
    let [Block::Made(_), Block::Banner(banner), Block::Stored(_)] = panel.as_slice() else {
        panic!("expected a banner over the drawing, found {panel:?}");
    };
    assert!(
        banner
            .output
            .as_deref()
            .is_some_and(|output| output.contains("blocks[3].image.path: “gone.png” isn't there"))
    );
    let blocks = drawn_blocks(&rig, &drawing);
    assert_eq!(images_of(&blocks).len(), 1);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_picture_that_changes_draws_again_with_its_new_content_and_a_big_one_draws_within_budget() {
    let rig = rig();
    let repo = repo_in(&rig);
    let folder = repo.join(".mozaic/sketches");
    std::fs::create_dir_all(&folder).expect("folders");
    let mut big = PNG.to_vec();
    big.resize((5 << 20) - 16, 7);
    std::fs::write(folder.join("render.png"), &big).expect("a png");
    let path = pictures_sketch(
        &repo,
        "big.sketch.json",
        &json!([{ "image": { "path": "render.png", "alt": "A render" } }]),
    );
    opened(&rig, PANEL, &path);
    let first = drawing(&rig, PANEL);
    assert!(first.problems.is_empty(), "{:?}", first.problems);
    let blocks = drawn_blocks(&rig, &first);
    let before = images_of(&blocks)[0].content.clone();
    assert_eq!(
        before.as_deref(),
        Some(rig.put("sketch-image", &big).hash.as_str())
    );

    std::fs::write(folder.join("render.png"), PNG).expect("a new png");
    opened(&rig, PANEL, &path);
    let second = drawing(&rig, PANEL);
    let blocks = drawn_blocks(&rig, &second);
    assert_ne!(images_of(&blocks)[0].content, before);
    assert_eq!(
        images_of(&blocks)[0].content.as_deref(),
        Some(rig.put("sketch-image", PNG).hash.as_str())
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_recent_sketch_may_show_pictures_from_the_project_of_the_terminal_that_made_it() {
    let rig = rig_with_terminal();
    let repo = repo_in(&rig);
    terminal_in(&rig, &repo.join("app"));
    std::fs::create_dir_all(repo.join("shots")).expect("folders");
    std::fs::write(repo.join("shots/bar.png"), PNG).expect("a png");
    let elsewhere = rig.dir().join("elsewhere.png");
    std::fs::write(&elsewhere, PNG).expect("a png");
    let inside = repo.join("shots/bar.png").display().to_string();
    let text = sketch_text(
        "From a terminal",
        &json!([
            { "image": { "path": inside, "alt": "In the project" } },
            { "image": { "path": elsewhere.display().to_string(), "alt": "Outside it" } },
        ]),
    );
    let shown = shown(&rig, None, Some(&text));
    let said: Vec<&str> = shown
        .problems
        .iter()
        .map(|problem| problem.at.as_str())
        .collect();
    assert_eq!(said, ["blocks[1].image.path"]);
    opened(&rig, PANEL, &shown.path);
    let drawing = drawing(&rig, PANEL);
    let blocks = drawn_blocks(&rig, &drawing);
    assert_eq!(images_of(&blocks).len(), 1);
    assert_eq!(problems_of(&drawing).len(), 1);
}

const AGENT: &str = "terminal:a";
const ATTENTION: &str = "mozaic:attention";

fn rig_asking() -> Rig {
    let rig = Rig::with_settings(
        &[
            "extensions/sketch",
            "extensions/terminal",
            "extensions/attention",
            "extensions/agent",
        ],
        "",
    );
    rig.log(
        "mozaic:agent",
        &ProviderReady {
            provider: Provider {
                provider: "claude".into(),
                name: "Claude".into(),
                program: "claude-agent-acp".into(),
                args: Vec::new(),
                env: Vec::new(),
                agent_version: "2.1.308".into(),
                adapter_version: Some("0.94.0".into()),
                adapter: None,
                meta: Some(SessionMeta {
                    allowed_tools: ["claudeCode", "options", "allowedTools"]
                        .map(Into::into)
                        .to_vec(),
                    tool_response: ["claudeCode", "toolResponse"].map(Into::into).to_vec(),
                }),
                sign_in: None,
                start_mode: None,
                fallback: false,
            },
        },
    );
    let repo = repo_in(&rig);
    rig.log(
        AGENT,
        &SessionStarted {
            shell: "zsh".to_owned(),
            cwd: repo.display().to_string(),
            reason: SessionReason::Started,
        },
    );
    rig
}

fn drawn_by_agent(rig: &Rig, sketch: &str) -> Shown {
    let show = Show {
        path: None,
        sketch: Some(sketch.to_owned()),
        beside: None,
    };
    match rig.request(AGENT, &show) {
        WitResult::Ok { value } => value,
        WitResult::Err { value } => panic!("show failed: {value}"),
    }
}

fn opened_by_agent(rig: &Rig, path: &str) {
    let open = Open {
        path: path.to_owned(),
        maker: Some(AGENT.to_owned()),
        pinned: None,
    };
    assert_eq!(rig.request(PANEL, &open), WitResult::Ok { value: () });
}

fn waiting_signal(rig: &Rig) -> Option<Signal> {
    rig.query(ATTENTION, &Signals {})
        .into_iter()
        .find(|signal| signal.source == PACKAGE)
}

fn waiting_until(rig: &Rig, what: &str, found: impl Fn(&Signal) -> bool) -> Signal {
    until(what, || waiting_signal(rig).filter(|signal| found(signal)))
}

fn gone_from_the_inbox(rig: &Rig) {
    until("the signal to go", || {
        waiting_signal(rig).is_none().then_some(())
    });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_prototype_shown_by_a_terminal_waits_in_the_inbox_with_its_questions_and_a_button_that_opens_it()
 {
    let rig = rig_asking();
    let made = drawn_by_agent(&rig, &prototype());
    let signal = waiting_until(&rig, "the signal to be raised", |_| true);
    assert_eq!(signal.key, made.path);
    assert_eq!(signal.severity, Severity::Warn);
    assert_eq!(signal.title, "Sidebar · 2 questions waiting");
    assert_eq!(signal.panel.as_deref(), Some(AGENT));
    let [open] = signal.actions.as_slice() else {
        panic!("expected one button, found {:?}", signal.actions);
    };
    assert_eq!(open.label, "Open");
    assert_eq!(open.strm, AGENT);
    assert_eq!(open.request, "mozaic:sketch/show-unanswered");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_sketch_with_no_questions_or_no_terminal_that_made_it_waits_for_nothing() {
    let rig = rig_asking();
    drawn_by_agent(&rig, &explanation());
    let loose = Rig::new(&[
        "extensions/sketch",
        "extensions/attention",
        "extensions/terminal",
    ]);
    let made = shown(&loose, None, Some(&prototype()));
    opened(&loose, PANEL, &made.path);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(waiting_signal(&rig).is_none());
    assert!(waiting_signal(&loose).is_none());
}

fn pick_one(rig: &Rig, key: &str, value: &str) {
    let pick = Pick {
        key: key.to_owned(),
        values: vec![value.to_owned()],
    };
    assert_eq!(rig.request(PANEL, &pick), WitResult::Ok { value: () });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn picking_updates_how_many_are_answered_and_a_dismissed_signal_stays_dismissed() {
    let rig = rig_asking();
    let path = drawn_by_agent(&rig, &prototype()).path;
    opened_by_agent(&rig, &path);
    waiting_until(&rig, "the signal", |_| true);
    pick_one(&rig, "layout", "tiled");
    waiting_until(&rig, "one answered", |signal| {
        signal.title == "Sidebar · 2 questions waiting · 1 of 2 answered"
    });
    let dismissed = Dismiss {
        source: PACKAGE.to_owned(),
        key: path.clone(),
    };
    assert_eq!(
        rig.request(ATTENTION, &dismissed),
        DismissReply::Ok { value: () }
    );
    gone_from_the_inbox(&rig);
    pick_one(&rig, "layout", "one");
    let key = Pick {
        key: "also".to_owned(),
        values: vec!["keys".to_owned()],
    };
    assert_eq!(rig.request(PANEL, &key), WitResult::Ok { value: () });
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(waiting_signal(&rig).is_none());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn the_button_opens_the_sketch_at_its_first_unanswered_question_or_its_review() {
    let rig = rig_asking();
    let path = drawn_by_agent(&rig, &prototype()).path;
    opened_by_agent(&rig, &path);
    pick_one(&rig, "layout", "tiled");
    let open = ShowUnanswered { path: path.clone() };
    let reply = rig.request(AGENT, &open);
    assert!(matches!(reply, WitResult::Ok { .. }), "{reply:?}");
    let remembered = rig.query(PACKAGE, &Remembered { path: path.clone() });
    let step = |remembered: &[StateValue]| {
        remembered
            .iter()
            .find(|value| value.key == "#step")
            .map(|value| value.value.clone())
    };
    assert_eq!(step(&remembered).as_deref(), Some(r#""1""#));
    let key = Pick {
        key: "also".to_owned(),
        values: vec!["keys".to_owned()],
    };
    assert_eq!(rig.request(PANEL, &key), WitResult::Ok { value: () });
    assert!(matches!(
        rig.request(AGENT, &ShowUnanswered { path: path.clone() }),
        WitResult::Ok { .. }
    ));
    let remembered = rig.query(PACKAGE, &Remembered { path });
    assert_eq!(step(&remembered).as_deref(), Some(r#""review""#));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn sending_the_picks_clears_the_signal_and_a_later_send_does_not_bring_it_back() {
    let rig = rig_asking();
    let path = drawn_by_agent(&rig, &prototype()).path;
    opened_by_agent(&rig, &path);
    waiting_until(&rig, "the signal", |_| true);
    pick_one(&rig, "layout", "tiled");
    let send = SendPicks { close: false };
    assert_eq!(rig.request(PANEL, &send), WitResult::Ok { value: () });
    gone_from_the_inbox(&rig);
    pick_one(&rig, "layout", "one");
    assert_eq!(rig.request(PANEL, &send), WitResult::Ok { value: () });
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(waiting_signal(&rig).is_none());
    assert_eq!(rig.facts::<PicksSent>(PACKAGE).len(), 2);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn letting_go_of_a_recent_sketch_lets_its_signal_go() {
    let rig = rig_asking();
    let path = drawn_by_agent(&rig, &prototype()).path;
    waiting_until(&rig, "the signal", |_| true);
    assert_eq!(
        rig.request(PACKAGE, &LetGo { path }),
        WitResult::Ok { value: () }
    );
    gone_from_the_inbox(&rig);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn keeping_a_sketch_that_waits_moves_its_signal_to_where_it_went() {
    let rig = rig_asking();
    let path = drawn_by_agent(&rig, &prototype()).path;
    waiting_until(&rig, "the signal", |_| true);
    let to = match rig.request(
        AGENT,
        &Keep {
            path: Some(path.clone()),
        },
    ) {
        WitResult::Ok { value } => value,
        WitResult::Err { value } => panic!("keep failed: {value}"),
    };
    let moved = waiting_until(&rig, "the signal under its new path", |signal| {
        signal.key == to
    });
    assert_eq!(moved.title, "Sidebar · 2 questions waiting");
    until("the old signal to go", || {
        let all = rig.query(ATTENTION, &Signals {});
        (all.len() == 1).then_some(())
    });
}

fn prototype_of_places() -> String {
    json!({
        "kind": "extension-prototype",
        "title": "Port chips",
        "icon": "server",
        "places": [
            { "in": "panel", "blocks": [{ "text": "web on 4201" }] },
            { "in": "rail", "title": "Ports", "side": "left", "blocks": [{ "text": "web" }] },
            { "in": "inbox", "title": "web stopped listening", "severity": "warn" },
        ],
    })
    .to_string()
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn showing_a_prototype_opens_its_panel_and_rail_app_and_raises_its_stand_in_line() {
    let rig = rig_asking();
    let shown = drawn_by_agent(&rig, &prototype_of_places());
    assert!(shown.problems.is_empty(), "{:?}", shown.problems);
    let wanted = rig.shown_panels();
    let keys: Vec<Option<String>> = wanted.iter().map(|panel| panel.key.clone()).collect();
    assert_eq!(
        keys,
        [
            Some(format!("{}#place-0", shown.path)),
            Some(format!("{}#place-1", shown.path)),
        ]
    );
    let args: Value = serde_json::from_str(&wanted[0].args).expect("args are JSON");
    assert_eq!(args["maker"], AGENT);
    until("the prototype's stand-in Inbox line", || {
        let ours: Vec<Signal> = rig
            .query(ATTENTION, &Signals {})
            .into_iter()
            .filter(|signal| signal.source == PACKAGE)
            .collect();
        (ours.len() == 1).then_some(ours)
    });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_prototype_place_draws_only_its_blocks_under_a_prototype_name_and_bar() {
    let rig = rig_asking();
    let path = drawn_by_agent(&rig, &prototype_of_places()).path;
    let address = format!("{path}#place-1");
    let open = Open {
        path: address,
        maker: Some(AGENT.to_owned()),
        pinned: None,
    };
    assert_eq!(rig.request(PANEL, &open), WitResult::Ok { value: () });
    assert_eq!(
        rig.query(PANEL, &mozaic_sketch::Name {}),
        "Ports · Prototype"
    );
    let blocks = drawn_blocks(&rig, &drawing(&rig, PANEL));
    assert_eq!(texts_of(&blocks), ["web"]);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn drop_it_tells_the_agent_and_clears_the_stand_in_line() {
    let rig = rig_asking();
    let path = drawn_by_agent(&rig, &prototype_of_places()).path;
    until("the line", || {
        (rig.query(ATTENTION, &Signals {}).len() == 1).then_some(())
    });
    let drop = mozaic_sketch::DropPrototype { path };
    assert_eq!(rig.request(PACKAGE, &drop), WitResult::Ok { value: () });
    until("the lines to clear", || {
        rig.query(ATTENTION, &Signals {}).is_empty().then_some(())
    });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_rail_place_is_docked_in_its_sidebar_once_its_panel_is_open() {
    let rig = Rig::with_settings(
        &[
            "extensions/sketch",
            "extensions/terminal",
            "extensions/workspace",
            "extensions/canvas",
        ],
        all_at_once(),
    );
    rig.log(
        "mozaic:workspace",
        &WorkspaceCreated {
            workspace: "w".into(),
            name: "w".into(),
            glyph: "W".into(),
            color: "blue".into(),
        },
    );
    let path = {
        let show = Show {
            path: None,
            sketch: Some(prototype_of_places()),
            beside: None,
        };
        match rig.request(CLAUDE, &show) {
            WitResult::Ok { value } => value.path,
            WitResult::Err { value } => panic!("show failed: {value}"),
        }
    };
    let open = Open {
        path: format!("{path}#place-1"),
        maker: Some(CLAUDE.to_owned()),
        pinned: None,
    };
    assert_eq!(rig.request(PANEL, &open), WitResult::Ok { value: () });
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert!(
        rig.query("mozaic:workspace", &mozaic_canvas::Docked {})
            .panels
            .is_empty(),
        "docked before its panel was in a workspace"
    );
    rig.log(
        "mozaic:workspace",
        &PanelAdded {
            workspace: "w".into(),
            panel: WorkspacePanel {
                panel: PANEL.into(),
                kind: "mozaic:sketch".into(),
            },
        },
    );
    let docked = until("the rail app to be docked", || {
        let docking = rig.query("mozaic:workspace", &mozaic_canvas::Docked {});
        (!docking.panels.is_empty()).then_some(docking)
    });
    assert_eq!(docked.panels[0].panel, PANEL);
    assert_eq!(docked.panels[0].kind, "mozaic:sketch");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn showing_a_prototype_again_closes_a_place_the_file_no_longer_lists_and_its_stand_in_line() {
    let rig = Rig::with_settings(
        &[
            "extensions/sketch",
            "extensions/terminal",
            "extensions/workspace",
            "extensions/attention",
            "extensions/agent",
        ],
        all_at_once(),
    );
    rig.log(
        "mozaic:workspace",
        &WorkspaceCreated {
            workspace: "w".into(),
            name: "w".into(),
            glyph: "W".into(),
            color: "blue".into(),
        },
    );
    let file = rig.dir().join("ports.sketch.json");
    std::fs::write(&file, prototype_of_places()).expect("a file");
    let path = file.display().to_string();
    let show = || Show {
        path: Some(path.clone()),
        sketch: None,
        beside: None,
    };
    assert!(matches!(rig.request(CLAUDE, &show()), WitResult::Ok { .. }));
    let open = Open {
        path: format!("{path}#place-1"),
        maker: Some(CLAUDE.to_owned()),
        pinned: None,
    };
    assert_eq!(rig.request(PANEL, &open), WitResult::Ok { value: () });
    rig.log(
        "mozaic:workspace",
        &PanelAdded {
            workspace: "w".into(),
            panel: WorkspacePanel {
                panel: PANEL.into(),
                kind: "mozaic:sketch".into(),
            },
        },
    );
    until("the stand-in line", || {
        (rig.query(ATTENTION, &Signals {}).len() == 1).then_some(())
    });
    let without = json!({
        "kind": "extension-prototype",
        "title": "Port chips",
        "places": [{ "in": "panel", "blocks": [{ "text": "web on 4201" }] }],
    });
    std::fs::write(&file, without.to_string()).expect("a file");
    assert!(matches!(rig.request(CLAUDE, &show()), WitResult::Ok { .. }));
    until("the rail app's panel to be closed", || {
        let held: Vec<String> = rig
            .query("mozaic:workspace", &mozaic_workspace::Workspaces {})
            .into_iter()
            .flat_map(|workspace| workspace.panels)
            .map(|panel| panel.panel)
            .collect();
        (!held.contains(&PANEL.to_owned())).then_some(())
    });
    until("the stand-in line to clear", || {
        rig.query(ATTENTION, &Signals {}).is_empty().then_some(())
    });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_shown_prototype_stands_in_for_its_palette_entries_until_it_is_dropped() {
    let rig = rig_asking();
    let sketch = json!({
        "kind": "extension-prototype",
        "title": "Port chips",
        "places": [
            { "in": "panel", "blocks": [{ "text": "web" }] },
            { "in": "palette", "entries": [{ "label": "Show ports", "detail": "opens the panel" }] },
        ],
    });
    let path = drawn_by_agent(&rig, &sketch.to_string()).path;
    let stood = rig.query(PACKAGE, &mozaic_sketch::PrototypeStandIns {});
    assert_eq!(stood.len(), 1);
    assert_eq!(stood[0].path, path);
    assert_eq!(stood[0].palette[0].label, "Show ports");
    let WitResult::Ok { value: entries } = rig.request(PACKAGE, &mozaic_sketch::PrototypeMenu {})
    else {
        panic!("the menu was refused");
    };
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].label, "Show ports");
    let drop = mozaic_sketch::DropPrototype { path };
    assert_eq!(rig.request(PACKAGE, &drop), WitResult::Ok { value: () });
    until("the stand-ins to go", || {
        rig.query(PACKAGE, &mozaic_sketch::PrototypeStandIns {})
            .is_empty()
            .then_some(())
    });
    let WitResult::Ok { value: entries } = rig.request(PACKAGE, &mozaic_sketch::PrototypeMenu {})
    else {
        panic!("the menu was refused");
    };
    assert!(entries.is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn pressing_a_prototypes_right_click_stand_in_only_says_it_is_a_sample() {
    let rig = rig();
    let press = mozaic_sketch::StandInAction {
        selection: Default::default(),
        text: String::new(),
    };
    assert_eq!(
        rig.request(PACKAGE, &press),
        WitResult::Ok {
            value: "Only a sample: a prototype stands in for this".to_owned()
        }
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn each_rail_app_of_a_prototype_remembers_its_own_icon_before_the_files() {
    let rig = rig_asking();
    let sketch = json!({
        "kind": "extension-prototype",
        "title": "Port chips",
        "icon": "server",
        "places": [
            { "in": "rail", "title": "Ports", "blocks": [{ "text": "web" }] },
            { "in": "rail", "title": "Logs", "icon": "terminal", "blocks": [{ "text": "line" }] },
        ],
    });
    let path = drawn_by_agent(&rig, &sketch.to_string()).path;
    let icon_of = |index: usize, panel: &str| {
        let open = Open {
            path: format!("{path}#place-{index}"),
            maker: Some(AGENT.to_owned()),
            pinned: None,
        };
        assert_eq!(rig.request(panel, &open), WitResult::Ok { value: () });
        until("the icon to be remembered", || {
            rig.query(
                PACKAGE,
                &Remembered {
                    path: format!("{path}#place-{index}"),
                },
            )
            .into_iter()
            .find(|value| value.key == "#icon")
            .map(|value| value.value)
        })
    };
    assert_eq!(icon_of(0, "panel:one"), r#""server""#);
    assert_eq!(icon_of(1, "panel:two"), r#""terminal""#);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_panel_closed_and_added_back_follows_its_file_again() {
    let rig = Rig::with_settings(
        &["extensions/sketch", "extensions/workspace"],
        all_at_once(),
    );
    rig.log(
        "mozaic:workspace",
        &WorkspaceCreated {
            workspace: "w".into(),
            name: "w".into(),
            glyph: "W".into(),
            color: "blue".into(),
        },
    );
    let file = rig.dir().join("flow.sketch.json");
    std::fs::write(&file, explanation()).expect("a file");
    opened(&rig, PANEL, &file.display().to_string());
    assert_eq!(rig.request(PANEL, &Close {}), WitResult::Ok { value: () });
    let before = drawing(&rig, PANEL).revision;
    std::fs::write(
        &file,
        sketch_text("Changed", &json!([{ "text": "while closed" }])),
    )
    .expect("saved again");
    rig.log(
        "mozaic:workspace",
        &PanelAdded {
            workspace: "w".into(),
            panel: WorkspacePanel {
                panel: PANEL.into(),
                kind: "mozaic:sketch".into(),
            },
        },
    );
    until("the panel to draw its file again", || {
        (drawing(&rig, PANEL).revision != before).then_some(())
    });
}
