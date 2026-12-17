use serde::{Deserialize, Serialize};

use crate::counting;
use crate::mozaic_tune::{Counter, CounterKind};
use crate::words::{plain_value, secret_key};

pub const KEPT_SETTINGS: usize = 100;
pub const KEPT_FLIP_COUNTERS: usize = 100;
pub const MIN_FLIPS: u32 = 4;
pub const MIN_FLIP_DAYS: u32 = 3;
pub const MOST_SHOWN: usize = 5;

#[derive(Default, Serialize, Deserialize)]
struct Seen {
    what: Vec<String>,
    now: String,
    before: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Flips {
    seen: Vec<Seen>,
    counters: Vec<Counter>,
}

fn what_of(pkg: &str, key: &[String]) -> Vec<String> {
    vec![pkg.to_owned(), key.join(".")]
}

impl Flips {
    pub fn note(&mut self, pkg: &str, key: &[String], value: &str, ts: u64) {
        if secret_key(key) {
            return;
        }
        let Some(value) = plain_value(value) else {
            return;
        };
        let what = what_of(pkg, key);
        let Some(seen) = self.seen.iter_mut().find(|seen| seen.what == what) else {
            self.seen.push(Seen {
                what,
                now: value,
                before: None,
            });
            if self.seen.len() > KEPT_SETTINGS {
                self.seen.remove(0);
            }
            return;
        };
        if seen.now == value {
            return;
        }
        let back = seen.before.as_deref() == Some(value.as_str());
        seen.before = Some(std::mem::replace(&mut seen.now, value));
        if back {
            counting::bump(
                &mut self.counters,
                KEPT_FLIP_COUNTERS,
                CounterKind::SettingFlip,
                what,
                None,
                ts,
            );
        }
    }

    pub fn shown(&self) -> Vec<Counter> {
        let mut found: Vec<Counter> = self
            .counters
            .iter()
            .filter(|counter| counter.runs >= MIN_FLIPS && counter.days >= MIN_FLIP_DAYS)
            .cloned()
            .collect();
        found.sort_by_key(|counter| std::cmp::Reverse((counter.days, counter.runs)));
        found.truncate(MOST_SHOWN);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::DAY_MS;

    fn key(name: &str) -> Vec<String> {
        vec![name.to_owned()]
    }

    fn change_on(flips: &mut Flips, days: &[u64], first: bool) {
        for (n, day) in days.iter().enumerate() {
            let on = (n % 2 == 0) == first;
            flips.note("acme", &key("auto-open"), &on.to_string(), day * DAY_MS + 1);
        }
    }

    #[test]
    fn a_setting_switched_back_and_forth_is_counted_per_switch_back() {
        let mut flips = Flips::default();
        change_on(&mut flips, &[1, 2, 3, 4, 5], true);
        let counters = &flips.counters;
        assert_eq!(counters.len(), 1);
        assert_eq!(counters[0].what, ["acme", "auto-open"]);
        assert_eq!((counters[0].runs, counters[0].days), (3, 3));
        assert!(flips.shown().is_empty());
        change_on(&mut flips, &[6], false);
        assert_eq!((flips.counters[0].runs, flips.counters[0].days), (4, 4));
        assert_eq!(flips.shown().len(), 1);
    }

    #[test]
    fn four_switches_over_three_days_are_the_least_that_is_shown() {
        let mut flips = Flips::default();
        change_on(&mut flips, &[1, 1, 1, 1, 1], true);
        assert_eq!((flips.counters[0].runs, flips.counters[0].days), (3, 1));
        flips.note("acme", &key("auto-open"), "false", 2 * DAY_MS);
        assert_eq!((flips.counters[0].runs, flips.counters[0].days), (4, 2));
        assert!(flips.shown().is_empty());
        flips.note("acme", &key("auto-open"), "true", 3 * DAY_MS);
        assert_eq!(flips.shown().len(), 1);
    }

    #[test]
    fn a_value_that_climbs_or_repeats_is_not_a_flip() {
        let mut flips = Flips::default();
        for (n, value) in ["1", "2", "3", "4", "5", "5", "5"].iter().enumerate() {
            flips.note("acme", &key("size"), value, n as u64 * DAY_MS);
        }
        assert!(flips.counters.is_empty());
    }

    #[test]
    fn only_a_plain_value_without_a_secret_is_kept_and_never_a_secret_setting() {
        let mut flips = Flips::default();
        for (n, value) in ["\"a\"", "\"b\"", "\"a\"", "\"b\"", "\"a\""]
            .iter()
            .enumerate()
        {
            flips.note("acme", &key("api-token"), value, n as u64);
            flips.note("acme", &key("record"), "{\"on\":true}", n as u64);
            flips.note("acme", &key("list"), "[1]", n as u64);
            flips.note(
                "acme",
                &key("long"),
                &format!("\"{}\"", "x".repeat(41)),
                n as u64,
            );
        }
        assert!(flips.seen.is_empty());
        assert!(plain_value("\"sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789\"").is_none());
        assert_eq!(plain_value("true").as_deref(), Some("true"));
        assert_eq!(plain_value("\"dark\"").as_deref(), Some("\"dark\""));
    }

    #[test]
    fn the_settings_remembered_stay_bounded() {
        let mut flips = Flips::default();
        for n in 0..300 {
            flips.note("acme", &key(&format!("s{n}")), "true", 1);
        }
        assert_eq!(flips.seen.len(), KEPT_SETTINGS);
    }
}
