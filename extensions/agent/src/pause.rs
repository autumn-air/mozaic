use mozaic_wit_json::U64;
use serde::{Deserialize, Serialize};

use crate::mozaic_agent::{LeftBehind, PauseNoted, PauseStarted, PauseWhy};

#[cfg_attr(not(feature = "folds"), allow(dead_code))]
pub const PAUSING: &str = "Pausing";
pub const PAUSED: &str = "Paused";

#[cfg_attr(not(feature = "folds"), allow(dead_code))]
#[derive(Clone, Serialize, Deserialize)]
pub struct Now {
    pub why: PauseWhy,
    pub reason: String,
    pub resumes_at: Option<u64>,
    pub settled: bool,
}

#[cfg_attr(not(feature = "folds"), allow(dead_code))]
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Pause {
    now: Option<Now>,
    #[serde(default)]
    left: Option<LeftBehind>,
}

#[cfg_attr(not(feature = "folds"), allow(dead_code))]
impl Pause {
    pub fn started(&mut self, started: PauseStarted) {
        self.now = Some(Now {
            why: started.why,
            reason: started.reason,
            resumes_at: started.resumes_at.map(|at| at.0),
            settled: false,
        });
    }

    pub fn settled(&mut self) {
        if let Some(now) = &mut self.now {
            now.settled = true;
        }
    }

    pub fn noted(&mut self, noted: PauseNoted) {
        self.left = Some(noted.left);
    }

    pub fn ended(&mut self) {
        self.now = None;
        self.left = None;
    }

    pub fn left(&self) -> Option<LeftBehind> {
        self.left.clone()
    }

    pub fn now(&self) -> Option<&Now> {
        self.now.as_ref()
    }

    pub fn pausing(&self) -> bool {
        self.now.as_ref().is_some_and(|now| !now.settled)
    }

    pub fn paused(&self) -> bool {
        self.now.as_ref().is_some_and(|now| now.settled)
    }

    pub fn counts_to(&self) -> Option<U64> {
        self.now.as_ref().and_then(|now| now.resumes_at).map(U64)
    }
}

pub fn waits_for_you(why: PauseWhy) -> bool {
    why == PauseWhy::You
}

#[cfg(any(test, all(feature = "reactor", target_arch = "wasm32")))]
pub mod told {
    use mozaic_attention::{Action, Kind, Raise, RaiseAs, Severity};
    use serde_json::json;

    use super::waits_for_you;
    use crate::mozaic_agent::{PACKAGE, PauseWhy};

    pub const YOU: &str = "you paused it";
    const ASKED_CUT: usize = 300;

    pub fn key(stream: &str) -> String {
        format!("{stream}/paused")
    }

    fn helpers_said(helpers: u32) -> String {
        match helpers {
            0 => String::new(),
            1 => " and 1 helper".to_owned(),
            count => format!(" and {count} helpers"),
        }
    }

    pub fn signal(stream: &str, name: &str, why: PauseWhy, reason: &str, helpers: u32) -> RaiseAs {
        let by = if helpers > 0 { "are" } else { "is" };
        let carries = if waits_for_you(why) {
            ""
        } else {
            ", and it carries on by itself"
        };
        RaiseAs {
            kind: Kind::Other,
            key: key(stream),
            severity: if waits_for_you(why) {
                Severity::Warn
            } else {
                Severity::Info
            },
            title: format!(
                "{name}{} {by} paused, {reason}{carries}",
                helpers_said(helpers)
            ),
            panel: Some(stream.to_owned()),
            workspace: None,
            detail: None,
            actions: vec![Action {
                label: "Resume".to_owned(),
                strm: stream.to_owned(),
                request: format!("{PACKAGE}/resume"),
                payload: json!({}).to_string(),
                emphasis: None,
            }],
        }
    }

    pub fn restart_signal(stream: &str, name: &str, said: &str, turn: u32) -> Raise {
        Raise {
            key: key(stream),
            severity: Severity::Info,
            title: format!("{name} is paused, {said}, and it carries on by itself"),
            panel: Some(stream.to_owned()),
            workspace: None,
            detail: None,
            actions: vec![Action {
                label: "Resume".to_owned(),
                strm: stream.to_owned(),
                request: format!("{PACKAGE}/carry-on-now"),
                payload: json!({ "turn": turn }).to_string(),
                emphasis: None,
            }],
        }
    }

    fn cut(text: &str) -> String {
        let text = text.trim();
        match text.char_indices().nth(ASKED_CUT) {
            Some((at, _)) => format!("{}…", &text[..at]),
            None => text.to_owned(),
        }
    }

    pub struct Helper {
        pub title: String,
        pub tools: u32,
        pub last: Option<String>,
    }

    fn helper_said(helper: &Helper) -> String {
        let calls = if helper.tools == 1 {
            "1 tool call".to_owned()
        } else {
            format!("{} tool calls", helper.tools)
        };
        match &helper.last {
            Some(last) => format!("“{}” after {calls} (last: `{last}`)", helper.title),
            None => format!("“{}” after {calls}", helper.title),
        }
    }

