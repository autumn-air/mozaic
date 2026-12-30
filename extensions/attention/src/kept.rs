use crate::mozaic_attention::Severity;

pub fn collected(severity: &Severity) -> bool {
    *severity != Severity::Ok
}

pub fn row_of(source: &str, key: &str) -> String {
    serde_json::json!([source, key]).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_success_goes_nowhere() {
        assert!(!collected(&Severity::Ok));
        assert!(collected(&Severity::Info));
        assert!(collected(&Severity::Warn));
        assert!(collected(&Severity::Bad));
    }
}
