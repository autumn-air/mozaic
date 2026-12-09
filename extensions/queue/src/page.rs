use std::path::Path;

use mozaic_ui::{
    Action, Badge, Banner, Block, Board, BoardCard, BoardColumn, Does, Entry, Fact, Facts, Filter,
    FilterChip, Header, Sent, Split, Tone,
};
use serde_json::json;

use crate::mozaic_queue::{Item, Origin, PACKAGE, Restarts, Size, Stage};

const MERGED_SHOWN: usize = 10;
const CLAUDES: &str = "claudes";
const SHOW: &str = "show";
const MOVE: &str = "move";
const MOVE_CARD: &str = "move-card";
const FILE_OPEN: &str = "mozaic:file/open";
const SKETCH_SHOW: &str = "mozaic:sketch/show";

struct Column {
    stage: Stage,
    key: &'static str,
    title: &'static str,
    color: &'static str,
    empty: &'static str,
}

const COLUMNS: [Column; 7] = [
    Column {
        stage: Stage::Idea,
        key: "idea",
        title: "Idea",
        color: "cyan",
        empty: "Nothing set aside",
    },
    Column {
        stage: Stage::Sketch,
        key: "sketch",
        title: "Sketch",
        color: "purple",
        empty: "No sketches being drawn",
    },
    Column {
        stage: Stage::Waiting,
        key: "waiting",
        title: "Waiting on you",
        color: "yellow",
        empty: "Nothing needs your pick",
    },
    Column {
        stage: Stage::Next,
        key: "next",
        title: "Up next",
        color: "blue",
        empty: "Drag a card here to queue it",
    },
    Column {
        stage: Stage::Building,
        key: "building",
        title: "Building",
        color: "teal",
        empty: "Nothing being built",
    },
    Column {
        stage: Stage::Checking,
        key: "checking",
        title: "Checking",
        color: "orange",
        empty: "Nothing being checked",
    },
    Column {
        stage: Stage::Merged,
        key: "merged",
        title: "Merged",
        color: "green",
        empty: "Nothing merged yet",
    },
];

const REFUSED_INTO: &str =
    "Claude moves cards into Building, Checking, and Merged. Drop it in Up next or Idea.";
const REFUSED_OUT: &str = "Claude moves cards out of Building, Checking, and Merged.";

pub struct Move {
    pub label: &'static str,
    pub stage: Stage,
    pub place: Option<u32>,
}

pub fn column_stage(key: &str) -> Option<Stage> {
    COLUMNS
        .iter()
        .find(|column| column.key == key)
        .map(|column| column.stage)
}

pub fn handled_by_you(stage: &Stage) -> bool {
    matches!(
        stage,
        Stage::Idea | Stage::Sketch | Stage::Waiting | Stage::Next | Stage::OnHold
    )
}

pub fn accepts_drops(stage: &Stage) -> bool {
    matches!(stage, Stage::Idea | Stage::Next)
}

pub fn waiting_on_you(items: &[Item]) -> u32 {
    items
        .iter()
        .filter(|item| item.stage == Stage::Waiting)
        .count() as u32
}

pub fn moves(item: &Item) -> Vec<Move> {
    if !handled_by_you(&item.stage) {
        return Vec::new();
    }
    let all = [
        Move {
            label: "Move to top",
            stage: Stage::Next,
            place: Some(0),
        },
        Move {
            label: "Move to Later",
            stage: Stage::Idea,
            place: None,
        },
        Move {
            label: "Put on hold",
            stage: Stage::OnHold,
            place: None,
        },
        Move {
            label: "Drop",
            stage: Stage::Dropped,
            place: None,
        },
    ];
    all.into_iter()
        .filter(|each| each.place.is_some() || each.stage != item.stage)
        .collect()
}

fn move_payload(item: &Item, step: &Move) -> String {
    json!({ "id": item.id, "stage": step.stage, "place": step.place }).to_string()
}

fn entry(item: &Item, step: &Move) -> Entry {
    Entry {
        label: step.label.to_owned(),
        description: None,
        current: false,
        does: Does::Request(Sent {
            request: MOVE.to_owned(),
            payload: move_payload(item, step),
        }),
        fold: None,
    }
}

fn action(label: &str, request: &str, payload: String) -> Action {
    Action {
        label: label.to_owned(),
        request: request.to_owned(),
        payload,
        strm: None,
        confirm: None,
    }
}

fn own(request: &str) -> String {
    format!("{PACKAGE}/{request}")
}

