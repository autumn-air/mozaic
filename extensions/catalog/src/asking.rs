use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use futures::future::{Either, select};
use mozaic_reactor::{Command, Output, Process};
use mozaic_wit_json::{Fact, WitResult};
use serde::Deserialize;

use crate::mozaic_catalog::{Extension, FeatureLine, FeaturesRead, Settings, ShowMe, ShowMeReply};
use crate::showagent;
use crate::showme::{self, Line};
use crate::{adds, fetching};

const SKETCH: &str = mozaic_sketch::PACKAGE;
const FROM: &str = "/";
const AGENT_WITHIN_MS: u32 = 10 * 60 * 1000;
const PROMPT_FILE: &str = "prompt.txt";
const NO_PLACE: &str = "Mozaic didn't say where its folders are";

thread_local! {
    static ASKING: RefCell<BTreeSet<(String, String)>> = const { RefCell::new(BTreeSet::new()) };
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Chosen {
    show_me_model: Option<String>,
}

pub struct Places {
    config: String,
    cache: String,
    bin: String,
    socket: String,
}

impl Places {
    pub fn from_env() -> Result<Self, String> {
        let var = |name: &str| std::env::var(name).map_err(|_| NO_PLACE.to_owned());
        Ok(Places {
            config: var("MOZAIC_CONFIG_DIR")?,
            cache: var("MOZAIC_CACHE_DIR")?,
            bin: var("MOZAIC_BIN")?,
            socket: var("MOZAIC_SOCKET")?,
        })
    }

    pub fn kept_at(&self, pkg: &str, feature: &str) -> String {
        showme::kept_at(&self.config, pkg, feature)
    }

    fn prompt_at(&self, pkg: &str, feature: &str) -> String {
        format!(
            "{}/show-me/{}-{feature}.{PROMPT_FILE}",
            self.cache.trim_end_matches('/'),
            showme::folder_name(pkg)
        )
    }
}

fn model_named(chosen: Option<String>) -> String {
    chosen
        .map(|model| model.trim().to_owned())
        .filter(|model| !model.is_empty())
        .unwrap_or_else(|| Settings::defaults().show_me_model)
}

pub fn model() -> String {
    model_named(
        mozaic_reactor::settings::<Chosen>()
            .ok()
            .and_then(|chosen| chosen.show_me_model),
    )
}

pub fn is_asking(pkg: &str, feature: &str) -> bool {
    ASKING.with_borrow(|asking| asking.contains(&(pkg.to_owned(), feature.to_owned())))
}

pub fn found(
    extensions: &[Extension],
    read: impl Fn(&Extension) -> Option<FeaturesRead>,
    pkg: &str,
    feature: &str,
) -> Result<(Extension, Line), String> {
    if !showme::is_id(feature) {
        return Err(format!("`{feature}` isn't a thing an extension adds"));
    }
    let extension = extensions
        .iter()
        .find(|extension| extension.pkg == pkg)
        .ok_or_else(|| format!("`{pkg}` isn't installed"))?;
    let features: Vec<FeatureLine> = read(extension)
        .map(|read| adds::newest_first(read.features))
        .unwrap_or_default();
    let title = showme::short(&extension.pkg);
    showme::lines(extension, title, &features)
        .into_iter()
        .find(|line| line.id == feature)
        .map(|line| (extension.clone(), line))
        .ok_or_else(|| format!("`{pkg}` adds nothing called `{feature}`"))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    Open,
    Ask,
}

pub fn plan(again: bool, kept: bool) -> Plan {
    if !again && kept {
        Plan::Open
    } else {
        Plan::Ask
    }
}

pub fn begin(pkg: &str, feature: &str) -> bool {
    ASKING.with_borrow_mut(|asking| asking.insert((pkg.to_owned(), feature.to_owned())))
}

fn finish(pkg: &str, feature: &str) {
    ASKING.with_borrow_mut(|asking| asking.remove(&(pkg.to_owned(), feature.to_owned())));
}

fn modified(file: &str) -> Option<SystemTime> {
    std::fs::metadata(file)
        .and_then(|meta| meta.modified())
        .ok()
}

async fn within(command: &Command) -> Result<Output, String> {
    let process = Process::start(command);
    let finished = Box::pin(async move {
        let lines: Vec<String> = futures::StreamExt::collect(process.lines()).await;
        let code = process.exited().await;
        Output { code, lines }
    });
    match select(finished, Box::pin(mozaic_reactor::sleep(AGENT_WITHIN_MS))).await {
        Either::Left((output, _)) => Ok(output),
        Either::Right(_) => {
            process.kill();
            Err(format!(
                "Your agent took more than {} minutes",
                AGENT_WITHIN_MS / 60_000
            ))
        }
    }
}

async fn agent_wrote(
    places: &Places,
    extension: &Extension,
    line: &Line,
    file: &str,
    model: &str,
) -> Result<(), String> {
    let folder = Path::new(file)
        .parent()
        .ok_or_else(|| "no folder to keep the answer in".to_owned())?;
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("couldn't make {}: {error}", folder.display()))?;
    let prompt_file = places.prompt_at(&extension.pkg, &line.id);
    if let Some(parent) = Path::new(&prompt_file).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("couldn't make {}: {error}", parent.display()))?;
    }
    let title = showme::short(&extension.pkg);
    std::fs::write(&prompt_file, showagent::prompt(title, line, file))
        .map_err(|error| format!("couldn't write the prompt: {error}"))?;
    let before = modified(file);
    let mcp = showagent::mcp_config(&places.bin, &places.socket, &places.config, &places.cache);
    let arguments = showagent::arguments(&prompt_file, model, &mcp, file);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let command = Command::new("/bin/sh", &arguments, FROM);
    let output = within(&command).await;
    drop(std::fs::remove_file(&prompt_file));
    let output = output?;
    if !output.succeeded() {
        return Err(format!("Your agent stopped: {}", output.tail(2)));
    }
    showagent::answer(&output.text())?;
    match modified(file) {
        Some(after) if Some(after) != before => Ok(()),
        _ => Err("Your agent didn't write the page".to_owned()),
    }
}

