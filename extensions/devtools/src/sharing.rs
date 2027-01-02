use mozaic_catalog::{NotePreview, NotePreviewReply, Preview};
use mozaic_reactor::{Output, Process};

use crate::customizing::{Tools, answer};
use crate::mozaic_devtools::{
    AddExtension, BuildExtension, BuildExtensionReply, PreviewExtension, PreviewExtensionReply,
};
use crate::tooling::{self, Doing};

const CATALOG: &str = mozaic_catalog::PACKAGE;
const ASKS_TO_BUILD: &str = "--yes to build and add it.";
const ASKS_TO_ADD: &str = "--yes to add it.";
const COMPILES_NOTHING: &str = "It has nothing to compile";

pub fn reviewed(url: &str, output: &Output) -> Preview {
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
        url: url.to_owned(),
        ok,
        added: false,
        said: said.join("\n").trim().to_owned(),
        needs_tools: (lacked || (asks_to_build && compiles())).then_some(true),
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

async fn looked_over(tools: &Tools, url: &str, args: &[&str]) -> Result<(), String> {
    let output = Process::run(&tools.cli(args)).await;
    lacked(tools, url, &output).await;
    noted(reviewed(url, &output)).await
}

pub async fn preview(tools: Tools, url: String, id: String) {
    let reply = match looked_over(&tools, &url, &["ext", "add", &url]).await {
        Ok(()) => PreviewExtensionReply::Ok { value: () },
        Err(value) => PreviewExtensionReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<PreviewExtension>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn build(tools: Tools, url: String, id: String) {
    let reply = match looked_over(&tools, &url, &["ext", "add", &url, "--build"]).await {
        Ok(()) => BuildExtensionReply::Ok { value: () },
        Err(value) => BuildExtensionReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<BuildExtension>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn add(tools: Tools, url: String, id: String) {
    let output = Process::run(&tools.cli(&["ext", "add", &url, "--yes"])).await;
    if let Some(missing) = lacked(&tools, &url, &output).await {
        if let Err(reason) = noted(reviewed(&url, &output)).await {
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

    fn after(code: i32, text: &str) -> Preview {
        let output = Output {
            code: Some(code),
            lines: text.lines().map(str::to_owned).collect(),
        };
        reviewed(URL, &output)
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
