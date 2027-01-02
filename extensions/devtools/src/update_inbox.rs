use mozaic_attention::{Action, Clear, Raise, Severity, Signal, Signals};
use mozaic_catalog::{ExtensionUpdate, UpdateState};
use mozaic_wit_json::WitResult;
use serde_json::json;

use crate::mozaic_devtools::{UpdateChecks, UpdatesTold};

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;
const KEY: &str = "extension-updates";
const PREVIEW: &str = "mozaic:devtools/preview-extension-update";
const SHOW: &str = "mozaic:catalog/show";

#[derive(Debug, PartialEq)]
enum Say {
    Nothing,
    Clear,
    Raise(Raise),
}

#[derive(Debug, PartialEq)]
struct Plan {
    say: Say,
    told: Vec<String>,
}

fn short(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn told_as(update: &ExtensionUpdate) -> String {
    format!(
        "{} {}",
        update.name,
        update.id.as_deref().unwrap_or_default()
    )
}

fn action(label: &str, strm: &str, request: &str, payload: String) -> Action {
    Action {
        label: label.to_owned(),
        strm: strm.to_owned(),
        request: request.to_owned(),
        payload,
        emphasis: None,
    }
}

fn line(updates: &[&ExtensionUpdate]) -> Option<Raise> {
    let open = || {
        action(
            "Open Extensions",
            CATALOG,
            SHOW,
            json!({ "pkg": null }).to_string(),
        )
    };
    let (title, button) = match updates {
        [] => return None,
        [only] => {
            let latest = only.latest.as_deref().unwrap_or("a newer version");
            (
                format!("{} has an update: {latest}", short(&only.name)),
                action(
                    "Update…",
                    STREAM,
                    PREVIEW,
                    json!({ "name": only.name }).to_string(),
                ),
            )
        }
        [one, other] => (
            format!(
                "{} and {} have updates",
                short(&one.name),
                short(&other.name)
            ),
            open(),
        ),
        many => (format!("{} extensions have updates", many.len()), open()),
    };
    Some(Raise {
        key: KEY.to_owned(),
        severity: Severity::Info,
        title,
        detail: None,
        panel: None,
        workspace: None,
        actions: vec![button],
    })
}

fn says(signal: &Signal, raise: &Raise) -> bool {
    signal.title == raise.title && signal.actions == raise.actions
}

fn plan(
    known: &[ExtensionUpdate],
    running: &[&ExtensionUpdate],
    told: &[String],
    showing: Option<&Signal>,
) -> Plan {
    let is_ready = |update: &ExtensionUpdate| update.state == UpdateState::Ready;
    let waiting: Vec<&ExtensionUpdate> = running
        .iter()
        .copied()
        .filter(|update| is_ready(update))
        .collect();
    let to_tell: Vec<String> = waiting.iter().map(|update| told_as(update)).collect();
    let still_known: Vec<String> = known
        .iter()
        .filter(|update| is_ready(update))
        .map(told_as)
        .collect();
    let kept: Vec<String> = told
        .iter()
        .filter(|id| to_tell.contains(id) || showing.is_none() && still_known.contains(id))
        .cloned()
        .collect();
    let is_new = to_tell.iter().any(|id| !told.contains(id));
    let say = match (line(&waiting), showing) {
        (None, Some(_)) => Say::Clear,
        (Some(raise), _) if is_new => Say::Raise(raise),
        (Some(raise), Some(signal)) if !says(signal, &raise) => Say::Raise(raise),
        _ => Say::Nothing,
    };
    let told = kept
        .iter()
        .chain(to_tell.iter().filter(|id| !kept.contains(id)))
        .cloned()
        .collect();
    Plan { say, told }
}

fn shown() -> Result<Option<Signal>, String> {
    let signals = mozaic_reactor::query(ATTENTION, &Signals {})?;
    Ok(signals
        .into_iter()
        .find(|signal| signal.source == STREAM && signal.key == KEY))
}

async fn said(say: Say) -> Result<(), String> {
    let answer = match say {
        Say::Nothing => return Ok(()),
        Say::Clear => {
            let key = KEY.to_owned();
            mozaic_reactor::request(ATTENTION, &Clear { key }).await?
        }
        Say::Raise(raise) => mozaic_reactor::request(ATTENTION, &raise).await?,
    };
    match answer {
        WitResult::Ok { .. } => Ok(()),
        WitResult::Err { value } => Err(value),
    }
}

async fn told_about(known: &[ExtensionUpdate], running: &[&ExtensionUpdate]) -> Result<(), String> {
    let before = mozaic_reactor::query(STREAM, &UpdateChecks {})?
        .told
        .unwrap_or_default();
    let Plan { say, told } = plan(known, running, &before, shown()?.as_ref());
    said(say).await?;
    if told == before {
        return Ok(());
    }
    mozaic_reactor::emit(STREAM, &UpdatesTold { ids: told }, None)
}

pub async fn tell(known: &[ExtensionUpdate], running: &[&ExtensionUpdate]) {
    if let Err(reason) = told_about(known, running).await {
        eprintln!("telling you which extensions have updates: {reason}");
    }
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;

    fn at(name: &str, latest: &str, state: UpdateState) -> ExtensionUpdate {
        ExtensionUpdate {
            name: name.to_owned(),
            folder: format!("/data/installed/{}", name.replace(':', "-")),
            from: "https://github.com/kim/github-prs".to_owned(),
            have: "0.3.0".to_owned(),
            have_id: "aa".to_owned(),
            latest: Some(latest.to_owned()),
            id: Some(format!("id-of-{latest}")),
            state,
            said: None,
            problem: None,
        }
    }

    fn ready(name: &str, latest: &str) -> ExtensionUpdate {
        at(name, latest, UpdateState::Ready)
    }

    fn showing(raise: &Raise) -> Signal {
        Signal {
            source: STREAM.to_owned(),
            key: raise.key.clone(),
            severity: raise.severity,
            title: raise.title.clone(),
            detail: raise.detail.clone(),
            panel: None,
            workspace: None,
            actions: raise.actions.clone(),
            raised_at: U64(1),
        }
    }

    struct Inbox {
        told: Vec<String>,
        line: Option<Raise>,
    }

    impl Inbox {
        fn empty() -> Self {
            Inbox {
                told: Vec::new(),
                line: None,
            }
        }

        fn hears(&mut self, known: &[ExtensionUpdate]) -> Say {
            let ready: Vec<&ExtensionUpdate> = known
                .iter()
                .filter(|update| update.state == UpdateState::Ready)
                .collect();
            self.hears_of(known, &ready)
        }

        fn hears_of(&mut self, known: &[ExtensionUpdate], running: &[&ExtensionUpdate]) -> Say {
            let shown = self.line.as_ref().map(showing);
            let Plan { say, told } = plan(known, running, &self.told, shown.as_ref());
            self.told = told;
            match &say {
                Say::Nothing => {}
                Say::Clear => self.line = None,
                Say::Raise(raise) => self.line = Some(raise.clone()),
            }
            say
        }
    }

    fn title(said: Say) -> String {
        match said {
            Say::Raise(raise) => raise.title,
            other => panic!("nothing was raised: {other:?}"),
        }
    }

    #[test]
    fn one_update_names_its_version_and_opens_it_and_more_open_extensions() {
        let [prs, queue, jar] = [
            ready("kim:github-prs", "0.4.0"),
            ready("queue", "0.2.0"),
            ready("bo:jar", "1.0.0"),
        ];
        let one = line(&[&prs]).unwrap();
        assert_eq!(one.key, "extension-updates");
        assert_eq!(one.severity, Severity::Info);
        assert_eq!(one.title, "github-prs has an update: 0.4.0");
        assert_eq!(one.detail, None);
        let [update] = one.actions.as_slice() else {
            panic!("{:?}", one.actions)
        };
        assert_eq!(update.label, "Update…");
        assert_eq!(update.strm, "mozaic:devtools");
        assert_eq!(update.request, "mozaic:devtools/preview-extension-update");
        assert_eq!(update.payload, r#"{"name":"kim:github-prs"}"#);

        let two = line(&[&prs, &queue]).unwrap();
        assert_eq!(two.title, "github-prs and queue have updates");
        let three = line(&[&prs, &queue, &jar]).unwrap();
        assert_eq!(three.title, "3 extensions have updates");
        for more in [two, three] {
            let [open] = more.actions.as_slice() else {
                panic!("{:?}", more.actions)
            };
            assert_eq!(open.label, "Open Extensions");
            assert_eq!(open.strm, "mozaic:catalog");
            assert_eq!(open.request, "mozaic:catalog/show");
            assert_eq!(open.payload, r#"{"pkg":null}"#);
        }
        assert_eq!(line(&[]), None);
    }

    #[test]
    fn an_update_is_told_once_and_a_line_you_dismissed_comes_back_only_for_a_newer_version() {
        let mut inbox = Inbox::empty();
        let out = [ready("kim:github-prs", "0.4.0")];
        assert_eq!(title(inbox.hears(&out)), "github-prs has an update: 0.4.0");
        assert_eq!(inbox.told, ["kim:github-prs id-of-0.4.0"]);
        assert_eq!(inbox.hears(&out), Say::Nothing);
        inbox.line = None;
        assert_eq!(inbox.hears(&out), Say::Nothing);
        let newer = [ready("kim:github-prs", "0.5.0")];
        assert_eq!(
            title(inbox.hears(&newer)),
            "github-prs has an update: 0.5.0"
        );
        assert_eq!(inbox.told, ["kim:github-prs id-of-0.5.0"]);
        assert_eq!(inbox.hears(&newer), Say::Nothing);
    }

    #[test]
    fn a_new_one_beside_one_you_dismissed_raises_a_line_about_both() {
        let mut inbox = Inbox::empty();
        let prs = ready("kim:github-prs", "0.4.0");
        inbox.hears(std::slice::from_ref(&prs));
        inbox.line = None;
        let both = [prs, ready("queue", "0.2.0")];
        assert_eq!(
            title(inbox.hears(&both)),
            "github-prs and queue have updates"
        );
    }

    #[test]
    fn taking_in_some_changes_the_words_only_while_the_line_shows_and_the_last_one_clears_it() {
        let both = [ready("kim:github-prs", "0.4.0"), ready("queue", "0.2.0")];
        let one_left = [
            at("kim:github-prs", "0.4.0", UpdateState::Current),
            both[1].clone(),
        ];
        let none_left = [
            one_left[0].clone(),
            at("queue", "0.2.0", UpdateState::Current),
        ];
        let mut shown = Inbox::empty();
        shown.hears(&both);
        assert_eq!(title(shown.hears(&one_left)), "queue has an update: 0.2.0");
        assert_eq!(shown.told, ["queue id-of-0.2.0"]);
        assert_eq!(shown.hears(&none_left), Say::Clear);
        assert!(shown.told.is_empty(), "{:?}", shown.told);
        assert_eq!(shown.hears(&none_left), Say::Nothing);

        let mut dismissed = Inbox::empty();
        dismissed.hears(&both);
        dismissed.line = None;
        assert_eq!(dismissed.hears(&one_left), Say::Nothing);
        assert_eq!(dismissed.told, ["queue id-of-0.2.0"]);
        assert_eq!(dismissed.hears(&none_left), Say::Nothing);
    }

    #[test]
    fn one_that_is_turned_off_leaves_the_line_and_is_told_again_when_it_is_back_unless_dismissed() {
        let out = [ready("kim:github-prs", "0.4.0")];
        let mut shown = Inbox::empty();
        shown.hears(&out);
        assert_eq!(shown.hears_of(&out, &[]), Say::Clear);
        assert_eq!(shown.hears_of(&out, &[]), Say::Nothing);
        assert_eq!(title(shown.hears(&out)), "github-prs has an update: 0.4.0");

        let mut dismissed = Inbox::empty();
        dismissed.hears(&out);
        dismissed.line = None;
        assert_eq!(dismissed.hears_of(&out, &[]), Say::Nothing);
        assert_eq!(dismissed.hears(&out), Say::Nothing);
    }

    #[test]
    fn only_what_is_ready_is_kept_as_told() {
        let mut inbox = Inbox::empty();
        inbox.hears(&[ready("kim:github-prs", "0.4.0")]);
        for state in [
            UpdateState::Unchecked,
            UpdateState::Current,
            UpdateState::Waits,
            UpdateState::Held,
            UpdateState::Failed,
        ] {
            inbox.told = vec!["kim:github-prs id-of-0.4.0".to_owned()];
            inbox.hears(&[at("kim:github-prs", "0.4.0", state)]);
            assert!(inbox.told.is_empty(), "{state:?}");
        }
    }
}
