const SIGNED_OUT: &str = "Authentication required";

pub fn explained(reason: String, inside: bool, sign_in: Option<&str>) -> String {
    match sign_in {
        Some(how) if inside && reason.contains(SIGNED_OUT) => format!("{reason}. {how}"),
        _ => reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_out_inside_a_container_says_how_the_provider_signs_in() {
        let how = Some("Run claude in this terminal, sign in, then ask again");
        assert_eq!(
            explained("Authentication required".into(), true, how),
            "Authentication required. Run claude in this terminal, sign in, then ask again"
        );
        assert_eq!(
            explained("Authentication required".into(), false, how),
            "Authentication required"
        );
        assert_eq!(
            explained("Authentication required".into(), true, None),
            "Authentication required"
        );
        assert_eq!(explained("overloaded".into(), true, how), "overloaded");
    }
}
