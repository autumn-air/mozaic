use mozaic_reactor::Process;

use crate::customizing::{self, Tools};
use crate::mozaic_devtools::{
    CatchUpFinished, CatchUpKeep, CatchUpKept, CatchUpLand, CatchUpResult, CatchUpShow,
    YourExtension,
};
use crate::progress;

const STREAM: &str = crate::mozaic_devtools::PACKAGE;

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
    Ok(said)
}

pub async fn land(tools: Tools, name: String, id: String) {
    customizing::answer::<CatchUpLand>(&id, landed(&tools, &name).await);
}

pub async fn keep(tools: Tools, name: String, id: String) {
    customizing::answer::<CatchUpKeep>(&id, kept(&tools, &name).await);
}

pub async fn show(_tools: Tools, _name: String, id: String) {
    customizing::answer::<CatchUpShow>(&id, Err("Showing a fix isn't built yet".to_owned()));
}