fn show(id: Option<&str>) -> Action {
    action("Open", &own(SHOW), json!({ "id": id }).to_string())
}

fn project_name(item: &Item) -> Option<String> {
    let folder = item.project.as_deref()?;
    Path::new(folder)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
}

fn project_tag(name: &str) -> String {
    name.to_lowercase()
}

fn size_letter(size: &Size) -> &'static str {
    match size {
        Size::S => "S",
        Size::M => "M",
        Size::L => "L",
    }
}

fn badges(item: &Item) -> Vec<Badge> {
    let size = item.size.as_ref().map(|size| Badge {
        text: size_letter(size).to_owned(),
        tone: None,
        color: Some("blue".to_owned()),
    });
    let restarts = match item.restarts {
        Some(Restarts::Yes) => Some("Restarts Claudes"),
        Some(Restarts::Maybe) => Some("May restart Claudes"),
        Some(Restarts::No) | None => None,
    }
    .map(|text| Badge {
        text: text.to_owned(),
        tone: Some(Tone::Warn),
        color: None,
    });
    let follow_up = (item.origin == Origin::FollowUp).then(|| Badge {
        text: "Claude's".to_owned(),
        tone: None,
        color: Some("pink".to_owned()),
    });
    let unsure = item.question.is_some().then(|| Badge {
        text: "Not sure".to_owned(),
        tone: Some(Tone::Info),
        color: None,
    });
    let held = (item.stage == Stage::OnHold).then(|| Badge {
        text: "On hold".to_owned(),
        tone: Some(Tone::Idle),
        color: None,
    });
    [size, restarts, follow_up, unsure, held]
        .into_iter()
        .flatten()
        .collect()
}

fn tags(item: &Item) -> Vec<String> {
    let project = project_name(item).map(|name| project_tag(&name));
    let follow_up = (item.origin == Origin::FollowUp).then(|| CLAUDES.to_owned());
    project.into_iter().chain(follow_up).collect()
}

fn card(item: &Item, color: &str, shown: Option<&str>) -> BoardCard {
    BoardCard {
        key: item.id.clone(),
        title: item.title.clone(),
        detail: item.summary.clone(),
        kind: item.numbers.clone(),
        color: Some(color.to_owned()),
        people: Vec::new(),
        badges: badges(item),
        links: Vec::new(),
        actions: Vec::new(),
        current: shown == Some(item.id.as_str()),
        popup: None,
        open: Some(show(Some(&item.id))),
        menu: moves(item).iter().map(|step| entry(item, step)).collect(),
        tags: tags(item),
    }
}

fn column_items<'a>(items: &'a [Item], column: &Column) -> Vec<&'a Item> {
    let mut held: Vec<&Item> = items
        .iter()
        .filter(|item| item.stage == column.stage)
        .collect();
    match column.stage {
        Stage::Idea => held.extend(items.iter().filter(|item| item.stage == Stage::OnHold)),
        Stage::Merged => held.reverse(),
        _ => {}
    }
    held
}

fn column(items: &[Item], column: &Column, shown: Option<&str>) -> BoardColumn {
    let held = column_items(items, column);
    let total = held.len();
    let latest = match column.stage {
        Stage::Merged => MERGED_SHOWN,
        _ => total,
    };
    BoardColumn {
        key: column.key.to_owned(),
        title: column.title.to_owned(),
        cards: held
            .into_iter()
            .take(latest)
            .map(|item| card(item, column.color, shown))
            .collect(),
        total: (total > latest).then_some(total as u32),
        empty: Some(column.empty.to_owned()),
    }
}

fn filter(items: &[Item]) -> Block {
    let mut projects: Vec<String> = items.iter().filter_map(project_name).collect();
    projects.sort_by_key(|name| name.to_lowercase());
    projects.dedup_by_key(|name| name.to_lowercase());
    let follow_ups = items.iter().any(|item| item.origin == Origin::FollowUp);
    let chips = projects
        .iter()
        .map(|name| FilterChip {
            label: name.clone(),
            tag: project_tag(name),
            tone: None,
            sends: None,
        })
        .chain(follow_ups.then(|| FilterChip {
            label: "Claude's follow-ups".to_owned(),
            tag: CLAUDES.to_owned(),
            tone: None,
            sends: None,
        }))
        .collect();
    Block::Filter(Filter {
        placeholder: "Search the queue".to_owned(),
        chips,
        current: None,
    })
}

fn board(items: &[Item], shown: Option<&str>) -> Block {
    Block::Board(Board {
        label: "Build queue".to_owned(),
        columns: COLUMNS
            .iter()
            .map(|each| column(items, each, shown))
            .collect(),
        r#move: Some(own(MOVE_CARD)),
        compact: Some(true),
    })
}

