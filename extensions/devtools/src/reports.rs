use crate::mozaic_devtools::{DeployDropped, DeployFailed, DeployHeld, DeployLanded, MergedChange};

const USAGE: &str = "usage: mozaic deploy held --held <name>... --why <text> | landed [--landed <name>]... [--merged <commit> <title> <decision>]... | failed <problem> | dropped <reason> | asked | behind <what> | caught-up";

#[derive(Debug, PartialEq)]
pub enum Report {
    Held(DeployHeld),
    Landed(DeployLanded),
    Failed(DeployFailed),
    Dropped(DeployDropped),
    Asked,
    Behind(String),
    CaughtUp,
}

#[derive(Default)]
struct Flags {
    held: Vec<String>,
    landed: Vec<String>,
    merged: Vec<MergedChange>,
    why: String,
}

fn taken<'a>(
    words: &mut impl Iterator<Item = &'a String>,
    flag: &str,
    count: usize,
) -> Result<Vec<String>, String> {
    let taken: Vec<String> = words.take(count).cloned().collect();
    if taken.len() == count {
        Ok(taken)
    } else {
        Err(format!("{flag} needs {count} more words\n{USAGE}"))
    }
}

fn merged(words: Vec<String>) -> MergedChange {
    let [commit, title, decision]: [String; 3] = words.try_into().unwrap_or_default();
    MergedChange {
        commit,
        title,
        decision: Some(decision).filter(|decision| !decision.is_empty()),
    }
}

impl Flags {
    fn read(args: &[String]) -> Result<Self, String> {
        let mut flags = Self::default();
        let mut words = args.iter();
        while let Some(flag) = words.next() {
            match flag.as_str() {
                "--held" => flags.held.extend(taken(&mut words, flag, 1)?),
                "--landed" => flags.landed.extend(taken(&mut words, flag, 1)?),
                "--why" => flags.why = taken(&mut words, flag, 1)?.remove(0),
                "--merged" => flags.merged.push(merged(taken(&mut words, flag, 3)?)),
                other => return Err(format!("{other} isn't a flag of mozaic deploy\n{USAGE}")),
            }
        }
        Ok(flags)
    }
}

fn sentence(words: &[String], what: &str) -> Result<String, String> {
    if words.is_empty() {
        return Err(format!("{what} needs words saying what happened\n{USAGE}"));
    }
    Ok(words.join(" "))
}

pub fn parse(args: &[String]) -> Result<Report, String> {
    let Some((word, rest)) = args.split_first() else {
        return Err(USAGE.to_owned());
    };
    match word.as_str() {
        "held" => {
            let flags = Flags::read(rest)?;
            if flags.held.is_empty() {
                return Err(format!("held needs --held <name>\n{USAGE}"));
            }
            Ok(Report::Held(DeployHeld {
                held: flags.held,
                why: flags.why,
            }))
        }
        "landed" => {
            let flags = Flags::read(rest)?;
            Ok(Report::Landed(DeployLanded {
                landed: flags.landed,
                merged: flags.merged,
            }))
        }
        "failed" => Ok(Report::Failed(DeployFailed {
            problem: sentence(rest, "failed")?,
        })),
        "dropped" => Ok(Report::Dropped(DeployDropped {
            reason: sentence(rest, "dropped")?,
        })),
        "asked" if rest.is_empty() => Ok(Report::Asked),
        "behind" => Ok(Report::Behind(sentence(rest, "behind")?)),
        "caught-up" if rest.is_empty() => Ok(Report::CaughtUp),
        other => Err(format!("{other} isn't a mozaic deploy report\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split('|').map(str::to_owned).collect()
    }

    #[test]
    fn held_names_what_waits_and_why() {
        let report = parse(&words(
            "held|--held|extension agent|--held|the window|--why|w · a: running Bash",
        ))
        .unwrap();
        assert_eq!(
            report,
            Report::Held(DeployHeld {
                held: vec!["extension agent".to_owned(), "the window".to_owned()],
                why: "w · a: running Bash".to_owned(),
            })
        );
    }

    #[test]
    fn held_without_a_name_is_refused() {
        assert!(
            parse(&words("held|--why|x"))
                .unwrap_err()
                .starts_with("held needs --held <name>")
        );
    }

    #[test]
    fn landed_lists_what_was_installed_and_each_merge_with_its_decision_when_it_has_one() {
        let report = parse(&words(
            "landed|--landed|the window|--merged|abc1234|Fewer reloads|D332|--merged|def5678|A fix|",
        ))
        .unwrap();
        assert_eq!(
            report,
            Report::Landed(DeployLanded {
                landed: vec!["the window".to_owned()],
                merged: vec![
                    MergedChange {
                        commit: "abc1234".to_owned(),
                        title: "Fewer reloads".to_owned(),
                        decision: Some("D332".to_owned()),
                    },
                    MergedChange {
                        commit: "def5678".to_owned(),
                        title: "A fix".to_owned(),
                        decision: None,
                    },
                ],
            })
        );
    }

    #[test]
    fn a_landing_can_name_nothing_installed() {
        assert_eq!(
            parse(&words("landed")).unwrap(),
            Report::Landed(DeployLanded {
                landed: Vec::new(),
                merged: Vec::new(),
            })
        );
    }

    #[test]
    fn failed_and_dropped_take_the_words_that_follow() {
        assert_eq!(
            parse(&words("failed|window|build|failed")).unwrap(),
            Report::Failed(DeployFailed {
                problem: "window build failed".to_owned(),
            })
        );
        assert_eq!(
            parse(&words("dropped|watcher|stopped")).unwrap(),
            Report::Dropped(DeployDropped {
                reason: "watcher stopped".to_owned(),
            })
        );
        assert!(parse(&words("failed")).is_err());
    }

    #[test]
    fn behind_takes_the_words_that_follow_and_caught_up_takes_nothing() {
        assert_eq!(
            parse(&words("behind|GitHub|has|2|commits")).unwrap(),
            Report::Behind("GitHub has 2 commits".to_owned())
        );
        assert!(parse(&words("behind")).is_err());
        assert_eq!(parse(&words("caught-up")).unwrap(), Report::CaughtUp);
        assert!(parse(&words("caught-up|now")).is_err());
    }

    #[test]
    fn asked_takes_nothing_and_anything_else_is_refused_with_the_usage() {
        assert_eq!(parse(&words("asked")).unwrap(), Report::Asked);
        assert!(parse(&words("asked|now")).unwrap_err().contains("usage:"));
        assert!(parse(&[]).unwrap_err().starts_with("usage:"));
        assert!(
            parse(&words("held|--held"))
                .unwrap_err()
                .contains("needs 1 more")
        );
        assert!(
            parse(&words("landed|--merged|a|b"))
                .unwrap_err()
                .contains("needs 3 more")
        );
        assert!(
            parse(&words("landed|--bogus"))
                .unwrap_err()
                .contains("isn't a flag")
        );
    }
}
