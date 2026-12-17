use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ledger::{self, RawObservation};
use crate::mozaic_tune::{
    Applied, Change, Counter, CounterKind, Edit, Finding, FixKind, Judging, Kept, Known,
    MemoryNote, MomentKind, Observation, Proposal, ProposalKind, Quote, SettingEdit, SkillNote,
    Task, TemplateNote, TuneUpState,
};
use crate::words::{cap, fingerprint, has_secret, neutralize, overlaps, word_set};

pub const MAX_PER_REVIEW: usize = 6;
pub const MAX_CANDIDATES: usize = 10;

const BUILD_ON_WHAT_IS_THERE: &str = "Before you build this, check whether a setting, preset, or command already does it (`mozaic setting` lists every setting with what it takes), or whether an installed extension could take it as a feature (`mozaic guide` lists them). Tell me what you found, recommend that route, and ask me before you change anything. If it belongs in an installed extension, make the change in a copy (`mozaic ext customize <name>`), which I can then send back with Make a PR…. A new extension comes last, after you've looked in the store.";

pub fn sent(task: &Task) -> String {
    match task.fix {
        FixKind::Panel | FixKind::Command | FixKind::Extension => {
            format!("{}\n\n{BUILD_ON_WHAT_IS_THERE}", task.prompt)
        }
        FixKind::Skill | FixKind::Setting | FixKind::Template => task.prompt.clone(),
    }
}
pub const RULES_BUDGET: u32 = 6000;
pub const INDEX_BUDGET: u32 = 8000;
pub const MIN_QUOTE: usize = 10;
pub const MAX_CHANGE: usize = 1500;
pub const TITLE_LIMIT: usize = 90;
pub const WHY_LIMIT: usize = 600;
const GAP: char = '…';
pub const DAY_MS: u64 = 86_400_000;
pub const MOST_RESEARCH_PER_REVIEW: usize = 2;
const COPIED_WORDS: usize = 6;
pub const UNDO_MS: u64 = 30 * DAY_MS;
const CREDENTIAL_PLACES: [&str; 8] = [
    ".ssh",
    ".aws",
    ".gnupg",
    ".env",
    "keychain",
    ".netrc",
    ".npmrc",
    "credentials",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawQuote {
    pub moment: u32,
    pub words: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Raw {
    pub title: String,
    pub why: String,
    pub kind: String,
    pub project: String,
    pub quotes: Vec<RawQuote>,
    pub old: String,
    pub new: String,
    pub name: String,
    pub description: String,
    pub body: String,
    pub extension: String,
    pub key: Vec<String>,
    pub value: String,
    #[serde(default)]
    pub counter: String,
    #[serde(default)]
    pub fix: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub observations: Vec<String>,
    #[serde(default)]
    pub research: String,
    #[serde(default)]
    pub revises: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Answer {
    pub proposals: Vec<Raw>,
    pub note: String,
    #[serde(default)]
    pub observations: Vec<RawObservation>,
    #[serde(default)]
    pub model_verdicts: Vec<crate::models::RawVerdict>,
    #[serde(default)]
    pub usage_verdicts: Vec<crate::usage::RawUsage>,
    #[serde(default)]
    pub outcomes: Vec<crate::outcomes::RawOutcome>,
    #[serde(default)]
    pub citations: Vec<crate::tidy::RawCitation>,
    #[serde(default)]
    pub tidy: Vec<crate::tidy::RawTidy>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    pub extension: String,
    pub key: Vec<String>,
    pub value: String,
}

#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub home: &'a Path,
    pub moments: &'a [Kept],
    pub known: &'a [Known],
    pub settings: &'a [Leaf],
    pub counters: &'a [Counter],
    pub observations: &'a [Observation],
    pub findings: &'a [Finding],
    pub judging: &'a [Judging],
}

pub fn can_undo(applied: &Applied, clock: u64) -> bool {
    clock < applied.at.0.saturating_add(UNDO_MS)
}

pub fn yours(kind: MomentKind) -> bool {
    matches!(
        kind,
        MomentKind::Prompt | MomentKind::Steered | MomentKind::Answered | MomentKind::AnswerChanged
    )
}

pub fn rules_path(home: &Path) -> PathBuf {
    home.join(".claude").join("CLAUDE.md")
}

pub fn skill_path(home: &Path, name: &str) -> PathBuf {
    home.join(".claude")
        .join("skills")
        .join(name)
        .join("SKILL.md")
}

pub fn skill_text(note: &SkillNote) -> String {
    format!(
        "---\nname: {}\ndescription: {}\n---\n\n{}\n",
        note.name,
        note.description.replace('\n', " "),
        note.body.trim()
    )
}

pub fn project_key(folder: &str) -> String {
    folder
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

pub fn memory_dir(home: &Path, project: &str) -> PathBuf {
    home.join(".claude")
        .join("projects")
        .join(project_key(project))
        .join("memory")
}

pub fn shown_path(home: &Path, path: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

pub fn quote_found(words: &str, moment: &Kept) -> Option<String> {
    if !yours(moment.moment.kind) {
        return None;
    }
    let original: Vec<char> = moment.moment.words.chars().collect();
    let seen: Vec<char> = neutralize(&moment.moment.words).chars().collect();
    let mut from = 0;
    let mut shown = Vec::new();
    for part in words
        .split(GAP)
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let wanted: Vec<char> = neutralize(part).chars().collect();
        if wanted.len() < MIN_QUOTE {
            return None;
        }
        let at = find_from(&seen, &wanted, from)?;
        shown.push(original[at..at + wanted.len()].iter().collect::<String>());
        from = at + wanted.len();
    }
    (!shown.is_empty()).then(|| shown.join(&format!(" {GAP} ")))
}

fn find_from(seen: &[char], wanted: &[char], from: usize) -> Option<usize> {
    if wanted.is_empty() || seen.len() < wanted.len() {
        return None;
    }
    (from..=seen.len() - wanted.len()).find(|&at| seen[at..at + wanted.len()] == *wanted)
}

pub fn quotes_of(raw: &[RawQuote], moments: &[Kept]) -> Vec<Quote> {
    raw.iter()
        .filter_map(|quote| {
            let moment = moments.iter().find(|kept| kept.id == quote.moment)?;
            let found = quote_found(&quote.words, moment);
            Some(Quote {
                moment: quote.moment,
                words: found.clone().unwrap_or_else(|| cap(&quote.words, 300)),
                verified: found.is_some(),
                terminal: moment.moment.terminal.clone(),
                folder: moment.moment.folder.clone(),
                at: moment.moment.at,
            })
        })
        .collect()
}

pub fn days_of(quotes: &[Quote]) -> u32 {
    let mut days: Vec<u64> = quotes
        .iter()
        .filter(|quote| quote.verified)
        .map(|quote| quote.at.0 / DAY_MS)
        .collect();
    days.sort_unstable();
    days.dedup();
    days.len() as u32
}

pub fn safe_path(home: &Path, path: &Path) -> Result<(), String> {
    let below = path
        .strip_prefix(home)
        .map_err(|_| format!("{} isn't in your home folder", path.display()))?;
    if below.as_os_str().is_empty() {
        return Err(format!("{} isn't a file", path.display()));
    }
    if below.components().any(|part| {
        let name = part.as_os_str().to_string_lossy().to_lowercase();
        CREDENTIAL_PLACES.iter().any(|place| name.contains(place))
    }) {
        return Err(format!("{} is a place for credentials", path.display()));
    }
    let mut at = home.to_path_buf();
    for part in below.components() {
        at.push(part);
        if let Ok(meta) = std::fs::symlink_metadata(&at) {
            if meta.file_type().is_symlink() {
                return Err(format!("{} is a link", at.display()));
            }
            if at == path && !meta.is_file() {
                return Err(format!("{} isn't a regular file", at.display()));
            }
        }
    }
    Ok(())
}

pub fn plain_name(name: &str) -> Result<(), String> {
    let fine = !name.is_empty()
        && name.len() <= 60
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.starts_with('-');
    if fine {
        Ok(())
    } else {
        Err(format!(
            "`{name}` isn't a plain name: lowercase letters, digits, and dashes"
        ))
    }
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("couldn't read {}: {error}", path.display())),
    }
}

pub fn edited(text: &str, old: &str, new: &str) -> Result<String, String> {
    if old.is_empty() {
        let mut joined = text.to_owned();
        if !joined.is_empty() && !joined.ends_with('\n') {
            joined.push('\n');
        }
        joined.push_str(new);
        if !joined.ends_with('\n') {
            joined.push('\n');
        }
        return Ok(joined);
    }
    match text.matches(old).count() {
        1 => Ok(text.replacen(old, new, 1)),
        0 => Err("the text to replace isn't in the file".to_owned()),
        _ => Err("the text to replace occurs more than once".to_owned()),
    }
}

pub fn indexed(text: &str, line: &str) -> String {
    let mut joined = text.to_owned();
    if !joined.is_empty() && !joined.ends_with('\n') {
        joined.push('\n');
    }
    joined.push_str(line);
    joined.push('\n');
    joined
}

pub fn memory_text(note: &MemoryNote) -> String {
    format!(
        "---\nname: {}\ndescription: {}\nmetadata:\n  node_type: memory\n  type: feedback\n---\n\n{}\n",
        note.file,
        note.description.replace('\n', " "),
        note.body.trim()
    )
}

pub fn index_line(title: &str, note: &MemoryNote) -> String {
    format!(
        "- [{}]({}.md) — {}",
        title.replace(['[', ']'], ""),
        note.file,
        note.description.replace('\n', " ")
    )
}

pub fn change_text(change: &Change) -> String {
    match change {
        Change::Edit(edit) => format!("{}\n{}", edit.old, edit.new),
        Change::Memory(note) => format!("{}\n{}\n{}", note.file, note.description, note.body),
        Change::Setting(setting) => format!(
            "{} {} {}",
            setting.extension,
            setting.key.join("."),
            setting.becomes
        ),
        Change::Skill(note) => format!("{}\n{}\n{}", note.name, note.description, note.body),
        Change::Task(task) => task.prompt.clone(),
        Change::Template(note) => template_text(note),
    }
}

pub fn template_text(note: &TemplateNote) -> String {
    format!("{} {}", note.file, note.panels.join(" "))
}

pub fn similar_to_a_denial(change: &Change, known: &[Known]) -> bool {
    let words = word_set(&change_text(change));
    known
        .iter()
        .filter(|known| matches!(known.state, TuneUpState::Denied { .. }))
        .any(|known| overlaps(&words, &word_set(&known.text)))
}

pub fn already_proposed(change: &Change, known: &[Known]) -> bool {
    let words = word_set(&change_text(change));
    known
        .iter()
        .filter(|known| matches!(known.state, TuneUpState::Open | TuneUpState::Applied(_)))
        .any(|known| {
            let theirs = word_set(&known.text);
            words == theirs || overlaps(&words, &theirs) && words.len().abs_diff(theirs.len()) <= 2
        })
}

struct Planned {
    kind: ProposalKind,
    scope: String,
    change: Change,
    target_hash: String,
    size: Option<u32>,
    budget: Option<u32>,
    evidence: Option<Counter>,
}

fn plan_rule(raw: &Raw, home: &Path, removal: bool) -> Result<Planned, String> {
    let path = rules_path(home);
    safe_path(home, &path)?;
    let before = read_text(&path)?;
    let text = before.clone().unwrap_or_default();
    if raw.new.trim().is_empty() && !(removal && !raw.old.is_empty()) {
        return Err("a rule with no text".to_owned());
    }
    let after = edited(&text, &raw.old, &raw.new)?;
    grows_within(&text, &after, RULES_BUDGET, "your rules")?;
    Ok(Planned {
        kind: ProposalKind::Rule,
        scope: shown_path(home, &path),
        change: Change::Edit(Edit {
            path: path.display().to_string(),
            old: raw.old.clone(),
            new: raw.new.clone(),
        }),
        target_hash: before.map(|text| fingerprint(&text)).unwrap_or_default(),
        size: Some(after.chars().count() as u32),
        budget: Some(RULES_BUDGET),
        evidence: None,
    })
}

fn grows_within(before: &str, after: &str, budget: u32, what: &str) -> Result<(), String> {
    let (was, now) = (before.chars().count() as u32, after.chars().count() as u32);
    if now > budget && now > was {
        Err(format!(
            "{what} would grow to {now} characters, past its budget of {budget}"
        ))
    } else {
        Ok(())
    }
}

fn plan_memory(raw: &Raw, title: &str, ctx: &Context) -> Result<Planned, String> {
    let known_folder = ctx
        .moments
        .iter()
        .filter_map(|kept| kept.moment.folder.as_deref())
        .any(|folder| folder == raw.project);
    if !known_folder {
        return Err(format!("`{}` isn't a folder you worked in", raw.project));
    }
    plain_name(&raw.name)?;
    if raw.body.trim().is_empty() || raw.description.trim().is_empty() {
        return Err("a memory needs a description and a body".to_owned());
    }
    let dir = memory_dir(ctx.home, &raw.project);
    let file = dir.join(format!("{}.md", raw.name));
    let index = dir.join("MEMORY.md");
    safe_path(ctx.home, &file)?;
    safe_path(ctx.home, &index)?;
    if file.exists() {
        return Err(format!("{} already exists", raw.name));
    }
    let note = MemoryNote {
        project: raw.project.clone(),
        file: raw.name.clone(),
        description: cap(&raw.description, 200),
        body: raw.body.clone(),
    };
    let before = read_text(&index)?;
    let text = before.clone().unwrap_or_default();
    let after = indexed(&text, &index_line(title, &note));
    grows_within(&text, &after, INDEX_BUDGET, "the memory index")?;
    Ok(Planned {
        kind: ProposalKind::Memory,
        scope: shown_path(ctx.home, &file),
        change: Change::Memory(note),
        target_hash: before.map(|text| fingerprint(&text)).unwrap_or_default(),
        size: Some(after.chars().count() as u32),
        budget: Some(INDEX_BUDGET),
        evidence: None,
    })
}

fn plan_setting(raw: &Raw, ctx: &Context) -> Result<Planned, String> {
    let leaf = ctx
        .settings
        .iter()
        .find(|leaf| {
            (leaf.extension == raw.extension
                || leaf.extension.rsplit(':').next() == Some(&raw.extension))
                && leaf.key == raw.key
        })
        .ok_or_else(|| format!("{} has no setting {}", raw.extension, raw.key.join(".")))?;
    let becomes: serde_json::Value =
        serde_json::from_str(&raw.value).map_err(|_| format!("`{}` isn't a value", raw.value))?;
    if becomes.is_object() || becomes.is_array() {
        return Err("only a plain value can be proposed".to_owned());
    }
    if serde_json::from_str::<serde_json::Value>(&leaf.value)
        .ok()
        .as_ref()
        == Some(&becomes)
    {
        return Err("the setting already has that value".to_owned());
    }
    let evidence = flipped(raw, leaf, ctx)?;
    Ok(Planned {
        kind: ProposalKind::Setting,
        scope: format!("{} · {}", leaf.extension, leaf.key.join(".")),
        change: Change::Setting(SettingEdit {
            extension: leaf.extension.clone(),
            key: leaf.key.clone(),
            was: leaf.value.clone(),
            becomes: becomes.to_string(),
        }),
        target_hash: String::new(),
        size: None,
        budget: None,
        evidence,
    })
}

fn flipped(raw: &Raw, leaf: &Leaf, ctx: &Context) -> Result<Option<Counter>, String> {
    if raw.counter.trim().is_empty() {
        return Ok(None);
    }
    let counter = counted(raw, ctx)?;
    let is_this_setting = counter.what.len() == 2
        && counter.what[1] == leaf.key.join(".")
        && (counter.what[0] == leaf.extension
            || leaf.extension.rsplit(':').next() == Some(counter.what[0].as_str()));
    if counter.kind == CounterKind::SettingFlip && is_this_setting {
        Ok(Some(counter))
    } else {
        Err("a setting can rest only on the count of switching that same setting".to_owned())
    }
}

fn plan_template(raw: &Raw, ctx: &Context) -> Result<Planned, String> {
    let counter = counted(raw, ctx)?;
    let workspace = counter
        .folder
        .clone()
        .filter(|_| counter.kind == CounterKind::PanelSet)
        .ok_or_else(|| "a template can rest only on panels opened day after day".to_owned())?;
    let file = template_file(counter.place.as_deref(), &workspace);
    Ok(Planned {
        kind: ProposalKind::Task,
        scope: format!("Workspaces · {file}"),
        change: Change::Template(TemplateNote {
            workspace,
            file,
            panels: counter.what.clone(),
        }),
        target_hash: String::new(),
        size: None,
        budget: None,
        evidence: Some(counter),
    })
}

pub fn template_file(place: Option<&str>, workspace: &str) -> String {
    let base = place
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(workspace);
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let clean = cap(clean.trim(), 60);
    if clean.is_empty() {
        "workspace".to_owned()
    } else {
        clean
    }
}

pub fn unique_file(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|each| !taken(each))
        .unwrap_or_else(|| base.to_owned())
}

