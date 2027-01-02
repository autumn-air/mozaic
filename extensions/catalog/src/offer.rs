use mozaic_ui::{Action, Banner, Tone};
use serde_json::json;

use crate::mozaic_catalog::BuildingToolsNoted;
use crate::page::sending;

const INSTALL: &str = "mozaic:devtools/install-building-tools";
const CHECK: &str = "mozaic:devtools/check-building-tools";
const RUST: &str = "Rust";

#[derive(Clone, Copy)]
pub enum Doing {
    Making,
    Changing,
    Adding,
}

impl Doing {
    fn words(self) -> &'static str {
        match self {
            Doing::Making => "Making extensions",
            Doing::Changing => "Changing extensions",
            Doing::Adding => "Building this extension",
        }
    }
}

fn plain(title: String, detail: Option<String>) -> Banner {
    Banner {
        tone: Tone::Info,
        title,
        detail,
        output: None,
        details: None,
        primary: None,
        actions: Vec::new(),
    }
}

fn setting_up() -> Banner {
    plain(
        "Setting up in the Set up Rust workspace".to_owned(),
        Some("Answer its questions there. This changes when it's done.".to_owned()),
    )
}

fn offered(doing: Doing, missing: &[String]) -> Banner {
    let needed = if missing.iter().any(|name| name == RUST) {
        RUST
    } else {
        "more tools"
    };
    Banner {
        primary: Some(sending("Install…", INSTALL, json!({}))),
        ..plain(
            format!("{} needs {needed}", doing.words()),
            Some(format!(
                "Mozaic builds it on this Mac. Still missing: {}.",
                missing.join(", ")
            )),
        )
    }
}

pub fn banner(doing: Doing, noted: Option<&BuildingToolsNoted>, back: &Action) -> Option<Banner> {
    let noted = noted.filter(|noted| !noted.missing.is_empty())?;
    let offer = if noted.setting_up {
        setting_up()
    } else {
        offered(doing, &noted.missing)
    };
    Some(Banner {
        actions: vec![
            sending("Check again", CHECK, json!({})),
            Action {
                label: "Not now".to_owned(),
                ..back.clone()
            },
        ],
        ..offer
    })
}

pub fn ready(again: Option<Action>) -> Banner {
    Banner {
        tone: Tone::Ok,
        primary: again,
        ..plain("Ready to build".to_owned(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::showing;

    fn noted(missing: &[&str], setting_up: bool) -> BuildingToolsNoted {
        BuildingToolsNoted {
            missing: missing.iter().map(|&name| name.to_owned()).collect(),
            setting_up,
        }
    }

    fn drawn(doing: Doing, noted: Option<&BuildingToolsNoted>) -> Option<Banner> {
        banner(
            doing,
            noted,
            &showing("All extensions".to_owned(), Some(":back")),
        )
    }

    fn buttons(banner: &Banner) -> Vec<(&str, &str, &str)> {
        banner
            .primary
            .iter()
            .chain(&banner.actions)
            .map(|action| {
                (
                    action.label.as_str(),
                    action.request.as_str(),
                    action.payload.as_str(),
                )
            })
            .collect()
    }

    #[test]
    fn it_names_what_you_were_doing_and_what_is_missing_and_offers_to_install_it() {
        let rust = noted(&["Rust", "wasm-tools"], false);
        for (doing, title) in [
            (Doing::Making, "Making extensions needs Rust"),
            (Doing::Changing, "Changing extensions needs Rust"),
            (Doing::Adding, "Building this extension needs Rust"),
        ] {
            let offer = drawn(doing, Some(&rust)).unwrap();
            assert_eq!(offer.title, title);
            assert_eq!(
                offer.detail.as_deref(),
                Some("Mozaic builds it on this Mac. Still missing: Rust, wasm-tools.")
            );
            assert_eq!(
                buttons(&offer),
                [
                    ("Install…", "mozaic:devtools/install-building-tools", "{}"),
                    ("Check again", "mozaic:devtools/check-building-tools", "{}"),
                    ("Not now", "mozaic:catalog/show", r#"{"pkg":":back"}"#),
                ]
            );
        }
        let tools = noted(&["a newer Rust", "git"], false);
        assert_eq!(
            drawn(Doing::Making, Some(&tools)).unwrap().title,
            "Making extensions needs more tools"
        );
    }

    #[test]
    fn while_you_set_it_up_it_says_where_to_answer() {
        let offer = drawn(Doing::Making, Some(&noted(&["Rust"], true))).unwrap();
        assert_eq!(offer.title, "Setting up in the Set up Rust workspace");
        assert_eq!(
            offer.detail.as_deref(),
            Some("Answer its questions there. This changes when it's done.")
        );
        let labels: Vec<&str> = buttons(&offer).iter().map(|button| button.0).collect();
        assert_eq!(labels, ["Check again", "Not now"]);
    }

    #[test]
    fn there_is_no_offer_when_nothing_is_missing_or_before_devtools_has_looked() {
        assert!(drawn(Doing::Making, None).is_none());
        assert!(drawn(Doing::Adding, Some(&noted(&[], false))).is_none());
    }
}
