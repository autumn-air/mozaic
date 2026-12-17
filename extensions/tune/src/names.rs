use serde::{Deserialize, Serialize};

use crate::mozaic_tune::{Counter, CounterKind};

pub const KEPT_LABELS: usize = 100;
pub const KEPT_WORKSPACES: usize = 64;
pub const MOST_TITLES: usize = 400;

#[derive(Default, Serialize, Deserialize)]
pub struct Names {
    labels: Vec<(String, String)>,
    titles: Vec<(String, String)>,
    workspaces: Vec<(String, String)>,
}

fn remember(list: &mut Vec<(String, String)>, key: String, value: String, most: usize) {
    list.retain(|(each, _)| *each != key);
    list.push((key, value));
    if list.len() > most {
        list.remove(0);
    }
}

fn setting_key(pkg: &str, key: &[String]) -> String {
    format!("{pkg}\n{}", key.join("."))
}

fn found<'a>(list: &'a [(String, String)], key: &str) -> Option<&'a str> {
    list.iter()
        .find(|(each, _)| each == key)
        .map(|(_, value)| value.as_str())
}

impl Names {
    pub fn label(&mut self, pkg: &str, key: &[String], label: &str) {
        if !label.trim().is_empty() {
            remember(
                &mut self.labels,
                setting_key(pkg, key),
                label.trim().to_owned(),
                KEPT_LABELS,
            );
        }
    }

    pub fn titled(&mut self, titles: Vec<(String, String)>) {
        self.titles = titles.into_iter().take(MOST_TITLES).collect();
    }

    pub fn workspace(&mut self, workspace: &str, name: &str) {
        if !name.trim().is_empty() {
            remember(
                &mut self.workspaces,
                workspace.to_owned(),
                name.trim().to_owned(),
                KEPT_WORKSPACES,
            );
        }
    }

    pub fn enrich(&self, counters: &mut [Counter]) {
        for counter in counters {
            match counter.kind {
                CounterKind::SettingFlip => {
                    if let [pkg, key] = counter.what.as_slice() {
                        let path: Vec<String> = key.split('.').map(str::to_owned).collect();
                        let label = found(&self.labels, &setting_key(pkg, &path));
                        counter.names = label.map(|label| vec![pkg.clone(), label.to_owned()]);
                    }
                }
                CounterKind::PanelSet => {
                    let known: Vec<Option<&str>> = counter
                        .what
                        .iter()
                        .map(|kind| found(&self.titles, kind))
                        .collect();
                    counter.names = known.iter().any(Option::is_some).then(|| {
                        counter
                            .what
                            .iter()
                            .zip(&known)
                            .map(|(kind, title)| (*title).unwrap_or(kind).to_owned())
                            .collect()
                    });
                    counter.place = counter
                        .folder
                        .as_deref()
                        .and_then(|workspace| found(&self.workspaces, workspace))
                        .map(str::to_owned);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter(kind: CounterKind, what: &[&str], folder: Option<&str>) -> Counter {
        Counter {
            id: "c1".to_owned(),
            kind,
            what: what.iter().map(|text| (*text).to_owned()).collect(),
            folder: folder.map(str::to_owned),
            runs: 5,
            days: 5,
            last: Vec::new(),
            names: None,
            place: None,
        }
    }

    #[test]
    fn a_setting_flip_gets_its_label_and_a_panel_set_its_titles_and_workspace_name() {
        let mut names = Names::default();
        names.label("mozaic:agent", &["quiet-reads".to_owned()], "Quiet reads");
        names.titled(vec![
            ("mozaic:git/changes".to_owned(), "Changes".to_owned()),
            ("mozaic:file/file".to_owned(), "File".to_owned()),
        ]);
        names.workspace("workspace:acme", "acme");
        let mut counters = [
            counter(
                CounterKind::SettingFlip,
                &["mozaic:agent", "quiet-reads"],
                None,
            ),
            counter(
                CounterKind::PanelSet,
                &["mozaic:file/file", "mozaic:git/changes", "mozaic:web/web"],
                Some("workspace:acme"),
            ),
        ];
        names.enrich(&mut counters);
        assert_eq!(
            counters[0].names.as_deref(),
            Some(&["mozaic:agent".to_owned(), "Quiet reads".to_owned()][..])
        );
        assert_eq!(
            counters[1].names.as_deref(),
            Some(
                &[
                    "File".to_owned(),
                    "Changes".to_owned(),
                    "mozaic:web/web".to_owned()
                ][..]
            )
        );
        assert_eq!(counters[1].place.as_deref(), Some("acme"));
    }

    #[test]
    fn what_is_not_known_stays_as_its_id() {
        let mut counters = [
            counter(CounterKind::SettingFlip, &["a", "k"], None),
            counter(CounterKind::PanelSet, &["x/y"], Some("workspace:z")),
            counter(CounterKind::Command, &["ls -la"], None),
        ];
        Names::default().enrich(&mut counters);
        assert!(
            counters
                .iter()
                .all(|each| each.names.is_none() && each.place.is_none())
        );
    }

    #[test]
    fn what_is_remembered_stays_bounded_and_a_new_name_replaces_the_old() {
        let mut names = Names::default();
        for n in 0..300 {
            names.label("p", &[format!("k{n}")], "L");
            names.workspace(&format!("w{n}"), "W");
        }
        names.titled(
            (0..900)
                .map(|n| (format!("k{n}"), "T".to_owned()))
                .collect(),
        );
        assert_eq!(names.labels.len(), KEPT_LABELS);
        assert_eq!(names.workspaces.len(), KEPT_WORKSPACES);
        assert_eq!(names.titles.len(), MOST_TITLES);
        names.workspace("w299", "Renamed");
        assert_eq!(
            names
                .workspaces
                .iter()
                .filter(|(id, _)| id == "w299")
                .count(),
            1
        );
        assert_eq!(found(&names.workspaces, "w299"), Some("Renamed"));
    }
}
