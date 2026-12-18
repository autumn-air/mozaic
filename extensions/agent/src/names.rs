pub const CARD_KEY: &str = "send-to";
pub const THREAD_STREAM: &str = "thread:";

pub fn is_thread(stream: &str) -> bool {
    stream.starts_with(THREAD_STREAM)
}

#[cfg(any(test, feature = "folds"))]
pub fn sender_signed(terminal: &str, name: &str) -> String {
    if is_thread(terminal) {
        name.to_owned()
    } else {
        claude_in(name)
    }
}

#[cfg(any(test, feature = "folds"))]
pub const TITLE_LENGTH: usize = 40;

#[cfg(any(test, feature = "folds"))]
pub fn short_title(title: &str) -> Option<String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return None;
    }
    if title.chars().count() <= TITLE_LENGTH {
        return Some(title);
    }
    let kept: String = title.chars().take(TITLE_LENGTH - 1).collect();
    Some(format!("{}…", kept.trim_end()))
}

#[cfg(any(test, not(feature = "folds")))]
pub fn titled(update: &serde_json::Value) -> Option<Option<String>> {
    let title = update.get("title")?;
    Some(title.as_str().map(ToOwned::to_owned))
}

pub fn claude_in(name: &str) -> String {
    format!("Claude in {name}")
}

#[cfg(any(test, feature = "folds"))]
pub fn signed(sender: &str) -> &str {
    sender.strip_prefix("Claude in ").unwrap_or(sender)
}

pub fn sent_to_title(asked: &str, done: bool) -> String {
    let verb = if done { "Sent" } else { "Send" };
    format!("{verb} to {}", claude_in(asked))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_one_line_cut_to_forty_characters_with_an_ellipsis() {
        assert_eq!(
            short_title("  Fix  login\nredirect "),
            Some("Fix login redirect".to_owned())
        );
        assert_eq!(short_title("   "), None);
        let long =
            short_title("Rework the whole settings page so every row explains itself").unwrap();
        assert_eq!(long.chars().count(), TITLE_LENGTH);
        assert!(long.ends_with('…'));
        let exact = "a".repeat(TITLE_LENGTH);
        assert_eq!(short_title(&exact), Some(exact));
    }

    #[test]
    fn a_session_info_update_says_a_title_took_one_away_or_left_it_alone() {
        use serde_json::json;
        assert_eq!(
            titled(&json!({"sessionUpdate": "session_info_update", "title": "Fix login"})),
            Some(Some("Fix login".to_owned()))
        );
        assert_eq!(titled(&json!({"title": null})), Some(None));
        assert_eq!(
            titled(&json!({"sessionUpdate": "session_info_update"})),
            None
        );
    }

    #[test]
    fn a_message_turn_is_signed_with_the_senders_name_alone() {
        assert_eq!(claude_in("mozaic"), "Claude in mozaic");
        assert_eq!(signed(&claude_in("mozaic")), "mozaic");
        assert_eq!(signed("mozaic"), "mozaic");
    }

    #[test]
    fn a_thread_turn_is_signed_with_who_said_it_and_a_terminals_with_claude_in() {
        assert_eq!(sender_signed("thread:mozaic:file|/a.rs", "Sam"), "Sam");
        assert_eq!(sender_signed("terminal:1", "mozaic"), "Claude in mozaic");
        assert!(is_thread("thread:x") && !is_thread("terminal:1"));
    }

    #[test]
    fn the_tool_row_says_where_the_message_went_once_it_has() {
        assert_eq!(
            sent_to_title("explorer", false),
            "Send to Claude in explorer"
        );
        assert_eq!(
            sent_to_title("explorer", true),
            "Sent to Claude in explorer"
        );
    }
}
