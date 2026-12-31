const REDACTED: &str = "[redacted]";
const CODE_BLOCK: &str = "[code block]";
const PREFIXES: [&str; 8] = [
    "sk-",
    "ghp_",
    "gho_",
    "github_pat_",
    "xox",
    "AKIA",
    "AIza",
    "eyJ",
];
const SECRET_KEYS: [&str; 7] = [
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "authorization",
];
const NEGATIONS: [&str; 12] = [
    "no",
    "nope",
    "stop",
    "wait",
    "undo",
    "actually",
    "don't",
    "dont",
    "why did",
    "revert",
    "that's wrong",
    "that is wrong",
];
const REDIRECTS: [&str; 10] = [
    "i said",
    "not what i asked",
    "you forgot",
    "again",
    "still broken",
    "instead",
    "i told you",
    "i asked",
    "that's not",
    "i meant",
];
const OPENERS: [&str; 5] = [
    "This extension, ",
    "I'd like a change to Mozaic's ",
    "I'd like to offer my change to Mozaic's ",
    "Mozaic now ships a newer ",
    "Mozaic's agent had to ",
];
const REPLY_OF: &str = "Claude's reply to “";
const SAID_LIMIT: usize = 60;
const OVERLAP_NEEDS: f32 = 0.6;
const OVERLAP_MIN_WORDS: usize = 4;

#[cfg(feature = "reactor")]
const RUNS_A_COMMAND: &str = "execute";
pub const SHELL_TOOL: &str = "Bash";
#[cfg(feature = "folds")]
const UNTITLED_COMMAND: &str = "Terminal";
#[cfg(feature = "reactor")]
const CAUSES: [(&[&str], &str); 8] = [
    (&["hook error"], "refused by a hook"),
    (
        &["Permission for this action", "Permission to use"],
        "refused by a permission rule",
    ),
    (
        &["Blocked: sleep", "Blocked: standalone sleep"],
        "waited with sleep",
    ),
    (&["InputValidationError"], "called with the wrong input"),
    (&["timed out after"], "timed out"),
    (&["no matches found"], "a glob that matched nothing"),
    (&["command not found"], "a command that isn't installed"),
    (
        &["No such file or directory", "no such file or directory"],
        "a path that isn't there",
    ),
];

pub fn cap(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let kept: String = text.chars().take(limit).collect();
    format!("{}…", kept.trim_end())
}

pub fn tool_element(title: &str) -> (String, Option<String>) {
    let first = title.split_whitespace().next().unwrap_or("");
    let named = first
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
        .filter(|(server, tool)| !server.is_empty() && !tool.is_empty());
    match named {
        Some((server, tool)) => {
            let extension = match server.starts_with("mozaic") {
                true => tool.split('_').next().unwrap_or(tool),
                false => server,
            };
            (cap(tool, ELEMENT_LIMIT), Some(cap(extension, 40)))
        }
        None => match first.trim_matches(':') {
            "" => ("a tool".to_owned(), None),
            plain => (cap(plain, 40), None),
        },
    }
}

#[cfg(feature = "reactor")]
pub fn called_title(kind: &str, title: &str) -> String {
    if kind == RUNS_A_COMMAND && !title.starts_with("mcp__") && !title.starts_with(SHELL_TOOL) {
        return format!("{SHELL_TOOL} {title}").trim_end().to_owned();
    }
    title.to_owned()
}

#[cfg(feature = "folds")]
pub fn shell_word(tool: &str) -> bool {
    tool == UNTITLED_COMMAND
        || (tool.starts_with(|first: char| first.is_ascii_lowercase())
            && !tool.contains(['_', ' ']))
}

#[cfg(feature = "reactor")]
pub fn failure_cause(output: &str) -> Option<&'static str> {
    CAUSES
        .into_iter()
        .find(|(signs, _)| signs.iter().any(|sign| output.contains(sign)))
        .map(|(_, cause)| cause)
}

pub fn redact(text: &str, limit: usize) -> String {
    let without_code = fenced_out(text);
    let cleaned: Vec<String> = without_code.lines().map(redact_line).collect();
    cap(&cleaned.join("\n"), limit)
}

