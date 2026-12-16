use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::checks::{DAY_MS, RULES_BUDGET, rules_path, safe_path, shown_path};
use crate::mozaic_tune::{
    Change, Edit, Proposal, ProposalKind, RuleLine, RuleRef, RulesRead, TidyNote,
};
use crate::words::{cap, fingerprint, has_secret};

pub const KEPT_LINES: usize = 200;
pub const UNCITED_MS: u64 = 60 * DAY_MS;
pub const COVERAGE_GAP_MS: u64 = 14 * DAY_MS;
pub const CATCH_UP_DAYS: i64 = 6;
pub const MOST_ITEMS: usize = 8;
pub const MOST_CITED: usize = 20;
pub const MIN_CITATION: usize = 20;
const EXCERPT: usize = 80;
const REASON_LIMIT: usize = 240;
const SHOWN_UNCITED: usize = 40;
const FRIDAY: i64 = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    lines: Vec<RuleLine>,
    since: Option<u64>,
    noted: Option<u64>,
    tidied: Option<String>,
}

impl Ledger {
    pub fn note(&mut self, read: RulesRead, at: u64) {
        let gap = self
            .noted
            .is_none_or(|before| at.saturating_sub(before) > COVERAGE_GAP_MS);
        if gap {
            self.since = Some(at);
        }
        self.noted = Some(at);
        let mut lines: Vec<RuleLine> = Vec::new();
        for seen in read.seen.into_iter().take(KEPT_LINES) {
            if lines.iter().any(|line| line.key == seen.key) {
                continue;
            }
            let held = self.lines.iter().find(|line| line.key == seen.key);
            lines.push(RuleLine {
                key: seen.key,
                excerpt: seen.excerpt,
                first: held.map_or(mozaic_wit_json::U64(at), |line| line.first),
                last_cited: held.and_then(|line| line.last_cited),
                cited: held.map_or(0, |line| line.cited),
            });
        }
        for cited in read.cited {
            if let Some(line) = lines.iter_mut().find(|line| line.key == cited.key) {
                line.last_cited = Some(mozaic_wit_json::U64(at));
                line.cited += 1;
            }
        }
        self.lines = lines;
        if read.tidied.is_some() {
            self.tidied = read.tidied;
        }
    }

    pub fn lines(&self) -> Vec<RuleLine> {
        self.lines.clone()
    }

    pub fn since(&self) -> Option<u64> {
        self.since
    }

    pub fn noted(&self) -> Option<u64> {
        self.noted
    }

    pub fn tidied(&self) -> Option<String> {
        self.tidied.clone()
    }
}

fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub fn window_month(now: u64) -> Option<String> {
    let days = (now / DAY_MS) as i64;
    let (year, month, day) = civil(days);
    let weekday = (days + 3).rem_euclid(7);
    let weekday_of_first = (weekday - (day - 1)).rem_euclid(7);
    let first_friday = 1 + (FRIDAY - weekday_of_first).rem_euclid(7);
    (first_friday..=first_friday + CATCH_UP_DAYS)
        .contains(&day)
        .then(|| format!("{year:04}-{month:02}"))
}

pub fn due_month(now: u64, tidied: Option<&str>) -> Option<String> {
    window_month(now).filter(|month| tidied != Some(month.as_str()))
}

pub fn covered(since: Option<u64>, noted: Option<u64>, now: u64) -> bool {
    since.is_some_and(|since| now.saturating_sub(since) >= UNCITED_MS)
        && noted.is_some_and(|noted| now.saturating_sub(noted) <= COVERAGE_GAP_MS)
}

fn plain(line: &str) -> String {
    let text = normal(line);
    let marked = text
        .strip_prefix(['-', '*', '+'])
        .map(str::trim_start)
        .filter(|rest| !rest.is_empty() && text.chars().nth(1) == Some(' '));
    marked.map_or(text.clone(), str::to_owned)
}

