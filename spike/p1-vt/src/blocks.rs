use crate::osc::Signal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub line: i64,
    pub column: usize,
    pub signal: Signal,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Block {
    pub prompt_line: i64,
    pub input_line: Option<i64>,
    pub command: Option<String>,
    pub cwd: Option<String>,
    pub output_start: Option<i64>,
    pub output_end: Option<i64>,
    pub exit: Option<i32>,
}

impl Block {
    pub fn finished(&self) -> bool {
        self.output_end.is_some()
    }

    pub fn output_lines(&self) -> std::ops::Range<i64> {
        match (self.output_start, self.output_end) {
            (Some(start), Some(end)) => start..end,
            _ => 0..0,
        }
    }
}

pub fn assemble(marks: &[Mark]) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut cwd = None;
    let mut pending: Option<Block> = None;
    for mark in marks {
        match &mark.signal {
            Signal::Cwd(path) => cwd = Some(path.clone()),
            Signal::PromptStart => {
                pending = Some(Block { prompt_line: mark.line, cwd: cwd.clone(), ..Block::default() });
            }
            Signal::InputStart => {
                if let Some(block) = pending.as_mut() {
                    block.input_line = Some(mark.line);
                }
            }
            Signal::CommandLine(text) => {
                if let Some(block) = pending.as_mut() {
                    block.command = Some(text.clone());
                }
            }
            Signal::OutputStart => {
                if let Some(block) = pending.as_mut() {
                    block.output_start = Some(mark.line);
                }
            }
            Signal::AgentPrompt { .. } | Signal::AgentAboutNextCommand(_) | Signal::OpenDoc(_) | Signal::Clear => {}
            Signal::CommandFinished { exit } => {
                if let Some(mut block) = pending.take().filter(|b| b.output_start.is_some()) {
                    block.exit = *exit;
                    block.output_end = Some(if mark.column == 0 { mark.line } else { mark.line + 1 });
                    blocks.push(block);
                }
            }
        }
    }
    blocks.extend(pending.filter(|b| b.output_start.is_some()));
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: i64, column: usize, signal: Signal) -> Mark {
        Mark { line, column, signal }
    }

    #[test]
    fn one_command_becomes_one_finished_block() {
        let blocks = assemble(&[
            at(0, 0, Signal::Cwd("/tmp".into())),
            at(0, 0, Signal::PromptStart),
            at(0, 7, Signal::InputStart),
            at(1, 0, Signal::CommandLine("echo hi".into())),
            at(1, 0, Signal::OutputStart),
            at(2, 0, Signal::CommandFinished { exit: Some(0) }),
            at(2, 0, Signal::PromptStart),
        ]);
        assert_eq!(
            blocks,
            vec![Block {
                prompt_line: 0,
                input_line: Some(0),
                command: Some("echo hi".into()),
                cwd: Some("/tmp".into()),
                output_start: Some(1),
                output_end: Some(2),
                exit: Some(0),
            }]
        );
    }

    #[test]
    fn output_without_a_trailing_newline_still_includes_its_last_line() {
        let blocks = assemble(&[
            at(0, 0, Signal::PromptStart),
            at(1, 0, Signal::OutputStart),
            at(1, 3, Signal::CommandFinished { exit: Some(0) }),
        ]);
        assert_eq!(blocks[0].output_lines(), 1..2);
    }

    #[test]
    fn empty_prompts_never_become_blocks() {
        let blocks = assemble(&[
            at(0, 0, Signal::PromptStart),
            at(0, 7, Signal::InputStart),
            at(1, 0, Signal::PromptStart),
            at(1, 7, Signal::InputStart),
        ]);
        assert!(blocks.is_empty());
    }

    #[test]
    fn a_running_command_is_an_unfinished_block() {
        let blocks = assemble(&[at(0, 0, Signal::PromptStart), at(1, 0, Signal::OutputStart)]);
        assert_eq!(blocks.len(), 1);
        assert!(!blocks[0].finished());
    }
}
