use mozaic_attention::{Action, Raise, Severity};
use mozaic_wit_json::U64;
use serde_json::{Value, json};

use crate::mozaic_agent::{LimitStatus, LimitWarning, LimitWindow, UsageLimit, UsageWarnings};
use crate::usage::{named, reached, resetting};

pub const RATE_LIMIT: &str = "_claude/rateLimit";
pub const SKEW_MS: u64 = 60_000;
pub const HOUR_MS: u64 = 3_600_000;
pub const DAY_MS: u64 = 86_400_000;
const MINUTE_MS: i64 = 60_000;
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const USAGE_LIMIT: [&str; 2] = ["You've hit your", "You've reached your"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub window: LimitWindow,
    pub status: LimitStatus,
    pub used: Option<u8>,
    pub resets_at: Option<u64>,
}

fn window(name: &str) -> Option<LimitWindow> {
    match name {
        "five_hour" => Some(LimitWindow::FiveHour),
        "seven_day" => Some(LimitWindow::SevenDay),
        "seven_day_opus" => Some(LimitWindow::SevenDayOpus),
        "seven_day_sonnet" => Some(LimitWindow::SevenDaySonnet),
        "overage" => Some(LimitWindow::Overage),
        _ => None,
    }
}

fn status(name: &str) -> LimitStatus {
    match name {
        "rejected" => LimitStatus::Reached,
        "allowed_warning" => LimitStatus::Warning,
        _ => LimitStatus::Allowed,
    }
}

fn percent(fraction: f64) -> u8 {
    (fraction * 100.0 + 1e-6).floor().clamp(0.0, 100.0) as u8
}

fn reading(window: LimitWindow, entry: &Value) -> Reading {
    Reading {
        window,
        status: status(entry["status"].as_str().unwrap_or_default()),
        used: entry["utilization"].as_f64().map(percent),
        resets_at: entry["resetsAt"]
            .as_u64()
            .map(|seconds| seconds.saturating_mul(1000)),
    }
}

pub fn readings(info: &Value) -> Vec<Reading> {
    let mut found: Vec<Reading> = info["unifiedWindows"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, entry)| Some(reading(window(name)?, entry)))
        .collect();
    let named = info["rateLimitType"].as_str().and_then(window);
    if found.is_empty()
        && let Some(named) = named
    {
        found.push(reading(named, info));
    }
    if info["status"] == "rejected"
        && let Some(named) = named
    {
        match found.iter_mut().find(|each| each.window == named) {
            Some(each) => each.status = LimitStatus::Reached,
            None => found.push(Reading {
                status: LimitStatus::Reached,
                ..reading(named, info)
            }),
        }
    }
    found
}

fn worded(message: &str) -> Option<LimitWindow> {
    if !USAGE_LIMIT.iter().any(|words| message.contains(words)) {
        return None;
    }
    let window = if message.contains("Opus") {
        LimitWindow::SevenDayOpus
    } else if message.contains("Sonnet") {
        LimitWindow::SevenDaySonnet
    } else if message.contains("weekly") {
        LimitWindow::SevenDay
    } else {
        LimitWindow::FiveHour
    };
    Some(window)
}

pub fn refusal(data: Option<&Value>, message: &str) -> Option<Vec<Reading>> {
    let mut found = data.map_or_else(Vec::new, |data| readings(&data["rateLimit"]));
    if found.iter().any(|each| each.status == LimitStatus::Reached) {
        return Some(found);
    }
    let window = worded(message)?;
    found.retain(|each| each.window != window);
    found.push(Reading {
        window,
        status: LimitStatus::Reached,
        used: None,
        resets_at: None,
    });
    Some(found)
}

pub fn refused(found: &[Reading]) -> Option<LimitWindow> {
    found
        .iter()
        .find(|each| each.status == LimitStatus::Reached)
        .map(|each| each.window)
}

pub fn offset(text: &str) -> Option<i32> {
    let text = text.trim();
    let (sign, digits) = match text.split_at_checked(1)? {
        ("+", digits) => (1, digits),
        ("-", digits) => (-1, digits),
        _ => return None,
    };
    if digits.len() != 4 || !digits.chars().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let hours: i32 = digits[..2].parse().ok()?;
    let minutes: i32 = digits[2..].parse().ok()?;
    Some(sign * (hours * 60 + minutes))
}

