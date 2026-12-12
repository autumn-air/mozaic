use mozaic_ui::{Block, Progress, RunState, WebPage};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_web::{Fold, NameReply, PageOpened, PanelReply, Upcasters, UrlReply};

const OPENING: &str = "Opening the page";
const TITLE: &str = "Web page";
const PAGE_CONTEXT: &str = "page-context";

#[derive(Default, Serialize, Deserialize)]
pub struct Page {
    opened: Option<PageOpened>,
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

impl Fold for Page {
    fn page_opened(&mut self, event: Event<PageOpened>) -> Result<(), String> {
        self.opened = Some(event.payload);
        Ok(())
    }

    fn panel(&self) -> PanelReply {
        match &self.opened {
            Some(opened) => vec![Block::Web(WebPage {
                url: opened.url.clone(),
                outside: opened.outside,
                context: Some(PAGE_CONTEXT.to_owned()),
            })],
            None => vec![Block::Progress(Progress {
                state: RunState::Working,
                label: OPENING.to_owned(),
                reason: None,
                since: None,
                doing: None,
                heard: None,
                quiet_after: None,
                step: None,
                plan: None,
                counts_to: None,
            })],
        }
    }

    fn name(&self) -> NameReply {
        self.opened
            .as_ref()
            .map_or(TITLE, |opened| host(&opened.url))
            .to_owned()
    }

    fn url(&self) -> UrlReply {
        self.opened.as_ref().map(|opened| opened.url.clone())
    }
}

impl Upcasters for Page {}

#[cfg(test)]
mod tests {
    use mozaic_fold::testing::Folded;
    use serde_json::{Value, json};

    use super::*;

    fn folded() -> Folded<Page> {
        mozaic_fold::folded!(Page, crate::mozaic_web).on("web:1")
    }

    #[test]
    fn a_panel_shows_its_page_named_for_its_host() {
        let mut folded = folded();
        let opening = &folded.ask("panel", json!({}))[0];
        assert_eq!(opening["_tag"], "progress");
        assert_eq!(opening["state"], "working");
        assert_eq!(opening["label"], "Opening the page");
        assert_eq!(folded.ask("name", json!({})), "Web page");
        assert_eq!(folded.ask("url", json!({})), Value::Null);
        folded.fold(
            "page-opened",
            json!({"url": "http://localhost:4201/finance?tenant=1", "outside": "otherSites"}),
        );
        assert_eq!(
            folded.ask("panel", json!({})),
            json!([{"_tag": "web", "url": "http://localhost:4201/finance?tenant=1", "outside": "otherSites", "context": "page-context"}])
        );
        assert_eq!(folded.ask("name", json!({})), "localhost:4201");
        assert_eq!(
            folded.ask("url", json!({})),
            "http://localhost:4201/finance?tenant=1"
        );
    }
}