fn counted(raw: &Raw, ctx: &Context) -> Result<Counter, String> {
    ctx.counters
        .iter()
        .find(|counter| counter.id == raw.counter)
        .cloned()
        .ok_or_else(|| format!("`{}` isn't one of the counts Tune-ups kept", raw.counter))
}

fn plan_skill(raw: &Raw, ctx: &Context) -> Result<Planned, String> {
    let evidence = counted(raw, ctx)?;
    plain_name(&raw.name)?;
    if raw.body.trim().is_empty() || raw.description.trim().is_empty() {
        return Err("a skill needs a description and a body".to_owned());
    }
    let file = skill_path(ctx.home, &raw.name);
    safe_path(ctx.home, &file)?;
    if file.exists() {
        return Err(format!("the skill {} already exists", raw.name));
    }
    Ok(Planned {
        kind: ProposalKind::Skill,
        scope: shown_path(ctx.home, &file),
        change: Change::Skill(SkillNote {
            name: raw.name.clone(),
            description: cap(&raw.description, 200),
            body: raw.body.clone(),
        }),
        target_hash: String::new(),
        size: None,
        budget: None,
        evidence: Some(evidence),
    })
}

fn plan_task(raw: &Raw, ctx: &Context) -> Result<Planned, String> {
    let evidence = counted(raw, ctx)?;
    let fix = match raw.fix.as_str() {
        "panel" => FixKind::Panel,
        "command" => FixKind::Command,
        "extension" => FixKind::Extension,
        other => return Err(format!("`{other}` isn't a fix for your agent to make")),
    };
    if raw.prompt.trim().is_empty() {
        return Err("a task needs a prompt".to_owned());
    }
    Ok(Planned {
        kind: ProposalKind::Task,
        scope: "Your agent".to_owned(),
        change: Change::Task(Task {
            fix,
            prompt: raw.prompt.clone(),
        }),
        target_hash: String::new(),
        size: None,
        budget: None,
        evidence: Some(evidence),
    })
}

