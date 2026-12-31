use mozaic_ui::{
    Action, AskAction, Asked, Badge, Block, Card, Choice, ChoiceOption, Code, Does, Emphasis,
    EmptyState, Entry, Fact, Facts, FoldedText, Form, FormField, FormInput, Group,
    GroupArrangement, Grouping, Header, Item, ListEntry, Listing, Row, SectionHeading, Sent, Stat,
    Tone,
};
use mozaic_wit_json::{F64, U64};
use serde_json::json;

use crate::checks::{DAY_MS, UNDO_MS, can_undo, fix_of, written_text, yours};
use crate::models::label;
use crate::mozaic_tune::{
    Applied, Change, Counter, CounterKind, Finding, FixKind, Held, IdeaNote, ModelRow, ModelSource,
    ModelVerdict, MomentKind, Outcome, OutcomeWord, Proposal, ProposalKind, Quote, ReviewNote,
    Revision, SettingEdit, TuneUpState, UsageKind, UsageRow, UsageStatus, VerdictWord,
};
use crate::outcomes;
use crate::usage::{SAVED_SCRIPTS, is_script};

pub struct View<'a> {
    pub held: &'a [Held],
    pub last: Option<&'a ReviewNote>,
    pub reviewing: bool,
    pub clock: u64,
    pub noticed: &'a [(MomentKind, u32)],
    pub claudes: &'a [(String, String)],
    pub models: &'a [ModelRow],
    pub verdicts: &'a [ModelVerdict],
    pub checked: Option<u64>,
    pub usage: &'a [UsageRow],
    pub daily: &'a [(u32, u32)],
    pub keeping: Option<&'a str>,
    pub chosen: Option<&'a str>,
    pub ideas_checked: Option<u64>,
    pub ideas_ready: bool,
    pub findings: &'a [Finding],
    pub researched: Option<u64>,
}

fn requested(name: &str) -> String {
    format!("{}/{name}", crate::mozaic_tune::PACKAGE)
}

fn badge(text: String, tone: Option<Tone>, color: Option<&str>) -> Badge {
    Badge {
        text,
        tone,
        color: color.map(str::to_owned),
    }
}

fn action(label: &str, request: &str, id: &str) -> Action {
    Action {
        label: label.to_owned(),
        request: requested(request),
        payload: json!({ "id": id }).to_string(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn deny(id: &str) -> AskAction {
    AskAction {
        label: "Deny…".to_owned(),
        asked: Asked {
            request: requested("deny"),
            payload: json!({ "id": id }).to_string(),
            field: "reason".to_owned(),
            placeholder: "Why not? (optional)".to_owned(),
        },
        strm: None,
        emphasis: Some(Emphasis::Quiet),
        open_lines: None,
        open_text: None,
        draft: None,
    }
}

fn more_choices(id: &str, changes: bool) -> Block {
    let payload = json!({ "id": id }).to_string();
    let mut menu = vec![Entry {
        label: "Not yet".to_owned(),
        description: Some("Keep watching, and ask again later".to_owned()),
        current: false,
        does: Does::Request(Sent {
            request: "not-yet".to_owned(),
            payload: payload.clone(),
        }),
        fold: None,
        shortcut: None,
    }];
    if changes {
        menu.push(Entry {
            label: "Request changes…".to_owned(),
            description: None,
            current: false,
            does: Does::Ask(Asked {
                request: "request-changes".to_owned(),
                payload,
                field: "comment".to_owned(),
                placeholder: "What should it change?".to_owned(),
            }),
            fold: None,
            shortcut: None,
        });
    }
    Block::Menu(Item {
        text: "⋯".to_owned(),
        detail: None,
        tone: None,
        menu,
        more: None,
        popover: None,
        placing: None,
    })
}

fn accept_with_comments(id: &str) -> AskAction {
    AskAction {
        label: "Comment…".to_owned(),
        asked: Asked {
            request: requested("accept-with-comments"),
            payload: json!({ "id": id }).to_string(),
            field: "comment".to_owned(),
            placeholder: "What should change? For example: only for sketches".to_owned(),
        },
        strm: None,
        emphasis: Some(Emphasis::Quiet),
        open_lines: None,
        open_text: None,
        draft: None,
    }
}

fn code(text: String, language: &str) -> Block {
    Block::Code(Code {
        text,
        language: Some(language.to_owned()),
    })
}

fn section(title: &str, count: usize) -> Block {
    Block::Section(heading(title, count))
}

fn heading(title: &str, count: usize) -> SectionHeading {
    SectionHeading {
        rename: None,
        title: title.to_owned(),
        count: Some(count.to_string()),
        folds: None,
        closed: None,
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    }
}

fn lines(prefix: char, text: &str) -> Vec<String> {
    text.lines().map(|line| format!("{prefix}{line}")).collect()
}

fn setting_diff(setting: &SettingEdit) -> String {
    let (leaf, group) = setting
        .key
        .split_last()
        .map_or(("", &[][..]), |(leaf, group)| (leaf.as_str(), group));
    let mut table = vec![format!("extensions.\"{}\"", setting.extension)];
    table.extend(group.iter().cloned());
    format!(
        " [{}]\n-{leaf} = {}\n+{leaf} = {}",
        table.join("."),
        setting.was,
        setting.becomes
    )
}

pub fn diff_of(change: &Change) -> String {
    match change {
        Change::Edit(edit) => {
            let mut shown = lines('-', &edit.old);
            shown.extend(lines('+', &edit.new));
            shown.join("\n")
        }
        Change::Memory(note) => {
            let mut shown = vec![format!("+ memory/{}.md", note.file)];
            shown.extend(lines('+', &note.body));
            shown.push(format!("+ MEMORY.md: {}", note.description));
            shown.join("\n")
        }
        Change::Setting(setting) => setting_diff(setting),
        Change::Skill(note) => {
            let mut shown = vec![format!("+ ~/.claude/skills/{}/SKILL.md", note.name)];
            shown.extend(lines('+', crate::checks::skill_text(note).trim_end()));
            shown.join("\n")
        }
        Change::Task(task) => task.prompt.clone(),
        Change::Template(note) => {
            let mut shown = vec![format!("+ ~/.config/mozaic/workspaces/{}.toml", note.file)];
            shown.extend(note.panels.iter().map(|panel| format!("+ {panel}")));
            shown.join("\n")
        }
    }
}

fn preview_language(change: &Change) -> &'static str {
    match change {
        Change::Task(_) => "markdown",
        _ => "diff",
    }
}

fn fix_label(fix: FixKind) -> &'static str {
    match fix {
        FixKind::Panel => "A panel or sketch page",
        FixKind::Skill => "A skill",
        FixKind::Setting => "A setting",
        FixKind::Command => "A ⌘P command",
        FixKind::Extension => "An extension",
        FixKind::Template => "A workspace template",
    }
}

fn day_name(ms: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = (ms / 86_400_000) as i64 + 719_468;
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    format!("{} {day}", MONTHS[(month - 1) as usize])
}

fn accept_label(change: &Change) -> &'static str {
    match change {
        Change::Task(_) => "Ask your agent to make it",
        Change::Template(_) => "Save it as a template",
        _ => "Accept",
    }
}

fn place_name(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap_or(folder)
}

fn stat(label: &str, value: String) -> Stat {
    Stat {
        trend: None,
        label: label.to_owned(),
        value,
        change: None,
        tone: None,
    }
}

fn shown_panels(counter: &Counter) -> Vec<String> {
    match &counter.names {
        Some(names) if names.len() == counter.what.len() => names.clone(),
        _ => counter.what.clone(),
    }
}

fn shown_setting(counter: &Counter) -> String {
    match (counter.what.as_slice(), counter.names.as_deref()) {
        ([pkg, _], Some([_, label])) => {
            format!("{label} · {}", crate::words::short_unit(pkg))
        }
        _ => counter.what.join(" "),
    }
}

fn diff_shown(proposal: &Proposal) -> String {
    match (&proposal.change, &proposal.evidence) {
        (Change::Template(note), Some(counter)) => {
            let mut shown = vec![format!("+ ~/.config/mozaic/workspaces/{}.toml", note.file)];
            shown.extend(
                shown_panels(counter)
                    .iter()
                    .map(|panel| format!("+ {panel}")),
            );
            shown.join("\n")
        }
        _ => diff_of(&proposal.change),
    }
}

fn evidence_blocks(counter: &Counter) -> Vec<Block> {
    let mut stats = vec![
        stat(
            match counter.kind {
                CounterKind::Panel => "Opened",
                CounterKind::SettingFlip => "Switched back",
                CounterKind::PanelSet => "Panels",
                CounterKind::OlderReply | CounterKind::LongSkill => "Times",
                _ => "Runs",
            },
            match counter.kind {
                CounterKind::PanelSet => counter.what.len().to_string(),
                _ => counter.runs.to_string(),
            },
        ),
        stat("Days", counter.days.to_string()),
    ];
    if counter.kind == CounterKind::Pair {
        stats.push(stat("Apart", "< 2 min".to_owned()));
    }
    let mut blocks = vec![Block::Stats { value: stats }];
    match counter.kind {
        CounterKind::Command | CounterKind::Pair => {
            blocks.push(code(counter.what.join("\n"), "bash"));
        }
        CounterKind::Panel | CounterKind::LongSkill => {
            blocks.push(code(counter.what.join("\n"), "text"));
        }
        CounterKind::PanelSet => {
            blocks.push(code(shown_panels(counter).join("\n"), "text"));
        }
        CounterKind::SettingFlip => {
            blocks.push(code(shown_setting(counter), "text"));
        }
        CounterKind::OlderReply => {}
    }
    let place = counter.place.clone().or_else(|| {
        counter
            .folder
            .as_deref()
            .map(|folder| place_name(folder).to_owned())
    });
    for (at, label) in counter.last.iter().zip(["Last run", "Run before that"]) {
        blocks.push(Block::Row(Row {
            tone: None,
            label: label.to_owned(),
            detail: place.clone(),
            panel: None,
            at: Some(U64(at.0)),
        }));
    }
    blocks
}

fn kind_name(kind: ProposalKind) -> &'static str {
    match kind {
        ProposalKind::Rule => "Friction · ",
        ProposalKind::Memory => "Friction · memory · ",
        ProposalKind::Setting => "Friction · a setting · ",
        ProposalKind::Skill | ProposalKind::Task => "Automation · ",
        ProposalKind::Tidy => "Tidy-up · ",
    }
}

fn tidy_said(month: &str) -> String {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let named = month
        .split_once('-')
        .and_then(|(_, number)| number.parse::<usize>().ok())
        .and_then(|number| NAMES.get(number.wrapping_sub(1)));
    match named {
        Some(name) => format!("{name}'s tidy-up"),
        None => "Monthly tidy-up".to_owned(),
    }
}

fn said_of(proposal: &Proposal) -> String {
    if proposal.idea.is_some() {
        return String::new();
    }
    if proposal.row.is_some() {
        return "Model check".to_owned();
    }
    if let Some(note) = &proposal.tidy {
        return tidy_said(&note.month);
    }
    if proposal.revises.is_some() {
        return "Revises an earlier tune-up".to_owned();
    }
    if fixes_script(proposal) {
        return "Saved script".to_owned();
    }
    if proposal.usage.is_some() {
        return "Usage check".to_owned();
    }
    match proposal.kind {
        ProposalKind::Setting => "Friction · a setting".to_owned(),
        ProposalKind::Skill | ProposalKind::Task => "Automation".to_owned(),
        kind => format!("{}{}", kind_name(kind), proposal.scope),
    }
}

fn evidence(proposal: &Proposal) -> Badge {
    if proposal.idea.is_some() {
        return badge("Idea".to_owned(), None, Some("purple"));
    }
    if proposal.research.is_some() {
        return badge("Research-based".to_owned(), None, Some("teal"));
    }
    if let Some(note) = &proposal.tidy {
        return badge(
            note.last_cited
                .map_or("Not needed in 60 days".to_owned(), |at| {
                    format!("Last needed {}", day_name(at.0))
                }),
            Some(Tone::Idle),
            None,
        );
    }
    if let Some(row) = &proposal.row {
        return badge(
            format!("{} in 30 days", runs_said(row.runs)),
            Some(Tone::Idle),
            None,
        );
    }
    if fixes_script(proposal) {
        let said = match proposal.days {
            1 => "Not working · 1 day".to_owned(),
            days => format!("Not working · {days} days"),
        };
        return badge(said, Some(Tone::Warn), None);
    }
    if let Some(row) = &proposal.usage {
        return match row.status {
            UsageStatus::Unused => badge("Unused · 30 days".to_owned(), Some(Tone::Warn), None),
            _ => badge(
                format!("Used on {} of 30 days", row.days),
                Some(Tone::Idle),
                None,
            ),
        };
    }
    if let Some(counter) = &proposal.evidence {
        return match counter.days {
            0 | 1 => badge(
                format!("{} runs · 1 day", counter.runs),
                Some(Tone::Idle),
                None,
            ),
            days => badge(format!("Recurring · {days} days"), Some(Tone::Ok), None),
        };
    }
    match (
        proposal.days,
        proposal.quotes.iter().any(|quote| quote.verified),
    ) {
        (0, _) | (_, false) => badge("No words of yours".to_owned(), Some(Tone::Warn), None),
        (1, true) => badge("Single day".to_owned(), Some(Tone::Idle), None),
        (days, true) => badge(format!("Recurring · {days} days"), Some(Tone::Ok), None),
    }
}

fn badges_of(proposal: &Proposal) -> Vec<Badge> {
    let mut badges = vec![evidence(proposal)];
    let model_task =
        (proposal.row.is_some() || proposal.usage.is_some() || proposal.idea.is_some())
            && matches!(proposal.change, Change::Task(_));
    if let Some(fix) = fix_of(&proposal.change).filter(|_| !model_task) {
        badges.push(badge(fix_label(fix).to_owned(), None, Some("purple")));
    }
    if let (Some(size), ProposalKind::Rule | ProposalKind::Memory) = (proposal.size, proposal.kind)
    {
        badges.push(badge(
            format!("Always-on · {size} characters"),
            None,
            Some("blue"),
        ));
    }
    badges
}

fn fact_of(quote: &Quote) -> Fact {
    let place = quote
        .folder
        .as_deref()
        .and_then(|folder| folder.rsplit('/').next())
        .unwrap_or("a terminal");
    Fact {
        label: place.to_owned(),
        value: quote.words.clone(),
        tone: (!quote.verified).then_some(Tone::Warn),
        quoted: Some(true),
        detail: None,
        was: None,
        change: None,
        aside: None,
    }
}

