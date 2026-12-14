use std::io::ErrorKind;
use std::path::Path;
use std::time::UNIX_EPOCH;

const LONGEST_NAME: usize = 60;
const BULLETS: [&str; 3] = ["- ", "* ", "+ "];
const BOXES: [&str; 3] = ["[ ] ", "[x] ", "[X] "];
const NUMBER_ENDS: [&str; 2] = [". ", ") "];
const BARE: [&str; 6] = ["-", "*", "+", "[ ]", "[x]", "[X]"];

pub fn folder(setting: &str, home: &str) -> Result<String, String> {
    let chosen = setting.trim();
    let folder = match chosen {
        "~" => home.to_owned(),
        _ => chosen
            .strip_prefix("~/")
            .map_or_else(|| chosen.to_owned(), |rest| format!("{home}/{rest}")),
    };
    if folder.starts_with('/') {
        Ok(folder.trim_end_matches('/').to_owned())
    } else {
        Err(format!("“{chosen}” isn't a full path for sticky notes"))
    }
}

pub fn palette(color: &str) -> Result<(), String> {
    if crate::COLORS.contains(&color) {
        Ok(())
    } else {
        Err(format!("“{color}” isn't a palette color"))
    }
}

pub fn note_file(folder: &str, at: u64) -> String {
    format!("{folder}/sticky-{at}.md")
}

pub fn made(path: &str) -> Result<(), String> {
    let file = Path::new(path);
    if !file.is_absolute() {
        return Err(format!("“{path}” isn't a full path"));
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("couldn't make {}: {error}", folder.display()))?;
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
    {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(format!("couldn't make {path}: {error}")),
    }
}

pub fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("couldn't read {path}: {error}"))
}

pub fn modified(path: &str) -> Result<u64, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("couldn't read {path}: {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{path} isn't a file"));
    }
    Ok(metadata
        .modified()
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |at| u64::try_from(at.as_millis()).unwrap_or(u64::MAX)))
}

fn bulleted(line: &str) -> Option<&str> {
    BULLETS.iter().find_map(|bullet| line.strip_prefix(bullet))
}

fn numbered(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
    if rest.len() == line.len() {
        return None;
    }
    NUMBER_ENDS.iter().find_map(|end| rest.strip_prefix(end))
}

fn unmarked(line: &str) -> &str {
    let line = line.trim_start().trim_start_matches('#').trim_start();
    let line = bulleted(line).or_else(|| numbered(line)).unwrap_or(line);
    let line = BOXES
        .iter()
        .find_map(|tick| line.strip_prefix(tick))
        .unwrap_or(line)
        .trim();
    if BARE.contains(&line) { "" } else { line }
}

pub fn first_line(text: &str) -> String {
    text.lines()
        .map(unmarked)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(LONGEST_NAME).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticky_notes_go_in_the_folder_you_chose_with_a_home_relative_one_taken_from_home() {
        assert_eq!(
            folder("~/Notes/Stickies", "/Users/me"),
            Ok("/Users/me/Notes/Stickies".to_owned())
        );
        assert_eq!(folder("~", "/Users/me"), Ok("/Users/me".to_owned()));
        assert_eq!(
            folder(" /tmp/notes/ ", "/Users/me"),
            Ok("/tmp/notes".to_owned())
        );
        assert!(folder("notes", "/Users/me").is_err());
        assert_eq!(
            note_file("/Users/me/Notes/Stickies", 1_765_480_000_000),
            "/Users/me/Notes/Stickies/sticky-1765480000000.md"
        );
    }

    #[test]
    fn a_note_takes_only_a_palette_color() {
        assert_eq!(palette("green"), Ok(()));
        assert!(palette("chartreuse").is_err());
        assert!(palette("").is_err());
    }

    #[test]
    fn a_note_is_named_for_its_first_words_without_their_list_marker() {
        assert_eq!(first_line("- milk\n- eggs\n"), "milk");
        assert_eq!(first_line("\n\n  * [ ] call the bank"), "call the bank");
        assert_eq!(first_line("12. twelfth"), "twelfth");
        assert_eq!(first_line("## Plan\n- one"), "Plan");
        assert_eq!(
            first_line("- \n-\n- [ ]\n2025 was a year"),
            "2025 was a year"
        );
        assert_eq!(first_line(""), "");
        assert_eq!(first_line(&"a".repeat(100)).len(), LONGEST_NAME);
    }

    #[test]
    fn making_a_note_makes_its_folder_and_keeps_a_file_that_is_already_there() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("Notes/Stickies/sticky-1.md");
        let path = path.to_str().unwrap();
        made(path).unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), "");
        std::fs::write(path, "- kept").unwrap();
        made(path).unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), "- kept");
        assert!(made("relative.md").is_err());
    }
}