fn fenced_out(text: &str) -> String {
    let mut kept = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if !inside {
                kept.push(CODE_BLOCK.to_owned());
            }
            inside = !inside;
        } else if !inside {
            kept.push(line.to_owned());
        }
    }
    kept.join("\n")
}

fn redact_line(line: &str) -> String {
    let lowered = line.to_lowercase();
    if lowered.contains("-----begin") {
        return REDACTED.to_owned();
    }
    let words: Vec<String> = line
        .split(' ')
        .map(|word| {
            if looks_secret(word) {
                REDACTED.to_owned()
            } else {
                word.to_owned()
            }
        })
        .collect();
    let joined = words.join(" ");
    let lowered = joined.to_lowercase();
    for key in SECRET_KEYS {
        if let Some(at) = lowered
            .find(&format!("{key}="))
            .or_else(|| lowered.find(&format!("{key}:")))
        {
            let from = at + key.len() + 1;
            let rest = joined[from..].trim_start();
            let value_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            if value_end > 0 && !rest.starts_with(REDACTED) {
                let skipped = joined.len() - rest.len();
                return format!("{}{REDACTED}{}", &joined[..skipped], &rest[value_end..]);
            }
        }
    }
    joined
}

pub fn looks_secret(word: &str) -> bool {
    let bare = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-');
    if PREFIXES.iter().any(|prefix| bare.starts_with(prefix)) && bare.len() >= 16 {
        return true;
    }
    if bare.len() >= 32
        && bare
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        let digits = bare.chars().filter(char::is_ascii_digit).count();
        let letters = bare.chars().filter(char::is_ascii_alphabetic).count();
        return digits >= 4 && letters >= 4;
    }
    false
}

pub fn has_secret(text: &str) -> bool {
    text.lines().any(|line| redact_line(line) != line)
}

pub fn neutralize(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '`' => '\'',
            '<' => '‹',
            '>' => '›',
            other => other,
        })
        .collect()
}

pub fn marks_of(prompt: &str) -> Vec<&'static str> {
    let lowered = prompt.trim().to_lowercase();
    let mut marks = Vec::new();
    if starts_with_any(&lowered, &NEGATIONS) {
        marks.push("starts with a negation");
    }
    if REDIRECTS
        .iter()
        .any(|phrase| contains_phrase(&lowered, phrase))
    {
        marks.push("redirects");
    }
    marks
}

fn starts_with_any(lowered: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| {
        lowered.strip_prefix(phrase).is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric())
        })
    })
}

fn contains_phrase(lowered: &str, phrase: &str) -> bool {
    lowered.match_indices(phrase).any(|(at, _)| {
        let before = lowered[..at].chars().next_back();
        let after = lowered[at + phrase.len()..].chars().next();
        before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric())
    })
}

fn words_in(lowered: &str) -> impl Iterator<Item = &str> {
    lowered
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 3)
}

pub fn word_set(text: &str) -> Vec<String> {
    let mut words: Vec<String> = words_in(&text.to_lowercase()).map(str::to_owned).collect();
    words.sort();
    words.dedup();
    words
}

pub fn word_hashes(text: &str) -> Vec<u64> {
    let mut hashes: Vec<u64> = words_in(&text.to_lowercase())
        .map(|word| fnv(word.as_bytes()))
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    hashes
}

pub fn can_overlap<T>(words: &[T]) -> bool {
    words.len() >= OVERLAP_MIN_WORDS
}

pub fn overlaps<T: Ord>(a: &[T], b: &[T]) -> bool {
    let smaller = a.len().min(b.len());
    if smaller < OVERLAP_MIN_WORDS {
        return false;
    }
    let shared = a
        .iter()
        .filter(|word| b.binary_search(word).is_ok())
        .count();
    shared as f32 / smaller as f32 >= OVERLAP_NEEDS
}

pub fn sent_by_an_extension(prompt: &str) -> bool {
    OPENERS.iter().any(|opener| prompt.starts_with(opener))
}