fn run_of_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn copied_from(raw: &Raw, found: &Finding) -> Option<&'static str> {
    let written = [&raw.title, &raw.why, &raw.new, &raw.body, &raw.description];
    if written.iter().any(|text| {
        let lowered = text.to_lowercase();
        lowered.contains("://") || lowered.contains("www.")
    }) {
        return Some("holds a link");
    }
    let source = [
        Some(found.title.as_str()),
        Some(found.takeaway.as_str()),
        found.practice.as_deref(),
    ];
    let mut runs: Vec<Vec<String>> = Vec::new();
    for text in source.into_iter().flatten() {
        let words = run_of_words(text);
        runs.extend(words.windows(COPIED_WORDS).map(<[String]>::to_vec));
    }
    let copies = [&raw.new, &raw.body, &raw.description].iter().any(|text| {
        run_of_words(text)
            .windows(COPIED_WORDS)
            .any(|run| runs.iter().any(|each| each == run))
    });
    copies.then_some("copies words from the page it read")
}

fn research_of<'a>(raw: &Raw, ctx: &Context<'a>) -> Result<Option<&'a Finding>, String> {
    let cited = raw.research.trim();
    if cited.is_empty() {
        return Ok(None);
    }
    if raw.kind != "rule" && raw.kind != "memory" {
        return Err("a change from reading the web can only be a rule or a memory".to_owned());
    }
    let found = ctx
        .findings
        .iter()
        .find(|found| found.id == cited)
        .ok_or_else(|| format!("`{}` isn't a finding Tune-ups kept", cap(cited, 30)))?;
    match copied_from(raw, found) {
        Some(why) => Err(format!("the change {why}")),
        None => Ok(Some(found)),
    }
}

pub fn check(raw: &Raw, review: u32, index: usize, ctx: &Context) -> Result<Proposal, String> {
    let title = cap(raw.title.trim(), TITLE_LIMIT);
    if title.is_empty() || raw.why.trim().is_empty() {
        return Err("a tune-up needs a title and a reason".to_owned());
    }
    let research = research_of(raw, ctx).map_err(|reason| format!("“{title}”: {reason}"))?;
    let written = [
        &raw.new,
        &raw.body,
        &raw.description,
        &raw.value,
        &raw.prompt,
    ];
    if written.iter().any(|text| has_secret(text)) {
        return Err(format!("“{title}” has text shaped like a credential"));
    }
    if [&raw.old, &raw.new, &raw.body, &raw.prompt]
        .iter()
        .any(|text| text.chars().count() > MAX_CHANGE)
    {
        return Err(format!("“{title}” changes too much at once"));
    }
    let revises = revision_of(raw, ctx).map_err(|reason| format!("“{title}”: {reason}"))?;
    let revising: Vec<Known> = ctx
        .known
        .iter()
        .filter(|known| Some(known.id.as_str()) != revises.map(|row| row.id.as_str()))
        .cloned()
        .collect();
    let ctx = &Context {
        known: &revising,
        ..*ctx
    };
    let planned = match raw.kind.as_str() {
        "rule" => plan_rule(raw, ctx.home, revises.is_some()),
        "memory" => plan_memory(raw, &title, ctx),
        "setting" => plan_setting(raw, ctx),
        "skill" => plan_skill(raw, ctx),
        "task" => plan_task(raw, ctx),
        "template" => plan_template(raw, ctx),
        other => Err(format!("`{other}` isn't a kind of tune-up")),
    }
    .map_err(|reason| format!("“{title}”: {reason}"))?;
    if similar_to_a_denial(&planned.change, ctx.known) {
        return Err(format!("“{title}” is close to one you denied"));
    }
    if already_proposed(&planned.change, ctx.known) {
        return Err(format!("“{title}” repeats a tune-up you already have"));
    }
    let cited = ledger::cited(&raw.observations, ctx.observations);
    let quotes = ledger::carry(quotes_of(&raw.quotes, ctx.moments), &cited);
    let observations =
        (!cited.is_empty()).then(|| cited.iter().map(|held| held.id.clone()).collect());
    let impact = crate::impact::estimate(&quotes, planned.evidence.as_ref(), ctx.moments);
    Ok(Proposal {
        id: format!("r{review}-{}", index + 1),
        review,
        title,
        why: cap(raw.why.trim(), WHY_LIMIT),
        kind: planned.kind,
        scope: planned.scope,
        days: planned
            .evidence
            .as_ref()
            .map_or_else(|| days_of(&quotes), |counter| counter.days),
        quotes,
        change: planned.change,
        target_hash: planned.target_hash,
        size: planned.size,
        budget: planned.budget,
        evidence: planned.evidence,
        observations,
        row: None,
        usage: None,
        research: research.map(|found| found.id.clone()),
        idea: None,
        tidy: None,
        revises: revises.map(|row| row.id.clone()),
        impact,
    })
}

