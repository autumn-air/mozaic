use std::path::Path;

pub const READS: &str = "mozaic";
pub const ACTS: &str = "mozaic-act";
const INSTRUCTIONS: &str = "You are running inside Mozaic, a terminal app. These tools see its workspaces, panels, and terminals, and the extensions Mozaic is built from. When the person mentions something they ran, read it with terminal_command_output instead of asking them to paste it. When they ask what Mozaic or one of its extensions does, look it up with these tools rather than answering from memory: a name like git or terminal may mean Mozaic's extension rather than the program. Before you build or change an extension, read catalog_guide.";
const ASKING: &str = "While helpers run, ask the person a question with agent_ask_later instead of AskUserQuestion: it returns at once, so you can carry on or end your turn, and their answer arrives later as a message beginning `My answer to`. When you have several related questions, ask them together with agent_ask_later_all, up to four in one call, rather than one agent_ask_later call each: they show as one card and the answers arrive as one message beginning `My answers to`. Questions you ask one after another while the first is still waiting join its card by themselves, up to four.";
const NAMING: &str = "When you open a panel with one of these tools, rename it with workspace_rename_panel to a short title that says what it shows for the task at hand. For a file, start with the file's name, as in `auth.ts · Token refresh`.";
const QUEUEING: &str = "When the person asks you to build, fix, or change something, rather than another agent handing you a task, add it with queue_add, quoting their words in `said` and saying plainly what it is in `summary`, and end your answer with one line, `Added to the queue: <title> · <column>`, naming the column as the board does, such as Idea or Up next.";
const ASKS: [&str; 3] = [
    "agent_ask_later",
    "agent_ask_later_all",
    "mozaic_save_script",
];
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
    [INSTRUCTIONS, ASKING]
        .into_iter()
        .chain(habits.told().map(|(sentence, _)| sentence))
        .collect::<Vec<_>>()
        .join(" ")
}

pub struct Daemon {
    pub bin: String,
    pub socket: String,
    pub config: String,
    pub cache: String,
}

fn data_folder(socket: &str) -> String {
    Path::new(socket)
        .parent()
        .map(|folder| folder.display().to_string())
        .unwrap_or_default()
}