fn words(proposal: &Proposal) -> Vec<Block> {
    if proposal.quotes.is_empty() {
        return Vec::new();
    }
    let rows: Vec<ListEntry> = proposal
        .quotes
        .iter()
        .filter(|quote| quote.verified)
        .map(|quote| {
            entry(Row {
                tone: None,
                label: "Open where you said it".to_owned(),
                detail: quote.folder.clone(),
                panel: Some(quote.terminal.clone()),
                at: Some(quote.at),
            })
        })
        .collect();
    let mut blocks = vec![Block::Facts(Facts {
        title: "Your words".to_owned(),
        facts: proposal.quotes.iter().map(fact_of).collect(),
        rows: Some(true),
    })];
    if !rows.is_empty() {
        blocks.push(Block::Listing(Listing {
            selectable: None,
            entries: rows,
            grouping: Grouping::AsGiven,
            fold_in_front: false,
            empty: None,
            reorder: None,
            stacked: None,
            fold_groups: None,
        }));
    }
    blocks
}

fn entry(row: Row) -> ListEntry {
    ListEntry {
        row,
        actions: Vec::new(),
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
        group: None,
        mark: None,
        hint: None,
        detail_lines: None,
        unfold: None,
    }
}

fn card(title: &str, holds: usize, said: String, badges: Vec<Badge>) -> Block {
    Block::Card(Card {
        holds: holds as u32,
        person: None,
        title: Some(title.to_owned()),
        path: None,
        said: Some(said).filter(|said| !said.is_empty()),
        badges,
        label: None,
        color: None,
        actions: Vec::new(),
        rail: false,
        priority: None,
    })
}

pub fn change_between(was: &Change, now: &Change) -> String {
    let mut shown = lines('-', &written_text(was));
    shown.extend(lines('+', &written_text(now)));
    shown.join("\n")
}

fn revised_block(revision: &Revision, proposal: &Proposal) -> Block {
    let said = if revision.said.is_empty() {
        "Rewritten to fit your comment".to_owned()
    } else {
        revision.said.clone()
    };
    Block::Facts(Facts {
        title: "Revised".to_owned(),
        facts: vec![
            Fact {
                label: "You said".to_owned(),
                value: revision.comment.clone(),
                tone: None,
                quoted: Some(true),
                detail: None,
                was: None,
                change: None,
                aside: None,
            },
            Fact {
                label: "Revised".to_owned(),
                value: said,
                tone: None,
                quoted: None,
                detail: Some(FoldedText {
                    label: "What changed from the proposal".to_owned(),
                    text: change_between(&revision.was, &proposal.change),
                }),
                was: None,
                change: None,
                aside: None,
            },
        ],
        rows: Some(true),
    })
}

fn removes_script(proposal: &Proposal) -> Option<&UsageRow> {
    proposal
        .usage
        .as_ref()
        .filter(|row| is_script(row) && row.status == UsageStatus::Unused)
}

fn fixes_script(proposal: &Proposal) -> bool {
    proposal
        .usage
        .as_ref()
        .is_some_and(|row| is_script(row) && row.status != UsageStatus::Unused)
}

fn open_script(name: &str) -> Action {
    Action {
        label: "Open it in Extensions".to_owned(),
        request: SHOW_EXTENSION.to_owned(),
        payload: json!({ "pkg": format!("{SCRIPT_PAGE}{name}") }).to_string(),
        strm: None,
        confirm: None,
        emphasis: Some(Emphasis::Primary),
        icon: None,
        hint: None,
    }
}

fn accept_block(proposal: &Proposal, claudes: &[(String, String)]) -> Block {
    let label = if let Some(note) = &proposal.tidy {
        if note.merge {
            "Merge them"
        } else {
            "Remove it"
        }
    } else if let Some(row) = removes_script(proposal) {
        return Block::Action(open_script(&row.name));
    } else if fixes_script(proposal) {
        "Ask your agent to fix it"
    } else if proposal.usage.is_some() {
        "Ask your agent to remove it"
    } else if proposal.idea.is_some() {
        match proposal.change {
            Change::Task(_) => "Ask your agent to build it",
            _ => "Change the setting",
        }
    } else {
        accept_label(&proposal.change)
    };
    let Some((latest, _)) = claudes
        .first()
        .filter(|_| matches!(proposal.change, Change::Task(_)))
    else {
        return Block::Action(Action {
            emphasis: Some(Emphasis::Primary),
            ..action(label, "accept", &proposal.id)
        });
    };
    Block::Form(Form {
        fields: vec![FormField {
            name: "terminal".to_owned(),
            label: "Claude in".to_owned(),
            input: FormInput::Choice {
                value: claudes
                    .iter()
                    .map(|(terminal, name)| ChoiceOption {
                        value: terminal.clone(),
                        label: name.clone(),
                    })
                    .collect(),
            },
            value: latest.clone(),
            segmented: None,
        }],
        buttons: vec![action(label, "accept-in", &proposal.id)],
        off: None,
        preview: None,
        anchor: None,
    })
}

fn choices(proposal: &Proposal, claudes: &[(String, String)]) -> Vec<Block> {
    let accept = accept_block(proposal, claudes);
    let plain = proposal.row.is_none()
        && proposal.tidy.is_none()
        && proposal.usage.is_none()
        && proposal.idea.is_none()
        && proposal.research.is_none();
    let mut others = Vec::new();
    if plain {
        others.push(Block::Ask(accept_with_comments(&proposal.id)));
    }
    others.push(Block::Ask(deny(&proposal.id)));
    others.push(more_choices(&proposal.id, plain));
    let mut row = Vec::new();
    let mut blocks = Vec::new();
    if matches!(accept, Block::Form(_)) {
        blocks.push(accept);
    } else {
        row.push(accept);
    }
    row.extend(others);
    blocks.push(Block::Group(Group {
        holds: row.len() as u32,
        arrangement: GroupArrangement::Row,
    }));
    blocks.extend(row);
    blocks
}

fn runs_said(runs: u32) -> String {
    match runs {
        1 => "1 run".to_owned(),
        runs => format!("{runs} runs"),
    }
}

fn model_detail(row: &ModelRow, verdict: Option<&ModelVerdict>) -> String {
    let ran = verdict.and_then(|verdict| verdict.ran_instead.as_deref());
    let mut parts = vec![match (row.source, ran) {
        (ModelSource::Parent, _) => format!("Asked for no model, so ran on {}", label(&row.model)),
        (_, Some(ran)) => format!("Asked for {}, ran on {}", label(&row.model), label(ran)),
        _ => label(&row.model),
    }];
    if let Some(effort) = &row.effort {
        parts.push(format!("{effort} effort"));
    }
    parts.push(if row.source == ModelSource::Parent {
        runs_said(row.runs)
    } else {
        format!("{} in 30 days", runs_said(row.runs))
    });
    parts.join(" · ")
}

fn model_badges(row: &ModelRow, verdict: Option<&ModelVerdict>, checked: bool) -> Vec<Badge> {
    let mut badges = Vec::new();
    if verdict.is_some_and(|verdict| verdict.ran_instead.is_some()) {
        badges.push(badge("Mismatch".to_owned(), Some(Tone::Warn), None));
    }
    if row.source == ModelSource::Parent {
        badges.push(badge("Inherited".to_owned(), Some(Tone::Warn), None));
    }
    let said = match verdict.map(|verdict| verdict.verdict) {
        Some(VerdictWord::Keep) => Some("Keep"),
        Some(VerdictWord::Change) => Some("Change"),
        Some(VerdictWord::NotReviewed) => Some("Not reviewed"),
        None => checked.then_some("Not reviewed"),
    };
    badges.extend(said.map(|said| badge(said.to_owned(), Some(Tone::Idle), None)));
    badges
}

fn models(view: &View) -> Vec<Block> {
    if view.models.is_empty() {
        return Vec::new();
    }
    let entries = view
        .models
        .iter()
        .map(|row| {
            let verdict = view.verdicts.iter().find(|verdict| verdict.row == row.id);
            ListEntry {
                badges: model_badges(row, verdict, view.checked.is_some()),
                ..entry(Row {
                    tone: None,
                    label: row.name.clone(),
                    detail: Some(model_detail(row, verdict)),
                    panel: None,
                    at: None,
                })
            }
        })
        .collect();
    vec![
        Block::Section(SectionHeading {
            rename: None,
            title: "Which model each thing runs on".to_owned(),
            count: Some(view.models.len().to_string()),
            folds: Some(1),
            closed: None,
            sort: None,
            actions: Vec::new(),
            priority: None,
            remember: None,
            check: None,
        }),
        Block::Listing(Listing {
            selectable: None,
            entries,
            grouping: Grouping::AsGiven,
            fold_in_front: false,
            empty: None,
            reorder: None,
            stacked: None,
            fold_groups: None,
        }),
    ]
}

const OWN_TOOLS: &str = "Claude Code's own tools";
const SKILLS: &str = "Skills";
const MEMORY_NOTES: &str = "Memory notes";
const OTHER: &str = "Other";
const SHOW_EXTENSION: &str = "mozaic:window/show-extension";
const SCRIPT_PAGE: &str = ":script:";

fn usage_group(row: &UsageRow) -> String {
    match (&row.unit, row.kind) {
        (Some(unit), _) => unit.clone(),
        (None, UsageKind::Extension) => row.name.clone(),
        (None, UsageKind::Skill) => SKILLS.to_owned(),
        (None, UsageKind::Memory) => MEMORY_NOTES.to_owned(),
        (None, UsageKind::Tool) => OWN_TOOLS.to_owned(),
        (None, _) => OTHER.to_owned(),
    }
}

fn usage_order(row: &UsageRow) -> (u8, String) {
    let kind = match row.kind {
        UsageKind::Extension => 0,
        UsageKind::Tool => 1,
        UsageKind::Panel => 2,
        UsageKind::Command => 3,
        UsageKind::Skill | UsageKind::Memory => 4,
    };
    (kind, row.name.clone())
}

fn usage_label(row: &UsageRow) -> String {
    let id = |name: &str| name.rsplit_once('/').map_or(name, |(_, id)| id).to_owned();
    match (row.kind, &row.unit) {
        _ if is_script(row) => row.name.clone(),
        (UsageKind::Tool, Some(_)) => format!("Tool {}", row.name),
        (UsageKind::Panel, Some(_)) => format!("Panel {}", id(&row.name)),
        (UsageKind::Command, Some(_)) => format!("Command {}", id(&row.name)),
        _ => row.name.clone(),
    }
}

fn since_days(row: &UsageRow, clock: u64) -> u64 {
    row.since
        .as_ref()
        .map_or(0, |since| clock.saturating_sub(since.0) / 86_400_000)
}

fn used_said(row: &UsageRow) -> String {
    format!(
        "Used on {} of 30 days · {} by you, {} by Claude",
        row.days, row.you, row.claude
    )
}

fn installed_said(row: &UsageRow, clock: u64) -> String {
    let came = if is_script(row) { "Saved" } else { "Installed" };
    match since_days(row, clock) {
        0 => format!("{came} today"),
        1 => format!("{came} yesterday"),
        days => format!("{came} {days} days ago"),
    }
}

fn usage_detail(row: &UsageRow, clock: u64) -> String {
    if let Some(reason) = &row.kept {
        return reason.clone();
    }
    match row.status {
        UsageStatus::Unused => "Unused for 30 days".to_owned(),
        UsageStatus::New => installed_said(row, clock),
        UsageStatus::Used | UsageStatus::Rarely => used_said(row),
    }
}

fn usage_badge(row: &UsageRow) -> Badge {
    if row.kept.is_some() {
        return badge("Kept".to_owned(), None, Some("purple"));
    }
    match row.status {
        UsageStatus::Used => badge("Used".to_owned(), Some(Tone::Ok), None),
        UsageStatus::Rarely => badge("Rarely".to_owned(), Some(Tone::Idle), None),
        UsageStatus::New => badge("New".to_owned(), Some(Tone::Idle), None),
        UsageStatus::Unused => badge("Unused".to_owned(), Some(Tone::Warn), None),
    }
}

fn row_action(label: &str, request: &str, row: &UsageRow) -> Action {
    Action {
        label: label.to_owned(),
        request: requested(request),
        payload: json!({ "row": row.id }).to_string(),
        strm: None,
        confirm: None,
        emphasis: Some(Emphasis::Quiet),
        icon: None,
        hint: None,
    }
}

fn keep_form(row: &UsageRow) -> Block {
    Block::Form(Form {
        fields: vec![FormField {
            name: "reason".to_owned(),
            label: format!("Why keep {}?", row.name),
            input: FormInput::Line {
                value: "For example: for releases only".to_owned(),
            },
            value: String::new(),
            segmented: None,
        }],
        buttons: vec![
            Action {
                emphasis: Some(Emphasis::Primary),
                ..row_action("Keep", "keep-usage", row)
            },
            Action {
                payload: "{}".to_owned(),
                ..row_action("Cancel", "cancel-keeping", row)
            },
        ],
        off: None,
        preview: None,
        anchor: None,
    })
}

fn unkeep_entry(row: &UsageRow) -> Entry {
    Entry {
        label: "Stop keeping".to_owned(),
        description: Some("Tune-ups may suggest dropping it again".to_owned()),
        current: false,
        does: Does::Request(Sent {
            request: "unkeep-usage".to_owned(),
            payload: json!({ "row": row.id }).to_string(),
        }),
        fold: None,
        shortcut: None,
    }
}

fn usage_entry(row: &UsageRow, clock: u64, keeping: bool) -> ListEntry {
    let mut listed = ListEntry {
        badges: vec![usage_badge(row)],
        ..entry(Row {
            tone: None,
            label: usage_label(row),
            detail: Some(usage_detail(row, clock)),
            panel: None,
            at: None,
        })
    };
    if row.kept.is_some() {
        listed.menu = vec![unkeep_entry(row)];
    } else if row.status == UsageStatus::Unused && !keeping {
        listed.actions = vec![row_action("Keep…", "start-keeping", row)];
    }
    listed
}

fn usage_evidence(row: &UsageRow) -> Vec<Block> {
    vec![
        Block::Stats {
            value: vec![
                stat("Days used", row.days.to_string()),
                stat("By you", row.you.to_string()),
                stat("By Claude", row.claude.to_string()),
            ],
        },
        Block::Row(Row {
            tone: None,
            label: usage_label(row),
            detail: Some(if row.status == UsageStatus::Unused {
                "Unused for 30 days".to_owned()
            } else {
                used_said(row)
            }),
            panel: None,
            at: row.last.as_ref().map(|last| U64(last.0)),
        }),
    ]
}

fn plain_listing(entries: Vec<ListEntry>) -> Block {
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

fn group_blocks(parts: &[&UsageRow], view: &View, carrier: Option<&UsageRow>) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut pending: Vec<ListEntry> = Vec::new();
    if carrier.is_some_and(|row| view.keeping == Some(row.id.as_str())) {
        blocks.extend(carrier.map(keep_form));
    }
    for row in parts {
        let keeping = view.keeping == Some(row.id.as_str());
        pending.push(usage_entry(row, view.clock, keeping));
        if keeping {
            blocks.push(plain_listing(std::mem::take(&mut pending)));
            blocks.push(keep_form(row));
        }
    }
    if !pending.is_empty() {
        blocks.push(plain_listing(pending));
    }
    blocks
}

