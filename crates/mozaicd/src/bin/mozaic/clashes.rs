use std::collections::{BTreeMap, BTreeSet, HashMap};

use mozaic_window::OfferedTool;

#[derive(Debug, PartialEq, Eq)]
pub struct Clash {
    pub answers: String,
    pub hidden: String,
    pub tools: Vec<String>,
}

pub fn clashes(offered: &[OfferedTool]) -> Vec<Clash> {
    let mut first: HashMap<(&str, bool), &str> = HashMap::new();
    let mut shared: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for tool in offered {
        let package = package_of(tool);
        let answers = *first.entry((&tool.name, tool.reads)).or_insert(package);
        if answers != package {
            shared
                .entry((answers, package))
                .or_default()
                .insert(&tool.name);
        }
    }
    shared
        .into_iter()
        .map(|((answers, hidden), tools)| Clash {
            answers: answers.to_owned(),
            hidden: hidden.to_owned(),
            tools: tools.into_iter().map(str::to_owned).collect(),
        })
        .collect()
}

pub fn package_of(tool: &OfferedTool) -> &str {
    tool.typ
        .split_once('/')
        .map_or(&tool.typ, |(package, _)| package)
}

pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [one, other] => format!("{one} and {other}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

impl Clash {
    pub fn said(&self) -> String {
        let Self {
            answers,
            hidden,
            tools,
        } = self;
        format!(
            "{answers} and {hidden} both offer {}: your agent gets {answers}'s",
            listed(tools)
        )
    }

    pub fn detail(&self) -> String {
        let Self {
            answers,
            hidden,
            tools,
        } = self;
        format!(
            "Your agent gets {answers}'s {}, not {hidden}'s. Remove or rename one of the two.",
            listed(tools)
        )
    }
}

#[cfg(test)]
mod tests {
    use mozaic_window::ToolKind;

    use super::*;

    fn tool(name: &str, typ: &str, reads: bool) -> OfferedTool {
        OfferedTool {
            name: name.into(),
            typ: typ.into(),
            kind: ToolKind::Query,
            description: String::new(),
            schema: "{}".into(),
            reads,
            strm: None,
            answers: None,
        }
    }

    #[test]
    fn two_extensions_offering_one_name_are_named_with_the_first_as_the_one_that_answers() {
        let found = clashes(&[
            tool("git_current_repo", "me:git/current-repo", true),
            tool("git_log", "me:git/log", true),
            tool("git_current_repo", "mozaic:git/current-repo", true),
            tool("git_branches", "me:git/branches", true),
            tool("git_branches", "mozaic:git/branches", true),
        ]);
        assert_eq!(
            found,
            [Clash {
                answers: "me:git".into(),
                hidden: "mozaic:git".into(),
                tools: vec!["git_branches".into(), "git_current_repo".into()],
            }]
        );
        assert_eq!(
            found[0].said(),
            "me:git and mozaic:git both offer git_branches and git_current_repo: your agent gets me:git's"
        );
        assert_eq!(
            found[0].detail(),
            "Your agent gets me:git's git_branches and git_current_repo, not mozaic:git's. Remove or rename one of the two."
        );
    }

    #[test]
    fn three_tools_are_listed_with_commas() {
        let clash = Clash {
            answers: "a:x".into(),
            hidden: "b:x".into(),
            tools: vec!["x_a".into(), "x_b".into(), "x_c".into()],
        };
        assert!(
            clash.said().contains(" offer x_a, x_b, and x_c: "),
            "{}",
            clash.said()
        );
    }

    #[test]
    fn a_name_used_once_twice_by_one_extension_or_once_to_read_and_once_to_act_is_no_clash() {
        assert!(
            clashes(&[
                tool("git_log", "me:git/log", true),
                tool("git_log", "me:git/log", true),
                tool("git_switch", "me:git/switch", true),
                tool("git_switch", "mozaic:git/switch", false),
            ])
            .is_empty()
        );
    }
}