fn stands(item: &Item) -> String {
    match item.stage {
        Stage::Idea => "Idea",
        Stage::Sketch => "Sketch",
        Stage::Waiting => "Waiting on you",
        Stage::Next => "Up next",
        Stage::Building => "Building",
        Stage::Checking => "Checking",
        Stage::Merged => "Merged",
        Stage::OnHold => "On hold",
        Stage::Dropped => "Dropped",
    }
    .to_owned()
}

fn restarts_words(restarts: &Restarts) -> &'static str {
    match restarts {
        Restarts::Yes => "Yes",
        Restarts::No => "No",
        Restarts::Maybe => "Maybe",
    }
}

fn fact(label: &str, value: String) -> Fact {
    Fact {
        label: label.to_owned(),
        value,
        tone: None,
        quoted: None,
        detail: None,
        was: None,
        change: None,
    }
}

fn facts_of(item: &Item) -> Block {
    let left = (item.stage == Stage::Waiting)
        .then(|| item.note.clone())
        .flatten()
        .map(|note| fact("Left to pick", note));
    let rows = [
        Some(fact("Stands", stands(item))),
        item.asked.clone().map(|asked| fact("Asked", asked)),
        item.size
            .as_ref()
            .map(|size| fact("Size", size_letter(size).to_owned())),
        item.restarts
            .as_ref()
            .map(|restarts| fact("Restarts Claudes", restarts_words(restarts).to_owned())),
        item.numbers.clone().map(|numbers| fact("Numbers", numbers)),
        (!item.touches.is_empty()).then(|| fact("Changes", item.touches.join(", "))),
        left,
    ];
    Block::Facts(Facts {
        title: "Where it stands".to_owned(),
        facts: rows.into_iter().flatten().collect(),
        rows: Some(true),
    })
}

