#[cfg(feature = "folds")]
use std::cell::OnceCell;

#[cfg(feature = "folds")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "folds")]
use crate::checks::DAY_MS;
use crate::mozaic_tune::{Available, CommandUsed, UsageKind, UsageRow, UseCount};
#[cfg(feature = "folds")]
use crate::mozaic_tune::{
    Change, Counter, Held, Kept, ProposalKind, RuleUse, SetupRow, TuneUpState, UsageStatus,
};
use crate::words::fingerprint;
use crate::words::{element_name, kind_unit, scoped, short_unit};

pub const COUNTED_NAMES: usize = 60;
pub const CHECKED_ROWS: usize = 60;
pub const REASON_LIMIT: usize = 200;
pub const ANNOUNCED_NAMES: usize = 800;
#[cfg(feature = "folds")]
pub const KEPT_ELEMENTS: usize = 1_000;
#[cfg(feature = "folds")]
pub const KEPT_REASONS: usize = 200;
#[cfg(feature = "folds")]
const NOTED_SCRIPTS: usize = 40;
#[cfg(feature = "folds")]
const KEPT_SCRIPTS: usize = 100;
pub const SHOWN_ROWS: usize = 80;
#[cfg(feature = "folds")]
pub const WINDOW_DAYS: u64 = 30;
#[cfg(feature = "folds")]
const GONE_AFTER_MS: u64 = 7 * DAY_MS;
#[cfg(feature = "folds")]
const STALE_AFTER_MS: u64 = WINDOW_DAYS * DAY_MS;
#[cfg(feature = "folds")]
const USED_DAYS: u32 = 2;

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct RawUsage {
    pub row: String,
    pub verdict: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub quote: String,
}

pub fn kind_name(kind: UsageKind) -> &'static str {
    match kind {
        UsageKind::Extension => "extension",
        UsageKind::Tool => "tool",
        UsageKind::Skill => "skill",
        UsageKind::Panel => "panel",
        UsageKind::Command => "command",
        UsageKind::Memory => "memory",
    }
}

pub const SAVED_SCRIPTS: &str = "Saved scripts";

pub fn is_script(row: &UsageRow) -> bool {
    row.unit.as_deref() == Some(SAVED_SCRIPTS)
}

