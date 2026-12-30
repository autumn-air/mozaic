use std::collections::HashSet;
use std::time::Duration;

use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event};

use crate::kept::{collected, row_of};
use crate::mozaic_attention::{
    Clear, ClearNotices, ClearNoticesReply, ClearReply, Dismiss, DismissReply, DismissRows,
    DismissRowsReply, Dismissed, Notify, Outcome, Raise, RaiseReply, Reactor, RestoreRows,
    RestoreRowsReply, RunFinished, RunFinishedReply, Settings, Severity, Signal, SignalCleared,
    SignalRaised, SignalRestored, Signals,
};
use mozaic_ui::Undo;

const ATTENTION: &str = crate::mozaic_attention::PACKAGE;
const AGENT: &str = "mozaic:agent";
const DEVTOOLS: &str = "mozaic:devtools";

fn announces(notify: Notify, source: &str, severity: Severity) -> bool {
    if source == DEVTOOLS {
        return false;
    }
    match notify {
        Notify::NeedsYou => collected(&severity),
        Notify::Approvals => source == AGENT && severity == Severity::Warn,
        Notify::Off => false,
    }
}

fn announce(raised: &SignalRaised) {
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    if announces(settings.notify, &raised.source, raised.severity) {
        mozaic_reactor::notify("Mozaic", &raised.title, settings.bounce_dock);
    }
}

fn announcement(what: &str, outcome: &Outcome, took: Duration) -> (Severity, String) {
    let took = mozaic_quote::took(took);
    match outcome {
        Outcome::Finished => (Severity::Ok, format!("{what} finished in {took}")),
        Outcome::Failed { value } => (
            Severity::Bad,
            format!("{what} failed after {took} (exit {value})"),
        ),
        Outcome::Stopped => (Severity::Info, format!("{what} stopped after {took}")),
    }
}

fn undo_of(dismissed: &[Signal]) -> Option<Undo> {
    let label = match dismissed {
        [] => return None,
        [only] => format!("Dismissed {}", only.title),
        many => format!("Dismissed {} items", many.len()),
    };
    let rows: Vec<String> = dismissed
        .iter()
        .map(|signal| row_of(&signal.source, &signal.key))
        .collect();
    Some(Undo {
        label,
        request: format!("{ATTENTION}/restore-rows"),
        payload: serde_json::json!({ "rows": rows }).to_string(),
        seconds: None,
    })
}

fn named(row: &str) -> Option<(String, String)> {
    serde_json::from_str(row).ok()
}

#[derive(Default)]
pub struct Attention {
    showing: Option<HashSet<(String, String)>>,
}

impl Attention {
    fn showing(&mut self) -> Result<&mut HashSet<(String, String)>, String> {
        if self.showing.is_none() {
            let signals = mozaic_reactor::query(ATTENTION, &Signals {})?;
            let showing = signals
                .into_iter()
                .map(|signal| (signal.source, signal.key))
                .collect();
            self.showing = Some(showing);
        }
        self.showing
            .as_mut()
            .ok_or_else(|| "attention lost track of its signals".to_owned())
    }

    fn raised(&mut self, raised: &SignalRaised, caused_by: &str) -> Result<(), String> {
        if !collected(&raised.severity) {
            let key = (raised.source.clone(), raised.key.clone());
            if self.showing()?.remove(&key) {
                let cleared = SignalCleared {
                    source: raised.source.clone(),
                    key: raised.key.clone(),
                };
                mozaic_reactor::emit(ATTENTION, &cleared, Some(caused_by))?;
            }
            return Ok(());
        }
        let fresh = self
            .showing()?
            .insert((raised.source.clone(), raised.key.clone()));
        mozaic_reactor::emit(ATTENTION, raised, Some(caused_by))?;
        if fresh {
            announce(raised);
        }
        Ok(())
    }
}

impl Restarted for Attention {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        self.showing = None;
        Ok(())
    }
}

impl Reactor for Attention {
    fn raise(&mut self, event: Event<Raise>) -> Result<Answer<RaiseReply>, String> {
        let Event {
            id,
            source,
            payload,
            ..
        } = event;
        if payload.key.trim().is_empty() || payload.title.trim().is_empty() {
            let value = "a signal needs a key and a title".to_owned();
            return Ok(Answer::Now(RaiseReply::Err { value }));
        }
        let raised = SignalRaised {
            source,
            key: payload.key,
            severity: payload.severity,
            title: payload.title,
            detail: payload.detail.filter(|detail| !detail.trim().is_empty()),
            panel: payload.panel,
            workspace: payload.workspace,
            actions: payload.actions,
        };
        self.raised(&raised, &id)?;
        Ok(Answer::Now(RaiseReply::Ok { value: () }))
    }

    fn run_finished(
        &mut self,
        event: Event<RunFinished>,
    ) -> Result<Answer<RunFinishedReply>, String> {
        let Event {
            id,
            source,
            payload,
            ..
        } = event;
        let RunFinished {
            key,
            what,
            outcome,
            took_ms,
            panel,
        } = payload;
        let (severity, title) = announcement(&what, &outcome, Duration::from_millis(took_ms.0));
        let raised = SignalRaised {
            source,
            key,
            severity,
            title,
            detail: None,
            panel,
            workspace: None,
            actions: Vec::new(),
        };
        self.raised(&raised, &id)?;
        Ok(Answer::Now(RunFinishedReply::Ok { value: () }))
    }

