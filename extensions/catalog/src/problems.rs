use std::path::Path;

use crate::folder;

const UNLOADED: &str = "your extension in ";
const DIDNT_LOAD: &str = " didn't load: ";
const NOT_BUILT: &str = " isn't built yet: ";
const BROKEN: &str = ":broken:";
const OUT_OF_RANGE: &str = "it works with ";
const TAKES_IT_AWAY: &str = " takes it away";
const MISNAMED: &str = ", but its folder is named for another package";
const BAD_USES: &str = "mozaic.toml's [uses]";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    DidntLoad,
    NeverRuns,
    TurnedOff,
    AnotherRuns,
    TurningOff,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unloaded {
    pub kind: Kind,
    pub name: String,
    pub folder: String,
    pub pkg: String,
    pub reason: String,
    pub said: String,
}

impl Unloaded {
    pub fn downloaded(&self) -> bool {
        folder::downloaded(&self.folder)
    }

    pub fn key(&self) -> String {
        key(&self.folder, &self.name)
    }

    pub fn title(&self) -> String {
        let name = &self.name;
        match self.kind {
            Kind::DidntLoad | Kind::NeverRuns => format!("{name} didn't load"),
            Kind::TurnedOff => format!("{name} is turned off"),
            Kind::AnotherRuns => format!("Your copy of {name} is turned off"),
            Kind::TurningOff => format!("{name} turns off when Mozaic restarts"),
        }
    }

    pub fn badge(&self) -> &'static str {
        match self.kind {
            Kind::DidntLoad | Kind::NeverRuns => "Didn't load",
            Kind::TurnedOff | Kind::AnotherRuns => "Turned off",
            Kind::TurningOff => "Turning off",
        }
    }
}

fn key(folder: &str, name: &str) -> String {
    if folder::downloaded(folder) {
        format!("installed/{name}")
    } else {
        name.to_owned()
    }
}

pub fn broken_name(pkg: &str) -> Option<&str> {
    pkg.strip_prefix(BROKEN)
}

const OTHER_MOZAIC: &str = "built for a different Mozaic";
const NO_FOLDS: &str = "folds facts but has no folds.wasm";
const BAD_WASM: &str = "wasm";

const REASONS: &[(&str, &str)] = &[
    (
        "its reactor couldn't start: ",
        "Its new build couldn't start, so the version before it stays.",
    ),
    (
        OTHER_MOZAIC,
        "It was built for a different Mozaic; build it again, or update it.",
    ),
    (
        "should hold the extension's one package, but it has 0 .wit files",
        "Its wit folder has no .wit files; it should hold the extension's one package.",
    ),
    (
        "should hold the extension's one package, but it has",
        "Its wit folder has more than one .wit file; it should hold the extension's one package.",
    ),
    (
        "/wit: No such file or directory",
        "It has no wit folder; it should hold the extension's one package.",
    ),
    (
        NO_FOLDS,
        "It records facts but hasn't been built; run mozaic build on its folder.",
    ),
    (
        "isn't a query that replies with Mozaic's section content",
        "A section in its mozaic.toml names a query that doesn't answer with page content.",
    ),
    (
        "with `here = true`",
        "A section with here = true needs its query to take one argument, here.",
    ),
    (
        "its badge",
        "A section's badge in its mozaic.toml names a query that doesn't answer with a count.",
    ),
    (
        "its status",
        "A section's status in its mozaic.toml names a query that doesn't answer with an item.",
    ),
    (
        "isn't a query or request in",
        "A [[tool]] in its mozaic.toml names something its WIT doesn't have.",
    ),
    (
        "'s not-tools:",
        "Its not-tools list in mozaic.toml names something its WIT doesn't have.",
    ),
    (
        "has `[settings]`, but its WIT has no `interface settings`",
        "Its mozaic.toml has settings, but its WIT has no settings interface.",
    ),
    (
        "mozaic.toml settings:",
        "A setting's default in its mozaic.toml doesn't fit its WIT.",
    ),
    (
        "[[command]]",
        "A [[command]] in its mozaic.toml isn't set up right.",
    ),
    (
        "[[preset]]",
        "A [[preset]] in its mozaic.toml names a setting that doesn't fit.",
    ),
    ("[[", "A table in its mozaic.toml isn't set up right."),
    (
        "not found",
        "Its WIT uses a package that isn't installed at that version.",
    ),
    (
        BAD_WASM,
        "Its built wasm won't start; build it again with mozaic build.",
    ),
];

