use serde::{Deserialize, Serialize};

use crate::checks::DAY_MS;
use crate::mozaic_tune::{ToolTrouble, Trouble, TroubleKind};

pub const KEPT_TOOLS: usize = 60;
pub const WINDOW_DAYS: u64 = 30;
const MIN_TROUBLES: u32 = 3;
const SHOWN: usize = 8;
const CAUSES_SHOWN: usize = 4;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tally {
    tool: String,
    extension: Option<String>,
    days: Vec<(u64, u32, u32)>,
    causes: Vec<(u64, String, u32)>,
}

impl Tally {
    fn within(&self, clock: u64) -> impl Iterator<Item = &(u64, u32, u32)> {
        let from = (clock / DAY_MS).saturating_sub(WINDOW_DAYS - 1);
        self.days.iter().filter(move |(day, _, _)| *day >= from)
    }

    fn latest(&self) -> u64 {
        self.days.iter().map(|(day, _, _)| *day).max().unwrap_or(0)
    }
}

pub fn bump(tallies: &mut Vec<Tally>, trouble: ToolTrouble, ts: u64) {
    let day = ts / DAY_MS;
    let at = tallies
        .iter()
        .position(|tally| tally.tool == trouble.tool && tally.extension == trouble.extension);
    let tally = match at {
        Some(at) => &mut tallies[at],
        None => {
            tallies.push(Tally {
                tool: trouble.tool,
                extension: trouble.extension,
                days: Vec::new(),
                causes: Vec::new(),
            });
            tallies.last_mut().expect("just pushed")
        }
    };
    let from = day.saturating_sub(WINDOW_DAYS - 1);
    tally.days.retain(|(kept, _, _)| *kept >= from);
    tally.causes.retain(|(kept, _, _)| *kept >= from);
    if let Some(cause) = trouble.cause {
        match tally
            .causes
            .iter_mut()
            .find(|(kept, known, _)| *kept == day && *known == cause)
        {
            Some((_, _, count)) => *count = count.saturating_add(1),
            None => tally.causes.push((day, cause, 1)),
        }
    }
    let at = tally.days.iter().position(|(kept, _, _)| *kept == day);
    let slot = match at {
        Some(at) => &mut tally.days[at],
        None => {
            tally.days.push((day, 0, 0));
            tally.days.last_mut().expect("just pushed")
        }
    };
    match trouble.kind {
        TroubleKind::Failed => slot.1 = slot.1.saturating_add(1),
        TroubleKind::Declined => slot.2 = slot.2.saturating_add(1),
    }
    while tallies.len() > KEPT_TOOLS {
        let oldest = tallies
            .iter()
            .enumerate()
            .min_by_key(|(_, tally)| tally.latest())
            .map_or(0, |(at, _)| at);
        tallies.remove(oldest);
    }
}

fn causes_said(tally: &Tally, clock: u64) -> Vec<String> {
    let from = (clock / DAY_MS).saturating_sub(WINDOW_DAYS - 1);
    let mut added: Vec<(&str, u32)> = Vec::new();
    for (_, cause, count) in tally.causes.iter().filter(|(day, _, _)| *day >= from) {
        match added.iter_mut().find(|(known, _)| known == cause) {
            Some((_, total)) => *total = total.saturating_add(*count),
            None => added.push((cause, *count)),
        }
    }
    added.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    added
        .into_iter()
        .take(CAUSES_SHOWN)
        .map(|(cause, count)| format!("{count} {cause}"))
        .collect()
}

pub fn shown(
    tallies: &[Tally],
    clock: u64,
    as_said: impl Fn(Trouble) -> Option<Trouble>,
) -> Vec<Trouble> {
    let mut found: Vec<Trouble> = tallies
        .iter()
        .filter_map(|tally| {
            let (failed, declined, days) = tally.within(clock).fold(
                (0u32, 0u32, 0u32),
                |(failed, declined, days), (_, more_failed, more_declined)| {
                    (
                        failed.saturating_add(*more_failed),
                        declined.saturating_add(*more_declined),
                        days + 1,
                    )
                },
            );
            (failed.saturating_add(declined) >= MIN_TROUBLES).then(|| Trouble {
                tool: tally.tool.clone(),
                extension: tally.extension.clone(),
                failed,
                declined,
                days,
                causes: causes_said(tally, clock),
            })
        })
        .filter_map(as_said)
        .collect();
    found.sort_by_key(|trouble| std::cmp::Reverse(trouble.failed + trouble.declined));
    found.truncate(SHOWN);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trouble(tool: &str, kind: TroubleKind) -> ToolTrouble {
        ToolTrouble {
            tool: tool.to_owned(),
            extension: None,
            kind,
            cause: None,
        }
    }

    #[test]
    fn the_causes_of_failures_are_added_up_most_often_first_and_said_on_its_line() {
        let mut tallies = Vec::new();
        for (cause, ts) in [
            ("timed out", 1),
            ("a path that isn't there", 2),
            ("a path that isn't there", DAY_MS),
        ] {
            let failed = ToolTrouble {
                cause: Some(cause.to_owned()),
                ..trouble("Bash", TroubleKind::Failed)
            };
            bump(&mut tallies, failed, ts);
        }
        let shown = shown(&tallies, DAY_MS, Some);
        assert_eq!(
            shown[0].causes,
            ["2 a path that isn't there", "1 timed out"]
        );
    }

    #[test]
    fn failures_and_declines_are_added_up_per_tool_over_thirty_days() {
        let mut tallies = Vec::new();
        for ts in [1, 2, DAY_MS + 3] {
            bump(&mut tallies, trouble("Bash", TroubleKind::Failed), ts);
        }
        bump(&mut tallies, trouble("Bash", TroubleKind::Declined), 5);
        bump(&mut tallies, trouble("Edit", TroubleKind::Failed), 5);
        let shown = shown(&tallies, 2 * DAY_MS, Some);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].tool, "Bash");
        assert_eq!(
            (shown[0].failed, shown[0].declined, shown[0].days),
            (3, 1, 2)
        );
    }

    #[test]
    fn a_day_older_than_thirty_no_longer_counts_and_the_tally_forgets_it() {
        let mut tallies = Vec::new();
        for _ in 0..3 {
            bump(&mut tallies, trouble("Bash", TroubleKind::Failed), 0);
        }
        assert_eq!(shown(&tallies, 29 * DAY_MS, Some).len(), 1);
        assert!(shown(&tallies, 30 * DAY_MS, Some).is_empty());
        bump(
            &mut tallies,
            trouble("Bash", TroubleKind::Failed),
            40 * DAY_MS,
        );
        assert_eq!(tallies[0].days.len(), 1);
    }

    #[test]
    fn the_tools_kept_stay_bounded_and_the_least_recent_goes() {
        let mut tallies = Vec::new();
        for n in 0..(KEPT_TOOLS as u64 + 10) {
            bump(
                &mut tallies,
                trouble(&format!("tool{n}"), TroubleKind::Failed),
                n * DAY_MS,
            );
        }
        assert_eq!(tallies.len(), KEPT_TOOLS);
        assert!(tallies.iter().all(|tally| tally.tool != "tool0"));
    }
}
