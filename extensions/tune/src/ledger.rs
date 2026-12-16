use serde::Deserialize;

use crate::checks::{DAY_MS, RawQuote, quotes_of};
use crate::mozaic_tune::{Kept, Lens, Observation, Proposal, Quote};
use crate::words::{cap, has_secret, word_set};

pub const KEPT_OBSERVATIONS: usize = 50;
pub const KEPT_DAYS: u64 = 60;
pub const MOST_PER_REVIEW: usize = 10;
pub const MOST_QUOTES: usize = 12;
const CUE_LIMIT: usize = 200;
const NOTE_LIMIT: usize = 200;
const SAME_CUE: f32 = 0.5;

#[derive(Debug, Clone, Deserialize)]
pub struct RawObservation {
    pub cue: String,
    pub lens: String,
    pub note: String,
    pub quotes: Vec<RawQuote>,
}

pub fn observed(
    raw: &[RawObservation],
    review: u32,
    at: u64,
    moments: &[Kept],
) -> (Vec<Observation>, Vec<String>) {
    let mut kept: Vec<Observation> = Vec::new();
    let mut dropped = Vec::new();
    for item in raw {
        let cue = cap(item.cue.trim(), CUE_LIMIT);
        if kept.len() == MOST_PER_REVIEW {
            dropped.push(format!(
                "observation “{cue}”: more than {MOST_PER_REVIEW} in one review"
            ));
            continue;
        }
        match observation(item, review, at, kept.len(), moments) {
            Ok(made) => kept.push(made),
            Err(reason) => dropped.push(format!("observation “{cue}”: {reason}")),
        }
    }
    (kept, dropped)
}

fn observation(
    item: &RawObservation,
    review: u32,
    at: u64,
    index: usize,
    moments: &[Kept],
) -> Result<Observation, String> {
    let cue = cap(item.cue.trim(), CUE_LIMIT);
    let note = cap(item.note.trim(), NOTE_LIMIT);
    if cue.is_empty() {
        return Err("it has no cue".to_owned());
    }
    if has_secret(&cue) || has_secret(&note) {
        return Err("it has text shaped like a credential".to_owned());
    }
    let lens = lens_named(&item.lens).ok_or_else(|| format!("`{}` isn't a lens", item.lens))?;
    let quotes: Vec<Quote> = quotes_of(&item.quotes, moments)
        .into_iter()
        .filter(|quote| quote.verified)
        .take(MOST_QUOTES)
        .collect();
    if quotes.is_empty() {
        return Err("none of its quotes is in your words".to_owned());
    }
    Ok(Observation {
        id: format!("o{review}-{}", index + 1),
        review,
        at: mozaic_wit_json::U64(at),
        cue,
        lens,
        note,
        quotes,
    })
}

fn lens_named(name: &str) -> Option<Lens> {
    match name {
        "claude" => Some(Lens::Claude),
        "project" => Some(Lens::Project),
        _ => None,
    }
}

pub fn lens_name(lens: Lens) -> &'static str {
    match lens {
        Lens::Claude => "claude",
        Lens::Project => "project",
    }
}

fn same_cue(a: &str, b: &str) -> bool {
    let (a, b) = (word_set(a), word_set(b));
    let shared = a
        .iter()
        .filter(|word| b.binary_search(word).is_ok())
        .count();
    let either = a.len() + b.len() - shared;
    either > 0 && shared as f32 / either as f32 >= SAME_CUE
}

#[cfg(feature = "folds")]
pub fn remember(kept: &mut Vec<Observation>, made: Observation, clock: u64) {
    forget_old(kept, clock);
    match kept.iter_mut().find(|held| same_cue(&held.cue, &made.cue)) {
        Some(held) => {
            held.at = made.at;
            held.note = made.note;
            for quote in made.quotes {
                if !held
                    .quotes
                    .iter()
                    .any(|had| had.moment == quote.moment && had.terminal == quote.terminal)
                {
                    held.quotes.push(quote);
                }
            }
            let over = held.quotes.len().saturating_sub(MOST_QUOTES);
            held.quotes.drain(..over);
        }
        None => kept.insert(0, made),
    }
    kept.truncate(KEPT_OBSERVATIONS);
}

#[cfg(feature = "folds")]
pub fn forget_old(kept: &mut Vec<Observation>, clock: u64) {
    let from = clock.saturating_sub(KEPT_DAYS * DAY_MS);
    kept.retain(|held| held.at.0 >= from);
}

