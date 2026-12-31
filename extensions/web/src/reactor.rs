use mozaic_reactor::{Restarted, Showing};
use mozaic_wit_json::{Answer, Event};
use serde_json::json;

use crate::mozaic_web::{
    Go, GoReply, Moved, MovedReply, Open, OpenReply, PageMoved, PageOpened, PageTitled, PanelNames,
    Reactor, Settings, Show, ShowReply, Title, Titled, TitledReply,
};

const SCHEMES: [&str; 2] = ["http://", "https://"];
const LONGEST: usize = 2048;
const LONGEST_TITLE: usize = 80;
const CUT: char = '…';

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

fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{61c}'
            | '\u{180e}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

fn tidied(title: &str) -> String {
    let shown: String = title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !is_hidden(*c))
        .collect();
    let line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LONGEST_TITLE {
        return line;
    }
    let mut short: String = line.chars().take(LONGEST_TITLE - 1).collect();
    short.push(CUT);
    short
}

fn is_port(after_colon: &str) -> bool {
    let port = after_colon.split(['/', '?', '#']).next().unwrap_or("");
    !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
}

fn names_a_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(before, after)| {
        before.starts_with(|c: char| c.is_ascii_alphabetic())
            && before
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
            && !is_port(after)
    })
}

fn normalized(url: &str) -> Result<String, String> {
    let typed = url.trim();
    let other = || format!("`{typed}` isn't an http or https address");
    let url = if is_web(typed) {
        typed.to_owned()
    } else if typed.contains("://") || names_a_scheme(typed) {
        return Err(other());
    } else {
        format!("http://{typed}")
    };
    let host = url.split_once("://").map_or("", |(_, rest)| rest);
    if host.starts_with(['/', '?', '#']) || host.is_empty() {
        return Err(format!("`{url}` names no host"));
    }
    let authority = host.split(['/', '?', '#']).next().unwrap_or(host);
    if authority.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(format!("`{typed}` isn't an address"));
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

    fn go(&mut self, event: Event<Go>) -> Result<Answer<GoReply>, String> {
        Ok(Answer::Now(match normalized(&event.payload.url) {
            Ok(value) => GoReply::Ok { value },
            Err(value) => GoReply::Err { value },
        }))
    }

    fn titled(&mut self, event: Event<Titled>) -> Result<Answer<TitledReply>, String> {
        let title = match mozaic_reactor::settings_or(Settings::defaults).name_panels_by {
            PanelNames::PageTitle => tidied(&event.payload.title),
            PanelNames::Site => String::new(),
        };
        let held = mozaic_reactor::query(&event.stream, &Title {})?;
        if title != held.unwrap_or_default() {
            mozaic_reactor::emit(&event.stream, &PageTitled { title }, Some(&event.id))?;
        }
        Ok(Answer::Now(TitledReply::Ok { value: () }))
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
    fn an_address_that_names_another_scheme_or_has_a_space_in_its_host_is_refused() {
        for typed in [
            "javascript:alert(1)",
            "file:/etc/hosts",
            "data:text/html,hi",
            "mailto:ada@example.com",
            "about:blank",
        ] {
            assert_eq!(
                normalized(typed),
                Err(format!("`{typed}` isn't an http or https address"))
            );
        }
        assert_eq!(
            normalized("two words"),
            Err("`two words` isn't an address".to_owned())
        );
        for typed in [
            "localhost:4201",
            "example.com:80/a?b=c:d",
            "[::1]:3000",
            "example.com/a:b",
        ] {
            assert_eq!(normalized(typed), Ok(format!("http://{typed}")));
        }
    }

    #[test]
    fn a_title_is_one_short_line_with_nothing_hidden_in_it() {
        assert_eq!(tidied("  Your\n cart \t· Shop\u{7} "), "Your cart · Shop");
        assert_eq!(tidied("a\u{202e}b\u{200b}c\u{feff}d\u{2066}e"), "abcde");
        assert_eq!(tidied("👩\u{200d}💻"), "👩\u{200d}💻");
        assert_eq!(tidied(" \n\u{200b} "), "");
        let long = tidied(&"é".repeat(500));
        assert_eq!(long.chars().count(), LONGEST_TITLE);
        assert!(long.ends_with('…'));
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
