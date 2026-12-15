use serde::{Deserialize, Serialize};

use crate::mozaic_catalog::{Extension, FeatureLine, ShowMeAsked, ShowMeFailed, ShownMe};

pub const ASKING: &str = "Asking your agent…";
pub const ANSWERED: &str = "Answered";
pub const INTERRUPTED: &str =
    "Mozaic restarted while your agent was answering. Press Show me to ask again.";
pub const ALREADY: &str = "Your agent is already answering this.";
pub const TITLE_START: &str = "Show me · ";
const FOLDER: &str = "show-me";
const SUFFIX: &str = ".sketch.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status<'a> {
    Unasked,
    Asking,
    Answered(&'a str),
    Failed(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub pkg: String,
    pub feature: String,
    pub failure: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Kept {
    #[serde(default)]
    pub shown_me: Vec<ShownMe>,
    #[serde(default)]
    pub waiting: Vec<Waiting>,
}

impl Kept {
    fn forget(&mut self, pkg: &str, feature: &str) {
        self.shown_me
            .retain(|each| (each.pkg.as_str(), each.feature.as_str()) != (pkg, feature));
        self.waiting
            .retain(|each| (each.pkg.as_str(), each.feature.as_str()) != (pkg, feature));
    }

    fn wait(&mut self, pkg: &str, feature: &str, failure: Option<String>) {
        self.forget(pkg, feature);
        self.waiting.push(Waiting {
            pkg: pkg.to_owned(),
            feature: feature.to_owned(),
            failure,
        });
    }

    pub fn asked(&mut self, pkg: &str, feature: &str) {
        self.wait(pkg, feature, None);
    }

    pub fn failed(&mut self, pkg: &str, feature: &str, reason: &str) {
        self.wait(pkg, feature, Some(reason.to_owned()));
    }

    pub fn answered(&mut self, kept: ShownMe) {
        if kept.path.is_empty() {
            let failure = Some(kept.at.clone()).filter(|at| at != ASKING);
            self.wait(&kept.pkg, &kept.feature, failure);
        } else {
            self.forget(&kept.pkg, &kept.feature);
            self.shown_me.push(kept);
        }
    }

    pub fn interrupted(&mut self, reason: &str) {
        for each in &mut self.waiting {
            each.failure.get_or_insert_with(|| reason.to_owned());
        }
    }

    pub fn status(&self, pkg: &str, feature: &str) -> Status<'_> {
        if let Some(each) = self
            .waiting
            .iter()
            .find(|each| each.pkg == pkg && each.feature == feature)
        {
            return each
                .failure
                .as_deref()
                .map_or(Status::Asking, Status::Failed);
        }
        self.shown_me
            .iter()
            .find(|each| each.pkg == pkg && each.feature == feature)
            .map_or(Status::Unasked, |each| Status::Answered(&each.at))
    }
}

pub fn answered(pkg: &str, feature: &str, path: &str, at: &str) -> ShownMe {
    ShownMe {
        pkg: pkg.to_owned(),
        feature: feature.to_owned(),
        path: path.to_owned(),
        at: at.to_owned(),
    }
}

pub fn asked(pkg: &str, feature: &str) -> ShowMeAsked {
    ShowMeAsked {
        pkg: pkg.to_owned(),
        feature: feature.to_owned(),
    }
}

pub fn failed(pkg: &str, feature: &str, reason: &str) -> ShowMeFailed {
    ShowMeFailed {
        pkg: pkg.to_owned(),
        feature: feature.to_owned(),
        why: reason.to_owned(),
    }
}

pub fn short(pkg: &str) -> &str {
    pkg.rsplit(':').next().unwrap_or(pkg)
}

pub fn panel_title(label: &str) -> String {
    format!("{TITLE_START}{label}")
}

pub fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|each| each.is_ascii_alphanumeric() || each == '-' || each == '_')
}

