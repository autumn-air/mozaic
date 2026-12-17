use crate::checks::DAY_MS;
use crate::mozaic_tune::{Counter, CounterKind, Impact, Kept, MomentKind, Proposal, Quote};

pub const WEEK_MS: u64 = 7 * DAY_MS;
pub const COUNTER_WINDOW_DAYS: u64 = 30;
pub const UNKNOWN_MOMENT_SECONDS: u32 = 60;

pub const MOMENT_SECONDS: [(MomentKind, u32); 10] = [
    (MomentKind::Prompt, 60),
    (MomentKind::SentForYou, 0),
    (MomentKind::Steered, 120),
    (MomentKind::Stopped, 180),
    (MomentKind::Denied, 30),
    (MomentKind::Answered, 30),
    (MomentKind::AnswerChanged, 45),
    (MomentKind::ToolFailed, 90),
    (MomentKind::OlderReply, 60),
    (MomentKind::SkillOutput, 60),
];

pub const MARK_SECONDS: [(&str, u32); 7] = [
    ("after a stop", 120),
    ("after steering", 60),
    ("after a denied approval", 30),
    ("after failed tools", 60),
    ("repeats an earlier prompt", 90),
    ("starts with a negation", 30),
    ("redirects", 30),
];

pub const COUNTER_SECONDS: [(CounterKind, u32); 7] = [
    (CounterKind::Command, 20),
    (CounterKind::Pair, 45),
    (CounterKind::Panel, 15),
    (CounterKind::OlderReply, 90),
    (CounterKind::LongSkill, 120),
    (CounterKind::SettingFlip, 30),
    (CounterKind::PanelSet, 60),
];

fn moment_seconds(kind: MomentKind) -> u32 {
    MOMENT_SECONDS
        .iter()
        .find(|(each, _)| *each == kind)
        .map_or(UNKNOWN_MOMENT_SECONDS, |(_, seconds)| *seconds)
}

fn mark_seconds(marks: &[String]) -> u32 {
    marks
        .iter()
        .filter_map(|mark| {
            MARK_SECONDS
                .iter()
                .find(|(name, _)| name == mark)
                .map(|(_, seconds)| *seconds)
        })
        .sum()
}

fn counter_seconds(kind: CounterKind) -> u32 {
    COUNTER_SECONDS
        .iter()
        .find(|(each, _)| *each == kind)
        .map_or(0, |(_, seconds)| *seconds)
}

fn cost_of(quote: &Quote, moments: &[Kept]) -> u32 {
    moments
        .iter()
        .find(|kept| kept.id == quote.moment && kept.moment.at == quote.at)
        .map_or(UNKNOWN_MOMENT_SECONDS, |kept| {
            moment_seconds(kept.moment.kind) + mark_seconds(&kept.moment.marks)
        })
}

fn from_quotes(quotes: &[Quote], moments: &[Kept]) -> Option<Impact> {
    let mut seen: Vec<(&str, u64)> = Vec::new();
    let mut total: u64 = 0;
    for quote in quotes.iter().filter(|quote| quote.verified) {
        let key = (quote.terminal.as_str(), quote.at.0);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        total += u64::from(cost_of(quote, moments));
    }
    if seen.is_empty() {
        return None;
    }
    let first = seen.iter().map(|(_, at)| *at).min().unwrap_or_default();
    let last = seen.iter().map(|(_, at)| *at).max().unwrap_or_default();
    let window = (last - first + DAY_MS).max(WEEK_MS);
    Some(Impact {
        seconds_a_week: (total * WEEK_MS / window) as u32,
        seen: seen.len() as u32,
        days: crate::checks::days_of(quotes),
    })
}

fn from_counter(counter: &Counter) -> Impact {
    let total = u64::from(counter.runs) * u64::from(counter_seconds(counter.kind));
    Impact {
        seconds_a_week: (total * 7 / COUNTER_WINDOW_DAYS) as u32,
        seen: counter.runs,
        days: counter.days,
    }
}

pub fn estimate(quotes: &[Quote], counter: Option<&Counter>, moments: &[Kept]) -> Option<Impact> {
    match counter {
        Some(counter) => Some(from_counter(counter)),
        None => from_quotes(quotes, moments),
    }
}