#[derive(Default)]
pub struct Zone(Option<(i32, u64)>);

impl Zone {
    pub fn fresh(&self, now: u64) -> Option<i32> {
        self.0
            .filter(|(_, read_at)| now.saturating_sub(*read_at) < HOUR_MS)
            .map(|(offset, _)| offset)
    }

    pub fn heard(&mut self, read: Option<i32>, now: u64) -> Option<i32> {
        if let Some(offset) = read {
            self.0 = Some((offset, now));
        }
        self.0.map(|(offset, _)| offset)
    }
}

pub fn clock(at: u64, now: u64, offset: i32) -> String {
    let local = |ms: u64| i64::try_from(ms).unwrap_or(i64::MAX) + i64::from(offset) * MINUTE_MS;
    let day_ms = i64::try_from(DAY_MS).unwrap_or(i64::MAX);
    let (at, now) = (local(at), local(now));
    let day = at.div_euclid(day_ms);
    let minutes = at.rem_euclid(day_ms) / MINUTE_MS;
    let (hour, minute) = (minutes / 60, minutes % 60);
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    let half = if hour < 12 { "am" } else { "pm" };
    let time = format!("{twelve}:{minute:02}{half}");
    if day == now.div_euclid(day_ms) {
        return time;
    }
    let weekday = usize::try_from((day + 4).rem_euclid(7)).unwrap_or_default();
    format!("{} {time}", WEEKDAYS[weekday])
}

