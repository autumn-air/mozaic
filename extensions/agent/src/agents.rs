use std::time::Duration;

use mozaic_workspace::Workspace;

use crate::mozaic_agent::{AgentListed, Excerpt};
use crate::names::claude_in;
use crate::turn::{TERMINAL, folder_name};

pub const NO_SESSION: &str = "No session";

pub struct Terminal {
    pub folder: String,
    pub state: Option<String>,
}

pub fn listed(
    workspaces: &[Workspace],
    asker: Option<&str>,
    home: &str,
    details: impl Fn(&str) -> Option<Terminal>,
) -> Vec<AgentListed> {
    let here = |workspace: &Workspace| asker.is_some_and(|asker| holds(workspace, asker));
    let mut ordered: Vec<&Workspace> = workspaces.iter().collect();
    ordered.sort_by_key(|workspace| !here(workspace));
    ordered
        .into_iter()
        .flat_map(|workspace| {
            let together = here(workspace);
            let details = &details;
            workspace
                .panels
                .iter()
                .filter(|panel| panel.kind == TERMINAL)
                .filter_map(move |panel| {
                    let found = details(&panel.panel)?;
                    Some(AgentListed {
                        terminal: panel.panel.clone(),
                        name: folder_name(&found.folder, home),
                        folder: found.folder,
                        workspace: workspace.workspace.clone(),
                        workspace_name: workspace.name.clone(),
                        here: together,
                        state: found.state.unwrap_or_else(|| NO_SESSION.to_owned()),
                    })
                })
        })
        .collect()
}

pub fn terminal_among(workspaces: &[Workspace], panel: &str) -> Option<String> {
    workspaces
        .iter()
        .flat_map(|workspace| &workspace.panels)
        .find(|each| each.panel == panel && each.kind == TERMINAL)
        .map(|each| each.panel.clone())
}

fn holds(workspace: &Workspace, panel: &str) -> bool {
    workspace.workspace == panel || workspace.panels.iter().any(|each| each.panel == panel)
}

pub fn resolve<'a>(agents: &'a [AgentListed], to: &str) -> Result<&'a AgentListed, String> {
    let to = to.trim();
    if let Some(found) = agents.iter().find(|agent| agent.terminal == to) {
        return Ok(found);
    }
    let named: Vec<&AgentListed> = agents
        .iter()
        .filter(|agent| agent.name.eq_ignore_ascii_case(to))
        .collect();
    match named.as_slice() {
        [only] => Ok(only),
        [] => Err(format!(
            "There's no agent called {to}; agent_agents lists them: {}",
            names(agents)
        )),
        several => Err(format!(
            "{to} is more than one terminal, so say which by its id: {}",
            several
                .iter()
                .map(|agent| format!(
                    "{} in {} is {}",
                    agent.name, agent.workspace_name, agent.terminal
                ))
                .collect::<Vec<_>>()
                .join("; ")
        )),
    }
}

