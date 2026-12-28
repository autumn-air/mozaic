pub const RELOADED: &str = "it was reloaded";
pub const STARTED: &str = "Mozaic started";
const CRASH_AT: usize = 60;

#[cfg_attr(not(feature = "folds"), allow(dead_code))]
pub struct Cause {
    pub said: String,
    pub told: String,
    pub hover: String,
}

fn crash_headline(reason: &str) -> String {
    let headline = reason
        .split_once(':')
        .map_or(reason, |(head, _)| head)
        .trim();
    match headline.char_indices().nth(CRASH_AT) {
        Some((at, _)) => format!("{}…", &headline[..at]),
        None => headline.to_owned(),
    }
}

#[cfg(feature = "folds")]
pub fn crashed(reason: &str) -> bool {
    !matches!(reason, STARTED | RELOADED)
}

pub fn cause(reason: &str) -> Cause {
    match reason {
        STARTED => Cause {
            said: "Mozaic restarted".to_owned(),
            told: "Mozaic itself restarted".to_owned(),
            hover: "mozaicd stopped and started again".to_owned(),
        },
        RELOADED => Cause {
            said: "agent was reloaded".to_owned(),
            told: "the agent extension was reloaded".to_owned(),
            hover: "agent was reloaded, such as after a rebuild or Reload in Extensions".to_owned(),
        },
        crash => Cause {
            said: format!("agent crashed: {}", crash_headline(crash)),
            told: format!("the agent extension crashed ({crash})"),
            hover: crash.to_owned(),
        },
    }
}

#[cfg(all(feature = "reactor", target_arch = "wasm32"))]
pub fn cut_off_reason(reason: &str) -> String {
    format!("cut off when {}", cause(reason).said)
}

#[cfg(feature = "folds")]
pub fn duration(ms: u64) -> String {
    let seconds = ms / 1000;
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m {:02}s", seconds / 60, seconds % 60),
        _ => format!("{}h {:02}m", seconds / 3600, seconds % 3600 / 60),
    }
}
