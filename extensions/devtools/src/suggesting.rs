use std::time::{SystemTime, UNIX_EPOCH};

use mozaic_attention::{Action, Raise, Severity};
use serde_json::json;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{OfferSuggested, Settings, StoreSuggested, YourExtension, Yours};
use crate::names::in_days;
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;
const SHOW: &str = "mozaic:catalog/show";
pub const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const CHECK_EVERY_MS: u32 = 60 * 60 * 1000;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn days_since(since: u64, now: u64) -> u64 {
    now.saturating_sub(since) / DAY_MS
}

pub fn due(yours: &YourExtension, now: u64, nudge_after: u32) -> Option<u32> {
    let changed = yours
        .changes
        .as_ref()
        .is_some_and(|files| !files.is_empty());
    let kept_since = yours.kept_since.as_ref()?.0;
    let days = days_since(kept_since, now);
    let waiting = yours.suggested.is_none() && yours.offered.is_none();
    (waiting && changed && days >= u64::from(nudge_after))
        .then(|| u32::try_from(days).unwrap_or(u32::MAX))
}

pub fn store_due(yours: &YourExtension, now: u64, nudge_after: u32) -> Option<u32> {
    let not_a_copy = yours.changes.is_none();
    let made = yours.made.as_ref()?.0;
    let days = days_since(made, now);
    (not_a_copy && yours.store_suggested.is_none() && days >= u64::from(nudge_after))
        .then(|| u32::try_from(days).unwrap_or(u32::MAX))
}

fn kept_for(days: u32) -> String {
    if days == 7 {
        "a week".to_owned()
    } else {
        in_days(days)
    }
}

pub fn store_signal(yours: &YourExtension, days: u32) -> Raise {
    Raise {
        key: format!("list-in-store:{}", yours.name),
        severity: Severity::Info,
        title: format!(
            "You've kept {} for {}: list it in the store?",
            yours.name,
            kept_for(days)
        ),
        detail: None,
        panel: None,
        workspace: None,
        actions: vec![Action {
            label: "Open its page".to_owned(),
            strm: CATALOG.to_owned(),
            request: SHOW.to_owned(),
            payload: json!({ "pkg": format!("mozaic:{}", yours.name) }).to_string(),
            emphasis: None,
        }],
    }
}

pub fn signal(yours: &YourExtension, days: u32) -> Raise {
    Raise {
        key: format!("offer-it-back:{}", yours.name),
        severity: Severity::Info,
        title: format!(
            "You've kept your change to {} for {}: make a PR?",
            yours.name,
            in_days(days)
        ),
        detail: None,
        panel: None,
        workspace: None,
        actions: vec![Action {
            label: "Open its page".to_owned(),
            strm: CATALOG.to_owned(),
            request: SHOW.to_owned(),
            payload: json!({ "pkg": format!("mozaic:{}", yours.name) }).to_string(),
            emphasis: None,
        }],
    }
}

async fn suggested(yours: &YourExtension, days: u32) -> Result<(), String> {
    let fact = OfferSuggested {
        folder: yours.folder.clone(),
        days,
    };
    mozaic_reactor::emit(STREAM, &fact, None)?;
    progress::reported(&yours.folder).await;
    mozaic_reactor::request(ATTENTION, &signal(yours, days)).await?;
    Ok(())
}

async fn store_suggested(yours: &YourExtension, days: u32) -> Result<(), String> {
    let fact = StoreSuggested {
        folder: yours.folder.clone(),
        days,
    };
    mozaic_reactor::emit(STREAM, &fact, None)?;
    mozaic_reactor::request(ATTENTION, &store_signal(yours, days)).await?;
    Ok(())
}

async fn suggest_store(tools: &Tools, yours: &[YourExtension], now: u64, nudge_after: u32) {
    for each in yours {
        let Some(days) = store_due(each, now, nudge_after) else {
            continue;
        };
        if customizing::was_added(tools, &each.folder).await {
            continue;
        }
        if let Err(reason) = store_suggested(each, days).await {
            eprintln!(
                "suggesting that {} be listed in the store: {reason}",
                each.name
            );
        }
    }
}

async fn suggest_due(tools: &Tools) {
    let yours = match mozaic_reactor::query(STREAM, &Yours {}) {
        Ok(yours) => yours,
        Err(reason) => return eprintln!("listing your extensions to suggest offers: {reason}"),
    };
    let now = now();
    let nudge_after = match mozaic_reactor::settings::<Settings>() {
        Ok(settings) => settings.days_before_a_nudge,
        Err(reason) => return eprintln!("reading the days before a nudge: {reason}"),
    };
    suggest_store(tools, &yours, now, nudge_after).await;
    for each in &yours {
        if let Some(days) = due(each, now, nudge_after)
            && let Err(reason) = suggested(each, days).await
        {
            eprintln!("suggesting that {} be offered back: {reason}", each.name);
        }
    }
}

pub async fn follow_kept(tools: Tools) {
    loop {
        suggest_due(&tools).await;
        mozaic_reactor::sleep(CHECK_EVERY_MS).await;
    }
}

#[cfg(test)]
mod tests {
    use mozaic_common::ContentRef;
    use mozaic_wit_json::U64;

