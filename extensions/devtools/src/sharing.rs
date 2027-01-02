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
use crate::tooling::{self, Doing};
use crate::updating::{self, Updates};

const CATALOG: &str = mozaic_catalog::PACKAGE;
const COMPILES_NOTHING: &str = "It has nothing to compile";
const WAITS: i32 = 1;
const NO_RELEASE: i32 = 3;
const TO_BUILD: &str = "build";
const TO_ADD: &str = "add";
const ADDED: &str = "added";
const CHECK_AGAIN: &str = "Check it again first";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    Source { id: String },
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
pub struct Told {
    pub result: String,
    pub from: Option<String>,
    pub to: String,
    pub id: String,
    pub link: Option<String>,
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
        needs_tools: None,
    }
}

pub fn ended(output: &Output) -> Option<(Told, &[String])> {
    let (last, said) = output.lines.split_last()?;
    Some((serde_json::from_str(last).ok()?, said))
}

fn waiting<'a>(output: &'a Output, results: &[&str]) -> Option<(Told, &'a [String])> {
    ended(output)
        .filter(|(told, _)| output.code == Some(WAITS) && results.contains(&told.result.as_str()))
}

pub fn compiles(review: &[String]) -> bool {
    !review.iter().any(|line| line.starts_with(COMPILES_NOTHING))
}

fn checked_source(url: &str, output: &Output, before: Option<&Route>) -> Shown {
    if let Some((told, review)) = waiting(output, &[TO_BUILD, TO_ADD]) {
        let needs_tools = (told.result == TO_BUILD && compiles(review)).then_some(true);
        return Shown {
            preview: Preview {
                needs_tools,
                ..previewed(url, true, review)
            },
            route: Some(Route::Source { id: told.id }),
        };
    }
    if output.code == Some(tooling::LACKING) {
        return stopped_for_tools(url, output, before);
    }
    Shown {
        preview: previewed(url, false, &output.lines),
        route: None,
    }
}

fn stopped_for_tools(url: &str, output: &Output, before: Option<&Route>) -> Shown {
    let (said, route) = match (output.lines.split_last(), before) {
        (Some((_, review)), Some(route)) if !review.is_empty() => (review, Some(route.clone())),
        _ => (&output.lines[..], None),
    };
    Shown {
        preview: Preview {
            needs_tools: Some(true),
            ..previewed(url, route.is_some(), said)
        },
        route,
    }
}

fn checked_prebuilt(url: &str, output: &Output) -> Checked {
    if output.code == Some(NO_RELEASE) {
        return Checked::NoRelease;
    }
    Checked::Shown(match waiting(output, &[TO_ADD]) {
        Some((Told { id, .. }, review)) => Shown {
            preview: previewed(url, true, review),
            route: Some(Route::Prebuilt { id }),
        },
        None => Shown {
            preview: previewed(url, false, &output.lines),
            route: None,
        },
    })
}

fn building<'a>(url: &'a str, route: Option<&'a Route>) -> Result<Vec<&'a str>, String> {
    match route {
        Some(Route::Source { id }) => {
            Ok(vec!["ext", "add", url, "--build", "--json", "--expect", id])
        }
        _ => Err(CHECK_AGAIN.to_owned()),
    }
}

fn adding<'a>(url: &'a str, route: Option<&'a Route>) -> Result<Vec<&'a str>, String> {
    let (from, id) = match route {
        Some(Route::Source { id }) => (vec![], id),
        Some(Route::Prebuilt { id }) => (vec!["--prebuilt"], id),
        None => return Err(CHECK_AGAIN.to_owned()),
    };
    let agreed = vec!["--yes", "--json", "--expect", id];
    Ok([vec!["ext", "add", url], from, agreed].concat())
}

fn put_in(output: &Output) -> Result<String, String> {
    match ended(output) {
        Some((told, [.., words])) if output.succeeded() && told.result == ADDED => {
            Ok(words.clone())
        }
        _ => Err(output.tail(1)),
    }
}