fn kept_beside(file: &str, id: &str) -> impl FnMut(&str) -> Option<String> {
    let folder = Path::new(file).parent().map(Path::to_path_buf);
    let mut count = 0;
    let id = id.to_owned();
    move |picture| {
        let folder = folder.as_ref()?;
        if Path::new(picture).starts_with(folder) {
            return None;
        }
        let extension = Path::new(picture).extension()?.to_str()?;
        count += 1;
        let name = format!("{id}-{count}.{extension}");
        std::fs::copy(picture, folder.join(&name)).ok()?;
        Some(name)
    }
}

fn tidied(file: &str, pkg: &str, line: &Line) -> Result<(), String> {
    let written = std::fs::read_to_string(file)
        .map_err(|error| format!("couldn't read the page: {error}"))?;
    let made = showagent::finished(&written, line, pkg, kept_beside(file, &line.id))?;
    std::fs::write(file, made).map_err(|error| format!("couldn't keep the page: {error}"))
}

async fn opened(file: &str, stream: &str) -> Result<(), String> {
    let show = mozaic_sketch::Show {
        path: Some(file.to_owned()),
        sketch: None,
        beside: Some(stream.to_owned()),
    };
    match mozaic_reactor::request(SKETCH, &show).await? {
        WitResult::Ok { .. } => Ok(()),
        WitResult::Err { value } => Err(value),
    }
}

pub fn noted(stream: &str, cause: &str, kept: &impl Fact) {
    if let Err(reason) = mozaic_reactor::emit(stream, kept, Some(cause)) {
        eprintln!("catalog: couldn't note a Show me: {reason}");
    }
}

fn replied(request: &str, result: Result<(), String>) {
    let reply = match result {
        Ok(()) => ShowMeReply::Ok { value: () },
        Err(value) => ShowMeReply::Err { value },
    };
    if let Err(reason) = mozaic_reactor::reply::<ShowMe>(request, &reply) {
        eprintln!("catalog: couldn't answer {request}: {reason}");
    }
}

pub async fn open_kept(request: String, stream: String, file: String) {
    replied(&request, opened(&file, &stream).await);
}

pub struct Ask {
    pub request: String,
    pub stream: String,
    pub places: Places,
    pub extension: Extension,
    pub line: Line,
    pub model: String,
}

