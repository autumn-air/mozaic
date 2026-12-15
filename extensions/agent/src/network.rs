use serde_json::Value;

#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub const PROBE_MS: u32 = 5_000;
#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub const PROBE_WAIT_MS: u32 = 6_000;
#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub const PROBE_URL: &str = "https://api.anthropic.com";
#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub const RESET_MARGIN_MS: u64 = 5_000;
#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub const LIMIT_RECHECK_MS: u32 = 300_000;
#[cfg_attr(
    not(all(feature = "reactor", target_arch = "wasm32")),
    allow(dead_code)
)]
pub const REASON: &str = "the network dropped";
const MARKS: [&str; 10] = [
    "enotfound",
    "eai_again",
    "econnreset",
    "econnrefused",
    "etimedout",
    "enetunreach",
    "ehostunreach",
    "fetch failed",
    "unable to connect",
    "network is unreachable",
];

pub fn dropped(message: &str, data: Option<&Value>) -> bool {
    let text = format!(
        "{message} {}",
        data.map_or_else(String::new, ToString::to_string)
    )
    .to_lowercase();
    MARKS.iter().any(|mark| text.contains(mark))
}

pub fn reached(code: &str) -> bool {
    let code = code.trim();
    code.len() == 3 && code != "000" && code.chars().all(|digit| digit.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_failure_naming_a_network_error_is_a_drop() {
        assert!(dropped(
            "API Error: Unable to connect to API (ENOTFOUND)",
            None
        ));
        assert!(dropped(
            "Internal error",
            Some(&json!({"details": "fetch failed: ECONNRESET"}))
        ));
        assert!(dropped("getaddrinfo EAI_AGAIN api.anthropic.com", None));
    }

    #[test]
    fn other_failures_are_not_a_drop() {
        assert!(!dropped("Authentication required", None));
        assert!(!dropped(
            "Internal error",
            Some(&json!({"details": "overloaded"}))
        ));
    }

    #[test]
    fn any_http_answer_means_the_network_is_back() {
        assert!(reached("200\n"));
        assert!(reached("404"));
        assert!(!reached("000"));
        assert!(!reached(""));
        assert!(!reached("curl: (6)"));
    }
}
