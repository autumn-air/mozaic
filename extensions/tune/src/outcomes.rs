use serde::Deserialize;

use crate::checks::{DAY_MS, RawQuote, UNDO_MS, quotes_of};
use crate::mozaic_tune::{
    Held, Judging, Kept, Outcome, OutcomeWord, ProposalKind, Quote, TuneUpOutcome, TuneUpState,
};
use crate::words::{cap, has_secret, neutralize};

pub const MOST_JUDGED: usize = 20;
pub const KEPT_OUTCOMES: usize = 4;
pub const CROWDED_WITHIN_MS: u64 = 7 * DAY_MS;
const REASON_LIMIT: usize = 240;
const TEXT_LIMIT: usize = 300;
const QUIET: &str = "Nothing in your words showed it either way, so it can't be told.";
const CROWDED: &str =
    "Other changes landed within 7 days of it, so its effect can't be told apart.";

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawOutcome {
    pub id: String,
    pub verdict: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub quotes: Vec<RawQuote>,
}

pub fn word_name(word: OutcomeWord) -> &'static str {
    match word {
        OutcomeWord::Helped => "helped",
        OutcomeWord::Hurt => "hurt",
        OutcomeWord::NoObservedEffect => "no-observed-effect",
        OutcomeWord::Confounded => "confounded",
    }
}

fn word_named(name: &str) -> Option<OutcomeWord> {
    match name.trim() {
        "helped" => Some(OutcomeWord::Helped),
        "hurt" => Some(OutcomeWord::Hurt),
        "no-observed-effect" => Some(OutcomeWord::NoObservedEffect),
        "confounded" => Some(OutcomeWord::Confounded),
        _ => None,
    }
}

pub fn revisable(before: &[OutcomeWord]) -> bool {
    matches!(
        before,
        [.., OutcomeWord::Hurt]
            | [
                ..,
                OutcomeWord::NoObservedEffect,
                OutcomeWord::NoObservedEffect
            ]
    )
}

fn judgeable(kind: ProposalKind) -> bool {
    !matches!(kind, ProposalKind::Task | ProposalKind::Tidy)
}

fn applied_at(held: &Held) -> Option<u64> {
    match &held.state {
        TuneUpState::Applied(applied) => Some(applied.at.0),
        _ => None,
    }
}

fn outcomes_of(held: &Held) -> &[Outcome] {
    held.outcomes.as_deref().unwrap_or(&[])
}

pub fn is_due(held: &Held, now: u64) -> bool {
    let Some(at) = applied_at(held).filter(|_| judgeable(held.proposal.kind)) else {
        return false;
    };
    let since = outcomes_of(held).last().map_or(at, |last| last.at.0);
    now.saturating_sub(since) >= UNDO_MS
}

#[cfg(feature = "folds")]
pub fn judging(held: &[Held], now: u64) -> Vec<Judging> {
    let mut due: Vec<(&Held, u64)> = held
        .iter()
        .filter(|each| is_due(each, now))
        .filter_map(|each| applied_at(each).map(|at| (each, at)))
        .collect();
    due.sort_by_key(|(_, at)| *at);
    due.truncate(MOST_JUDGED);
    due.into_iter()
        .map(|(each, at)| {
            let before: Vec<OutcomeWord> = outcomes_of(each)
                .iter()
                .map(|outcome| outcome.verdict)
                .collect();
            Judging {
                id: each.proposal.id.clone(),
                title: each.proposal.title.clone(),
                kind: each.proposal.kind,
                text: cap(
                    &crate::checks::change_text(&each.proposal.change),
                    TEXT_LIMIT,
                ),
                applied: mozaic_wit_json::U64(at),
                age_days: (now.saturating_sub(at) / DAY_MS) as u32,
                crowded: crowded(held, each, at),
                revisable: revisable(&before),
                before,
            }
        })
        .collect()
}

#[cfg(feature = "folds")]
fn crowded(held: &[Held], this: &Held, at: u64) -> bool {
    held.iter()
        .filter(|other| other.proposal.id != this.proposal.id && judgeable(other.proposal.kind))
        .filter_map(applied_at)
        .any(|other| other.abs_diff(at) <= CROWDED_WITHIN_MS)
}

#[cfg(feature = "folds")]
pub fn remember(held: &mut Held, outcome: Outcome) {
    let kept = held.outcomes.get_or_insert_with(Vec::new);
    match kept.iter_mut().find(|each| each.review == outcome.review) {
        Some(same) => *same = outcome,
        None => kept.push(outcome),
    }
    if kept.len() > KEPT_OUTCOMES {
        kept.remove(0);
    }
}

