use std::path::Path;

use mozaic_reactor::{Command, git};
use mozaic_ui::CodePlace;

use crate::finding;
use crate::mozaic_file::{FoundFile, FoundLine};

pub const MOST_PLACES: usize = 200;
pub const EACH_AT_MOST: usize = 20;
pub const NO_GIT: i32 = 4;

const LARGEST_SEARCHED: u64 = 1 << 20;
const SHOWN_AT_MOST: usize = 300;
const MORE: &str = "\u{1}more";

const SEARCH: &str = r#"
QUERY=$1; most=$2; each=$3; long=$4; LARGEST=$5; shift 5
export QUERY LARGEST
LC_ALL=C
export LC_ALL
git --version >/dev/null 2>&1 || exit 4
list_files "$@" | tr '\n' '\0' |
  xargs -0 sh -c 'for each; do set -- "$@" "./$each"; shift; done; [ $# -eq 0 ] || find "$@" -maxdepth 0 -type f -size -"$LARGEST"c -print0 2>/dev/null' sh |
  xargs -0 git --literal-pathspecs -c grep.column=false grep --no-index --no-color -I -n -i -F -m "$((each + 1))" --null -e "$QUERY" -- 2>/dev/null |
  tr '\000' '\t' |
  awk -v most="$most" -v each="$each" -v long="$long" '
BEGIN { FS = "\t"; wanted = tolower(ENVIRON["QUERY"]) }
$2 !~ /^[0-9]+$/ { next }
{
  if (++held[$1] > each) { cut = 1; next }
  if (++count > most) { cut = 1; exit }
  text = substr($0, length($1) + length($2) + 3)
  at = index(tolower(text), wanted)
  start = at > long / 3 ? at - int(long / 3) : 1
  print $1 "\t" $2 "\t" start "\t" substr(text, start, long)
}
END { if (cut) print "\001more" }'
exit 0
"#;

pub struct Found {
    pub places: Vec<CodePlace>,
    pub cut: bool,
}

pub fn command(folder: &str, query: &str, left_out: &[String], show_hidden: bool) -> Command {
    let script = format!(
        "list_files() {{\n{}\n}}\n{SEARCH}",
        finding::listing_script()
    );
    let limits = [
        query.to_owned(),
        MOST_PLACES.to_string(),
        EACH_AT_MOST.to_string(),
        SHOWN_AT_MOST.to_string(),
        LARGEST_SEARCHED.to_string(),
    ];
    let listed = finding::listing_args(finding::FOUND_AT_MOST, show_hidden, left_out);
    let args: Vec<&str> = limits.iter().chain(&listed).map(String::as_str).collect();
    git::command(&script, &args, folder)
}

