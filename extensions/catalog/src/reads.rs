use crate::folder;
use crate::mozaic_catalog::{Extension, ReadsNoted};
use crate::page::{name, sending};
use mozaic_ui::{Action, Banner, Emphasis, Tone};
use serde_json::json;

const ALLOW: &str = "mozaic:devtools/allow-reads";
const ASKS_FIRST: &str = "your agent asks first";
const RUNS_THEM: &str = "your agent runs them without asking";
const LET_IT: &str = "Let it run them";
const ASK_AGAIN: &str = "Ask first again";

fn tools(count: u32) -> String {
    match count {
        1 => "1 read tool".to_owned(),
        count => format!("{count} read tools"),
    }
}

fn switch(extension: &Extension, noted: &ReadsNoted) -> Action {
    let to = !noted.confirmed;
    let payload = json!({ "name": folder::asked_as(extension), "on": to });
    if to {
        Action {
            emphasis: Some(Emphasis::Quiet),
            confirm: Some(format!(
                "Let your agent run {}'s {} without asking?",
                name(&extension.pkg),
                tools(noted.tools)
            )),
            ..sending(LET_IT, ALLOW, payload)
        }
    } else {
        Action {
            emphasis: Some(Emphasis::Quiet),
            ..sending(ASK_AGAIN, ALLOW, payload)
        }
    }
}

pub fn of<'a>(extension: &Extension, noted: &'a [ReadsNoted]) -> Option<&'a ReadsNoted> {
    noted
        .iter()
        .find(|each| each.tools > 0 && folder::same(&each.folder, &extension.folder))
}

pub fn banner(extension: &Extension, noted: &[ReadsNoted]) -> Option<Banner> {
    let noted = of(extension, noted)?;
    let state = if noted.confirmed {
        RUNS_THEM
    } else {
        ASKS_FIRST
    };
    Some(Banner {
        tone: Tone::Info,
        title: format!("{} · {state}", tools(noted.tools)),
        detail: None,
        output: None,
        primary: None,
        actions: vec![switch(extension, noted)],
        details: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mozaic_catalog::Source;

    fn added() -> Extension {
        Extension {
            pkg: "kim:git-stats".into(),
            version: "0.1.0".into(),
            description: None,
            source: Source::Yours,
            replaces_shipped: false,
            folder: "/me/extensions/git-stats".into(),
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

    fn noted(tools: u32, confirmed: bool) -> Vec<ReadsNoted> {
        vec![ReadsNoted {
            folder: "/me/extensions/git-stats".into(),
            tools,
            confirmed,
        }]
    }

    #[test]
    fn the_line_shows_only_for_an_extension_with_read_tools_noted() {
        assert!(banner(&added(), &[]).is_none());
        assert!(banner(&added(), &noted(0, false)).is_none());
        let elsewhere = vec![ReadsNoted {
            folder: "/me/extensions/other".into(),
            tools: 2,
            confirmed: false,
        }];
        assert!(banner(&added(), &elsewhere).is_none());
        assert!(banner(&added(), &noted(3, false)).is_some());
    }

    #[test]
    fn a_downloads_line_is_its_own_and_its_switch_sends_its_full_name() {
        let download = Extension {
            pkg: "kim:git".into(),
            folder: "/data/installed/kim-git".into(),
            ..added()
        };
        let noted = |folder: &str| ReadsNoted {
            folder: folder.into(),
            tools: 2,
            confirmed: false,
        };
        let of_yours = [noted("/me/extensions/kim-git")];
        assert!(banner(&download, &of_yours).is_none());
        let both = [
            noted("/me/extensions/kim-git"),
            noted("/data/installed/kim-git"),
        ];
        let on = banner(&download, &both).unwrap().actions.remove(0);
        assert_eq!(on.payload, r#"{"name":"kim:git","on":true}"#);
        let yours = Extension {
            pkg: "me:kim-git".into(),
            folder: "/me/extensions/kim-git".into(),
            ..added()
        };
        assert!(banner(&yours, &both[1..]).is_none());
    }

    #[test]
    fn it_says_how_many_there_are_and_whether_your_agent_asks_first() {
        assert_eq!(
            banner(&added(), &noted(3, false)).unwrap().title,
            "3 read tools · your agent asks first"
        );
        assert_eq!(
            banner(&added(), &noted(1, true)).unwrap().title,
            "1 read tool · your agent runs them without asking"
        );
    }

    #[test]
    fn the_switch_turns_them_on_after_asking_and_off_without_asking() {
        let on = banner(&added(), &noted(3, false))
            .unwrap()
            .actions
            .remove(0);
        assert_eq!(on.label, "Let it run them");
        assert_eq!(on.request, "mozaic:devtools/allow-reads");
        assert_eq!(on.payload, r#"{"name":"git-stats","on":true}"#);
        assert_eq!(
            on.confirm.as_deref(),
            Some("Let your agent run git-stats's 3 read tools without asking?")
        );
        let off = banner(&added(), &noted(3, true)).unwrap().actions.remove(0);
        assert_eq!(off.label, "Ask first again");
        assert_eq!(off.payload, r#"{"name":"git-stats","on":false}"#);
        assert_eq!(off.confirm, None);
    }
}
