use mozaic_ui::{Banner, Block, Tone};

use crate::mozaic_sketch::Problem;

const PROBLEMS_SHOWN: usize = 12;

fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("This sketch has {one}")
    } else {
        format!("This sketch has {count} {many}")
    }
}

fn listed(problems: &[Problem]) -> String {
    let mut lines: Vec<String> = problems
        .iter()
        .take(PROBLEMS_SHOWN)
        .map(|problem| format!("{}: {}", problem.at, problem.message))
        .collect();
    if problems.len() > PROBLEMS_SHOWN {
        lines.push(format!("and {} more", problems.len() - PROBLEMS_SHOWN));
    }
    lines.join("\n")
}

pub fn banner(problems: &[Problem]) -> Block {
    Block::Banner(Banner {
        tone: Tone::Warn,
        title: counted(problems.len(), "a problem", "problems"),
        detail: Some("It draws again once the file is fixed.".to_owned()),
        output: Some(listed(problems)),
        primary: None,
        actions: Vec::new(),
    })
}

#[cfg(feature = "folds")]
pub fn design_banner(notes: &[Problem]) -> Block {
    Block::Banner(Banner {
        tone: Tone::Info,
        title: counted(notes.len(), "a design note", "design notes"),
        detail: Some("It draws anyway, and the agent that shows it is told the same.".to_owned()),
        output: Some(listed(notes)),
        primary: None,
        actions: Vec::new(),
    })
}