pub fn folder_name(pkg: &str) -> String {
    pkg.chars()
        .map(|each| {
            if each.is_ascii_alphanumeric() || each == '-' || each == '_' || each == '.' {
                each
            } else {
                '-'
            }
        })
        .collect()
}

pub fn kept_in(config: &str, pkg: &str) -> String {
    format!(
        "{}/{FOLDER}/{}",
        config.trim_end_matches('/'),
        folder_name(pkg)
    )
}

pub fn kept_at(config: &str, pkg: &str, feature: &str) -> String {
    format!("{}/{feature}{SUFFIX}", kept_in(config, pkg))
}

fn slug(words: &str) -> String {
    let mut slug = String::new();
    for each in words.chars() {
        if each.is_ascii_alphanumeric() {
            slug.push(each.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_owned()
}

fn plain(kind: &str, label: &str, detail: String) -> Line {
    Line {
        id: format!("{kind}-{}", slug(label)),
        label: label.to_owned(),
        detail: Some(detail),
    }
}

fn plain_lines(extension: &Extension, title: &str) -> Vec<Line> {
    let apps = extension
        .apps
        .iter()
        .map(|app| plain("app", app, "Sidebar app".to_owned()));
    let scratches = extension
        .scratches
        .iter()
        .map(|scratch| plain("scratch", &scratch.name, "Scratch kind".to_owned()));
    let tools = extension.tools.iter().map(|tool| {
        let mut line = plain(
            "tool",
            &tool.replace('-', " "),
            "A tool your agent can use".to_owned(),
        );
        line.id = format!("tool-{}", slug(tool));
        line
    });
    let settings = extension.settings.then(|| {
        let mut line = plain("settings", "Settings", format!("Press ⌘, and pick {title}"));
        line.id = "settings".to_owned();
        line
    });
    apps.chain(scratches).chain(tools).chain(settings).collect()
}

pub fn lines(extension: &Extension, title: &str, features: &[FeatureLine]) -> Vec<Line> {
    if features.is_empty() {
        return plain_lines(extension, title);
    }
    features
        .iter()
        .map(|feature| Line {
            id: feature.id.clone(),
            label: feature.title.clone(),
            detail: Some(feature.how.clone()).filter(|how| !how.is_empty()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mozaic_catalog::Source;

    fn extension() -> Extension {
        Extension {
            pkg: "mozaic:claude".into(),
            version: "0.1.0".into(),
            description: None,
            source: Source::Shipped,
            replaces_shipped: false,
            folder: "/x/claude".into(),
            reactor: true,
            facts: Vec::new(),
            requests: Vec::new(),
            queries: Vec::new(),
            hears: Vec::new(),
            settings: true,
            apps: vec!["Claude status".into()],
            scratches: Vec::new(),
            tools: vec!["current-status".into()],
            icon: None,
            color: None,
            uses: Vec::new(),
        }
    }

    fn feature(id: &str) -> FeatureLine {
        FeatureLine {
            id: id.into(),
            date: "2026-12-01".into(),
            title: format!("Title {id}"),
            how: String::new(),
        }
    }

    #[test]
    fn a_feature_is_a_line_with_its_id_and_a_missing_how_is_no_detail() {
        let lines = lines(&extension(), "claude", &[feature("graph")]);
        assert_eq!(
            lines,
            [Line {
                id: "graph".into(),
                label: "Title graph".into(),
                detail: None
            }]
        );
    }

    #[test]
    fn without_features_each_plain_row_is_a_line_with_an_id_of_its_own() {
        let lines = lines(&extension(), "claude", &[]);
        let ids: Vec<&str> = lines.iter().map(|line| line.id.as_str()).collect();
        assert_eq!(
            ids,
            ["app-claude-status", "tool-current-status", "settings"]
        );
        assert!(ids.iter().all(|id| is_id(id)));
        assert_eq!(lines[1].label, "current status");
    }

    #[test]
    fn an_id_is_one_safe_file_name() {
        assert!(is_id("graph-2_x"));
        for bad in ["", "../x", "a/b", "a b", "a.b", &"x".repeat(81)] {
            assert!(!is_id(bad), "{bad}");
        }
    }

    #[test]
    fn the_kept_answer_is_one_file_for_each_extension_and_feature() {
        assert_eq!(
            kept_at("/home/me/.config/mozaic/", "mozaic:git", "graph"),
            "/home/me/.config/mozaic/show-me/mozaic-git/graph.sketch.json"
        );
        assert_eq!(folder_name("../x:y"), "..-x-y");
    }

    #[test]
    fn the_title_of_the_answer_starts_with_show_me() {
        assert_eq!(panel_title("A menu"), "Show me · A menu");
    }

    fn kept_of(each: &[(&str, &str)]) -> Kept {
        let mut kept = Kept::default();
        for (feature, how) in each {
            match *how {
                "asked" => kept.asked("mozaic:git", feature),
                "failed" => kept.failed("mozaic:git", feature, "Your agent stopped"),
                _ => kept.answered(answered("mozaic:git", feature, how, "Dec 15, 17:05")),
            }
        }
        kept
    }

    #[test]
    fn a_line_is_unasked_asking_answered_or_failed_by_what_was_last_noted() {
        let kept = kept_of(&[("a", "/a.sketch.json"), ("b", "asked"), ("c", "failed")]);
        assert_eq!(
            kept.status("mozaic:git", "a"),
            Status::Answered("Dec 15, 17:05")
        );
        assert_eq!(kept.status("mozaic:git", "b"), Status::Asking);
        assert_eq!(
            kept.status("mozaic:git", "c"),
            Status::Failed("Your agent stopped")
        );
        assert_eq!(kept.status("mozaic:git", "d"), Status::Unasked);
        assert_eq!(kept.status("mozaic:other", "a"), Status::Unasked);
    }

    #[test]
    fn asked_then_answered_and_asked_then_failed_each_leave_one_state() {
        let mut kept = kept_of(&[("a", "asked"), ("b", "asked")]);
        kept.answered(answered("mozaic:git", "a", "/a.sketch.json", "17:05"));
        kept.failed("mozaic:git", "b", "Your agent took more than 10 minutes");
        assert_eq!(kept.status("mozaic:git", "a"), Status::Answered("17:05"));
        assert_eq!(
            kept.status("mozaic:git", "b"),
            Status::Failed("Your agent took more than 10 minutes")
        );
        assert_eq!((kept.shown_me.len(), kept.waiting.len()), (1, 1));
        kept.asked("mozaic:git", "a");
        assert_eq!(kept.status("mozaic:git", "a"), Status::Asking);
        assert_eq!((kept.shown_me.len(), kept.waiting.len()), (0, 2));
    }

    #[test]
    fn an_old_shown_me_with_no_path_reads_as_asking_or_failed_as_it_did() {
        let mut kept = Kept::default();
        kept.answered(answered("mozaic:git", "a", "", ASKING));
        kept.answered(answered("mozaic:git", "b", "", "Your agent stopped"));
        assert_eq!(kept.status("mozaic:git", "a"), Status::Asking);
        assert_eq!(
            kept.status("mozaic:git", "b"),
            Status::Failed("Your agent stopped")
        );
    }

    #[test]
    fn a_restart_fails_each_ask_still_going_and_leaves_the_rest() {
        let mut kept = kept_of(&[("a", "/a.sketch.json"), ("b", "asked"), ("c", "failed")]);
        kept.interrupted(INTERRUPTED);
        assert_eq!(
            kept.status("mozaic:git", "a"),
            Status::Answered("Dec 15, 17:05")
        );
        assert_eq!(kept.status("mozaic:git", "b"), Status::Failed(INTERRUPTED));
        assert_eq!(
            kept.status("mozaic:git", "c"),
            Status::Failed("Your agent stopped")
        );
    }
}