#[cfg(feature = "reactor")]
pub fn section(due: &[Judging]) -> Option<String> {
    if due.is_empty() {
        return None;
    }
    let rows: Vec<String> = due
        .iter()
        .map(|row| {
            let earlier = if row.before.is_empty() {
                "none yet".to_owned()
            } else {
                row.before
                    .iter()
                    .map(|word| word_name(*word))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            format!(
                "{} | {} | accepted {} days ago | {}| earlier verdicts: {earlier} | {}",
                row.id,
                neutralize(&row.title),
                row.age_days,
                if row.crowded {
                    "other changes landed within 7 days | "
                } else {
                    ""
                },
                neutralize(&row.text.replace('\n', " / "))
            )
        })
        .collect();
    Some(format!(
        "<outcomes>\nAccepted tune-ups due a verdict (id | title | age | earlier verdicts | the change):\n{}\n</outcomes>",
        rows.join("\n")
    ))
}

pub fn checked(
    raw: &[RawOutcome],
    due: &[Judging],
    moments: &[Kept],
    review: u32,
    at: u64,
) -> (Vec<TuneUpOutcome>, Vec<String>) {
    let mut dropped = Vec::new();
    for each in raw {
        if !due.iter().any(|row| row.id == each.id) {
            dropped.push(format!("verdict for {}: it isn't due one", each.id));
        }
    }
    let made = due
        .iter()
        .map(|row| {
            let asked = raw.iter().find(|each| each.id == row.id);
            let (verdict, reason, quotes) = decided(row, asked, moments, &mut dropped);
            TuneUpOutcome {
                id: row.id.clone(),
                outcome: Outcome {
                    review,
                    at: mozaic_wit_json::U64(at),
                    verdict,
                    reason,
                    quotes,
                },
            }
        })
        .collect();
    (made, dropped)
}

fn decided(
    row: &Judging,
    asked: Option<&RawOutcome>,
    moments: &[Kept],
    dropped: &mut Vec<String>,
) -> (OutcomeWord, String, Vec<Quote>) {
    if row.crowded {
        return (OutcomeWord::Confounded, CROWDED.to_owned(), Vec::new());
    }
    let Some(asked) = asked else {
        return (OutcomeWord::Confounded, QUIET.to_owned(), Vec::new());
    };
    let reason = cap(asked.reason.trim(), REASON_LIMIT);
    if has_secret(&reason) {
        dropped.push(format!(
            "verdict for {}: its reason has text shaped like a credential",
            row.title
        ));
        return (OutcomeWord::Confounded, QUIET.to_owned(), Vec::new());
    }
    let quotes: Vec<Quote> = quotes_of(&asked.quotes, moments)
        .into_iter()
        .filter(|quote| quote.verified)
        .take(crate::ledger::MOST_QUOTES)
        .collect();
    match word_named(&asked.verdict) {
        Some(OutcomeWord::Confounded) => (
            OutcomeWord::Confounded,
            non_empty(reason, "Too few sessions to tell."),
            Vec::new(),
        ),
        Some(word @ (OutcomeWord::Helped | OutcomeWord::Hurt)) if !quotes.is_empty() => {
            (word, non_empty(reason, QUIET), quotes)
        }
        Some(OutcomeWord::Helped | OutcomeWord::Hurt) => {
            dropped.push(format!(
                "verdict for {}: none of its quotes is in your words, so it counts as can't tell",
                row.title
            ));
            (OutcomeWord::Confounded, QUIET.to_owned(), Vec::new())
        }
        Some(OutcomeWord::NoObservedEffect) if !quotes.is_empty() => (
            OutcomeWord::NoObservedEffect,
            non_empty(reason, QUIET),
            quotes,
        ),
        Some(OutcomeWord::NoObservedEffect) => {
            dropped.push(format!(
                "verdict for {}: none of its quotes is in your words, so it counts as can't tell",
                row.title
            ));
            (OutcomeWord::Confounded, QUIET.to_owned(), Vec::new())
        }
        None => {
            dropped.push(format!(
                "verdict for {}: `{}` isn't a verdict",
                row.title, asked.verdict
            ));
            (OutcomeWord::Confounded, QUIET.to_owned(), Vec::new())
        }
    }
}

fn non_empty(text: String, fallback: &str) -> String {
    if text.is_empty() {
        fallback.to_owned()
    } else {
        text
    }
}

pub fn word_label(word: OutcomeWord) -> &'static str {
    match word {
        OutcomeWord::Helped => "Helped",
        OutcomeWord::Hurt => "Hurt",
        OutcomeWord::NoObservedEffect => "No effect seen",
        OutcomeWord::Confounded => "Can't tell",
    }
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_tune::{Applied, Moment, MomentKind, Proposal};

    const DAY: u64 = DAY_MS;

    fn moment(id: u32, words: &str, at: u64) -> Kept {
        Kept {
            id,
            moment: Moment {
                kind: MomentKind::Prompt,
                terminal: "t".to_owned(),
                folder: Some("/work/acme".to_owned()),
                turn: 1,
                at: U64(at),
                words: words.to_owned(),
                before: None,
                marks: Vec::new(),
            },
        }
    }

    fn held(id: &str, applied: u64, outcomes: Vec<Outcome>) -> Held {
        Held {
            proposal: Proposal {
                id: id.to_owned(),
                review: 1,
                title: format!("Title {id}"),
                why: "w".to_owned(),
                kind: ProposalKind::Rule,
                scope: "s".to_owned(),
                quotes: Vec::new(),
                days: 0,
                change: crate::mozaic_tune::Change::Edit(crate::mozaic_tune::Edit {
                    path: "p".to_owned(),
                    old: String::new(),
                    new: format!("- rule {id}"),
                }),
                target_hash: String::new(),
                size: None,
                budget: None,
                evidence: None,
                observations: None,
                row: None,
                usage: None,
                research: None,
                idea: None,
                tidy: None,
                revises: None,
                impact: None,
            },
            state: TuneUpState::Applied(Applied {
                at: U64(applied),
                files: Vec::new(),
                setting: None,
                archive: None,
            }),
            revision: None,
            outcomes: Some(outcomes).filter(|each| !each.is_empty()),
        }
    }

    fn outcome(verdict: OutcomeWord, at: u64) -> Outcome {
        Outcome {
            review: 1,
            at: U64(at),
            verdict,
            reason: "r".to_owned(),
            quotes: Vec::new(),
        }
    }

    fn row(id: &str, crowded: bool) -> Judging {
        Judging {
            id: id.to_owned(),
            title: format!("Title {id}"),
            kind: ProposalKind::Rule,
            text: "t".to_owned(),
            applied: U64(0),
            age_days: 30,
            before: Vec::new(),
            crowded,
            revisable: false,
        }
    }

    fn raw(id: &str, verdict: &str, words: &str) -> RawOutcome {
        RawOutcome {
            id: id.to_owned(),
            verdict: verdict.to_owned(),
            reason: "It stopped.".to_owned(),
            quotes: vec![RawQuote {
                moment: 1,
                words: words.to_owned(),
            }],
        }
    }

    #[test]
    fn a_tune_up_is_due_a_verdict_thirty_days_after_you_accepted_it_and_again_thirty_days_after_each_verdict()
     {
        let fresh = held("r1-1", 10 * DAY, Vec::new());
        assert!(!is_due(&fresh, 40 * DAY - 1));
        assert!(is_due(&fresh, 40 * DAY));
        let judged = held(
            "r1-1",
            10 * DAY,
            vec![outcome(OutcomeWord::NoObservedEffect, 41 * DAY)],
        );
        assert!(!is_due(&judged, 70 * DAY));
        assert!(is_due(&judged, 71 * DAY));
    }

    #[test]
    fn a_task_a_tidy_up_item_and_a_tune_up_not_accepted_are_never_judged() {
        let mut task = held("r1-1", 0, Vec::new());
        task.proposal.kind = ProposalKind::Task;
        let mut tidy = held("r1-2", 0, Vec::new());
        tidy.proposal.kind = ProposalKind::Tidy;
        let mut open = held("r1-3", 0, Vec::new());
        open.state = TuneUpState::Open;
        for each in [task, tidy, open] {
            assert!(!is_due(&each, 100 * DAY));
        }
    }

    #[test]
    fn a_hurt_verdict_or_two_with_no_effect_in_a_row_makes_a_tune_up_revisable() {
        use OutcomeWord::*;
        assert!(revisable(&[Hurt]));
        assert!(revisable(&[Helped, Hurt]));
        assert!(revisable(&[NoObservedEffect, NoObservedEffect]));
        assert!(!revisable(&[NoObservedEffect]));
        assert!(!revisable(&[NoObservedEffect, Helped, NoObservedEffect]));
        assert!(!revisable(&[Hurt, Helped]));
        assert!(!revisable(&[]));
    }

    #[test]
    fn a_tune_up_with_another_change_within_seven_days_is_marked_crowded_and_one_far_away_is_not() {
        let held = [
            held("r1-1", 10 * DAY, Vec::new()),
            held("r1-2", 16 * DAY, Vec::new()),
            held("r1-3", 60 * DAY, Vec::new()),
        ];
        let rows = judging(&held, 100 * DAY);
        let crowded = |id: &str| rows.iter().find(|row| row.id == id).unwrap().crowded;
        assert!(crowded("r1-1") && crowded("r1-2"));
        assert!(!crowded("r1-3"));
    }

    #[test]
    fn the_oldest_twenty_due_are_listed_and_the_row_says_what_earlier_reviews_said() {
        let mut all: Vec<Held> = (0..25)
            .map(|n| held(&format!("r{n}-1"), (n as u64) * 10 * DAY, Vec::new()))
            .collect();
        all.push(held(
            "old",
            0,
            vec![outcome(OutcomeWord::NoObservedEffect, 31 * DAY)],
        ));
        let rows = judging(&all, 1000 * DAY);
        assert_eq!(rows.len(), MOST_JUDGED);
        let old = rows.iter().find(|row| row.id == "old").unwrap();
        assert_eq!(old.before, vec![OutcomeWord::NoObservedEffect]);
    }

    #[test]
    fn a_verdict_you_can_back_with_your_words_stands_and_one_you_cannot_is_cant_tell() {
        let moments = [moment(1, "that rule stopped the restarts, thanks", 5)];
        let due = [row("a", false), row("b", false), row("c", false)];
        let asked = [
            raw("a", "helped", "stopped the restarts"),
            raw("b", "hurt", "words I never said"),
            raw("c", "no-observed-effect", "stopped the restarts"),
        ];
        let (made, dropped) = checked(&asked, &due, &moments, 4, 99);
        let word = |id: &str| made.iter().find(|each| each.id == id).unwrap();
        assert_eq!(word("a").outcome.verdict, OutcomeWord::Helped);
        assert_eq!(word("a").outcome.quotes.len(), 1);
        assert_eq!(word("b").outcome.verdict, OutcomeWord::Confounded);
        assert_eq!(word("c").outcome.verdict, OutcomeWord::NoObservedEffect);
        assert_eq!(word("a").outcome.review, 4);
        assert_eq!(dropped.len(), 1);
    }

    #[test]
    fn a_tune_up_the_reviewer_said_nothing_about_is_cant_tell() {
        let (made, _) = checked(&[], &[row("a", false)], &[], 1, 1);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].outcome.verdict, OutcomeWord::Confounded);
        assert!(made[0].outcome.quotes.is_empty());
    }

    #[test]
    fn a_no_effect_verdict_without_your_words_is_cant_tell() {
        let asked = [raw("a", "no-observed-effect", "words I never said")];
        let (made, _) = checked(&asked, &[row("a", false)], &[], 1, 1);
        assert_eq!(made[0].outcome.verdict, OutcomeWord::Confounded);
    }

    #[test]
    fn a_crowded_tune_up_is_confounded_whatever_the_reviewer_said() {
        let moments = [moment(1, "that rule stopped the restarts, thanks", 5)];
        let asked = [raw("a", "helped", "stopped the restarts")];
        let (made, _) = checked(&asked, &[row("a", true)], &moments, 1, 1);
        assert_eq!(made[0].outcome.verdict, OutcomeWord::Confounded);
    }

    #[test]
    fn a_verdict_for_something_not_due_or_not_a_verdict_is_left_out() {
        let asked = [raw("zzz", "helped", "x"), raw("a", "great", "x")];
        let (made, dropped) = checked(&asked, &[row("a", false)], &[], 1, 1);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].outcome.verdict, OutcomeWord::Confounded);
        assert_eq!(dropped.len(), 2);
    }

    #[test]
    fn a_later_verdict_from_the_same_review_replaces_the_earlier_and_only_four_are_kept() {
        let mut each = held("r1-1", 0, Vec::new());
        for review in 1..=6 {
            remember(
                &mut each,
                Outcome {
                    review,
                    ..outcome(OutcomeWord::Helped, u64::from(review))
                },
            );
        }
        remember(
            &mut each,
            Outcome {
                review: 6,
                ..outcome(OutcomeWord::Hurt, 9)
            },
        );
        let kept = each.outcomes.unwrap();
        assert_eq!(kept.len(), KEPT_OUTCOMES);
        assert_eq!(kept[0].review, 3);
        assert_eq!(kept[3].verdict, OutcomeWord::Hurt);
    }

    #[test]
    fn the_prompt_section_lists_each_tune_up_due_and_none_when_nothing_is() {
        assert!(section(&[]).is_none());
        let text = section(&[Judging {
            before: vec![OutcomeWord::NoObservedEffect],
            ..row("r1-1", false)
        }])
        .unwrap();
        assert!(text.starts_with("<outcomes>") && text.ends_with("</outcomes>"));
        assert!(text.contains("r1-1 | Title r1-1 | accepted 30 days ago"));
        assert!(text.contains("earlier verdicts: no-observed-effect"));
    }
}