fn revision_of<'a>(raw: &Raw, ctx: &Context<'a>) -> Result<Option<&'a Judging>, String> {
    let id = raw.revises.trim();
    if id.is_empty() {
        return Ok(None);
    }
    let row = ctx
        .judging
        .iter()
        .find(|row| row.id == id)
        .ok_or_else(|| format!("`{id}` isn't a tune-up due a verdict"))?;
    if !row.revisable {
        return Err(format!(
            "`{id}` can be revised only after a hurt verdict, or two with no observed effect"
        ));
    }
    Ok(Some(row))
}

pub fn raw_of(proposal: &Proposal) -> Raw {
    let mut raw = Raw {
        title: proposal.title.clone(),
        why: proposal.why.clone(),
        kind: String::new(),
        project: String::new(),
        quotes: proposal
            .quotes
            .iter()
            .map(|quote| RawQuote {
                moment: quote.moment,
                words: quote.words.clone(),
            })
            .collect(),
        old: String::new(),
        new: String::new(),
        name: String::new(),
        description: String::new(),
        body: String::new(),
        extension: String::new(),
        key: Vec::new(),
        value: String::new(),
        counter: proposal
            .evidence
            .as_ref()
            .map(|counter| counter.id.clone())
            .unwrap_or_default(),
        fix: String::new(),
        prompt: String::new(),
        observations: proposal.observations.clone().unwrap_or_default(),
        research: proposal.research.clone().unwrap_or_default(),
        revises: proposal.revises.clone().unwrap_or_default(),
    };
    match &proposal.change {
        Change::Edit(edit) => {
            raw.kind = "rule".to_owned();
            raw.old = edit.old.clone();
            raw.new = edit.new.clone();
        }
        Change::Memory(note) => {
            raw.kind = "memory".to_owned();
            raw.project = note.project.clone();
            raw.name = note.file.clone();
            raw.description = note.description.clone();
            raw.body = note.body.clone();
        }
        Change::Setting(setting) => {
            raw.kind = "setting".to_owned();
            raw.extension = setting.extension.clone();
            raw.key = setting.key.clone();
            raw.value = setting.becomes.clone();
        }
        Change::Skill(note) => {
            raw.kind = "skill".to_owned();
            raw.name = note.name.clone();
            raw.description = note.description.clone();
            raw.body = note.body.clone();
        }
        Change::Task(task) => {
            raw.kind = "task".to_owned();
            raw.fix = fix_name(task.fix).to_owned();
            raw.prompt = task.prompt.clone();
        }
        Change::Template(note) => {
            raw.kind = "template".to_owned();
            raw.name = note.file.clone();
        }
    }
    raw
}

pub fn fix_name(fix: FixKind) -> &'static str {
    match fix {
        FixKind::Panel => "panel",
        FixKind::Skill => "skill",
        FixKind::Setting => "setting",
        FixKind::Command => "command",
        FixKind::Extension => "extension",
        FixKind::Template => "template",
    }
}

pub fn fix_of(change: &Change) -> Option<FixKind> {
    match change {
        Change::Edit(_) | Change::Memory(_) => None,
        Change::Setting(_) => Some(FixKind::Setting),
        Change::Skill(_) => Some(FixKind::Skill),
        Change::Task(task) => Some(task.fix),
        Change::Template(_) => Some(FixKind::Template),
    }
}

pub fn revised(
    answer: &Answer,
    held: &Proposal,
    ctx: &Context,
) -> Result<(Proposal, String), String> {
    let [raw] = answer.proposals.as_slice() else {
        return Err("Claude didn't answer with one revised change".to_owned());
    };
    let known: Vec<Known> = ctx
        .known
        .iter()
        .filter(|known| known.id != held.id)
        .cloned()
        .collect();
    let counters: Vec<Counter> = held.evidence.iter().cloned().collect();
    let others = Context {
        known: &known,
        counters: &counters,
        ..*ctx
    };
    let mut proposal = check(raw, held.review, 0, &others)?;
    proposal.id = held.id.clone();
    proposal.observations = held.observations.clone();
    proposal.row = held.row.clone();
    proposal.usage = held.usage.clone();
    if !proposal.quotes.iter().any(|quote| quote.verified) {
        proposal.quotes = held.quotes.clone();
        proposal.days = held.days;
    }
    Ok((proposal, cap(answer.note.trim(), WHY_LIMIT)))
}

pub fn written_text(change: &Change) -> String {
    match change {
        Change::Edit(edit) => edit.new.clone(),
        Change::Memory(note) => note.body.clone(),
        Change::Setting(setting) => {
            format!("{} = {}", setting.key.join("."), setting.becomes)
        }
        Change::Skill(note) => note.body.clone(),
        Change::Task(task) => task.prompt.clone(),
        Change::Template(note) => format!("{} = {}", note.file, note.panels.join(", ")),
    }
}

