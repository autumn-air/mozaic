pub const REPO: &str = "autumn-air/mozaic";
const HOSTS: [&str; 3] = [
    "https://github.com/",
    "ssh://git@github.com/",
    "git@github.com:",
];

pub fn configured() -> Option<String> {
    std::env::var("MOZAIC_UPSTREAM")
        .ok()
        .map(|url| url.trim().to_owned())
        .filter(|url| !url.is_empty())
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
}