const DOWNLOADED_REASONS: &[(&str, &str)] = &[
    (
        OTHER_MOZAIC,
        "It was built for a different Mozaic; update it.",
    ),
    (
        NO_FOLDS,
        "Its built files aren't all there; update it, or remove it and add it again.",
    ),
    (
        BAD_WASM,
        "Its built wasm won't start; update it, or remove it and add it again.",
    ),
];

const RUNS_NOW: &[(&str, Kind, &str)] = &[
    (
        "; the one that came with Mozaic runs instead",
        Kind::AnotherRuns,
        " The one that came with Mozaic runs instead.",
    ),
    (
        "; the download under it runs instead",
        Kind::AnotherRuns,
        " The download under it runs instead.",
    ),
    (
        "; it keeps running as it was until Mozaic restarts",
        Kind::TurningOff,
        " It keeps running as it was until Mozaic restarts.",
    ),
];

fn turned_off(rest: &str) -> Option<(Kind, String)> {
    let works_with = rest.strip_prefix(OUT_OF_RANGE)?;
    let (kind, works_with, runs_now) = RUNS_NOW
        .iter()
        .find_map(|(ending, kind, said)| Some((*kind, works_with.strip_suffix(ending)?, *said)))
        .unwrap_or((Kind::TurnedOff, works_with, ""));
    Some((kind, format!("It works with {works_with}.{runs_now}")))
}

fn plain(folder: &str, rest: &str, built: bool) -> (Kind, String) {
    if !built {
        let said = format!("It hasn't been built yet. Build it with `mozaic build {folder}`.");
        return (Kind::DidntLoad, said);
    }
    let download = folder::downloaded(folder);
    let never = download.then(|| never_runs(rest)).flatten();
    never
        .map(|said| (Kind::NeverRuns, said))
        .or_else(|| turned_off(rest))
        .unwrap_or_else(|| (Kind::DidntLoad, broken(rest, download)))
}

fn never_runs(rest: &str) -> Option<String> {
    if rest.ends_with(MISNAMED) {
        return rest
            .strip_prefix("it holds ")
            .map(|held| format!("It holds {held}."));
    }
    let (shipped, command) = rest.strip_suffix(TAKES_IT_AWAY)?.split_once("; ")?;
    Some(format!("{shipped}. `{command}`{TAKES_IT_AWAY}."))
}

fn broken(rest: &str, download: bool) -> String {
    if rest.starts_with(BAD_USES) {
        return rest.to_owned();
    }
    REASONS
        .iter()
        .find(|(marker, _)| rest.contains(marker))
        .map(|reason| downloaded_reason(reason, download))
        .map_or_else(|| rest.to_owned(), |(_, said)| (*said).to_owned())
}

fn downloaded_reason(
    reason: &'static (&'static str, &'static str),
    download: bool,
) -> &'static (&'static str, &'static str) {
    DOWNLOADED_REASONS
        .iter()
        .find(|(marker, _)| download && *marker == reason.0)
        .unwrap_or(reason)
}

const STOP_REASONS: &[(&str, &str)] = &[
    ("it couldn't start: ", "It couldn't start."),
    (
        "couldn't start again",
        "It crashed, and then couldn't start again.",
    ),
    (
        "times within",
        "It crashed too many times in a few minutes, so Mozaic stopped it.",
    ),
    (
        "ran out of fuel",
        "It used more work than Mozaic lets it do in one go.",
    ),
];

pub fn stop_reason(reason: &str) -> String {
    STOP_REASONS
        .iter()
        .find(|(marker, _)| reason.contains(marker))
        .map_or_else(|| reason.to_owned(), |(_, said)| (*said).to_owned())
}

pub fn stop_said(pkg: &str, reason: &str) -> String {
    format!("{pkg} stopped: {reason}")
}

pub fn stop_name(pkg: &str) -> &str {
    pkg.rsplit(':').next().unwrap_or(pkg)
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
    let (kind, reason) = plain(folder, because, built);
    Some(Unloaded {
        kind,
        pkg: format!("{BROKEN}{}", key(folder, &name)),
        reason,
        folder: folder.to_owned(),
        said: line.to_owned(),
        name,
    })
}

