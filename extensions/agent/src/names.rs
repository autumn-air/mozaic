pub const CARD_KEY: &str = "send-to";

pub fn claude_in(name: &str) -> String {
    format!("Claude in {name}")
}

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
    fn a_message_turn_is_signed_with_the_senders_name_alone() {
        assert_eq!(claude_in("mozaic"), "Claude in mozaic");
        assert_eq!(signed(&claude_in("mozaic")), "mozaic");
        assert_eq!(signed("mozaic"), "mozaic");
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