fn heading_said(row: &UsageRow, clock: u64) -> String {
    if let Some(reason) = &row.kept {
        return format!("kept, {reason}");
    }
    match row.status {
        UsageStatus::Used | UsageStatus::Rarely => format!("used on {} of 30 days", row.days),
        UsageStatus::Unused => "unused for 30 days".to_owned(),
        UsageStatus::New => installed_said(row, clock).to_lowercase(),
    }
}

fn usage_section(
    title: String,
    count: Option<String>,
    actions: Vec<Action>,
    blocks: Vec<Block>,
) -> Vec<Block> {
    let mut found = vec![Block::Section(SectionHeading {
        rename: None,
        title,
        count,
        folds: Some(blocks.len() as u32),
        closed: Some(true),
        sort: None,
        actions,
        priority: None,
        remember: None,
        check: None,
    })];
    found.extend(blocks);
    found
}

fn over_days(label: &str, counts: impl Iterator<Item = u32>) -> Stat {
    let counts: Vec<u32> = counts.collect();
    let total = counts
        .iter()
        .fold(0u32, |sum, count| sum.saturating_add(*count));
    Stat {
        trend: (total > 0).then(|| counts.iter().map(|count| F64(f64::from(*count))).collect()),
        ..stat(label, total.to_string())
    }
}

fn daily_uses(daily: &[(u32, u32)]) -> Option<Block> {
    if daily.iter().all(|(you, claude)| *you == 0 && *claude == 0) {
        return None;
    }
    Some(Block::Stats {
        value: vec![
            over_days("Uses by you, 30 days", daily.iter().map(|(you, _)| *you)),
            over_days(
                "Uses by Claude, 30 days",
                daily.iter().map(|(_, claude)| *claude),
            ),
        ],
    })
}

fn usage(view: &View) -> Vec<Block> {
    if view.usage.is_empty() {
        return Vec::new();
    }
    let mut groups: Vec<String> = view.usage.iter().map(usage_group).collect();
    groups.sort_by_key(|group| (leading(group), group.clone()));
    groups.dedup();
    let unused = view
        .usage
        .iter()
        .filter(|row| row.status == UsageStatus::Unused && row.kept.is_none())
        .filter(|row| row.kind != UsageKind::Extension)
        .count();
    let mut inside: Vec<Block> = daily_uses(view.daily).into_iter().collect();
    for group in groups {
        let members: Vec<&UsageRow> = view
            .usage
            .iter()
            .filter(|row| usage_group(row) == group)
            .collect();
        let carrier = members
            .iter()
            .copied()
            .find(|row| row.kind == UsageKind::Extension);
        let mut parts: Vec<&UsageRow> = members
            .iter()
            .copied()
            .filter(|row| row.kind != UsageKind::Extension)
            .collect();
        parts.sort_by_key(|row| usage_order(row));
        let loose = parts
            .iter()
            .filter(|row| row.status == UsageStatus::Unused && row.kept.is_none())
            .count();
        let count = (loose > 0).then(|| format!("{loose} unused"));
        let title = match carrier {
            Some(row) => format!("{group} · {}", heading_said(row, view.clock)),
            None => group.clone(),
        };
        let actions = match carrier {
            Some(row) if row.kept.is_some() => {
                vec![row_action("Stop keeping", "unkeep-usage", row)]
            }
            Some(row)
                if row.status == UsageStatus::Unused && view.keeping != Some(row.id.as_str()) =>
            {
                vec![row_action("Keep…", "start-keeping", row)]
            }
            _ => Vec::new(),
        };
        inside.extend(usage_section(
            title,
            count,
            actions,
            group_blocks(&parts, view, carrier),
        ));
    }
    let mut blocks = vec![Block::Section(SectionHeading {
        rename: None,
        title: "What you use, and what you don't".to_owned(),
        count: (unused > 0).then(|| format!("{unused} unused")),
        folds: Some(inside.len() as u32),
        closed: None,
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    })];
    blocks.extend(inside);
    blocks
}

fn leading(group: &str) -> u8 {
    match group {
        SAVED_SCRIPTS => 1,
        OWN_TOOLS => 2,
        SKILLS => 3,
        MEMORY_NOTES => 4,
        OTHER => 5,
        _ => 0,
    }
}

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn shown_date(text: &str) -> String {
    match crate::findings::parse_date(text) {
        Some(date) => {
            let month = MONTH_NAMES[date.month as usize - 1];
            match date.day {
                Some(day) => format!("{month} {day}, {}", date.year),
                None => format!("{month} {}", date.year),
            }
        }
        None => text.to_owned(),
    }
}

fn link_text(title: &str) -> String {
    title
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | '\\' | '*' | '_'))
        .collect()
}

fn link(title: &str, url: &str) -> String {
    format!(
        "[{}]({})",
        link_text(title),
        url.replace('(', "%28").replace(')', "%29")
    )
}

fn research_evidence(id: &str, findings: &[Finding]) -> Vec<Block> {
    let value = match findings.iter().find(|found| found.id == id) {
        Some(found) => format!(
            "Read on the web: {} · {} · published {}",
            link(&found.title, &found.url),
            found.host,
            shown_date(&found.published)
        ),
        None => "From a page Tune-ups read, which it no longer keeps".to_owned(),
    };
    vec![Block::Markdown { value }]
}

fn adds_text(proposal: &Proposal) -> Vec<Block> {
    let text = match &proposal.change {
        Change::Edit(edit) => edit.new.clone(),
        Change::Memory(note) => note.body.clone(),
        _ => return Vec::new(),
    };
    vec![
        Block::Caption {
            value: format!("Adds to {}:", proposal.scope),
        },
        Block::Markdown {
            value: text
                .lines()
                .map(|line| format!("> {line}"))
                .collect::<Vec<_>>()
                .join("\n"),
        },
    ]
}

fn short_date(text: &str, year: Option<i64>) -> String {
    match crate::findings::parse_date(text) {
        Some(date) => {
            let month = MONTH_NAMES[date.month as usize - 1];
            let mut said = match date.day {
                Some(day) => format!("{month} {day}"),
                None => month.to_owned(),
            };
            if year.is_some_and(|year| year != date.year) {
                said = format!("{said}, {}", date.year);
            }
            said
        }
        None => text.to_owned(),
    }
}

fn finding_blocks(found: &Finding) -> Vec<Block> {
    let year = crate::findings::parse_date(&found.fetched).map(|date| date.year);
    let mut blocks = vec![
        Block::Markdown {
            value: link(&found.title, &found.url),
        },
        Block::Caption {
            value: format!(
                "{} · published {} · checked {}",
                found.host,
                short_date(&found.published, year),
                short_date(&found.fetched, year)
            ),
        },
    ];
    blocks.push(match &found.practice {
        Some(practice) => Block::Facts(Facts {
            title: String::new(),
            facts: vec![Fact {
                label: String::new(),
                value: found.takeaway.clone(),
                tone: None,
                quoted: None,
                detail: Some(FoldedText {
                    label: "The practice it suggests".to_owned(),
                    text: practice.clone(),
                }),
                was: None,
                change: None,
                aside: None,
            }],
            rows: Some(true),
        }),
        None => Block::Text {
            value: found.takeaway.clone(),
        },
    });
    blocks
}

fn whats_new_empty(view: &View) -> Block {
    let (title, detail) = match view.researched {
        Some(at) => (
            "Nothing new from the last reading".to_owned(),
            format!(
                "Tune-ups last read the pages it may read on {}, and found nothing it could check against the page.",
                day_name(at)
            ),
        ),
        None => (
            "Nothing read yet".to_owned(),
            "It reads once a week while Read what's new is on in Settings → Tune.".to_owned(),
        ),
    };
    Block::Empty(EmptyState {
        icon: Some("sliders".to_owned()),
        title,
        detail: Some(detail),
        action: None,
    })
}

fn whats_new(view: &View) -> Vec<Block> {
    let inside: Vec<Block> = if view.findings.is_empty() {
        vec![whats_new_empty(view)]
    } else {
        view.findings.iter().flat_map(finding_blocks).collect()
    };
    let mut blocks = vec![Block::Section(SectionHeading {
        rename: None,
        title: "What's new from Anthropic and research".to_owned(),
        count: (!view.findings.is_empty()).then(|| view.findings.len().to_string()),
        folds: Some(inside.len() as u32),
        closed: None,
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    })];
    blocks.extend(inside);
    blocks
}

fn model_evidence(row: &ModelRow) -> Vec<Block> {
    vec![
        Block::Stats {
            value: vec![
                stat("Runs", row.runs.to_string()),
                stat("Days", row.days.to_string()),
            ],
        },
        Block::Row(Row {
            tone: None,
            label: row.name.clone(),
            detail: Some(model_detail(row, None)),
            panel: None,
            at: Some(U64(row.last.0)),
        }),
    ]
}

fn idea_evidence(note: &IdeaNote) -> Vec<Block> {
    let numbers: Vec<String> = note
        .cites
        .iter()
        .map(|line| {
            let rest = line
                .split_once(" | ")
                .map_or(line.as_str(), |(_, rest)| rest);
            rest.replace(" | ", " · ")
        })
        .collect();
    vec![Block::Row(Row {
        tone: None,
        label: "Evidence".to_owned(),
        detail: Some(numbers.join("; ")),
        panel: None,
        at: None,
    })]
}

fn script_note(proposal: &Proposal) -> Option<Block> {
    let value = if removes_script(proposal).is_some() {
        "Agents can't remove a saved script. Remove… is on its page in Extensions."
    } else if fixes_script(proposal) {
        "Your agent offers any change on the script's save card, line by line. Accepting this approves no change to the script."
    } else {
        return None;
    };
    Some(Block::Markdown {
        value: value.to_owned(),
    })
}

pub fn open_card(
    proposal: &Proposal,
    revision: Option<&Revision>,
    claudes: &[(String, String)],
    findings: &[Finding],
) -> Vec<Block> {
    let mut inside: Vec<Block> = proposal
        .impact
        .clone()
        .or_else(|| crate::impact::estimate(&[], proposal.evidence.as_ref(), &[]))
        .iter()
        .map(|impact| Block::Markdown {
            value: format!("_{}_", crate::impact::said(impact)),
        })
        .collect();
    inside.push(Block::Markdown {
        value: proposal.why.clone(),
    });
    inside.extend(revision.map(|revision| revised_block(revision, proposal)));
    inside.extend(proposal.evidence.iter().flat_map(evidence_blocks));
    inside.extend(proposal.row.iter().flat_map(model_evidence));
    inside.extend(
        proposal
            .usage
            .iter()
            .filter(|_| !fixes_script(proposal))
            .flat_map(usage_evidence),
    );
    inside.extend(proposal.idea.iter().flat_map(idea_evidence));
    inside.extend(
        proposal
            .research
            .iter()
            .flat_map(|id| research_evidence(id, findings)),
    );
    inside.extend(script_note(proposal));
    inside.extend(words(proposal));
    if proposal.row.is_none()
        && proposal.usage.is_none()
        && proposal.idea.is_none()
        && proposal.research.is_none()
    {
        inside.push(code(
            diff_shown(proposal),
            preview_language(&proposal.change),
        ));
    }
    if proposal.research.is_some() {
        inside.extend(adds_text(proposal));
    }
    inside.extend(choices(proposal, claudes));
    let mut blocks = vec![card(
        &proposal.title,
        inside.len(),
        said_of(proposal),
        badges_of(proposal),
    )];
    if proposal.research.is_some()
        && let Block::Card(first) = &mut blocks[0]
    {
        first.said = None;
    }
    blocks.extend(inside);
    blocks
}

fn undo_line(proposal: &Proposal, applied: &Applied) -> Block {
    let undo = Action {
        hint: Some(match &proposal.tidy {
            Some(_) => "Puts what it took out back where it was, for 30 days, even if the file has changed since.".to_owned(),
            None => format!(
                "Puts {} back as it was, for 30 days, if nothing has changed it since.",
                proposal.scope
            ),
        }),
        ..action("Undo", "undo", &proposal.id)
    };
    Block::Listing(Listing {
        selectable: None,
        entries: vec![ListEntry {
            actions: vec![undo],
            ..entry(Row {
                tone: None,
                label: format!(
                    "Undo until {}",
                    day_name(applied.at.0.saturating_add(UNDO_MS))
                ),
                detail: None,
                panel: None,
                at: None,
            })
        }],
        grouping: Grouping::AsGiven,
        fold_in_front: false,
        empty: None,
        reorder: None,
        stacked: None,
        fold_groups: None,
    })
}

fn outcome_tone(word: OutcomeWord) -> Option<Tone> {
    match word {
        OutcomeWord::Helped => Some(Tone::Ok),
        OutcomeWord::Hurt => Some(Tone::Warn),
        OutcomeWord::NoObservedEffect | OutcomeWord::Confounded => Some(Tone::Idle),
    }
}

fn outcome_block(outcome: &Outcome, before: &[Outcome]) -> Block {
    let earlier = before.last().map_or(String::new(), |last| {
        format!(
            " Before that: {}.",
            outcomes::word_label(last.verdict).to_lowercase()
        )
    });
    let mut shown = vec![format!(
        "**{}.** {}{earlier}",
        outcomes::word_label(outcome.verdict),
        outcome.reason
    )];
    if matches!(outcome.verdict, OutcomeWord::Hurt)
        || (matches!(outcome.verdict, OutcomeWord::NoObservedEffect) && !before.is_empty())
    {
        shown.push("A review may propose revising or removing it.".to_owned());
    }
    Block::Markdown {
        value: format!(
            "{} · {}\n\n{}",
            "30-day check",
            day_name(outcome.at.0),
            shown.join(" ")
        ),
    }
}

pub fn applied_card(
    proposal: &Proposal,
    revision: Option<&Revision>,
    applied: &Applied,
    outcomes: &[Outcome],
    clock: u64,
) -> Vec<Block> {
    let mut inside = Vec::new();
    inside.extend(revision.map(|revision| revised_block(revision, proposal)));
    if let Some((latest, before)) = outcomes.split_last() {
        inside.push(outcome_block(latest, before));
    }
    if fixes_script(proposal) {
        inside.push(Block::Markdown {
            value: "Sent to your agent as a prompt. A change to the script waits on its own save card for your yes.".to_owned(),
        });
    } else if matches!(proposal.change, Change::Task(_)) {
        inside.push(Block::Markdown {
            value: "Sent to your agent as a prompt. What it makes is a change in your copy, which Undo your changes… in Extensions covers.".to_owned(),
        });
    } else if can_undo(applied, clock) {
        inside.push(undo_line(proposal, applied));
    }
    let mut blocks = vec![card(
        &proposal.title,
        inside.len(),
        match proposal.change {
            Change::Task(_) => "Sent to your agent".to_owned(),
            _ => format!("Applied · {}", proposal.scope),
        },
        applied_badges(outcomes),
    )];
    blocks.extend(inside);
    blocks
}