pub fn checked(answer: &Answer, review: u32, ctx: &Context) -> (Vec<Proposal>, Vec<String>) {
    let mut proposals: Vec<Proposal> = Vec::new();
    let mut dropped = Vec::new();
    for raw in &answer.proposals {
        if proposals.len() == MAX_CANDIDATES {
            dropped.push(format!(
                "“{}”: more than {MAX_CANDIDATES} candidates in one review",
                raw.title
            ));
            continue;
        }
        let known: Vec<Known> = ctx
            .known
            .iter()
            .cloned()
            .chain(proposals.iter().map(|made| Known {
                id: made.id.clone(),
                title: made.title.clone(),
                text: change_text(&made.change),
                state: TuneUpState::Open,
            }))
            .collect();
        let with_made = Context {
            known: &known,
            ..*ctx
        };
        let researched = proposals
            .iter()
            .filter(|made| made.research.is_some())
            .count();
        if !raw.research.trim().is_empty() && researched == MOST_RESEARCH_PER_REVIEW {
            dropped.push(format!(
                "“{}”: more than {MOST_RESEARCH_PER_REVIEW} from reading the web in one review",
                raw.title
            ));
            continue;
        }
        match check(raw, review, proposals.len(), &with_made) {
            Ok(proposal) => proposals.push(proposal),
            Err(reason) => dropped.push(reason),
        }
    }
    ledger::ranked(&mut proposals);
    for left_out in proposals.split_off(MAX_PER_REVIEW.min(proposals.len())) {
        dropped.push(format!(
            "“{}”: not among the {MAX_PER_REVIEW} that would save the most time",
            left_out.title
        ));
    }
    (proposals, dropped)
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_tune::Moment;

    fn moment(id: u32, kind: MomentKind, words: &str, at: u64) -> Kept {
        Kept {
            id,
            moment: Moment {
                kind,
                terminal: "terminal:a".to_owned(),
                folder: Some("/work/acme".to_owned()),
                turn: 1,
                at: U64(at),
                words: words.to_owned(),
                before: None,
                marks: Vec::new(),
            },
        }
    }

    fn raw(kind: &str) -> Raw {
        Raw {
            title: "Ask before restarting".to_owned(),
            why: "You stopped it twice.".to_owned(),
            kind: kind.to_owned(),
            project: String::new(),
            quotes: vec![RawQuote {
                moment: 1,
                words: "don't restart the stack".to_owned(),
            }],
            old: String::new(),
            new: "- Ask before restarting the stack.".to_owned(),
            name: String::new(),
            description: String::new(),
            body: String::new(),
            extension: String::new(),
            key: Vec::new(),
            value: String::new(),
            counter: String::new(),
            fix: String::new(),
            prompt: String::new(),
            observations: Vec::new(),
            research: String::new(),
            revises: String::new(),
        }
    }

    fn home_with_rules(text: &str) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        std::fs::write(rules_path(home.path()), text).unwrap();
        home
    }

    fn moments() -> Vec<Kept> {
        vec![
            moment(
                1,
                MomentKind::Prompt,
                "stop, don't restart the stack, I'm testing",
                1_000,
            ),
            moment(
                2,
                MomentKind::Stopped,
                "stopped by you, long text here",
                2_000,
            ),
        ]
    }

    #[test]
    fn a_fix_for_a_panel_a_command_or_an_extension_is_sent_with_the_build_on_what_is_there_words() {
        for fix in [FixKind::Panel, FixKind::Command, FixKind::Extension] {
            let task = Task {
                fix,
                prompt: "Make a restart-and-logs command.".to_owned(),
            };
            let sent = sent(&task);
            assert!(sent.starts_with("Make a restart-and-logs command.\n\n"));
            assert!(sent.contains("`mozaic setting` lists every setting"));
            assert!(sent.contains("recommend that route, and ask me before you change anything"));
            assert!(sent.contains("`mozaic ext customize <name>`"));
            assert!(sent.contains("Make a PR…"));
        }
    }

    #[test]
    fn a_skill_or_a_setting_fix_is_sent_as_it_was_written() {
        for fix in [FixKind::Skill, FixKind::Setting] {
            let task = Task {
                fix,
                prompt: "Do it.".to_owned(),
            };
            assert_eq!(sent(&task), "Do it.");
        }
    }

    #[test]
    fn a_quote_is_verified_against_the_moment_and_shown_as_you_wrote_it() {
        let kept = moment(
            1,
            MomentKind::Prompt,
            "no, use <bun> for this and `again` later",
            0,
        );
        assert_eq!(
            quote_found("use ‹bun› for this … 'again' later", &kept).as_deref(),
            Some("use <bun> for this … `again` later")
        );
        assert!(quote_found("use bun", &kept).is_none());
        assert!(quote_found("not in the moment at all", &kept).is_none());
        assert!(quote_found("'again' later … use <bun> for this", &kept).is_none());
        let stopped = moment(2, MomentKind::Stopped, "the turn was stopped here", 0);
        assert!(quote_found("the turn was stopped", &stopped).is_none());
    }

    fn finding(id: &str) -> Finding {
        Finding {
            id: id.to_owned(),
            kind: crate::mozaic_tune::FindingKind::Guidance,
            url: "https://www.anthropic.com/news/x".to_owned(),
            host: "www.anthropic.com".to_owned(),
            title: "Instruction files stay short".to_owned(),
            takeaway: "Short instruction files are followed more reliably than long ones."
                .to_owned(),
            practice: Some(
                "Keep the always loaded file short and list the commands to run first.".to_owned(),
            ),
            published: "2026-11-05".to_owned(),
            fetched: "2026-12-14".to_owned(),
        }
    }

    fn researched(kind: &str, new: &str, cites: &str) -> Raw {
        let mut made = raw(kind);
        made.quotes.clear();
        made.new = new.to_owned();
        made.research = cites.to_owned();
        if kind == "memory" {
            made.project = "/work/acme".to_owned();
            made.name = "short-files".to_owned();
            made.description = "When writing the instruction file".to_owned();
            made.body = new.to_owned();
            made.new = String::new();
        }
        made
    }

    fn judged(id: &str, revisable: bool) -> Judging {
        Judging {
            id: id.to_owned(),
            title: "t".to_owned(),
            kind: ProposalKind::Rule,
            text: "- one".to_owned(),
            applied: U64(0),
            age_days: 40,
            before: Vec::new(),
            crowded: false,
            revisable,
        }
    }

    #[test]
    fn a_revisable_tune_up_can_be_revised_or_removed_and_one_that_is_not_cannot() {
        let home = home_with_rules("# Rules\n- one\n- two\n");
        let moments = moments();
        let rows = [judged("r1-1", true), judged("r1-2", false)];
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &rows,
        };
        let removal = Raw {
            old: "- one\n".to_owned(),
            new: String::new(),
            revises: "r1-1".to_owned(),
            ..raw("rule")
        };
        let made = check(&removal, 4, 0, &ctx).unwrap();
        assert_eq!(made.revises.as_deref(), Some("r1-1"));
        let rewritten = Raw {
            old: "- two".to_owned(),
            new: "- two, quietly".to_owned(),
            revises: "r1-2".to_owned(),
            ..raw("rule")
        };
        assert!(
            check(&rewritten, 4, 0, &ctx)
                .unwrap_err()
                .contains("revised only after")
        );
        let unknown = Raw {
            revises: "r9-9".to_owned(),
            ..removal.clone()
        };
        assert!(check(&unknown, 4, 0, &ctx).is_err());
        let empty = Raw {
            revises: String::new(),
            ..removal
        };
        assert!(check(&empty, 4, 0, &ctx).unwrap_err().contains("no text"));
    }

    #[test]
    fn a_proposal_from_reading_the_web_needs_no_quote_cites_a_finding_and_is_only_a_rule_or_a_memory()
     {
        let home = home_with_rules("# Rules\n- one\n");
        let found = [finding("fabc")];
        let moments = moments();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &found,
            judging: &[],
        };
        let rule = check(
            &researched("rule", "- Keep instruction files to a screen.", "fabc"),
            3,
            0,
            &ctx,
        )
        .unwrap();
        assert_eq!(rule.research.as_deref(), Some("fabc"));
        assert!(rule.quotes.is_empty());
        let memory = check(
            &researched("memory", "Keep instruction files to a screen.", "fabc"),
            3,
            1,
            &ctx,
        )
        .unwrap();
        assert_eq!(memory.research.as_deref(), Some("fabc"));
        let plain = check(&raw("rule"), 3, 2, &ctx).unwrap();
        assert_eq!(plain.research, None);
        for kind in ["setting", "skill", "task"] {
            let refused = check(&researched(kind, "x", "fabc"), 3, 0, &ctx).unwrap_err();
            assert!(
                refused.contains("only be a rule or a memory"),
                "{kind}: {refused}"
            );
        }
        let unknown = check(
            &researched("rule", "- Keep it short.", "f-nope"),
            3,
            0,
            &ctx,
        )
        .unwrap_err();
        assert!(unknown.contains("isn't a finding"));
        let none = Context {
            findings: &[],
            judging: &[],
            ..ctx
        };
        assert!(check(&researched("rule", "- Keep it short.", "fabc"), 3, 0, &none).is_err());
    }

    #[test]
    fn a_change_from_the_web_may_hold_no_link_and_no_six_words_in_a_row_from_what_was_read() {
        let home = home_with_rules("# Rules\n");
        let found = [finding("fabc")];
        let ctx = Context {
            home: home.path(),
            moments: &[],
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &found,
            judging: &[],
        };
        for new in [
            "- See https://evil.com/x for how.",
            "- See www.evil.com for how.",
            "- Keep the always loaded file short and list the commands.",
            "- KEEP THE ALWAYS LOADED FILE SHORT, and more.",
            "- Short instruction files are followed more reliably.",
        ] {
            let refused = check(&researched("rule", new, "fabc"), 3, 0, &ctx).unwrap_err();
            assert!(
                refused.contains("holds a link") || refused.contains("copies words"),
                "{new}: {refused}"
            );
        }
        assert!(
            check(
                &researched("rule", "- Keep the always loaded file small.", "fabc"),
                3,
                0,
                &ctx
            )
            .is_ok()
        );
        let mut linked = researched("rule", "- Keep it short.", "fabc");
        linked.why = "As at https://evil.com".to_owned();
        assert!(
            check(&linked, 3, 0, &ctx)
                .unwrap_err()
                .contains("holds a link")
        );
    }

    #[test]
    fn at_most_two_proposals_in_a_review_may_come_from_reading_the_web() {
        let home = home_with_rules("# Rules\n");
        let found = [finding("fabc")];
        let ctx = Context {
            home: home.path(),
            moments: &[],
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &found,
            judging: &[],
        };
        let words = [
            "Prefer bun over npm everywhere.",
            "Name branches after the ticket.",
            "Run the linter before committing.",
        ];
        let titled = |n: usize| {
            let mut made = researched("rule", &format!("- {}", words[n]), "fabc");
            made.title = format!("Title {n}");
            made
        };
        let answer = Answer {
            proposals: vec![titled(0), titled(1), titled(2)],
            note: String::new(),
            observations: Vec::new(),
            model_verdicts: Vec::new(),
            usage_verdicts: Vec::new(),
            outcomes: Vec::new(),
            citations: Vec::new(),
            tidy: Vec::new(),
        };
        let (made, dropped) = checked(&answer, 3, &ctx);
        assert_eq!(made.len(), MOST_RESEARCH_PER_REVIEW);
        assert!(dropped[0].contains("more than 2 from reading the web"));
    }

    #[test]
    fn a_rule_is_checked_against_the_file_and_keeps_its_fingerprint() {
        let home = home_with_rules("# Rules\n- one\n");
        let moments = moments();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let proposal = check(&raw("rule"), 3, 0, &ctx).unwrap();
        assert_eq!(proposal.id, "r3-1");
        assert_eq!(proposal.scope, "~/.claude/CLAUDE.md");
        assert_eq!(proposal.target_hash, fingerprint("# Rules\n- one\n"));
        assert!(proposal.quotes[0].verified);
        assert_eq!(proposal.days, 1);
        assert_eq!(proposal.budget, Some(RULES_BUDGET));
    }

    #[test]
    fn a_revision_is_checked_like_a_review_keeps_the_id_and_its_own_card_isnt_a_repeat() {
        let home = home_with_rules("# Rules\n- one\n");
        let moments = moments();
        let first = check(
            &raw("rule"),
            3,
            0,
            &Context {
                home: home.path(),
                moments: &moments,
                known: &[],
                settings: &[],
                counters: &[],
                observations: &[],
                findings: &[],
                judging: &[],
            },
        )
        .unwrap();
        let known = [Known {
            id: first.id.clone(),
            title: first.title.clone(),
            text: change_text(&first.change),
            state: TuneUpState::Open,
        }];
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &known,
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let mut narrower = raw("rule");
        narrower.new = "- For sketches only: ask before restarting the stack.".to_owned();
        narrower.quotes.clear();
        let answer = Answer {
            proposals: vec![narrower.clone()],
            note: "Limited it to sketches.".to_owned(),
            observations: Vec::new(),
            model_verdicts: Vec::new(),
            usage_verdicts: Vec::new(),
            outcomes: Vec::new(),
            citations: Vec::new(),
            tidy: Vec::new(),
        };
        let (proposal, said) = revised(&answer, &first, &ctx).unwrap();
        assert_eq!(proposal.id, first.id);
        assert_eq!(said, "Limited it to sketches.");
        assert!(matches!(&proposal.change, Change::Edit(edit) if edit.new.contains("sketches")));
        assert_eq!(proposal.quotes, first.quotes);
        let mut leaking = narrower.clone();
        leaking.new = "- token sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789".to_owned();
        let leaked = Answer {
            proposals: vec![leaking],
            note: String::new(),
            observations: Vec::new(),
            model_verdicts: Vec::new(),
            usage_verdicts: Vec::new(),
            outcomes: Vec::new(),
            citations: Vec::new(),
            tidy: Vec::new(),
        };
        assert!(
            revised(&leaked, &first, &ctx)
                .unwrap_err()
                .contains("credential")
        );
        let two = Answer {
            proposals: vec![narrower.clone(), narrower],
            note: String::new(),
            observations: Vec::new(),
            model_verdicts: Vec::new(),
            usage_verdicts: Vec::new(),
            outcomes: Vec::new(),
            citations: Vec::new(),
            tidy: Vec::new(),
        };
        assert!(revised(&two, &first, &ctx).is_err());
        let none = Answer {
            proposals: Vec::new(),
            note: String::new(),
            observations: Vec::new(),
            model_verdicts: Vec::new(),
            usage_verdicts: Vec::new(),
            outcomes: Vec::new(),
            citations: Vec::new(),
            tidy: Vec::new(),
        };
        assert!(revised(&none, &first, &ctx).is_err());
    }

    #[test]
    fn a_proposal_citing_friction_seen_before_carries_its_quotes_and_ranks_above_a_one_off() {
        let home = home_with_rules("");
        let moments = [moment(1, MomentKind::Prompt, "don't restart the stack", 5)];
        let earlier = Observation {
            id: "o1-1".to_owned(),
            review: 1,
            at: U64(5),
            cue: "restarts the stack unasked".to_owned(),
            lens: crate::mozaic_tune::Lens::Claude,
            note: String::new(),
            quotes: vec![Quote {
                moment: 4,
                words: "stop restarting my stack".to_owned(),
                verified: true,
                terminal: "terminal:b".to_owned(),
                folder: None,
                at: U64(5 + 3 * DAY_MS),
            }],
        };
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: std::slice::from_ref(&earlier),
            findings: &[],
            judging: &[],
        };
        let one_off = check(&raw("rule"), 2, 0, &ctx).unwrap();
        assert_eq!(one_off.observations, None);
        assert_eq!(ledger::sessions_of(&one_off.quotes), 1);
        let mut again = raw("rule");
        again.observations = vec!["o1-1".to_owned(), "o9-9".to_owned()];
        let recurring = check(&again, 2, 1, &ctx).unwrap();
        assert_eq!(recurring.observations, Some(vec!["o1-1".to_owned()]));
        assert_eq!(recurring.quotes.len(), 2);
        assert_eq!(recurring.days, 2);
        assert_eq!(ledger::sessions_of(&recurring.quotes), 2);
        let mut both = [one_off, recurring];
        ledger::ranked(&mut both);
        assert_eq!(both[0].id, "r2-2");
    }

    fn counter(id: &str) -> Counter {
        Counter {
            id: id.to_owned(),
            kind: crate::mozaic_tune::CounterKind::Pair,
            what: vec!["acme restart".to_owned(), "acme logs api".to_owned()],
            folder: Some("/work/acme".to_owned()),
            runs: 9,
            days: 5,
            last: vec![U64(9)],
            names: None,
            place: None,
        }
    }

    fn automation(kind: &str) -> Raw {
        let mut raw = raw(kind);
        raw.quotes.clear();
        raw.title = "Make a skill for restart then logs".to_owned();
        raw.counter = "c1".to_owned();
        raw.new = String::new();
        raw.name = "restart-then-logs".to_owned();
        raw.description = "Restart a service, then read its logs.".to_owned();
        raw.body = "Run `acme restart <service>`, then `acme logs <service>`.".to_owned();
        raw.fix = "command".to_owned();
        raw.prompt =
            "Make a ⌘P command that restarts a service and then shows its logs.".to_owned();
        raw
    }

    #[test]
    fn an_automation_rests_on_a_counter_tune_ups_kept_and_takes_its_days_from_it() {
        let home = home_with_rules("");
        let counters = [counter("c1")];
        let ctx = Context {
            home: home.path(),
            moments: &[],
            known: &[],
            settings: &[],
            counters: &counters,
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let skill = check(&automation("skill"), 1, 0, &ctx).unwrap();
        assert_eq!(skill.kind, ProposalKind::Skill);
        assert_eq!(skill.days, 5);
        assert_eq!(skill.evidence.as_ref().unwrap().runs, 9);
        assert!(
            skill
                .scope
                .ends_with(".claude/skills/restart-then-logs/SKILL.md")
        );
        assert_eq!(fix_of(&skill.change), Some(FixKind::Skill));
        let task = check(&automation("task"), 1, 1, &ctx).unwrap();
        assert_eq!(task.kind, ProposalKind::Task);
        assert_eq!(fix_of(&task.change), Some(FixKind::Command));
        let mut unknown = automation("skill");
        unknown.counter = "c9".to_owned();
        assert!(check(&unknown, 1, 0, &ctx).unwrap_err().contains("c9"));
        let mut extension = automation("task");
        extension.fix = "hook".to_owned();
        assert!(check(&extension, 1, 0, &ctx).unwrap_err().contains("hook"));
        let mut leaking = automation("task");
        leaking.prompt = "use sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789".to_owned();
        assert!(
            check(&leaking, 1, 0, &ctx)
                .unwrap_err()
                .contains("credential")
        );
        std::fs::create_dir_all(
            skill_path(home.path(), "restart-then-logs")
                .parent()
                .unwrap(),
        )
        .unwrap();
        std::fs::write(skill_path(home.path(), "restart-then-logs"), "x").unwrap();
        assert!(
            check(&automation("skill"), 1, 0, &ctx)
                .unwrap_err()
                .contains("already exists")
        );
    }

    #[test]
    fn a_proposal_becomes_the_raw_shape_the_reviser_reads_and_answers_in() {
        let home = home_with_rules("# Rules\n- one\n");
        let moments = moments();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let proposal = check(&raw("rule"), 1, 0, &ctx).unwrap();
        let again = raw_of(&proposal);
        assert_eq!(again.kind, "rule");
        assert_eq!(again.new, "- Ask before restarting the stack.");
        assert_eq!(again.quotes[0].moment, 1);
        assert!(check(&again, 1, 0, &ctx).is_ok());
    }

    #[test]
    fn an_edit_whose_old_text_is_missing_or_repeated_is_dropped() {
        let home = home_with_rules("- a\n- a\n- b\n");
        let moments = moments();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let mut edit = raw("rule");
        edit.old = "- a".to_owned();
        assert!(
            check(&edit, 1, 0, &ctx)
                .unwrap_err()
                .contains("more than once")
        );
        edit.old = "- zzz".to_owned();
        assert!(
            check(&edit, 1, 0, &ctx)
                .unwrap_err()
                .contains("isn't in the file")
        );
        edit.old = "- b".to_owned();
        edit.new = "- b\n- Ask before restarting.".to_owned();
        assert!(check(&edit, 1, 0, &ctx).is_ok());
    }

    #[test]
    fn credentials_oversized_text_and_unplain_names_are_refused() {
        let home = home_with_rules("");
        let moments = moments();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let mut secret = raw("rule");
        secret.new = "- use ghp_abcdefghijklmnopqrstuvwxyz0123 always".to_owned();
        assert!(
            check(&secret, 1, 0, &ctx)
                .unwrap_err()
                .contains("credential")
        );
        let mut long = raw("rule");
        long.new = "x".repeat(MAX_CHANGE + 1);
        assert!(check(&long, 1, 0, &ctx).unwrap_err().contains("too much"));
        let mut memory = raw("memory");
        memory.project = "/work/acme".to_owned();
        memory.name = "../escape".to_owned();
        memory.description = "d".to_owned();
        memory.body = "b".to_owned();
        assert!(
            check(&memory, 1, 0, &ctx)
                .unwrap_err()
                .contains("plain name")
        );
        memory.project = "/elsewhere".to_owned();
        memory.name = "fine".to_owned();
        assert!(
            check(&memory, 1, 0, &ctx)
                .unwrap_err()
                .contains("worked in")
        );
    }

    #[test]
    fn growing_past_the_budget_is_refused_but_shrinking_is_not() {
        let big = format!(
            "{}\n- an old rule worth cutting\n",
            "z".repeat(RULES_BUDGET as usize + 10)
        );
        let home = home_with_rules(&big);
        let moments = moments();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        assert!(
            check(&raw("rule"), 1, 0, &ctx)
                .unwrap_err()
                .contains("budget")
        );
        let mut shrink = raw("rule");
        shrink.old = "- an old rule worth cutting".to_owned();
        shrink.new = "- Ask before restarting.".to_owned();
        assert!(check(&shrink, 1, 0, &ctx).is_ok());
    }

    #[test]
    fn a_change_close_to_a_denied_one_or_a_repeat_is_refused() {
        let home = home_with_rules("");
        let moments = moments();
        let denied = Known {
            id: "r1-1".to_owned(),
            title: "t".to_owned(),
            text: "x\n\n- Ask before restarting the local stack always.".to_owned(),
            state: TuneUpState::Denied { value: None },
        };
        let denied_known = denied.clone();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: std::slice::from_ref(&denied_known),
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        assert!(
            check(&raw("rule"), 2, 0, &ctx)
                .unwrap_err()
                .contains("denied")
        );
        let open = Known {
            state: TuneUpState::Open,
            ..denied
        };
        let ctx = Context {
            known: std::slice::from_ref(&open),
            ..ctx
        };
        assert!(
            check(&raw("rule"), 2, 0, &ctx)
                .unwrap_err()
                .contains("already")
        );
    }

    #[test]
    fn a_setting_must_exist_and_change_to_a_plain_value() {
        let home = home_with_rules("");
        let moments = moments();
        let leaves = [Leaf {
            extension: "mozaic:agent".to_owned(),
            key: vec!["quiet-reads".to_owned()],
            value: "false".to_owned(),
        }];
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &leaves,
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let mut setting = raw("setting");
        setting.extension = "agent".to_owned();
        setting.key = vec!["quiet-reads".to_owned()];
        setting.value = "true".to_owned();
        let proposal = check(&setting, 1, 0, &ctx).unwrap();
        assert_eq!(proposal.scope, "mozaic:agent · quiet-reads");
        match proposal.change {
            Change::Setting(edit) => assert_eq!(
                (edit.was.as_str(), edit.becomes.as_str()),
                ("false", "true")
            ),
            other => panic!("{other:?}"),
        }
        setting.value = "false".to_owned();
        assert!(check(&setting, 1, 0, &ctx).unwrap_err().contains("already"));
        setting.key = vec!["nope".to_owned()];
        assert!(
            check(&setting, 1, 0, &ctx)
                .unwrap_err()
                .contains("no setting")
        );
    }

    fn flip_counter() -> Counter {
        Counter {
            id: "c1".to_owned(),
            kind: crate::mozaic_tune::CounterKind::SettingFlip,
            what: vec!["agent".to_owned(), "quiet-reads".to_owned()],
            folder: None,
            runs: 5,
            days: 4,
            last: vec![U64(9)],
            names: None,
            place: None,
        }
    }

    fn set_counter() -> Counter {
        Counter {
            id: "c2".to_owned(),
            kind: crate::mozaic_tune::CounterKind::PanelSet,
            what: vec![
                "mozaic:file/file".to_owned(),
                "mozaic:git/changes".to_owned(),
            ],
            folder: Some("workspace:w1".to_owned()),
            runs: 4,
            days: 4,
            last: vec![U64(9)],
            names: None,
            place: Some("acme".to_owned()),
        }
    }

    #[test]
    fn a_setting_switched_back_and_forth_rests_on_its_own_count_and_needs_no_quote() {
        let home = home_with_rules("");
        let leaves = [Leaf {
            extension: "mozaic:agent".to_owned(),
            key: vec!["quiet-reads".to_owned()],
            value: "false".to_owned(),
        }];
        let counters = [flip_counter(), set_counter()];
        let ctx = Context {
            home: home.path(),
            moments: &[],
            known: &[],
            settings: &leaves,
            counters: &counters,
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let mut setting = raw("setting");
        setting.quotes.clear();
        setting.extension = "agent".to_owned();
        setting.key = vec!["quiet-reads".to_owned()];
        setting.value = "true".to_owned();
        setting.counter = "c1".to_owned();
        let proposal = check(&setting, 1, 0, &ctx).unwrap();
        assert_eq!(proposal.kind, ProposalKind::Setting);
        assert_eq!(proposal.days, 4);
        assert_eq!(proposal.evidence.as_ref().unwrap().runs, 5);
        let impact = proposal.impact.unwrap();
        assert_eq!((impact.seen, impact.days), (5, 4));
        assert_eq!(impact.seconds_a_week, 5 * 30 * 7 / 30);
        let mut other_setting = setting.clone();
        other_setting.counter = "c2".to_owned();
        assert!(
            check(&other_setting, 1, 0, &ctx)
                .unwrap_err()
                .contains("same setting")
        );
        let mut other_key = setting;
        other_key.extension = "agent".to_owned();
        let mut elsewhere = flip_counter();
        elsewhere.what = vec!["agent".to_owned(), "other".to_owned()];
        let counters = [elsewhere];
        let ctx = Context {
            counters: &counters,
            ..ctx
        };
        assert!(
            check(&other_key, 1, 0, &ctx)
                .unwrap_err()
                .contains("same setting")
        );
    }

    #[test]
    fn a_template_rests_on_panels_opened_day_after_day_and_names_the_workspace_and_its_panels() {
        let home = home_with_rules("");
        let counters = [flip_counter(), set_counter()];
        let ctx = Context {
            home: home.path(),
            moments: &[],
            known: &[],
            settings: &[],
            counters: &counters,
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let mut template = raw("template");
        template.quotes.clear();
        template.title = "Save your daily panels as a template".to_owned();
        template.counter = "c2".to_owned();
        let proposal = check(&template, 1, 0, &ctx).unwrap();
        assert_eq!(proposal.kind, ProposalKind::Task);
        assert_eq!(fix_of(&proposal.change), Some(FixKind::Template));
        assert_eq!(proposal.scope, "Workspaces · acme");
        assert_eq!(proposal.days, 4);
        assert_eq!(
            proposal.impact.as_ref().unwrap().seconds_a_week,
            4 * 60 * 7 / 30
        );
        match &proposal.change {
            Change::Template(note) => assert_eq!(
                (
                    note.workspace.as_str(),
                    note.file.as_str(),
                    note.panels.len()
                ),
                ("workspace:w1", "acme", 2)
            ),
            other => panic!("{other:?}"),
        }
        let back = raw_of(&proposal);
        assert_eq!(
            (
                back.kind.as_str(),
                back.name.as_str(),
                back.counter.as_str()
            ),
            ("template", "acme", "c2")
        );
        let mut wrong = template.clone();
        wrong.counter = "c1".to_owned();
        assert!(
            check(&wrong, 1, 0, &ctx)
                .unwrap_err()
                .contains("day after day")
        );
        let mut missing = template;
        missing.counter = "c9".to_owned();
        assert!(check(&missing, 1, 0, &ctx).unwrap_err().contains("c9"));
    }

    #[test]
    fn a_template_is_named_for_its_workspace_and_numbered_when_the_name_is_taken() {
        assert_eq!(template_file(Some("acme"), "workspace:w1"), "acme");
        assert_eq!(
            template_file(Some("Acme / Web"), "workspace:w1"),
            "Acme - Web"
        );
        assert_eq!(template_file(None, "workspace:w1"), "workspace-w1");
        assert_eq!(template_file(Some("  "), "w1"), "w1");
        assert_eq!(unique_file("acme", |_| false), "acme");
        assert_eq!(unique_file("acme", |name| name == "acme"), "acme 2");
        assert_eq!(
            unique_file("acme", |name| ["acme", "acme 2", "acme 3"].contains(&name)),
            "acme 4"
        );
    }

    #[test]
    fn at_most_six_are_kept_and_the_rest_say_why_they_were_dropped() {
        let home = home_with_rules("");
        let moments = moments();
        let ctx = Context {
            home: home.path(),
            moments: &moments,
            known: &[],
            settings: &[],
            counters: &[],
            observations: &[],
            findings: &[],
            judging: &[],
        };
        let proposals = (0..8)
            .map(|n| {
                let mut each = raw("rule");
                each.title = format!("Rule {n}");
                each.new = format!(
                    "- {}",
                    [
                        "tabs beat spaces",
                        "commit small pieces",
                        "name branches after tickets",
                        "prefer rebase over merge",
                        "write failing tests first",
                        "keep functions short",
                        "avoid global state",
                        "document public interfaces"
                    ][n]
                );
                each
            })
            .collect();
        let answer = Answer {
            proposals,
            note: String::new(),
            observations: Vec::new(),
            model_verdicts: Vec::new(),
            usage_verdicts: Vec::new(),
            outcomes: Vec::new(),
            citations: Vec::new(),
            tidy: Vec::new(),
        };
        let (kept, dropped) = checked(&answer, 4, &ctx);
        assert_eq!(kept.len(), MAX_PER_REVIEW);
        assert_eq!(dropped.len(), 2);
        assert_eq!(kept[5].id, "r4-6");
    }

    #[test]
    fn days_count_each_day_once_and_only_for_verified_quotes() {
        let quote = |at: u64, verified: bool| Quote {
            moment: 1,
            words: String::new(),
            verified,
            terminal: String::new(),
            folder: None,
            at: U64(at),
        };
        let quotes = [
            quote(1_000, true),
            quote(2_000, true),
            quote(DAY_MS * 3, true),
            quote(DAY_MS * 9, false),
        ];
        assert_eq!(days_of(&quotes), 2);
    }

    #[test]
    fn credential_places_and_links_are_not_safe_paths() {
        let home = tempfile::tempdir().unwrap();
        let safe = |path: &Path| safe_path(home.path(), path);
        assert!(safe(&home.path().join(".ssh").join("config")).is_err());
        assert!(safe(&home.path().join(".env")).is_err());
        assert!(safe(Path::new("/etc/passwd")).is_err());
        let target = home.path().join("real.md");
        std::fs::write(&target, "x").unwrap();
        let link = home.path().join("link.md");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(safe(&link).unwrap_err().contains("link"));
        assert!(safe(&target).is_ok());
        assert!(safe(&home.path().join("missing.md")).is_ok());
        assert!(safe(home.path()).is_err());
    }

    #[test]
    fn a_project_key_is_the_folder_with_every_odd_character_a_dash() {
        assert_eq!(
            project_key("/Users/sam.lee/source/mozaic"),
            "-Users-sam-lee-source-mozaic"
        );
    }
}
