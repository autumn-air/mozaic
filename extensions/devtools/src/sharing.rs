use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use mozaic_catalog::{NotePreview, NotePreviewReply, Preview};
use mozaic_reactor::{Output, Process};
use serde::Deserialize;

use crate::customizing::{Tools, answer};
use crate::mozaic_devtools::{
    AddExtension, BuildExtension, BuildExtensionReply, PreviewExtension, PreviewExtensionReply,
};
use crate::updating::{self, Updates};

const CATALOG: &str = mozaic_catalog::PACKAGE;
const ASKS_TO_ADD: [&str; 2] = ["--yes to build and add it.", "--yes to add it."];
const WAITS: i32 = 1;
const NO_RELEASE: i32 = 3;
const TO_ADD: &str = "add";
const CHECK_AGAIN: &str = "Check it again first";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    Source,
    Prebuilt { id: String },
}

#[derive(Clone, Default)]
pub struct Routes(Rc<RefCell<HashMap<String, Route>>>);

#[derive(Debug, PartialEq)]
struct Shown {
    preview: Preview,
    route: Option<Route>,
}

#[derive(Debug, PartialEq)]
enum Checked {
    NoRelease,
    Shown(Shown),
}

#[derive(Deserialize)]
struct Told {
    result: String,
    id: String,
}

impl Routes {
    fn of(&self, url: &str) -> Option<Route> {
        self.0.borrow().get(url).cloned()
    }

    async fn show(&self, Shown { preview, route }: Shown) -> Result<(), String> {
        let url = preview.url.clone();
        self.0.borrow_mut().remove(&url);
        noted(preview).await?;
        if let Some(route) = route {
            self.0.borrow_mut().insert(url, route);
        }
        Ok(())
    }
}

fn previewed(url: &str, ok: bool, said: &[String]) -> Preview {
    Preview {
        url: url.to_owned(),
        ok,
        added: false,
        said: said.join("\n").trim().to_owned(),
    }
}

fn reviewed(url: &str, lines: &[String]) -> Preview {
    match lines.split_last() {
        Some((last, review)) if ASKS_TO_ADD.iter().any(|asks| last.ends_with(asks)) => {
            previewed(url, true, review)
        }
        _ => previewed(url, false, lines),
    }
}

fn checked_source(url: &str, lines: &[String]) -> Shown {
    let preview = reviewed(url, lines);
    let route = preview.ok.then_some(Route::Source);
    Shown { preview, route }
}

fn waiting(output: &Output) -> Option<(String, &[String])> {
    let (last, review) = output.lines.split_last()?;
    let told: Told = serde_json::from_str(last).ok()?;
    (output.code == Some(WAITS) && told.result == TO_ADD).then_some((told.id, review))
}

fn checked_prebuilt(url: &str, output: &Output) -> Checked {
    if output.code == Some(NO_RELEASE) {
        return Checked::NoRelease;
    }
    Checked::Shown(match waiting(output) {
        Some((id, review)) => Shown {
            preview: previewed(url, true, review),
            route: Some(Route::Prebuilt { id }),
        },
        None => Shown {
            preview: previewed(url, false, &output.lines),
            route: None,
        },
    })
}

fn adding<'a>(url: &'a str, route: Option<&'a Route>) -> Result<Vec<&'a str>, String> {
    let how = match route {
        Some(Route::Source) => vec!["--yes"],
        Some(Route::Prebuilt { id }) => vec!["--prebuilt", "--expect", id, "--yes"],
        None => return Err(CHECK_AGAIN.to_owned()),
    };
    Ok([vec!["ext", "add", url], how].concat())
}

async fn noted(preview: Preview) -> Result<(), String> {
    match mozaic_reactor::request(CATALOG, &NotePreview { preview }).await? {
        NotePreviewReply::Ok { .. } => Ok(()),
        NotePreviewReply::Err { value } => Err(value),
    }
}

async fn checked(tools: &Tools, url: &str) -> Shown {
    let prebuilt = tools.cli(&["ext", "add", url, "--prebuilt", "--json"]);
    match checked_prebuilt(url, &Process::run(&prebuilt).await) {
        Checked::Shown(shown) => shown,
        Checked::NoRelease => {
            let source = Process::run(&tools.cli(&["ext", "add", url])).await;
            checked_source(url, &source.lines)
        }
    }
}