fn units(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

fn place(folder: &str, query: &str, line: &str) -> Option<CodePlace> {
    let mut parts = line.splitn(4, '\t');
    let path = parts.next()?;
    let number = parts.next()?.parse().ok()?;
    let start: usize = parts.next()?.parse().ok()?;
    let shown = parts.next()?.trim_end_matches('\r');
    let text = if start > 1 {
        format!("…{shown}")
    } else {
        shown.to_owned()
    };
    let found = text.to_ascii_lowercase().find(&query.to_ascii_lowercase());
    let (from, to) = found.map_or((0, 0), |at| (at, at + query.len()));
    let column = units(text.get(..from)?) + 1;
    let end = column + units(text.get(from..to)?);
    let path = Path::new(folder).join(path.strip_prefix("./").unwrap_or(path));
    Some(CodePlace {
        path: path.display().to_string(),
        line: number,
        column,
        end,
        text,
    })
}

pub fn by_file(places: Vec<CodePlace>) -> Vec<FoundFile> {
    let mut files: Vec<FoundFile> = Vec::new();
    for place in places {
        let CodePlace {
            path,
            line,
            column,
            end,
            text,
        } = place;
        let found = FoundLine {
            line,
            column,
            end,
            text,
        };
        match files.last_mut() {
            Some(file) if file.path == path => file.lines.push(found),
            _ => files.push(FoundFile {
                path,
                lines: vec![found],
            }),
        }
    }
    files
}

pub fn parsed(folder: &str, query: &str, output: &[u8]) -> Found {
    let output = String::from_utf8_lossy(output);
    let cut = output.lines().any(|line| line == MORE);
    let places = output
        .split('\n')
        .filter_map(|line| place(folder, query, line))
        .collect();
    Found { places, cut }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command as Process;

    use super::*;

    fn write(root: &Path, path: &str, body: &[u8]) {
        let at = root.join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, body).unwrap();
    }

    fn git_init(root: &Path) {
        let made = Process::new("git")
            .args(["init", "-q"])
            .current_dir(root)
            .status()
            .unwrap();
        assert!(made.success());
    }

    fn found(root: &Path, query: &str) -> Found {
        let folder = root.display().to_string();
        let command = command(&folder, query, &[".git".to_owned()], false);
        let output = Process::new(&command.program)
            .args(&command.args)
            .current_dir(&command.cwd)
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output);
        parsed(&folder, query, &output.stdout)
    }

    fn places(found: &Found) -> Vec<(String, u32)> {
        found
            .places
            .iter()
            .map(|place| {
                let name = Path::new(&place.path).file_name().unwrap();
                (name.to_string_lossy().into_owned(), place.line)
            })
            .collect()
    }

    fn at(name: &str, line: u32) -> (String, u32) {
        (name.to_owned(), line)
    }

    #[test]
    fn a_repository_is_searched_without_what_git_ignores_binaries_or_huge_files() {
        let root = tempfile::tempdir().unwrap();
        git_init(root.path());
        write(root.path(), ".gitignore", b"ignored.txt\n");
        write(root.path(), "src/a.ts", b"one\n  const Total = total()\n");
        write(root.path(), "ignored.txt", b"total\n");
        write(root.path(), "image.bin", b"\0\0total\0");
        write(root.path(), "huge.log", &b"total\n".repeat(200_000));
        write(root.path(), ".hidden", b"total\n");
        std::os::unix::fs::symlink("ignored.txt", root.path().join("link")).unwrap();
        let found = found(root.path(), "total");
        assert_eq!(places(&found), [at("a.ts", 2)]);
        assert!(!found.cut);
        let place = &found.places[0];
        assert_eq!(
            place.path,
            root.path().join("src/a.ts").display().to_string()
        );
        assert_eq!(place.text, "  const Total = total()");
        assert_eq!((place.column, place.end), (9, 14));
    }

    #[test]
    fn a_folder_that_is_not_a_repository_is_searched_too() {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), "notes/a b.md", "é total\n".as_bytes());
        write(root.path(), "-v", b"total\n");
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        git_init(&repo);
        write(&repo, ".gitignore", b"out/\n");
        write(&repo, "out/b.js", b"total\n");
        write(&repo, "c.js", b"total\n");
        let found = found(root.path(), "total");
        assert_eq!(
            places(&found),
            [at("-v", 1), at("a b.md", 1), at("c.js", 1)]
        );
        assert_eq!((found.places[1].column, found.places[1].end), (3, 8));
    }

    #[test]
    fn a_mac_without_apples_tools_says_searching_needs_git() {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), "a.txt", b"total\n");
        let programs = tempfile::tempdir().unwrap();
        for path in [
            mozaic_testing::path_without_git(programs.path()),
            mozaic_testing::path_without_apples_tools(programs.path()),
        ] {
            let folder = root.path().display().to_string();
            let command = command(&folder, "total", &[".git".to_owned()], false);
            let output = Process::new(&command.program)
                .args(&command.args)
                .current_dir(&command.cwd)
                .env_clear()
                .env("PATH", path)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(NO_GIT));
            assert!(output.stdout.is_empty());
        }
    }

    #[test]
    fn what_you_type_is_only_ever_text_to_find() {
        let root = tempfile::tempdir().unwrap();
        let odd = [
            "-v",
            "--help",
            "$(touch made)",
            "`touch made`",
            "'; touch made; '",
            "a.*b",
            "back\\nslash",
        ];
        write(root.path(), "odd.txt", odd.join("\n").as_bytes());
        for (line, query) in odd.iter().enumerate() {
            let found = found(root.path(), query);
            assert_eq!(places(&found), [at("odd.txt", line as u32 + 1)], "{query}");
        }
        assert!(!root.path().join("made").exists());
    }

    #[test]
    fn an_empty_folder_finds_nothing() {
        let root = tempfile::tempdir().unwrap();
        assert!(found(root.path(), "anything").places.is_empty());
    }

    #[test]
    fn results_past_the_most_are_cut_and_say_so() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "many.txt",
            &b"total\n".repeat(EACH_AT_MOST + 1),
        );
        let one = found(root.path(), "total");
        assert_eq!(one.places.len(), EACH_AT_MOST);
        assert!(one.cut);
        for file in 0..MOST_PLACES / EACH_AT_MOST + 1 {
            write(
                root.path(),
                &format!("{file:02}.txt"),
                &b"sum\n".repeat(EACH_AT_MOST),
            );
        }
        let all = found(root.path(), "sum");
        assert_eq!(all.places.len(), MOST_PLACES);
        assert!(all.cut);
    }

    #[test]
    fn a_long_line_is_shown_around_its_match() {
        let root = tempfile::tempdir().unwrap();
        let line = format!("{}needle{}", "a".repeat(5_000), "b".repeat(5_000));
        write(root.path(), "min.js", line.as_bytes());
        let found = found(root.path(), "needle");
        let place = &found.places[0];
        assert!(place.text.starts_with('…') && place.text.chars().count() < 400);
        let units: Vec<u16> = place.text.encode_utf16().collect();
        let marked = &units[place.column as usize - 1..place.end as usize - 1];
        assert_eq!(String::from_utf16_lossy(marked), "needle");
    }
}