pub fn order(proposal: &Proposal) -> (bool, std::cmp::Reverse<u32>) {
    match &proposal.impact {
        Some(impact) => (false, std::cmp::Reverse(impact.seconds_a_week)),
        None => (true, std::cmp::Reverse(0)),
    }
}

pub fn said(impact: &Impact) -> String {
    let time = match impact.seconds_a_week {
        under if under < 60 => "Under a minute a week".to_owned(),
        seconds if seconds < 90 * 60 => {
            let minutes = (seconds + 30) / 60;
            let minutes = if minutes >= 10 {
                (minutes + 2) / 5 * 5
            } else {
                minutes
            };
            format!("About {minutes} min a week")
        }
        seconds => {
            let halves = (seconds + 900) / 1800;
            if halves % 2 == 0 {
                format!("About {} h a week", halves / 2)
            } else {
                format!("About {}.5 h a week", halves / 2)
            }
        }
    };
    let times = match impact.seen {
        1 => "seen once".to_owned(),
        seen => format!("seen {seen} times"),
    };
    match impact.days {
        0 | 1 => format!("{time} · {times} on 1 day"),
        days => format!("{time} · {times} over {days} days"),
    }
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_tune::Moment;

    const DAY: u64 = DAY_MS;

    fn kept(id: u32, kind: MomentKind, marks: &[&str], at: u64) -> Kept {
        Kept {
            id,
            moment: Moment {
                kind,
                terminal: "t".to_owned(),
                folder: None,
                turn: 1,
                at: U64(at),
                words: "w".to_owned(),
                before: None,
                marks: marks.iter().map(|mark| (*mark).to_owned()).collect(),
            },
        }
    }

    fn quote(id: u32, at: u64) -> Quote {
        Quote {
            moment: id,
            words: "w".to_owned(),
            verified: true,
            terminal: "t".to_owned(),
            folder: None,
            at: U64(at),
        }
    }

    fn counter(kind: CounterKind, runs: u32, days: u32) -> Counter {
        Counter {
            id: "c1".to_owned(),
            kind,
            what: Vec::new(),
            folder: None,
            runs,
            days,
            last: Vec::new(),
            names: None,
            place: None,
        }
    }

    #[test]
    fn each_kind_of_moment_costs_its_set_time_and_its_marks_add_to_it() {
        let cases = [
            (MomentKind::Prompt, vec![], 60),
            (MomentKind::Steered, vec![], 120),
            (MomentKind::Stopped, vec![], 180),
            (MomentKind::Denied, vec![], 30),
            (MomentKind::ToolFailed, vec![], 90),
            (MomentKind::OlderReply, vec![], 60),
            (MomentKind::SkillOutput, vec![], 60),
            (MomentKind::SentForYou, vec![], 0),
            (MomentKind::Prompt, vec!["after a stop"], 180),
            (
                MomentKind::Prompt,
                vec!["after a stop", "redirects", "unheard of"],
                210,
            ),
        ];
        for (kind, marks, wanted) in cases {
            let moments = [kept(1, kind, &marks, 5 * DAY)];
            let made = from_quotes(&[quote(1, 5 * DAY)], &moments).unwrap();
            assert_eq!(made.seconds_a_week, wanted, "{kind:?} {marks:?}");
        }
    }

    #[test]
    fn a_quote_whose_moment_is_gone_costs_a_minute_and_a_moment_is_counted_once() {
        let made = from_quotes(&[quote(9, 5 * DAY), quote(9, 5 * DAY)], &[]).unwrap();
        assert_eq!((made.seconds_a_week, made.seen), (60, 1));
        assert!(from_quotes(&[], &[]).is_none());
        let unverified = Quote {
            verified: false,
            ..quote(1, 1)
        };
        assert!(from_quotes(&[unverified], &[]).is_none());
    }

    #[test]
    fn what_recurs_over_more_than_a_week_is_spread_over_the_weeks_it_took() {
        let moments = [
            kept(1, MomentKind::Stopped, &[], 0),
            kept(2, MomentKind::Stopped, &[], 13 * DAY),
        ];
        let made = from_quotes(&[quote(1, 0), quote(2, 13 * DAY)], &moments).unwrap();
        assert_eq!(made.seen, 2);
        assert_eq!(made.seconds_a_week, 360 * 7 / 14);
        assert_eq!(made.days, 2);
    }

    #[test]
    fn a_counter_costs_its_kind_per_run_spread_over_the_thirty_days_it_counts() {
        for (kind, per_run) in COUNTER_SECONDS {
            let made = estimate(&[], Some(&counter(kind, 30, 6)), &[]).unwrap();
            assert_eq!(made.seconds_a_week, 30 * per_run * 7 / 30, "{kind:?}");
            assert_eq!((made.seen, made.days), (30, 6));
        }
    }

    #[test]
    fn a_switch_back_costs_half_a_minute_and_a_day_of_opening_the_panels_by_hand_a_minute() {
        let flip = estimate(&[], Some(&counter(CounterKind::SettingFlip, 6, 4)), &[]).unwrap();
        assert_eq!(flip.seconds_a_week, 6 * 30 * 7 / 30);
        let set = estimate(&[], Some(&counter(CounterKind::PanelSet, 10, 10)), &[]).unwrap();
        assert_eq!(set.seconds_a_week, 10 * 60 * 7 / 30);
        assert_eq!((set.seen, set.days), (10, 10));
    }

    #[test]
    fn no_evidence_gives_no_estimate_and_a_counter_wins_over_quotes() {
        assert!(estimate(&[], None, &[]).is_none());
        let moments = [kept(1, MomentKind::Stopped, &[], 0)];
        let made = estimate(
            &[quote(1, 0)],
            Some(&counter(CounterKind::Pair, 60, 9)),
            &moments,
        )
        .unwrap();
        assert_eq!(made.seen, 60);
    }

    fn proposal(id: &str, impact: Option<Impact>) -> Proposal {
        Proposal {
            id: id.to_owned(),
            review: 1,
            title: id.to_owned(),
            why: String::new(),
            kind: crate::mozaic_tune::ProposalKind::Rule,
            scope: String::new(),
            quotes: Vec::new(),
            days: 0,
            change: crate::mozaic_tune::Change::Task(crate::mozaic_tune::Task {
                fix: crate::mozaic_tune::FixKind::Panel,
                prompt: String::new(),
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
            impact,
        }
    }

    #[test]
    fn a_review_ranks_the_most_time_saved_first_and_the_unestimated_after() {
        let mut made = vec![
            proposal("none", None),
            proposal("small", Some(impact(30, 2, 1))),
            proposal("big", Some(impact(3_000, 9, 5))),
        ];
        crate::ledger::ranked(&mut made);
        let ids: Vec<&str> = made.iter().map(|each| each.id.as_str()).collect();
        assert_eq!(ids, ["big", "small", "none"]);
    }

    fn impact(seconds: u32, seen: u32, days: u32) -> Impact {
        Impact {
            seconds_a_week: seconds,
            seen,
            days,
        }
    }

    #[test]
    fn the_line_reads_the_time_then_how_often_and_over_how_many_days() {
        assert_eq!(
            said(&impact(1_200, 9, 5)),
            "About 20 min a week · seen 9 times over 5 days"
        );
        assert_eq!(
            said(&impact(59, 3, 2)),
            "Under a minute a week · seen 3 times over 2 days"
        );
        assert_eq!(
            said(&impact(60, 1, 1)),
            "About 1 min a week · seen once on 1 day"
        );
        assert_eq!(
            said(&impact(470, 4, 3)),
            "About 8 min a week · seen 4 times over 3 days"
        );
        assert_eq!(
            said(&impact(1_000, 4, 3)),
            "About 15 min a week · seen 4 times over 3 days"
        );
        assert_eq!(
            said(&impact(7_200, 40, 9)),
            "About 2 h a week · seen 40 times over 9 days"
        );
        assert_eq!(
            said(&impact(5_400, 40, 9)),
            "About 1.5 h a week · seen 40 times over 9 days"
        );
    }
}
