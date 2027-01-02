use mozaic_reactor::{Command, git};

pub const FOUND_AT_MOST: usize = 200_000;
pub const TOO_MANY: i32 = 3;

const REPOSITORY_DEPTH: usize = 5;

const NOT_WORTH_WALKING: [&str; 7] = [
    "node_modules",
    "bin",
    "obj",
    "dist",
    "build",
    "target",
    ".venv",
];

const SCRIPT: &str = r#"
most=$1; show_hidden=$2; depth=$3; shift 3
LEFT_OUT=$(printf '%s\n' "$@")
SHOW_HIDDEN=$show_hidden
LC_ALL=C
export LEFT_OUT SHOW_HIDDEN LC_ALL
IFS='
'
set -f
git_files() {
  git -c core.quotepath=off ls-files --cached --others --exclude-standard
}
skipped_names() {
  printf '%s\n' $LEFT_OUT $WALK_SKIPS
  [ "$SHOW_HIDDEN" = 1 ] || printf '.*\n'
}
repositories() {
  set --
  for name in $(skipped_names); do set -- "$@" -o -name "$name"; done
  shift
  find . -mindepth 1 -maxdepth "$depth" -name .git -prune -print -o \( "$@" \) -prune 2>/dev/null
}
outside_repositories() {
  set --
  for name in $(skipped_names); do set -- "$@" -o -name "$name"; done
  shift
  find . -mindepth 1 \( "$@" \) -prune -o -type d -exec test -e '{}/.git' \; -prune -o -type f -print 2>/dev/null
}
listing() {
  if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    git_files
    return
  fi
  for marker in $(repositories); do
    repository=${marker%/.git}
    (cd "$repository" && git_files) | awk -v at="$repository/" '{ print at $0 }'
  done
  outside_repositories
}
listing | sort -u | awk -v most="$most" '
BEGIN {
  names = split(ENVIRON["LEFT_OUT"], left, "\n")
  for (at = 1; at <= names; at++) if (left[at] != "") out[left[at]] = 1
  shown = ENVIRON["SHOW_HIDDEN"] == "1"
}
{
  path = $0
  sub(/^\.\//, "", path)
  if (path == "" || path ~ /\/$/) next
  parts = split(path, part, "/")
  for (at = 1; at <= parts; at++) {
    if (part[at] in out) next
    if (!shown && substr(part[at], 1, 1) == ".") next
  }
  if (++count > most) exit 3
  print path
}'
"#;

pub fn listing_script() -> String {
    format!("WALK_SKIPS='{}'\n{SCRIPT}", NOT_WORTH_WALKING.join("\n"))
}

pub fn listing_args(at_most: usize, show_hidden: bool, left_out: &[String]) -> Vec<String> {
    let hidden = if show_hidden { "1" } else { "0" };
    [
        at_most.to_string(),
        hidden.to_owned(),
        REPOSITORY_DEPTH.to_string(),
    ]
    .into_iter()
    .chain(left_out.iter().cloned())
    .collect()
}

pub fn command(folder: &str, left_out: &[String], show_hidden: bool) -> Command {
    command_for_at_most(folder, left_out, show_hidden, FOUND_AT_MOST)
}

fn command_for_at_most(
    folder: &str,
    left_out: &[String],
    show_hidden: bool,
    at_most: usize,
) -> Command {
    let script = listing_script();
    let listed = listing_args(at_most, show_hidden, left_out);
    let args: Vec<&str> = listed.iter().map(String::as_str).collect();
    git::command(&script, &args, folder)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command as Process;

    use super::*;

    fn left_out() -> Vec<String> {
        [".git", ".DS_Store"].map(ToOwned::to_owned).to_vec()
    }

    fn write(root: &Path, path: &str) {
        let at = root.join(path);
        fs::create_dir_all(at.parent().expect("a file has a folder")).expect("making folders");
        fs::write(at, "x").expect("writing a file");
    }

    fn repository(root: &Path, name: &str) {
        let folder = root.join(name);
        fs::create_dir_all(&folder).expect("making a repository folder");
        let made = Process::new("git")
            .args(["init", "-q"])
            .current_dir(&folder)
            .status()
            .expect("running git");
        assert!(made.success());
        fs::write(
            folder.join(".gitignore"),
            "secret.txt\ngenerated/\nnode_modules/\n",
        )
        .expect("ignoring");
        for path in [
            "src/main.rs",
            "secret.txt",
            "generated/out.js",
            "node_modules/m/i.js",
        ] {
            write(&folder, path);
        }
    }

    fn run(folder: &Path, show_hidden: bool, at_most: usize) -> (Option<i32>, Vec<String>) {
        let command = command_for_at_most(
            &folder.display().to_string(),
            &left_out(),
            show_hidden,
            at_most,
        );
        let args: Vec<&String> = command.args.iter().collect();
        let output = Process::new(&command.program)
            .args(args)
            .current_dir(&command.cwd)
            .output()
            .expect("running the listing");
        let lines = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(ToOwned::to_owned)
            .collect();
        (output.status.code(), lines)
    }

    fn shaped_like_a_services_folder() -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("a temporary folder");
        repository(root.path(), "Finance.Ui");
        repository(root.path(), "CaseSearch.Api");
        for path in [
            "notes.md",
            "docs/plan.md",
            "docs/node_modules/skipped.js",
            "scratch/bin/skipped.dll",
            "scratch/obj/skipped.o",
            ".hidden/x.txt",
            ".DS_Store",
        ] {
            write(root.path(), path);
        }
        root
    }

    #[test]
    fn a_folder_that_is_not_a_repository_lists_each_repository_by_what_git_ignores() {
        let root = shaped_like_a_services_folder();
        let (code, lines) = run(root.path(), false, FOUND_AT_MOST);
        assert_eq!(code, Some(0));
        assert_eq!(
            lines,
            [
                "CaseSearch.Api/src/main.rs",
                "Finance.Ui/src/main.rs",
                "docs/plan.md",
                "notes.md",
            ]
        );
    }

    #[test]
    fn hidden_files_come_back_when_they_are_shown_but_never_what_is_left_out() {
        let root = shaped_like_a_services_folder();
        let (_, lines) = run(root.path(), true, FOUND_AT_MOST);
        assert!(lines.contains(&".hidden/x.txt".to_owned()));
        assert!(lines.contains(&"Finance.Ui/.gitignore".to_owned()));
        assert!(!lines.iter().any(|line| line.contains(".DS_Store")));
        assert!(!lines.iter().any(|line| line.contains("secret.txt")));
        assert!(!lines.iter().any(|line| line.contains("node_modules")));
    }

    #[test]
    fn a_repository_lists_what_git_lists_and_nothing_it_ignores() {
        let root = tempfile::tempdir().expect("a temporary folder");
        repository(root.path(), "only");
        let (code, lines) = run(&root.path().join("only"), false, FOUND_AT_MOST);
        assert_eq!(code, Some(0));
        assert_eq!(lines, ["src/main.rs"]);
    }

    fn run_with(path: &str, folder: &Path) -> (Option<i32>, Vec<String>) {
        let command = command(&folder.display().to_string(), &left_out(), false);
        let output = Process::new(&command.program)
            .args(&command.args)
            .current_dir(&command.cwd)
            .env_clear()
            .env("PATH", path)
            .output()
            .expect("running the listing");
        let lines = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(ToOwned::to_owned)
            .collect();
        (output.status.code(), lines)
    }

    #[test]
    fn a_mac_without_apples_tools_lists_what_one_with_no_git_does() {
        let root = tempfile::tempdir().expect("a temporary folder");
        for path in ["notes.md", "api/main.rs"] {
            write(root.path(), path);
        }
        for folder in ["objects", "refs"] {
            fs::create_dir_all(root.path().join("api/.git").join(folder))
                .expect("making a repository");
        }
        fs::write(root.path().join("api/.git/HEAD"), "ref: refs/heads/main\n")
            .expect("making a repository");
        let programs = tempfile::tempdir().expect("a folder of programs");
        let no_git = mozaic_testing::path_without_git(programs.path());
        let no_tools = mozaic_testing::path_without_apples_tools(programs.path());
        let listed = (Some(0), vec!["notes.md".to_owned()]);
        assert_eq!(run_with(&no_git, root.path()), listed);
        assert_eq!(run_with(&no_tools, root.path()), listed);
    }

    #[test]
    fn a_listing_past_the_most_stops_with_the_too_many_code() {
        let root = shaped_like_a_services_folder();
        let (code, lines) = run(root.path(), false, 2);
        assert_eq!(code, Some(TOO_MANY));
        assert_eq!(lines.len(), 2);
    }
}
