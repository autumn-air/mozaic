use mozaic_ui::{
    Action, Block, ChoiceOption, Emphasis, Form, FormField, FormInput, NumberRange, SectionHeading,
    Table,
};

use crate::mozaic_canvas::{PACKAGE, PanelKindSize, PanelSizes, PanelSizing, SizeKind};

const SET: &str = "set-kind-look";
const LEAST: u32 = 240;
const MOST_WIDE: u32 = 2400;
const LEAST_TALL: u32 = 160;
const MOST_TALL: u32 = 1600;
const STEP: u32 = 20;
const STARTING_SIZE: (u16, u16) = (720, 460);
const FOLLOWS: &str = "Follows starting size";
const NO_NUMBER: &str = "—";
const LEAST_TEXT: u32 = 80;
const MOST_TEXT: u32 = 150;
const TEXT_STEP: u32 = 10;

const KINDS: [SizeKind; 6] = [
    SizeKind::Terminal,
    SizeKind::File,
    SizeKind::Sketch,
    SizeKind::WebPage,
    SizeKind::Claude,
    SizeKind::Apps,
];

fn id(kind: &SizeKind) -> &'static str {
    match kind {
        SizeKind::Terminal => "terminal",
        SizeKind::File => "file",
        SizeKind::Sketch => "sketch",
        SizeKind::WebPage => "web-page",
        SizeKind::Claude => "claude",
        SizeKind::Apps => "apps",
    }
}

fn name(kind: &SizeKind) -> &'static str {
    match kind {
        SizeKind::Terminal => "Terminal",
        SizeKind::File => "File",
        SizeKind::Sketch => "Sketch",
        SizeKind::WebPage => "Web page",
        SizeKind::Claude => "Claude's panels",
        SizeKind::Apps => "Apps (Settings, Git, Queue…)",
    }
}

fn opens_name(opens: PanelSizing) -> &'static str {
    match opens {
        PanelSizing::FitToContent => "Fit to content",
        PanelSizing::Fixed => "Fixed",
    }
}

fn opens_value(opens: PanelSizing) -> &'static str {
    match opens {
        PanelSizing::FitToContent => "fit-to-content",
        PanelSizing::Fixed => "fixed",
    }
}

pub fn of<'a>(sizes: &'a PanelSizes, kind: &SizeKind) -> &'a PanelKindSize {
    match kind {
        SizeKind::Terminal => &sizes.terminal,
        SizeKind::File => &sizes.file,
        SizeKind::Sketch => &sizes.sketch,
        SizeKind::WebPage => &sizes.web_page,
        SizeKind::Claude => &sizes.claude,
        SizeKind::Apps => &sizes.apps,
    }
}

pub fn with(mut sizes: PanelSizes, kind: &SizeKind, size: PanelKindSize) -> PanelSizes {
    match kind {
        SizeKind::Terminal => sizes.terminal = size,
        SizeKind::File => sizes.file = size,
        SizeKind::Sketch => sizes.sketch = size,
        SizeKind::WebPage => sizes.web_page = size,
        SizeKind::Claude => sizes.claude = size,
        SizeKind::Apps => sizes.apps = size,
    }
    sizes
}

const LEAST_SCALE: u32 = 50;
const MOST_SCALE: u32 = 200;

pub fn checked_scale(percent: u32) -> Result<(), String> {
    if !(LEAST_SCALE..=MOST_SCALE).contains(&percent) {
        return Err(format!(
            "a panel's text size is {LEAST_SCALE}% to {MOST_SCALE}%, not {percent}%"
        ));
    }
    Ok(())
}

pub fn with_text(sizes: PanelSizes, kind: &SizeKind, percent: u32) -> Result<PanelSizes, String> {
    let now = of(&sizes, kind).clone();
    let text = checked_text(percent)?;
    Ok(with(sizes, kind, PanelKindSize { text, ..now }))
}

pub fn checked(width: u32, height: u32) -> Result<(), String> {
    if !(LEAST..=MOST_WIDE).contains(&width) || !(LEAST_TALL..=MOST_TALL).contains(&height) {
        return Err(format!(
            "a panel's size is {LEAST} to {MOST_WIDE} wide and {LEAST_TALL} to {MOST_TALL} tall, not {width} × {height}"
        ));
    }
    Ok(())
}

pub fn checked_text(text: u32) -> Result<u8, String> {
    if !(LEAST_TEXT..=MOST_TEXT).contains(&text) {
        return Err(format!(
            "text size is {LEAST_TEXT}% to {MOST_TEXT}%, not {text}%"
        ));
    }
    u8::try_from(text).map_err(|error| error.to_string())
}

