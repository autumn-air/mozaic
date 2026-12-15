use mozaic_attention::{Clear, Raise, Severity};

const ATTENTION: &str = mozaic_attention::PACKAGE;
const KEY: &str = "origin-ahead";

pub fn signal(title: String) -> Raise {
    Raise {
        key: KEY.to_owned(),
        severity: Severity::Info,
        title,
        detail: None,
        panel: None,
        workspace: None,
        actions: Vec::new(),
    }
}

pub async fn behind(title: String) {
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &signal(title)).await {
        eprintln!("telling you GitHub is ahead: {reason}");
    }
}

pub async fn caught_up() {
    let clear = Clear {
        key: KEY.to_owned(),
    };
    if let Err(reason) = mozaic_reactor::request(ATTENTION, &clear).await {
        eprintln!("clearing the GitHub-is-ahead signal: {reason}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signal_is_an_info_under_one_key_so_a_new_set_replaces_the_old() {
        let raised = signal("GitHub has 2 commits main doesn't".to_owned());
        assert_eq!(raised.key, KEY);
        assert!(matches!(raised.severity, Severity::Info));
        assert_eq!(raised.title, "GitHub has 2 commits main doesn't");
    }
}
