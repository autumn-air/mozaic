use serde::Deserialize;
#[cfg(feature = "folds")]
use serde::Serialize;

#[cfg(feature = "folds")]
use crate::checks::DAY_MS;
use crate::mozaic_tune::{ModelKind, ModelSource};
#[cfg(feature = "folds")]
use crate::mozaic_tune::{ModelRow, ModelSeen, SubagentRun};
use crate::words::fingerprint;

pub const KEPT_ROWS: usize = 40;
#[cfg(feature = "folds")]
pub const KEPT_RUNS: usize = 20;
#[cfg(feature = "folds")]
pub const WINDOW_DAYS: u64 = 30;
pub const SESSIONS: &str = "Your sessions";
pub const REVIEWS: &str = "Tune-ups' reviews";
pub const RESEARCH: &str = "Tune-ups' web reading";
const FAMILIES: [&str; 4] = ["opus", "sonnet", "haiku", "fable"];
const LONG_CONTEXT: &str = "[1m]";

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawVerdict {
    pub row: String,
    pub verdict: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub quote: String,
}

pub fn kind_name(kind: ModelKind) -> &'static str {
    match kind {
        ModelKind::Session => "session",
        ModelKind::Subagent => "subagent",
        ModelKind::Review => "review",
    }
}

pub fn source_name(source: ModelSource) -> &'static str {
    match source {
        ModelSource::SessionOption => "session option",
        ModelSource::Asked => "asked for",
        ModelSource::Definition => "agent definition",
        ModelSource::Parent => "parent session",
        ModelSource::Settings => "settings",
    }
}

pub fn id_of(
    kind: ModelKind,
    name: &str,
    model: &str,
    effort: Option<&str>,
    source: ModelSource,
) -> String {
    let key = format!(
        "{}|{name}|{model}|{}|{}",
        kind_name(kind),
        effort.unwrap_or(""),
        source_name(source)
    );
    format!("m{}", &fingerprint(&key)[..8])
}

pub fn label(model: &str) -> String {
    let (base, long) = match model.strip_suffix(LONG_CONTEXT) {
        Some(base) => (base, true),
        None => (model, false),
    };
    let lowered = base.to_lowercase();
    let bare = lowered.strip_prefix("claude-").unwrap_or(&lowered);
    let mut parts = bare.split('-');
    let family = parts.next().unwrap_or("");
    if !FAMILIES.contains(&family) {
        return model.to_owned();
    }
    let version: Vec<&str> = parts
        .take_while(|part| part.len() <= 2 && part.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let mut name = family[..1].to_uppercase() + &family[1..];
    if !version.is_empty() {
        name = format!("{name} {}", version.join("."));
    }
    if long {
        name.push_str(" (1M)");
    }
    name
}

pub fn same_model(expected: &str, ran: &str) -> bool {
    let expected = expected
        .trim_end_matches(LONG_CONTEXT)
        .trim()
        .to_lowercase();
    let ran = ran.trim_end_matches(LONG_CONTEXT).trim().to_lowercase();
    if expected.is_empty() || ran.is_empty() {
        return true;
    }
    if FAMILIES.contains(&expected.as_str()) {
        return ran.contains(&expected);
    }
    ran.starts_with(&expected) || expected.starts_with(&ran)
}

#[cfg(feature = "folds")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    kind: ModelKind,
    name: String,
    model: String,
    effort: Option<String>,
    source: ModelSource,
    days: Vec<(u64, u32)>,
    first: u64,
    last: u64,
}

#[cfg(feature = "folds")]
impl Entry {
    fn id(&self) -> String {
        id_of(
            self.kind,
            &self.name,
            &self.model,
            self.effort.as_deref(),
            self.source,
        )
    }

    fn within(&self, clock: u64) -> impl Iterator<Item = &(u64, u32)> {
        let from = (clock / DAY_MS).saturating_sub(WINDOW_DAYS - 1);
        self.days.iter().filter(move |(day, _)| *day >= from)
    }
}

#[cfg(feature = "folds")]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    entries: Vec<Entry>,
    recent: Vec<(String, String)>,
}

