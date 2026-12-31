use crate::modelcheck::repeats;
use crate::mozaic_tune::{
    Change, FixKind, Known, Proposal, ProposalKind, Task, Trouble, UsageKind, UsageRow, UsageStatus,
};
use crate::usage::{SAVED_SCRIPTS, row_id};
use crate::words::neutralize;

const MOST_SUGGESTED: usize = 3;

pub fn title(name: &str) -> String {
    format!("Fix the saved script {name}, which often fails or is declined")
}

fn times(count: u32) -> String {
    match count {
        1 => "once".to_owned(),
        count => format!("{count} times"),
    }
}

fn counted(trouble: &Trouble) -> String {
    let mut said = Vec::new();
    if trouble.failed > 0 {
        said.push(format!("failed {}", times(trouble.failed)));
    }
    if trouble.declined > 0 {
        said.push(format!("was declined {}", times(trouble.declined)));
    }
    let days = match trouble.days {
        1 => "1 day".to_owned(),
        days => format!("{days} days"),
    };
    let causes = if trouble.causes.is_empty() {
        String::new()
    } else {
        format!(" Failures showed: {}.", trouble.causes.join(", "))
    };
    format!(
        "In the last 30 days it {}, on {days}.{causes}",
        said.join(" and ")
    )
}

fn task_prompt(name: &str, why: &str) -> String {
    format!(
        "Tune-ups suggests fixing my saved script {name}. {why}\nRead it with agent_read_saved_script, find why it fails or why I declined it, and offer the fixed one with mozaic_save_script under the same name, so I see what changes, line by line, on its save card and decide. Accepting this suggestion approves no change to the script. If it needs no fix, or should be removed instead, say so: you can't remove it, and I can on its page in Extensions. Change nothing else."
    )
}

fn row(trouble: &Trouble) -> UsageRow {
    UsageRow {
        id: row_id(UsageKind::Tool, Some(SAVED_SCRIPTS), &trouble.tool),
        kind: UsageKind::Tool,
        name: trouble.tool.clone(),
        unit: Some(SAVED_SCRIPTS.to_owned()),
        status: UsageStatus::Used,
        days: trouble.days,
        you: 0,
        claude: 0,
        last: None,
        since: None,
        kept: None,
    }
}

pub fn suggestions(troubles: &[Trouble], review: u32, known: &[Known]) -> Vec<Proposal> {
    troubles
        .iter()
        .filter(|trouble| trouble.extension.as_deref() == Some(SAVED_SCRIPTS))
        .filter(|trouble| !repeats(&title(&trouble.tool), known))
        .take(MOST_SUGGESTED)
        .enumerate()
        .map(|(at, trouble)| {
            let name = neutralize(&trouble.tool);
            let why = counted(trouble);
            Proposal {
                id: format!("r{review}-s{}", at + 1),
                review,
                title: title(&trouble.tool),
                change: Change::Task(Task {
                    fix: FixKind::Setting,
                    prompt: task_prompt(&name, &why),
                }),
                why,
                kind: ProposalKind::Task,
                scope: "Your agent".to_owned(),
                quotes: Vec::new(),
                days: trouble.days,
                target_hash: String::new(),
                size: None,
                budget: None,
                evidence: None,
                observations: None,
                row: None,
                usage: Some(row(trouble)),
                research: None,
                idea: None,
                tidy: None,
                revises: None,
                impact: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mozaic_tune::{Known, TuneUpState};

    fn trouble(tool: &str, saved: bool, failed: u32, declined: u32) -> Trouble {
        Trouble {
            tool: tool.to_owned(),
            extension: saved.then(|| SAVED_SCRIPTS.to_owned()),
            failed,
            declined,
            days: 3,
            causes: vec!["2 timed out".to_owned()],
        }
    }

    #[test]
    fn a_failing_saved_script_gets_a_card_that_approves_no_script_change() {
        let troubles = [trouble("cards", true, 4, 1), trouble("Bash", false, 9, 0)];
        let made = suggestions(&troubles, 2, &[]);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].id, "r2-s1");
        assert_eq!(
            made[0].title,
            "Fix the saved script cards, which often fails or is declined"
        );
        assert_eq!(
            made[0].usage.as_ref().map(|row| row.name.as_str()),
            Some("cards")
        );
        assert_eq!(made[0].days, 3);
        assert_eq!(
            made[0].why,
            "In the last 30 days it failed 4 times and was declined once, on 3 days. Failures showed: 2 timed out."
        );
        let Change::Task(task) = &made[0].change else {
            panic!("a task")
        };
        assert!(task.prompt.contains("mozaic_save_script"));
        assert!(task.prompt.contains("agent_read_saved_script"));
        assert!(task.prompt.contains("approves no change to the script"));
    }

    #[test]
    fn one_already_open_or_denied_is_not_suggested_again() {
        let troubles = [trouble("cards", true, 3, 0)];
        let known = Known {
            id: "r1-s1".to_owned(),
            title: title("cards"),
            text: String::new(),
            state: TuneUpState::Denied { value: None },
        };
        assert!(suggestions(&troubles, 2, &[known]).is_empty());
    }
}
