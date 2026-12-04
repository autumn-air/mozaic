use mozaic_log::Reader;
use mozaic_pty::{
    Cleared, CommandFinished, CommandStarted, FolderChanged, ListeningStarted, ListeningStopped,
    ShellEnded, ShellStarted,
};
use mozaic_wit_json::Fact;
use serde::de::DeserializeOwned;

use crate::ports::Listening;

const PAGE: usize = 1000;

#[derive(Debug, Default, PartialEq)]
pub struct Remembered {
    pub started: bool,
    pub cwd: Option<String>,
    pub running: bool,
    pub ports: Vec<Listening>,
}

fn read<F: DeserializeOwned>(payload: &str) -> Option<F> {
    serde_json::from_str(payload).ok()
}

impl Remembered {
    #[expect(
        clippy::disallowed_methods,
        reason = "the daemon reads back its own mozaic:pty facts, written at its version and never upcast"
    )]
    pub fn read(reader: &Reader, stream: &str) -> anyhow::Result<Self> {
        let types: Vec<String> = [
            ShellStarted::TYPE,
            Cleared::TYPE,
            FolderChanged::TYPE,
            CommandStarted::TYPE,
            CommandFinished::TYPE,
            ShellEnded::TYPE,
            ListeningStarted::TYPE,
            ListeningStopped::TYPE,
        ]
        .map(str::to_owned)
        .to_vec();
        let mut remembered = Remembered::default();
        let mut seq = 0;
        loop {
            let rows = reader.after_types(stream, seq, &types, PAGE)?;
            let Some(last) = rows.last().map(|row| row.seq) else {
                break;
            };
            for row in &rows {
                remembered.heard(&row.type_name, &row.payload);
            }
            seq = last;
        }
        Ok(remembered)
    }

    fn heard(&mut self, type_name: &str, payload: &str) {
        if type_name == ShellStarted::TYPE {
            if let Some(started) = read::<ShellStarted>(payload) {
                *self = Remembered {
                    started: true,
                    cwd: Some(started.cwd),
                    ..Remembered::default()
                };
            }
        } else if type_name == Cleared::TYPE {
            if let Some(cleared) = read::<Cleared>(payload) {
                self.cwd = Some(cleared.cwd);
                self.running = false;
            }
        } else if type_name == FolderChanged::TYPE {
            if let Some(changed) = read::<FolderChanged>(payload) {
                self.cwd = Some(changed.cwd);
            }
        } else if type_name == CommandStarted::TYPE {
            if let Some(command) = read::<CommandStarted>(payload) {
                self.cwd = Some(command.cwd);
                self.running = true;
            }
        } else if type_name == CommandFinished::TYPE {
            self.running = false;
        } else if type_name == ShellEnded::TYPE {
            self.running = false;
            self.ports.clear();
        } else if type_name == ListeningStarted::TYPE {
            if let Some(started) = read::<ListeningStarted>(payload) {
                self.ports
                    .retain(|port| (port.pid, port.port) != (started.pid, started.port));
                self.ports.push(Listening {
                    pid: started.pid,
                    port: started.port,
                    process: started.process,
                });
            }
        } else if type_name == ListeningStopped::TYPE
            && let Some(stopped) = read::<ListeningStopped>(payload)
        {
            self.ports
                .retain(|port| (port.pid, port.port) != (stopped.pid, stopped.port));
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn heard(facts: &[(&str, serde_json::Value)]) -> Remembered {
        let mut remembered = Remembered::default();
        for (type_name, payload) in facts {
            remembered.heard(type_name, &payload.to_string());
        }
        remembered
    }

    #[test]
    fn a_shell_is_remembered_by_its_folder_its_running_command_and_its_open_ports() {
        let remembered = heard(&[
            (
                ShellStarted::TYPE,
                json!({"shell": "/bin/zsh", "cwd": "/a", "start": "started"}),
            ),
            (FolderChanged::TYPE, json!({"cwd": "/b"})),
            (
                ListeningStarted::TYPE,
                json!({"pid": 7, "port": 3000, "process": "node"}),
            ),
            (
                ListeningStarted::TYPE,
                json!({"pid": 8, "port": 5432, "process": "postgres"}),
            ),
            (ListeningStopped::TYPE, json!({"pid": 8, "port": 5432})),
            (
                CommandStarted::TYPE,
                json!({"command": "make", "cwd": "/b", "styledCommand": null}),
            ),
        ]);
        assert!(remembered.started && remembered.running);
        assert_eq!(remembered.cwd.as_deref(), Some("/b"));
        let ports: Vec<u16> = remembered.ports.iter().map(|port| port.port).collect();
        assert_eq!(ports, [3000]);
    }

    #[test]
    fn a_new_shell_starts_fresh_and_an_ended_one_holds_no_ports() {
        let remembered = heard(&[
            (
                ShellStarted::TYPE,
                json!({"shell": "/bin/zsh", "cwd": "/a", "start": "started"}),
            ),
            (
                ListeningStarted::TYPE,
                json!({"pid": 7, "port": 3000, "process": "node"}),
            ),
            (
                CommandStarted::TYPE,
                json!({"command": "make", "cwd": "/a", "styledCommand": null}),
            ),
            (
                ShellStarted::TYPE,
                json!({"shell": "/bin/zsh", "cwd": "/c", "start": "restarted"}),
            ),
        ]);
        assert_eq!(
            remembered,
            Remembered {
                started: true,
                cwd: Some("/c".into()),
                running: false,
                ports: Vec::new(),
            }
        );
        assert_eq!(heard(&[]), Remembered::default());
    }
}
