use mozaic_catalog::{NotePreview, NotePreviewReply, Preview};
use mozaic_reactor::Process;

use crate::customizing::{Tools, answer};
use crate::mozaic_devtools::{
    AddExtension, BuildExtension, BuildExtensionReply, PreviewExtension, PreviewExtensionReply,
};

const CATALOG: &str = mozaic_catalog::PACKAGE;
const ASKS_TO_ADD: [&str; 2] = ["--yes to build and add it.", "--yes to add it."];

pub fn reviewed(url: &str, lines: &[String]) -> Preview {
    let (ok, said) = match lines.split_last() {
        Some((last, review)) if ASKS_TO_ADD.iter().any(|asks| last.ends_with(asks)) => {
            (true, review)
        }
        _ => (false, lines),
    };
    Preview {
        url: url.to_owned(),
        ok,
        added: false,
        said: said.join("\n").trim().to_owned(),
    }
}

async fn noted(preview: Preview) -> Result<(), String> {
    match mozaic_reactor::request(CATALOG, &NotePreview { preview }).await? {
        NotePreviewReply::Ok { .. } => Ok(()),
        NotePreviewReply::Err { value } => Err(value),
    }
}

pub async fn preview(tools: Tools, url: String, id: String) {
    let output = Process::run(&tools.cli(&["ext", "add", &url])).await;
    let reply = match noted(reviewed(&url, &output.lines)).await {
        Ok(()) => PreviewExtensionReply::Ok { value: () },
        Err(value) => PreviewExtensionReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<PreviewExtension>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn build(tools: Tools, url: String, id: String) {
    let output = Process::run(&tools.cli(&["ext", "add", &url, "--build"])).await;
    let reply = match noted(reviewed(&url, &output.lines)).await {
        Ok(()) => BuildExtensionReply::Ok { value: () },
        Err(value) => BuildExtensionReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<BuildExtension>(&id, &reply) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

pub async fn add(tools: Tools, url: String, id: String) {
    let output = Process::run(&tools.cli(&["ext", "add", &url, "--yes"])).await;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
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
