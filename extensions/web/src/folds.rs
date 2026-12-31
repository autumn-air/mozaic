use mozaic_ui::{Block, Progress, RunState, WebPage};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_web::{
    Fold, NameReply, OpenedReply, PageMoved, PageOpened, PageTitled, PanelReply, TitleReply,
    Upcasters, UrlReply,
};

const OPENING: &str = "Opening the page";
const TITLE: &str = "Web page";
const PAGE_CONTEXT: &str = "page-context";

#[derive(Default, Serialize, Deserialize)]
pub struct Page {
    opened: Option<PageOpened>,
    moved: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

impl Page {
    fn address(&self) -> Option<&str> {
        let opened = self.opened.as_ref()?;
        Some(self.moved.as_deref().unwrap_or(&opened.url))
    }
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

impl Fold for Page {
    fn page_opened(&mut self, event: Event<PageOpened>) -> Result<(), String> {
        self.opened = Some(event.payload);
        self.moved = None;
        self.title = None;
        Ok(())
    }

    fn page_moved(&mut self, event: Event<PageMoved>) -> Result<(), String> {
        self.moved = Some(event.payload.url);
        Ok(())
    }

    fn page_titled(&mut self, event: Event<PageTitled>) -> Result<(), String> {
        self.title = Some(event.payload.title).filter(|title| !title.is_empty());
        Ok(())
    }

    fn title(&self) -> TitleReply {
        self.title.clone()
    }

    fn panel(&self) -> PanelReply {
        match &self.opened {
            Some(opened) => vec![Block::Web(WebPage {
                url: opened.url.clone(),
                outside: opened.outside,
                context: Some(PAGE_CONTEXT.to_owned()),
                follows: Some(true),
                at: self.moved.clone(),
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
        self.title
            .clone()
            .unwrap_or_else(|| self.address().map_or(TITLE, host).to_owned())
    }

    fn url(&self) -> UrlReply {
        self.address().map(str::to_owned)
    }

    fn opened(&self) -> OpenedReply {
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
            json!([{"_tag": "web", "url": "http://localhost:4201/finance?tenant=1", "outside": "otherSites", "context": "page-context", "follows": true, "at": null}])
        );
        assert_eq!(folded.ask("name", json!({})), "localhost:4201");
        assert_eq!(
            folded.ask("url", json!({})),
            "http://localhost:4201/finance?tenant=1"
        );
    }

    #[test]
    fn a_panel_is_named_for_its_pages_title_until_the_page_has_none() {
        let mut folded = folded();
        folded.fold(
            "page-opened",
            json!({"url": "http://localhost:4201", "outside": "newWindows"}),
        );
        folded.fold("page-titled", json!({"title": "Your cart · Web Shop"}));
        assert_eq!(folded.ask("name", json!({})), "Your cart · Web Shop");
        assert_eq!(folded.ask("title", json!({})), "Your cart · Web Shop");
        folded.fold("page-moved", json!({"url": "http://localhost:4201/one"}));
        assert_eq!(folded.ask("name", json!({})), "Your cart · Web Shop");
        folded.fold("page-titled", json!({"title": ""}));
        assert_eq!(folded.ask("name", json!({})), "localhost:4201");
        assert_eq!(folded.ask("title", json!({})), Value::Null);
        folded.fold("page-titled", json!({"title": "Old"}));
        folded.fold(
            "page-opened",
            json!({"url": "http://example.com", "outside": "newWindows"}),
        );
        assert_eq!(folded.ask("name", json!({})), "example.com");
    }

    #[test]
    fn a_panel_is_where_its_page_last_went_and_is_still_found_by_what_opened_it() {
        let mut folded = folded();
        folded.fold(
            "page-opened",
            json!({"url": "http://localhost:4201", "outside": "newWindows"}),
        );
        folded.fold("page-moved", json!({"url": "http://localhost:4201/one"}));
        folded.fold("page-moved", json!({"url": "https://example.com/two"}));
        let page = &folded.ask("panel", json!({}))[0];
        assert_eq!(page["url"], "http://localhost:4201");
        assert_eq!(page["at"], "https://example.com/two");
        assert_eq!(folded.ask("name", json!({})), "example.com");
        assert_eq!(folded.ask("url", json!({})), "https://example.com/two");
        assert_eq!(folded.ask("opened", json!({})), "http://localhost:4201");
    }
}