#[cfg(feature = "folds")]
impl Ledger {
    pub fn bump(&mut self, seen: ModelSeen, ts: u64) {
        let day = ts / DAY_MS;
        let at = self.entries.iter().position(|entry| {
            entry.kind == seen.kind
                && entry.name == seen.name
                && entry.model == seen.model
                && entry.effort == seen.effort
                && entry.source == seen.source
        });
        let entry = match at {
            Some(at) => &mut self.entries[at],
            None => {
                self.entries.push(Entry {
                    kind: seen.kind,
                    name: seen.name,
                    model: seen.model,
                    effort: seen.effort,
                    source: seen.source,
                    days: Vec::new(),
                    first: ts,
                    last: ts,
                });
                self.entries.last_mut().expect("just pushed")
            }
        };
        entry.last = entry.last.max(ts);
        let from = day.saturating_sub(WINDOW_DAYS - 1);
        entry.days.retain(|(kept, _)| *kept >= from);
        match entry.days.iter().position(|(kept, _)| *kept == day) {
            Some(at) => entry.days[at].1 = entry.days[at].1.saturating_add(1),
            None => entry.days.push((day, 1)),
        }
        let id = entry.id();
        if let Some(session) = seen.session {
            self.recent.retain(|(held, _)| *held != session);
            self.recent.push((session, id));
            let over = self.recent.len().saturating_sub(KEPT_RUNS);
            self.recent.drain(..over);
        }
        while self.entries.len() > KEPT_ROWS {
            let oldest = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, entry)| entry.last)
                .map_or(0, |(at, _)| at);
            self.entries.remove(oldest);
        }
    }

    pub fn rows(&self, clock: u64) -> Vec<ModelRow> {
        let mut rows: Vec<ModelRow> = self
            .entries
            .iter()
            .filter_map(|entry| {
                let (runs, days) = entry
                    .within(clock)
                    .fold((0u32, 0u32), |(runs, days), (_, more)| {
                        (runs.saturating_add(*more), days + 1)
                    });
                (runs > 0).then(|| ModelRow {
                    id: entry.id(),
                    kind: entry.kind,
                    name: entry.name.clone(),
                    model: entry.model.clone(),
                    effort: entry.effort.clone(),
                    source: entry.source,
                    runs,
                    days,
                    first: mozaic_wit_json::U64(entry.first),
                    last: mozaic_wit_json::U64(entry.last),
                })
            })
            .collect();
        rows.sort_by_key(|row| (kind_order(row.kind), std::cmp::Reverse(row.runs)));
        rows
    }

    pub fn recent_runs(&self) -> Vec<SubagentRun> {
        self.recent
            .iter()
            .rev()
            .map(|(session, row)| SubagentRun {
                session: session.clone(),
                row: row.clone(),
            })
            .collect()
    }
}

#[cfg(feature = "folds")]
fn kind_order(kind: ModelKind) -> u8 {
    match kind {
        ModelKind::Session => 0,
        ModelKind::Subagent => 1,
        ModelKind::Review => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_named_the_way_you_say_it() {
        assert_eq!(label("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(label("claude-sonnet-4-5-20250929"), "Sonnet 4.5");
        assert_eq!(label("opus"), "Opus");
        assert_eq!(label("claude-opus-5[1m]"), "Opus 5 (1M)");
        assert_eq!(label("gpt-4"), "gpt-4");
    }

    #[test]
    fn an_alias_matches_any_version_of_its_family_and_a_name_matches_its_longer_form() {
        assert!(same_model("sonnet", "claude-sonnet-5-5"));
        assert!(!same_model("sonnet", "claude-opus-5-5"));
        assert!(same_model("claude-opus-5", "claude-opus-5-5"));
        assert!(!same_model("claude-opus-5", "claude-opus-4-5"));
        assert!(same_model("", "claude-opus-5"));
    }

    #[test]
    fn a_row_id_is_stable_and_differs_by_model_and_source() {
        let a = id_of(ModelKind::Subagent, "x", "opus", None, ModelSource::Parent);
        assert_eq!(
            a,
            id_of(ModelKind::Subagent, "x", "opus", None, ModelSource::Parent)
        );
        assert_ne!(
            a,
            id_of(ModelKind::Subagent, "x", "opus", None, ModelSource::Asked)
        );
        assert_ne!(
            a,
            id_of(
                ModelKind::Subagent,
                "x",
                "sonnet",
                None,
                ModelSource::Parent
            )
        );
        assert_eq!(a.len(), 9);
    }

    #[cfg(feature = "folds")]
    fn seen(name: &str, model: &str, session: Option<&str>) -> ModelSeen {
        ModelSeen {
            kind: ModelKind::Subagent,
            name: name.to_owned(),
            model: model.to_owned(),
            effort: None,
            source: ModelSource::Asked,
            session: session.map(str::to_owned),
        }
    }

    #[cfg(feature = "folds")]
    #[test]
    fn runs_are_added_up_per_thing_and_model_over_thirty_days() {
        let mut ledger = Ledger::default();
        for ts in [1, 2, DAY_MS + 3] {
            ledger.bump(seen("coder", "sonnet", None), ts);
        }
        ledger.bump(seen("coder", "opus", None), 5);
        let rows = ledger.rows(2 * DAY_MS);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].model.as_str(), rows[0].runs, rows[0].days),
            ("sonnet", 3, 2)
        );
        assert_eq!(rows[1].runs, 1);
        assert!(ledger.rows(31 * DAY_MS).is_empty());
        ledger.bump(seen("coder", "sonnet", None), 40 * DAY_MS);
        assert_eq!(ledger.entries[0].days.len(), 1);
    }

    #[cfg(feature = "folds")]
    #[test]
    fn the_rows_kept_and_the_recent_runs_stay_bounded_and_the_least_recent_goes() {
        let mut ledger = Ledger::default();
        for n in 0..(KEPT_ROWS as u64 + 10) {
            ledger.bump(
                seen(&format!("kind{n}"), "opus", Some(&format!("s{n}"))),
                n * DAY_MS,
            );
        }
        assert_eq!(ledger.entries.len(), KEPT_ROWS);
        assert!(ledger.entries.iter().all(|entry| entry.name != "kind0"));
        let recent = ledger.recent_runs();
        assert_eq!(recent.len(), KEPT_RUNS);
        assert_eq!(recent[0].session, format!("s{}", KEPT_ROWS + 9));
    }
}