fn quoted(words: &str) -> String {
    words
        .lines()
        .map(|line| format!("> {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn said_blocks(item: &Item) -> Vec<Block> {
    let Some(said) = &item.said else {
        return Vec::new();
    };
    let heading = match &item.asked {
        Some(day) => format!("You said, {day}"),
        None => "You said".to_owned(),
    };
    vec![
        Block::Heading { value: heading },
        Block::Markdown {
            value: quoted(said),
        },
    ]
}

fn note_blocks(item: &Item) -> Vec<Block> {
    match &item.note {
        Some(note) if item.stage != Stage::Waiting => vec![
            Block::Heading {
                value: "Notes".to_owned(),
            },
            Block::Markdown {
                value: note.clone(),
            },
        ],
        _ => Vec::new(),
    }
}

fn unsure_block(item: &Item) -> Option<Block> {
    item.question.clone().map(|question| {
        Block::Banner(Banner {
            tone: Tone::Info,
            title: "Not sure about this one".to_owned(),
            detail: Some(question),
            output: None,
            primary: None,
            actions: Vec::new(),
        })
    })
}

fn opens(item: &Item) -> Vec<Block> {
    let brief = item.brief.as_ref().map(|path| {
        action(
            "Open the brief",
            FILE_OPEN,
            json!({ "path": path, "beside": null }).to_string(),
        )
    });
    let sketch = item.sketch.as_ref().map(|path| {
        action(
            "Open the sketch",
            SKETCH_SHOW,
            json!({ "path": path, "sketch": null, "beside": null }).to_string(),
        )
    });
    [brief, sketch]
        .into_iter()
        .flatten()
        .map(Block::Action)
        .collect()
}

fn move_actions(item: &Item) -> Vec<Block> {
    moves(item)
        .iter()
        .map(|step| Block::Action(action(step.label, &own(MOVE), move_payload(item, step))))
        .collect()
}

fn page(item: &Item) -> Vec<Block> {
    let mut blocks = vec![
        Block::Back(action(
            "Queue",
            &own(SHOW),
            json!({ "id": null }).to_string(),
        )),
        Block::Header(Header {
            title: item.title.clone(),
            subtitle: project_name(item),
            description: item.summary.clone(),
            glyph: None,
            color: None,
            icon: None,
            badges: badges(item),
            primary: None,
            actions: Vec::new(),
            menu: Vec::new(),
        }),
        facts_of(item),
    ];
    blocks.extend(said_blocks(item));
    blocks.extend(note_blocks(item));
    blocks.extend(unsure_block(item));
    blocks.extend(opens(item));
    blocks.extend(move_actions(item));
    blocks
}

pub fn section(items: &[Item], shown: Option<&str>) -> Vec<Block> {
    let item = shown.and_then(|id| items.iter().find(|item| item.id == id));
    let mut blocks = vec![
        filter(items),
        board(items, item.map(|item| item.id.as_str())),
        Block::Split(Split {
            chosen: item.is_some(),
        }),
    ];
    blocks.extend(item.map(page).unwrap_or_default());
    blocks
}

pub fn dropped(
    items: &[Item],
    card: &str,
    column: &str,
    before: Option<&str>,
) -> Result<(Stage, Option<u32>), String> {
    let item = items
        .iter()
        .find(|item| item.id == card)
        .ok_or_else(|| format!("no item {card}"))?;
    if !handled_by_you(&item.stage) {
        return Err(REFUSED_OUT.to_owned());
    }
    let stage = column_stage(column).ok_or_else(|| format!("no column {column}"))?;
    if !accepts_drops(&stage) {
        return Err(REFUSED_INTO.to_owned());
    }
    let place = before.and_then(|before| {
        items
            .iter()
            .filter(|each| each.stage == stage && each.id != card)
            .position(|each| each.id == before)
            .map(|place| place as u32)
    });
    Ok((stage, place))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, stage: Stage) -> Item {
        Item {
            id: id.to_owned(),
            title: format!("Item {id}"),
            summary: None,
            said: None,
            asked: None,
            project: Some("/work/mozaic".to_owned()),
            stage,
            size: None,
            restarts: None,
            numbers: None,
            brief: None,
            sketch: None,
            origin: Origin::Asked,
            note: None,
            question: None,
            touches: Vec::new(),
        }
    }

    fn queue() -> Vec<Item> {
        vec![
            item("a", Stage::Next),
            item("b", Stage::Next),
            item("c", Stage::Next),
            item("d", Stage::Idea),
            item("e", Stage::Building),
        ]
    }

    fn keys(blocks: &[Block], column: &str) -> Vec<String> {
        let Some(Block::Board(board)) =
            blocks.iter().find(|block| matches!(block, Block::Board(_)))
        else {
            panic!("no board");
        };
        board
            .columns
            .iter()
            .find(|each| each.key == column)
            .map(|each| each.cards.iter().map(|card| card.key.clone()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn a_card_dropped_above_another_in_up_next_takes_its_place_without_counting_itself() {
        let items = queue();
        assert_eq!(
            dropped(&items, "c", "next", Some("a")),
            Ok((Stage::Next, Some(0)))
        );
        assert_eq!(
            dropped(&items, "a", "next", Some("c")),
            Ok((Stage::Next, Some(1)))
        );
        assert_eq!(dropped(&items, "a", "next", None), Ok((Stage::Next, None)));
    }

    #[test]
    fn an_idea_dropped_in_up_next_is_queued_and_one_dropped_in_idea_is_later() {
        let items = queue();
        assert_eq!(
            dropped(&items, "d", "next", Some("b")),
            Ok((Stage::Next, Some(1)))
        );
        assert_eq!(dropped(&items, "a", "idea", None), Ok((Stage::Idea, None)));
    }

    #[test]
    fn a_drop_into_or_out_of_a_column_claude_moves_is_refused() {
        let items = queue();
        for column in ["building", "checking", "merged"] {
            let refused = dropped(&items, "a", column, None).unwrap_err();
            assert!(refused.starts_with("Claude moves cards into"), "{refused}");
        }
        let refused = dropped(&items, "e", "next", None).unwrap_err();
        assert!(
            refused.starts_with("Claude moves cards out of"),
            "{refused}"
        );
        assert!(dropped(&items, "zzz", "next", None).is_err());
        assert!(dropped(&items, "a", "nowhere", None).is_err());
    }

    #[test]
    fn the_board_has_a_column_for_each_stage_in_order_and_shows_the_latest_merged() {
        let mut items = queue();
        items.extend((0..12).map(|at| item(&format!("m{at}"), Stage::Merged)));
        let blocks = section(&items, None);
        assert_eq!(keys(&blocks, "next"), ["a", "b", "c"]);
        let merged = keys(&blocks, "merged");
        assert_eq!(merged.len(), 10);
        assert_eq!(merged[0], "m11");
        let Block::Board(board) = &blocks[1] else {
            panic!("no board");
        };
        let merged = board.columns.last().unwrap();
        assert_eq!(merged.total, Some(12));
        assert_eq!(
            board
                .columns
                .iter()
                .map(|each| each.key.as_str())
                .collect::<Vec<_>>(),
            [
                "idea", "sketch", "waiting", "next", "building", "checking", "merged"
            ]
        );
    }

    #[test]
    fn a_card_carries_its_marks_and_only_your_columns_offer_moves() {
        let mut held = item("x", Stage::Next);
        held.size = Some(Size::M);
        held.restarts = Some(Restarts::Yes);
        held.origin = Origin::FollowUp;
        held.question = Some("Still wanted?".to_owned());
        let texts: Vec<String> = badges(&held).into_iter().map(|badge| badge.text).collect();
        assert_eq!(texts, ["M", "Restarts Claudes", "Claude's", "Not sure"]);
        let labels: Vec<&str> = moves(&held).iter().map(|step| step.label).collect();
        assert_eq!(
            labels,
            ["Move to top", "Move to Later", "Put on hold", "Drop"]
        );
        held.stage = Stage::Idea;
        let labels: Vec<&str> = moves(&held).iter().map(|step| step.label).collect();
        assert_eq!(labels, ["Move to top", "Put on hold", "Drop"]);
        assert!(moves(&item("y", Stage::Building)).is_empty());
    }

    #[test]
    fn a_shown_item_has_a_page_beside_the_board_and_none_otherwise() {
        let mut items = queue();
        items[0].said = Some("Please".to_owned());
        let blocks = section(&items, Some("a"));
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Split(Split { chosen: true })))
        );
        assert!(blocks.iter().any(|block| matches!(block, Block::Facts(_))));
        let blocks = section(&items, Some("gone"));
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Split(Split { chosen: false })))
        );
        assert!(!blocks.iter().any(|block| matches!(block, Block::Facts(_))));
    }

    fn page_of(item: Item) -> Vec<Block> {
        section(std::slice::from_ref(&item), Some(&item.id))
    }

    fn facts_in(blocks: &[Block]) -> Vec<(String, String)> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Facts(facts) => Some(facts),
                _ => None,
            })
            .flat_map(|facts| facts.facts.iter())
            .map(|each| (each.label.clone(), each.value.clone()))
            .collect()
    }

    fn after_notes(blocks: &[Block]) -> Option<&Block> {
        let at = blocks
            .iter()
            .position(|block| matches!(block, Block::Heading { value } if value == "Notes"))?;
        blocks.get(at + 1)
    }

    #[test]
    fn a_page_says_what_the_item_is_its_notes_and_what_building_it_changes() {
        let mut described = item("a", Stage::Next);
        described.summary = Some("Shows what each item is.".to_owned());
        described.note = Some("Wait for D458.".to_owned());
        described.touches = vec!["queue".to_owned(), "app".to_owned()];
        let blocks = page_of(described);
        let Some(Block::Header(header)) = blocks
            .iter()
            .find(|block| matches!(block, Block::Header(_)))
        else {
            panic!("no header");
        };
        assert_eq!(
            header.description.as_deref(),
            Some("Shows what each item is.")
        );
        assert!(matches!(
            after_notes(&blocks),
            Some(Block::Markdown { value }) if value == "Wait for D458."
        ));
        let facts = facts_in(&blocks);
        assert!(facts.contains(&("Changes".to_owned(), "queue, app".to_owned())));
        assert!(!facts.iter().any(|(label, _)| label == "Left to pick"));
    }

    #[test]
    fn a_waiting_items_note_is_what_is_left_to_pick_and_no_touches_is_no_changes_row() {
        let mut waiting = item("w", Stage::Waiting);
        waiting.note = Some("7 choices".to_owned());
        let blocks = page_of(waiting);
        assert!(after_notes(&blocks).is_none());
        let facts = facts_in(&blocks);
        assert!(facts.contains(&("Left to pick".to_owned(), "7 choices".to_owned())));
        assert!(!facts.iter().any(|(label, _)| label == "Changes"));
    }

    #[test]
    fn a_card_shows_the_summary_under_its_title() {
        let mut described = item("a", Stage::Next);
        described.summary = Some("Shows what each item is.".to_owned());
        assert_eq!(
            card(&described, "blue", None).detail.as_deref(),
            Some("Shows what each item is.")
        );
        assert_eq!(card(&item("b", Stage::Next), "blue", None).detail, None);
    }

    #[test]
    fn the_count_is_the_items_waiting_on_you() {
        let mut items = queue();
        items.push(item("w", Stage::Waiting));
        assert_eq!(waiting_on_you(&items), 1);
    }
}
