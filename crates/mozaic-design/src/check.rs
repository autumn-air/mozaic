use mozaic_ui::{Action, Badge, Block, Card, Choice, Emphasis, Facts, Tone};

use crate::words::{bold_heading, file_name, has_heading, has_table, letters, names_a_path, times};

const LONGEST_SECTION_TITLE: usize = 56;
const LONGEST_CELL: usize = 90;
const LONGEST_MARKDOWN: usize = 600;
const LONGEST_BADGE: usize = 24;
const LONGEST_STAT: usize = 14;
const MOST_BUTTONS_IN_A_ROW: usize = 7;
const DEEPEST_FOLD: usize = 2;
const FEWEST_OPTIONS: usize = 2;
const MOST_OPTIONS: usize = 4;
const RECOMMENDED: &str = "recommended";

type Rule = fn(&[Block]) -> Vec<Note>;

const RULES: [Rule; 16] = [
    faked_excerpts,
    carded_excerpts,
    facts_as_stats,
    path_labels,
    code_languages,
    main_buttons,
    headlines,
    button_runs,
    long_cells,
    markdown_structure,
    long_badges,
    repeated_alt,
    deep_folds,
    long_section_titles,
    questions,
    section_ends,
];

const READ: [&str; 19] = [
    "action",
    "ask",
    "back",
    "card",
    "checklist",
    "choice",
    "code",
    "facts",
    "header",
    "headline",
    "image",
    "markdown",
    "menu",
    "options",
    "primary",
    "section",
    "table",
    "tabs",
    "text",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Block(usize),
    Field(usize, &'static str),
    Run(usize, usize),
}

impl Place {
    fn first(&self) -> usize {
        match self {
            Self::Block(index) | Self::Field(index, _) | Self::Run(index, _) => *index,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub tone: Tone,
    pub place: Place,
    pub message: String,
}

impl Note {
    fn warn(place: Place, message: String) -> Self {
        Self {
            tone: Tone::Warn,
            place,
            message,
        }
    }

    fn info(place: Place, message: String) -> Self {
        Self {
            tone: Tone::Info,
            place,
            message,
        }
    }

    pub fn at(&self, block: impl Fn(usize) -> String) -> String {
        match &self.place {
            Place::Block(index) => block(*index),
            Place::Field(index, field) => format!("{}.{field}", block(*index)),
            Place::Run(first, last) => format!("{} to {}", block(*first), block(*last)),
        }
    }
}

pub fn reads(kind: &str) -> bool {
    READ.contains(&kind)
}

pub fn check(blocks: &[Block]) -> Vec<Note> {
    let mut notes: Vec<Note> = RULES.iter().flat_map(|rule| rule(blocks)).collect();
    notes.sort_by_key(|note| note.place.first());
    notes
}

fn fakes_an_excerpt(three: &[Block]) -> bool {
    matches!(
        three,
        [Block::Markdown { .. } | Block::Text { .. }, Block::Action(action), Block::Code(_)]
            if file_name(&action.label).is_some()
    )
}

fn excerpt_starts(blocks: &[Block]) -> Vec<usize> {
    blocks
        .windows(3)
        .enumerate()
        .filter(|(_, three)| fakes_an_excerpt(three))
        .map(|(index, _)| index)
        .collect()
}

fn faked_excerpts(blocks: &[Block]) -> Vec<Note> {
    let starts = excerpt_starts(blocks);
    let Some(&first) = starts.first() else {
        return Vec::new();
    };
    vec![Note::warn(
        Place::Run(first, first + 2),
        format!(
            "a sentence, a button named after a file, then code{}; make each one `excerpt` with the file's `path`, its `first-line`, the `code`, and the sentence as `says`, so the file, what it does, and its numbered lines read as one",
            repeated(starts.len())
        ),
    )]
}

fn repeated(count: usize) -> String {
    if count == 1 {
        String::new()
    } else {
        format!(", {}", times(count))
    }
}

fn holds_an_excerpt(card: &Card, held: &[Block]) -> bool {
    card.path.is_some()
        && matches!(
            held,
            [Block::Code(_)] | [Block::Markdown { .. } | Block::Text { .. }, Block::Code(_)]
        )
}

fn carded_excerpts(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let Block::Card(card) = block else {
                return None;
            };
            let end = index + 1 + usize::try_from(card.holds).ok()?;
            let held = blocks.get(index + 1..end)?;
            holds_an_excerpt(card, held).then(|| {
                Note::info(
                    Place::Block(index),
                    "a card with a file's `path` holding its code; an `excerpt` numbers the lines and opens the file at them".to_owned(),
                )
            })
        })
        .collect()
}

fn counts_only(facts: &Facts) -> bool {
    facts.rows != Some(true)
        && !facts.facts.is_empty()
        && facts.facts.iter().all(|fact| {
            letters(&fact.value) <= LONGEST_STAT
                && fact.value.chars().any(|letter| letter.is_ascii_digit())
        })
}

fn facts_as_stats(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| matches!(block, Block::Facts(facts) if counts_only(facts)))
        .map(|(index, _)| {
            Note::info(
                Place::Block(index),
                "a facts card of short numbers; one `stats` row reads at a glance".to_owned(),
            )
        })
        .collect()
}