fn only_text_changed(before: &PanelKindSize, after: &PanelKindSize) -> bool {
    before.text != after.text
        && opens_value(before.opens) == opens_value(after.opens)
        && (before.width, before.height) == (after.width, after.height)
}

fn is_held(size: &PanelKindSize) -> bool {
    size.chosen == Some(true)
        || opens_value(size.opens) != opens_value(PanelSizing::Fixed)
        || (size.width, size.height) != STARTING_SIZE
}

pub fn followed(sizes: PanelSizes, kind: &SizeKind) -> PanelSizes {
    let (width, height) = STARTING_SIZE;
    let size = PanelKindSize {
        opens: PanelSizing::Fixed,
        width,
        height,
        text: of(&sizes, kind).text,
        chosen: None,
    };
    with(sizes, kind, size)
}

pub fn resized(
    sizes: PanelSizes,
    kind: &SizeKind,
    opens: Option<PanelSizing>,
    width: u32,
    height: u32,
    text: Option<u32>,
) -> Result<PanelSizes, String> {
    checked(width, height)?;
    let now = of(&sizes, kind);
    let text = text.map_or(Ok(now.text), checked_text)?;
    let mut size = PanelKindSize {
        opens: opens.unwrap_or(now.opens),
        width: u16::try_from(width).map_err(|error| error.to_string())?,
        height: u16::try_from(height).map_err(|error| error.to_string())?,
        text,
        chosen: now.chosen,
    };
    if !only_text_changed(now, &size) {
        size.chosen = Some(true);
    }
    Ok(with(sizes, kind, size))
}

fn number(least: u32, most: u32) -> FormInput {
    FormInput::Number(NumberRange {
        min: i32::try_from(least).ok(),
        max: i32::try_from(most).ok(),
        step: Some(STEP),
        suffix: Some("px".to_owned()),
    })
}

fn field(name: &str, label: &str, input: FormInput, value: String) -> FormField {
    FormField {
        name: name.to_owned(),
        label: label.to_owned(),
        input,
        value,
        segmented: None,
    }
}

fn summary(size: &PanelKindSize) -> String {
    if !is_held(size) {
        return format!("{FOLLOWS} · {}%", size.text);
    }
    format!(
        "{} · {} × {} · {}%",
        opens_name(size.opens),
        size.width,
        size.height,
        size.text
    )
}

fn row(kind: &SizeKind, size: &PanelKindSize) -> Vec<String> {
    let [opens, width, height] = if is_held(size) {
        [
            opens_name(size.opens).to_owned(),
            size.width.to_string(),
            size.height.to_string(),
        ]
    } else {
        [FOLLOWS, NO_NUMBER, NO_NUMBER].map(str::to_owned)
    };
    vec![
        name(kind).to_owned(),
        opens,
        width,
        height,
        format!("{}%", size.text),
    ]
}

fn button(label: &str, payload: serde_json::Value, emphasis: Option<Emphasis>) -> Action {
    Action {
        label: label.to_owned(),
        request: format!("{PACKAGE}/{SET}"),
        payload: payload.to_string(),
        strm: None,
        confirm: None,
        emphasis,
        icon: None,
        hint: None,
    }
}

fn buttons(kind: &SizeKind, size: &PanelKindSize) -> Vec<Action> {
    let save = button("Save", serde_json::json!({ "kind": id(kind) }), None);
    let follow = is_held(size).then(|| {
        button(
            "Follow starting size",
            serde_json::json!({ "kind": id(kind), "follow": true }),
            Some(Emphasis::Quiet),
        )
    });
    std::iter::once(save).chain(follow).collect()
}

fn row_form(kind: &SizeKind, size: &PanelKindSize) -> Block {
    let label = name(kind);
    let opens = [PanelSizing::FitToContent, PanelSizing::Fixed]
        .iter()
        .map(|each| ChoiceOption {
            value: opens_value(*each).to_owned(),
            label: opens_name(*each).to_owned(),
        })
        .collect();
    Block::Form(Form {
        fields: vec![
            FormField {
                segmented: Some(true),
                ..field(
                    "opens",
                    &format!("{label} opens"),
                    FormInput::Choice { value: opens },
                    opens_value(size.opens).to_owned(),
                )
            },
            field(
                "width",
                "Most width",
                number(LEAST, MOST_WIDE),
                size.width.to_string(),
            ),
            field(
                "height",
                "Most height",
                number(LEAST_TALL, MOST_TALL),
                size.height.to_string(),
            ),
            field(
                "text",
                "Text size",
                FormInput::Number(NumberRange {
                    min: i32::try_from(LEAST_TEXT).ok(),
                    max: i32::try_from(MOST_TEXT).ok(),
                    step: Some(TEXT_STEP),
                    suffix: Some("%".to_owned()),
                }),
                size.text.to_string(),
            ),
        ],
        buttons: buttons(kind, size),
        off: None,
        preview: None,
        anchor: None,
    })
}

