pub const CARD_KEY: &str = "send-to";

pub fn claude_in(name: &str) -> String {
    format!("Claude in {name}")
}

pub fn signed(sender: &str) -> &str {
    sender.strip_prefix("Claude in ").unwrap_or(sender)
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
}