pub fn warned(used: Option<u8>, warnings: &UsageWarnings) -> Option<LimitWarning> {
    let used = used?;
    let past = |at: u8| at > 0 && used >= at;
    if past(warnings.warn_again_at) {
        Some(LimitWarning::Again)
    } else if past(warnings.warn_at) {
        Some(LimitWarning::First)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    First,
    Again,
    Reached,
}

pub fn level(limit: &UsageLimit) -> Option<Level> {
    match (limit.status, limit.warned) {
        (LimitStatus::Reached, _) => Some(Level::Reached),
        (_, Some(LimitWarning::Again)) => Some(Level::Again),
        (_, Some(LimitWarning::First)) => Some(Level::First),
        (_, None) => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Raise,
    Clear,
    Keep,
}

pub fn signal(before: Option<Level>, after: Option<Level>, fresh: bool) -> Signal {
    let compared = if fresh { None } else { before };
    match after {
        None if before.is_some() => Signal::Clear,
        None => Signal::Keep,
        Some(after) if compared.is_none_or(|before| after > before) => Signal::Raise,
        Some(_) => Signal::Keep,
    }
}

pub fn title(limit: &UsageLimit) -> String {
    let resets = resetting(limit.resets.as_deref());
    match (limit.status, limit.used) {
        (LimitStatus::Reached, _) => format!("Claude's {} is reached{resets}", named(limit.window)),
        (_, Some(used)) => format!("Claude's {} is {used}% used{resets}", named(limit.window)),
        (_, None) => format!("Claude's {} is nearly used{resets}", named(limit.window)),
    }
}

pub fn warning(limit: &UsageLimit) -> Raise {
    Raise {
        key: key(limit.window),
        severity: if level(limit) == Some(Level::Reached) {
            Severity::Bad
        } else {
            Severity::Info
        },
        title: title(limit),
        detail: None,
        panel: None,
        workspace: None,
        actions: vec![Action {
            label: "Open".to_owned(),
            strm: "mozaic:window".to_owned(),
            request: "mozaic:window/show-app".to_owned(),
            payload: json!({ "app": "mozaic:agent/usage" }).to_string(),
            emphasis: None,
        }],
    }
}

pub fn key(window: LimitWindow) -> String {
    let name = match window {
        LimitWindow::FiveHour => "five-hour",
        LimitWindow::SevenDay => "seven-day",
        LimitWindow::SevenDayOpus => "seven-day-opus",
        LimitWindow::SevenDaySonnet => "seven-day-sonnet",
        LimitWindow::Overage => "overage",
    };
    format!("usage/{name}")
}

pub fn reason(limit: &UsageLimit) -> String {
    reached(limit.window, limit.resets.as_deref())
}

fn rank(status: LimitStatus) -> u8 {
    match status {
        LimitStatus::Allowed => 0,
        LimitStatus::Warning => 1,
        LimitStatus::Reached => 2,
    }
}

fn same(one: Option<U64>, other: Option<u64>) -> bool {
    matches!((one, other), (Some(one), Some(other)) if one.0.abs_diff(other) < SKEW_MS)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    pub window: LimitWindow,
    pub status: LimitStatus,
    pub used: Option<u8>,
    pub resets_at: Option<u64>,
    pub resets: Option<String>,
    pub warned: Option<LimitWarning>,
    pub before: Option<Level>,
    pub fresh: bool,
}

impl Merged {
    pub fn limit(self, terminal: &str, read_at: u64, read: String) -> UsageLimit {
        UsageLimit {
            window: self.window,
            status: self.status,
            used: self.used,
            resets_at: self.resets_at.map(U64),
            resets: self.resets,
            warned: self.warned,
            terminal: terminal.to_owned(),
            read_at: U64(read_at),
            read,
        }
    }
}

#[derive(Default)]
pub struct Limits {
    kept: Vec<UsageLimit>,
}

impl Limits {
    pub fn seeded(kept: Vec<UsageLimit>) -> Self {
        Limits { kept }
    }

    pub fn kept(&self, window: LimitWindow) -> Option<&UsageLimit> {
        self.kept.iter().find(|kept| kept.window == window)
    }

    pub fn read(&self, reading: &Reading, now: u64, warnings: &UsageWarnings) -> Option<Merged> {
        if reading
            .resets_at
            .is_some_and(|at| at.saturating_add(SKEW_MS) <= now)
        {
            return None;
        }
        let kept = self.kept(reading.window);
        let continues = kept
            .filter(|kept| reading.resets_at.is_none() || same(kept.resets_at, reading.resets_at));
        let (status, used, resets_at, resets) = match continues {
            Some(kept) => (
                if rank(reading.status) > rank(kept.status) {
                    reading.status
                } else {
                    kept.status
                },
                kept.used.max(reading.used),
                kept.resets_at.map(|at| at.0).or(reading.resets_at),
                kept.resets.clone(),
            ),
            None => {
                let earlier = kept
                    .and_then(|kept| kept.resets_at)
                    .zip(reading.resets_at)
                    .is_some_and(|(kept, reading)| reading < kept.0);
                if earlier {
                    return None;
                }
                (reading.status, reading.used, reading.resets_at, None)
            }
        };
        let warned = warned(used, warnings);
        let unchanged = continues.is_some_and(|kept| {
            kept.status == status && kept.used == used && kept.warned == warned
        });
        if unchanged {
            return None;
        }
        Some(Merged {
            window: reading.window,
            status,
            used,
            resets_at,
            resets,
            warned,
            before: kept.and_then(level),
            fresh: continues.is_none(),
        })
    }

    pub fn keep(&mut self, limit: UsageLimit) {
        self.kept.retain(|kept| kept.window != limit.window);
        self.kept.push(limit);
    }

    pub fn due(&self) -> Option<u64> {
        self.kept
            .iter()
            .filter_map(|kept| kept.resets_at)
            .map(|at| at.0.saturating_add(SKEW_MS))
            .min()
    }

    pub fn reset(&mut self, now: u64) -> Vec<UsageLimit> {
        let (passed, kept) = std::mem::take(&mut self.kept)
            .into_iter()
            .partition(|kept| {
                kept.resets_at
                    .is_some_and(|at| at.0.saturating_add(SKEW_MS) <= now)
            });
        self.kept = kept;
        passed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_796_230_000_000;
    const FIVE_HOUR: u64 = 1_796_239_800_000;
    const WEEK: u64 = 1_796_619_600_000;
    const DETROIT: i32 = -300;

    fn warnings() -> UsageWarnings {
        UsageWarnings {
            warn_at: 75,
            warn_again_at: 90,
            inbox: true,
        }
    }

    fn info(five_hour: f64, status: &str) -> Value {
        json!({
            "status": "allowed", "resetsAt": FIVE_HOUR / 1000, "rateLimitType": "five_hour",
            "overageStatus": "rejected", "isUsingOverage": false,
            "unifiedWindows": {
                "five_hour": {"utilization": five_hour, "resetsAt": FIVE_HOUR / 1000, "status": status},
                "seven_day": {"utilization": 0.28, "resetsAt": WEEK / 1000, "status": "allowed"},
            },
        })
    }

    fn five_hour(used: u8, resets_at: u64) -> Reading {
        Reading {
            window: LimitWindow::FiveHour,
            status: LimitStatus::Allowed,
            used: Some(used),
            resets_at: Some(resets_at),
        }
    }

    fn kept(limits: &mut Limits, reading: &Reading) -> Option<Merged> {
        let merged = limits.read(reading, NOW, &warnings())?;
        let formatted = Merged {
            resets: merged.resets.clone().or_else(|| Some("2:30pm".into())),
            ..merged.clone()
        };
        limits.keep(formatted.limit("terminal:a", NOW, "1:12pm".into()));
        Some(merged)
    }

    #[test]
    fn a_reading_carries_every_window_as_a_whole_percent_and_its_reset_in_milliseconds() {
        let update = json!({"sessionUpdate": "usage_update", "used": 32668, "size": 1_000_000, "_meta": {RATE_LIMIT: info(0.29, "allowed")}});
        assert_eq!(
            readings(&update["_meta"][RATE_LIMIT]),
            [
                five_hour(29, FIVE_HOUR),
                Reading {
                    window: LimitWindow::SevenDay,
                    status: LimitStatus::Allowed,
                    used: Some(28),
                    resets_at: Some(WEEK),
                }
            ]
        );
    }

    #[test]
    fn without_its_windows_a_reading_falls_back_to_the_limit_it_names() {
        let bare = json!({"status": "allowed_warning", "resetsAt": FIVE_HOUR / 1000, "rateLimitType": "five_hour", "utilization": 0.81});
        assert_eq!(
            readings(&bare),
            [Reading {
                status: LimitStatus::Warning,
                ..five_hour(81, FIVE_HOUR)
            }]
        );
        assert!(readings(&json!(null)).is_empty());
        assert!(readings(&json!({"rateLimitType": "seven_day_overage_included"})).is_empty());
    }

    #[test]
    fn a_refusal_with_a_rejected_reading_reaches_its_limit_and_a_plain_rate_limit_doesnt() {
        let mut rejected = info(1.0, "allowed");
        rejected["status"] = json!("rejected");
        let data = json!({"errorKind": "rate_limit", "rateLimit": rejected});
        let found = refusal(
            Some(&data),
            "Internal error: You've hit your limit · resets 2:30pm",
        )
        .unwrap();
        assert_eq!(refused(&found), Some(LimitWindow::FiveHour));
        assert_eq!(found[0].used, Some(100));
        let plain = json!({"errorKind": "rate_limit", "rateLimit": info(0.4, "allowed")});
        assert_eq!(
            refusal(Some(&plain), "Internal error: API Error: 429"),
            None
        );
        assert_eq!(refusal(None, "Internal error: overloaded"), None);
    }

    #[test]
    fn the_adapters_words_alone_reach_the_limit_they_name() {
        let found = refusal(
            None,
            "Internal error: You've hit your limit · resets 2:30pm (America/Detroit)",
        )
        .unwrap();
        assert_eq!(
            found,
            [Reading {
                window: LimitWindow::FiveHour,
                status: LimitStatus::Reached,
                used: None,
                resets_at: None,
            }]
        );
        let weekly = refusal(
            Some(&json!({"errorKind": "rate_limit"})),
            "You've reached your weekly limit",
        )
        .unwrap();
        assert_eq!(refused(&weekly), Some(LimitWindow::SevenDay));
    }

    #[test]
    fn within_one_reset_time_the_highest_reading_wins_and_only_visible_changes_log() {
        let mut limits = Limits::default();
        assert!(kept(&mut limits, &five_hour(36, FIVE_HOUR)).is_some());
        assert_eq!(kept(&mut limits, &five_hour(33, FIVE_HOUR)), None);
        assert_eq!(kept(&mut limits, &five_hour(36, FIVE_HOUR + 1_000)), None);
        let higher = kept(&mut limits, &five_hour(40, FIVE_HOUR)).unwrap();
        assert_eq!((higher.used, higher.fresh), (Some(40), false));
        assert_eq!(limits.kept(LimitWindow::FiveHour).unwrap().used, Some(40));
    }

    #[test]
    fn a_later_reset_time_starts_again_and_an_earlier_or_passed_one_is_ignored() {
        let mut limits = Limits::default();
        kept(&mut limits, &five_hour(95, FIVE_HOUR));
        let later = FIVE_HOUR + 5 * HOUR_MS;
        let fresh = kept(&mut limits, &five_hour(3, later)).unwrap();
        assert_eq!(
            (fresh.used, fresh.fresh, fresh.before),
            (Some(3), true, Some(Level::Again))
        );
        assert_eq!(kept(&mut limits, &five_hour(99, FIVE_HOUR)), None);
        let passed = five_hour(50, NOW - SKEW_MS);
        assert_eq!(Limits::default().read(&passed, NOW, &warnings()), None);
    }

    #[test]
    fn a_refusal_without_a_reset_time_reaches_the_limit_kept_for_now() {
        let mut limits = Limits::default();
        kept(&mut limits, &five_hour(97, FIVE_HOUR));
        let reached = Reading {
            window: LimitWindow::FiveHour,
            status: LimitStatus::Reached,
            used: None,
            resets_at: None,
        };
        let merged = kept(&mut limits, &reached).unwrap();
        assert_eq!(
            (
                merged.status,
                merged.used,
                merged.resets_at,
                merged.resets.as_deref()
            ),
            (
                LimitStatus::Reached,
                Some(97),
                Some(FIVE_HOUR),
                Some("2:30pm")
            )
        );
    }

    #[test]
    fn warnings_follow_your_settings_and_zero_never_warns() {
        let off = UsageWarnings {
            warn_at: 0,
            warn_again_at: 0,
            inbox: true,
        };
        assert_eq!(warned(Some(74), &warnings()), None);
        assert_eq!(warned(Some(75), &warnings()), Some(LimitWarning::First));
        assert_eq!(warned(Some(90), &warnings()), Some(LimitWarning::Again));
        assert_eq!(warned(Some(100), &off), None);
        assert_eq!(warned(None, &warnings()), None);
    }

    #[test]
    fn each_crossing_notifies_once_until_the_limit_resets() {
        assert_eq!(signal(None, None, false), Signal::Keep);
        assert_eq!(signal(None, Some(Level::First), false), Signal::Raise);
        assert_eq!(
            signal(Some(Level::First), Some(Level::First), false),
            Signal::Keep
        );
        assert_eq!(
            signal(Some(Level::First), Some(Level::Again), false),
            Signal::Raise
        );
        assert_eq!(
            signal(Some(Level::Again), Some(Level::Reached), false),
            Signal::Raise
        );
        assert_eq!(
            signal(Some(Level::Reached), Some(Level::First), true),
            Signal::Raise
        );
        assert_eq!(signal(Some(Level::Reached), None, true), Signal::Clear);
    }

    #[test]
    fn readings_that_rise_within_a_level_raise_nothing_new() {
        let mut limits = Limits::default();
        let mut announced = Vec::new();
        for used in [76, 77, 78, 90, 91] {
            if let Some(merged) = kept(&mut limits, &five_hour(used, FIVE_HOUR)) {
                let after = level(limits.kept(LimitWindow::FiveHour).unwrap());
                announced.push(signal(merged.before, after, merged.fresh));
            }
        }
        assert_eq!(
            announced,
            [
                Signal::Raise,
                Signal::Keep,
                Signal::Keep,
                Signal::Raise,
                Signal::Keep
            ]
        );
    }

    #[test]
    fn crossings_in_a_row_announce_first_again_and_reached_once_each() {
        let mut limits = Limits::default();
        let mut announced = Vec::new();
        for used in [60, 76, 80, 91, 95] {
            if let Some(merged) = kept(&mut limits, &five_hour(used, FIVE_HOUR)) {
                let after = level(limits.kept(LimitWindow::FiveHour).unwrap());
                announced.push(signal(merged.before, after, merged.fresh));
            }
        }
        let reached = Reading {
            status: LimitStatus::Reached,
            ..five_hour(100, FIVE_HOUR)
        };
        let merged = kept(&mut limits, &reached).unwrap();
        announced.push(signal(
            merged.before,
            level(limits.kept(LimitWindow::FiveHour).unwrap()),
            merged.fresh,
        ));
        assert_eq!(
            announced,
            [
                Signal::Keep,
                Signal::Raise,
                Signal::Keep,
                Signal::Raise,
                Signal::Keep,
                Signal::Raise,
            ]
        );
    }

    #[test]
    fn a_limit_resets_a_minute_after_its_reset_time() {
        let mut limits = Limits::seeded(Vec::new());
        kept(&mut limits, &five_hour(80, FIVE_HOUR));
        kept(
            &mut limits,
            &Reading {
                window: LimitWindow::SevenDay,
                ..five_hour(28, WEEK)
            },
        );
        assert_eq!(limits.due(), Some(FIVE_HOUR + SKEW_MS));
        assert!(limits.reset(FIVE_HOUR + SKEW_MS - 1).is_empty());
        let passed = limits.reset(FIVE_HOUR + SKEW_MS);
        assert_eq!(passed[0].window, LimitWindow::FiveHour);
        assert_eq!(limits.due(), Some(WEEK + SKEW_MS));
    }

    #[test]
    fn an_offset_that_couldnt_be_read_is_unknown_and_read_again_instead_of_taken_as_utc() {
        let mut zone = Zone::default();
        assert_eq!(zone.heard(None, NOW), None);
        assert_eq!(zone.fresh(NOW), None);
        assert_eq!(zone.heard(Some(DETROIT), NOW), Some(DETROIT));
        assert_eq!(zone.fresh(NOW + HOUR_MS - 1), Some(DETROIT));
        assert_eq!(zone.fresh(NOW + HOUR_MS), None);
        assert_eq!(zone.heard(None, NOW + HOUR_MS), Some(DETROIT));
        assert_eq!(zone.fresh(NOW + HOUR_MS), None);
    }

    #[test]
    fn times_read_as_your_clock_does_with_the_day_when_its_not_today() {
        assert_eq!(offset("-0500"), Some(DETROIT));
        assert_eq!(offset("+0530"), Some(330));
        assert_eq!(offset("EST"), None);
        assert_eq!(clock(FIVE_HOUR, NOW, DETROIT), "2:30pm");
        assert_eq!(clock(WEEK, NOW, DETROIT), "Mon 12:00am");
        assert_eq!(clock(WEEK + 9 * HOUR_MS, NOW, DETROIT), "Mon 9:00am");
        assert_eq!(
            clock(FIVE_HOUR - 2 * HOUR_MS - 30 * 60_000, NOW, 0),
            "5:00pm"
        );
    }

    #[test]
    fn inbox_titles_and_a_turns_reason_name_the_limit_and_when_it_resets() {
        let mut limits = Limits::default();
        kept(&mut limits, &five_hour(76, FIVE_HOUR));
        let limit = limits.kept(LimitWindow::FiveHour).unwrap().clone();
        let limit = UsageLimit {
            resets: Some("2:30pm".into()),
            ..limit
        };
        assert_eq!(
            title(&limit),
            "Claude's 5-hour limit is 76% used · resets 2:30pm"
        );
        let reached = UsageLimit {
            status: LimitStatus::Reached,
            ..limit
        };
        assert_eq!(
            title(&reached),
            "Claude's 5-hour limit is reached · resets 2:30pm"
        );
        assert_eq!(reason(&reached), "5-hour limit reached · resets 2:30pm");
        assert_eq!(key(LimitWindow::SevenDayOpus), "usage/seven-day-opus");
    }

    #[test]
    fn a_usage_warning_in_the_inbox_opens_claude_usage() {
        let limit = Merged {
            window: LimitWindow::FiveHour,
            status: LimitStatus::Warning,
            used: Some(80),
            resets_at: None,
            resets: None,
            warned: Some(LimitWarning::First),
            before: None,
            fresh: true,
        }
        .limit("terminal:a", NOW, "1:12pm".into());
        let raise = warning(&limit);
        assert_eq!(raise.key, "usage/five-hour");
        assert_eq!(raise.severity, Severity::Info);
        let [open] = raise.actions.as_slice() else {
            panic!("one action opens Claude usage");
        };
        assert_eq!(open.label, "Open");
        assert_eq!(open.request, "mozaic:window/show-app");
        assert_eq!(open.payload, r#"{"app":"mozaic:agent/usage"}"#);
    }
}