#[cfg(feature = "reactor")]
pub fn is_row_id(id: &str) -> bool {
    id.len() == 9 && id.starts_with('u') && id[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn row_id(kind: UsageKind, unit: Option<&str>, name: &str) -> String {
    let key = format!("{}|{}|{name}", kind_name(kind), unit.unwrap_or(""));
    format!("u{}", &fingerprint(&key)[..8])
}

pub fn offered_commands(ids: Vec<CommandUsed>) -> Vec<Available> {
    ids.into_iter()
        .filter_map(|each| {
            let unit = short_unit(&each.pkg);
            let name = scoped(&unit, &each.id)?;
            Some(Available {
                name,
                unit: Some(unit),
            })
        })
        .collect()
}

pub fn offered_panels(ids: Vec<CommandUsed>) -> Vec<Available> {
    ids.into_iter()
        .filter_map(|each| {
            Some(Available {
                name: element_name(&each.id)?,
                unit: Some(kind_unit(&each.pkg)),
            })
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct Tally {
    counts: Vec<UseCount>,
}

impl Tally {
    pub fn add(&mut self, kind: UsageKind, name: String, unit: Option<String>, by: Who) {
        let at = self
            .counts
            .iter()
            .position(|count| count.kind == kind && count.name == name);
        let count = match at {
            Some(at) => &mut self.counts[at],
            None if self.counts.len() >= COUNTED_NAMES => return,
            None => {
                self.counts.push(UseCount {
                    kind,
                    name,
                    unit,
                    you: 0,
                    claude: 0,
                });
                self.counts.last_mut().expect("just pushed")
            }
        };
        match by {
            Who::You => count.you = count.you.saturating_add(1),
            Who::Claude => count.claude = count.claude.saturating_add(1),
        }
    }

    pub fn take(&mut self) -> Vec<UseCount> {
        std::mem::take(&mut self.counts)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Who {
    You,
    Claude,
}

#[cfg(feature = "folds")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Element {
    kind: UsageKind,
    #[serde(default)]
    script: bool,
    name: String,
    unit: Option<String>,
    days: Vec<(u64, u32, u32)>,
    last: Option<u64>,
    since: Option<u64>,
    seen: Option<u64>,
}

#[cfg(feature = "folds")]
impl Element {
    fn new(kind: UsageKind, name: String, unit: Option<String>) -> Self {
        Self {
            kind,
            script: false,
            name,
            unit,
            days: Vec::new(),
            last: None,
            since: None,
            seen: None,
        }
    }

    fn id(&self) -> String {
        row_id(self.kind, self.shown_unit(), &self.name)
    }

    fn shown_unit(&self) -> Option<&str> {
        if self.script {
            Some(SAVED_SCRIPTS)
        } else {
            self.unit.as_deref()
        }
    }

    fn activity(&self) -> u64 {
        self.last.max(self.seen).unwrap_or(0)
    }

    fn within(&self, today: u64) -> impl Iterator<Item = &(u64, u32, u32)> {
        let from = today.saturating_sub(WINDOW_DAYS - 1);
        self.days.iter().filter(move |(day, _, _)| *day >= from)
    }
}

#[cfg(feature = "folds")]
fn lists_everything(kind: UsageKind) -> bool {
    matches!(
        kind,
        UsageKind::Extension | UsageKind::Tool | UsageKind::Panel | UsageKind::Command
    )
}

#[cfg(feature = "folds")]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    elements: Vec<Element>,
    kept: Vec<(String, String)>,
    noted: Vec<(UsageKind, u64)>,
    #[serde(default)]
    scripts: Vec<(String, bool)>,
}

#[cfg(feature = "folds")]
fn first_word(name: &str) -> &str {
    name.split('_').next().unwrap_or(name)
}

#[cfg(feature = "folds")]
fn standing(days: u32, since: Option<u64>, today: u64) -> Option<UsageStatus> {
    if days > USED_DAYS {
        return Some(UsageStatus::Used);
    }
    if days > 0 {
        return Some(UsageStatus::Rarely);
    }
    let since = since?;
    Some(if today.saturating_sub(since / DAY_MS) < WINDOW_DAYS {
        UsageStatus::New
    } else {
        UsageStatus::Unused
    })
}

#[cfg(feature = "folds")]
fn rank(status: UsageStatus) -> u8 {
    match status {
        UsageStatus::Unused => 0,
        UsageStatus::Rarely => 1,
        UsageStatus::New => 2,
        UsageStatus::Used => 3,
    }
}

#[cfg(feature = "folds")]
struct Sum {
    days: Vec<u64>,
    you: u32,
    claude: u32,
    last: Option<u64>,
}

#[cfg(feature = "folds")]
impl Sum {
    fn of<'a>(elements: impl Iterator<Item = &'a Element>, today: u64) -> Self {
        let mut sum = Self {
            days: Vec::new(),
            you: 0,
            claude: 0,
            last: None,
        };
        for element in elements {
            sum.last = sum.last.max(element.last);
            for (day, you, claude) in element.within(today) {
                sum.you = sum.you.saturating_add(*you);
                sum.claude = sum.claude.saturating_add(*claude);
                if you.saturating_add(*claude) > 0 && !sum.days.contains(day) {
                    sum.days.push(*day);
                }
            }
        }
        sum
    }

    fn days(&self) -> u32 {
        self.days.len() as u32
    }
}

#[cfg(feature = "folds")]
impl Ledger {
    fn slot(&mut self, kind: UsageKind, name: &str) -> &mut Element {
        self.slot_of(kind, false, name)
    }

    fn slot_of(&mut self, kind: UsageKind, script: bool, name: &str) -> &mut Element {
        let at = self.elements.iter().position(|element| {
            element.kind == kind && element.script == script && element.name == name
        });
        match at {
            Some(at) => &mut self.elements[at],
            None => {
                self.elements.push(Element {
                    script,
                    ..Element::new(kind, name.to_owned(), None)
                });
                self.elements.last_mut().expect("just pushed")
            }
        }
    }

    fn trim(&mut self) {
        while self.elements.len() > KEPT_ELEMENTS {
            let least = self
                .elements
                .iter()
                .enumerate()
                .min_by_key(|(_, element)| element.activity())
                .map_or(0, |(at, _)| at);
            self.elements.remove(least);
        }
    }

    pub fn count(&mut self, counts: Vec<UseCount>, ts: u64) {
        for count in counts.into_iter().take(COUNTED_NAMES) {
            self.used(count, ts);
        }
        self.trim();
    }

    pub fn used(&mut self, mut count: UseCount, ts: u64) {
        let script =
            count.kind == UsageKind::Tool && self.is_script(&count.name, count.unit.as_deref());
        if script {
            count.unit = None;
        }
        let day = ts / DAY_MS;
        let element = self.slot_of(count.kind, script, &count.name);
        if element.unit.is_none() {
            element.unit = count.unit;
        }
        element.last = element.last.max(Some(ts));
        let from = day.saturating_sub(WINDOW_DAYS - 1);
        element.days.retain(|(kept, _, _)| *kept >= from);
        let at = element.days.iter().position(|(kept, _, _)| *kept == day);
        let slot = match at {
            Some(at) => &mut element.days[at],
            None => {
                element.days.push((day, 0, 0));
                element.days.last_mut().expect("just pushed")
            }
        };
        slot.1 = slot.1.saturating_add(count.you);
        slot.2 = slot.2.saturating_add(count.claude);
    }

    pub fn scripts_noted(&mut self, names: Vec<String>, ts: u64) {
        let names: Vec<String> = names.into_iter().take(NOTED_SCRIPTS).collect();
        let back: Vec<&String> = names
            .iter()
            .filter(|name| self.script(name) == Some(false))
            .collect();
        for element in &mut self.elements {
            if element.script && back.contains(&&element.name) {
                element.since = None;
            }
        }
        for (_, saved) in &mut self.scripts {
            *saved = false;
        }
        for name in names {
            self.scripts.retain(|(held, _)| *held != name);
            self.scripts.push((name.clone(), true));
            self.merge_calls(&name);
            let element = self.slot_of(UsageKind::Tool, true, &name);
            element.since.get_or_insert(ts);
            element.seen = element.seen.max(Some(ts));
        }
        let over = self.scripts.len().saturating_sub(KEPT_SCRIPTS);
        self.scripts.drain(..over);
        self.trim();
    }

    fn script(&self, name: &str) -> Option<bool> {
        self.scripts
            .iter()
            .find(|(held, _)| held == name)
            .map(|(_, saved)| *saved)
    }

    fn offered_tool(&self, name: &str) -> bool {
        self.elements.iter().any(|element| {
            element.kind == UsageKind::Tool
                && !element.script
                && element.name == name
                && element.since.is_some()
                && !self.gone(element, element.seen.unwrap_or(0))
        })
    }

    fn is_script(&self, name: &str, unit: Option<&str>) -> bool {
        self.script(name).is_some()
            && unit.is_none_or(|unit| unit == first_word(name))
            && !self.offered_tool(name)
    }

    pub fn saved_script(&self, tool: &str, extension: Option<&str>) -> Option<bool> {
        self.is_script(tool, extension)
            .then(|| self.script(tool) == Some(true))
    }

    pub fn still_saved(&self, name: &str) -> bool {
        self.script(name) == Some(true)
    }

    fn merge_calls(&mut self, name: &str) {
        let recorded = self.elements.iter().position(|element| {
            element.kind == UsageKind::Tool
                && !element.script
                && element.name == name
                && element.since.is_none()
                && self.is_script(name, element.unit.as_deref())
        });
        let Some(at) = recorded else {
            return;
        };
        let recorded = self.elements.remove(at);
        let element = self.slot_of(UsageKind::Tool, true, name);
        element.last = element.last.max(recorded.last);
        for (day, you, claude) in recorded.days {
            match element.days.iter_mut().find(|(held, _, _)| *held == day) {
                Some(slot) => {
                    slot.1 = slot.1.saturating_add(you);
                    slot.2 = slot.2.saturating_add(claude);
                }
                None => element.days.push((day, you, claude)),
            }
        }
    }

    pub fn available(&mut self, kind: UsageKind, names: Vec<Available>, ts: u64) {
        if lists_everything(kind) {
            self.noted.retain(|(noted, _)| *noted != kind);
            self.noted.push((kind, ts));
        }
        for each in names.into_iter().take(KEPT_ELEMENTS) {
            let element = self.slot(kind, &each.name);
            if each.unit.is_some() {
                element.unit = each.unit;
            }
            element.since.get_or_insert(ts);
            element.seen = Some(element.seen.map_or(ts, |seen| seen.max(ts)));
        }
        self.trim();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn keep(&mut self, row: String, reason: String) {
        self.kept.retain(|(held, _)| *held != row);
        self.kept.push((row, reason));
        let over = self.kept.len().saturating_sub(KEPT_REASONS);
        self.kept.drain(..over);
    }

    pub fn unkeep(&mut self, row: &str) {
        self.kept.retain(|(held, _)| held != row);
    }

    fn gone(&self, element: &Element, clock: u64) -> bool {
        if element.script {
            return self.script(&element.name) != Some(true) || self.offered_tool(&element.name);
        }
        let Some(seen) = element.seen else {
            return false;
        };
        if lists_everything(element.kind) {
            return self.noted.iter().any(|(kind, at)| {
                *kind == element.kind && at.saturating_sub(seen) >= GONE_AFTER_MS
            });
        }
        clock.saturating_sub(seen) >= STALE_AFTER_MS
    }

    fn reason(&self, id: &str) -> Option<String> {
        self.kept
            .iter()
            .find(|(held, _)| held == id)
            .map(|(_, reason)| reason.clone())
    }

    fn row(&self, element: &Element, sum: &Sum, status: UsageStatus) -> UsageRow {
        let id = element.id();
        UsageRow {
            kept: self.reason(&id),
            id,
            kind: element.kind,
            name: element.name.clone(),
            unit: element.shown_unit().map(str::to_owned),
            status,
            days: sum.days(),
            you: sum.you,
            claude: sum.claude,
            last: sum.last.map(mozaic_wit_json::U64),
            since: element.since.map(mozaic_wit_json::U64),
        }
    }

    fn units(&self) -> Vec<&str> {
        let mut units: Vec<&str> = Vec::new();
        for element in &self.elements {
            let unit = match element.kind {
                UsageKind::Extension => Some(element.name.as_str()),
                _ => element.unit.as_deref(),
            };
            if let Some(unit) = unit
                && !units.contains(&unit)
            {
                units.push(unit);
            }
        }
        units
    }

    pub fn rows(&self, clock: u64) -> Vec<UsageRow> {
        let today = clock / DAY_MS;
        let mut rows = Vec::new();
        for unit in self.units() {
            let own = self
                .elements
                .iter()
                .find(|element| element.kind == UsageKind::Extension && element.name == unit);
            let parts = self.elements.iter().filter(|element| {
                element.kind != UsageKind::Extension && element.unit.as_deref() == Some(unit)
            });
            let sum = Sum::of(parts, today);
            let carrier = own
                .cloned()
                .unwrap_or_else(|| Element::new(UsageKind::Extension, unit.to_owned(), None));
            if self.gone(&carrier, clock) && sum.days() == 0 {
                continue;
            }
            if let Some(status) = standing(sum.days(), carrier.since, today) {
                rows.push(self.row(&carrier, &sum, status));
            }
        }
        for element in &self.elements {
            if element.kind == UsageKind::Extension {
                continue;
            }
            let sum = Sum::of(std::iter::once(element), today);
            if self.gone(element, clock) && (element.script || sum.days() == 0) {
                continue;
            }
            if let Some(status) = standing(sum.days(), element.since, today) {
                rows.push(self.row(element, &sum, status));
            }
        }
        rows
    }

    pub fn daily(&self, clock: u64) -> Vec<(u32, u32)> {
        let today = clock / DAY_MS;
        let from = today.saturating_sub(WINDOW_DAYS - 1);
        let mut days = vec![(0u32, 0u32); (today - from + 1) as usize];
        let parts = self
            .elements
            .iter()
            .filter(|element| element.kind != UsageKind::Extension);
        for (day, you, claude) in parts.flat_map(|element| element.within(today)) {
            if let Some(slot) = days.get_mut(day.saturating_sub(from) as usize) {
                slot.0 = slot.0.saturating_add(*you);
                slot.1 = slot.1.saturating_add(*claude);
            }
        }
        days
    }

    pub fn setup(&self, clock: u64) -> Vec<SetupRow> {
        let mut found: Vec<SetupRow> = self
            .rows(clock)
            .into_iter()
            .filter(|row| row.kind == UsageKind::Extension)
            .map(|row| {
                let offered = |kind: UsageKind| {
                    self.elements
                        .iter()
                        .filter(|element| {
                            element.kind == kind
                                && element.unit.as_deref() == Some(row.name.as_str())
                                && element.since.is_some()
                                && !self.gone(element, clock)
                        })
                        .count() as u32
                };
                SetupRow {
                    tools: offered(UsageKind::Tool),
                    panels: offered(UsageKind::Panel),
                    commands: offered(UsageKind::Command),
                    extension: row.name,
                    days: row.days,
                    you: row.you,
                    claude: row.claude,
                    since: row.since,
                }
            })
            .collect();
        found.sort_by(|a, b| {
            (std::cmp::Reverse(a.days), &a.extension)
                .cmp(&(std::cmp::Reverse(b.days), &b.extension))
        });
        found.truncate(crate::ideas::SETUP_ROWS);
        found
    }

    pub fn shown(&self, clock: u64) -> Vec<UsageRow> {
        let mut rows: Vec<UsageRow> = self
            .rows(clock)
            .into_iter()
            .filter(|row| row.kept.is_none())
            .collect();
        rows.sort_by(|a, b| {
            let since = |row: &UsageRow| row.since.as_ref().map_or(u64::MAX, |since| since.0);
            (rank(a.status), since(a), &a.name).cmp(&(rank(b.status), since(b), &b.name))
        });
        let scripts = rows.iter().filter(|row| is_script(row)).count();
        let mut others = SHOWN_ROWS.saturating_sub(scripts);
        rows.retain(|row| {
            if is_script(row) {
                return true;
            }
            let fits = others > 0;
            others = others.saturating_sub(1);
            fits
        });
        rows
    }
}

#[cfg(feature = "folds")]
pub const KEPT_RULES: usize = 40;

#[cfg(feature = "folds")]
pub struct MomentWords<'a> {
    moments: &'a [Kept],
    sets: Vec<OnceCell<Vec<u64>>>,
}

#[cfg(feature = "folds")]
impl<'a> MomentWords<'a> {
    pub fn new(moments: &'a [Kept]) -> Self {
        MomentWords {
            moments,
            sets: moments.iter().map(|_| OnceCell::new()).collect(),
        }
    }

    fn yours_after(&self, applied_at: u64) -> impl Iterator<Item = &[u64]> {
        self.moments
            .iter()
            .zip(&self.sets)
            .filter(move |(kept, _)| {
                kept.moment.at.0 > applied_at && crate::checks::yours(kept.moment.kind)
            })
            .map(|(kept, set)| {
                set.get_or_init(|| crate::words::word_hashes(&kept.moment.words))
                    .as_slice()
            })
    }
}

#[cfg(feature = "folds")]
pub fn recurred(held: &Held, applied_at: u64, moments: &MomentWords, counters: &[Counter]) -> bool {
    if let Some(counter) = &held.proposal.evidence {
        return counters
            .iter()
            .find(|each| each.id == counter.id)
            .is_some_and(|each| each.last.iter().any(|at| at.0 > applied_at));
    }
    let said: Vec<Vec<u64>> = held
        .proposal
        .quotes
        .iter()
        .map(|quote| crate::words::word_hashes(&quote.words))
        .filter(|words| crate::words::can_overlap(words))
        .collect();
    !said.is_empty()
        && moments.yours_after(applied_at).any(|words| {
            said.iter()
                .any(|quote| crate::words::overlaps(words, quote))
        })
}

#[cfg(feature = "folds")]
pub fn for_rules(
    held: &[Held],
    words: &MomentWords,
    counters: &[Counter],
    rows: &[UsageRow],
    now: u64,
) -> Vec<RuleUse> {
    let mut applied: Vec<(&Held, u64)> = held
        .iter()
        .filter(|each| {
            matches!(
                each.proposal.kind,
                ProposalKind::Rule | ProposalKind::Memory
            )
        })
        .filter_map(|each| match &each.state {
            TuneUpState::Applied(applied) => Some((each, applied.at.0)),
            _ => None,
        })
        .collect();
    applied.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    applied.truncate(KEPT_RULES);
    applied
        .into_iter()
        .map(|(each, at)| {
            let reads = match &each.proposal.change {
                Change::Memory(note) => {
                    let name = element_name(&note.file);
                    let row = rows.iter().find(|row| {
                        row.kind == UsageKind::Memory && Some(&row.name) == name.as_ref()
                    });
                    Some(row.map_or(0, |row| row.you.saturating_add(row.claude)))
                }
                _ => None,
            };
            RuleUse {
                id: each.proposal.id.clone(),
                title: each.proposal.title.clone(),
                applied: mozaic_wit_json::U64(at),
                age_days: (now.saturating_sub(at) / DAY_MS) as u32,
                reads,
                recurred: recurred(each, at, words, counters),
            }
        })
        .collect()
}

#[cfg(all(test, feature = "folds"))]
mod tests {
    use super::*;

    const DAY: u64 = DAY_MS;

    fn one(kind: UsageKind, name: &str, unit: Option<&str>, you: u32, claude: u32) -> UseCount {
        UseCount {
            kind,
            name: name.to_owned(),
            unit: unit.map(str::to_owned),
            you,
            claude,
        }
    }

    fn offered(names: &[(&str, Option<&str>)]) -> Vec<Available> {
        names
            .iter()
            .map(|(name, unit)| Available {
                name: (*name).to_owned(),
                unit: unit.map(str::to_owned),
            })
            .collect()
    }

    #[test]
    fn a_days_uses_are_summed_over_its_parts_for_the_last_thirty_days() {
        let mut ledger = Ledger::default();
        ledger.used(one(UsageKind::Tool, "a", Some("git"), 2, 1), DAY);
        ledger.used(one(UsageKind::Extension, "git", None, 9, 9), 40 * DAY);
        ledger.used(one(UsageKind::Tool, "b", Some("git"), 3, 0), 40 * DAY);
        ledger.used(one(UsageKind::Panel, "c", None, 0, 4), 40 * DAY);
        let days = ledger.daily(40 * DAY);
        assert_eq!(days.len(), 30);
        assert_eq!(days[29], (3, 4));
        assert_eq!(days.iter().map(|day| day.0).sum::<u32>(), 3);
    }

    fn find<'a>(rows: &'a [UsageRow], kind: UsageKind, name: &str) -> &'a UsageRow {
        rows.iter()
            .find(|row| row.kind == kind && row.name == name)
            .unwrap_or_else(|| panic!("no row for {name}"))
    }

    #[test]
    fn an_extension_is_one_setup_row_counting_what_it_offers_and_how_much_it_was_used() {
        let mut ledger = Ledger::default();
        ledger.available(
            UsageKind::Extension,
            offered(&[("git", None), ("diagram", None)]),
            DAY,
        );
        ledger.available(
            UsageKind::Tool,
            offered(&[("git_log", Some("git")), ("git_branches", Some("git"))]),
            DAY,
        );
        ledger.available(
            UsageKind::Panel,
            offered(&[("mozaic:git/log", Some("git"))]),
            DAY,
        );
        ledger.available(
            UsageKind::Command,
            offered(&[("git/switch-branch", Some("git"))]),
            DAY,
        );
        ledger.count(
            vec![one(UsageKind::Tool, "git_log", Some("git"), 1, 4)],
            3 * DAY,
        );
        ledger.count(
            vec![one(UsageKind::Tool, "git_log", Some("git"), 0, 1)],
            4 * DAY,
        );
        let rows = ledger.setup(5 * DAY);
        let git = rows.iter().find(|row| row.extension == "git").unwrap();
        assert_eq!(
            (
                git.tools,
                git.panels,
                git.commands,
                git.days,
                git.you,
                git.claude
            ),
            (2, 1, 1, 2, 1, 5)
        );
        assert_eq!(git.since.as_ref().map(|since| since.0), Some(DAY));
        let diagram = rows.iter().find(|row| row.extension == "diagram").unwrap();
        assert_eq!((diagram.tools, diagram.days), (0, 0));
        assert_eq!(rows[0].extension, "git");
    }

    #[test]
    fn setup_rows_are_capped_at_sixty_and_hold_names_and_counts_alone() {
        let mut ledger = Ledger::default();
        let names: Vec<String> = (0..90).map(|n| format!("ext{n}")).collect();
        let listed: Vec<Available> = names
            .iter()
            .map(|name| Available {
                name: name.clone(),
                unit: None,
            })
            .collect();
        ledger.available(UsageKind::Extension, listed, DAY);
        let rows = ledger.setup(2 * DAY);
        assert_eq!(rows.len(), crate::ideas::SETUP_ROWS);
        assert!(rows.iter().all(|row| row.extension.starts_with("ext")));
    }

    #[test]
    fn the_windows_ids_become_scoped_command_names_and_panel_kinds_and_odd_ones_are_dropped() {
        let id = |pkg: &str, id: &str| CommandUsed {
            pkg: pkg.to_owned(),
            id: id.to_owned(),
        };
        let commands = offered_commands(vec![
            id("mozaic:git", "switch-branch"),
            id("mozaic:git", "two words"),
        ]);
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].name, "git/switch-branch");
        assert_eq!(commands[0].unit.as_deref(), Some("git"));
        let panels = offered_panels(vec![
            id("mozaic:file", "mozaic:file/explorer"),
            id("mozaic:git", "bad kind"),
        ]);
        assert_eq!(panels.len(), 1);
        assert_eq!(panels[0].name, "mozaic:file/explorer");
        assert_eq!(panels[0].unit.as_deref(), Some("file"));
    }

    #[test]
    fn a_tally_adds_counts_by_who_and_stops_taking_new_names_at_sixty() {
        let mut tally = Tally::default();
        for _ in 0..3 {
            tally.add(UsageKind::Tool, "Bash".to_owned(), None, Who::Claude);
        }
        tally.add(UsageKind::Skill, "simplify".to_owned(), None, Who::You);
        for n in 0..100 {
            tally.add(UsageKind::Tool, format!("t{n}"), None, Who::Claude);
        }
        let counts = tally.take();
        assert_eq!(counts.len(), COUNTED_NAMES);
        assert_eq!((counts[0].you, counts[0].claude), (0, 3));
        assert_eq!((counts[1].you, counts[1].claude), (1, 0));
        assert!(tally.take().is_empty());
    }

    #[test]
    fn days_and_who_used_a_thing_are_counted_over_thirty_days_and_last_outlives_them() {
        let mut ledger = Ledger::default();
        ledger.count(vec![one(UsageKind::Skill, "pr-tour", None, 2, 1)], 5 * DAY);
        ledger.count(vec![one(UsageKind::Skill, "pr-tour", None, 0, 4)], 6 * DAY);
        ledger.count(
            vec![one(UsageKind::Skill, "pr-tour", None, 1, 0)],
            6 * DAY + 5,
        );
        let rows = ledger.rows(7 * DAY);
        let row = find(&rows, UsageKind::Skill, "pr-tour");
        assert_eq!((row.days, row.you, row.claude), (2, 3, 5));
        assert_eq!(row.status, UsageStatus::Rarely);
        assert_eq!(row.last.as_ref().map(|last| last.0), Some(6 * DAY + 5));
        ledger.count(vec![one(UsageKind::Skill, "pr-tour", None, 1, 0)], 7 * DAY);
        let used = ledger.rows(7 * DAY);
        assert_eq!(
            find(&used, UsageKind::Skill, "pr-tour").status,
            UsageStatus::Used
        );
        assert!(ledger.rows(60 * DAY).is_empty());
    }

    #[test]
    fn the_first_month_after_a_thing_is_seen_it_is_new_and_after_that_unused() {
        let mut ledger = Ledger::default();
        ledger.available(UsageKind::Skill, offered(&[("old", None)]), DAY);
        ledger.available(UsageKind::Skill, offered(&[("old", None)]), 20 * DAY);
        assert_eq!(
            find(&ledger.rows(20 * DAY), UsageKind::Skill, "old").status,
            UsageStatus::New
        );
        ledger.available(UsageKind::Skill, offered(&[("old", None)]), 30 * DAY);
        assert_eq!(
            find(&ledger.rows(30 * DAY), UsageKind::Skill, "old").status,
            UsageStatus::New
        );
        ledger.available(UsageKind::Skill, offered(&[("old", None)]), 31 * DAY);
        assert_eq!(
            find(&ledger.rows(31 * DAY), UsageKind::Skill, "old").status,
            UsageStatus::Unused
        );
    }

    #[test]
    fn a_thing_left_out_of_a_full_list_a_week_after_it_was_seen_is_gone_unless_it_was_used_lately()
    {
        let mut ledger = Ledger::default();
        let both = offered(&[
            ("git/a", Some("git")),
            ("git/b", Some("git")),
            ("git/c", Some("git")),
        ]);
        ledger.available(UsageKind::Command, both, DAY);
        ledger.count(
            vec![one(UsageKind::Command, "git/b", Some("git"), 1, 0)],
            10 * DAY,
        );
        let left = offered(&[("git/c", Some("git"))]);
        ledger.available(UsageKind::Command, left, 3 * DAY);
        assert!(ledger.rows(3 * DAY).iter().any(|row| row.name == "git/a"));
        ledger.available(
            UsageKind::Command,
            offered(&[("git/c", Some("git"))]),
            10 * DAY,
        );
        let rows = ledger.rows(10 * DAY);
        assert!(rows.iter().all(|row| row.name != "git/a"));
        assert_eq!(
            find(&rows, UsageKind::Command, "git/b").status,
            UsageStatus::Rarely
        );
        assert!(rows.iter().any(|row| row.name == "git/c"));
    }

    #[test]
    fn a_skill_or_note_that_no_session_has_offered_for_thirty_days_is_gone() {
        let mut ledger = Ledger::default();
        ledger.available(UsageKind::Skill, offered(&[("project-skill", None)]), DAY);
        ledger.available(UsageKind::Skill, offered(&[("other", None)]), 20 * DAY);
        let rows = ledger.rows(20 * DAY);
        assert!(rows.iter().any(|row| row.name == "project-skill"));
        assert!(
            ledger
                .rows(40 * DAY)
                .iter()
                .all(|row| row.name != "project-skill")
        );
    }

    #[test]
    fn an_extension_is_as_used_as_its_busiest_part_and_unused_only_when_nothing_in_it_was() {
        let mut ledger = Ledger::default();
        let names = offered(&[("git", None), ("queue", None)]);
        ledger.available(UsageKind::Extension, names, DAY);
        ledger.available(
            UsageKind::Tool,
            offered(&[
                ("git_log", Some("git")),
                ("git_pull", Some("git")),
                ("queue_add", Some("queue")),
            ]),
            DAY,
        );
        for day in [33, 34, 35] {
            ledger.count(
                vec![one(UsageKind::Tool, "git_log", Some("git"), 0, 2)],
                day * DAY,
            );
        }
        ledger.count(
            vec![one(UsageKind::Panel, "mozaic:git", Some("git"), 1, 0)],
            35 * DAY,
        );
        for day in 33..=36 {
            ledger.available(
                UsageKind::Extension,
                offered(&[("git", None), ("queue", None)]),
                day * DAY,
            );
            ledger.available(
                UsageKind::Tool,
                offered(&[
                    ("git_log", Some("git")),
                    ("git_pull", Some("git")),
                    ("queue_add", Some("queue")),
                ]),
                day * DAY,
            );
        }
        let rows = ledger.rows(36 * DAY);
        let git = find(&rows, UsageKind::Extension, "git");
        assert_eq!(
            (git.status, git.days, git.you, git.claude),
            (UsageStatus::Used, 3, 1, 6)
        );
        assert_eq!(
            find(&rows, UsageKind::Extension, "queue").status,
            UsageStatus::Unused
        );
        assert_eq!(
            find(&rows, UsageKind::Tool, "git_pull").status,
            UsageStatus::Unused
        );
        assert_eq!(
            find(&rows, UsageKind::Tool, "git_log").status,
            UsageStatus::Used
        );
        assert_eq!(
            find(&rows, UsageKind::Panel, "mozaic:git").status,
            UsageStatus::Rarely
        );
    }

    #[test]
    fn something_used_but_never_seen_available_is_shown_used_and_never_unused() {
        let mut ledger = Ledger::default();
        ledger.count(vec![one(UsageKind::Tool, "Bash", None, 0, 9)], 3 * DAY);
        let rows = ledger.rows(3 * DAY);
        assert_eq!(
            find(&rows, UsageKind::Tool, "Bash").status,
            UsageStatus::Rarely
        );
        assert!(ledger.rows(50 * DAY).is_empty());
    }

    #[test]
    fn the_unit_a_catalog_names_wins_over_the_one_guessed_from_a_title() {
        let mut ledger = Ledger::default();
        ledger.count(
            vec![one(UsageKind::Tool, "ask_and_run_open", Some("ask"), 0, 1)],
            DAY,
        );
        ledger.available(
            UsageKind::Tool,
            offered(&[("ask_and_run_open", Some("ask-and-run"))]),
            DAY,
        );
        let rows = ledger.rows(DAY);
        assert_eq!(
            find(&rows, UsageKind::Tool, "ask_and_run_open")
                .unit
                .as_deref(),
            Some("ask-and-run")
        );
    }

    #[test]
    fn a_kept_row_carries_its_reason_and_never_reaches_the_reviewer_until_unkept() {
        let mut ledger = Ledger::default();
        for day in [1, 40] {
            ledger.available(
                UsageKind::Skill,
                offered(&[("release", None), ("other", None)]),
                day * DAY,
            );
        }
        let id = row_id(UsageKind::Skill, None, "release");
        ledger.keep(id.clone(), "for releases only".to_owned());
        let rows = ledger.rows(40 * DAY);
        assert_eq!(
            find(&rows, UsageKind::Skill, "release").kept.as_deref(),
            Some("for releases only")
        );
        assert_eq!(
            find(&rows, UsageKind::Skill, "release").status,
            UsageStatus::Unused
        );
        let shown = ledger.shown(40 * DAY);
        assert!(shown.iter().all(|row| row.name != "release"));
        ledger.unkeep(&id);
        assert!(
            ledger
                .shown(40 * DAY)
                .iter()
                .any(|row| row.name == "release")
        );
    }

    #[test]
    fn the_reviewer_sees_unused_first_oldest_first_and_at_most_eighty_rows() {
        let mut ledger = Ledger::default();
        for n in 0..120u64 {
            ledger.available(
                UsageKind::Skill,
                offered(&[(&format!("s{n:03}"), None)]),
                DAY + n,
            );
        }
        for n in 0..120u64 {
            ledger.available(
                UsageKind::Skill,
                offered(&[(&format!("s{n:03}"), None)]),
                50 * DAY,
            );
        }
        ledger.count(vec![one(UsageKind::Skill, "s119", None, 1, 0)], 50 * DAY);
        let shown = ledger.shown(50 * DAY);
        assert_eq!(shown.len(), SHOWN_ROWS);
        assert_eq!(shown[0].name, "s000");
        assert!(
            shown
                .iter()
                .all(|row| row.status == UsageStatus::Unused || row.name == "s119")
        );
    }

    #[test]
    fn however_many_things_are_counted_or_offered_the_ledger_stays_bounded() {
        let mut ledger = Ledger::default();
        for n in 0..(KEPT_ELEMENTS as u64 + 300) {
            ledger.count(
                vec![one(UsageKind::Tool, &format!("t{n}"), None, 0, 1)],
                n * 1_000,
            );
        }
        for _ in 0..2_000 {
            ledger.count(vec![one(UsageKind::Tool, "t1", None, 1, 1)], 5_000);
        }
        assert_eq!(ledger.elements.len(), KEPT_ELEMENTS);
        assert!(
            ledger
                .elements
                .iter()
                .all(|element| element.days.len() <= WINDOW_DAYS as usize)
        );
        for n in 0..(KEPT_REASONS + 30) {
            ledger.keep(format!("u{n}"), "r".to_owned());
        }
        assert_eq!(ledger.kept.len(), KEPT_REASONS);
    }
}