    pub fn carry_on(when: &str, reason: &str, asked: &str, helpers: &[Helper]) -> String {
        let at = if when.is_empty() {
            String::new()
        } else {
            format!(" at {when}")
        };
        let mut parts = vec![format!(
            "Your work was paused{at} ({reason}). Nothing that was running was cut in half: the tool call that was running finished before you stopped."
        )];
        if !asked.trim().is_empty() {
            parts.push(format!("You were working on: “{}”.", cut(asked)));
        }
        if !helpers.is_empty() {
            let said: Vec<String> = helpers.iter().map(helper_said).collect();
            parts.push(format!(
                "These helpers were paused with you, so they stopped: {}. Start them again if their work isn't done.",
                said.join("; ")
            ));
        }
        parts.push("Carry on where you left off.".to_owned());
        parts.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use mozaic_attention::Kind;

    use super::told::{Helper, YOU, carry_on, signal};
    use super::*;

    fn started(why: PauseWhy, resumes_at: Option<u64>) -> PauseStarted {
        PauseStarted {
            why,
            reason: "you paused it".to_owned(),
            resumes_at: resumes_at.map(U64),
        }
    }

    #[test]
    fn a_pause_is_pausing_until_everything_has_stopped_then_paused_until_it_ends() {
        let mut pause = Pause::default();
        assert!(!pause.pausing() && !pause.paused());
        pause.started(started(PauseWhy::You, None));
        assert!(pause.pausing() && !pause.paused());
        pause.settled();
        assert!(!pause.pausing() && pause.paused());
        pause.ended();
        assert!(pause.now().is_none());
    }

    #[test]
    fn only_a_pause_you_made_waits_for_you() {
        assert!(waits_for_you(PauseWhy::You));
        for why in [PauseWhy::Network, PauseWhy::UsageLimit, PauseWhy::Restart] {
            assert!(!waits_for_you(why));
        }
    }

    #[test]
    fn the_inbox_line_says_who_is_paused_why_and_offers_resume() {
        let line = signal("terminal:a", "Claude", PauseWhy::You, YOU, 2);
        assert_eq!(line.key, "terminal:a/paused");
        assert_eq!(line.kind, Kind::Other);
        assert_eq!(line.title, "Claude and 2 helpers are paused, you paused it");
        assert_eq!(line.actions[0].label, "Resume");
        assert_eq!(line.actions[0].request, "mozaic:agent/resume");
        let by_itself = signal(
            "terminal:a",
            "Claude",
            PauseWhy::Network,
            "the network dropped",
            0,
        );
        assert_eq!(
            by_itself.title,
            "Claude is paused, the network dropped, and it carries on by itself"
        );
    }

    #[test]
    fn a_restart_gets_one_line_whose_resume_sends_the_carry_on_now() {
        let line = super::told::restart_signal("terminal:a", "Claude", "agent was reloaded", 3);
        assert_eq!(
            line.title,
            "Claude is paused, agent was reloaded, and it carries on by itself"
        );
        assert_eq!(line.actions[0].request, "mozaic:agent/carry-on-now");
        assert_eq!(line.actions[0].payload, "{\"turn\":3}");
    }

    #[test]
    fn the_carry_on_says_when_why_what_it_was_doing_and_which_helpers_stopped() {
        let helpers = [Helper {
            title: "review".to_owned(),
            tools: 3,
            last: Some("Read a.rs".to_owned()),
        }];
        let told = carry_on("10:42am", "you paused it", "Run the tests", &helpers);
        assert!(told.starts_with("Your work was paused at 10:42am (you paused it)."));
        assert!(told.contains("You were working on: “Run the tests”."));
        assert!(told.contains("“review” after 3 tool calls (last: `Read a.rs`)"));
        assert!(told.ends_with("Carry on where you left off."));
        assert!(!carry_on("10:42am", "x", "", &[]).contains("helpers"));
        assert!(
            carry_on("", "you paused it", "", &[])
                .starts_with("Your work was paused (you paused it).")
        );
    }

    #[test]
    fn what_a_pause_left_behind_is_kept_until_it_ends() {
        let mut pause = Pause::default();
        assert!(pause.left().is_none());
        pause.started(started(PauseWhy::You, None));
        pause.noted(PauseNoted {
            left: LeftBehind {
                reason: "you paused it".to_owned(),
                asked: "Run the tests".to_owned(),
                at: U64(7),
                helpers: Vec::new(),
            },
        });
        assert_eq!(pause.left().unwrap().asked, "Run the tests");
        pause.ended();
        assert!(pause.left().is_none());
    }

    #[test]
    fn a_pause_that_resumes_by_itself_counts_to_when() {
        let mut pause = Pause::default();
        pause.started(started(PauseWhy::UsageLimit, Some(5_000)));
        assert_eq!(pause.counts_to(), Some(U64(5_000)));
    }
}
