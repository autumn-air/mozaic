pub const READS: &str = "mozaic";
pub const ACTS: &str = "mozaic-act";
const INSTRUCTIONS: &str = "You are running inside Mozaic, a terminal app. These tools see its workspaces, panels, and terminals, and the extensions Mozaic is built from. When the person mentions something they ran, read it with terminal_command_output instead of asking them to paste it. When they ask what Mozaic or one of its extensions does, look it up with these tools rather than answering from memory: a name like git or terminal may mean Mozaic's extension rather than the program. Before you build or change an extension, read catalog_guide.";
const NAMING: &str = "When you open a panel with one of these tools, rename it with workspace_rename_panel to a short title that says what it shows for the task at hand. For a file, start with the file's name, as in `auth.ts · Token refresh`.";
const QUEUEING: &str = "When the person asks you to build, fix, or change something, rather than another agent handing you a task, add it with queue_add, quoting their words in `said` and saying plainly what it is in `summary`, and end your answer with one line, `Added to the queue: <title> · <column>`, naming the column as the board does, such as Idea or Up next.";
const RENAME: &str = "workspace_rename_panel";
const ADD: &str = "queue_add";
pub const QUEUE: &str = "queue";
const ADD_TO_QUEUE: &str = "add";

#[derive(Clone, Copy, Default)]
pub struct Habits {
    pub naming: bool,
    pub queueing: bool,
}

impl Habits {
    fn told(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        [
            (self.naming, NAMING, RENAME),
            (self.queueing, QUEUEING, ADD),
        ]
        .into_iter()
        .filter_map(|(on, sentence, tool)| on.then_some((sentence, tool)))
    }
}

pub fn instructions(habits: Habits) -> String {
    std::iter::once(INSTRUCTIONS)
        .chain(habits.told().map(|(sentence, _)| sentence))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn takes_asks(queue_tools: &[String]) -> bool {
    queue_tools.iter().any(|tool| tool == ADD_TO_QUEUE)
}

pub fn quiet_tools(reads: bool, habits: Habits) -> Vec<String> {
    let reads = reads.then(|| format!("mcp__{READS}"));
    let acts = habits
        .told()
        .map(|(_, tool)| format!("mcp__{ACTS}__{tool}"));
    reads.into_iter().chain(acts).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: Habits = Habits {
        naming: true,
        queueing: false,
    };
    const QUEUES: Habits = Habits {
        naming: false,
        queueing: true,
    };
    const BOTH: Habits = Habits {
        naming: true,
        queueing: true,
    };

    #[test]
    fn naming_opened_panels_adds_one_instruction() {
        assert_eq!(instructions(Habits::default()), INSTRUCTIONS);
        assert_eq!(instructions(NAMES), format!("{INSTRUCTIONS} {NAMING}"));
    }

    #[test]
    fn building_or_changing_an_extension_starts_with_the_guide() {
        for habits in [Habits::default(), NAMES, QUEUES, BOTH] {
            assert!(
                instructions(habits)
                    .contains("Before you build or change an extension, read catalog_guide.")
            );
        }
    }

    #[test]
    fn a_file_panel_is_named_with_its_file_first() {
        assert!(
            instructions(NAMES).contains(
                "For a file, start with the file's name, as in `auth.ts · Token refresh`."
            )
        );
    }

    #[test]
    fn naming_opened_panels_lets_claude_rename_without_asking() {
        assert_eq!(quiet_tools(false, Habits::default()), Vec::<String>::new());
        assert_eq!(quiet_tools(true, Habits::default()), ["mcp__mozaic"]);
        assert_eq!(
            quiet_tools(false, NAMES),
            ["mcp__mozaic-act__workspace_rename_panel"]
        );
        assert_eq!(
            quiet_tools(true, NAMES),
            ["mcp__mozaic", "mcp__mozaic-act__workspace_rename_panel"]
        );
    }

    #[test]
    fn adding_asks_to_the_queue_adds_one_instruction_after_naming() {
        assert_eq!(instructions(QUEUES), format!("{INSTRUCTIONS} {QUEUEING}"));
        assert_eq!(
            instructions(BOTH),
            format!("{INSTRUCTIONS} {NAMING} {QUEUEING}")
        );
    }

    #[test]
    fn an_ask_goes_on_the_queue_in_her_words_and_the_answer_ends_saying_where() {
        let told = instructions(QUEUES);
        for part in [
            "When the person asks you to build, fix, or change something",
            "rather than another agent handing you a task",
            "add it with queue_add",
            "quoting their words in `said`",
            "saying plainly what it is in `summary`",
            "end your answer with one line, `Added to the queue: <title> · <column>`",
            "naming the column as the board does, such as Idea or Up next.",
        ] {
            assert!(told.contains(part), "{part:?} is missing from {told:?}");
        }
    }

    #[test]
    fn asks_go_on_the_queue_only_while_an_extension_named_queue_offers_add_as_a_tool() {
        assert_eq!(format!("{QUEUE}_{ADD_TO_QUEUE}"), ADD);
        assert!(takes_asks(&["list-items".to_owned(), "add".to_owned()]));
        assert!(!takes_asks(&["list-items".to_owned()]));
        assert!(!takes_asks(&[]));
    }

    #[test]
    fn adding_asks_to_the_queue_lets_claude_add_without_asking() {
        assert_eq!(quiet_tools(false, QUEUES), ["mcp__mozaic-act__queue_add"]);
        assert_eq!(
            quiet_tools(true, BOTH),
            [
                "mcp__mozaic",
                "mcp__mozaic-act__workspace_rename_panel",
                "mcp__mozaic-act__queue_add"
            ]
        );
    }
}