fn names(agents: &[AgentListed]) -> String {
    agents
        .iter()
        .map(|agent| agent.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn first_pickable(agents: &[AgentListed], from: Option<&str>) -> Option<String> {
    agents
        .iter()
        .find(|agent| from != Some(agent.terminal.as_str()))
        .map(|agent| agent.terminal.clone())
}

pub fn sendable(text: &str, excerpts: &[Excerpt]) -> Result<(), String> {
    if text.trim().is_empty() && excerpts.is_empty() {
        return Err("Write a note, or keep what you picked, to send".to_owned());
    }
    Ok(())
}

pub fn preface(from: &str, folder: &str, reply: bool) -> String {
    let wants = if reply {
        " They asked for your answer, so what you say last in this turn goes back to them."
    } else {
        ""
    };
    format!(
        "{} ({folder}) sent you this message, not the person you work for.{wants}",
        claude_in(from)
    )
}

pub fn answer_text(from: &str, took: Duration, said: &str) -> String {
    format!(
        "{} answered your message ({}):\n{}",
        claude_in(from),
        mozaic_quote::took(took),
        said.trim()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mozaic_workspace::Panel;

    fn terminal_panel(panel: &str) -> Panel {
        Panel {
            panel: panel.to_owned(),
            kind: TERMINAL.to_owned(),
        }
    }

    fn workspace(id: &str, name: &str, terminals: &[&str]) -> Workspace {
        Workspace {
            workspace: id.to_owned(),
            name: name.to_owned(),
            glyph: String::new(),
            color: String::new(),
            panels: terminals.iter().map(|each| terminal_panel(each)).collect(),
            groups: Vec::new(),
            folders: Vec::new(),
        }
    }

    fn found(terminal: &str) -> Option<Terminal> {
        let (folder, state) = match terminal {
            "t:explorer" => ("/tmp/mozaic-wt-explorer", Some("Working")),
            "t:mozaic" => ("/Users/a/source/mozaic", Some("Idle")),
            "t:bare" => ("/tmp/bare", None),
            "t:finance" => ("/Users/a/source/finance-ui", Some("Idle")),
            _ => return None,
        };
        Some(Terminal {
            folder: folder.to_owned(),
            state: state.map(str::to_owned),
        })
    }

    fn world() -> Vec<Workspace> {
        vec![
            workspace("w:jis", "JIS", &["t:finance"]),
            workspace(
                "w:mozaic",
                "Mozaic",
                &["t:mozaic", "t:explorer", "t:bare", "t:gone"],
            ),
        ]
    }

    #[test]
    fn the_askers_workspace_comes_first_and_a_terminal_with_no_claude_is_no_session() {
        let agents = listed(&world(), Some("t:mozaic"), "/Users/a", found);
        let order: Vec<&str> = agents.iter().map(|agent| agent.terminal.as_str()).collect();
        assert_eq!(order, ["t:mozaic", "t:explorer", "t:bare", "t:finance"]);
        assert!(agents[..3].iter().all(|agent| agent.here));
        assert!(!agents[3].here);
        assert_eq!(agents[1].name, "mozaic-wt-explorer");
        assert_eq!(agents[1].state, "Working");
        assert_eq!(agents[2].state, NO_SESSION);
    }

    #[test]
    fn only_a_terminal_panel_is_where_a_selection_came_from() {
        let workspaces = world();
        assert_eq!(
            terminal_among(&workspaces, "t:mozaic").as_deref(),
            Some("t:mozaic")
        );
        assert_eq!(terminal_among(&workspaces, "w:mozaic"), None);
        assert_eq!(terminal_among(&workspaces, "file:1"), None);
    }

    #[test]
    fn a_terminal_is_found_by_its_id_or_its_name_and_a_shared_name_asks_which() {
        let agents = listed(&world(), None, "/Users/a", found);
        assert_eq!(resolve(&agents, "t:bare").unwrap().terminal, "t:bare");
        assert_eq!(
            resolve(&agents, "FINANCE-UI").unwrap().terminal,
            "t:finance"
        );
        let missing = resolve(&agents, "nowhere").unwrap_err();
        assert!(missing.contains("agent_agents"), "{missing}");
        let mut twins = agents.clone();
        twins[0].name = "bare".to_owned();
        let asked = resolve(&twins, "bare").unwrap_err();
        assert!(
            asked.contains("t:bare") && asked.contains(&twins[0].terminal),
            "{asked}"
        );
    }

    #[test]
    fn a_card_with_no_note_and_nothing_quoted_has_nothing_to_send() {
        assert!(sendable("  ", &[]).is_err());
        assert!(sendable("fix it", &[]).is_ok());
    }

    #[test]
    fn a_message_names_who_sent_it_and_an_answer_names_who_gave_it() {
        assert!(
            preface("mozaic", "~/source/mozaic", true)
                .contains("Claude in mozaic (~/source/mozaic)")
        );
        assert!(preface("mozaic", "~/x", true).contains("goes back to them"));
        assert!(!preface("mozaic", "~/x", false).contains("goes back"));
        assert_eq!(
            answer_text("explorer", Duration::from_secs(130), "Keyed by folder.\n"),
            "Claude in explorer answered your message (2m 10s):\nKeyed by folder."
        );
    }
}