fn button_of(block: &Block) -> Option<(&Action, &'static str)> {
    match block {
        Block::Action(action) => Some((action, "action.label")),
        Block::Primary(action) => Some((action, "primary.label")),
        Block::Back(action) => Some((action, "back.label")),
        _ => None,
    }
}

fn path_labels(blocks: &[Block]) -> Vec<Note> {
    let in_excerpts: Vec<usize> = excerpt_starts(blocks)
        .into_iter()
        .map(|start| start + 1)
        .collect();
    blocks
        .iter()
        .enumerate()
        .filter(|(index, _)| !in_excerpts.contains(index))
        .filter_map(|(index, block)| {
            let (action, field) = button_of(block)?;
            names_a_path(&action.label).then(|| {
                let name = file_name(&action.label).unwrap_or("the folder");
                Note::info(
                    Place::Field(index, field),
                    format!(
                        "a button named after a path, `{}`; name what it does, such as Open {name}",
                        action.label.trim()
                    ),
                )
            })
        })
        .collect()
}

fn code_languages(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| {
            matches!(block, Block::Code(code)
                if code.language.as_deref().is_none_or(|language| language.trim().is_empty()))
        })
        .map(|(index, _)| {
            Note::warn(
                Place::Field(index, "code.language"),
                "a code block with no language; give it a `language` so it's colored".to_owned(),
            )
        })
        .collect()
}

fn main_button_of(block: &Block) -> Option<&'static str> {
    match block {
        Block::Primary(_) => Some("primary"),
        Block::Action(action) if action.emphasis == Some(Emphasis::Primary) => {
            Some("action.emphasis")
        }
        Block::Headline(headline) if headline.primary.is_some() => Some("headline.primary"),
        Block::Header(header) if header.primary.is_some() => Some("header.primary"),
        _ => None,
    }
}

fn main_buttons(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| main_button_of(block).map(|field| (index, field)))
        .skip(1)
        .map(|(index, field)| {
            Note::warn(
                Place::Field(index, field),
                "a second main button; a page has one, so make this an `action`, or ask `emphasis` of `secondary` or `quiet`".to_owned(),
            )
        })
        .collect()
}

fn headlines(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| matches!(block, Block::Headline(_)))
        .skip(1)
        .map(|(index, _)| {
            Note::warn(
                Place::Block(index),
                "a second `headline`; a page has one, so start a `section` here".to_owned(),
            )
        })
        .collect()
}

fn is_button(block: &Block) -> bool {
    matches!(
        block,
        Block::Action(_) | Block::Primary(_) | Block::Back(_) | Block::Ask(_) | Block::Menu(_)
    )
}

fn button_runs(blocks: &[Block]) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut index = 0;
    while index < blocks.len() {
        let length = blocks[index..]
            .iter()
            .take_while(|block| is_button(block))
            .count();
        if length > MOST_BUTTONS_IN_A_ROW {
            notes.push(Note::info(
                Place::Run(index, index + length - 1),
                format!(
                    "{length} buttons in a row; group them under `section`s, or move the rarer ones into a `menu`"
                ),
            ));
        }
        index += length.max(1);
    }
    notes
}

