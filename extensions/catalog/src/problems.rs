use std::path::Path;

const UNLOADED: &str = "your extension in ";
const DIDNT_LOAD: &str = " didn't load: ";
const NOT_BUILT: &str = " isn't built yet: ";
const BROKEN: &str = ":broken:";
const NO_WIT: &str = "0 .wit files";

#[derive(Clone, Debug, PartialEq)]
pub struct Unloaded {
    pub name: String,
    pub folder: String,
    pub pkg: String,
    pub reason: String,
    pub said: String,
}

impl Unloaded {
    pub fn title(&self) -> String {
        format!("{} didn't load", self.name)
    }
}

pub fn broken_name(pkg: &str) -> Option<&str> {
    pkg.strip_prefix(BROKEN)
}

fn plain(folder: &str, rest: &str, built: bool) -> String {
    if !built {
        return format!("It hasn't been built yet. Build it with `mozaic build {folder}`.");
    }
    if rest.contains(NO_WIT) {
        return "Its wit folder has no .wit files; it should hold the extension's one package."
            .to_owned();
    }
    let mut letters = rest.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}", first.to_uppercase(), letters.as_str())
    })
}

fn read_line(line: &str) -> Option<Unloaded> {
    let rest = line.strip_prefix(UNLOADED)?;
    let (folder, because, built) = match rest.split_once(DIDNT_LOAD) {
        Some((folder, because)) => (folder, because, true),
        None => {
            let (folder, because) = rest.split_once(NOT_BUILT)?;
            (folder, because, false)
        }
    };
    let name = Path::new(folder).file_name()?.to_str()?.to_owned();
    Some(Unloaded {
        pkg: format!("{BROKEN}{name}"),
        reason: plain(folder, because, built),
        folder: folder.to_owned(),
        said: line.to_owned(),
        name,
    })
}

pub fn read(lines: &[String]) -> Vec<Unloaded> {
    let mut found: Vec<Unloaded> = lines.iter().filter_map(|line| read_line(line)).collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found.dedup_by(|a, b| a.name == b.name);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(all: &[&str]) -> Vec<String> {
        all.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn a_line_about_a_failed_load_names_the_extension_and_says_why_in_plain_words() {
        let said = "your extension in /me/extensions/queue didn't load: /me/extensions/queue/wit should hold the extension's one package, but it has 0 .wit files";
        let found = read(&lines(&[said]));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "queue");
        assert_eq!(found[0].folder, "/me/extensions/queue");
        assert_eq!(found[0].pkg, ":broken:queue");
        assert_eq!(found[0].title(), "queue didn't load");
        assert_eq!(
            found[0].reason,
            "Its wit folder has no .wit files; it should hold the extension's one package."
        );
        assert_eq!(found[0].said, said);
    }

    #[test]
    fn an_unbuilt_extension_says_how_to_build_it_and_any_other_reason_is_kept_whole() {
        let found = read(&lines(&[
            "your extension in /me/extensions/a isn't built yet: run mozaic build /me/extensions/a",
            "your extension in /me/extensions/b didn't load: parsing mozaic.toml: bad key",
        ]));
        assert_eq!(
            found[0].reason,
            "It hasn't been built yet. Build it with `mozaic build /me/extensions/a`."
        );
        assert_eq!(found[1].reason, "Parsing mozaic.toml: bad key");
    }

    #[test]
    fn lines_about_anything_else_are_left_out_and_one_extension_is_listed_once() {
        let found = read(&lines(&[
            "/a/x and /b/x both hold t:x, so only the first loads",
            "your extension in /me/extensions/q didn't load: one",
            "your extension in /me/extensions/q didn't load: two",
        ]));
        assert_eq!(found.len(), 1);
        assert_eq!(broken_name(&found[0].pkg), Some("q"));
    }
}