pub fn skill_named(prompt: &str) -> Option<String> {
    let name: String = prompt
        .trim_start()
        .strip_prefix('/')?
        .chars()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | ':' | '_'))
        .collect();
    (!name.is_empty()).then_some(name)
}

pub const ELEMENT_LIMIT: usize = 48;
const MEMORY_INDEX: &str = "MEMORY.md";

pub fn element_name(text: &str) -> Option<String> {
    let name = text.trim();
    let plain = !name.is_empty()
        && name.chars().count() <= ELEMENT_LIMIT
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.' | '/'));
    (plain && !looks_secret(name)).then(|| name.to_owned())
}

pub fn short_unit(package: &str) -> String {
    package.rsplit(':').next().unwrap_or(package).to_owned()
}

pub fn scoped(unit: &str, id: &str) -> Option<String> {
    element_name(&format!("{unit}/{id}"))
}

pub fn kind_unit(kind: &str) -> String {
    short_unit(kind.split('/').next().unwrap_or(kind))
}

pub fn skill_tool(title: &str) -> Option<String> {
    let (first, rest) = title
        .trim()
        .split_once(|c: char| c == ':' || c.is_whitespace())?;
    if !first.eq_ignore_ascii_case("skill") {
        return None;
    }
    element_name(rest.trim().trim_start_matches('/'))
}

pub fn memory_note(path: &str) -> Option<String> {
    let (folder, file) = path.rsplit_once('/')?;
    let in_memory = folder.ends_with("/memory") && folder.contains("/.claude/");
    let note = in_memory && file.ends_with(".md") && file != MEMORY_INDEX;
    note.then(|| element_name(file)).flatten()
}

pub fn said(prompt: &str) -> String {
    let first = prompt.lines().next().unwrap_or(prompt).trim();
    let said: String = first.chars().take(SAID_LIMIT).collect();
    if said.len() < first.len() {
        format!("{said}…")
    } else {
        said
    }
}

pub fn reply_quoted(source: &str) -> Option<&str> {
    let inside = source.strip_prefix(REPLY_OF)?;
    inside.strip_suffix('”')
}

pub fn is_older_reply(source: &str, latest_prompt: Option<&str>) -> bool {
    match (reply_quoted(source), latest_prompt) {
        (Some(quoted), Some(latest)) => quoted != said(latest),
        (Some(_), None) => true,
        (None, _) => false,
    }
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn fingerprint(text: &str) -> String {
    format!("{:016x}", fnv(text.as_bytes()))
}

pub const SETTING_VALUE_LIMIT: usize = 40;
const SECRET_SETTINGS: [&str; 6] = [
    "token",
    "secret",
    "password",
    "credential",
    "apikey",
    "api-key",
];

pub fn plain_value(value: &str) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(value).ok()?;
    let plain = match &parsed {
        serde_json::Value::Bool(_) | serde_json::Value::Number(_) => true,
        serde_json::Value::String(text) => {
            text.chars().count() <= SETTING_VALUE_LIMIT && !has_secret(text)
        }
        _ => false,
    };
    plain.then(|| parsed.to_string())
}

pub fn secret_key(key: &[String]) -> bool {
    key.iter().any(|part| {
        let lowered = part.to_lowercase();
        SECRET_SETTINGS
            .iter()
            .any(|secret| lowered.contains(secret))
    })
}

pub const SHOWN_NAME_LIMIT: usize = 60;
pub const MOST_PANEL_TITLES: usize = 400;

pub fn shown_name(text: &str) -> String {
    let plain: String = text.chars().filter(|c| !c.is_control()).collect();
    cap(plain.trim(), SHOWN_NAME_LIMIT)
}