fn is_lone_button(blocks: &[Block], index: usize) -> bool {
    let asks = match &blocks[index] {
        Block::Ask(_) => true,
        Block::Action(action) => action.emphasis != Some(Emphasis::Primary),
        _ => false,
    };
    asks && !index
        .checked_sub(1)
        .is_some_and(|before| is_button(&blocks[before]))
        && !blocks.get(index + 1).is_some_and(is_button)
}

fn section_ends(blocks: &[Block]) -> Vec<Note> {
    let mut in_section = false;
    let mut notes = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        if matches!(block, Block::Section(_)) {
            in_section = true;
        }
        let ends_it = matches!(blocks.get(index + 1), None | Some(Block::Section(_)));
        if in_section && ends_it && is_lone_button(blocks, index) {
            notes.push(Note::info(
                Place::Block(index),
                "a button at the end of a section; put each in its section's `actions`, so it shows on the heading even while the section is folded".to_owned(),
            ));
        }
    }
    notes
}

fn long_cells(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let Block::Table(table) = block else {
                return None;
            };
            let longest = table.rows.iter().flatten().map(|cell| letters(cell)).max()?;
            (longest > LONGEST_CELL).then(|| {
                Note::info(
                    Place::Field(index, "table"),
                    format!(
                        "a table cell of {longest} letters; long text reads better as `facts` with `rows`, or as a `checklist`"
                    ),
                )
            })
        })
        .collect()
}

fn markdown_notes(index: usize, markdown: &str) -> Vec<Note> {
    let place = || Place::Field(index, "markdown");
    let mut notes = Vec::new();
    if has_heading(markdown) {
        notes.push(Note::warn(
            place(),
            "a heading inside Markdown; start a `section` with that title instead, which folds what's under it and takes its level from where it sits".to_owned(),
        ));
    } else if let Some(title) = bold_heading(markdown) {
        notes.push(Note::warn(
            place(),
            format!(
                "a bold first line standing in for a heading; start a `section` titled `{title}`, then the rest"
            ),
        ));
    }
    if has_table(markdown) {
        notes.push(Note::warn(
            place(),
            "a table written in Markdown; a `table` block lines its columns up and fits a narrow panel".to_owned(),
        ));
    }
    let length = letters(markdown);
    if notes.is_empty() && length > LONGEST_MARKDOWN {
        notes.push(Note::info(
            place(),
            format!(
                "{length} letters of Markdown in one block; split it under `section`s, or into shorter blocks"
            ),
        ));
    }
    notes
}

fn markdown_structure(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .flat_map(|(index, block)| match block {
            Block::Markdown { value } => markdown_notes(index, value),
            _ => Vec::new(),
        })
        .collect()
}

fn texts(badges: &[Badge]) -> Vec<&str> {
    badges.iter().map(|badge| badge.text.as_str()).collect()
}

fn badges_of(block: &Block) -> Option<(Vec<&str>, &'static str)> {
    match block {
        Block::Header(header) => Some((texts(&header.badges), "header.badges")),
        Block::Card(card) => Some((texts(&card.badges), "card.badges")),
        Block::Headline(headline) => Some((
            headline
                .state
                .iter()
                .map(|badge| badge.text.as_str())
                .collect(),
            "headline.state",
        )),
        Block::Checklist(checklist) => Some((
            checklist
                .checks
                .iter()
                .flat_map(|check| check.chips.iter().map(String::as_str))
                .collect(),
            "checklist.checks",
        )),
        _ => None,
    }
}

fn long_badges(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let (texts, field) = badges_of(block)?;
            let longest = texts.into_iter().max_by_key(|text| letters(text))?;
            (letters(longest) > LONGEST_BADGE).then(|| {
                Note::info(
                    Place::Field(index, field),
                    format!(
                        "a badge of {} letters, `{longest}`; keep a badge to a word or two, and say the rest beside it",
                        letters(longest)
                    ),
                )
            })
        })
        .collect()
}

fn repeated_alt(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| {
            matches!(block, Block::Image(image)
                if image.caption.as_deref().is_some_and(|caption| caption.trim().eq_ignore_ascii_case(image.alt.trim())))
        })
        .map(|(index, _)| {
            Note::info(
                Place::Field(index, "image.alt"),
                "the picture's `alt` repeats its `caption`; `alt` says what it shows for people who can't see it, and the caption what to notice".to_owned(),
            )
        })
        .collect()
}

