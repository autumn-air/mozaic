use crate::mozaic_agent::{ActionLevel, AskWhy, AutoMode};

const WORST_FIRST: [(ActionLevel, AskWhy); 3] = [
    (ActionLevel::Destroys, AskWhy::Destroys),
    (ActionLevel::SendsOut, AskWhy::SendsOut),
    (ActionLevel::Unknown, AskWhy::Unknown),
];

pub fn why(mode: AutoMode, levels: &[ActionLevel], untrusted: bool) -> Option<AskWhy> {
    if levels.is_empty() {
        return None;
    }
    if mode == AutoMode::AlwaysAsk {
        return Some(AskWhy::AlwaysAsk);
    }
    let holds = |level: ActionLevel| levels.contains(&level);
    if let Some((_, said)) = WORST_FIRST.into_iter().find(|(level, _)| holds(*level)) {
        return Some(said);
    }
    let changes = levels.iter().any(|level| *level != ActionLevel::Safe);
    if untrusted && changes {
        return Some(AskWhy::ReadUntrusted);
    }
    (mode == AutoMode::Auto && holds(ActionLevel::WideChange)).then_some(AskWhy::WideChange)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [AutoMode; 3] = [AutoMode::AlwaysAsk, AutoMode::Auto, AutoMode::NeverAsk];

    fn asked(levels: &[ActionLevel], untrusted: bool) -> [Option<AskWhy>; 3] {
        MODES.map(|mode| why(mode, levels, untrusted))
    }

    const ALWAYS: Option<AskWhy> = Some(AskWhy::AlwaysAsk);

    #[test]
    fn what_only_reads_runs_unless_you_always_ask() {
        for untrusted in [false, true] {
            assert_eq!(asked(&[ActionLevel::Safe], untrusted), [ALWAYS, None, None]);
        }
    }

    #[test]
    fn a_small_change_runs_until_something_untrusted_was_read() {
        assert_eq!(asked(&[ActionLevel::Changes], false), [ALWAYS, None, None]);
        let read = Some(AskWhy::ReadUntrusted);
        assert_eq!(asked(&[ActionLevel::Changes], true), [ALWAYS, read, read]);
    }

    #[test]
    fn auto_asks_before_a_wide_change_and_never_ask_runs_it() {
        let wide = Some(AskWhy::WideChange);
        assert_eq!(
            asked(&[ActionLevel::WideChange], false),
            [ALWAYS, wide, None]
        );
        let read = Some(AskWhy::ReadUntrusted);
        assert_eq!(
            asked(&[ActionLevel::WideChange], true),
            [ALWAYS, read, read]
        );
    }

    #[test]
    fn sending_out_destroying_and_not_knowing_ask_under_every_setting() {
        for (level, said) in [
            (ActionLevel::SendsOut, AskWhy::SendsOut),
            (ActionLevel::Destroys, AskWhy::Destroys),
            (ActionLevel::Unknown, AskWhy::Unknown),
        ] {
            for untrusted in [false, true] {
                for mode in MODES {
                    let answered = why(mode, &[ActionLevel::Safe, level], untrusted);
                    let expected = if mode == AutoMode::AlwaysAsk {
                        AskWhy::AlwaysAsk
                    } else {
                        said
                    };
                    assert_eq!(answered, Some(expected), "{mode:?} {level:?}");
                }
            }
        }
    }

    #[test]
    fn a_list_asks_for_the_worst_thing_in_it() {
        let levels = [
            ActionLevel::Changes,
            ActionLevel::SendsOut,
            ActionLevel::Destroys,
        ];
        assert_eq!(
            why(AutoMode::NeverAsk, &levels, false),
            Some(AskWhy::Destroys)
        );
        assert_eq!(why(AutoMode::Auto, &[], true), None);
    }
}
