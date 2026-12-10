const FENCES: [&str; 2] = ["```", "~~~"];
const LONGEST_ENDING: usize = 6;

pub fn letters(text: &str) -> usize {
    text.chars().count()
}

pub fn times(count: usize) -> String {
    match count {
        1 => "once".to_owned(),
        2 => "twice".to_owned(),
        _ => format!("{count} times"),
    }
}

fn without_line_number(label: &str) -> &str {
    let mut rest = label;
    for _ in 0..2 {
        match rest.rsplit_once(':') {
            Some((before, after))
                if !after.is_empty() && after.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                rest = before;
            }
            _ => break,
        }
    }
    rest
}

pub fn file_name(label: &str) -> Option<&str> {
    let label = without_line_number(label.trim());
    if label.is_empty() || label.contains(char::is_whitespace) {
        return None;
    }
    let name = label.rsplit('/').next().unwrap_or(label);
    let (stem, ending) = name.rsplit_once('.')?;
    let ending_fits = (1..=LONGEST_ENDING).contains(&ending.len())
        && ending.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && ending.bytes().any(|byte| byte.is_ascii_alphabetic());
    (!stem.is_empty() && ending_fits).then_some(name)
}

pub fn names_a_path(label: &str) -> bool {
    let label = label.trim();
    file_name(label).is_some()
        || (label.contains('/') && !label.contains(char::is_whitespace) && label.len() > 1)
}

fn outside_fences(markdown: &str) -> impl Iterator<Item = &str> {
    let mut fenced = false;
    markdown.lines().filter(move |line| {
        let trimmed = line.trim_start();
        if FENCES.iter().any(|fence| trimmed.starts_with(fence)) {
            fenced = !fenced;
            return false;
        }
        !fenced
    })
}

fn is_heading(line: &str) -> bool {
    let marks = line.bytes().take_while(|byte| *byte == b'#').count();
    (1..=6).contains(&marks) && line[marks..].starts_with(' ')
}

pub fn has_heading(markdown: &str) -> bool {
    outside_fences(markdown).any(|line| is_heading(line.trim_start()))
}

pub fn bold_heading(markdown: &str) -> Option<&str> {
    let mut lines = markdown
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let first = lines.next()?;
    lines.next()?;
    let inner = first
        .strip_prefix("**")
        .and_then(|rest| rest.strip_suffix("**").or_else(|| rest.strip_suffix("**:")))?;
    let inner = inner.trim().trim_end_matches(':').trim();
    (!inner.is_empty() && !inner.contains("**")).then_some(inner)
}

fn is_rule_row(line: &str) -> bool {
    line.contains("---")
        && line
            .chars()
            .all(|letter| matches!(letter, '|' | '-' | ':' | ' '))
}

pub fn has_table(markdown: &str) -> bool {
    let lines: Vec<&str> = outside_fences(markdown).map(str::trim).collect();
    lines
        .windows(2)
        .any(|pair| pair[0].starts_with('|') && is_rule_row(pair[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_has_an_ending_and_no_spaces() {
        assert_eq!(
            file_name("settings-section-page.component.ts"),
            Some("settings-section-page.component.ts")
        );
        assert_eq!(file_name("app/src/main.rs:42"), Some("main.rs"));
        assert_eq!(file_name("src/lib.rs:10:4"), Some("lib.rs"));
        assert_eq!(file_name("Open main.rs"), None);
        assert_eq!(file_name("v1.2"), None);
        assert_eq!(file_name("Ask Claude…"), None);
        assert_eq!(file_name(".gitignore"), None);
    }

    #[test]
    fn a_path_is_a_file_or_a_folder_with_slashes() {
        assert!(names_a_path("app/src/renderer/"));
        assert!(names_a_path("README.md"));
        assert!(!names_a_path("Open the file"));
        assert!(!names_a_path("/"));
        assert!(!names_a_path("Yes / No"));
    }

    #[test]
    fn headings_in_code_fences_are_code() {
        assert!(has_heading("Intro\n\n## Where it runs\n\nIn the window."));
        assert!(!has_heading("```sh\n# a comment\n```"));
        assert!(!has_heading("#hashtag and #42"));
    }

    #[test]
    fn a_bold_first_line_over_more_text_stands_in_for_a_heading() {
        assert_eq!(
            bold_heading("**Who builds what:**\n\n- agent: a request"),
            Some("Who builds what")
        );
        assert_eq!(bold_heading("**Names**:\nmore"), Some("Names"));
        assert_eq!(bold_heading("**Only this line**"), None);
        assert_eq!(bold_heading("**Bold** then words\nmore"), None);
    }

    #[test]
    fn a_pipe_table_needs_its_rule_row() {
        assert!(has_table("| a | b |\n|---|:--:|\n| 1 | 2 |"));
        assert!(!has_table("a | b\nno rule"));
        assert!(!has_table("```\n| a |\n|---|\n```"));
    }

    #[test]
    fn counts_are_said_in_words() {
        assert_eq!(times(1), "once");
        assert_eq!(times(2), "twice");
        assert_eq!(times(7), "7 times");
    }
}
