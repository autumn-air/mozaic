#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Query {
        stream: String,
        query: String,
        args: String,
    },
    Settings {
        package: String,
    },
}

#[derive(Clone, Debug)]
pub struct Watch {
    pub window: u64,
    pub id: u32,
    pub target: Target,
    last: Option<String>,
}

#[derive(Default)]
pub struct Watches {
    watches: Vec<Watch>,
}

impl Watches {
    pub fn add(&mut self, window: u64, id: u32, target: Target) {
        self.remove(window, id);
        self.watches.push(Watch {
            window,
            id,
            target,
            last: None,
        });
    }

    pub fn remove(&mut self, window: u64, id: u32) {
        self.watches
            .retain(|watch| (watch.window, watch.id) != (window, id));
    }

    pub fn remove_window(&mut self, window: u64) {
        self.watches.retain(|watch| watch.window != window);
    }

    pub fn on_stream(&self, stream: &str) -> Vec<Watch> {
        self.watches
            .iter()
            .filter(
                |watch| matches!(&watch.target, Target::Query { stream: on, .. } if on == stream),
            )
            .cloned()
            .collect()
    }

    pub fn all(&self) -> Vec<Watch> {
        self.watches.clone()
    }

    pub fn on_settings(&self) -> Vec<Watch> {
        self.watches
            .iter()
            .filter(|watch| matches!(watch.target, Target::Settings { .. }))
            .cloned()
            .collect()
    }

    pub fn changed(&mut self, window: u64, id: u32, answer: &str) -> bool {
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| (watch.window, watch.id) == (window, id))
        else {
            return false;
        };
        if watch.last.as_deref() == Some(answer) {
            return false;
        }
        watch.last = Some(answer.to_owned());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(stream: &str) -> Target {
        Target::Query {
            stream: stream.into(),
            query: "q".into(),
            args: "{}".into(),
        }
    }

    fn watched() -> Watches {
        let mut watches = Watches::default();
        watches.add(1, 7, query("terminal:a"));
        watches.add(2, 7, query("terminal:b"));
        watches
    }

    #[test]
    fn an_answer_is_new_once_and_again_only_when_it_changes() {
        let mut watches = watched();
        assert!(watches.changed(1, 7, "[]"));
        assert!(!watches.changed(1, 7, "[]"));
        assert!(watches.changed(1, 7, "[1]"));
    }

    #[test]
    fn watches_are_found_by_stream_and_dropped_with_their_window() {
        let mut watches = watched();
        assert_eq!(watches.on_stream("terminal:a").len(), 1);
        watches.remove_window(1);
        assert!(watches.on_stream("terminal:a").is_empty());
        assert_eq!(watches.on_stream("terminal:b").len(), 1);
    }

    #[test]
    fn watching_the_same_id_again_replaces_it() {
        let mut watches = watched();
        watches.add(1, 7, query("terminal:c"));
        assert!(watches.on_stream("terminal:a").is_empty());
        assert_eq!(watches.on_stream("terminal:c").len(), 1);
    }

    #[test]
    fn settings_watches_are_found_apart_from_stream_watches() {
        let mut watches = watched();
        watches.add(
            1,
            8,
            Target::Settings {
                package: "mozaic:agent".into(),
            },
        );
        assert_eq!(watches.on_settings().len(), 1);
        assert_eq!(watches.on_stream("terminal:a").len(), 1);
    }
}
