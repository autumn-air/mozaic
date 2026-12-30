use serde_json::Value;

use crate::mozaic_agent::{ReadNote, SentPart, SessionRead, SessionTaint};

const OURS: [&str; 2] = ["mcp__mozaic__", "mcp__mozaic-act__"];
const READS_NOTHING: [&str; 20] = [
    "Agent",
    "AskUserQuestion",
    "CronCreate",
    "CronDelete",
    "Edit",
    "EnterPlanMode",
    "EnterWorktree",
    "ExitPlanMode",
    "ExitWorktree",
    "KillShell",
    "MultiEdit",
    "NotebookEdit",
    "ScheduleWakeup",
    "Skill",
    "Task",
    "TaskStop",
    "TodoWrite",
    "ToolSearch",
    "Write",
    "SendMessage",
];
const READS_PRIVATE: [&str; 6] = ["Glob", "Grep", "LS", "LSP", "NotebookRead", "Read"];
const READS_UNTRUSTED: [&str; 2] = ["WebFetch", "WebSearch"];
const WHAT: usize = 80;

fn kinds(tool: &str) -> (bool, bool) {
    if READS_NOTHING.contains(&tool) || OURS.iter().any(|ours| tool.starts_with(ours)) {
        (false, false)
    } else if READS_PRIVATE.contains(&tool) {
        (false, true)
    } else if READS_UNTRUSTED.contains(&tool) {
        (true, false)
    } else {
        (true, true)
    }
}

pub fn claude_read(update: &Value) -> Option<ReadNote> {
    let tool = update["_meta"]["claudeCode"]["toolName"]
        .as_str()
        .or_else(|| update["name"].as_str())?;
    let asked = update["rawInput"]
        .as_object()
        .is_some_and(|input| !input.is_empty());
    let ended = matches!(update["status"].as_str(), Some("completed" | "failed"));
    let (untrusted, private) = kinds(tool);
    ((asked || ended) && (untrusted || private)).then(|| ReadNote {
        what: said_of(tool, update),
        untrusted,
        private,
    })
}

fn said_of(tool: &str, update: &Value) -> String {
    let input = &update["rawInput"];
    let named = [
        ("WebFetch", "web page", "url"),
        ("WebSearch", "web search", "query"),
        ("Read", "file", "file_path"),
        ("Bash", "shell command", "command"),
    ]
    .into_iter()
    .find(|(name, ..)| *name == tool)
    .and_then(|(_, kind, key)| Some(format!("{kind} {}", input[key].as_str()?)));
    let said = named.unwrap_or_else(|| tool.to_owned());
    let line = said.lines().next().unwrap_or_default();
    if line.chars().count() <= WHAT {
        line.to_owned()
    } else {
        let start: String = line.chars().take(WHAT).collect();
        format!("{start}…")
    }
}

pub fn adds(taint: &SessionTaint, note: &ReadNote) -> bool {
    note.untrusted && taint.untrusted.is_none() || note.private && taint.private.is_none()
}

pub fn line(read: &SessionRead, now: u64) -> String {
    let ago = now.saturating_sub(read.at.0) / 60_000;
    let when = match ago {
        0 => "less than a minute before".to_owned(),
        1 => "1 minute before".to_owned(),
        2..60 => format!("{ago} minutes before"),
        60..120 => "1 hour before".to_owned(),
        _ => format!("{} hours before", ago / 60),
    };
    format!("{}, {when}", read.what)
}

pub fn also_read(session: Option<SessionRead>, script: &[String]) -> Option<SessionRead> {
    session.filter(|read| !script.contains(&read.what))
}

pub fn told(parts: &[SentPart], untrusted: &str, private: &str) -> String {
    parts
        .iter()
        .map(|part| format!("{}: {}", part.label, part.value))
        .chain([
            format!("It read text someone else wrote: {untrusted}"),
            format!("It read something private: {private}"),
        ])
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;
    use serde_json::json;

    use super::*;
    use crate::taint::noted;

    fn called(tool: &str, input: Value) -> Value {
        json!({"_meta": {"claudeCode": {"toolName": tool}}, "rawInput": input})
    }

    fn kinds_of(tool: &str) -> Option<(bool, bool)> {
        claude_read(&called(tool, json!({"a": 1}))).map(|note| (note.untrusted, note.private))
    }

    #[test]
    fn claudes_own_tools_count_for_what_they_can_bring_in() {
        assert_eq!(kinds_of("WebFetch"), Some((true, false)));
        assert_eq!(kinds_of("Read"), Some((false, true)));
        for both in [
            "Bash",
            "Workflow",
            "TaskOutput",
            "mcp__other__get",
            "NewTool",
        ] {
            assert_eq!(kinds_of(both), Some((true, true)), "{both}");
        }
        for none in [
            "Edit",
            "Agent",
            "TodoWrite",
            "mcp__mozaic__terminal_commands",
        ] {
            assert_eq!(kinds_of(none), None, "{none}");
        }
    }

    #[test]
    fn a_call_is_counted_once_it_says_what_it_reads_or_ends() {
        assert_eq!(claude_read(&called("Read", json!({}))), None);
        let ended = json!({"_meta": {"claudeCode": {"toolName": "Read"}}, "status": "completed"});
        assert_eq!(claude_read(&ended).unwrap().what, "Read");
        let read = claude_read(&called("Read", json!({"file_path": "notes.md"}))).unwrap();
        assert_eq!(read.what, "file notes.md");
    }

    #[test]
    fn the_first_read_of_each_kind_is_the_one_kept() {
        let web = ReadNote {
            what: "web page a".into(),
            untrusted: true,
            private: false,
        };
        let taint = noted(SessionTaint::default(), &web, 1);
        assert!(!adds(&taint, &web));
        let both = ReadNote {
            what: "shell command ls".into(),
            untrusted: true,
            private: true,
        };
        assert!(adds(&taint, &both));
        let taint = noted(taint, &both, 2);
        assert_eq!(taint.untrusted.unwrap().what, "web page a");
        assert_eq!(taint.private.unwrap().at.0, 2);
    }

    #[test]
    fn a_scripts_own_read_isnt_named_again_as_the_sessions() {
        let session = || {
            Some(SessionRead {
                what: "Web url".into(),
                at: U64(1),
            })
        };
        assert_eq!(also_read(session(), &["Web url".into()]), None);
        assert_eq!(also_read(session(), &["Queue next".into()]), session());
        assert_eq!(also_read(session(), &[]), session());
        assert_eq!(also_read(None, &["Web url".into()]), None);
    }

    #[test]
    fn the_inbox_says_what_would_be_sent_and_both_things_read() {
        let parts = [SentPart {
            label: "command".into(),
            value: "ls".into(),
        }];
        assert_eq!(
            told(&parts, "web page a", "file b"),
            "command: ls\nIt read text someone else wrote: web page a\nIt read something private: file b"
        );
    }

    #[test]
    fn a_read_says_how_long_before_the_ask_it_was() {
        let read = SessionRead {
            what: "file a".into(),
            at: U64(0),
        };
        assert_eq!(line(&read, 30_000), "file a, less than a minute before");
        assert_eq!(line(&read, 120_000), "file a, 2 minutes before");
        assert_eq!(line(&read, 7_200_000), "file a, 2 hours before");
    }
}
