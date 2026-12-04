use mozaic_ui::{Banner, Block, Tone};

use crate::mozaic_sketch::Problem;

const PROBLEMS_SHOWN: usize = 12;

pub fn banner(problems: &[Problem]) -> Block {
    let count = problems.len();
    let title = if count == 1 {
        "This sketch has a problem".to_owned()
    } else {
        format!("This sketch has {count} problems")
    };
    let mut lines: Vec<String> = problems
        .iter()
        .take(PROBLEMS_SHOWN)
        .map(|problem| format!("{}: {}", problem.at, problem.message))
        .collect();
    if count > PROBLEMS_SHOWN {
        lines.push(format!("and {} more", count - PROBLEMS_SHOWN));
    }
    Block::Banner(Banner {
        tone: Tone::Warn,
        title,
        detail: Some("It draws again once the file is fixed.".to_owned()),
        output: Some(lines.join("\n")),
        primary: None,
        actions: Vec::new(),
    })
}
