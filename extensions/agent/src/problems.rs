use mozaic_language_servers::{Report, Severity};

fn severity_word(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Information => "information",
    }
}

pub fn with_problems(text: String, report: &Report) -> String {
    if report.problems.is_empty() {
        return text;
    }
    let lines: Vec<String> = report
        .problems
        .iter()
        .map(|found| {
            format!(
                "- line {}, {}: {}",
                found.line,
                severity_word(found.severity),
                found.message
            )
        })
        .collect();
    let more = match report.total as usize - report.problems.len() {
        0 => String::new(),
        left => format!("\n- and {left} more"),
    };
    format!(
        "{text}\n\nProblems the language server reports on these lines:\n{}{more}",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use mozaic_language_servers::Located;

    use super::*;

    fn located(line: u32, severity: Severity, message: &str) -> Located {
        Located {
            path: "/a.rs".to_owned(),
            severity,
            line,
            column: 1,
            message: message.to_owned(),
            code: None,
        }
    }

    #[test]
    fn a_selection_with_no_problems_is_sent_as_it_is() {
        let report = Report {
            problems: Vec::new(),
            total: 0,
        };
        assert_eq!(
            with_problems("let a = 1;".to_owned(), &report),
            "let a = 1;"
        );
    }

    #[test]
    fn a_selections_problems_follow_its_text_one_to_a_line() {
        let report = Report {
            problems: vec![
                located(8, Severity::Error, "E1: bad"),
                located(9, Severity::Warning, "unused"),
            ],
            total: 2,
        };
        assert_eq!(
            with_problems("let a = 1;".to_owned(), &report),
            "let a = 1;\n\nProblems the language server reports on these lines:\n- line 8, error: E1: bad\n- line 9, warning: unused"
        );
    }

    #[test]
    fn a_cut_list_says_how_many_more_there_were() {
        let report = Report {
            problems: vec![located(8, Severity::Error, "bad")],
            total: 4,
        };
        assert!(
            with_problems("x".to_owned(), &report).ends_with("- line 8, error: bad\n- and 3 more")
        );
    }
}
