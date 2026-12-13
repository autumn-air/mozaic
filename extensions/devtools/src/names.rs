use std::path::Path;

pub const WINDOW: &str = "window";
pub const NOT_THE_WINDOW: &str = "Claude changes the window in Mozaic's checkout: set Core changes to checkout and Checkout to your Mozaic checkout in devtools' Settings";

pub fn folder_name(folder: &str) -> String {
    Path::new(folder).file_name().map_or_else(
        || folder.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub fn subject(name: &str) -> String {
    if name == WINDOW {
        "Mozaic's window".to_owned()
    } else {
        name.to_owned()
    }
}

pub fn seconds(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms as f64 / 1000.0)
    }
}

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn day_of(ms: u64) -> String {
    let days = i64::try_from(ms / DAY_MS).unwrap_or(i64::MAX / 2);
    let shifted = days + 719_468;
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    format!("{} {day}", MONTHS[(month - 1) as usize])
}

pub fn kept_for(since: u64, now: u64) -> String {
    match now.saturating_sub(since) / DAY_MS {
        0 => "under a day".to_owned(),
        days => in_days(u32::try_from(days).unwrap_or(u32::MAX)),
    }
}

pub fn in_days(days: u32) -> String {
    match days {
        1 => "1 day".to_owned(),
        many => format!("{many} days"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC_8_NOON: u64 = 1_796_731_200_000;

    #[test]
    fn a_day_is_said_as_its_month_and_number() {
        assert_eq!(day_of(0), "Jan 1");
        assert_eq!(day_of(DEC_8_NOON), "Dec 8");
        assert_eq!(day_of(DEC_8_NOON + 24 * 60 * 60 * 1000), "Dec 9");
        assert_eq!(day_of(951_782_400_000), "Feb 29");
    }

    #[test]
    fn how_long_a_change_was_kept_is_whole_days_or_under_one() {
        assert_eq!(kept_for(100, 100 + 3_600_000), "under a day");
        assert_eq!(kept_for(0, 24 * 60 * 60 * 1000), "1 day");
        assert_eq!(kept_for(0, 3 * 24 * 60 * 60 * 1000 + 5), "3 days");
        assert_eq!(kept_for(500, 100), "under a day");
    }
}