    fn clear(&mut self, event: Event<Clear>) -> Result<Answer<ClearReply>, String> {
        let Event {
            id,
            source,
            payload,
            ..
        } = event;
        self.showing()?
            .remove(&(source.clone(), payload.key.clone()));
        let cleared = SignalCleared {
            source,
            key: payload.key,
        };
        mozaic_reactor::emit(ATTENTION, &cleared, Some(&id))?;
        Ok(Answer::Now(ClearReply::Ok { value: () }))
    }

    fn clear_notices(
        &mut self,
        event: Event<ClearNotices>,
    ) -> Result<Answer<ClearNoticesReply>, String> {
        let notices: Vec<_> = mozaic_reactor::query(ATTENTION, &Signals {})?
            .into_iter()
            .filter(|signal| signal.severity == Severity::Info)
            .collect();
        let mut cleared = 0u32;
        for signal in notices {
            self.showing()?
                .remove(&(signal.source.clone(), signal.key.clone()));
            let gone = SignalCleared {
                source: signal.source,
                key: signal.key,
            };
            mozaic_reactor::emit(ATTENTION, &gone, Some(&event.id))?;
            cleared += 1;
        }
        Ok(Answer::Now(ClearNoticesReply::Ok { value: cleared }))
    }

    fn dismiss(&mut self, event: Event<Dismiss>) -> Result<Answer<DismissReply>, String> {
        let Event { id, payload, .. } = event;
        self.showing()?
            .remove(&(payload.source.clone(), payload.key.clone()));
        let cleared = SignalCleared {
            source: payload.source,
            key: payload.key,
        };
        mozaic_reactor::emit(ATTENTION, &cleared, Some(&id))?;
        Ok(Answer::Now(DismissReply::Ok { value: () }))
    }

    fn dismiss_rows(
        &mut self,
        event: Event<DismissRows>,
    ) -> Result<Answer<DismissRowsReply>, String> {
        let dismissed: Vec<Signal> = mozaic_reactor::query(ATTENTION, &Signals {})?
            .into_iter()
            .filter(|signal| {
                event
                    .payload
                    .rows
                    .contains(&row_of(&signal.source, &signal.key))
            })
            .collect();
        for signal in &dismissed {
            self.showing()?
                .remove(&(signal.source.clone(), signal.key.clone()));
            let gone = SignalCleared {
                source: signal.source.clone(),
                key: signal.key.clone(),
            };
            mozaic_reactor::emit(ATTENTION, &gone, Some(&event.id))?;
        }
        Ok(Answer::Now(DismissRowsReply::Ok {
            value: Dismissed {
                cleared: u32::try_from(dismissed.len()).unwrap_or(u32::MAX),
                undo: undo_of(&dismissed),
            },
        }))
    }

    fn restore_rows(
        &mut self,
        event: Event<RestoreRows>,
    ) -> Result<Answer<RestoreRowsReply>, String> {
        for (source, key) in event.payload.rows.iter().filter_map(|row| named(row)) {
            let back = SignalRestored { source, key };
            mozaic_reactor::emit(ATTENTION, &back, Some(&event.id))?;
        }
        self.showing = None;
        Ok(Answer::Now(RestoreRowsReply::Ok { value: () }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_you_announces_what_isnt_ok_approvals_only_claudes_asks_and_off_nothing() {
        let asks = (AGENT, Severity::Warn);
        let failed = ("mozaic:terminal", Severity::Bad);
        let finished = ("mozaic:terminal", Severity::Ok);
        let heard = |notify| {
            [asks, failed, finished].map(|(source, severity)| announces(notify, source, severity))
        };
        assert_eq!(heard(Notify::NeedsYou), [true, true, false]);
        assert_eq!(heard(Notify::Approvals), [true, false, false]);
        assert_eq!(heard(Notify::Off), [false, false, false]);
    }

    #[test]
    fn devtools_suggestions_wait_in_the_inbox_without_a_notification() {
        for notify in [Notify::NeedsYou, Notify::Approvals, Notify::Off] {
            assert!(!announces(notify, DEVTOOLS, Severity::Info));
            assert!(!announces(notify, DEVTOOLS, Severity::Bad));
        }
    }

    #[test]
    fn a_run_is_announced_as_finished_failed_or_stopped_with_how_long_it_took() {
        let said =
            |outcome, seconds| announcement("npm test", &outcome, Duration::from_secs(seconds));
        assert_eq!(
            said(Outcome::Finished, 48),
            (Severity::Ok, "npm test finished in 48s".to_owned())
        );
        assert_eq!(
            said(Outcome::Failed { value: 1 }, 125),
            (
                Severity::Bad,
                "npm test failed after 2m 05s (exit 1)".to_owned()
            )
        );
        assert_eq!(
            said(Outcome::Stopped, 3723),
            (Severity::Info, "npm test stopped after 1h 02m".to_owned())
        );
    }
}