fn normal(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn rule_key(line: &str) -> String {
    fingerprint(&normal(line))
}

pub fn rules_of(text: &str) -> Vec<Rule> {
    let mut found = Vec::new();
    let mut fenced = false;
    for (line, text) in text.lines().enumerate() {
        let trimmed = text.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        let rule = !fenced
            && !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && !trimmed.starts_with("<!--")
            && !trimmed
                .chars()
                .all(|c| matches!(c, '-' | '*' | '_' | '=' | ' '));
        if rule {
            found.push(Rule {
                line,
                text: text.trim_end().to_owned(),
            });
        }
    }
    found
}

pub fn read_of(text: &str, cited: Vec<RuleRef>, tidied: Option<String>) -> RulesRead {
    RulesRead {
        seen: rules_of(text)
            .iter()
            .take(KEPT_LINES)
            .map(|rule| reference(&rule.text))
            .collect(),
        cited,
        tidied,
    }
}

fn reference(line: &str) -> RuleRef {
    RuleRef {
        key: rule_key(line),
        excerpt: cap(&normal(line), EXCERPT),
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawCitation {
    pub quote: String,
    #[serde(default)]
    pub moments: Vec<u32>,
}

pub fn cited(
    raw: &[RawCitation],
    text: &str,
    moments: &[crate::mozaic_tune::Kept],
) -> (Vec<RuleRef>, Vec<String>) {
    let rules = rules_of(text);
    let lowered: Vec<String> = rules
        .iter()
        .map(|rule| normal(&rule.text).to_lowercase())
        .collect();
    let mut found: Vec<RuleRef> = Vec::new();
    let mut dropped = Vec::new();
    for each in raw {
        if found.len() == MOST_CITED {
            dropped.push("citations: more than 20 in one review".to_owned());
            break;
        }
        let quote = normal(&each.quote).to_lowercase();
        let seen = !each.moments.is_empty()
            && each
                .moments
                .iter()
                .all(|id| moments.iter().any(|kept| kept.id == *id));
        let matches: Vec<usize> = (0..rules.len())
            .filter(|at| lowered[*at].contains(&quote))
            .collect();
        match matches.as_slice() {
            _ if quote.chars().count() < MIN_CITATION => {
                dropped.push(format!(
                    "citation “{}”: under {MIN_CITATION} characters",
                    cap(&quote, 40)
                ));
            }
            _ if !seen => dropped.push(format!(
                "citation “{}”: it names no moment of this review",
                cap(&quote, 40)
            )),
            [only] => {
                let made = reference(&rules[*only].text);
                if !found.iter().any(|each| each.key == made.key) {
                    found.push(made);
                }
            }
            [] => dropped.push(format!(
                "citation “{}”: no rule line holds it",
                cap(&quote, 40)
            )),
            _ => dropped.push(format!(
                "citation “{}”: more than one rule line holds it",
                cap(&quote, 40)
            )),
        }
    }
    (found, dropped)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Uncited {
    pub text: String,
    pub key: String,
    pub first: u64,
    pub last_cited: Option<u64>,
}

pub fn uncited(text: &str, tracked: &[RuleLine], now: u64) -> Vec<Uncited> {
    rules_of(text)
        .into_iter()
        .filter_map(|rule| {
            let key = rule_key(&rule.text);
            let line = tracked.iter().find(|line| line.key == key)?;
            let old = now.saturating_sub(line.first.0) >= UNCITED_MS;
            let quiet = line
                .last_cited
                .is_none_or(|at| now.saturating_sub(at.0) >= UNCITED_MS);
            (old && quiet).then_some(Uncited {
                text: rule.text,
                key,
                first: line.first.0,
                last_cited: line.last_cited.map(|at| at.0),
            })
        })
        .collect()
}

pub fn section(uncited: &[Uncited], month: &str, now: u64) -> Option<String> {
    if uncited.is_empty() {
        return None;
    }
    let rows: Vec<String> = uncited
        .iter()
        .take(SHOWN_UNCITED)
        .map(|rule| {
            format!(
                "{} days | {}",
                now.saturating_sub(rule.first) / DAY_MS,
                crate::words::neutralize(&rule.text)
            )
        })
        .collect();
    Some(format!(
        "<tidy>\nTidy-up for {month}. Lines of the person's rules that no review saw come into play for 60 days (days since first seen | the line exactly as in <rules>):\n{}\n</tidy>",
        rows.join("\n")
    ))
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTidy {
    pub old: String,
    #[serde(default)]
    pub new: String,
    #[serde(default)]
    pub reason: String,
}

fn own_lines(text: &str) -> Vec<&str> {
    text.trim_end_matches('\n').split('\n').collect()
}

fn at_line_edges(text: &str, old: &str) -> Option<(usize, usize)> {
    let at = text.find(old)?;
    let starts = at == 0 || text[..at].ends_with('\n');
    let end = at + old.len();
    let ends = end == text.len() || text[end..].starts_with('\n');
    (starts && ends).then(|| {
        (
            text[..at].matches('\n').count(),
            old.matches('\n').count() + 1,
        )
    })
}

fn kept_in_order<'a>(old: &[&'a str], new: &[&str]) -> Option<Vec<&'a str>> {
    let mut at = 0;
    let mut dropped = Vec::new();
    for line in old {
        if new.get(at) == Some(line) {
            at += 1;
        } else {
            dropped.push(*line);
        }
    }
    (at == new.len()).then_some(dropped)
}

pub struct Planning<'a> {
    pub home: &'a Path,
    pub text: &'a str,
    pub uncited: &'a [Uncited],
    pub month: &'a str,
    pub review: u32,
    pub first_index: usize,
}

pub fn items(raw: &[RawTidy], planning: &Planning) -> (Vec<Proposal>, Vec<String>) {
    let mut made: Vec<Proposal> = Vec::new();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut dropped = Vec::new();
    for each in raw {
        if made.len() == MOST_ITEMS {
            dropped.push(format!("tidy-up: more than {MOST_ITEMS} items"));
            continue;
        }
        match item(each, planning, made.len(), &spans) {
            Ok((proposal, span)) => {
                spans.push(span);
                made.push(proposal);
            }
            Err(reason) => {
                dropped.push(format!("tidy-up “{}”: {reason}", cap(each.old.trim(), 40)))
            }
        }
    }
    (made, dropped)
}

fn item(
    raw: &RawTidy,
    planning: &Planning,
    index: usize,
    spans: &[(usize, usize)],
) -> Result<(Proposal, (usize, usize)), String> {
    let old = raw.old.trim_end_matches('\n');
    let new = raw.new.trim_end_matches('\n');
    if old.trim().is_empty() {
        return Err("it names no lines".to_owned());
    }
    if has_secret(new) || has_secret(&raw.reason) {
        return Err("it has text shaped like a credential".to_owned());
    }
    if planning.text.matches(old).count() != 1 {
        return Err("those lines aren't in your rules exactly once".to_owned());
    }
    let (start, count) =
        at_line_edges(planning.text, old).ok_or("it doesn't start and end at line edges")?;
    if spans
        .iter()
        .any(|(from, length)| start < from + length && *from < start + count)
    {
        return Err("it overlaps another item".to_owned());
    }
    let old_lines = own_lines(old);
    let new_lines: Vec<&str> = if new.is_empty() {
        Vec::new()
    } else {
        own_lines(new)
    };
    let removed = kept_in_order(&old_lines, &new_lines)
        .ok_or("what it keeps isn't some of those lines, unchanged and in order")?;
    let gone: Vec<&str> = removed
        .iter()
        .copied()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if gone.is_empty() {
        return Err("it removes nothing".to_owned());
    }
    for line in &gone {
        let key = rule_key(line);
        if !planning.uncited.iter().any(|rule| rule.key == key) {
            return Err(
                "it removes a line that came into play in the last 60 days, or isn't a rule line"
                    .to_owned(),
            );
        }
    }
    let first = planning
        .uncited
        .iter()
        .find(|rule| rule.key == rule_key(gone[0]))
        .ok_or("it removes a line that isn't tracked")?;
    let after = planning.text.replacen(old, new, 1);
    let path = rules_path(planning.home);
    safe_path(planning.home, &path)?;
    let merge = !new.is_empty();
    let reason = cap(raw.reason.trim(), REASON_LIMIT);
    let title = if merge {
        format!("Trim {} lines from a group of rules", gone.len())
    } else if gone.len() == 1 {
        format!("Retire “{}”", cap(&plain(gone[0]), 50))
    } else {
        format!("Retire {} rules", gone.len())
    };
    Ok((
        Proposal {
            id: format!("r{}-{}", planning.review, planning.first_index + index + 1),
            review: planning.review,
            title,
            why: if reason.is_empty() {
                "No review saw these come into play for 60 days.".to_owned()
            } else {
                reason.clone()
            },
            kind: ProposalKind::Tidy,
            scope: shown_path(planning.home, &path),
            quotes: Vec::new(),
            days: 0,
            change: Change::Edit(Edit {
                path: path.display().to_string(),
                old: old.to_owned(),
                new: new.to_owned(),
            }),
            target_hash: fingerprint(planning.text),
            size: Some(after.chars().count() as u32),
            budget: Some(RULES_BUDGET),
            evidence: None,
            observations: None,
            row: None,
            usage: None,
            research: None,
            idea: None,
            tidy: Some(TidyNote {
                month: planning.month.to_owned(),
                merge,
                reason,
                last_cited: first.last_cited.map(mozaic_wit_json::U64),
            }),
            revises: None,
            impact: None,
        },
        (start, count),
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Removed {
    pub after: Option<String>,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Archived {
    pub id: String,
    pub at: u64,
    pub path: String,
    pub removed: Vec<Removed>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Archive {
    pub month: String,
    pub items: Vec<Archived>,
}

pub fn archive_item(before: &str, edit: &Edit, id: &str, at: u64) -> Option<Archived> {
    let old = edit.old.trim_end_matches('\n');
    let new = edit.new.trim_end_matches('\n');
    let new_lines: Vec<&str> = if new.is_empty() {
        Vec::new()
    } else {
        own_lines(new)
    };
    let start = at_line_edges(before, old)?.0;
    let every: Vec<&str> = before.split('\n').collect();
    let old_lines = own_lines(old);
    let mut removed = Vec::new();
    let mut kept = 0;
    for (offset, line) in old_lines.iter().enumerate() {
        if new_lines.get(kept) == Some(line) {
            kept += 1;
            continue;
        }
        let at = start + offset;
        let after = at
            .checked_sub(1)
            .and_then(|prior| every.get(prior))
            .map(|line| (*line).to_owned());
        removed.push(Removed {
            after,
            line: (*line).to_owned(),
        });
    }
    Some(Archived {
        id: id.to_owned(),
        at,
        path: edit.path.clone(),
        removed,
    })
}

pub fn put_back_said(lines: usize, file: &str) -> String {
    match lines {
        0 | 1 => format!("Put it back in {file}"),
        lines => format!("Put {lines} lines back in {file}"),
    }
}

pub fn put_back(text: &str, archived: &Archived) -> (String, usize) {
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let trailing = lines.last().is_some_and(String::is_empty);
    if trailing {
        lines.pop();
    }
    let mut restored = 0;
    for removed in &archived.removed {
        if removed.line.trim().is_empty() || lines.contains(&removed.line) {
            continue;
        }
        let at = match &removed.after {
            None => 0,
            Some(prior) => lines
                .iter()
                .rposition(|line| line.trim_end() == prior.trim_end())
                .map_or(lines.len(), |found| found + 1),
        };
        lines.insert(at, removed.line.clone());
        restored += 1;
    }
    let mut joined = lines.join("\n");
    if trailing || !joined.is_empty() {
        joined.push('\n');
    }
    (joined, restored)
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_tune::Kept;

    const DAY: u64 = DAY_MS;

    fn at(year: i64, month: i64, day: i64) -> u64 {
        let shifted_year = year - i64::from(month <= 2);
        let era = shifted_year.div_euclid(400);
        let year_of_era = shifted_year.rem_euclid(400);
        let month_index = if month > 2 { month - 3 } else { month + 9 };
        let day_of_year = (153 * month_index + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        ((era * 146_097 + day_of_era - 719_468) as u64) * DAY + 3_600_000
    }

    #[test]
    fn the_window_opens_on_the_first_friday_of_a_month_and_stays_open_six_days() {
        assert_eq!(window_month(at(2026, 12, 4)).as_deref(), Some("2026-12"));
        assert_eq!(window_month(at(2026, 12, 10)).as_deref(), Some("2026-12"));
        assert_eq!(window_month(at(2026, 12, 3)), None);
        assert_eq!(window_month(at(2026, 12, 11)), None);
        assert_eq!(window_month(at(2026, 12, 18)), None);
        assert_eq!(window_month(at(2027, 1, 1)).as_deref(), Some("2027-01"));
        assert_eq!(window_month(at(2026, 2, 6)).as_deref(), Some("2026-02"));
        assert_eq!(window_month(at(2026, 2, 5)), None);
        assert_eq!(window_month(at(2026, 7, 3)).as_deref(), Some("2026-07"));
        assert_eq!(window_month(at(2026, 7, 2)), None);
    }

    #[test]
    fn a_month_is_tidied_once_and_the_next_month_is_due_again() {
        let friday = at(2026, 12, 4);
        assert_eq!(due_month(friday, None).as_deref(), Some("2026-12"));
        assert_eq!(due_month(friday, Some("2026-12")), None);
        assert_eq!(
            due_month(at(2027, 1, 1), Some("2026-12")).as_deref(),
            Some("2027-01")
        );
    }

    #[test]
    fn tracking_covers_sixty_days_only_when_it_began_that_long_ago_and_a_review_read_in_the_last_fortnight()
     {
        let now = 100 * DAY;
        assert!(covered(Some(40 * DAY), Some(95 * DAY), now));
        assert!(!covered(Some(41 * DAY), Some(95 * DAY), now));
        assert!(!covered(Some(40 * DAY), Some(85 * DAY), now));
        assert!(!covered(None, None, now));
    }

    fn read(lines: &[&str], cited: &[&str], tidied: Option<&str>) -> RulesRead {
        RulesRead {
            seen: lines.iter().map(|line| reference(line)).collect(),
            cited: cited.iter().map(|line| reference(line)).collect(),
            tidied: tidied.map(str::to_owned),
        }
    }

    #[test]
    fn rules_are_the_lines_that_say_something_not_headings_fences_or_rules_of_the_page() {
        let text = "# Rules\n\n- one\n---\n```\n- code\n```\ntwo\n<!-- hidden -->\n";
        let found: Vec<(usize, String)> = rules_of(text)
            .into_iter()
            .map(|rule| (rule.line, rule.text))
            .collect();
        assert_eq!(found, vec![(2, "- one".to_owned()), (7, "two".to_owned())]);
    }

    #[test]
    fn a_ledger_dates_a_rule_from_when_it_was_first_seen_and_forgets_rules_that_are_gone() {
        let mut ledger = Ledger::default();
        ledger.note(read(&["- a", "- b"], &[], None), 10 * DAY);
        ledger.note(read(&["- a", "- c"], &["- a"], None), 12 * DAY);
        let lines = ledger.lines();
        assert_eq!(lines.len(), 2);
        let a = lines.iter().find(|line| line.excerpt == "- a").unwrap();
        assert_eq!(
            (a.first.0, a.last_cited.map(|at| at.0), a.cited),
            (10 * DAY, Some(12 * DAY), 1)
        );
        let c = lines.iter().find(|line| line.excerpt == "- c").unwrap();
        assert_eq!(c.first.0, 12 * DAY);
        assert_eq!(c.last_cited, None);
        assert_eq!(ledger.since(), Some(10 * DAY));
    }

    #[test]
    fn tracking_starts_again_after_a_gap_of_more_than_a_fortnight_between_reviews() {
        let mut ledger = Ledger::default();
        ledger.note(read(&["- a"], &[], None), 10 * DAY);
        ledger.note(read(&["- a"], &[], None), 24 * DAY);
        assert_eq!(ledger.since(), Some(10 * DAY));
        ledger.note(read(&["- a"], &[], None), 24 * DAY + 14 * DAY + 1);
        assert_eq!(ledger.since(), Some(38 * DAY + 1));
        assert_eq!(ledger.noted(), Some(38 * DAY + 1));
    }

    #[test]
    fn the_month_a_tidy_up_ran_for_is_kept() {
        let mut ledger = Ledger::default();
        ledger.note(read(&[], &[], Some("2026-12")), 1);
        ledger.note(read(&[], &[], None), 2);
        assert_eq!(ledger.tidied().as_deref(), Some("2026-12"));
    }

    fn moments() -> Vec<Kept> {
        vec![Kept {
            id: 3,
            moment: crate::mozaic_tune::Moment {
                kind: crate::mozaic_tune::MomentKind::Prompt,
                terminal: "t".to_owned(),
                folder: None,
                turn: 1,
                at: U64(1),
                words: "w".to_owned(),
                before: None,
                marks: Vec::new(),
            },
        }]
    }

    const RULES: &str = "# Rules\n- Never force-push to the main branch.\n- Always run the linter before committing.\n- Prefer small commits over big ones.\n";

    fn citation(quote: &str, moments: &[u32]) -> RawCitation {
        RawCitation {
            quote: quote.to_owned(),
            moments: moments.to_vec(),
        }
    }

    #[test]
    fn a_citation_names_one_rule_line_with_at_least_twenty_characters_and_a_moment_of_the_review() {
        let asked = [
            citation("never force-push to the main", &[3]),
            citation("run the linter", &[3]),
            citation("Prefer small commits over big ones", &[9]),
            citation("the", &[3]),
            citation("Always run the linter before committing.", &[]),
            citation("Never force-push to the main branch.", &[3]),
        ];
        let (found, dropped) = cited(&asked, RULES, &moments());
        assert_eq!(found.len(), 1);
        assert!(found[0].excerpt.starts_with("- Never force-push"));
        assert_eq!(dropped.len(), 4);
    }

    #[test]
    fn a_quote_found_on_two_lines_cites_neither() {
        let text =
            "- Always run the linter before committing.\n- Always run the linter before pushing.\n";
        let (found, dropped) = cited(
            &[citation("Always run the linter before", &[3])],
            text,
            &moments(),
        );
        assert!(found.is_empty());
        assert!(dropped[0].contains("more than one"));
    }

    fn tracked(text: &str, first: u64, cited: &[(&str, u64)]) -> Vec<RuleLine> {
        rules_of(text)
            .iter()
            .map(|rule| RuleLine {
                key: rule_key(&rule.text),
                excerpt: cap(&rule.text, 80),
                first: U64(first),
                last_cited: cited
                    .iter()
                    .find(|(line, _)| *line == rule.text)
                    .map(|(_, at)| U64(*at)),
                cited: 0,
            })
            .collect()
    }

    #[test]
    fn a_rule_is_uncited_only_when_it_is_sixty_days_old_and_was_not_cited_in_sixty_days() {
        let now = 200 * DAY;
        let held = tracked(
            RULES,
            100 * DAY,
            &[("- Always run the linter before committing.", 150 * DAY)],
        );
        let found = uncited(RULES, &held, now);
        let texts: Vec<&str> = found.iter().map(|rule| rule.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "- Never force-push to the main branch.",
                "- Prefer small commits over big ones."
            ]
        );
        assert!(uncited(RULES, &tracked(RULES, 150 * DAY, &[]), now).is_empty());
        let edge = |at| {
            tracked(
                RULES,
                100 * DAY,
                &[("- Never force-push to the main branch.", at)],
            )
        };
        assert_eq!(uncited(RULES, &edge(140 * DAY), now).len(), 3);
        assert_eq!(uncited(RULES, &edge(141 * DAY), now).len(), 2);
        assert!(uncited(RULES, &[], now).is_empty());
    }

    fn planning<'a>(home: &'a Path, uncited: &'a [Uncited]) -> Planning<'a> {
        Planning {
            home,
            text: RULES,
            uncited,
            month: "2026-12",
            review: 7,
            first_index: 2,
        }
    }

    fn all_uncited() -> Vec<Uncited> {
        uncited(RULES, &tracked(RULES, 0, &[]), 100 * DAY)
    }

    fn ask(old: &str, new: &str) -> RawTidy {
        RawTidy {
            old: old.to_owned(),
            new: new.to_owned(),
            reason: "Nobody needed it.".to_owned(),
        }
    }

    #[test]
    fn a_rule_uncited_for_sixty_days_can_be_retired_and_the_card_says_when_it_was_last_needed() {
        let home = tempfile::tempdir().unwrap();
        let uncited = all_uncited();
        let (made, dropped) = items(
            &[ask("- Prefer small commits over big ones.", "")],
            &planning(home.path(), &uncited),
        );
        assert!(dropped.is_empty(), "{dropped:?}");
        let tidy = &made[0];
        assert_eq!(tidy.id, "r7-3");
        assert_eq!(tidy.kind, ProposalKind::Tidy);
        assert!(tidy.title.starts_with("Retire “Prefer small"));
        let note = tidy.tidy.as_ref().unwrap();
        assert_eq!((note.month.as_str(), note.merge), ("2026-12", false));
        assert!(tidy.size.unwrap() < RULES.chars().count() as u32);
    }

    #[test]
    fn a_merge_keeps_some_of_the_lines_unchanged_and_in_order_and_never_adds_text() {
        let home = tempfile::tempdir().unwrap();
        let uncited = all_uncited();
        let old =
            "- Always run the linter before committing.\n- Prefer small commits over big ones.";
        let (made, dropped) = items(
            &[ask(old, "- Always run the linter before committing.")],
            &planning(home.path(), &uncited),
        );
        assert!(dropped.is_empty(), "{dropped:?}");
        assert!(made[0].tidy.as_ref().unwrap().merge);
        assert_eq!(made[0].title, "Trim 1 lines from a group of rules");
        let (made, dropped) = items(
            &[
                ask(old, "- Always lint, then commit small."),
                ask(
                    old,
                    "- Prefer small commits over big ones.\n- Always run the linter before committing.",
                ),
                ask(old, old),
            ],
            &planning(home.path(), &uncited),
        );
        assert!(made.is_empty());
        assert_eq!(dropped.len(), 3);
    }

    #[test]
    fn a_line_that_came_into_play_or_is_not_there_exactly_once_or_is_a_heading_cannot_be_removed() {
        let home = tempfile::tempdir().unwrap();
        let held = tracked(
            RULES,
            0,
            &[("- Never force-push to the main branch.", 90 * DAY)],
        );
        let uncited = uncited(RULES, &held, 100 * DAY);
        let (made, dropped) = items(
            &[
                ask("- Never force-push to the main branch.", ""),
                ask("- Never force-push", ""),
                ask("- A rule that is not there.", ""),
                ask("# Rules", ""),
                ask("", ""),
            ],
            &planning(home.path(), &uncited),
        );
        assert!(made.is_empty(), "{made:?}");
        assert_eq!(dropped.len(), 5);
    }

    #[test]
    fn two_items_cannot_cover_the_same_line_and_at_most_eight_are_made() {
        let home = tempfile::tempdir().unwrap();
        let uncited = all_uncited();
        let (made, dropped) = items(
            &[
                ask("- Prefer small commits over big ones.", ""),
                ask(
                    "- Always run the linter before committing.\n- Prefer small commits over big ones.",
                    "- Always run the linter before committing.",
                ),
            ],
            &planning(home.path(), &uncited),
        );
        assert_eq!(made.len(), 1);
        assert!(dropped[0].contains("overlaps"));
    }

    #[test]
    fn what_a_retirement_removed_goes_back_after_the_line_it_followed_even_when_the_file_changed() {
        let edit = Edit {
            path: "p".to_owned(),
            old: "- Always run the linter before committing.".to_owned(),
            new: String::new(),
        };
        let archived = archive_item(RULES, &edit, "r7-3", 5).unwrap();
        assert_eq!(archived.removed.len(), 1);
        assert_eq!(
            archived.removed[0].after.as_deref(),
            Some("- Never force-push to the main branch.")
        );
        let now = "# Rules\n- Something new at the top.\n- Never force-push to the main branch.\n- Prefer small commits over big ones.\n";
        let (back, restored) = put_back(now, &archived);
        assert_eq!(restored, 1);
        assert_eq!(
            back,
            "# Rules\n- Something new at the top.\n- Never force-push to the main branch.\n- Always run the linter before committing.\n- Prefer small commits over big ones.\n"
        );
        let (again, restored) = put_back(&back, &archived);
        assert_eq!((again.as_str(), restored), (back.as_str(), 0));
    }

    #[test]
    fn undo_names_the_file_and_counts_the_lines_when_there_are_several() {
        assert_eq!(put_back_said(1, "CLAUDE.md"), "Put it back in CLAUDE.md");
        assert_eq!(
            put_back_said(3, "CLAUDE.md"),
            "Put 3 lines back in CLAUDE.md"
        );
    }

    #[test]
    fn a_retired_rule_title_drops_its_list_marker() {
        assert_eq!(plain("- Prefer tabs."), "Prefer tabs.");
        assert_eq!(plain("* Prefer tabs."), "Prefer tabs.");
        assert_eq!(plain("-flag stays"), "-flag stays");
        assert_eq!(plain("Prefer tabs."), "Prefer tabs.");
    }

    #[test]
    fn a_removed_first_line_goes_back_to_the_top_and_one_whose_neighbour_is_gone_goes_to_the_end() {
        let edit = Edit {
            path: "p".to_owned(),
            old: "# Rules".to_owned(),
            new: String::new(),
        };
        let top = archive_item(
            "- a\n- b\n",
            &Edit {
                old: "- a".to_owned(),
                ..edit.clone()
            },
            "x",
            1,
        )
        .unwrap();
        assert_eq!(top.removed[0].after, None);
        assert_eq!(put_back("- b\n", &top).0, "- a\n- b\n");
        let lost = Archived {
            removed: vec![Removed {
                after: Some("- gone".to_owned()),
                line: "- a".to_owned(),
            }],
            ..top
        };
        assert_eq!(put_back("- b\n", &lost).0, "- b\n- a\n");
    }

    #[test]
    fn a_merge_puts_back_only_the_lines_it_took_out_in_their_places() {
        let old =
            "- Always run the linter before committing.\n- Prefer small commits over big ones.";
        let edit = Edit {
            path: "p".to_owned(),
            old: old.to_owned(),
            new: "- Prefer small commits over big ones.".to_owned(),
        };
        let archived = archive_item(RULES, &edit, "r7-3", 5).unwrap();
        assert_eq!(archived.removed.len(), 1);
        let merged = RULES.replacen(old, &edit.new, 1);
        assert_eq!(put_back(&merged, &archived).0, RULES);
    }

    #[test]
    fn the_prompt_section_lists_uncited_lines_with_their_age_and_none_when_there_are_none() {
        assert!(section(&[], "2026-12", 0).is_none());
        let text = section(&all_uncited(), "2026-12", 100 * DAY).unwrap();
        assert!(text.starts_with("<tidy>\nTidy-up for 2026-12."));
        assert!(text.contains("100 days | - Prefer small commits over big ones."));
    }
}
