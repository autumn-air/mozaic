use crate::mozaic_catalog::{Extension, FeatureLine, ShownMe};

pub const ASKING: &str = "Asking your agent…";
pub const ANSWERED: &str = "Answered";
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

pub fn answered(pkg: &str, feature: &str, path: &str, at: &str) -> ShownMe {
    ShownMe {
        pkg: pkg.to_owned(),
        feature: feature.to_owned(),
        path: path.to_owned(),
        at: at.to_owned(),
    }
}

pub fn asking(pkg: &str, feature: &str) -> ShownMe {
    answered(pkg, feature, "", ASKING)
}

pub fn failed(pkg: &str, feature: &str, why: &str) -> ShownMe {
    answered(pkg, feature, "", why)
}

pub fn status<'a>(kept: &'a [ShownMe], pkg: &str, feature: &str) -> Status<'a> {
    match kept
        .iter()
        .find(|each| each.pkg == pkg && each.feature == feature)
    {
        None => Status::Unasked,
        Some(each) if !each.path.is_empty() => Status::Answered(&each.at),
        Some(each) if each.at == ASKING => Status::Asking,
        Some(each) => Status::Failed(&each.at),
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

    #[test]
    fn a_line_is_unasked_asking_answered_or_failed_by_what_was_last_noted() {
        let kept = [
            answered("mozaic:git", "a", "/a.sketch.json", "Dec 15, 17:05"),
            asking("mozaic:git", "b"),
            failed("mozaic:git", "c", "Your agent stopped"),
        ];
        assert_eq!(
            status(&kept, "mozaic:git", "a"),
            Status::Answered("Dec 15, 17:05")
        );
        assert_eq!(status(&kept, "mozaic:git", "b"), Status::Asking);
        assert_eq!(
            status(&kept, "mozaic:git", "c"),
            Status::Failed("Your agent stopped")
        );
        assert_eq!(status(&kept, "mozaic:git", "d"), Status::Unasked);
        assert_eq!(status(&kept, "mozaic:other", "a"), Status::Unasked);
    }
}
