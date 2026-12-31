use mozaic_reactor::{Restarted, Showing};
use mozaic_wit_json::{Answer, Event};
use serde_json::json;

use crate::mozaic_web::{
    Moved, MovedReply, Open, OpenReply, PageMoved, PageOpened, Reactor, Settings, Show, ShowReply,
};

const SCHEMES: [&str; 2] = ["http://", "https://"];
const LONGEST: usize = 2048;

#[derive(Default)]
pub struct Web;

fn is_web(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    SCHEMES.iter().any(|scheme| lower.starts_with(scheme))
}

fn kept(url: &str) -> Result<String, String> {
    if url.len() > LONGEST || url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err("That address can't be kept".to_owned());
    }
    let Some((scheme, rest)) = url.split_once("://").filter(|_| is_web(url)) else {
        return Err("Only an http or https address is kept".to_owned());
    };
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len()));
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host.is_empty() {
        return Err("That address names no host".to_owned());
    }
    Ok(format!("{scheme}://{host}{path}"))
}

fn normalized(url: &str) -> Result<String, String> {
    let url = url.trim();
    let url = if is_web(url) {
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

    fn moved(&mut self, event: Event<Moved>) -> Result<Answer<MovedReply>, String> {
        let url = match kept(&event.payload.url) {
            Ok(url) => url,
            Err(value) => return Ok(Answer::Now(MovedReply::Err { value })),
        };
        mozaic_reactor::emit(&event.stream, &PageMoved { url }, Some(&event.id))?;
        Ok(Answer::Now(MovedReply::Ok { value: () }))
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

    #[test]
    fn a_page_is_kept_only_over_http_or_https_and_without_its_user_name() {
        assert_eq!(
            kept("http://ada:secret@localhost:4201/a?b=1#c"),
            Ok("http://localhost:4201/a?b=1#c".to_owned())
        );
        assert_eq!(
            kept("https://example.com/@ada"),
            Ok("https://example.com/@ada".to_owned())
        );
        assert!(kept("file:///etc/hosts").is_err());
        assert!(kept("javascript:alert(1)").is_err());
        assert!(kept("localhost:4201").is_err());
        assert!(kept("about:blank").is_err());
        assert!(kept("http://ada@/a").is_err());
        assert!(kept(&format!("http://a/{}", "b".repeat(LONGEST))).is_err());
    }
}
