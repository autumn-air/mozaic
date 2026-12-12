use mozaic_ui::{Asked, Does, Entry, FoldGroup, Sent};
use serde_json::json;

use crate::mozaic_git::Branch;

const SWITCH: &str = "switch-branch";
const SWITCH_TO: &str = "Switch to";

fn switch_to(branch: &Branch) -> Entry {
    Entry {
        label: branch.name.clone(),
        description: None,
        current: branch.current,
        does: Does::Request(Sent {
            request: SWITCH.to_owned(),
            payload: json!({"name": branch.name, "create": false}).to_string(),
        }),
        fold: Some(FoldGroup {
            title: SWITCH_TO.to_owned(),
            closed: false,
        }),
        shortcut: None,
    }
}

fn new_branch(current: Option<&str>) -> Entry {
    Entry {
        label: "New branch…".to_owned(),
        description: current.map(|current| format!("from {current}")),
        current: false,
        does: Does::Ask(Asked {
            request: SWITCH.to_owned(),
            payload: json!({"create": true}).to_string(),
            field: "name".to_owned(),
            placeholder: "New branch name".to_owned(),
        }),
        fold: None,
        shortcut: None,
    }
}

pub fn branch_entries(branches: &[Branch]) -> Vec<Entry> {
    let current = branches
        .iter()
        .find(|branch| branch.current)
        .map(|branch| branch.name.as_str());
    [new_branch(current)]
        .into_iter()
        .chain(branches.iter().map(switch_to))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_branch_comes_first_then_the_branches_under_switch_to_with_no_label_for_the_current_one()
    {
        let branches = [
            Branch {
                name: "main".into(),
                current: true,
            },
            Branch {
                name: "feature".into(),
                current: false,
            },
        ];
        let entries = branch_entries(&branches);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].label, "New branch…");
        assert_eq!(entries[0].description.as_deref(), Some("from main"));
        assert!(matches!(&entries[0].does, Does::Ask(asked) if asked.field == "name"));
        assert_eq!(entries[0].fold, None);
        let heading = entries[1].fold.as_ref().unwrap();
        assert_eq!(
            (heading.title.as_str(), heading.closed),
            ("Switch to", false)
        );
        assert_eq!(entries[2].fold, entries[1].fold);
        assert!(entries[1].current);
        assert_eq!(entries[1].description, None);
        assert_eq!(
            entries[2].does,
            Does::Request(Sent {
                request: "switch-branch".into(),
                payload: r#"{"create":false,"name":"feature"}"#.into(),
            })
        );
    }
}
