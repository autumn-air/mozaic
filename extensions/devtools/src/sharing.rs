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

const CATALOG: &str = mozaic_catalog::PACKAGE;
const ASKS_TO_BUILD: &str = "--yes to build and add it.";
const ASKS_TO_ADD: &str = "--yes to add it.";
const COMPILES_NOTHING: &str = "It has nothing to compile";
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
        needs_tools: None,
    }
}

fn reviewed(url: &str, output: &Output) -> Preview {
    let (last, review) = match output.lines.split_last() {
        Some((last, review)) => (last.as_str(), review),
        None => ("", &[][..]),
    };
    let compiles = || !review.iter().any(|line| line.starts_with(COMPILES_NOTHING));
    let lacked = output.code == Some(tooling::LACKING);
    let asks_to_build = last.ends_with(ASKS_TO_BUILD);
    let ok = asks_to_build || last.ends_with(ASKS_TO_ADD) || (lacked && !review.is_empty());
    let said = if ok { review } else { &output.lines };
    Preview {
        needs_tools: (lacked || (asks_to_build && compiles())).then_some(true),
        ..previewed(url, ok, said)
    }
}

fn checked_source(url: &str, output: &Output) -> Shown {
    let preview = reviewed(url, output);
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

async fn lacked(tools: &Tools, url: &str, output: &Output) -> Option<String> {
    if output.code != Some(tooling::LACKING) {
        return None;
    }
    Some(tooling::stopped(tools, Doing::Adding, url, output.tail(1)).await)
}

async fn looked_over(tools: &Tools, url: &str, args: &[&str]) -> Shown {
    let output = Process::run(&tools.cli(args)).await;
    lacked(tools, url, &output).await;
    checked_source(url, &output)
}

async fn checked(tools: &Tools, url: &str) -> Shown {
    let prebuilt = tools.cli(&["ext", "add", url, "--prebuilt", "--json"]);
    match checked_prebuilt(url, &Process::run(&prebuilt).await) {
        Checked::Shown(shown) => shown,
        Checked::NoRelease => looked_over(tools, url, &["ext", "add", url]).await,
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
    let built = looked_over(&tools, &url, &["ext", "add", &url, "--build"]).await;
    let reply = match routes.show(built).await {
        Ok(()) => BuildExtensionReply::Ok { value: () },
        Err(value) => BuildExtensionReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<BuildExtension>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn add(tools: Tools, routes: Routes, url: String, id: String) {
    let route = routes.of(&url);
    let args = match adding(&url, route.as_ref()) {
        Ok(args) => args,
        Err(reason) => return answer::<AddExtension>(&id, Err(reason)),
    };
    let output = Process::run(&tools.cli(&args)).await;
    if let Some(missing) = lacked(&tools, &url, &output).await {
        if let Err(reason) = routes.show(checked_source(&url, &output)).await {
            eprintln!("couldn't tell the catalog what {url} needs: {reason}");
        }
        return answer::<AddExtension>(&id, Err(missing));
    }
    let said = output.tail(1);
    if !output.succeeded() {
        return answer::<AddExtension>(&id, Err(said));
    }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://github.com/kim/github-prs";
    const REVIEW: &str = "kim:github-prs 0.3.0, from release v0.3.0 of https://github.com/kim/github-prs\n  Its author built these files. They say they used commit 1a2b3c4d5e6f.\nkim:github-prs 0.3.0\nIt can\n  notify";
    const WAITING: &str =
        r#"{"result":"add","from":null,"to":"0.3.0","id":"5e55e55e","link":null}"#;

    fn said(code: i32, text: &str) -> Output {
        Output {
            code: Some(code),
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    fn after(code: i32, text: &str) -> Preview {
        reviewed(URL, &said(code, text))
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
    fn a_source_is_remembered_only_when_it_can_be_built_or_added() {
        let asked = checked_source(
            URL,
            &said(
                1,
                "from there\nRun mozaic ext add it --yes to build and add it.",
            ),
        );
        assert!(asked.preview.ok);
        assert_eq!(asked.route, Some(Route::Source));
        let stopped = checked_source(
            URL,
            &said(
                4,
                "from there\nmozaic ext: this needs Rust, which isn't installed",
            ),
        );
        assert_eq!(stopped.preview.needs_tools, Some(true));
        assert_eq!(stopped.route, Some(Route::Source));
        let failed = checked_source(URL, &said(2, "mozaic ext: couldn't clone it"));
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
        let asked = after(
            1,
            &format!(
                "github-prs 0.3.0\n  Adds a prompt-line item\nfrom {URL}\nRun mozaic ext add {URL} --yes to build and add it."
            ),
        );
        assert!(asked.ok);
        assert_eq!(
            asked.said,
            format!("github-prs 0.3.0\n  Adds a prompt-line item\nfrom {URL}")
        );
        let built = after(
            1,
            &format!(
                "Building it runs code\nme:x 0.1.0\nIt can\n  notify\nRun mozaic ext add {URL} --yes to add it."
            ),
        );
        assert!(built.ok);
        assert_eq!(
            built.said,
            "Building it runs code\nme:x 0.1.0\nIt can\n  notify"
        );
        let failed = after(2, "mozaic: couldn't clone it: repository not found");
        assert!(!failed.ok);
        assert_eq!(
            failed.said,
            "mozaic: couldn't clone it: repository not found"
        );
        assert_eq!(failed.needs_tools, None);
    }

    #[test]
    fn a_review_needs_the_tools_when_the_next_step_compiles_something() {
        let asks = format!("Run mozaic ext add {URL} --yes to build and add it.");
        let crates = after(1, &format!("Building it runs code\n{asks}"));
        assert_eq!(crates.needs_tools, Some(true));
        let boasting = after(
            1,
            &format!("Building it runs code\n  message  It has nothing to compile\n{asks}"),
        );
        assert_eq!(boasting.needs_tools, Some(true));
        let theme = after(
            1,
            &format!("It has nothing to compile, so building it runs none of its code\n{asks}"),
        );
        assert!(theme.ok);
        assert_eq!(theme.needs_tools, None);
        let built = after(
            1,
            &format!("It can\n  notify\nRun mozaic ext add {URL} --yes to add it."),
        );
        assert_eq!(built.needs_tools, None);
    }

    #[test]
    fn a_command_that_lacked_the_tools_keeps_its_review_so_it_can_go_on_once_they_are_there() {
        let stopped = "mozaic ext: this needs Rust and wasm-tools, which aren't installed; run mozaic doctor --building";
        let building = after(
            4,
            &format!("Building it runs code\n  repo {URL}\n{stopped}"),
        );
        assert!(building.ok);
        assert_eq!(
            building.said,
            format!("Building it runs code\n  repo {URL}")
        );
        assert_eq!(building.needs_tools, Some(true));
        let cloning = after(4, stopped);
        assert!(!cloning.ok);
        assert_eq!(cloning.said, stopped);
        assert_eq!(cloning.needs_tools, Some(true));
    }
}
