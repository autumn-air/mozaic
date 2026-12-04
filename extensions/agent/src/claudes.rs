use mozaic_ui::Printed;

use crate::mozaic_agent::MidWork;

pub enum Standing {
    Holding(MidWork),
    Unreadable(String),
}

pub struct Holding {
    pub place: String,
    pub standing: Standing,
}

fn counted(subagents: u32) -> String {
    match subagents {
        1 => "1 subagent working".to_owned(),
        count => format!("{count} subagents working"),
    }
}

fn reasons(work: &MidWork) -> Vec<String> {
    let tool = work.tool.iter().map(|tool| format!("running {tool}"));
    let subagents = (work.subagents > 0).then(|| counted(work.subagents));
    let asking = work
        .asking
        .iter()
        .map(|asking| format!("waiting on you: {asking}"));
    let carrying_on = work
        .carrying_on
        .then(|| "about to carry on a turn a restart cut off".to_owned());
    tool.chain(subagents)
        .chain(asking)
        .chain(carrying_on)
        .collect()
}

fn said(held: &Holding) -> String {
    match &held.standing {
        Standing::Holding(work) => format!("{}: {}\n", held.place, reasons(work).join("; ")),
        Standing::Unreadable(error) => format!("{}: couldn't tell ({error})\n", held.place),
    }
}

fn code(holding: &[Holding]) -> u8 {
    if holding
        .iter()
        .any(|held| matches!(held.standing, Standing::Unreadable(_)))
    {
        2
    } else {
        u8::from(!holding.is_empty())
    }
}

pub fn printed(holding: &[Holding]) -> Printed {
    Printed {
        text: holding.iter().map(said).collect(),
        code: code(holding),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(
        tool: Option<&str>,
        subagents: u32,
        asking: Option<&str>,
        carrying_on: bool,
    ) -> MidWork {
        MidWork {
            tool: tool.map(str::to_owned),
            subagents,
            asking: asking.map(str::to_owned),
            carrying_on,
        }
    }

    fn held(place: &str, work: MidWork) -> Holding {
        Holding {
            place: place.to_owned(),
            standing: Standing::Holding(work),
        }
    }

    fn unreadable(place: &str, error: &str) -> Holding {
        Holding {
            place: place.to_owned(),
            standing: Standing::Unreadable(error.to_owned()),
        }
    }

    #[test]
    fn nothing_held_prints_nothing_and_exits_with_zero() {
        let printed = printed(&[]);
        assert_eq!((printed.text.as_str(), printed.code), ("", 0));
    }

    #[test]
    fn each_terminal_held_is_a_line_saying_why_and_the_exit_code_is_one() {
        let printed = printed(&[
            held(
                "Build · mozaic",
                work(Some("Run the tests"), 2, None, false),
            ),
            held("Docs · notes", work(None, 1, Some("Which one?"), false)),
            held("Home · ~", work(None, 0, None, true)),
        ]);
        assert_eq!(
            printed.text,
            "Build · mozaic: running Run the tests; 2 subagents working\n\
             Docs · notes: 1 subagent working; waiting on you: Which one?\n\
             Home · ~: about to carry on a turn a restart cut off\n"
        );
        assert_eq!(printed.code, 1);
    }

    #[test]
    fn a_terminal_that_could_not_be_read_is_named_and_exits_with_two_even_beside_busy_ones() {
        let alone = printed(&[unreadable("Build · mozaic", "fold unavailable")]);
        assert_eq!(
            (alone.text.as_str(), alone.code),
            ("Build · mozaic: couldn't tell (fold unavailable)\n", 2)
        );
        let beside = printed(&[
            held("Docs · notes", work(None, 1, None, false)),
            unreadable("Build · mozaic", "fold unavailable"),
        ]);
        assert_eq!(
            beside.text,
            "Docs · notes: 1 subagent working\n\
             Build · mozaic: couldn't tell (fold unavailable)\n"
        );
        assert_eq!(beside.code, 2);
    }
}