impl Daemon {
    fn folders(&self) -> [(&'static str, String); 3] {
        [
            ("MOZAIC_DATA_DIR", data_folder(&self.socket)),
            ("MOZAIC_CONFIG_DIR", self.config.clone()),
            ("MOZAIC_CACHE_DIR", self.cache.clone()),
        ]
    }
}

pub fn agent_env(at: Option<&Daemon>, own: Vec<(String, String)>) -> Vec<(String, String)> {
    let mozaics = at.into_iter().flat_map(|at| {
        [("MOZAIC_BIN", at.bin.clone())]
            .into_iter()
            .chain(at.folders())
    });
    let mut env: Vec<(String, String)> = mozaics
        .filter(|(name, _)| own.iter().all(|(given, _)| given != name))
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    env.extend(own);
    env
}

pub fn server_env(at: &Daemon, stream: &str, habits: Habits) -> Vec<(&'static str, String)> {
    let mut env = vec![("MOZAIC_SOCKET", at.socket.clone())];
    env.extend(at.folders());
    env.extend([
        ("MOZAIC_TERMINAL", stream.to_owned()),
        ("MOZAIC_ASKS_BEFORE_SENDING", "1".to_owned()),
        ("MOZAIC_MCP_INSTRUCTIONS", instructions(habits)),
    ]);
    env
}

pub fn takes_asks(queue_tools: &[String]) -> bool {
    queue_tools.iter().any(|tool| tool == ADD_TO_QUEUE)
}

pub fn quiet_tools(reads: bool, habits: Habits) -> Vec<String> {
    let reads = reads.then(|| format!("mcp__{READS}"));
    let acts = ASKS
        .into_iter()
        .chain(habits.told().map(|(_, tool)| tool))
        .map(|tool| format!("mcp__{ACTS}__{tool}"));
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

    fn standing() -> String {
        format!("{INSTRUCTIONS} {ASKING}")
    }

    #[test]
    fn naming_opened_panels_adds_one_instruction() {
        assert_eq!(instructions(Habits::default()), standing());
        assert_eq!(instructions(NAMES), format!("{} {NAMING}", standing()));
    }

    fn dev() -> Daemon {
        Daemon {
            bin: "/mozaic/target/debug".to_owned(),
            socket: "/Me/Mozaic Dev/mozaicd.sock".to_owned(),
            config: "/me/mozaic-dev".to_owned(),
            cache: "/Caches/Mozaic Dev".to_owned(),
        }
    }

    fn variable(name: &str, value: &str) -> (String, String) {
        (name.to_owned(), value.to_owned())
    }

    #[test]
    fn your_agent_is_told_its_mozaics_folders_and_commands_but_not_its_socket() {
        let own = vec![variable("CLAUDE_CODE_EXECUTABLE", "/bin/claude")];
        let env = agent_env(Some(&dev()), own.clone());
        assert_eq!(
            env,
            [
                variable("MOZAIC_BIN", "/mozaic/target/debug"),
                variable("MOZAIC_DATA_DIR", "/Me/Mozaic Dev"),
                variable("MOZAIC_CONFIG_DIR", "/me/mozaic-dev"),
                variable("MOZAIC_CACHE_DIR", "/Caches/Mozaic Dev"),
                variable("CLAUDE_CODE_EXECUTABLE", "/bin/claude"),
            ]
        );
        assert_eq!(agent_env(None, own.clone()), own);
    }

    #[test]
    fn the_providers_own_variables_win_over_mozaics() {
        let own = vec![
            variable("MOZAIC_CONFIG_DIR", "/provider/config"),
            variable("MOZAIC_BIN", "/provider/bin"),
        ];
        assert_eq!(
            agent_env(Some(&dev()), own),
            [
                variable("MOZAIC_DATA_DIR", "/Me/Mozaic Dev"),
                variable("MOZAIC_CACHE_DIR", "/Caches/Mozaic Dev"),
                variable("MOZAIC_CONFIG_DIR", "/provider/config"),
                variable("MOZAIC_BIN", "/provider/bin"),
            ]
        );
    }

    #[test]
    fn mozaics_servers_are_told_every_folder_of_the_daemon_they_ask() {
        assert_eq!(
            server_env(&dev(), "agent:1", NAMES),
            [
                ("MOZAIC_SOCKET", "/Me/Mozaic Dev/mozaicd.sock".to_owned()),
                ("MOZAIC_DATA_DIR", "/Me/Mozaic Dev".to_owned()),
                ("MOZAIC_CONFIG_DIR", "/me/mozaic-dev".to_owned()),
                ("MOZAIC_CACHE_DIR", "/Caches/Mozaic Dev".to_owned()),
                ("MOZAIC_TERMINAL", "agent:1".to_owned()),
                ("MOZAIC_ASKS_BEFORE_SENDING", "1".to_owned()),
                ("MOZAIC_MCP_INSTRUCTIONS", instructions(NAMES)),
            ]
        );
    }

    #[test]
    fn claude_is_told_to_ask_with_agent_ask_later_while_helpers_run() {
        let told = instructions(Habits::default());
        for part in [
            "While helpers run, ask the person a question with agent_ask_later instead of AskUserQuestion",
            "it returns at once",
            "their answer arrives later as a message beginning `My answer to`",
            "ask them together with agent_ask_later_all",
            "the answers arrive as one message beginning `My answers to`",
            "join its card by themselves, up to four",
        ] {
            assert!(told.contains(part), "{part:?} is missing from {told:?}");
        }
    }

    #[test]
    fn what_only_asks_you_needs_no_approval_so_the_card_reaches_you_at_once() {
        assert_eq!(
            quiet_tools(false, Habits::default()),
            [
                "mcp__mozaic-act__agent_ask_later",
                "mcp__mozaic-act__agent_ask_later_all",
                "mcp__mozaic-act__mozaic_save_script"
            ]
        );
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
        assert_eq!(
            quiet_tools(true, Habits::default()),
            [
                "mcp__mozaic",
                "mcp__mozaic-act__agent_ask_later",
                "mcp__mozaic-act__agent_ask_later_all",
                "mcp__mozaic-act__mozaic_save_script"
            ]
        );
        assert_eq!(
            quiet_tools(false, NAMES),
            [
                "mcp__mozaic-act__agent_ask_later",
                "mcp__mozaic-act__agent_ask_later_all",
                "mcp__mozaic-act__mozaic_save_script",
                "mcp__mozaic-act__workspace_rename_panel"
            ]
        );
        assert_eq!(
            quiet_tools(true, NAMES),
            [
                "mcp__mozaic",
                "mcp__mozaic-act__agent_ask_later",
                "mcp__mozaic-act__agent_ask_later_all",
                "mcp__mozaic-act__mozaic_save_script",
                "mcp__mozaic-act__workspace_rename_panel"
            ]
        );
    }

    #[test]
    fn adding_asks_to_the_queue_adds_one_instruction_after_naming() {
        assert_eq!(instructions(QUEUES), format!("{} {QUEUEING}", standing()));
        assert_eq!(
            instructions(BOTH),
            format!("{} {NAMING} {QUEUEING}", standing())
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
        assert_eq!(
            quiet_tools(false, QUEUES),
            [
                "mcp__mozaic-act__agent_ask_later",
                "mcp__mozaic-act__agent_ask_later_all",
                "mcp__mozaic-act__mozaic_save_script",
                "mcp__mozaic-act__queue_add"
            ]
        );
        assert_eq!(
            quiet_tools(true, BOTH),
            [
                "mcp__mozaic",
                "mcp__mozaic-act__agent_ask_later",
                "mcp__mozaic-act__agent_ask_later_all",
                "mcp__mozaic-act__mozaic_save_script",
                "mcp__mozaic-act__workspace_rename_panel",
                "mcp__mozaic-act__queue_add"
            ]
        );
    }
}