pub fn editor(sizes: &PanelSizes) -> Vec<Block> {
    let rows = KINDS
        .iter()
        .map(|kind| row(kind, of(sizes, kind)))
        .collect();
    let table = Block::Table(Table {
        sorted: None,
        cells: None,
        selectable: None,
        sortable: None,
        columns: ["Kind", "Opens", "Width", "Height", "Text"]
            .map(str::to_owned)
            .to_vec(),
        rows,
    });
    let folded = KINDS.iter().flat_map(|kind| {
        let size = of(sizes, kind);
        [
            Block::Section(SectionHeading {
                rename: None,
                title: name(kind).to_owned(),
                count: Some(summary(size)),
                folds: Some(1),
                closed: Some(true),
                sort: None,
                actions: Vec::new(),
                priority: None,
                remember: None,
                check: None,
            }),
            row_form(kind, size),
        ]
    });
    [
        Block::Heading {
            value: "New panel sizes".to_owned(),
        },
        Block::Text {
            value: "How each kind of panel opens: Fit to content makes it only as big as what it shows needs, up to the width and height, and Fixed makes it exactly that size. A panel's ⋮ menu has Size, then Use this size for new panels of its kind.".to_owned(),
        },
        table,
    ]
    .into_iter()
    .chain(folded)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starting() -> PanelSizes {
        let size = || PanelKindSize {
            opens: PanelSizing::Fixed,
            width: 720,
            height: 460,
            text: 100,
            chosen: None,
        };
        PanelSizes {
            terminal: size(),
            file: size(),
            sketch: size(),
            web_page: size(),
            claude: size(),
            apps: size(),
        }
    }

    #[test]
    fn a_kind_saves_its_own_row_and_leaves_the_others() {
        let sizes = resized(
            starting(),
            &SizeKind::File,
            Some(PanelSizing::FitToContent),
            760,
            900,
            None,
        )
        .unwrap();
        assert_eq!(sizes.file.width, 760);
        assert_eq!(sizes.file.height, 900);
        assert_eq!(opens_value(sizes.file.opens), "fit-to-content");
        assert_eq!(sizes.terminal.width, 720);
        assert_eq!(opens_value(sizes.apps.opens), "fixed");
    }

    #[test]
    fn using_a_panels_size_keeps_whether_its_kind_fits() {
        let fits = resized(
            starting(),
            &SizeKind::Sketch,
            Some(PanelSizing::FitToContent),
            720,
            900,
            None,
        )
        .unwrap();
        let sizes = resized(fits, &SizeKind::Sketch, None, 860, 620, None).unwrap();
        assert_eq!(opens_value(sizes.sketch.opens), "fit-to-content");
        assert_eq!((sizes.sketch.width, sizes.sketch.height), (860, 620));
    }

    #[test]
    fn a_kinds_text_size_is_kept_with_its_size_and_held_to_80_to_150() {
        let sizes = resized(starting(), &SizeKind::File, None, 720, 460, Some(120)).unwrap();
        assert_eq!(sizes.file.text, 120);
        assert_eq!(sizes.terminal.text, 100);
        let kept = resized(sizes, &SizeKind::File, None, 800, 500, None).unwrap();
        assert_eq!(kept.file.text, 120);
        assert!(resized(starting(), &SizeKind::File, None, 720, 460, Some(60)).is_err());
        assert!(resized(starting(), &SizeKind::File, None, 720, 460, Some(200)).is_err());
    }

    #[test]
    fn a_kinds_text_can_be_set_alone_and_a_panels_scale_is_held_to_50_to_200() {
        let sizes = with_text(starting(), &SizeKind::Sketch, 130).unwrap();
        assert_eq!(sizes.sketch.text, 130);
        assert_eq!(sizes.sketch.width, 720);
        assert!(with_text(starting(), &SizeKind::Sketch, 160).is_err());
        assert!(checked_scale(50).is_ok());
        assert!(checked_scale(49).is_err());
        assert!(checked_scale(201).is_err());
    }

    #[test]
    fn saving_a_row_holds_it_even_at_the_starting_numbers() {
        let saved = resized(
            starting(),
            &SizeKind::File,
            Some(PanelSizing::Fixed),
            720,
            460,
            Some(100),
        )
        .unwrap();
        assert_eq!(saved.file.chosen, Some(true));
        assert_eq!(saved.terminal.chosen, None);
        let used = resized(starting(), &SizeKind::Sketch, None, 720, 460, None).unwrap();
        assert_eq!(used.sketch.chosen, Some(true));
    }

    #[test]
    fn changing_only_a_rows_text_leaves_its_size_following_the_starting_one() {
        let from_the_form = resized(
            starting(),
            &SizeKind::File,
            Some(PanelSizing::Fixed),
            720,
            460,
            Some(120),
        )
        .unwrap();
        assert_eq!(from_the_form.file.chosen, None);
        let from_a_menu = with_text(starting(), &SizeKind::Sketch, 130).unwrap();
        assert_eq!(from_a_menu.sketch.chosen, None);
        let held = resized(starting(), &SizeKind::Apps, None, 720, 460, None).unwrap();
        let after = resized(
            held,
            &SizeKind::Apps,
            Some(PanelSizing::Fixed),
            720,
            460,
            Some(120),
        )
        .unwrap();
        assert_eq!(after.apps.chosen, Some(true));
    }

    fn button_labels(sizes: &PanelSizes, kind: &SizeKind) -> Vec<String> {
        let Block::Form(form) = row_form(kind, of(sizes, kind)) else {
            panic!("a row is a form");
        };
        form.buttons
            .into_iter()
            .map(|button| button.label)
            .collect()
    }

    #[test]
    fn a_held_row_that_follows_again_goes_back_to_the_starting_size_and_keeps_its_text() {
        let held = resized(
            starting(),
            &SizeKind::File,
            Some(PanelSizing::FitToContent),
            900,
            600,
            None,
        )
        .unwrap();
        let held = with_text(held, &SizeKind::File, 120).unwrap();
        let following = followed(held, &SizeKind::File);
        assert_eq!(following.file.chosen, None);
        assert_eq!(opens_value(following.file.opens), "fixed");
        assert_eq!((following.file.width, following.file.height), (720, 460));
        assert_eq!(following.file.text, 120);
    }

    #[test]
    fn only_a_held_row_offers_to_follow_the_starting_size() {
        let follow = "Follow starting size".to_owned();
        assert!(!button_labels(&starting(), &SizeKind::File).contains(&follow));
        let text_only = with_text(starting(), &SizeKind::File, 120).unwrap();
        assert!(!button_labels(&text_only, &SizeKind::File).contains(&follow));
        let chosen = resized(starting(), &SizeKind::File, None, 720, 460, None).unwrap();
        assert!(button_labels(&chosen, &SizeKind::File).contains(&follow));
        assert!(
            !button_labels(&followed(chosen, &SizeKind::File), &SizeKind::File).contains(&follow)
        );
        let mut by_numbers = starting();
        by_numbers.file.width = 900;
        assert!(button_labels(&by_numbers, &SizeKind::File).contains(&follow));
        let mut by_fit = starting();
        by_fit.file.opens = PanelSizing::FitToContent;
        assert!(button_labels(&by_fit, &SizeKind::File).contains(&follow));
    }

    #[test]
    fn a_row_that_follows_the_starting_size_says_so_with_its_text_and_no_numbers() {
        let text_only = with_text(starting(), &SizeKind::File, 120).unwrap();
        let held = resized(text_only, &SizeKind::Apps, None, 720, 460, None).unwrap();
        let blocks = editor(&held);
        let Some(Block::Table(table)) = blocks.get(2) else {
            panic!("the table follows the words");
        };
        assert_eq!(
            table.rows[1],
            ["File", "Follows starting size", "—", "—", "120%"]
        );
        assert_eq!(table.rows[5][1..], ["Fixed", "720", "460", "100%"]);
        let counted: Vec<&str> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Section(heading) => heading.count.as_deref(),
                _ => None,
            })
            .collect();
        assert_eq!(counted[1], "Follows starting size · 120%");
        assert_eq!(counted[5], "Fixed · 720 × 460 · 100%");
    }

    #[test]
    fn a_size_outside_what_a_panel_takes_is_refused() {
        assert!(resized(starting(), &SizeKind::Apps, None, 100, 460, None).is_err());
        assert!(resized(starting(), &SizeKind::Apps, None, 720, 2000, None).is_err());
    }

    #[test]
    fn the_editor_has_a_row_and_a_folded_form_for_each_kind() {
        let blocks = editor(&starting());
        let Some(Block::Table(table)) = blocks.get(2) else {
            panic!("the table follows the words");
        };
        assert_eq!(table.rows.len(), 6);
        assert_eq!(
            table.rows[3],
            ["Web page", "Follows starting size", "—", "—", "100%"]
        );
        let forms = blocks
            .iter()
            .filter(|block| matches!(block, Block::Form(_)))
            .count();
        assert_eq!(forms, 6);
        let Some(Block::Form(form)) = blocks.last() else {
            panic!("the last kind's form ends the editor");
        };
        assert_eq!(form.buttons[0].request, "mozaic:canvas/set-kind-look");
        assert_eq!(form.buttons[0].payload, r#"{"kind":"apps"}"#);
    }
}