    use super::*;
    use crate::mozaic_devtools::ChangedFile;

    const KEPT_AT: u64 = 1_700_000_000_000;

    fn copy() -> YourExtension {
        YourExtension {
            name: "git".to_owned(),
            folder: "/yours/git".to_owned(),
            building: false,
            last: None,
            tested: None,
            offered: None,
            pull_request: None,
            changes: Some(vec![ChangedFile {
                path: "src/lib.rs".to_owned(),
                patch: ContentRef {
                    hash: "aa".to_owned(),
                    bytes: U64(10),
                },
                added: 1,
                removed: 0,
            }]),
            newer: None,
            kept_since: Some(U64(KEPT_AT)),
            suggested: None,
            made: None,
            reviewed: None,
            store_suggested: None,
            ready: None,
            listed: None,
            store_pull_request: None,
            unpushed: None,
            catch_up: None,
            repair: None,
        }
    }

    #[test]
    fn a_week_after_the_changes_were_first_seen_offering_them_back_is_due() {
        let at = |days: u64, extra: u64| KEPT_AT + days * DAY_MS + extra;
        assert_eq!(due(&copy(), at(6, DAY_MS - 1), 7), None);
        assert_eq!(due(&copy(), at(7, 0), 7), Some(7));
        assert_eq!(due(&copy(), at(8, 1000), 7), Some(8));
    }

    #[test]
    fn days_before_a_nudge_moves_when_offering_back_is_due() {
        let at = |days: u64| KEPT_AT + days * DAY_MS;
        assert_eq!(due(&copy(), at(7), 14), None);
        assert_eq!(due(&copy(), at(14), 14), Some(14));
        assert_eq!(due(&copy(), at(3), 3), Some(3));
    }

    fn own() -> YourExtension {
        YourExtension {
            name: "queue".to_owned(),
            folder: "/yours/queue".to_owned(),
            changes: None,
            kept_since: None,
            made: Some(U64(KEPT_AT)),
            ..copy()
        }
    }

    #[test]
    fn an_extension_you_made_or_linked_is_nudged_once_after_the_days_have_passed() {
        let at = |days: u64| KEPT_AT + days * DAY_MS;
        assert_eq!(store_due(&own(), at(6), 7), None);
        assert_eq!(store_due(&own(), at(7), 7), Some(7));
        assert_eq!(store_due(&own(), at(7), 14), None);
        let told = YourExtension {
            store_suggested: Some(7),
            ..own()
        };
        assert_eq!(store_due(&told, at(30), 7), None);
        let unseen = YourExtension {
            made: None,
            ..own()
        };
        assert_eq!(store_due(&unseen, at(30), 7), None);
    }

    #[test]
    fn a_copy_is_never_nudged_to_list_in_the_store() {
        assert_eq!(store_due(&copy(), KEPT_AT + 30 * DAY_MS, 7), None);
        let fresh = YourExtension {
            changes: Some(Vec::new()),
            made: Some(U64(KEPT_AT)),
            ..copy()
        };
        assert_eq!(store_due(&fresh, KEPT_AT + 30 * DAY_MS, 7), None);
    }

    #[test]
    fn the_store_line_is_a_quiet_info_that_opens_the_extensions_page() {
        let raised = store_signal(&own(), 7);
        assert_eq!(raised.severity, Severity::Info);
        assert_eq!(raised.key, "list-in-store:queue");
        assert_eq!(
            raised.title,
            "You've kept queue for a week: list it in the store?"
        );
        assert_eq!(raised.actions[0].label, "Open its page");
        assert_eq!(raised.actions[0].request, "mozaic:catalog/show");
        assert_eq!(raised.actions[0].payload, r#"{"pkg":"mozaic:queue"}"#);
        assert_eq!(
            store_signal(&own(), 10).title,
            "You've kept queue for 10 days: list it in the store?"
        );
    }

    #[test]
    fn nothing_is_due_without_changes_or_a_first_sighting_or_when_it_was_suggested_or_offered() {
        let later = KEPT_AT + 30 * DAY_MS;
        let unchanged = YourExtension {
            changes: Some(Vec::new()),
            ..copy()
        };
        let unseen = YourExtension {
            kept_since: None,
            ..copy()
        };
        let suggested = YourExtension {
            suggested: Some(7),
            ..copy()
        };
        let offered = YourExtension {
            offered: Some("https://github.com/autumn-air/mozaic/pull/7".to_owned()),
            ..copy()
        };
        for each in [unchanged, unseen, suggested, offered] {
            assert_eq!(due(&each, later, 7), None);
        }
    }

    #[test]
    fn the_signal_is_a_quiet_info_that_opens_the_copys_page() {
        let raised = signal(&copy(), 8);
        assert_eq!(raised.severity, Severity::Info);
        assert_eq!(raised.key, "offer-it-back:git");
        assert_eq!(
            raised.title,
            "You've kept your change to git for 8 days: make a PR?"
        );
        assert_eq!(raised.actions[0].request, "mozaic:catalog/show");
        assert_eq!(raised.actions[0].payload, r#"{"pkg":"mozaic:git"}"#);
    }
}
