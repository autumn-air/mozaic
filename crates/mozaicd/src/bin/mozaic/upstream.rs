use mozaicd::{Paths, Settings};

pub const REPO: &str = "autumn-air/mozaic";
const DEVTOOLS: &str = "mozaic:devtools";
const HOSTS: [&str; 3] = [
    "https://github.com/",
    "ssh://git@github.com/",
    "git@github.com:",
];

pub fn configured() -> Option<String> {
    chosen(std::env::var("MOZAIC_UPSTREAM").ok(), set_in_settings)
}

fn chosen(given: Option<String>, set: impl FnOnce() -> Option<String>) -> Option<String> {
    let named = |url: String| Some(url.trim().to_owned()).filter(|url| !url.is_empty());
    given.and_then(named).or_else(|| set().and_then(named))
}

fn set_in_settings() -> Option<String> {
    let paths = Paths::from_env().ok()?;
    setting_in(&Settings::load(&paths.settings()).ok()?)
}

fn setting_in(settings: &Settings) -> Option<String> {
    settings
        .extension(DEVTOOLS)
        .get("upstream")?
        .as_str()
        .map(str::to_owned)
}

pub fn repo(upstream: Option<&str>) -> String {
    let Some(url) = upstream.map(str::trim).filter(|url| !url.is_empty()) else {
        return REPO.to_owned();
    };
    let path = HOSTS
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))
        .unwrap_or(url);
    path.trim_end_matches('/')
        .trim_end_matches(".git")
        .to_owned()
}

pub fn clone_url(upstream: Option<&str>) -> String {
    upstream.map_or_else(|| format!("https://github.com/{REPO}.git"), str::to_owned)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn feedback_and_offers_go_to_one_repository_unless_mozaic_upstream_names_another() {
        assert_eq!(repo(None), "autumn-air/mozaic");
        assert_eq!(repo(Some("")), "autumn-air/mozaic");
        assert_eq!(repo(Some("https://github.com/me/mozaic.git")), "me/mozaic");
        assert_eq!(repo(Some("git@github.com:me/mozaic.git")), "me/mozaic");
        assert_eq!(repo(Some("https://github.com/me/mozaic/")), "me/mozaic");
        assert_eq!(clone_url(None), "https://github.com/autumn-air/mozaic.git");
        assert_eq!(
            clone_url(Some("file:///tmp/upstream.git")),
            "file:///tmp/upstream.git"
        );
    }

    #[test]
    fn mozaic_upstream_wins_and_otherwise_devtools_upstream_setting_names_the_repository() {
        let set = || Some("file:///tmp/set.git".to_owned());
        let given = Some("file:///tmp/given.git".to_owned());
        assert_eq!(chosen(given, set).as_deref(), Some("file:///tmp/given.git"));
        assert_eq!(chosen(None, set).as_deref(), Some("file:///tmp/set.git"));
        assert_eq!(
            chosen(Some(" ".to_owned()), set).as_deref(),
            Some("file:///tmp/set.git")
        );
        assert_eq!(chosen(None, || Some(String::new())), None);
        assert_eq!(chosen(None, || None), None);
    }

    #[test]
    fn devtools_upstream_setting_is_read_from_its_table_in_settings() {
        let text = "[extensions.\"mozaic:devtools\"]\nupstream = \"file:///tmp/up.git\"\n";
        let settings = Settings::parse(text, Path::new("settings.toml")).unwrap();
        assert_eq!(setting_in(&settings).as_deref(), Some("file:///tmp/up.git"));
        assert_eq!(setting_in(&Settings::default()), None);
    }
}