pub fn kept_titles(
    titles: Vec<crate::mozaic_tune::PanelTitle>,
) -> Vec<crate::mozaic_tune::PanelTitle> {
    titles
        .into_iter()
        .filter_map(|each| {
            let title = shown_name(&each.title);
            let kind = element_name(&each.kind)?;
            (!title.is_empty()).then_some(crate::mozaic_tune::PanelTitle { kind, title })
        })
        .take(MOST_PANEL_TITLES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_and_code_blocks_are_taken_out_before_anything_is_kept() {
        let said = redact(
            "use ghp_abcdefghijklmnopqrstuvwxyz0123 and password=hunter2 here\n```\nsecret code\n```\nthen stop",
            1500,
        );
        assert!(!said.contains("ghp_"));
        assert!(!said.contains("hunter2"));
        assert!(!said.contains("secret code"));
        assert!(said.contains("[code block]"));
        assert!(said.ends_with("then stop"));
    }

    #[test]
    fn only_id_like_names_are_kept_and_a_skill_or_memory_note_is_named_by_its_file() {
        assert_eq!(element_name(" pr-tour "), Some("pr-tour".to_owned()));
        assert_eq!(
            element_name("ao-sdlc:plan"),
            Some("ao-sdlc:plan".to_owned())
        );
        assert_eq!(element_name("two words"), None);
        assert_eq!(element_name(&"x".repeat(ELEMENT_LIMIT + 1)), None);
        assert_eq!(element_name("ghp_abcdefghijklmnopqrstuvwxyz0123"), None);
        assert_eq!(skill_tool("Skill: simplify"), Some("simplify".to_owned()));
        assert_eq!(skill_tool("Skill /pr-tour"), Some("pr-tour".to_owned()));
        assert_eq!(skill_tool("Skill"), None);
        assert_eq!(skill_tool("Skills: a"), None);
        assert_eq!(skill_tool("Bash skill"), None);
        let notes = "/Users/a/.claude/projects/-Users-a-work/memory";
        assert_eq!(
            memory_note(&format!("{notes}/work-in-a-worktree.md")),
            Some("work-in-a-worktree.md".to_owned())
        );
        assert_eq!(memory_note(&format!("{notes}/MEMORY.md")), None);
        assert_eq!(memory_note("/work/memory/notes.md"), None);
        assert_eq!(memory_note(&format!("{notes}/secret.txt")), None);
        assert_eq!(
            scoped("git", "switch-branch"),
            Some("git/switch-branch".to_owned())
        );
    }

    #[test]
    fn a_tool_is_named_by_its_title_and_an_extensions_tool_by_its_extension() {
        assert_eq!(tool_element("Bash cargo test"), ("Bash".to_owned(), None));
        assert_eq!(tool_element(""), ("a tool".to_owned(), None));
        let long = "cards_with_no_size_in_the_current_sprint_b";
        assert_eq!(tool_element(&format!("mcp__mozaic__{long}")).0, long);
        assert_eq!(element_name(long).as_deref(), Some(long));
        assert_eq!(
            tool_element("mcp__mozaic-act__sketch_show"),
            ("sketch_show".to_owned(), Some("sketch".to_owned()))
        );
        assert_eq!(
            tool_element("mcp__github__create_issue"),
            ("create_issue".to_owned(), Some("github".to_owned()))
        );
    }

    #[test]
    fn a_command_claude_ran_is_bash_whatever_its_title_and_an_extensions_command_keeps_its_name() {
        let named = |kind: &str, title: &str| tool_element(&called_title(kind, title)).0;
        assert_eq!(named("execute", "Terminal"), "Bash");
        assert_eq!(named("execute", "cd /work && ls"), "Bash");
        assert_eq!(named("execute", ""), "Bash");
        assert_eq!(named("execute", "Bash ls"), "Bash");
        assert_eq!(
            named("execute", "mcp__mozaic-act__terminal_run"),
            "terminal_run"
        );
        assert_eq!(named("other", "Monitor"), "Monitor");
        assert!(shell_word("cd") && shell_word("Terminal"));
        assert!(!shell_word("Monitor") && !shell_word("sketch_see") && !shell_word("a tool"));
    }

    #[test]
    fn a_failures_cause_is_told_from_its_output_and_an_unknown_one_is_none() {
        assert_eq!(
            failure_cause("Exit code 1\n(eval):1: no matches found: --include=*.cs"),
            Some("a glob that matched nothing")
        );
        assert_eq!(
            failure_cause("PreToolUse:Bash hook error: No such file or directory"),
            Some("refused by a hook")
        );
        assert_eq!(
            failure_cause("ls: /tmp/x: No such file or directory"),
            Some("a path that isn't there")
        );
        assert_eq!(failure_cause("Exit code 1"), None);
    }

    #[test]
    fn long_words_are_cut_to_the_limit_with_an_ellipsis() {
        assert_eq!(cap("abcdef", 3), "abc…");
        assert_eq!(cap("abc", 3), "abc");
    }

    #[test]
    fn a_prompt_that_starts_with_a_negation_or_redirects_is_marked() {
        assert_eq!(
            marks_of("No, ask before you restart"),
            ["starts with a negation"]
        );
        assert_eq!(marks_of("Stop, don't restart"), ["starts with a negation"]);
        assert_eq!(marks_of("I said use bun"), ["redirects"]);
        assert!(marks_of("nothing to see here, notably").is_empty());
        assert!(marks_of("do it again please").contains(&"redirects"));
        assert!(marks_of("this is a againstorm").is_empty());
    }

    #[test]
    fn prompts_that_share_most_of_their_words_repeat_each_other() {
        let a = word_set("rebase on main and rerun your tier please");
        let b = word_set("please rebase on main then rerun your tier");
        let c = word_set("explain the borrow checker to me slowly");
        assert!(overlaps(&a, &b));
        assert!(!overlaps(&a, &c));
        assert!(!overlaps(&word_set("ok go"), &word_set("ok go")));
    }

    #[test]
    fn hashed_words_overlap_exactly_when_the_words_themselves_do() {
        let pairs = [
            (
                "rebase on main and rerun your tier please",
                "please rebase on main then rerun your tier",
            ),
            (
                "rebase on main and rerun your tier please",
                "explain the borrow checker to me slowly",
            ),
            ("ok go", "ok go"),
            (
                "Always WORK in a worktree",
                "always work in a worktree, thanks",
            ),
        ];
        for (a, b) in pairs {
            assert_eq!(
                overlaps(&word_hashes(a), &word_hashes(b)),
                overlaps(&word_set(a), &word_set(b)),
                "{a} / {b}"
            );
        }
    }

    #[test]
    fn prompts_an_extension_sent_are_known_by_their_fixed_opening() {
        assert!(sent_by_an_extension(
            "This extension, git, fails to build:\n\nx"
        ));
        assert!(!sent_by_an_extension("this extension is slow"));
    }

    #[test]
    fn a_skill_run_is_a_prompt_that_starts_with_a_slash_and_a_name() {
        assert_eq!(skill_named("/review-pr 12"), Some("review-pr".to_owned()));
        assert_eq!(skill_named("  /simplify"), Some("simplify".to_owned()));
        assert_eq!(skill_named("/ nothing"), None);
        assert_eq!(skill_named("what is /tmp"), None);
    }

    #[test]
    fn an_excerpt_is_from_an_older_reply_when_its_prompt_is_not_the_latest_one() {
        let latest = "why does it fail?\nsee the log";
        assert!(!is_older_reply(
            "Claude's reply to “why does it fail?”",
            Some(latest)
        ));
        assert!(is_older_reply(
            "Claude's reply to “add a test”",
            Some(latest)
        ));
        assert!(is_older_reply("Claude's reply to “add a test”", None));
        assert!(!is_older_reply("src/main.rs", Some(latest)));
        let long = "x".repeat(80);
        assert!(!is_older_reply(
            &format!("Claude's reply to “{}…”", "x".repeat(60)),
            Some(&long)
        ));
    }

    #[test]
    fn neutralizing_swaps_each_character_for_one_so_quotes_still_line_up() {
        let text = "a `b` <c>";
        let neutral = neutralize(text);
        assert_eq!(neutral.chars().count(), text.chars().count());
        assert!(!neutral.contains('`') && !neutral.contains('<') && !neutral.contains('>'));
    }

    #[test]
    fn a_fingerprint_changes_with_the_text() {
        assert_ne!(fingerprint("a"), fingerprint("b"));
        assert_eq!(fingerprint("a"), fingerprint("a"));
    }
}
