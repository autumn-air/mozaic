use std::collections::HashSet;

use crate::paths::without_line;
use crate::places::normalized;

const MOST: usize = 12;
const BUILD_FOLDERS: [&str; 7] = [
    "node_modules",
    "bin",
    "obj",
    "target",
    "dist",
    "build",
    ".git",
];

pub fn wanted(text: &str, home: &str) -> Option<String> {
    let path = without_line(text.trim().strip_prefix("file://").unwrap_or(text.trim()));
    let path = match path.strip_prefix("~/") {
        Some(rest) if !home.is_empty() => format!("{}/{rest}", home.trim_end_matches('/')),
        _ => path.to_owned(),
    };
    let path = path.trim_start_matches("./");
    (!path.is_empty()).then(|| path.to_owned())
}

pub fn among_touched(wanted: &str, touched: &[String]) -> Vec<String> {
    if wanted.starts_with('/') {
        let full = normalized(wanted);
        return touched
            .iter()
            .filter(|file| **file == full)
            .cloned()
            .collect();
    }
    let tail = format!("/{}", normalized(wanted).trim_start_matches('/'));
    touched
        .iter()
        .filter(|file| file.ends_with(&tail))
        .take(MOST)
        .cloned()
        .collect()
}

pub fn among_recent(
    wanted: &str,
    turns: u32,
    mut touched_back: impl FnMut(u32) -> Vec<String>,
) -> Vec<String> {
    (0..turns)
        .map(|back| among_touched(wanted, &touched_back(back)))
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

fn is_worktrees(name: &str) -> bool {
    name == "worktrees" || name.ends_with("-worktrees")
}

pub fn skipped(name: &str) -> bool {
    name.starts_with('.') || BUILD_FOLDERS.contains(&name)
}

pub fn is_build_copy(folder: &str, file: &str) -> bool {
    let inside = file
        .strip_prefix(folder.trim_end_matches('/'))
        .unwrap_or(file);
    let parts: Vec<&str> = inside.split('/').filter(|part| !part.is_empty()).collect();
    parts[..parts.len().saturating_sub(1)]
        .iter()
        .any(|part| skipped(part) || is_worktrees(part))
}

pub fn relative_to(folder: &str, lines: &[String]) -> Vec<String> {
    let prefix = format!("{}/", folder.trim_end_matches('/'));
    lines
        .iter()
        .filter_map(|line| line.strip_prefix(&prefix))
        .map(str::to_owned)
        .collect()
}

pub fn repository_roots(lines: &[String]) -> Vec<String> {
    let mut roots: Vec<String> = lines
        .iter()
        .filter_map(|line| line.strip_suffix("/.git"))
        .map(str::to_owned)
        .collect();
    roots.sort();
    roots.dedup();
    roots
}

pub fn ranked(folder: &str, mut found: Vec<String>) -> Vec<String> {
    found.sort_by_cached_key(|file| {
        (
            is_build_copy(folder, file),
            apart(folder, file),
            file.clone(),
        )
    });
    found.dedup();
    found.truncate(MOST);
    found
}

pub fn among_repositories(
    wanted: &str,
    folder: &str,
    repositories: &[(String, Vec<String>)],
) -> Vec<String> {
    let found = repositories
        .iter()
        .flat_map(|(root, tracked)| {
            if wanted.starts_with('/') {
                moved(wanted, root, tracked).into_iter().collect()
            } else {
                among_tracked(wanted, folder, root, tracked)
            }
        })
        .collect();
    ranked(folder, found)
}

pub fn in_folder(wanted: &str, folder: &str) -> String {
    if wanted.starts_with('/') {
        normalized(wanted)
    } else {
        normalized(&format!("{folder}/{wanted}"))
    }
}

fn apart(folder: &str, file: &str) -> usize {
    let folder: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let file: Vec<&str> = file.split('/').filter(|part| !part.is_empty()).collect();
    let file = &file[..file.len().saturating_sub(1)];
    let shared = folder
        .iter()
        .zip(file)
        .take_while(|(left, right)| left == right)
        .count();
    folder.len() - shared + file.len() - shared
}

pub fn closest(folder: &str, found: Vec<String>) -> Option<String> {
    found.into_iter().min_by_key(|file| apart(folder, file))
}

pub fn among_tracked(wanted: &str, folder: &str, root: &str, tracked: &[String]) -> Vec<String> {
    let tail = normalized(wanted).trim_start_matches('/').to_owned();
    if wanted.starts_with('/') || tail.is_empty() || wanted.starts_with("../") {
        return Vec::new();
    }
    let nested = format!("/{tail}");
    let root = root.trim_end_matches('/');
    let mut found: Vec<String> = tracked
        .iter()
        .filter(|file| **file == tail || file.ends_with(&nested))
        .map(|file| format!("{root}/{file}"))
        .collect();
    found.sort_by_cached_key(|file| (apart(folder, file), file.clone()));
    found.truncate(MOST);
    found
}

pub fn moved(wanted: &str, root: &str, tracked: &[String]) -> Option<String> {
    if !wanted.starts_with('/') {
        return None;
    }
    let full = normalized(wanted);
    let parts: Vec<&str> = full.split('/').filter(|part| !part.is_empty()).collect();
    let known: HashSet<&str> = tracked.iter().map(String::as_str).collect();
    (1..parts.len()).find_map(|skip| {
        let tail = parts[skip..].join("/");
        known
            .contains(tail.as_str())
            .then(|| format!("{}/{tail}", root.trim_end_matches('/')))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    #[test]
    fn what_was_clicked_loses_its_line_and_gains_the_home_folder() {
        assert_eq!(
            wanted("src/a.rs:12:3", "/Users/me").as_deref(),
            Some("src/a.rs")
        );
        assert_eq!(
            wanted("~/notes/a.md", "/Users/me/").as_deref(),
            Some("/Users/me/notes/a.md")
        );
        assert_eq!(
            wanted("file:///tmp/a.md", "/Users/me").as_deref(),
            Some("/tmp/a.md")
        );
        assert_eq!(wanted("./a.rs", "").as_deref(), Some("a.rs"));
        assert_eq!(wanted(":3", ""), None);
    }

    #[test]
    fn a_file_the_turn_edited_wins_by_the_end_of_its_path() {
        let edited = files(&[
            "/tmp/mozaic-wt-x/extensions/agent/src/x.rs",
            "/tmp/mozaic-wt-x/README.md",
        ]);
        assert_eq!(
            among_touched("extensions/agent/src/x.rs", &edited),
            files(&["/tmp/mozaic-wt-x/extensions/agent/src/x.rs"])
        );
        assert_eq!(
            among_touched("x.rs", &edited),
            files(&["/tmp/mozaic-wt-x/extensions/agent/src/x.rs"])
        );
        assert!(among_touched("src/x.r", &edited).is_empty());
        assert!(among_touched("gent/src/x.rs", &edited).is_empty());
    }

    #[test]
    fn the_closest_match_is_the_nearest_to_the_folder_and_the_first_of_a_tie() {
        let found = files(&[
            "/tmp/mozaic-wt-x/extensions/agent/src/x.rs",
            "/repo/extensions/agent/src/x.rs",
            "/repo/extensions/other/x.rs",
        ]);
        assert_eq!(
            closest("/repo/extensions/agent", found.clone()).as_deref(),
            Some("/repo/extensions/agent/src/x.rs")
        );
        assert_eq!(
            closest("/elsewhere", found).as_deref(),
            Some("/repo/extensions/other/x.rs")
        );
        assert_eq!(closest("/repo", Vec::new()), None);
    }

    #[test]
    fn a_relative_name_finds_the_worktree_copy_the_turn_edited_before_the_terminals() {
        let edited = files(&["/tmp/mozaic-wt-x/extensions/agent/src/new.rs"]);
        let found = among_touched("extensions/agent/src/new.rs", &edited);
        assert_eq!(
            closest("/repo", found).as_deref(),
            Some("/tmp/mozaic-wt-x/extensions/agent/src/new.rs")
        );
        let bare = among_touched("new.rs", &edited);
        assert_eq!(
            closest("/repo", bare).as_deref(),
            Some("/tmp/mozaic-wt-x/extensions/agent/src/new.rs")
        );
    }

    #[test]
    fn a_full_path_matches_only_itself_among_what_the_turn_touched() {
        let edited = files(&["/tmp/a/x.rs", "/tmp/b/x.rs"]);
        assert_eq!(
            among_touched("/tmp/b/x.rs", &edited),
            files(&["/tmp/b/x.rs"])
        );
        assert!(among_touched("/x.rs", &edited).is_empty());
    }

    #[test]
    fn a_path_is_looked_for_in_the_folder_first() {
        assert_eq!(in_folder("src/../a.rs", "/work/app"), "/work/app/a.rs");
        assert_eq!(in_folder("/etc/hosts", "/work"), "/etc/hosts");
        assert_eq!(in_folder("../b.rs", "/work/app"), "/work/b.rs");
    }

    #[test]
    fn a_bare_name_finds_every_file_in_the_repository_nearest_first() {
        let tracked = files(&[
            "web/src/deep/settings-radio-row.component.ts",
            "web/src/settings-radio-row.component.ts",
            "settings-radio-row.component.tsx",
            "docs/not-settings-radio-row.component.ts",
        ]);
        assert_eq!(
            among_tracked(
                "settings-radio-row.component.ts",
                "/Users/me/Acme/web/src",
                "/Users/me/Acme",
                &tracked
            ),
            files(&[
                "/Users/me/Acme/web/src/settings-radio-row.component.ts",
                "/Users/me/Acme/web/src/deep/settings-radio-row.component.ts",
            ])
        );
    }

    #[test]
    fn a_path_from_a_subfolder_finds_the_file_the_repository_holds() {
        let tracked = files(&["apps/ui/src/lib/a.ts", "src/lib/a.ts", "lib/a.ts.map"]);
        assert_eq!(
            among_tracked("src/lib/a.ts", "/r", "/r", &tracked),
            files(&["/r/src/lib/a.ts", "/r/apps/ui/src/lib/a.ts"])
        );
        assert!(among_tracked("/r/src/lib/a.ts", "/r", "/r", &tracked).is_empty());
        assert!(among_tracked("../src/lib/a.ts", "/r", "/r", &tracked).is_empty());
    }

    #[test]
    fn a_removed_worktrees_file_is_found_by_its_path_after_the_worktree() {
        let tracked = files(&["docs/a.md", "a.md", "extensions/agent/src/x.rs"]);
        assert_eq!(
            moved(
                "/tmp/mozaic-wt-readmedev/docs/a.md",
                "/Users/me/mozaic",
                &tracked
            )
            .as_deref(),
            Some("/Users/me/mozaic/docs/a.md")
        );
        assert_eq!(
            moved(
                "/tmp/gone/extensions/agent/src/x.rs",
                "/Users/me/mozaic",
                &tracked
            )
            .as_deref(),
            Some("/Users/me/mozaic/extensions/agent/src/x.rs")
        );
        assert_eq!(moved("/tmp/gone/nothing.md", "/r", &tracked), None);
        assert_eq!(moved("docs/a.md", "/r", &tracked), None);
    }

    #[test]
    fn a_file_read_a_few_turns_ago_is_found_by_its_bare_name() {
        let turns = [
            files(&["/w/a/other.rs"]),
            Vec::new(),
            files(&["/w/JIS/Api/Fakes/FakePaydowns.json"]),
        ];
        let load = |back: u32| turns[back as usize].clone();
        assert_eq!(
            among_recent("FakePaydowns.json", 3, load),
            files(&["/w/JIS/Api/Fakes/FakePaydowns.json"])
        );
        assert!(among_recent("FakePaydowns.json", 2, load).is_empty());
        let newest = [files(&["/w/new/x.rs"]), files(&["/w/old/x.rs"])];
        let load = |back: u32| newest[back as usize].clone();
        assert_eq!(among_recent("x.rs", 2, load), files(&["/w/new/x.rs"]));
    }

    #[test]
    fn repositories_are_the_folders_holding_a_dot_git() {
        let lines = files(&["/w/JIS/Api/.git", "/w/JIS/Ui/.git", "/w/JIS/Api/.git"]);
        assert_eq!(
            repository_roots(&lines),
            files(&["/w/JIS/Api", "/w/JIS/Ui"])
        );
    }

    #[test]
    fn a_folder_of_repositories_finds_the_file_in_one_of_them() {
        let repositories = vec![
            ("/w/JIS/Ui".to_owned(), files(&["src/a.ts"])),
            (
                "/w/JIS/Api".to_owned(),
                files(&["Data/Fakes/FakePaydowns.json", "Data/b.cs"]),
            ),
        ];
        assert_eq!(
            among_repositories("FakePaydowns.json", "/w/JIS", &repositories),
            files(&["/w/JIS/Api/Data/Fakes/FakePaydowns.json"])
        );
        assert_eq!(
            among_repositories("Fakes/FakePaydowns.json", "/w/JIS", &repositories),
            files(&["/w/JIS/Api/Data/Fakes/FakePaydowns.json"])
        );
        assert_eq!(
            among_repositories("/old/Data/b.cs", "/w/JIS", &repositories),
            files(&["/w/JIS/Api/Data/b.cs"])
        );
        assert!(among_repositories("missing.json", "/w/JIS", &repositories).is_empty());
    }

    #[test]
    fn a_hidden_or_build_copy_loses_to_the_tracked_source() {
        let repositories = vec![
            (
                "/w/JIS/stack".to_owned(),
                files(&[
                    ".jis/client-builds/1/FakePaydowns.json",
                    "dist/FakePaydowns.json",
                ]),
            ),
            (
                "/w/JIS/zzz-Api".to_owned(),
                files(&["Data/Fakes/FakePaydowns.json"]),
            ),
        ];
        let found = among_repositories("FakePaydowns.json", "/w/JIS", &repositories);
        assert_eq!(found[0], "/w/JIS/zzz-Api/Data/Fakes/FakePaydowns.json");
        assert_eq!(found.len(), 3);
        assert!(is_build_copy("/w/JIS", "/w/JIS/stack/.jis/a.json"));
        assert!(!is_build_copy("/w/JIS", "/w/JIS/stack/a.json"));
        assert!(!is_build_copy("/w/.hidden", "/w/.hidden/a.json"));
    }

    #[test]
    fn a_copy_in_a_worktrees_folder_comes_after_real_sources() {
        let repositories = vec![
            ("/w/JIS/a-worktrees/x".to_owned(), files(&["Fakes/F.json"])),
            ("/w/JIS/worktrees/y".to_owned(), files(&["F.json"])),
            ("/w/JIS/zzz".to_owned(), files(&["deep/er/Fakes/F.json"])),
        ];
        let found = among_repositories("F.json", "/w/JIS", &repositories);
        assert_eq!(found[0], "/w/JIS/zzz/deep/er/Fakes/F.json");
        assert_eq!(found.len(), 3);
        assert!(is_build_copy("/w/JIS", "/w/JIS/worktrees/y/F.json"));
        assert!(is_build_copy("/w/JIS", "/w/JIS/a-worktrees/x/F.json"));
        assert!(!is_build_copy("/w/JIS", "/w/JIS/my-worktrees-app/F.json"));
    }

    #[test]
    fn what_a_walk_finds_is_made_relative_to_the_folder() {
        let lines = files(&["/w/JIS/Api/a.json", "/elsewhere/a.json"]);
        assert_eq!(relative_to("/w/JIS/", &lines), files(&["Api/a.json"]));
    }

    #[test]
    fn only_so_many_matches_are_offered() {
        let tracked: Vec<String> = (0..40).map(|at| format!("d{at}/a.rs")).collect();
        assert_eq!(among_tracked("a.rs", "/r", "/r", &tracked).len(), MOST);
    }
}