pub fn read(lines: &[String]) -> Vec<Unloaded> {
    let mut found: Vec<Unloaded> = lines.iter().filter_map(|line| read_line(line)).collect();
    found.sort_by(|a, b| (&a.name, !a.downloaded()).cmp(&(&b.name, !b.downloaded())));
    found.dedup_by(|a, b| folder::same(&a.folder, &b.folder));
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
        assert_eq!(found[1].reason, "parsing mozaic.toml: bad key");
    }

    #[test]
    fn each_error_the_daemon_can_give_a_load_reads_as_one_plain_sentence() {
        let said = |reason: &str| {
            read(&lines(&[&format!(
                "your extension in /me/extensions/q didn't load: {reason}"
            )]))
            .remove(0)
            .reason
        };
        let cases = [
            (
                "/q/wit should hold the extension's one package, but it has 2 .wit files",
                "Its wit folder has more than one .wit file; it should hold the extension's one package.",
            ),
            (
                "reading /q/wit: No such file or directory (os error 2)",
                "It has no wit folder; it should hold the extension's one package.",
            ),
            (
                "t:q folds facts but has no folds.wasm: run mozaic build /q",
                "It records facts but hasn't been built; run mozaic build on its folder.",
            ),
            (
                "t:q's section `x`: `t:q/y` isn't a query that replies with Mozaic's section content (`mozaic:ui`)",
                "A section in its mozaic.toml names a query that doesn't answer with page content.",
            ),
            (
                "t:q's tool `z` isn't a query or request in t:q's WIT",
                "A [[tool]] in its mozaic.toml names something its WIT doesn't have.",
            ),
            (
                "t:q's [[command]] `c`: no keys",
                "A [[command]] in its mozaic.toml isn't set up right.",
            ),
            (
                "t:q's [[viewer]]: bad",
                "A table in its mozaic.toml isn't set up right.",
            ),
            (
                "t:q's mozaic.toml has `[settings]`, but its WIT has no `interface settings`",
                "Its mozaic.toml has settings, but its WIT has no settings interface.",
            ),
            (
                "package 't:shell@0.5.0' not found",
                "Its WIT uses a package that isn't installed at that version.",
            ),
        ];
        for (reason, plain) in cases {
            assert_eq!(said(reason), plain, "{reason}");
        }
        for reason in [
            "its reactor was built for a different Mozaic: component imports instance `mozaic:reactor/host@0.1.0`, but a matching implementation was not found in the linker: instance export `kill` has the wrong type",
            "its folds were built for a different Mozaic: no export `apply` found",
            "its folds were built for a different Mozaic: the wasm exports no `apply`",
        ] {
            assert_eq!(
                said(reason),
                "It was built for a different Mozaic; build it again, or update it.",
                "{reason}"
            );
        }
        for reason in [
            "creating /q: File exists (os error 17)",
            "it wasn't ready within 10 seconds",
            "ran out of fuel in wasm built for a different Mozaic",
        ] {
            assert_eq!(
                said(&format!(
                    "its reactor couldn't start: {reason}; the version before it stays"
                )),
                "Its new build couldn't start, so the version before it stays.",
                "{reason}"
            );
        }
        assert_eq!(said("something new went wrong"), "something new went wrong");
    }

    #[test]
    fn an_extension_out_of_range_is_turned_off_and_says_what_runs_now() {
        let read_one = |reason: &str| {
            read(&lines(&[&format!(
                "your extension in /me/extensions/queue didn't load: {reason}"
            )]))
            .remove(0)
        };
        let cases = [
            (
                "it works with me:wasm-tools >=0.13, <0.15, and 0.15.0 is running",
                "queue is turned off",
                "It works with me:wasm-tools >=0.13, <0.15, and 0.15.0 is running.",
            ),
            (
                "it works with me:wasm-tools >=0.13, which isn't running",
                "queue is turned off",
                "It works with me:wasm-tools >=0.13, which isn't running.",
            ),
            (
                "it works with Mozaic >=0.3, and this is Mozaic 0.2.0",
                "queue is turned off",
                "It works with Mozaic >=0.3, and this is Mozaic 0.2.0.",
            ),
            (
                "it works with me:wasm-tools <0.15, and 0.15.0 is running; the one that came with Mozaic runs instead",
                "Your copy of queue is turned off",
                "It works with me:wasm-tools <0.15, and 0.15.0 is running. The one that came with Mozaic runs instead.",
            ),
            (
                "it works with me:wasm-tools <0.15, and 0.15.0 is running; the download under it runs instead",
                "Your copy of queue is turned off",
                "It works with me:wasm-tools <0.15, and 0.15.0 is running. The download under it runs instead.",
            ),
            (
                "it works with me:wasm-tools <0.15, and 0.15.0 is running; it keeps running as it was until Mozaic restarts",
                "queue turns off when Mozaic restarts",
                "It works with me:wasm-tools <0.15, and 0.15.0 is running. It keeps running as it was until Mozaic restarts.",
            ),
        ];
        for (reason, title, plain) in cases {
            let found = read_one(reason);
            assert_eq!(found.title(), title, "{reason}");
            assert_eq!(found.reason, plain, "{reason}");
            assert!(found.said.ends_with(reason), "{}", found.said);
        }
    }

    fn download(reason: &str) -> Unloaded {
        read(&lines(&[&format!(
            "your extension in /data/installed/kim-wasm-tools didn't load: {reason}"
        )]))
        .remove(0)
    }

    #[test]
    fn a_download_that_can_never_run_says_why_whatever_its_package_is_called() {
        let cases = [
            (
                "Mozaic ships kim:wasm-tools now, so this download is off; mozaic ext remove kim:wasm-tools takes it away",
                "Mozaic ships kim:wasm-tools now, so this download is off. `mozaic ext remove kim:wasm-tools` takes it away.",
            ),
            (
                "it holds kim:wasm-tools, but its folder is named for another package",
                "It holds kim:wasm-tools, but its folder is named for another package.",
            ),
        ];
        for (reason, plain) in cases {
            let found = download(reason);
            assert_eq!(found.title(), "kim-wasm-tools didn't load");
            assert_eq!(found.badge(), "Didn't load");
            assert_eq!(found.reason, plain);
        }
    }

    #[test]
    fn a_download_is_never_said_to_need_a_build_here() {
        for (reason, plain) in [
            (
                "its folds were built for a different Mozaic: no export `apply` found",
                "It was built for a different Mozaic; update it.",
            ),
            (
                "kim:x folds facts but has no folds.wasm: run mozaic build /data/installed/kim-x",
                "Its built files aren't all there; update it, or remove it and add it again.",
            ),
            (
                "parsing wasm: bad magic number",
                "Its built wasm won't start; update it, or remove it and add it again.",
            ),
        ] {
            assert_eq!(download(reason).reason, plain, "{reason}");
        }
    }

    #[test]
    fn a_download_and_a_folder_of_yours_with_one_name_are_both_listed() {
        let yours = "your extension in /me/extensions/kim-git didn't load: one";
        let theirs = "your extension in /data/installed/kim-git didn't load: two";
        let found = read(&lines(&[yours, theirs, theirs]));
        let keys: Vec<&str> = found.iter().map(|each| each.pkg.as_str()).collect();
        assert_eq!(keys, [":broken:installed/kim-git", ":broken:kim-git"]);
    }

    #[test]
    fn a_range_that_cant_be_read_didnt_load_and_keeps_its_words() {
        for reason in [
            r#"mozaic.toml's [uses]: "me:wasm-tools" = "0.13+" isn't a range of versions, such as ">=0.13, <0.15""#,
            r#"mozaic.toml's [uses]: "wasm-tools" isn't a package name, such as "mozaic:agent""#,
        ] {
            let found = read(&lines(&[&format!(
                "your extension in /me/extensions/queue didn't load: {reason}"
            )]))
            .remove(0);
            assert_eq!(found.title(), "queue didn't load");
            assert_eq!(found.reason, reason);
        }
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

    #[test]
    fn a_stop_reads_as_one_plain_sentence_and_keeps_the_daemons_line() {
        assert_eq!(
            stop_reason("it crashed (ran out of fuel) and couldn't start again: no memory"),
            "It crashed, and then couldn't start again."
        );
        assert_eq!(
            stop_reason(
                "it crashed 3 times within 5 minutes, so it stays stopped. The last crash: x"
            ),
            "It crashed too many times in a few minutes, so Mozaic stopped it."
        );
        assert_eq!(
            stop_reason("ran out of fuel: its budget comes from your settings"),
            "It used more work than Mozaic lets it do in one go."
        );
        for reason in [
            "creating /q: File exists (os error 17)",
            "the wasm ran out of fuel",
        ] {
            assert_eq!(
                stop_reason(&format!("it couldn't start: {reason}")),
                "It couldn't start.",
                "{reason}"
            );
        }
        assert_eq!(stop_reason("something new"), "something new");
        assert_eq!(
            stop_said("mozaic:git", "out of fuel"),
            "mozaic:git stopped: out of fuel"
        );
        assert_eq!(stop_name("mozaic:git"), "git");
    }
}
