use mozaic_reactor::{Restarted, Showing};
use mozaic_wit_json::{Answer, Event};
use serde_json::json;

use crate::mozaic_web::{Open, OpenReply, PageOpened, Reactor, Settings, Show, ShowReply};

const SCHEMES: [&str; 2] = ["http://", "https://"];

#[derive(Default)]
pub struct Web;

fn normalized(url: &str) -> Result<String, String> {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    let url = if SCHEMES.iter().any(|scheme| lower.starts_with(scheme)) {
        url.to_owned()
    } else if url.contains("://") {
        return Err(format!("`{url}` isn't an http or https address"));
    } else {
        format!("http://{url}")
    };
    let host = url.split_once("://").map_or("", |(_, rest)| rest);
    if host.starts_with(['/', '?', '#']) || host.is_empty() {
        return Err(format!("`{url}` names no host"));
    }
    Ok(url)
}

impl Restarted for Web {}

impl Reactor for Web {
    fn show(&mut self, event: Event<Show>) -> Result<Answer<ShowReply>, String> {
        let Event {
            stream, payload, ..
        } = event;
        let Show { url, beside } = payload;
        let url = match normalized(&url) {
            Ok(url) => url,
            Err(value) => return Ok(Answer::Now(ShowReply::Err { value })),
        };
        let showing = Showing {
            key: Some(url.clone()),
            beside: Some(beside.unwrap_or(stream)),
            line: None,
        };
        mozaic_reactor::show_panel(None, &json!({ "url": url }), showing)?;
        Ok(Answer::Now(ShowReply::Ok { value: () }))
    }

    fn open(&mut self, event: Event<Open>) -> Result<Answer<OpenReply>, String> {
        let url = match normalized(&event.payload.url) {
            Ok(url) => url,
            Err(value) => return Ok(Answer::Now(OpenReply::Err { value })),
        };
        let outside = mozaic_reactor::settings_or(Settings::defaults).opens_outside;
        mozaic_reactor::emit(&event.stream, &PageOpened { url, outside }, Some(&event.id))?;
        Ok(Answer::Now(OpenReply::Ok { value: () }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_http_or_https_and_gets_http_when_it_has_neither() {
        assert_eq!(
            normalized(" localhost:4201/finance "),
            Ok("http://localhost:4201/finance".to_owned())
        );
        assert_eq!(
            normalized("HTTPS://example.com"),
            Ok("HTTPS://example.com".to_owned())
        );
        assert!(normalized("file:///etc/hosts").is_err());
        assert!(normalized("http://").is_err());
        assert!(normalized("").is_err());
    }
}
