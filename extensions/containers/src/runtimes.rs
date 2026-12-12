use mozaic_ui::{Does, Entry, Sent};

use crate::mozaic_containers::Runtime;

pub const STATUS: &str = include_str!("status.sh");
const DOCKER_DOWNLOAD: &str = "https://www.docker.com/products/docker-desktop/";
const APPLE_DOWNLOAD: &str = "https://github.com/apple/container/releases";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    Stopped,
    Missing,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct States {
    pub docker: State,
    pub apple: State,
}

fn state_of(word: &str) -> State {
    match word {
        "running" => State::Running,
        "stopped" => State::Stopped,
        "unsupported" => State::Unsupported,
        _ => State::Missing,
    }
}

pub fn states(said: &str) -> States {
    let find = |key: &str| {
        said.lines()
            .find_map(|line| line.strip_prefix(key))
            .map_or(State::Missing, |word| state_of(word.trim()))
    };
    States {
        docker: find("docker="),
        apple: find("apple="),
    }
}

fn choice(label: &str, description: String, current: bool, does: Does) -> Entry {
    Entry {
        label: label.to_owned(),
        description: Some(description),
        current,
        does,
        fold: None,
        shortcut: None,
    }
}

fn request(name: &str) -> Does {
    Does::Request(Sent {
        request: name.to_owned(),
        payload: "{}".to_owned(),
    })
}

fn docker(state: State, here: Option<Runtime>, folder: &str) -> Entry {
    let current = here == Some(Runtime::Docker);
    let (description, does) = match state {
        State::Missing => (
            "Not installed · opens Docker's download page".to_owned(),
            Does::Link {
                value: DOCKER_DOWNLOAD.to_owned(),
            },
        ),
        State::Stopped | State::Unsupported => (
            "Not running · picking it starts Docker Desktop first".to_owned(),
            request("use-docker"),
        ),
        State::Running if current => (
            format!("{folder} in its own Docker container"),
            request("use-docker"),
        ),
        State::Running => (
            format!(
                "{folder} in its own Docker container, after downloading its image if Docker doesn't have it yet"
            ),
            request("use-docker"),
        ),
    };
    choice("Docker", description, current, does)
}

fn apple(state: State, here: Option<Runtime>, folder: &str) -> Option<Entry> {
    let current = here == Some(Runtime::Apple);
    let (description, does) = match state {
        State::Unsupported => return None,
        State::Missing => (
            "Not installed · opens Apple's download page".to_owned(),
            Does::Link {
                value: APPLE_DOWNLOAD.to_owned(),
            },
        ),
        State::Stopped => (
            "Not running · picking it starts Apple's container services first".to_owned(),
            request("use-apple"),
        ),
        State::Running if current => (
            format!("{folder} in its own container, run by Apple's container"),
            request("use-apple"),
        ),
        State::Running => (
            format!(
                "{folder} in its own container, run by Apple's container, after downloading its image if it doesn't have it yet"
            ),
            request("use-apple"),
        ),
    };
    Some(choice("Apple container", description, current, does))
}

pub fn entries(states: States, here: Option<Runtime>, folder: &str) -> Vec<Entry> {
    let mut menu = vec![docker(states.docker, here, folder)];
    menu.extend(apple(states.apple, here, folder));
    if here.is_some() {
        menu.push(choice(
            "Rebuild container",
            "Start it fresh, with the current image and ports".to_owned(),
            false,
            request("rebuild"),
        ));
    }
    menu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_script_reads_into_each_runtimes_state() {
        let said = states("docker=stopped\napple=missing\n");
        assert_eq!(said.docker, State::Stopped);
        assert_eq!(said.apple, State::Missing);
        assert_eq!(states("").docker, State::Missing);
        assert_eq!(states("apple=unsupported").apple, State::Unsupported);
    }

    #[test]
    fn a_runtime_that_isnt_ready_says_so_and_picking_it_starts_it_or_opens_its_download() {
        let menu = entries(
            States {
                docker: State::Stopped,
                apple: State::Missing,
            },
            None,
            "app",
        );
        let labels: Vec<&str> = menu.iter().map(|entry| entry.label.as_str()).collect();
        assert_eq!(labels, ["Docker", "Apple container"]);
        assert_eq!(
            menu[0].description.as_deref(),
            Some("Not running · picking it starts Docker Desktop first")
        );
        assert!(matches!(&menu[0].does, Does::Request(sent) if sent.request == "use-docker"));
        assert_eq!(
            menu[1].description.as_deref(),
            Some("Not installed · opens Apple's download page")
        );
        assert!(
            matches!(&menu[1].does, Does::Link { value: url } if url.contains("apple/container"))
        );
    }

    #[test]
    fn the_current_runtime_is_marked_and_a_container_can_be_rebuilt() {
        let ready = States {
            docker: State::Running,
            apple: State::Running,
        };
        let menu = entries(ready, Some(Runtime::Apple), "app");
        let current: Vec<bool> = menu.iter().map(|entry| entry.current).collect();
        assert_eq!(current, [false, true, false]);
        assert_eq!(menu[2].label, "Rebuild container");
        assert_eq!(
            menu[1].description.as_deref(),
            Some("app in its own container, run by Apple's container")
        );
    }

    #[test]
    fn apple_container_isnt_offered_where_it_cant_run() {
        let menu = entries(
            States {
                docker: State::Running,
                apple: State::Unsupported,
            },
            None,
            "app",
        );
        assert_eq!(menu.len(), 1);
    }
}