fn applied_badges(outcomes: &[Outcome]) -> Vec<Badge> {
    let mut badges = vec![badge("Applied".to_owned(), Some(Tone::Ok), None)];
    if let Some(latest) = outcomes.last() {
        badges.push(badge(
            outcomes::word_label(latest.verdict).to_owned(),
            outcome_tone(latest.verdict),
            None,
        ));
    }
    badges
}

pub fn rank(proposal: &Proposal) -> (bool, std::cmp::Reverse<u32>, u8, std::cmp::Reverse<u32>) {
    let verified = proposal.evidence.is_some()
        || proposal.row.is_some()
        || proposal.usage.is_some()
        || proposal.quotes.iter().any(|quote| quote.verified);
    let (unestimated, time) = crate::impact::order(proposal);
    (
        unestimated,
        time,
        u8::from(!verified),
        std::cmp::Reverse(proposal.days),
    )
}

fn noticed(view: &View) -> Vec<Block> {
    let stats: Vec<Stat> = view
        .noticed
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(kind, count)| stat(noticed_name(*kind), count.to_string()))
        .collect();
    if stats.is_empty() {
        return Vec::new();
    }
    vec![
        Block::Section(SectionHeading {
            rename: None,
            title: "What it noticed".to_owned(),
            count: None,
            folds: Some(1),
            closed: None,
            sort: None,
            actions: Vec::new(),
            priority: None,
            remember: None,
            check: None,
        }),
        Block::Stats { value: stats },
    ]
}

fn noticed_name(kind: MomentKind) -> &'static str {
    match kind {
        MomentKind::Prompt => "Prompts",
        MomentKind::SentForYou => "Sent for you",
        MomentKind::Steered => "Steered",
        MomentKind::Stopped => "Stopped",
        MomentKind::Denied => "Denied",
        MomentKind::Answered => "Answered",
        MomentKind::AnswerChanged => "Answers changed",
        MomentKind::ToolFailed => "Tools failed",
        MomentKind::OlderReply => "Excerpts sent",
        MomentKind::SkillOutput => "Long skills",
    }
}

fn last_review(view: &View) -> Vec<Block> {
    let Some(last) = view.last else {
        return Vec::new();
    };
    let (tone, label) = match &last.failed {
        Some(reason) => (
            Tone::Bad,
            format!("The last review didn't finish: {reason}"),
        ),
        None if last.found == 0 => (
            Tone::Idle,
            format!(
                "Last review: nothing to change · {} moments read",
                last.read
            ),
        ),
        None => (
            Tone::Info,
            format!(
                "Last review: {} found · {} moments read",
                last.found, last.read
            ),
        ),
    };
    vec![Block::Row(Row {
        tone: Some(tone),
        label,
        detail: (!last.note.is_empty()).then(|| last.note.clone()),
        panel: None,
        at: Some(U64(last.at.0)),
    })]
}

fn header(view: &View, open: usize) -> Block {
    let moments: u32 = view
        .noticed
        .iter()
        .filter(|(kind, _)| yours(*kind) || *kind == MomentKind::SentForYou)
        .map(|(_, count)| count)
        .sum();
    let mut badges = Vec::new();
    if open > 0 {
        badges.push(badge(format!("{open} open"), Some(Tone::Info), None));
    }
    let primary = (!view.reviewing).then(|| Action {
        label: "Review now".to_owned(),
        request: requested("review-now"),
        payload: "{}".to_owned(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    });
    Block::Header(Header {
        rename: None,
        title: "Tune-ups".to_owned(),
        subtitle: Some(if view.reviewing {
            "Reviewing…".to_owned()
        } else {
            match moments {
                0 => "Nothing noted yet".to_owned(),
                1 => "1 thing you said or did noted".to_owned(),
                moments => format!("{moments} things you said or did noted"),
            }
        }),
        description: Some(
            "What slows you down with Claude. Nothing changes until you accept.".to_owned(),
        ),
        glyph: None,
        color: Some("teal".to_owned()),
        icon: Some("sliders".to_owned()),
        badges,
        primary,
        actions: Vec::new(),
        menu: Vec::new(),
    })
}

const FRICTION: &str = "friction";
const IDEAS: &str = "ideas";

fn is_idea(held: &Held) -> bool {
    held.proposal.idea.is_some()
}

fn tab_label(name: &str, open: usize) -> String {
    match open {
        0 => name.to_owned(),
        open => format!("{name} · {open}"),
    }
}

fn tabs(friction: usize, ideas: usize, chosen: &str) -> Block {
    Block::Tabs(Choice {
        label: "Tune-ups".to_owned(),
        options: vec![
            ChoiceOption {
                value: FRICTION.to_owned(),
                label: tab_label("Friction", friction),
            },
            ChoiceOption {
                value: IDEAS.to_owned(),
                label: tab_label("Ideas", ideas),
            },
        ],
        chosen: chosen.to_owned(),
        sent: None,
    })
}

struct Lists<'a> {
    open: Vec<&'a Held>,
    applied: Vec<(&'a Held, &'a Applied)>,
    watching: Vec<&'a Held>,
}

fn lists<'a>(view: &'a View, ideas: bool) -> Lists<'a> {
    let own = |held: &&Held| is_idea(held) == ideas;
    let mut open: Vec<&Held> = view
        .held
        .iter()
        .filter(|held| matches!(held.state, TuneUpState::Open))
        .filter(own)
        .collect();
    if ideas {
        open.sort_by_key(|held| crate::impact::order(&held.proposal));
    } else {
        open.sort_by_key(|held| rank(&held.proposal));
    }
    Lists {
        open,
        applied: view
            .held
            .iter()
            .rev()
            .filter(own)
            .filter_map(|held| match &held.state {
                TuneUpState::Applied(applied) => Some((held, applied)),
                _ => None,
            })
            .collect(),
        watching: view
            .held
            .iter()
            .filter(|held| matches!(held.state, TuneUpState::Watching))
            .filter(own)
            .collect(),
    }
}

fn decided(view: &View, found: &Lists) -> Vec<Block> {
    let mut blocks = Vec::new();
    if !found.applied.is_empty() {
        let cards: Vec<Block> = found
            .applied
            .iter()
            .flat_map(|(held, applied)| {
                applied_card(
                    &held.proposal,
                    held.revision.as_ref(),
                    applied,
                    held.outcomes.as_deref().unwrap_or(&[]),
                    view.clock,
                )
            })
            .collect();
        blocks.push(Block::Section(SectionHeading {
            folds: Some(cards.len() as u32),
            remember: Some(true),
            check: None,
            ..heading("Applied", found.applied.len())
        }));
        blocks.extend(cards);
    }
    if !found.watching.is_empty() {
        blocks.push(section("Watching", found.watching.len()));
        blocks.extend(found.watching.iter().map(|held| {
            Block::Row(Row {
                tone: Some(Tone::Idle),
                label: held.proposal.title.clone(),
                detail: Some("Not yet: kept under watch".to_owned()),
                panel: None,
                at: None,
            })
        }));
    }
    blocks
}

fn friction_tab(view: &View, found: &Lists) -> Vec<Block> {
    let mut blocks = last_review(view);
    if found.open.is_empty() && found.applied.is_empty() && found.watching.is_empty() {
        blocks.push(Block::Empty(EmptyState {
            icon: Some("sliders".to_owned()),
            title: "Nothing to tune yet".to_owned(),
            detail: Some(
                "Press Review now after you've worked with Claude for a while. A review that finds nothing says so."
                    .to_owned(),
            ),
            action: None,
        }));
    } else if !found.open.is_empty() {
        blocks.push(section("Friction", found.open.len()));
        blocks.extend(found.open.iter().flat_map(|held| {
            open_card(
                &held.proposal,
                held.revision.as_ref(),
                view.claudes,
                view.findings,
            )
        }));
    }
    blocks.extend(decided(view, found));
    blocks.extend(models(view));
    blocks.extend(usage(view));
    blocks.extend(whats_new(view));
    blocks.extend(noticed(view));
    blocks
}

fn days_said(days: u64) -> String {
    match days {
        0 => "today".to_owned(),
        1 => "1 day ago".to_owned(),
        days => format!("{days} days ago"),
    }
}

fn next_said(view: &View, checked: u64) -> String {
    let due = checked.saturating_add(crate::ideas::EVERY_MS);
    match due.saturating_sub(view.clock).div_ceil(DAY_MS) {
        0 => "next once you've been away".to_owned(),
        1 => "next in 1 day".to_owned(),
        days => format!("next in {days} days"),
    }
}

fn reviewed_line(view: &View) -> Option<Block> {
    let checked = view.ideas_checked?;
    let ago = days_said(view.clock.saturating_sub(checked) / DAY_MS);
    Some(Block::Row(Row {
        tone: Some(Tone::Idle),
        label: format!("Reviewed {ago} · {}", next_said(view, checked)),
        detail: None,
        panel: None,
        at: None,
    }))
}

fn ideas_tab(view: &View, found: &Lists) -> Vec<Block> {
    let mut blocks: Vec<Block> = reviewed_line(view).into_iter().collect();
    if !found.open.is_empty() {
        blocks.extend(found.open.iter().flat_map(|held| {
            open_card(
                &held.proposal,
                held.revision.as_ref(),
                view.claudes,
                view.findings,
            )
        }));
    } else if !view.ideas_ready {
        blocks.push(Block::Empty(EmptyState {
            icon: Some("sliders".to_owned()),
            title: "Waiting for the model check".to_owned(),
            detail: Some("Ideas come once every model has a verdict.".to_owned()),
            action: None,
        }));
    } else if found.applied.is_empty() && found.watching.is_empty() {
        blocks.push(Block::Empty(EmptyState {
            icon: Some("sliders".to_owned()),
            title: "No ideas right now".to_owned(),
            detail: Some(
                "Tune-ups looks once a week, after you've been away for a while.".to_owned(),
            ),
            action: None,
        }));
    }
    blocks.extend(decided(view, found));
    blocks
}