pub async fn ask(asked: Ask) {
    let Ask {
        request,
        stream,
        places,
        extension,
        line,
        model,
    } = asked;
    let pkg = extension.pkg.as_str();
    let file = places.kept_at(pkg, &line.id);
    let written = agent_wrote(&places, &extension, &line, &file, &model).await;
    finish(pkg, &line.id);
    let result = match written.and_then(|()| tidied(&file, pkg, &line)) {
        Ok(()) => {
            let at = fetching::now().await;
            noted(
                &stream,
                &request,
                &showme::answered(pkg, &line.id, &file, &at),
            );
            opened(&file, &stream).await
        }
        Err(why) => {
            noted(&stream, &request, &showme::failed(pkg, &line.id, &why));
            Err(why)
        }
    };
    replied(&request, result);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mozaic_catalog::Source;

    fn extension(pkg: &str) -> Extension {
        Extension {
            pkg: pkg.into(),
            version: "0.1.0".into(),
            description: None,
            source: Source::Shipped,
            replaces_shipped: false,
            folder: "/x/terminal".into(),
            reactor: true,
            facts: Vec::new(),
            requests: Vec::new(),
            queries: Vec::new(),
            hears: Vec::new(),
            settings: false,
            apps: Vec::new(),
            scratches: Vec::new(),
            tools: Vec::new(),
            icon: None,
            color: None,
            uses: Vec::new(),
        }
    }

    fn read(extension: &Extension) -> Option<FeaturesRead> {
        Some(FeaturesRead {
            pkg: extension.pkg.clone(),
            features: vec![FeatureLine {
                id: "search".into(),
                date: "2026-12-01".into(),
                title: "Search a terminal with ?".into(),
                how: "Type ? at an empty prompt".into(),
            }],
        })
    }

    #[test]
    fn the_model_is_the_one_set_or_sonnet_when_none_is() {
        assert_eq!(model_named(Some(" opus ".into())), "opus");
        assert_eq!(model_named(Some("  ".into())), "sonnet");
        assert_eq!(model_named(None), "sonnet");
    }

    #[test]
    fn a_line_is_asking_from_when_it_begins_until_it_ends() {
        assert!(!is_asking("mozaic:u", "x"));
        assert!(begin("mozaic:u", "x"));
        assert!(is_asking("mozaic:u", "x"));
        assert!(!is_asking("mozaic:u", "y"));
        finish("mozaic:u", "x");
        assert!(!is_asking("mozaic:u", "x"));
    }

    #[test]
    fn the_first_press_asks_and_the_second_opens_what_was_kept() {
        assert_eq!(plan(false, false), Plan::Ask);
        assert_eq!(plan(false, true), Plan::Open);
    }

    #[test]
    fn ask_again_asks_even_when_an_answer_is_kept() {
        assert_eq!(plan(true, true), Plan::Ask);
        assert_eq!(plan(true, false), Plan::Ask);
    }

    #[test]
    fn a_line_being_asked_is_not_asked_a_second_time_until_it_ends() {
        assert!(begin("mozaic:t", "x"));
        assert!(!begin("mozaic:t", "x"));
        assert!(begin("mozaic:t", "y"));
        finish("mozaic:t", "x");
        assert!(begin("mozaic:t", "x"));
        finish("mozaic:t", "x");
        finish("mozaic:t", "y");
    }

    #[test]
    fn only_a_line_the_extension_adds_can_be_asked() {
        let all = [extension("mozaic:terminal")];
        let (found, line) = found(&all, read, "mozaic:terminal", "search").unwrap();
        assert_eq!(
            (found.pkg.as_str(), line.label.as_str()),
            ("mozaic:terminal", "Search a terminal with ?")
        );
        for (pkg, feature, said) in [
            ("mozaic:terminal", "nothing", "adds nothing called"),
            ("mozaic:gone", "search", "isn't installed"),
            ("mozaic:terminal", "../search", "isn't a thing"),
        ] {
            assert!(
                found_error(&all, pkg, feature).contains(said),
                "{pkg} {feature}"
            );
        }
    }

    fn found_error(all: &[Extension], pkg: &str, feature: &str) -> String {
        found(all, read, pkg, feature).unwrap_err()
    }

    #[test]
    fn a_picture_is_copied_beside_the_page_unless_it_is_already_there() {
        let folder = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let picture = outside.path().join("shot.png");
        std::fs::write(&picture, b"png").unwrap();
        let file = folder.path().join("search.sketch.json");
        let mut keep = kept_beside(file.to_str().unwrap(), "search");
        assert_eq!(
            keep(picture.to_str().unwrap()).as_deref(),
            Some("search-1.png")
        );
        assert_eq!(
            std::fs::read(folder.path().join("search-1.png")).unwrap(),
            b"png"
        );
        let inside = folder.path().join("search-1.png");
        assert_eq!(keep(inside.to_str().unwrap()), None);
        assert_eq!(keep("/nowhere/at/all.png"), None);
    }
}