async fn noted(preview: Preview) -> Result<(), String> {
    match mozaic_reactor::request(CATALOG, &NotePreview { preview }).await? {
        NotePreviewReply::Ok { .. } => Ok(()),
        NotePreviewReply::Err { value } => Err(value),
    }
}

async fn lacked(tools: &Tools, url: &str, output: &Output) -> Option<String> {
    if output.code != Some(tooling::LACKING) {
        return None;
    }
    Some(tooling::stopped(tools, Doing::Adding, url, output.tail(1)).await)
}

async fn looked_over(tools: &Tools, url: &str, args: &[&str], before: Option<&Route>) -> Shown {
    let output = Process::run(&tools.cli(args)).await;
    lacked(tools, url, &output).await;
    checked_source(url, &output, before)
}

async fn checked(tools: &Tools, url: &str) -> Shown {
    let prebuilt = tools.cli(&["ext", "add", url, "--prebuilt", "--json"]);
    match checked_prebuilt(url, &Process::run(&prebuilt).await) {
        Checked::Shown(shown) => shown,
        Checked::NoRelease => looked_over(tools, url, &["ext", "add", url, "--json"], None).await,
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

async fn built(tools: &Tools, routes: &Routes, url: &str) -> Result<(), String> {
    let route = routes.of(url);
    let args = building(url, route.as_ref())?;
    let shown = looked_over(tools, url, &args, route.as_ref()).await;
    routes.show(shown).await
}

pub async fn build(tools: Tools, routes: Routes, url: String, id: String) {
    let reply = match built(&tools, &routes, &url).await {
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
    if let Some(missing) = lacked(&tools, &url, &output).await {
        if let Err(reason) = routes
            .show(checked_source(&url, &output, route.as_ref()))
            .await
        {
            eprintln!("couldn't tell the catalog what {url} needs: {reason}");
        }
        return answer::<AddExtension>(&id, Err(missing));
    }
    let said = match put_in(&output) {
        Ok(said) => said,
        Err(reason) => return answer::<AddExtension>(&id, Err(reason)),
    };
    let added = Preview {
        url,
        ok: true,
        added: true,
        said: said.clone(),
        needs_tools: None,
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

    const URL: &str = "https://github.com/kim/github-prs";
    const REVIEW: &str = "kim:github-prs 0.3.0, from release v0.3.0 of https://github.com/kim/github-prs\n  Its author built these files. They say they used commit 1a2b3c4d5e6f.\nkim:github-prs 0.3.0\nIt can\n  notify";
    const WAITING: &str =
        r#"{"result":"add","from":null,"to":"0.3.0","id":"5e55e55e","link":null}"#;
    const COMMIT: &str = "1a2b3c4d5e6f";

    fn said(code: i32, text: &str) -> Output {
        Output {
            code: Some(code),
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    fn told(result: &str) -> String {
        format!(r#"{{"result":"{result}","from":null,"to":"0.3.0","id":"{COMMIT}","link":null}}"#)
    }

    fn source() -> Route {
        Route::Source { id: COMMIT.into() }
    }

    fn after(code: i32, text: &str) -> Shown {
        checked_source(URL, &said(code, text), None)
    }

    fn after_a_look(code: i32, text: &str) -> Shown {
        checked_source(URL, &said(code, text), Some(&source()))
    }

    fn refused(text: &str) -> Shown {
        Shown {
            preview: Preview {
                url: URL.into(),
                ok: false,
                added: false,
                said: text.into(),
                needs_tools: None,
            },
            route: None,
        }
    }

    fn prebuilt(code: i32, text: &str) -> Checked {
        checked_prebuilt(URL, &said(code, text))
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
                    needs_tools: None,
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
                        needs_tools: None,
                    },
                    route: None,
                }),
                "{code}: {said}"
            );
        }
    }

    #[test]
    fn a_source_that_waits_for_a_yes_is_remembered_by_the_commit_that_was_shown() {
        for (result, review) in [
            ("build", "It has nothing to compile\n  repo     there"),
            (
                "add",
                "Building it runs code\nkim:github-prs 0.3.0\nIt can\n  notify",
            ),
        ] {
            assert_eq!(
                after(1, &format!("{review}\n{}", told(result))),
                Shown {
                    preview: Preview {
                        url: URL.into(),
                        ok: true,
                        added: false,
                        said: review.into(),
                        needs_tools: None,
                    },
                    route: Some(source()),
                },
                "{result}"
            );
        }
    }

    #[test]
    fn a_source_that_stops_without_a_result_to_wait_on_says_why_and_is_forgotten() {
        let changed = "mozaic ext: github-prs changed after you looked at it: it's at 2b now, not 1a; look at it again";
        let asks = "from there\nRun mozaic ext add it --expect 1a --yes to add it.";
        for (code, text) in [
            (2, "mozaic ext: couldn't clone it: repository not found"),
            (2, changed),
            (1, asks),
            (1, &told("update")),
            (1, &told("added")),
            (0, &told("added")),
            (2, &told("build")),
        ] {
            assert_eq!(after_a_look(code, text), refused(text), "{code}: {text}");
        }
    }

    #[test]
    fn building_takes_only_the_commit_that_was_shown_and_none_asks_for_a_new_check() {
        assert_eq!(
            building(URL, Some(&source())),
            Ok(vec![
                "ext", "add", URL, "--build", "--json", "--expect", COMMIT
            ])
        );
        let prebuilt = Route::Prebuilt {
            id: "5e55e55e".into(),
        };
        for route in [None, Some(&prebuilt)] {
            assert_eq!(building(URL, route), Err("Check it again first".to_owned()));
        }
    }

    #[test]
    fn adding_takes_only_what_was_reviewed_and_none_asks_for_a_new_check() {
        assert_eq!(
            adding(URL, Some(&source())),
            Ok(vec![
                "ext", "add", URL, "--yes", "--json", "--expect", COMMIT
            ])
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
                "--yes",
                "--json",
                "--expect",
                "5e55e55e"
            ])
        );
        assert_eq!(adding(URL, None), Err("Check it again first".to_owned()));
    }

    #[test]
    fn what_was_added_is_said_in_words_and_anything_else_is_why_it_wasnt() {
        let words = "added github-prs at 1a2b3c4d5e6f; Mozaic loads it within a few seconds";
        assert_eq!(
            put_in(&said(
                0,
                &format!("It can\n  notify\n{words}\n{}", told("added"))
            )),
            Ok(words.to_owned())
        );
        let failed = "mozaic ext: github-prs is yours already";
        assert_eq!(
            put_in(&said(2, &format!("It can\n{failed}"))),
            Err(failed.to_owned())
        );
        assert!(put_in(&said(1, &told("added"))).is_err());
        assert!(put_in(&said(0, &told("add"))).is_err());
    }

    #[test]
    fn a_review_needs_the_tools_when_the_next_step_compiles_something() {
        let needs = |review: &str, result: &str| {
            after(1, &format!("{review}\n{}", told(result)))
                .preview
                .needs_tools
        };
        let boasting = "Building it runs code\n  message  It has nothing to compile";
        let theme = "It has nothing to compile, so building it runs none of its code";
        assert_eq!(needs("Building it runs code", "build"), Some(true));
        assert_eq!(needs(boasting, "build"), Some(true));
        assert_eq!(needs(theme, "build"), None);
        assert_eq!(needs("It can\n  notify", "add"), None);
    }

    #[test]
    fn a_command_that_lacked_the_tools_keeps_its_review_so_it_can_go_on_once_they_are_there() {
        let stopped = "mozaic ext: this needs Rust and wasm-tools, which aren't installed; run mozaic doctor --building";
        let review = format!("Building it runs code\n  repo {URL}");
        let needing = |ok: bool, text: &str| Preview {
            ok,
            needs_tools: Some(true),
            ..refused(text).preview
        };
        assert_eq!(
            after_a_look(4, &format!("{review}\n{stopped}")),
            Shown {
                preview: needing(true, &review),
                route: Some(source()),
            }
        );
        for cloning in [after(4, stopped), after_a_look(4, stopped)] {
            assert_eq!(
                cloning,
                Shown {
                    preview: needing(false, stopped),
                    route: None,
                }
            );
        }
    }
}