fn deep_folds(blocks: &[Block]) -> Vec<Note> {
    let mut open_until: Vec<usize> = Vec::new();
    let mut notes = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        open_until.retain(|last| *last >= index);
        let Block::Section(section) = block else {
            continue;
        };
        let Some(folds) = section.folds.filter(|folds| *folds > 0) else {
            continue;
        };
        if open_until.len() >= DEEPEST_FOLD {
            notes.push(Note::warn(
                Place::Field(index, "section.folds"),
                "a fold inside a fold inside a fold; keep folds two deep, and give the rest its own section".to_owned(),
            ));
        }
        open_until.push(index + usize::try_from(folds).unwrap_or(usize::MAX - index));
    }
    notes
}

fn long_section_titles(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let Block::Section(section) = block else {
                return None;
            };
            let length = letters(&section.title);
            (length > LONGEST_SECTION_TITLE).then(|| {
                Note::info(
                    Place::Field(index, "section.title"),
                    format!(
                        "a section title of {length} letters; keep it under about {LONGEST_SECTION_TITLE}, and say the rest in its first sentence"
                    ),
                )
            })
        })
        .collect()
}

struct Question {
    field: &'static str,
    count: usize,
    side_by_side: bool,
    unrecommended: Option<&'static str>,
}

fn labels_recommend(choice: &Choice) -> bool {
    choice
        .options
        .iter()
        .any(|option| option.label.to_lowercase().contains(RECOMMENDED))
}

fn question_of(block: &Block) -> Option<Question> {
    match block {
        Block::Tabs(choice) if choice.sent.is_some() => Some(Question {
            field: "tabs.options",
            count: choice.options.len(),
            side_by_side: true,
            unrecommended: (!labels_recommend(choice))
                .then_some("end the label of the one you'd pick with (recommended)"),
        }),
        Block::Choice(choice) if choice.sent.is_some() => Some(Question {
            field: "choice.options",
            count: choice.options.len(),
            side_by_side: false,
            unrecommended: None,
        }),
        Block::Options(options) => Some(Question {
            field: "options.options",
            count: options.options.len(),
            side_by_side: true,
            unrecommended: options
                .recommended
                .is_none()
                .then_some("name the one you'd pick as `recommended`"),
        }),
        _ => None,
    }
}

fn question_notes(index: usize, question: &Question) -> Vec<Note> {
    let place = || Place::Field(index, question.field);
    let count = question.count;
    if count < FEWEST_OPTIONS {
        return vec![Note::warn(
            place(),
            format!("a question with {count} options; give it 2 to {MOST_OPTIONS}"),
        )];
    }
    let mut notes = Vec::new();
    if question.side_by_side && count > MOST_OPTIONS {
        notes.push(Note::info(
            place(),
            format!(
                "a question with {count} options; 2 to {MOST_OPTIONS} read side by side, so split it in two"
            ),
        ));
    }
    if let Some(advice) = question.unrecommended {
        notes.push(Note::info(
            place(),
            format!("no option says it's recommended; {advice}"),
        ));
    }
    notes
}

