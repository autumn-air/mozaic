use mozaic_file::Open;
use mozaic_reactor::Process;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{
    CatchUpFinished, CatchUpKeep, CatchUpKept, CatchUpLand, CatchUpResult, CatchUpShow,
    YourExtension,
};
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;
const FILE: &str = mozaic_file::PACKAGE;

fn current(name: &str, tools: &Tools) -> Result<YourExtension, String> {
    customizing::yours_at(&tools.folder(name))?
        .ok_or_else(|| format!("{name} isn't one of your extensions"))
}

async fn cli(tools: &Tools, name: &str, flag: &str) -> Result<String, String> {
    let output = Process::run(&tools.cli(&["ext", "catch-up", name, flag])).await;
    let said = output.text().trim().to_owned();
    if output.succeeded() {
        Ok(said)
    } else {
        Err(output.tail(2))
    }
}

async fn landed(tools: &Tools, name: &str) -> Result<String, String> {
    let yours = current(name, tools)?;
    let said = cli(tools, name, "--land").await?;
    if let Some(state) = &yours.catch_up {
        let finished = CatchUpFinished {
            folder: yours.folder.clone(),
            tip: state.tip.clone(),
            outcome: CatchUpResult::Landed,
            summary: format!("Caught up with Mozaic's update to {name}"),
            branch: None,
        };
        mozaic_reactor::emit(STREAM, &finished, None)?;
    }
    progress::reported(&yours.folder).await;
    crate::catchinbox::clear(name).await;
    Ok(said)
}

async fn kept(tools: &Tools, name: &str) -> Result<String, String> {
    let yours = current(name, tools)?;
    let said = cli(tools, name, "--drop").await?;
    if let Some(state) = &yours.catch_up {
        let kept = CatchUpKept {
            folder: yours.folder.clone(),
            tip: state.tip.clone(),
        };
        mozaic_reactor::emit(STREAM, &kept, None)?;
    }
    progress::reported(&yours.folder).await;
    crate::catchinbox::clear(name).await;
    Ok(said)
}

pub fn changes_file(cache: &str, name: &str) -> String {
    format!("{cache}/catch-up/{name}.diff")
}

pub fn changes_text(summary: Option<&str>, diff: &str) -> String {
    match summary {
        Some(summary) => format!("# {}\n\n{diff}", summary.replace('\n', "\n# ")),
        None => diff.to_owned(),
    }
}

async fn shown(tools: &Tools, name: &str) -> Result<String, String> {
    let yours = current(name, tools)?;
    let diff = cli(tools, name, "--show").await?;
    let summary = yours
        .catch_up
        .as_ref()
        .and_then(|state| state.summary.as_deref());
    let file = changes_file(tools.cache(), name);
    std::fs::write(&file, changes_text(summary, &diff))
        .map_err(|error| format!("couldn't write the changes: {error}"))?;
    let open = Open {
        path: file,
        beside: None,
    };
    match mozaic_reactor::request(FILE, &open).await? {
        mozaic_file::OpenReply::Ok { .. } => Ok(format!("Showing what the fix changes in {name}")),
        mozaic_file::OpenReply::Err { value } => Err(value),
    }
}

pub async fn land(tools: Tools, name: String, id: String) {
    customizing::answer::<CatchUpLand>(&id, landed(&tools, &name).await);
}

pub async fn keep(tools: Tools, name: String, id: String) {
    customizing::answer::<CatchUpKeep>(&id, kept(&tools, &name).await);
}

pub async fn show(tools: Tools, name: String, id: String) {
    customizing::answer::<CatchUpShow>(&id, shown(&tools, &name).await);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_changes_are_written_under_the_catch_up_folder_with_the_summary_on_top() {
        assert_eq!(changes_file("/cache", "git"), "/cache/catch-up/git.diff");
        assert_eq!(
            changes_text(Some("Fixed 2 files.\nTests pass."), "diff --git a b\n"),
            "# Fixed 2 files.\n# Tests pass.\n\ndiff --git a b\n"
        );
        assert_eq!(changes_text(None, "diff"), "diff");
    }
}