pub fn app(view: &View) -> Vec<Block> {
    let friction = lists(view, false);
    let ideas = lists(view, true);
    let chosen = match view.chosen {
        Some(IDEAS) => IDEAS,
        _ => FRICTION,
    };
    let mut blocks = vec![
        header(view, friction.open.len() + ideas.open.len()),
        tabs(friction.open.len(), ideas.open.len(), chosen),
    ];
    blocks.extend(if chosen == IDEAS {
        ideas_tab(view, &ideas)
    } else {
        friction_tab(view, &friction)
    });
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::UNDO_MS;
    use crate::mozaic_tune::{Edit, FindingKind, Quote};

    fn proposal(days: u32, verified: bool) -> Proposal {
        Proposal {
            id: "r1-1".to_owned(),
            review: 1,
            title: "Ask before restarting".to_owned(),
            why: "You stopped it.".to_owned(),
            kind: ProposalKind::Rule,
            scope: "~/.claude/CLAUDE.md".to_owned(),
            quotes: vec![Quote {
                moment: 1,
                words: "don't restart the stack".to_owned(),
                verified,
                terminal: "terminal:a".to_owned(),
                folder: Some("/work/acme".to_owned()),
                at: U64(5),
            }],
            days,
            change: Change::Edit(Edit {
                path: "/home/.claude/CLAUDE.md".to_owned(),
                old: String::new(),
                new: "- Ask before restarting.".to_owned(),
            }),
            target_hash: String::new(),
            size: Some(120),
            budget: Some(6000),
            evidence: None,
            observations: None,
            row: None,
            usage: None,
            research: None,
            idea: None,
            tidy: None,
            revises: None,
            impact: None,
        }
    }

    fn held(proposal: Proposal, state: TuneUpState) -> Held {
        Held {
            proposal,
            state,
            revision: None,
            outcomes: None,
        }
    }

    fn view<'a>(held: &'a [Held], reviewing: bool) -> View<'a> {
        View {
            held,
            last: None,
            reviewing,
            clock: 0,
            noticed: &[],
            claudes: &[],
            models: &[],
            verdicts: &[],
            checked: None,
            usage: &[],
            daily: &[],
            keeping: None,
            chosen: None,
            ideas_checked: None,
            ideas_ready: false,
            findings: &[],
            researched: None,
        }
    }

    fn model_row(name: &str, model: &str, source: ModelSource, runs: u32) -> ModelRow {
        ModelRow {
            id: format!("m-{name}"),
            kind: crate::mozaic_tune::ModelKind::Subagent,
            name: name.to_owned(),
            model: model.to_owned(),
            effort: Some("high".to_owned()),
            source,
            runs,
            days: 6,
            first: U64(1),
            last: U64(2),
        }
    }

    fn word(row: &ModelRow, verdict: VerdictWord, ran: Option<&str>) -> ModelVerdict {
        ModelVerdict {
            row: row.id.clone(),
            verdict,
            model: None,
            effort: None,
            reason: String::new(),
            ran_instead: ran.map(str::to_owned),
        }
    }

    fn model_entries(blocks: &[Block]) -> Vec<ListEntry> {
        let at = blocks
            .iter()
            .position(|block| matches!(block, Block::Section(heading) if heading.title == "Which model each thing runs on"))
            .expect("the models section");
        let Some(Block::Listing(listing)) = blocks.get(at + 1) else {
            panic!("{:?}", blocks.get(at + 1))
        };
        listing.entries.clone()
    }

    #[test]
    fn the_page_has_no_models_section_until_something_ran() {
        let blocks = app(&view(&[], false));
        assert!(!blocks.iter().any(|block| matches!(block, Block::Section(heading) if heading.title == "Which model each thing runs on")));
    }

    #[test]
    fn the_models_section_folds_and_each_row_says_what_ran_how_hard_and_how_often() {
        let build = model_row("build", "claude-opus-5-5", ModelSource::Asked, 41);
        let inherited = model_row("review", "claude-opus-5-5", ModelSource::Parent, 23);
        let rows = [build, inherited];
        let blocks = app(&View {
            models: &rows,
            ..view(&[], false)
        });
        let at = blocks
            .iter()
            .position(|block| matches!(block, Block::Section(heading) if heading.title == "Which model each thing runs on"))
            .expect("the section");
        let Block::Section(heading) = &blocks[at] else {
            unreachable!()
        };
        assert_eq!(heading.folds, Some(1));
        assert_eq!(heading.count.as_deref(), Some("2"));
        let entries = model_entries(&blocks);
        assert_eq!(
            entries[0].row.detail.as_deref(),
            Some("Opus 5.5 · high effort · 41 runs in 30 days")
        );
        assert_eq!(
            entries[1].row.detail.as_deref(),
            Some("Asked for no model, so ran on Opus 5.5 · high effort · 23 runs")
        );
        assert!(entries[0].badges.is_empty());
        assert_eq!(entries[1].badges[0].text, "Inherited");
        assert_eq!(entries[1].badges[0].tone, Some(Tone::Warn));
        assert!(entries.iter().all(|entry| entry.actions.is_empty()));
    }

    #[test]
    fn a_row_shows_its_verdict_quietly_and_a_mismatch_in_the_warn_tone() {
        let kept = model_row("build", "sonnet", ModelSource::Asked, 5);
        let changed = model_row("plan", "opus", ModelSource::Asked, 5);
        let wrong = model_row("fix", "sonnet", ModelSource::Asked, 5);
        let missed = model_row("scout", "haiku", ModelSource::Asked, 5);
        let verdicts = [
            word(&kept, VerdictWord::Keep, None),
            word(&changed, VerdictWord::Change, None),
            word(&wrong, VerdictWord::Keep, Some("claude-opus-5-5")),
        ];
        let rows = [kept, changed, wrong, missed];
        let blocks = app(&View {
            models: &rows,
            verdicts: &verdicts,
            checked: Some(5),
            usage: &[],
            daily: &[],
            keeping: None,
            ..view(&[], false)
        });
        let entries = model_entries(&blocks);
        let said = |at: usize| -> Vec<(String, Option<Tone>)> {
            entries[at]
                .badges
                .iter()
                .map(|badge| (badge.text.clone(), badge.tone))
                .collect()
        };
        assert_eq!(said(0), [("Keep".to_owned(), Some(Tone::Idle))]);
        assert_eq!(said(1), [("Change".to_owned(), Some(Tone::Idle))]);
        assert_eq!(
            said(2),
            [
                ("Mismatch".to_owned(), Some(Tone::Warn)),
                ("Keep".to_owned(), Some(Tone::Idle))
            ]
        );
        assert_eq!(said(3), [("Not reviewed".to_owned(), Some(Tone::Idle))]);
        assert_eq!(
            entries[2].row.detail.as_deref(),
            Some("Asked for Sonnet, ran on Opus 5.5 · high effort · 5 runs in 30 days")
        );
    }

    fn has_comment(blocks: &[Block]) -> bool {
        blocks
            .iter()
            .any(|block| matches!(block, Block::Ask(ask) if ask.label == "Comment…"))
    }

    fn has_code(blocks: &[Block]) -> bool {
        blocks.iter().any(|block| matches!(block, Block::Code(_)))
    }

    fn badge_texts(blocks: &[Block]) -> Vec<String> {
        let Block::Card(card) = &blocks[0] else {
            panic!("{:?}", blocks[0])
        };
        card.badges.iter().map(|badge| badge.text.clone()).collect()
    }

    fn model_setting() -> Proposal {
        let mut made = proposal(0, false);
        made.kind = ProposalKind::Setting;
        made.change = Change::Setting(SettingEdit {
            extension: "tune".to_owned(),
            key: vec!["model".to_owned()],
            was: "\"opus\"".to_owned(),
            becomes: "\"sonnet\"".to_owned(),
        });
        made.row = Some(model_row(
            "Tune-ups' reviews",
            "opus",
            ModelSource::Settings,
            3,
        ));
        made
    }

    fn model_task() -> Proposal {
        let mut made = proposal(0, false);
        made.kind = ProposalKind::Task;
        made.change = Change::Task(crate::mozaic_tune::Task {
            fix: FixKind::Setting,
            prompt: "Run build on Sonnet".to_owned(),
        });
        made.row = Some(model_row("build", "opus", ModelSource::Parent, 23));
        made
    }

    #[test]
    fn a_setting_card_of_the_model_check_says_a_setting_and_a_task_card_says_no_fix() {
        assert!(
            badge_texts(&open_card(&model_setting(), None, &[], &[]))
                .contains(&"A setting".to_owned())
        );
        let task = badge_texts(&open_card(&model_task(), None, &[], &[]));
        assert_eq!(task, ["23 runs in 30 days"]);
    }

    #[test]
    fn model_cards_have_no_code_box_and_no_comment_but_an_ordinary_card_keeps_both() {
        for made in [model_setting(), model_task()] {
            let blocks = open_card(&made, None, &[], &[]);
            assert!(!has_code(&blocks));
            assert!(!has_comment(&blocks));
            assert!(
                blocks
                    .iter()
                    .any(|block| matches!(block, Block::Ask(ask) if ask.label == "Deny…"))
            );
            let menu = blocks.iter().find_map(|block| match block {
                Block::Menu(item) => Some(item),
                _ => None,
            });
            let labels: Vec<&str> = menu
                .expect("a more menu")
                .menu
                .iter()
                .map(|entry| entry.label.as_str())
                .collect();
            assert_eq!(labels, ["Not yet"]);
        }
        let ordinary = open_card(&proposal(2, true), None, &[], &[]);
        assert!(has_code(&ordinary));
        assert!(has_comment(&ordinary));
    }

    #[test]
    fn a_models_suggestion_is_a_normal_card_citing_its_row() {
        let mut made = proposal(0, false);
        made.row = Some(model_row("build", "opus", ModelSource::Parent, 23));
        let blocks = open_card(&made, None, &[], &[]);
        let Block::Card(card) = &blocks[0] else {
            panic!("{:?}", blocks[0])
        };
        assert_eq!(card.said.as_deref(), Some("Model check"));
        assert_eq!(card.badges[0].text, "23 runs in 30 days");
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Row(row) if row.label == "build"))
        );
        assert_eq!(rank(&made).2, 0);
    }

    #[test]
    fn a_card_holds_why_your_words_the_change_and_the_two_answers() {
        let blocks = open_card(&proposal(2, true), None, &[], &[]);
        let Block::Card(card) = &blocks[0] else {
            panic!("{:?}", blocks[0])
        };
        assert_eq!(card.holds as usize, blocks.len() - 1);
        assert_eq!(card.said.as_deref(), Some("Friction · ~/.claude/CLAUDE.md"));
        assert_eq!(card.badges[0].text, "Recurring · 2 days");
        assert_eq!(card.badges[1].text, "Always-on · 120 characters");
        assert!(matches!(&blocks[1], Block::Markdown { value } if value == "You stopped it."));
        assert!(matches!(&blocks[2], Block::Facts(facts) if facts.title == "Your words"));
        assert!(matches!(&blocks[3], Block::Listing(_)));
        assert!(
            matches!(&blocks[4], Block::Code(code) if code.language.as_deref() == Some("diff"))
        );
        assert!(
            matches!(&blocks[5], Block::Group(group) if group.holds == 4 && matches!(group.arrangement, GroupArrangement::Row))
        );
        assert!(
            matches!(&blocks[6], Block::Action(action) if action.label == "Accept" && action.request == "mozaic:tune/accept" && matches!(action.emphasis, Some(Emphasis::Primary)))
        );
        assert!(
            matches!(&blocks[7], Block::Ask(ask) if ask.label == "Comment…" && ask.asked.field == "comment" && ask.asked.request == "mozaic:tune/accept-with-comments" && matches!(ask.emphasis, Some(Emphasis::Quiet)))
        );
        assert!(
            matches!(&blocks[8], Block::Ask(ask) if ask.label == "Deny…" && ask.asked.field == "reason" && matches!(ask.emphasis, Some(Emphasis::Quiet)))
        );
        let Block::Menu(menu) = &blocks[9] else {
            panic!("{:?}", blocks[9])
        };
        assert_eq!(menu.text, "⋯");
        assert_eq!(menu.menu[0].label, "Not yet");
        assert!(matches!(&menu.menu[0].does, Does::Request(sent) if sent.request == "not-yet"));
        assert_eq!(menu.menu[1].label, "Request changes…");
        assert!(
            matches!(&menu.menu[1].does, Does::Ask(asked) if asked.request == "request-changes" && asked.field == "comment")
        );
    }

    fn automation() -> Proposal {
        use crate::mozaic_tune::{SkillNote, Task};
        let mut made = proposal(5, false);
        made.title = "Make a skill for restart then logs".to_owned();
        made.kind = ProposalKind::Skill;
        made.quotes.clear();
        made.size = None;
        made.change = Change::Skill(SkillNote {
            name: "restart-then-logs".to_owned(),
            description: "Restart, then read logs.".to_owned(),
            body: "Run `acme restart`, then `acme logs`.".to_owned(),
        });
        made.evidence = Some(Counter {
            id: "c1".to_owned(),
            kind: CounterKind::Pair,
            what: vec!["acme restart".to_owned(), "acme logs api".to_owned()],
            folder: Some("/work/acme".to_owned()),
            runs: 9,
            days: 5,
            last: vec![U64(1_000), U64(500)],
            names: None,
            place: None,
        });
        let _ = Task {
            fix: FixKind::Command,
            prompt: String::new(),
        };
        made
    }

    #[test]
    fn an_automation_card_shows_the_counts_the_fix_and_what_accept_writes() {
        let blocks = open_card(&automation(), None, &[], &[]);
        let Block::Card(card) = &blocks[0] else {
            panic!("{:?}", blocks[0])
        };
        assert_eq!(card.said.as_deref(), Some("Automation"));
        assert_eq!(card.badges[0].text, "Recurring · 5 days");
        assert_eq!(card.badges[1].text, "A skill");
        assert_eq!(card.holds as usize, blocks.len() - 1);
        assert!(
            matches!(&blocks[1], Block::Markdown { value } if value == "_About 2 min a week · seen 9 times over 5 days_")
        );
        assert!(matches!(&blocks[2], Block::Markdown { .. }));
        let Block::Stats { value: stats } = &blocks[3] else {
            panic!("{:?}", blocks[3])
        };
        let shown: Vec<(&str, &str)> = stats
            .iter()
            .map(|stat| (stat.label.as_str(), stat.value.as_str()))
            .collect();
        assert_eq!(shown, [("Runs", "9"), ("Days", "5"), ("Apart", "< 2 min")]);
        assert!(
            matches!(&blocks[4], Block::Code(code) if code.language.as_deref() == Some("bash") && code.text == "acme restart\nacme logs api")
        );
        let rows: Vec<&str> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Row(row) => Some(row.label.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(rows, ["Last run", "Run before that"]);
        assert!(blocks.iter().any(|block| matches!(block, Block::Code(code) if code.text.starts_with("+ ~/.claude/skills/restart-then-logs/SKILL.md"))));
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Action(action) if action.label == "Accept"))
        );
    }

    #[test]
    fn a_setting_flip_card_shows_the_switches_and_the_setting_and_changes_it_on_accept() {
        let mut made = automation();
        made.kind = ProposalKind::Setting;
        made.scope = "mozaic:agent · quiet-reads".to_owned();
        made.change = Change::Setting(SettingEdit {
            extension: "mozaic:agent".to_owned(),
            key: vec!["quiet-reads".to_owned()],
            was: "false".to_owned(),
            becomes: "true".to_owned(),
        });
        made.evidence = Some(Counter {
            id: "c1".to_owned(),
            kind: CounterKind::SettingFlip,
            what: vec!["agent".to_owned(), "quiet-reads".to_owned()],
            folder: None,
            runs: 5,
            days: 4,
            last: vec![U64(1_000)],
            names: None,
            place: None,
        });
        let blocks = open_card(&made, None, &[], &[]);
        let Block::Card(card) = &blocks[0] else {
            panic!("{:?}", blocks[0])
        };
        assert_eq!(card.badges[0].text, "Recurring · 4 days");
        let Some(Block::Stats { value: stats }) =
            blocks.iter().find(|b| matches!(b, Block::Stats { .. }))
        else {
            panic!()
        };
        assert_eq!(
            stats
                .iter()
                .map(|s| (s.label.as_str(), s.value.as_str()))
                .collect::<Vec<_>>(),
            [("Switched back", "5"), ("Days", "4")]
        );
        assert!(
            blocks.iter().any(
                |block| matches!(block, Block::Code(code) if code.text == "agent quiet-reads")
            )
        );
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Action(action) if action.label == "Accept"))
        );
    }

    fn template_card() -> Proposal {
        use crate::mozaic_tune::TemplateNote;
        let mut made = automation();
        made.kind = ProposalKind::Task;
        made.scope = "Workspaces · daily".to_owned();
        made.change = Change::Template(TemplateNote {
            workspace: "workspace:w1".to_owned(),
            file: "daily".to_owned(),
            panels: vec![
                "mozaic:file/file".to_owned(),
                "mozaic:git/changes".to_owned(),
            ],
        });
        made.evidence = Some(Counter {
            id: "c2".to_owned(),
            kind: CounterKind::PanelSet,
            what: vec![
                "mozaic:file/file".to_owned(),
                "mozaic:git/changes".to_owned(),
            ],
            folder: Some("workspace:w1".to_owned()),
            runs: 4,
            days: 4,
            last: vec![U64(1_000)],
            names: None,
            place: None,
        });
        made
    }

    #[test]
    fn a_template_card_lists_the_panels_and_saves_it_on_accept_with_undo_afterwards() {
        let made = template_card();
        let blocks = open_card(
            &made,
            None,
            &[("terminal:a".to_owned(), "Claude in acme".to_owned())],
            &[],
        );
        let Block::Card(card) = &blocks[0] else {
            panic!("{:?}", blocks[0])
        };
        assert_eq!(card.said.as_deref(), Some("Automation"));
        assert_eq!(card.badges[1].text, "A workspace template");
        let Some(Block::Stats { value: stats }) =
            blocks.iter().find(|b| matches!(b, Block::Stats { .. }))
        else {
            panic!()
        };
        assert_eq!(
            stats
                .iter()
                .map(|s| (s.label.as_str(), s.value.as_str()))
                .collect::<Vec<_>>(),
            [("Panels", "2"), ("Days", "4")]
        );
        assert!(blocks.iter().any(|block| matches!(block, Block::Code(code) if code.text.starts_with("+ ~/.config/mozaic/workspaces/daily.toml\n+ mozaic:file/file"))));
        assert!(blocks.iter().any(|block| matches!(block, Block::Action(action) if action.label == "Save it as a template" && action.request == "mozaic:tune/accept")));
        assert!(!blocks.iter().any(|block| matches!(block, Block::Form(_))));
        let applied = Applied {
            at: U64(1),
            files: Vec::new(),
            setting: None,
            archive: None,
        };
        let done = applied_card(&made, None, &applied, &[], 1);
        assert!(done.iter().any(|block| matches!(block, Block::Listing(_))));
    }

    #[test]
    fn the_new_cards_say_how_much_time_they_save_and_under_a_minute_when_it_is_small() {
        let mut made = template_card();
        {
            let counter = made.evidence.as_mut().unwrap();
            counter.runs = 6;
            counter.days = 6;
        }
        let blocks = open_card(&made, None, &[], &[]);
        assert!(blocks.iter().any(|block| matches!(block, Block::Markdown { value } if value == "_About 1 min a week · seen 6 times over 6 days_")));
        made.evidence.as_mut().unwrap().runs = 1;
        made.evidence.as_mut().unwrap().days = 1;
        let small = open_card(&made, None, &[], &[]);
        assert!(small.iter().any(|block| matches!(block, Block::Markdown { value } if value.starts_with("_Under a minute a week"))));
    }

    #[test]
    fn the_cards_show_panel_titles_the_workspace_name_and_the_setting_label_and_fall_back_to_ids() {
        let mut made = template_card();
        {
            let counter = made.evidence.as_mut().unwrap();
            counter.names = Some(vec!["File".to_owned(), "Changes".to_owned()]);
            counter.place = Some("acme".to_owned());
        }
        let blocks = open_card(&made, None, &[], &[]);
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Code(code) if code.text == "File\nChanges"))
        );
        assert!(blocks.iter().any(|block| matches!(block, Block::Code(code) if code.text == "+ ~/.config/mozaic/workspaces/daily.toml\n+ File\n+ Changes")));
        let rows: Vec<Option<&str>> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Row(row) => Some(row.detail.as_deref()),
                _ => None,
            })
            .collect();
        assert_eq!(rows, [Some("acme")]);
        let plain = open_card(&template_card(), None, &[], &[]);
        assert!(plain.iter().any(|block| matches!(block, Block::Code(code) if code.text == "mozaic:file/file\nmozaic:git/changes")));
        let mut flip = automation();
        flip.change = Change::Setting(SettingEdit {
            extension: "mozaic:agent".to_owned(),
            key: vec!["quiet-reads".to_owned()],
            was: "false".to_owned(),
            becomes: "true".to_owned(),
        });
        flip.evidence = Some(Counter {
            id: "c1".to_owned(),
            kind: CounterKind::SettingFlip,
            what: vec!["mozaic:agent".to_owned(), "quiet-reads".to_owned()],
            folder: None,
            runs: 5,
            days: 4,
            last: vec![U64(1_000)],
            names: Some(vec!["mozaic:agent".to_owned(), "Quiet reads".to_owned()]),
            place: None,
        });
        let shown = open_card(&flip, None, &[], &[]);
        assert!(
            shown.iter().any(
                |block| matches!(block, Block::Code(code) if code.text == "Quiet reads · agent")
            )
        );
    }

    #[test]
    fn a_task_card_asks_which_claude_and_defaults_to_the_one_used_last() {
        use crate::mozaic_tune::Task;
        let mut made = automation();
        made.kind = ProposalKind::Task;
        made.change = Change::Task(Task {
            fix: FixKind::Command,
            prompt: "Make a ⌘P command.".to_owned(),
        });
        let claudes = [
            ("terminal:b".to_owned(), "Claude in mozaic".to_owned()),
            ("terminal:a".to_owned(), "Claude in acme".to_owned()),
        ];
        let blocks = open_card(&made, None, &claudes, &[]);
        let form = blocks
            .iter()
            .find_map(|block| match block {
                Block::Form(form) => Some(form),
                _ => None,
            })
            .unwrap();
        assert_eq!(form.fields[0].name, "terminal");
        assert_eq!(form.fields[0].label, "Claude in");
        assert_eq!(form.fields[0].value, "terminal:b");
        assert!(
            matches!(&form.fields[0].input, FormInput::Choice { value } if value.len() == 2 && value[1].label == "Claude in acme")
        );
        assert_eq!(form.buttons[0].label, "Ask your agent to make it");
        assert_eq!(form.buttons[0].request, "mozaic:tune/accept-in");
        assert!(!blocks.iter().any(
            |block| matches!(block, Block::Action(action) if action.request == "mozaic:tune/accept")
        ));
        let friction = open_card(&proposal(2, true), None, &claudes, &[]);
        assert!(!friction.iter().any(|block| matches!(block, Block::Form(_))));
    }

    #[test]
    fn a_day_is_said_as_a_month_and_a_date() {
        assert_eq!(day_name(0), "Jan 1");
        assert_eq!(day_name(1_797_000_000_000), "Dec 11");
        assert_eq!(day_name(1_797_000_000_000 + UNDO_MS), "Jan 10");
    }

    #[test]
    fn a_task_for_the_agent_says_so_on_its_button_and_has_no_undo() {
        use crate::mozaic_tune::Task;
        let mut made = automation();
        made.kind = ProposalKind::Task;
        made.change = Change::Task(Task {
            fix: FixKind::Command,
            prompt: "Make a ⌘P command.".to_owned(),
        });
        let blocks = open_card(&made, None, &[], &[]);
        let Block::Card(card) = &blocks[0] else {
            panic!("{:?}", blocks[0])
        };
        assert_eq!(card.badges[1].text, "A ⌘P command");
        assert!(blocks.iter().any(|block| matches!(block, Block::Action(action) if action.label == "Ask your agent to make it")));
        let applied = Applied {
            at: U64(1),
            files: Vec::new(),
            setting: None,
            archive: None,
        };
        let done = applied_card(&made, None, &applied, &[], 1);
        assert!(
            !done
                .iter()
                .any(|block| matches!(block, Block::Action(action) if action.label == "Undo"))
        );
    }

    fn verdict(word: OutcomeWord, reason: &str) -> Outcome {
        Outcome {
            review: 2,
            at: U64(40 * 86_400_000),
            verdict: word,
            reason: reason.to_owned(),
            quotes: Vec::new(),
        }
    }

    #[test]
    fn an_accepted_card_shows_its_latest_verdict_as_a_badge_and_a_line_with_the_reason() {
        let made = proposal(2, true);
        let applied = Applied {
            at: U64(1),
            files: Vec::new(),
            setting: None,
            archive: None,
        };
        let plain = applied_card(&made, None, &applied, &[], 1);
        let Block::Card(card) = &plain[0] else {
            panic!()
        };
        assert_eq!(card.badges.len(), 1);
        let judged = [verdict(OutcomeWord::Helped, "The restarts stopped.")];
        let blocks = applied_card(&made, None, &applied, &judged, 1);
        let Block::Card(card) = &blocks[0] else {
            panic!()
        };
        assert_eq!(card.badges[1].text, "Helped");
        assert!(
            texts_of(&blocks)
                .iter()
                .any(|text| text.contains("**Helped.** The restarts stopped."))
        );
        let quiet = [
            verdict(OutcomeWord::NoObservedEffect, "Nothing showed it."),
            verdict(OutcomeWord::NoObservedEffect, "Nothing showed it."),
        ];
        let blocks = applied_card(&made, None, &applied, &quiet, 1);
        let lines = texts_of(&blocks).join("\n");
        assert!(
            lines.contains("**No effect seen.**") && lines.contains("Before that: no effect seen.")
        );
        assert!(lines.contains("A review may propose revising or removing it."));
    }

    fn tidy_card(merge: bool) -> Proposal {
        let mut made = proposal(2, false);
        made.kind = ProposalKind::Tidy;
        made.title = "Retire “- one”".to_owned();
        made.tidy = Some(crate::mozaic_tune::TidyNote {
            month: "2026-12".to_owned(),
            merge,
            reason: "Nobody needed it.".to_owned(),
            last_cited: None,
        });
        made
    }

    #[test]
    fn a_tidy_up_card_says_the_month_offers_remove_or_merge_and_has_no_comment_box() {
        let blocks = open_card(&tidy_card(false), None, &[], &[]);
        let Block::Card(card) = &blocks[0] else {
            panic!()
        };
        assert_eq!(card.said.as_deref(), Some("December's tidy-up"));
        assert_eq!(card.badges[0].text, "Not needed in 60 days");
        let labels: Vec<String> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Action(action) => Some(action.label.clone()),
                Block::Ask(ask) => Some(ask.label.clone()),
                _ => None,
            })
            .collect();
        assert!(labels.contains(&"Remove it".to_owned()));
        assert!(!labels.contains(&"Comment…".to_owned()));
        let merged = open_card(&tidy_card(true), None, &[], &[]);
        assert!(
            merged.iter().any(
                |block| matches!(block, Block::Action(action) if action.label == "Merge them")
            )
        );
    }

    fn with_impact(title: &str, seconds: u32, seen: u32, days: u32) -> Held {
        let mut made = proposal(days, true);
        made.id = title.to_owned();
        made.title = title.to_owned();
        made.impact = Some(crate::mozaic_tune::Impact {
            seconds_a_week: seconds,
            seen,
            days,
        });
        held(made, TuneUpState::Open)
    }

    fn card_titles(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Card(card) => card.title.clone(),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn open_tune_ups_are_listed_by_the_time_they_would_save_most_first_and_unestimated_last() {
        let mut none = with_impact("none", 0, 1, 9);
        none.proposal.impact = None;
        let held = [
            with_impact("small", 30, 2, 2),
            none,
            with_impact("big", 3_600, 9, 5),
            with_impact("middle", 600, 4, 3),
        ];
        let blocks = app(&view(&held, false));
        assert_eq!(card_titles(&blocks), ["big", "middle", "small", "none"]);
    }

    #[test]
    fn the_card_says_about_how_much_time_a_week_and_how_often_it_was_seen() {
        let held = with_impact("big", 1_200, 9, 5);
        let blocks = open_card(&held.proposal, None, &[], &[]);
        assert!(
            texts_of(&blocks)
                .iter()
                .any(|text| text.contains("About 20 min a week · seen 9 times over 5 days"))
        );
        let small = with_impact("small", 20, 2, 1);
        let blocks = open_card(&small.proposal, None, &[], &[]);
        assert!(
            texts_of(&blocks)
                .iter()
                .any(|text| text.contains("Under a minute a week"))
        );
        let mut plain = with_impact("plain", 1, 1, 1);
        plain.proposal.impact = None;
        let blocks = open_card(&plain.proposal, None, &[], &[]);
        assert!(!texts_of(&blocks).iter().any(|text| text.contains("a week")));
    }

    #[test]
    fn the_applied_heading_folds_the_cards_under_it_starts_open_and_remembers_its_fold() {
        let done = Applied {
            at: U64(1),
            files: Vec::new(),
            setting: None,
            archive: None,
        };
        let held = [
            held(proposal(2, true), TuneUpState::Applied(done.clone())),
            held(proposal(3, true), TuneUpState::Open),
        ];
        let blocks = app(&view(&held, false));
        let at = blocks
            .iter()
            .position(|block| matches!(block, Block::Section(each) if each.title == "Applied"))
            .unwrap();
        let Block::Section(heading) = &blocks[at] else {
            panic!()
        };
        assert_eq!(heading.closed, None);
        assert_eq!(heading.remember, Some(true));
        let hidden = heading.folds.unwrap() as usize;
        let cards = applied_card(&held[0].proposal, None, &done, &[], 1);
        assert_eq!(hidden, cards.len());
        assert!(
            matches!(&blocks[at + 1], Block::Card(card) if card.title.as_deref() == Some("t") || card.holds > 0)
        );
        let friction = blocks
            .iter()
            .find(|block| matches!(block, Block::Section(each) if each.title == "Friction"))
            .unwrap();
        let Block::Section(friction) = friction else {
            panic!()
        };
        assert_eq!(friction.remember, None);
    }

    #[test]
    fn a_tune_up_under_watch_leaves_the_cards_and_is_listed_as_watching() {
        let held = [held(proposal(1, true), TuneUpState::Watching)];
        let blocks = app(&view(&held, false));
        assert!(!blocks.iter().any(|block| matches!(block, Block::Card(_))));
        assert!(!blocks.iter().any(
            |block| matches!(block, Block::Empty(empty) if empty.title == "Nothing to tune yet")
        ));
        assert!(
            blocks.iter().any(
                |block| matches!(block, Block::Section(section) if section.title == "Watching")
            )
        );
    }

    fn revision() -> Revision {
        Revision {
            comment: "only for sketches".to_owned(),
            was: Change::Edit(Edit {
                path: "/home/.claude/CLAUDE.md".to_owned(),
                old: String::new(),
                new: "- Ask before restarting the stack.".to_owned(),
            }),
            said: "Limited the rule to sketches.".to_owned(),
        }
    }

    #[test]
    fn a_revised_card_quotes_the_comment_and_folds_what_changed_from_the_proposal() {
        let mut revised = proposal(2, true);
        revised.change = Change::Edit(Edit {
            path: "/home/.claude/CLAUDE.md".to_owned(),
            old: String::new(),
            new: "- For sketches only: ask before restarting the stack.".to_owned(),
        });
        let applied = Applied {
            at: U64(1_000),
            files: Vec::new(),
            setting: None,
            archive: None,
        };
        let blocks = applied_card(&revised, Some(&revision()), &applied, &[], 1_000);
        let Block::Facts(facts) = &blocks[1] else {
            panic!("{:?}", blocks[1])
        };
        assert_eq!(facts.title, "Revised");
        assert_eq!(facts.facts[0].value, "only for sketches");
        assert_eq!(facts.facts[0].quoted, Some(true));
        assert_eq!(facts.facts[1].value, "Limited the rule to sketches.");
        let detail = facts.facts[1].detail.as_ref().unwrap();
        assert_eq!(detail.label, "What changed from the proposal");
        assert_eq!(
            detail.text,
            "-- Ask before restarting the stack.\n+- For sketches only: ask before restarting the stack."
        );
        let Block::Listing(listing) = &blocks[2] else {
            panic!("{:?}", blocks[2])
        };
        assert_eq!(listing.entries.len(), 1);
        assert_eq!(listing.entries[0].row.label, "Undo until Jan 31");
        assert_eq!(listing.entries[0].actions.len(), 1);
        let undo = &listing.entries[0].actions[0];
        assert_eq!(undo.label, "Undo");
        assert!(
            undo.hint
                .as_deref()
                .is_some_and(|hint| hint.contains("for 30 days"))
        );
        assert!(
            !blocks
                .iter()
                .any(|block| matches!(block, Block::Caption { .. }))
        );
        let plain = applied_card(&revised, None, &applied, &[], 1_000);
        assert!(!plain.iter().any(|block| matches!(block, Block::Facts(_))));
    }

    #[test]
    fn open_tune_ups_list_recurring_first_and_those_without_your_words_last() {
        let held = [
            held(proposal(1, true), TuneUpState::Open),
            held(proposal(0, false), TuneUpState::Open),
            held(proposal(3, true), TuneUpState::Open),
        ];
        let blocks = app(&view(&held, false));
        let badges: Vec<String> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Card(card) => Some(card.badges[0].text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            badges,
            ["Recurring · 3 days", "Single day", "No words of yours"]
        );
    }

    #[test]
    fn an_empty_app_says_so_and_offers_review_now_while_a_review_runs_it_doesnt() {
        let blocks = app(&view(&[], false));
        assert!(matches!(&blocks[0], Block::Header(header) if header.primary.is_some()));
        assert!(blocks.iter().any(|block| matches!(block, Block::Empty(_))));
        let blocks = app(&view(&[], true));
        assert!(
            matches!(&blocks[0], Block::Header(header) if header.primary.is_none() && header.subtitle.as_deref() == Some("Reviewing…"))
        );
    }

    #[test]
    fn an_applied_card_offers_undo_for_thirty_days_only() {
        let applied = Applied {
            at: U64(1_000),
            files: Vec::new(),
            setting: None,
            archive: None,
        };
        let held = [held(
            proposal(1, true),
            TuneUpState::Applied(applied.clone()),
        )];
        let within = View {
            clock: 1_000 + UNDO_MS - 1,
            ..view(&held, false)
        };
        assert!(offers_undo(&app(&within)));
        let after = View {
            clock: 1_000 + UNDO_MS,
            ..view(&held, false)
        };
        assert!(!offers_undo(&app(&after)));
    }

    fn offers_undo(blocks: &[Block]) -> bool {
        blocks.iter().any(|block| {
            matches!(block, Block::Listing(listing) if listing.entries.iter().any(|entry| entry.actions.iter().any(|action| action.label == "Undo")))
        })
    }

    #[test]
    fn a_setting_is_drawn_as_the_toml_it_changes() {
        let change = Change::Setting(SettingEdit {
            extension: "mozaic:agent".to_owned(),
            key: vec!["quiet-reads".to_owned()],
            was: "false".to_owned(),
            becomes: "true".to_owned(),
        });
        assert_eq!(
            diff_of(&change),
            " [extensions.\"mozaic:agent\"]\n-quiet-reads = false\n+quiet-reads = true"
        );
    }

    fn usage_row(
        name: &str,
        kind: UsageKind,
        unit: Option<&str>,
        status: UsageStatus,
        days: u32,
    ) -> UsageRow {
        UsageRow {
            id: format!("u-{name}"),
            kind,
            name: name.to_owned(),
            unit: unit.map(str::to_owned),
            status,
            days,
            you: if days > 0 { 41 } else { 0 },
            claude: if days > 0 { 128 } else { 0 },
            last: (days > 0).then_some(U64(5)),
            since: Some(U64(1)),
            kept: None,
        }
    }

    const USAGE_TITLE: &str = "What you use, and what you don't";

    fn headings(blocks: &[Block]) -> Vec<&SectionHeading> {
        let at = blocks
            .iter()
            .position(
                |block| matches!(block, Block::Section(heading) if heading.title == USAGE_TITLE),
            )
            .expect("the section");
        blocks[at + 1..]
            .iter()
            .filter_map(|block| match block {
                Block::Section(heading) if !heading.title.starts_with("What's new") => {
                    Some(heading)
                }
                _ => None,
            })
            .take_while(|heading| !heading.title.starts_with("What it noticed"))
            .collect()
    }

    fn entries_of<'a>(blocks: &'a [Block], title: &str) -> Vec<&'a ListEntry> {
        let at = blocks
            .iter()
            .position(|block| matches!(block, Block::Section(heading) if heading.title.starts_with(title)))
            .expect("a heading");
        let Block::Section(heading) = &blocks[at] else {
            unreachable!()
        };
        blocks[at + 1..=at + heading.folds.unwrap() as usize]
            .iter()
            .filter_map(|block| match block {
                Block::Listing(listing) => Some(listing.entries.iter()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    #[test]
    fn each_extension_is_one_closed_line_saying_how_much_it_was_used_and_how_many_parts_are_unused()
    {
        let rows = [
            usage_row("git", UsageKind::Extension, None, UsageStatus::Used, 4),
            usage_row(
                "git_log",
                UsageKind::Tool,
                Some("git"),
                UsageStatus::Used,
                4,
            ),
            usage_row(
                "git_pull",
                UsageKind::Tool,
                Some("git"),
                UsageStatus::Unused,
                0,
            ),
            usage_row(
                "git/switch-branch",
                UsageKind::Command,
                Some("git"),
                UsageStatus::Rarely,
                1,
            ),
            usage_row(
                "diagram",
                UsageKind::Extension,
                None,
                UsageStatus::Unused,
                0,
            ),
            usage_row(
                "diagram_draw",
                UsageKind::Tool,
                Some("diagram"),
                UsageStatus::Used,
                0,
            ),
            usage_row("pr-tour", UsageKind::Skill, None, UsageStatus::Rarely, 1),
            usage_row("fresh", UsageKind::Skill, None, UsageStatus::New, 0),
            usage_row("Bash", UsageKind::Tool, None, UsageStatus::Used, 20),
        ];
        let blocks = app(&View {
            usage: &rows,
            daily: &[],
            clock: 3 * 86_400_000,
            ..view(&[], false)
        });
        let outer = blocks
            .iter()
            .find_map(|block| match block {
                Block::Section(heading) if heading.title == USAGE_TITLE => Some(heading),
                _ => None,
            })
            .unwrap();
        assert_eq!(outer.count.as_deref(), Some("1 unused"));
        assert_eq!(outer.closed, None);
        let lines = headings(&blocks);
        let titles: Vec<&str> = lines.iter().map(|heading| heading.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "diagram · unused for 30 days",
                "git · used on 4 of 30 days",
                "Claude Code's own tools",
                "Skills"
            ]
        );
        assert!(
            lines
                .iter()
                .all(|heading| heading.closed == Some(true) && heading.folds.is_some())
        );
        assert_eq!(lines[0].count, None);
        assert_eq!(lines[1].count.as_deref(), Some("1 unused"));
        assert_eq!(lines[3].count, None);
        let git = entries_of(&blocks, "git ·");
        let labels: Vec<&str> = git.iter().map(|entry| entry.row.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Tool git_log", "Tool git_pull", "Command switch-branch"]
        );
        assert_eq!(
            git[0].row.detail.as_deref(),
            Some("Used on 4 of 30 days · 41 by you, 128 by Claude")
        );
        assert_eq!(git[0].badges[0].text, "Used");
        assert_eq!(git[1].row.detail.as_deref(), Some("Unused for 30 days"));
        assert_eq!(git[1].badges[0].tone, Some(Tone::Warn));
        assert_eq!(git[2].badges[0].text, "Rarely");
        let skills = entries_of(&blocks, "Skills");
        let fresh = skills
            .iter()
            .find(|entry| entry.row.label == "fresh")
            .unwrap();
        assert_eq!(fresh.badges[0].text, "New");
        assert_eq!(fresh.row.detail.as_deref(), Some("Installed 2 days ago"));
    }

    #[test]
    fn a_new_thing_says_when_it_arrived_in_words() {
        let mut fresh = usage_row("fresh", UsageKind::Skill, None, UsageStatus::New, 0);
        fresh.since = Some(U64(2 * 86_400_000));
        let detail = |clock: u64| usage_detail(&fresh, clock);
        assert_eq!(detail(2 * 86_400_000 + 5), "Installed today");
        assert_eq!(detail(3 * 86_400_000), "Installed yesterday");
        assert_eq!(detail(5 * 86_400_000), "Installed 3 days ago");
    }

    #[test]
    fn keep_opens_one_reason_field_under_its_row_and_a_kept_row_is_purple_with_its_reason() {
        let mut kept = usage_row("release", UsageKind::Skill, None, UsageStatus::Unused, 0);
        kept.kept = Some("for releases only".to_owned());
        let rows = [
            usage_row("old", UsageKind::Skill, None, UsageStatus::Unused, 0),
            usage_row("other", UsageKind::Skill, None, UsageStatus::Unused, 0),
            usage_row("daily", UsageKind::Skill, None, UsageStatus::Used, 9),
            kept,
        ];
        let blocks = app(&View {
            usage: &rows,
            daily: &[],
            ..view(&[], false)
        });
        let skills = entries_of(&blocks, "Skills");
        let by = |name: &str| {
            skills
                .iter()
                .find(|entry| entry.row.label == name)
                .copied()
                .unwrap()
        };
        assert_eq!(by("old").actions[0].label, "Keep…");
        assert!(by("old").actions[0].request.ends_with("start-keeping"));
        assert!(by("old").actions[0].payload.contains("u-old"));
        assert!(by("daily").actions.is_empty());
        assert!(by("release").actions.is_empty());
        let purple = by("release");
        assert_eq!(purple.badges[0].text, "Kept");
        assert_eq!(purple.badges[0].color.as_deref(), Some("purple"));
        assert_eq!(purple.row.detail.as_deref(), Some("for releases only"));
        let Does::Request(sent) = &purple.menu[0].does else {
            panic!("a request")
        };
        assert_eq!(sent.request, "unkeep-usage");
        assert!(!blocks.iter().any(|block| matches!(block, Block::Form(_))));
        let open = app(&View {
            usage: &rows,
            daily: &[],
            keeping: Some("u-old"),
            ..view(&[], false)
        });
        let forms: Vec<&Form> = open
            .iter()
            .filter_map(|block| match block {
                Block::Form(form) => Some(form),
                _ => None,
            })
            .collect();
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0].fields[0].name, "reason");
        assert!(matches!(forms[0].fields[0].input, FormInput::Line { .. }));
        let buttons: Vec<&str> = forms[0]
            .buttons
            .iter()
            .map(|button| button.label.as_str())
            .collect();
        assert_eq!(buttons, ["Keep", "Cancel"]);
        assert!(forms[0].buttons[0].request.ends_with("keep-usage"));
        assert!(forms[0].buttons[0].payload.contains("u-old"));
        assert!(forms[0].buttons[1].request.ends_with("cancel-keeping"));
        let at = open
            .iter()
            .position(|block| matches!(block, Block::Form(_)))
            .unwrap();
        let Block::Listing(before) = &open[at - 1] else {
            panic!("the row first")
        };
        assert_eq!(before.entries.last().unwrap().row.label, "old");
        assert!(before.entries.last().unwrap().actions.is_empty());
        let Block::Listing(after) = &open[at + 1] else {
            panic!("the rest after")
        };
        assert_eq!(after.entries[0].row.label, "other");
        assert_eq!(after.entries[0].actions[0].label, "Keep…");
        let Block::Section(heading) = open
            .iter()
            .find(|block| matches!(block, Block::Section(heading) if heading.title == "Skills"))
            .unwrap()
        else {
            unreachable!()
        };
        assert_eq!(heading.folds, Some(3));
    }

    #[test]
    fn an_unused_extension_is_kept_from_its_line_and_a_kept_one_stops_there() {
        let mut quiet = usage_row(
            "diagram",
            UsageKind::Extension,
            None,
            UsageStatus::Unused,
            0,
        );
        let blocks = app(&View {
            usage: &[quiet.clone()],
            daily: &[],
            ..view(&[], false)
        });
        let line = headings(&blocks)[0];
        assert_eq!(line.actions[0].label, "Keep…");
        quiet.kept = Some("for sketches".to_owned());
        let blocks = app(&View {
            usage: &[quiet],
            daily: &[],
            ..view(&[], false)
        });
        let line = headings(&blocks)[0];
        assert_eq!(line.title, "diagram · kept, for sketches");
        assert_eq!(line.actions[0].label, "Stop keeping");
    }

    #[test]
    fn the_page_has_no_usage_section_until_something_was_offered() {
        let blocks = app(&view(&[], false));
        assert!(!blocks.iter().any(|block| matches!(block, Block::Section(heading) if heading.title.starts_with("What you use"))));
    }

    fn usage_drop() -> Proposal {
        let mut made = proposal(0, false);
        made.kind = ProposalKind::Task;
        made.title = "Drop the pr-tour skill, unused for 30 days".to_owned();
        made.change = Change::Task(crate::mozaic_tune::Task {
            fix: FixKind::Setting,
            prompt: "Remove it".to_owned(),
        });
        made.usage = Some(usage_row(
            "pr-tour",
            UsageKind::Skill,
            None,
            UsageStatus::Unused,
            0,
        ));
        made
    }

    #[test]
    fn a_drop_card_says_usage_check_cites_its_row_and_has_no_code_comment_or_fix_badge() {
        let blocks = open_card(&usage_drop(), None, &[], &[]);
        let Block::Card(card) = &blocks[0] else {
            panic!("a card")
        };
        assert_eq!(card.said.as_deref(), Some("Usage check"));
        assert_eq!(badge_texts(&blocks), ["Unused · 30 days"]);
        assert!(!has_code(&blocks));
        assert!(!has_comment(&blocks));
        assert!(blocks.iter().any(|block| matches!(block, Block::Action(action) if action.label == "Ask your agent to remove it")));
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Ask(ask) if ask.label == "Deny…"))
        );
        let menu = blocks.iter().find_map(|block| match block {
            Block::Menu(item) => Some(item),
            _ => None,
        });
        let labels: Vec<&str> = menu
            .unwrap()
            .menu
            .iter()
            .map(|entry| entry.label.as_str())
            .collect();
        assert_eq!(labels, ["Not yet"]);
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Block::Row(row) if row.label == "pr-tour"))
        );
        assert_eq!(rank(&usage_drop()).2, 0);
    }

    fn idea_task() -> Proposal {
        let mut made = proposal(14, false);
        made.title = "Open the git log from ⌘P".to_owned();
        made.kind = ProposalKind::Task;
        made.quotes = Vec::new();
        made.change = Change::Task(crate::mozaic_tune::Task {
            fix: FixKind::Extension,
            prompt: "Add a ⌘P command to git.".to_owned(),
        });
        made.idea = Some(IdeaNote {
            cites: vec![
                "e1 | git | 12 tools, 3 panels, 4 commands | used on 14 of 30 days | 41 by you, 128 by Claude"
                    .to_owned(),
            ],
            effort: "small".to_owned(),
            risk: "One more command.".to_owned(),
        });
        made
    }

    fn idea_setting() -> Proposal {
        let mut made = idea_task();
        made.title = "Poll git faster".to_owned();
        made.kind = ProposalKind::Setting;
        made.change = Change::Setting(SettingEdit {
            extension: "git".to_owned(),
            key: vec!["poll".to_owned()],
            was: "30".to_owned(),
            becomes: "10".to_owned(),
        });
        made
    }

    fn button_labels(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Action(action) => Some(action.label.clone()),
                Block::Ask(ask) => Some(ask.label.clone()),
                Block::Form(form) => form.buttons.first().map(|button| button.label.clone()),
                _ => None,
            })
            .collect()
    }

    fn tab_options(blocks: &[Block]) -> (Vec<String>, String) {
        let Some(Block::Tabs(tabs)) = blocks.get(1) else {
            panic!("tabs follow the header: {:?}", blocks.get(1))
        };
        (
            tabs.options
                .iter()
                .map(|option| option.label.clone())
                .collect(),
            tabs.chosen.clone(),
        )
    }

    fn headline(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Card(card) => card.title.clone(),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn two_tabs_count_their_open_cards_leave_out_a_zero_and_start_on_friction() {
        let held = [
            held(proposal(2, true), TuneUpState::Open),
            held(idea_task(), TuneUpState::Open),
        ];
        let blocks = app(&view(&held, false));
        assert_eq!(
            tab_options(&blocks),
            (
                vec!["Friction · 1".to_owned(), "Ideas · 1".to_owned()],
                "friction".to_owned()
            )
        );
        let none = app(&view(&[], false));
        assert_eq!(
            tab_options(&none).0,
            vec!["Friction".to_owned(), "Ideas".to_owned()]
        );
        let odd = app(&View {
            chosen: Some("other"),
            ..view(&held, false)
        });
        assert_eq!(tab_options(&odd).1, "friction");
    }

    #[test]
    fn the_heading_counts_both_tabs_and_each_tab_draws_only_its_own_cards() {
        let held = [
            held(proposal(2, true), TuneUpState::Open),
            held(idea_task(), TuneUpState::Open),
            held(idea_setting(), TuneUpState::Open),
        ];
        let Block::Header(header) = &app(&view(&held, false))[0] else {
            panic!("header")
        };
        assert_eq!(header.badges[0].text, "3 open");
        let friction = headline(&app(&view(&held, false)));
        assert_eq!(friction.len(), 1);
        assert!(!friction.contains(&"Open the git log from ⌘P".to_owned()));
        let ideas = headline(&app(&View {
            chosen: Some("ideas"),
            ..view(&held, false)
        }));
        assert_eq!(ideas, ["Open the git log from ⌘P", "Poll git faster"]);
    }

    #[test]
    fn an_idea_card_says_idea_shows_its_numbers_as_evidence_and_has_no_comment_or_code() {
        let task = open_card(&idea_task(), None, &[], &[]);
        assert_eq!(badge_texts(&task), ["Idea"]);
        let Block::Card(card) = &task[0] else {
            panic!("card")
        };
        assert_eq!(card.said, None);
        assert_eq!(card.badges[0].color.as_deref(), Some("purple"));
        assert!(!has_comment(&task));
        assert!(!has_code(&task));
        let evidence: Vec<&Row> = task
            .iter()
            .filter_map(|block| match block {
                Block::Row(row) => Some(row),
                _ => None,
            })
            .collect();
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].label, "Evidence");
        assert_eq!(
            evidence[0].detail.as_deref(),
            Some(
                "git · 12 tools, 3 panels, 4 commands · used on 14 of 30 days · 41 by you, 128 by Claude"
            )
        );
        assert_eq!(
            button_labels(&task),
            ["Ask your agent to build it", "Deny…"]
        );
        let setting = open_card(&idea_setting(), None, &[], &[]);
        assert_eq!(badge_texts(&setting), ["Idea", "A setting"]);
        assert_eq!(button_labels(&setting), ["Change the setting", "Deny…"]);
        assert!(!has_comment(&setting));
        assert!(!has_code(&setting));
        let menu = setting.iter().find_map(|block| match block {
            Block::Menu(item) => Some(item),
            _ => None,
        });
        let labels: Vec<&str> = menu
            .unwrap()
            .menu
            .iter()
            .map(|entry| entry.label.as_str())
            .collect();
        assert_eq!(labels, ["Not yet"]);
    }

    #[test]
    fn an_idea_task_asks_which_claude_like_any_other_task() {
        let claudes = vec![("terminal:a".to_owned(), "Claude in acme".to_owned())];
        let blocks = open_card(&idea_task(), None, &claudes, &[]);
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Form(form) if form.buttons[0].label == "Ask your agent to build it"
        )));
    }

    fn ideas_view<'a>(held: &'a [Held]) -> View<'a> {
        View {
            chosen: Some("ideas"),
            clock: 10 * DAY_MS,
            ..view(held, false)
        }
    }

    fn empties(blocks: &[Block]) -> Vec<(String, Option<String>)> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Empty(empty) => Some((empty.title.clone(), empty.detail.clone())),
                _ => None,
            })
            .collect()
    }

    fn reviewed_rows(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Row(row) if row.label.starts_with("Reviewed") => Some(row.label.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_ideas_tab_waits_for_the_model_check_and_says_so() {
        let blocks = app(&ideas_view(&[]));
        assert_eq!(
            empties(&blocks),
            [(
                "Waiting for the model check".to_owned(),
                Some("Ideas come once every model has a verdict.".to_owned())
            )]
        );
        assert!(reviewed_rows(&blocks).is_empty());
    }

    #[test]
    fn the_ideas_tab_says_when_it_last_looked_and_when_it_looks_next() {
        let at = 6 * DAY_MS;
        let blocks = app(&View {
            ideas_checked: Some(at),
            ideas_ready: true,
            ..ideas_view(&[])
        });
        assert_eq!(
            reviewed_rows(&blocks),
            ["Reviewed 4 days ago · next in 3 days"]
        );
        assert!(blocks.iter().all(|block| !matches!(
            block,
            Block::Row(row) if row.label.starts_with("Reviewed") && row.at.is_some()
        )));
        assert_eq!(empties(&blocks)[0].0, "No ideas right now");
        let today = app(&View {
            ideas_checked: Some(10 * DAY_MS),
            ideas_ready: true,
            ..ideas_view(&[])
        });
        assert_eq!(reviewed_rows(&today), ["Reviewed today · next in 7 days"]);
        let overdue = app(&View {
            ideas_checked: Some(DAY_MS),
            ideas_ready: true,
            ..ideas_view(&[])
        });
        assert_eq!(
            reviewed_rows(&overdue),
            ["Reviewed 9 days ago · next once you've been away"]
        );
        let stale = app(&View {
            ideas_checked: Some(at),
            ideas_ready: false,
            ..ideas_view(&[])
        });
        assert_eq!(empties(&stale)[0].0, "Waiting for the model check");
        assert_eq!(reviewed_rows(&stale).len(), 1);
    }

    #[test]
    fn open_ideas_replace_the_empty_state_and_a_held_or_applied_idea_stays_on_its_tab() {
        let held = [
            held(idea_task(), TuneUpState::Open),
            held(idea_setting(), TuneUpState::Watching),
        ];
        let blocks = app(&View {
            ideas_ready: true,
            ..ideas_view(&held)
        });
        assert!(empties(&blocks).is_empty());
        assert!(
            blocks.iter().any(
                |block| matches!(block, Block::Section(heading) if heading.title == "Watching")
            )
        );
        let friction = app(&view(&held, false));
        assert!(
            !friction.iter().any(
                |block| matches!(block, Block::Section(heading) if heading.title == "Watching")
            )
        );
        assert_eq!(empties(&friction)[0].0, "Nothing to tune yet");
    }

    fn read_finding(title: &str, practice: Option<&str>) -> Finding {
        Finding {
            id: "fabc".to_owned(),
            kind: FindingKind::Guidance,
            url: "https://www.anthropic.com/news/short-files".to_owned(),
            host: "www.anthropic.com".to_owned(),
            title: title.to_owned(),
            takeaway: "Short instruction files are followed more reliably.".to_owned(),
            practice: practice.map(str::to_owned),
            published: "2026-11-05".to_owned(),
            fetched: "2026-12-14".to_owned(),
        }
    }

    fn researched_rule() -> Proposal {
        let mut made = proposal(0, false);
        made.quotes.clear();
        made.research = Some("fabc".to_owned());
        made
    }

    fn texts_of(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Markdown { value } => Some(value.clone()),
                _ => None,
            })
            .collect()
    }

    fn view_of<'a>(findings: &'a [Finding], researched: Option<u64>) -> View<'a> {
        View {
            held: &[],
            last: None,
            reviewing: false,
            clock: 0,
            noticed: &[],
            claudes: &[],
            models: &[],
            verdicts: &[],
            checked: None,
            usage: &[],
            daily: &[],
            keeping: None,
            findings,
            researched,
            chosen: None,
            ideas_checked: None,
            ideas_ready: false,
        }
    }

    #[test]
    fn the_whats_new_section_says_how_to_switch_it_on_until_something_was_read() {
        let blocks = whats_new(&view_of(&[], None));
        let Block::Section(heading) = &blocks[0] else {
            panic!("a section")
        };
        assert_eq!(heading.title, "What's new from Anthropic and research");
        assert_eq!(heading.count, None);
        assert_eq!(heading.folds, Some(1));
        let Block::Empty(empty) = &blocks[1] else {
            panic!("an empty state")
        };
        assert_eq!(empty.title, "Nothing read yet");
        assert_eq!(
            empty.detail.as_deref(),
            Some("It reads once a week while Read what's new is on in Settings → Tune.")
        );
        let after = whats_new(&view_of(&[], Some(86_400_000 * 20_800)));
        let Block::Empty(empty) = &after[1] else {
            panic!("an empty state")
        };
        assert_eq!(empty.title, "Nothing new from the last reading");
    }

    #[test]
    fn a_finding_is_a_linked_title_a_line_of_site_and_dates_the_takeaway_and_its_practice_folded() {
        let found = [
            read_finding(
                "Instruction files stay short",
                Some("Keep the always loaded file short."),
            ),
            read_finding("A paper [on] memory", None),
        ];
        let blocks = whats_new(&view_of(&found, None));
        let Block::Section(heading) = &blocks[0] else {
            panic!("a section")
        };
        assert_eq!(heading.count.as_deref(), Some("2"));
        assert_eq!(heading.folds, Some(6));
        assert!(!blocks.iter().any(|block| matches!(
            block,
            Block::Card(_)
                | Block::Section(SectionHeading {
                    closed: Some(true),
                    ..
                })
        )));
        assert!(matches!(
            &blocks[1],
            Block::Markdown { value } if value == "[Instruction files stay short](https://www.anthropic.com/news/short-files)"
        ));
        assert!(matches!(
            &blocks[2],
            Block::Caption { value: line } if line == "www.anthropic.com · published Nov 5 · checked Dec 14"
        ));
        let Block::Facts(row) = &blocks[3] else {
            panic!("the takeaway with its fold")
        };
        assert_eq!(
            row.facts[0].value,
            "Short instruction files are followed more reliably."
        );
        let fold = row.facts[0].detail.as_ref().expect("a fold");
        assert_eq!(
            (fold.label.as_str(), fold.text.as_str()),
            (
                "The practice it suggests",
                "Keep the always loaded file short."
            )
        );
        assert!(matches!(
            &blocks[4],
            Block::Markdown { value } if value == "[A paper on memory](https://www.anthropic.com/news/short-files)"
        ));
        assert!(
            matches!(&blocks[6], Block::Text { value } if value == "Short instruction files are followed more reliably.")
        );
    }

    #[test]
    fn a_date_in_another_year_than_the_check_says_its_year() {
        assert_eq!(short_date("2025-11-05", Some(2026)), "Nov 5, 2025");
        assert_eq!(short_date("2026-10", Some(2026)), "Oct");
    }

    #[test]
    fn a_month_alone_is_shown_as_a_month_and_a_link_cannot_be_broken_by_its_address_or_title() {
        assert_eq!(shown_date("2026-11"), "Nov 2026");
        assert_eq!(shown_date("soon"), "soon");
        assert_eq!(
            link("a](https://evil.com) *b*", "https://x.org/a(b)"),
            "[a(https://evil.com) b](https://x.org/a%28b%29)"
        );
    }

    #[test]
    fn a_research_based_card_says_so_cites_the_page_with_its_link_and_date_and_has_no_code_or_comment()
     {
        let found = [read_finding("Instruction files stay short", Some("p"))];
        let blocks = open_card(&researched_rule(), None, &[], &found);
        let Block::Card(card) = &blocks[0] else {
            panic!("a card")
        };
        assert_eq!(card.said, None);
        assert_eq!(
            badge_texts(&blocks),
            ["Research-based", "Always-on · 120 characters"]
        );
        assert_eq!(card.badges[0].color.as_deref(), Some("teal"));
        assert!(!has_comment(&blocks));
        let caption = blocks
            .iter()
            .position(|block| matches!(block, Block::Caption { value: line } if line == "Adds to ~/.claude/CLAUDE.md:"))
            .expect("the caption");
        assert!(matches!(
            &blocks[caption + 1],
            Block::Markdown { value } if value == "> - Ask before restarting."
        ));
        let mut long = researched_rule();
        long.change = Change::Edit(Edit {
            path: "/home/.claude/CLAUDE.md".to_owned(),
            old: String::new(),
            new: "- Keep this file to a screen, and move detail into linked notes.\n- Name the commands to run first.".to_owned(),
        });
        let tall = open_card(&long, None, &[], &found);
        assert!(texts_of(&tall).iter().any(|text| text
            == "> - Keep this file to a screen, and move detail into linked notes.\n> - Name the commands to run first."));
        assert!(!has_code(&tall));
        let accept = blocks
            .iter()
            .position(|block| matches!(block, Block::Action(action) if action.label.starts_with("Add") || action.label == "Accept"))
            .expect("accept");
        assert!(caption < accept);
        let _ = card;
        let menu = blocks.iter().find_map(|block| match block {
            Block::Menu(item) => Some(item),
            _ => None,
        });
        let labels: Vec<&str> = menu
            .unwrap()
            .menu
            .iter()
            .map(|entry| entry.label.as_str())
            .collect();
        assert_eq!(labels, ["Not yet"]);
        let texts = texts_of(&blocks);
        assert!(texts.iter().any(|text| text.contains(
            "[Instruction files stay short](https://www.anthropic.com/news/short-files) · www.anthropic.com · published Nov 5, 2026"
        )));
        let gone = open_card(&researched_rule(), None, &[], &[]);
        assert!(
            texts_of(&gone)
                .iter()
                .any(|text| text.contains("no longer keeps"))
        );
        assert!(!has_code(&gone));
    }

    #[test]
    fn the_usage_heading_leaves_its_count_out_when_nothing_is_unused() {
        let row = |name: &str, status: UsageStatus| UsageRow {
            id: crate::usage::row_id(UsageKind::Skill, None, name),
            kind: UsageKind::Skill,
            name: name.to_owned(),
            unit: None,
            status,
            days: 3,
            you: 1,
            claude: 1,
            last: Some(U64(1)),
            since: Some(U64(1)),
            kept: None,
        };
        let heading = |rows: &[UsageRow]| {
            let mut view = view_of(&[], None);
            view.usage = rows;
            usage(&view)
                .into_iter()
                .find_map(|block| match block {
                    Block::Section(heading) if heading.title == USAGE_TITLE => Some(heading),
                    _ => None,
                })
                .unwrap()
        };
        assert_eq!(heading(&[row("daily", UsageStatus::Used)]).count, None);
        assert_eq!(
            heading(&[
                row("daily", UsageStatus::Used),
                row("old", UsageStatus::Unused)
            ])
            .count
            .as_deref(),
            Some("1 unused")
        );
    }

    #[test]
    fn uses_a_day_are_two_totals_each_with_its_line_and_nothing_counted_shows_neither() {
        assert!(daily_uses(&[]).is_none());
        assert!(daily_uses(&[(0, 0), (0, 0)]).is_none());
        let Some(Block::Stats { value }) = daily_uses(&[(2, 0), (3, 0)]) else {
            panic!("two totals");
        };
        assert_eq!(value[0].value, "5");
        assert_eq!(value[0].trend, Some(vec![F64(2.0), F64(3.0)]));
        assert_eq!(value[1].value, "0");
        assert_eq!(value[1].trend, None);
    }
}