fn questions(blocks: &[Block]) -> Vec<Note> {
    blocks
        .iter()
        .enumerate()
        .flat_map(|(index, block)| {
            question_of(block)
                .map(|question| question_notes(index, &question))
                .unwrap_or_default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn page(blocks: Value) -> Vec<Block> {
        serde_json::from_value(blocks).expect("blocks")
    }

    fn written(blocks: Value) -> Vec<(Tone, String, String)> {
        check(&page(blocks))
            .into_iter()
            .map(|note| {
                let at = note.at(|index| format!("blocks[{index}]"));
                (note.tone, at, note.message)
            })
            .collect()
    }

    fn places(blocks: Value) -> Vec<String> {
        written(blocks).into_iter().map(|(_, at, _)| at).collect()
    }

    fn markdown(text: &str) -> Value {
        json!({ "_tag": "markdown", "value": text })
    }

    fn action(label: &str) -> Value {
        json!({ "_tag": "action", "label": label, "request": "mozaic:file/open-at", "payload": "{}" })
    }

    fn code(language: Option<&str>) -> Value {
        json!({ "_tag": "code", "text": "fn main() {}", "language": language })
    }

    fn section(title: &str, folds: Option<u32>) -> Value {
        json!({ "_tag": "section", "title": title, "folds": folds, "actions": [] })
    }

    fn headline(primary: bool) -> Value {
        let primary =
            primary.then(|| json!({ "label": "Merge", "request": "merge", "payload": "{}" }));
        json!({ "_tag": "headline", "title": "Tour", "byline": [], "primary": primary, "actions": [], "menu": [], "band": false })
    }

    fn tabs(labels: &[&str]) -> Value {
        let options: Vec<Value> = labels
            .iter()
            .map(|label| json!({ "value": label, "label": label }))
            .collect();
        json!({ "_tag": "tabs", "label": "Pick", "options": options, "chosen": "", "sent": { "request": "choose", "payload": "{}" } })
    }

    #[test]
    fn a_page_built_from_the_blocks_meant_for_it_has_no_notes() {
        let notes = written(json!([
            headline(true),
            section("What changed", Some(2)),
            markdown("A sentence saying what the change does."),
            code(Some("rust")),
            { "_tag": "stats", "value": [{ "label": "Files", "value": "15" }] },
            { "_tag": "facts", "title": "Written at", "facts": [{ "label": "Code", "value": "Key logic" }] },
            { "_tag": "excerpt", "path": "/w/src/upload.ts", "firstLine": 41, "code": "retry()" },
        ]));
        assert_eq!(notes, Vec::new());
    }

    #[test]
    fn a_sentence_a_file_button_and_code_are_one_faked_excerpt_counted_once() {
        let notes = written(json!([
            markdown("The page asks for open runs:"),
            action("settings-section-page.component.ts"),
            code(Some("typescript")),
            markdown("The service calls the client:"),
            action("src/run-protection.service.ts:12"),
            code(Some("typescript")),
        ]));
        assert_eq!(notes.len(), 1, "{notes:?}");
        let (tone, at, message) = &notes[0];
        assert_eq!(*tone, Tone::Warn);
        assert_eq!(at, "blocks[0] to blocks[2]");
        assert!(message.starts_with("a sentence, a button named after a file, then code, twice"));
        assert!(message.contains("one `excerpt` with the file's `path`, its `first-line`"));
    }

    #[test]
    fn a_facts_card_of_short_numbers_reads_better_as_stats() {
        let notes = written(json!([
            { "_tag": "facts", "title": "Size", "facts": [
                { "label": "Files", "value": "15" },
                { "label": "Lines", "value": "+1,088 / −7" }
            ] },
            { "_tag": "facts", "title": "Ports", "facts": [{ "label": "web", "value": "4201" }], "rows": true },
            { "_tag": "facts", "title": "When", "facts": [{ "label": "Deployed", "value": "12 minutes ago today" }] },
        ]));
        let places: Vec<&str> = notes.iter().map(|(_, at, _)| at.as_str()).collect();
        assert_eq!(places, ["blocks[0]"]);
        assert!(notes[0].2.ends_with("one `stats` row reads at a glance"));
    }

    #[test]
    fn a_card_with_a_path_holding_code_reads_better_as_an_excerpt() {
        let card = |path: Option<&str>, holds: u32| json!({ "_tag": "card", "holds": holds, "path": path, "badges": [], "actions": [], "rail": false });
        let places: Vec<String> = places(json!([
            card(Some("src/upload.ts"), 2),
            markdown("It retries once:"),
            code(Some("typescript")),
            card(Some("src/upload.ts"), 1),
            { "_tag": "diff", "path": "src/upload.ts", "patch": "abc", "added": 1, "removed": 0, "exact": false },
            card(None, 1),
            code(Some("rust")),
        ]));
        assert_eq!(places, ["blocks[0]"]);
    }

    #[test]
    fn a_button_named_after_a_path_should_say_what_it_does() {
        let notes = written(json!([action("app/src/main.ts"), action("Open main.ts")]));
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1, "blocks[0].action.label");
        assert!(notes[0].2.ends_with("such as Open main.ts"));
    }

    #[test]
    fn code_needs_a_language() {
        assert_eq!(
            places(json!([code(None), code(Some(" ")), code(Some("toml"))])),
            ["blocks[0].code.language", "blocks[1].code.language"]
        );
    }

    #[test]
    fn a_page_has_one_main_button_and_one_headline() {
        let notes = written(json!([
            headline(true),
            { "_tag": "primary", "label": "Approve", "request": "vote", "payload": "{}" },
            headline(false),
        ]));
        let found: Vec<(&str, &str)> = notes
            .iter()
            .map(|(_, at, message)| (at.as_str(), &message[..18]))
            .collect();
        assert_eq!(
            found,
            [
                ("blocks[1].primary", "a second main butt"),
                ("blocks[2]", "a second `headline"),
            ]
        );
    }

    #[test]
    fn an_action_asking_for_primary_emphasis_is_a_main_button() {
        let mut asking = action("Merge");
        asking["emphasis"] = json!("primary");
        let mut quiet = action("Later");
        quiet["emphasis"] = json!("quiet");
        assert_eq!(
            places(json!([headline(true), quiet, asking.clone()])),
            ["blocks[2].action.emphasis"]
        );
        assert!(places(json!([asking, action("Other")])).is_empty());
    }

    #[test]
    fn a_lone_button_at_the_end_of_a_section_belongs_in_its_actions() {
        let ask = json!({ "_tag": "ask", "label": "Ask Claude…", "asked": { "request": "ask", "payload": "{}", "field": "text", "placeholder": "" } });
        let page = json!([
            markdown("Before any section."),
            ask.clone(),
            section("One", None),
            markdown("Text."),
            ask.clone(),
            section("Two", None),
            markdown("More."),
            action("Do it"),
        ]);
        assert_eq!(places(page.clone()), ["blocks[4]", "blocks[7]"]);
        assert!(written(page)[0].2.contains("section's `actions`"));
    }

    #[test]
    fn a_button_that_is_not_alone_or_not_at_a_sections_end_is_left_be() {
        let mut main = action("Merge");
        main["emphasis"] = json!("primary");
        assert!(
            places(json!([
                section("One", None),
                markdown("Text."),
                action("A"),
                action("B"),
                section("Two", None),
                action("C"),
                markdown("Text."),
                main,
            ]))
            .is_empty()
        );
    }

    #[test]
    fn more_than_seven_buttons_in_a_row_is_one_note_over_the_run() {
        let eight: Vec<Value> = (0..8).map(|each| action(&format!("Do {each}"))).collect();
        let mut blocks = vec![markdown("Pick one.")];
        blocks.extend(eight);
        let notes = written(Value::Array(blocks));
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1, "blocks[1] to blocks[8]");
        assert!(notes[0].2.starts_with("8 buttons in a row"));
        let seven: Vec<Value> = (0..7).map(|each| action(&format!("Do {each}"))).collect();
        assert!(written(Value::Array(seven)).is_empty());
    }

    #[test]
    fn a_long_table_cell_reads_better_as_facts_or_a_checklist() {
        let long = "word ".repeat(20);
        let notes = written(json!([
            { "_tag": "table", "columns": ["Chunk", "Gap"], "rows": [["1", long], ["2", "none"]] },
        ]));
        assert_eq!(notes[0].0, Tone::Info);
        assert_eq!(notes[0].1, "blocks[0].table");
        assert!(notes[0].2.starts_with("a table cell of 100 letters"));
    }

    #[test]
    fn markdown_that_fakes_a_heading_or_a_table_is_named() {
        let notes = written(json!([
            markdown("## Where it runs\n\nIn the window."),
            markdown("**Who builds what:**\n\n- agent: a request"),
            markdown("| a | b |\n|---|---|\n| 1 | 2 |"),
            markdown(&"A long sentence. ".repeat(40)),
            markdown("```sh\n# a comment\n```"),
        ]));
        let found: Vec<(&str, &str)> = notes
            .iter()
            .map(|(_, at, message)| (at.as_str(), &message[..20]))
            .collect();
        assert_eq!(
            found,
            [
                ("blocks[0].markdown", "a heading inside Mar"),
                ("blocks[1].markdown", "a bold first line st"),
                ("blocks[2].markdown", "a table written in M"),
                ("blocks[3].markdown", "680 letters of Markd"),
            ]
        );
        assert!(notes[1].2.contains("a `section` titled `Who builds what`"));
    }

    #[test]
    fn a_long_badge_or_chip_is_named_with_its_text() {
        let notes = written(json!([
            { "_tag": "checklist", "checks": [
                { "tone": "ok", "label": "Tests", "chips": ["short", "a chip that runs well past a word or two"] }
            ] },
        ]));
        assert_eq!(notes[0].1, "blocks[0].checklist.checks");
        assert!(
            notes[0]
                .2
                .starts_with("a badge of 40 letters, `a chip that runs")
        );
    }

    #[test]
    fn a_pictures_alt_should_not_repeat_its_caption() {
        let notes = written(json!([
            { "_tag": "image", "alt": "The bar", "caption": "the bar " },
            { "_tag": "image", "alt": "The sketch bar over a drawing", "caption": "Tinted" },
        ]));
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1, "blocks[0].image.alt");
    }

    #[test]
    fn folds_go_two_deep() {
        let notes = written(json!([
            section("One", Some(5)),
            section("Two", Some(3)),
            section("Three", Some(1)),
            markdown("Inside three."),
            markdown("Inside two."),
            markdown("Inside one."),
            section("Four", Some(1)),
            markdown("Inside four."),
        ]));
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1, "blocks[2].section.folds");
    }

    #[test]
    fn a_long_section_title_says_the_rest_in_its_first_sentence() {
        let title = "Keep the page and name the run when a save is refused by the API";
        let notes = written(json!([section(title, None)]));
        assert_eq!(notes[0].1, "blocks[0].section.title");
        assert!(notes[0].2.starts_with("a section title of 64 letters"));
    }

    #[test]
    fn a_question_has_two_to_four_options_and_one_recommended() {
        let notes = written(json!([
            tabs(&["A · Cut around (recommended)", "B · Hide"]),
            tabs(&["Only one (recommended)"]),
            tabs(&["A", "B", "C", "D", "E (recommended)"]),
            tabs(&["A", "B"]),
            { "_tag": "tabs", "label": "View", "options": [{ "value": "a", "label": "A" }], "chosen": "a" },
        ]));
        let found: Vec<(&str, &str)> = notes
            .iter()
            .map(|(_, at, message)| (at.as_str(), &message[..22]))
            .collect();
        assert_eq!(
            found,
            [
                ("blocks[1].tabs.options", "a question with 1 opti"),
                ("blocks[2].tabs.options", "a question with 5 opti"),
                ("blocks[3].tabs.options", "no option says it's re"),
            ]
        );
    }

    #[test]
    fn the_check_reads_only_the_kinds_its_rules_look_at() {
        assert!(reads("markdown") && reads("tabs") && reads("headline") && reads("options"));
        assert!(!reads("row") && !reads("graph") && !reads("stored"));
    }

    #[test]
    fn an_options_question_has_two_to_four_choices_and_names_its_recommendation() {
        let options = |values: &[&str], recommended: Option<&str>| {
            let options: Vec<Value> = values
                .iter()
                .map(|value| json!({ "value": value, "label": value, "pros": [], "cons": [] }))
                .collect();
            json!({ "_tag": "options", "label": "Where", "options": options, "recommended": recommended })
        };
        let notes = written(json!([
            options(&["a", "b"], Some("a")),
            options(&["a"], Some("a")),
            options(&["a", "b", "c", "d", "e"], Some("a")),
            options(&["a", "b"], None),
        ]));
        let places: Vec<&str> = notes.iter().map(|(_, at, _)| at.as_str()).collect();
        assert_eq!(
            places,
            [
                "blocks[1].options.options",
                "blocks[2].options.options",
                "blocks[3].options.options",
            ]
        );
        assert!(notes[0].2.ends_with("give it 2 to 4"));
        assert!(notes[1].2.ends_with("so split it in two"));
        assert!(
            notes[2]
                .2
                .ends_with("name the one you'd pick as `recommended`")
        );
    }

    #[test]
    fn notes_come_in_the_order_of_their_blocks() {
        assert_eq!(
            places(json!([
                section(
                    "A title that goes on and on and on past what a heading should hold",
                    None
                ),
                code(None),
                markdown("## Heading\n\n| a |\n|---|\n| 1 |"),
            ])),
            [
                "blocks[0].section.title",
                "blocks[1].code.language",
                "blocks[2].markdown",
                "blocks[2].markdown",
            ]
        );
    }

    #[test]
    fn a_long_block_that_already_has_a_note_isnt_also_called_long() {
        let notes = check(&page(json!([markdown(&format!(
            "| a |\n|---|\n{}",
            "x".repeat(700)
        ))])));
        assert_eq!(notes.len(), 1);
    }
}
