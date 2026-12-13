use std::time::{SystemTime, UNIX_EPOCH};

use mozaic_attention::{Action, Raise, Severity};
use serde_json::json;

use crate::mozaic_devtools::{OfferSuggested, YourExtension, Yours};
use crate::names::in_days;
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;
const SHOW: &str = "mozaic:catalog/show";
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const KEPT_FOR_DAYS: u64 = 7;
const CHECK_EVERY_MS: u32 = 60 * 60 * 1000;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

pub fn due(yours: &YourExtension, now: u64) -> Option<u32> {
    let changed = yours
        .changes
        .as_ref()
        .is_some_and(|files| !files.is_empty());
    let kept_since = yours.kept_since.as_ref()?.0;
    let days = now.saturating_sub(kept_since) / DAY_MS;
    let waiting = yours.suggested.is_none() && yours.offered.is_none();
    (waiting && changed && days >= KEPT_FOR_DAYS).then(|| u32::try_from(days).unwrap_or(u32::MAX))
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
        panel: None,
        workspace: None,
        actions: vec![Action {
            label: "Open its page".to_owned(),
            strm: CATALOG.to_owned(),
            request: SHOW.to_owned(),
            payload: json!({ "pkg": format!("mozaic:{}", yours.name) }).to_string(),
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

async fn suggest_due() {
    let yours = match mozaic_reactor::query(STREAM, &Yours {}) {
        Ok(yours) => yours,
        Err(reason) => return eprintln!("listing your extensions to suggest offers: {reason}"),
    };
    let now = now();
    for each in &yours {
        if let Some(days) = due(each, now)
            && let Err(reason) = suggested(each, days).await
        {
            eprintln!("suggesting that {} be offered back: {reason}", each.name);
        }
    }
}

pub async fn follow_kept() {
    loop {
        suggest_due().await;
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
        }
    }

    #[test]
    fn a_week_after_the_changes_were_first_seen_offering_them_back_is_due() {
        let at = |days: u64, extra: u64| KEPT_AT + days * DAY_MS + extra;
        assert_eq!(due(&copy(), at(6, DAY_MS - 1)), None);
        assert_eq!(due(&copy(), at(7, 0)), Some(7));
        assert_eq!(due(&copy(), at(8, 1000)), Some(8));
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
            assert_eq!(due(&each, later), None);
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