#[cfg(feature = "folds")]
pub fn promote(kept: &mut Vec<Observation>, proposals: &[Proposal]) {
    let cited: Vec<&String> = proposals
        .iter()
        .flat_map(|proposal| proposal.observations.iter().flatten())
        .collect();
    kept.retain(|held| !cited.contains(&&held.id));
}

pub fn sessions_of(quotes: &[Quote]) -> u32 {
    let mut seen: Vec<(&str, u64)> = quotes
        .iter()
        .filter(|quote| quote.verified)
        .map(|quote| (quote.terminal.as_str(), quote.at.0 / DAY_MS))
        .collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len() as u32
}

pub fn cited(ids: &[String], known: &[Observation]) -> Vec<Observation> {
    ids.iter()
        .filter_map(|id| known.iter().find(|held| held.id == *id))
        .cloned()
        .collect()
}

pub fn carry(own: Vec<Quote>, from: &[Observation]) -> Vec<Quote> {
    let mut quotes = own;
    for held in from {
        for quote in &held.quotes {
            if quotes.len() < MOST_QUOTES
                && !quotes
                    .iter()
                    .any(|had| had.moment == quote.moment && had.terminal == quote.terminal)
            {
                quotes.push(quote.clone());
            }
        }
    }
    quotes
}

pub fn ranked(proposals: &mut [Proposal]) {
    proposals.sort_by_key(|proposal| {
        (
            crate::impact::order(proposal),
            std::cmp::Reverse(sessions_of(&proposal.quotes)),
        )
    });
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_tune::{Moment, MomentKind};

    fn moment(id: u32, terminal: &str, words: &str, at: u64) -> Kept {
        Kept {
            id,
            moment: Moment {
                kind: MomentKind::Prompt,
                terminal: terminal.to_owned(),
                folder: None,
                turn: 1,
                at: U64(at),
                words: words.to_owned(),
                before: None,
                marks: Vec::new(),
            },
        }
    }

    fn raw(cue: &str, lens: &str, moment: u32, words: &str) -> RawObservation {
        RawObservation {
            cue: cue.to_owned(),
            lens: lens.to_owned(),
            note: "twice".to_owned(),
            quotes: vec![RawQuote {
                moment,
                words: words.to_owned(),
            }],
        }
    }

    #[test]
    fn an_observation_needs_a_quote_of_your_words_and_a_lens() {
        let moments = [moment(
            1,
            "t:a",
            "stop adding docs files nobody asked for",
            5,
        )];
        let (kept, dropped) = observed(
            &[
                raw(
                    "adds docs unasked",
                    "claude",
                    1,
                    "adding docs files nobody asked",
                ),
                raw(
                    "adds docs unasked",
                    "claude",
                    1,
                    "words you never typed here",
                ),
                raw(
                    "adds docs unasked",
                    "mood",
                    1,
                    "adding docs files nobody asked",
                ),
            ],
            3,
            9,
            &moments,
        );
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].id, "o3-1");
        assert_eq!(kept[0].lens, Lens::Claude);
        assert_eq!(dropped.len(), 2);
    }

    #[cfg(feature = "folds")]
    #[test]
    fn a_cue_that_comes_back_joins_the_one_kept_and_old_ones_go_after_sixty_days() {
        let moments = [moment(
            1,
            "t:a",
            "stop adding docs files nobody asked for",
            5,
        )];
        let (first, _) = observed(
            &[raw(
                "adds docs files unasked",
                "claude",
                1,
                "adding docs files nobody asked",
            )],
            1,
            5,
            &moments,
        );
        let other = [moment(
            2,
            "t:b",
            "no more docs files please nobody asked",
            9,
        )];
        let (again, _) = observed(
            &[raw(
                "adds docs files nobody asked",
                "claude",
                2,
                "docs files please nobody",
            )],
            2,
            9,
            &other,
        );
        let mut kept = Vec::new();
        remember(&mut kept, first[0].clone(), 5);
        remember(&mut kept, again[0].clone(), 9);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].quotes.len(), 2);
        assert_eq!(sessions_of(&kept[0].quotes), 2);
        forget_old(&mut kept, 62 * DAY_MS);
        assert!(kept.is_empty());
    }
}