pub async fn preview(tools: Tools, routes: Routes, url: String, id: String) {
    let reply = match routes.show(checked(&tools, &url).await).await {
        Ok(()) => PreviewExtensionReply::Ok { value: () },
        Err(value) => PreviewExtensionReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<PreviewExtension>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn build(tools: Tools, routes: Routes, url: String, id: String) {
    let output = Process::run(&tools.cli(&["ext", "add", &url, "--build"])).await;
    let reply = match routes.show(checked_source(&url, &output.lines)).await {
        Ok(()) => BuildExtensionReply::Ok { value: () },
        Err(value) => BuildExtensionReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<BuildExtension>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn add(tools: Tools, routes: Routes, updates: Updates, url: String, id: String) {
    let route = routes.of(&url);
    let args = match adding(&url, route.as_ref()) {
        Ok(args) => args,
        Err(reason) => return answer::<AddExtension>(&id, Err(reason)),
    };
    let output = Process::run(&tools.cli(&args)).await;
    let said = output.tail(1);
    if !output.succeeded() {
        return answer::<AddExtension>(&id, Err(said));
    }
    let added = Preview {
        url,
        ok: true,
        added: true,
        said: said.clone(),
    };
    if let Err(reason) = noted(added).await {
        eprintln!("couldn't tell the catalog an extension was added: {reason}");
    }
    answer::<AddExtension>(&id, Ok(said));
    updating::look(tools, updates).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    const URL: &str = "https://github.com/kim/github-prs";
    const REVIEW: &str = "kim:github-prs 0.3.0, from release v0.3.0 of https://github.com/kim/github-prs\n  Its author built these files. They say they used commit 1a2b3c4d5e6f.\nkim:github-prs 0.3.0\nIt can\n  notify";
    const WAITING: &str =
        r#"{"result":"add","from":null,"to":"0.3.0","id":"5e55e55e","link":null}"#;

    fn prebuilt(code: i32, text: &str) -> Checked {
        checked_prebuilt(
            URL,
            &Output {
                code: Some(code),
                lines: lines(text),
            },
        )
    }

    #[test]
    fn a_prebuilt_release_that_waits_for_a_yes_can_be_added_by_the_id_that_was_reviewed() {
        assert_eq!(
            prebuilt(1, &format!("{REVIEW}\n{WAITING}")),
            Checked::Shown(Shown {
                preview: Preview {
                    url: URL.into(),
                    ok: true,
                    added: false,
                    said: REVIEW.into(),
                },
                route: Some(Route::Prebuilt {
                    id: "5e55e55e".into()
                }),
            })
        );
    }

    #[test]
    fn only_an_address_without_a_prebuilt_release_goes_on_to_its_source() {
        assert_eq!(
            prebuilt(3, "mozaic ext: it has no prebuilt release"),
            Checked::NoRelease
        );
        let refused = "mozaic ext: its release v0.3.0 can't be installed: it holds lib/x.dylib";
        let asks = "Run mozaic ext add it --yes to build and add it.";
        for (code, said) in [
            (2, refused),
            (2, WAITING),
            (2, asks),
            (1, refused),
            (1, asks),
            (
                1,
                r#"{"result":"added","from":null,"to":"0.3.0","id":"5e55e55e","link":null}"#,
            ),
            (0, WAITING),
            (101, "it stopped"),
        ] {
            assert_eq!(
                prebuilt(code, said),
                Checked::Shown(Shown {
                    preview: Preview {
                        url: URL.into(),
                        ok: false,
                        added: false,
                        said: said.into(),
                    },
                    route: None,
                }),
                "{code}: {said}"
            );
        }
    }

    #[test]
    fn a_source_is_remembered_only_when_it_can_be_built_or_added() {
        let asked = checked_source(
            URL,
            &lines("from there\nRun mozaic ext add it --yes to build and add it."),
        );
        assert!(asked.preview.ok);
        assert_eq!(asked.route, Some(Route::Source));
        let failed = checked_source(URL, &lines("mozaic ext: couldn't clone it"));
        assert!(!failed.preview.ok);
        assert_eq!(failed.route, None);
    }

    #[test]
    fn adding_takes_the_route_that_was_reviewed_and_none_asks_for_a_new_check() {
        assert_eq!(
            adding(URL, Some(&Route::Source)),
            Ok(vec!["ext", "add", URL, "--yes"])
        );
        let reviewed = Route::Prebuilt {
            id: "5e55e55e".into(),
        };
        assert_eq!(
            adding(URL, Some(&reviewed)),
            Ok(vec![
                "ext",
                "add",
                URL,
                "--prebuilt",
                "--expect",
                "5e55e55e",
                "--yes"
            ])
        );
        assert_eq!(adding(URL, None), Err("Check it again first".to_owned()));
    }

    #[test]
    fn a_review_that_stops_to_ask_can_be_added_and_anything_else_says_why_not() {
        let url = "https://github.com/kim/github-prs";
        let asked = reviewed(
            url,
            &lines(&format!(
                "github-prs 0.3.0\n  Adds a prompt-line item\nfrom {url}\nRun mozaic ext add {url} --yes to build and add it."
            )),
        );
        assert!(asked.ok);
        assert_eq!(
            asked.said,
            format!("github-prs 0.3.0\n  Adds a prompt-line item\nfrom {url}")
        );
        let built = reviewed(
            url,
            &lines(&format!(
                "Building it runs code\nme:x 0.1.0\nIt can\n  notify\nRun mozaic ext add {url} --yes to add it."
            )),
        );
        assert!(built.ok);
        assert_eq!(
            built.said,
            "Building it runs code\nme:x 0.1.0\nIt can\n  notify"
        );
        let failed = reviewed(
            url,
            &lines("mozaic: couldn't clone it: repository not found"),
        );
        assert!(!failed.ok);
        assert_eq!(
            failed.said,
            "mozaic: couldn't clone it: repository not found"
        );
    }
}
