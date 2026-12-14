use crate::mozaic_workspace::Workspace;

const TERMINAL: &str = mozaic_terminal::PACKAGE;

fn trimmed(folder: &str) -> &str {
    let kept = folder.trim_end_matches('/');
    if kept.is_empty() && folder.starts_with('/') {
        "/"
    } else {
        kept
    }
}

pub fn first_folder(repo: Option<&str>, cwd: Option<&str>, home: &str) -> Option<String> {
    if let Some(root) = repo {
        return Some(trimmed(root).to_owned());
    }
    let cwd = trimmed(cwd?.trim());
    (!cwd.is_empty() && cwd != trimmed(home)).then(|| cwd.to_owned())
}

pub fn holding(workspaces: &[Workspace], folderless: &[String], terminal: &str) -> Vec<String> {
    workspaces
        .iter()
        .filter(|workspace| folderless.contains(&workspace.workspace))
        .filter(|workspace| workspace.panels.iter().any(|panel| panel.panel == terminal))
        .map(|workspace| workspace.workspace.clone())
        .collect()
}

pub fn first_terminals(workspaces: &[Workspace], folderless: &[String]) -> Vec<(String, String)> {
    workspaces
        .iter()
        .filter(|workspace| folderless.contains(&workspace.workspace))
        .filter_map(|workspace| {
            let terminal = workspace
                .panels
                .iter()
                .find(|panel| panel.kind == TERMINAL)?;
            Some((workspace.workspace.clone(), terminal.panel.clone()))
        })
        .collect()
}

pub fn folder_named(folder: &str, home: &str) -> Result<String, String> {
    let folder = folder.trim();
    let full = match folder.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => folder.to_owned(),
    };
    if !full.starts_with('/') {
        return Err(format!("“{folder}” isn't a full path"));
    }
    Ok(trimmed(&full).to_owned())
}

pub fn held_as<'a>(held: &'a [String], folder: &str) -> Option<&'a String> {
    let wanted = trimmed(folder.trim());
    let found = |same: fn(&str, &str) -> bool| {
        let mut matching = held.iter().filter(|each| same(trimmed(each), wanted));
        matching.next().filter(|_| matching.next().is_none())
    };
    held.iter()
        .find(|each| each.as_str() == folder)
        .or_else(|| found(|one, other| one == other))
        .or_else(|| found(|one, other| one.eq_ignore_ascii_case(other)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn workspaces() -> Vec<Workspace> {
        serde_json::from_value(json!([
            {"workspace": "workspace:a", "name": "A", "glyph": "◆", "color": "", "groups": [], "folders": [],
             "panels": [{"panel": "file:1", "kind": "mozaic:file"}, {"panel": "terminal:1", "kind": "mozaic:terminal"}]},
            {"workspace": "workspace:b", "name": "B", "glyph": "▲", "color": "", "groups": [], "folders": ["/repo"],
             "panels": [{"panel": "terminal:1", "kind": "mozaic:terminal"}]},
            {"workspace": "workspace:c", "name": "C", "glyph": "●", "color": "", "groups": [], "folders": [],
             "panels": [{"panel": "file:2", "kind": "mozaic:file"}]},
        ]))
        .unwrap()
    }

    #[test]
    fn the_first_folder_is_the_terminals_repo_or_else_its_folder_unless_thats_home() {
        let home = "/Users/me";
        assert_eq!(
            first_folder(
                Some("/Users/me/source/mozaic"),
                Some("/Users/me/source/mozaic/app"),
                home
            ),
            Some("/Users/me/source/mozaic".to_owned())
        );
        assert_eq!(
            first_folder(None, Some("/Users/me/Notes/"), home),
            Some("/Users/me/Notes".to_owned())
        );
        assert_eq!(first_folder(None, Some("/Users/me"), home), None);
        assert_eq!(first_folder(None, Some("/Users/me/"), home), None);
        assert_eq!(first_folder(None, None, home), None);
    }

    #[test]
    fn a_terminal_starts_the_folders_only_of_workspaces_that_never_had_one() {
        let folderless = ["workspace:a".to_owned(), "workspace:c".to_owned()];
        assert_eq!(
            holding(&workspaces(), &folderless, "terminal:1"),
            ["workspace:a"]
        );
        assert!(holding(&workspaces(), &folderless, "terminal:9").is_empty());
        assert_eq!(
            first_terminals(&workspaces(), &folderless),
            [("workspace:a".to_owned(), "terminal:1".to_owned())]
        );
    }

    #[test]
    fn a_folder_you_add_is_a_full_path_with_home_as_tilde() {
        let home = "/Users/me";
        assert_eq!(folder_named(" ~/Notes/ ", home).unwrap(), "/Users/me/Notes");
        assert_eq!(folder_named("~", home).unwrap(), "/Users/me");
        assert_eq!(folder_named("/", home).unwrap(), "/");
        assert!(folder_named("Notes", home).is_err());
        assert!(folder_named("~bob/x", home).is_err());
    }

    #[test]
    fn a_held_folder_is_found_by_the_path_as_held_then_without_slashes_then_in_any_case() {
        let held = [
            "/Users/me/source/Acme".to_owned(),
            "/Users/me/source".to_owned(),
            "/Users/me/source/Acme/Api/".to_owned(),
        ];
        assert_eq!(held_as(&held, "/Users/me/source"), Some(&held[1]));
        assert_eq!(held_as(&held, "/Users/me/source/"), Some(&held[1]));
        assert_eq!(held_as(&held, "/Users/me/source/Acme/Api"), Some(&held[2]));
        assert_eq!(held_as(&held, "/Users/me/source/Acme/Api/"), Some(&held[2]));
        assert_eq!(held_as(&held, "/users/me/SOURCE/acme"), Some(&held[0]));
        assert_eq!(held_as(&held, "/Users/me/other"), None);
    }

    #[test]
    fn two_folders_that_differ_only_in_case_are_not_guessed_between() {
        let held = ["/a/Notes".to_owned(), "/a/notes".to_owned()];
        assert_eq!(held_as(&held, "/a/notes"), Some(&held[1]));
        assert_eq!(held_as(&held, "/a/NOTES"), None);
    }
}
