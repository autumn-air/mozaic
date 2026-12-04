use crate::mozaic_agent::LimitWindow;

pub fn named(window: LimitWindow) -> &'static str {
    match window {
        LimitWindow::FiveHour => "5-hour limit",
        LimitWindow::SevenDay => "weekly limit",
        LimitWindow::SevenDayOpus => "weekly Opus limit",
        LimitWindow::SevenDaySonnet => "weekly Sonnet limit",
        LimitWindow::Overage => "extra usage",
    }
}

pub fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

pub fn resetting(resets: Option<&str>) -> String {
    resets.map_or_else(String::new, |resets| format!(" · resets {resets}"))
}

pub fn reached(window: LimitWindow, resets: Option<&str>) -> String {
    format!(
        "{} reached{}",
        capitalized(named(window)),
        resetting(resets)
    )
}
