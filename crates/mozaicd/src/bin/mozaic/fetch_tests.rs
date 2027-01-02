use std::os::unix::fs::PermissionsExt;

use tempfile::TempDir;

use super::*;

const REPO: &str = "https://github.com/kim/queue";
const LATEST: &str = "https://github.com/kim/queue/releases/latest/download/mozaic-extension.json";

struct GitHub {
    dir: TempDir,
    fetcher: Fetcher,
}

impl GitHub {
    fn answering(cases: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let curl = dir.path().join("curl");
        let asked = dir.path().join("asked");
        let cases: String = cases
            .iter()
            .map(|(url, does)| format!("'{url}') {does} ;;\n"))
            .collect();
        std::fs::write(
            &curl,
            format!(
                "#!/bin/sh\nprintf '%s' \"$*\" | tr '\\n' ' ' >> '{0}'\necho >> '{0}'\nfor url; do :; done\nanswer() {{ printf '\\nmozaic-answered %s %s\\n' \"$1\" \"$2\" >&2; }}\nmissing() {{ answer 404 ''; echo 'curl: (22) The requested URL returned error: 404' >&2; exit 22; }}\ncase \"$url\" in\n{cases}*) missing ;;\nesac\n",
                asked.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
        let most = |bytes| Most {
            bytes,
            time: Duration::from_secs(20),
        };
        GitHub {
            dir,
            fetcher: Fetcher {
                curl,
                description: most(64),
                archive: most(128),
            },
        }
    }

    fn release(&self, from: &str, rev: Option<&str>) -> Result<(String, Files), Stopped> {
        let (asked, files) = self.fetcher.release(from, rev)?;
        let Asked::Release { repo, tag } = asked else {
            panic!("{asked:?}");
        };
        assert_eq!(repo, REPO);
        Ok((tag, files))
    }

    fn asked(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("asked"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn of(tag: &str, file: &str) -> String {
    format!("{REPO}/releases/download/{tag}/{file}")
}

fn failed(stopped: Result<impl std::fmt::Debug, Stopped>) -> String {
    match stopped.unwrap_err() {
        Stopped::Failed(why) | Stopped::Unreached(why) => why,
        Stopped::NoRelease => panic!("it said there is no release"),
    }
}

#[test]
fn both_files_come_from_the_tag_the_latest_release_leads_to() {
    let github = GitHub::answering(&[
        (
            LATEST,
            &format!("answer 302 '{}'", of("v0.3.0", DESCRIPTION)),
        ),
        (
            &of("v0.3.0", DESCRIPTION),
            "printf described; answer 200 ''",
        ),
        (&of("v0.3.0", ARCHIVE), "printf archived; answer 200 ''"),
    ]);
    let (tag, files) = github.release(REPO, None).unwrap();
    assert_eq!(tag, "v0.3.0");
    assert_eq!(files.description, b"described");
    assert_eq!(files.archive, b"archived");
    let asked = github.asked();
    assert_eq!(asked.len(), 3);
    for line in &asked {
        assert!(line.starts_with("--disable --fail "), "{line}");
        assert!(
            line.contains("--proto =https --proto-redir =https"),
            "{line}"
        );
        assert!(line.contains("--max-time "), "{line}");
    }
    assert!(asked[0].contains(" --head ") && !asked[0].contains("--location"));
}

#[test]
fn a_tag_that_was_asked_for_is_the_one_fetched() {
    let github = GitHub::answering(&[
        (
            &of("nightly/v1%2Ba", DESCRIPTION),
            "printf a; answer 200 ''",
        ),
        (&of("nightly/v1%2Ba", ARCHIVE), "printf b; answer 200 ''"),
    ]);
    let ssh = "git@github.com:kim/queue.git";
    let (tag, _) = github.release(ssh, Some("nightly/v1+a")).unwrap();
    assert_eq!(tag, "nightly/v1+a");
    assert_eq!(github.asked().len(), 2);
}

#[test]
fn a_moved_repository_is_followed_to_its_tag() {
    let moved = LATEST.replace("kim/queue", "new/home");
    let there = of("v1%2B2", DESCRIPTION).replace("kim/queue", "new/home");
    let github = GitHub::answering(&[
        (LATEST, &format!("answer 301 '{moved}'")),
        (&moved, &format!("answer 302 '{there}'")),
        (&of("v1%2B2", DESCRIPTION), "printf a; answer 200 ''"),
        (&of("v1%2B2", ARCHIVE), "printf b; answer 200 ''"),
    ]);
    assert_eq!(github.release(REPO, None).unwrap().0, "v1+2");
}

#[test]
fn redirects_that_never_reach_a_release_or_leave_github_stop() {
    let round = GitHub::answering(&[(LATEST, &format!("answer 302 '{LATEST}'"))]);
    assert_eq!(
        failed(round.release(REPO, None)),
        format!("{LATEST} leads to no release after 5 redirects")
    );
    assert_eq!(round.asked().len(), 5);
    let away = "https://evil.example/kim/queue/releases/download/v1/mozaic-extension.json";
    let away = GitHub::answering(&[(LATEST, &format!("answer 302 '{away}'"))]);
    assert_eq!(
        failed(away.release(REPO, None)),
        format!("couldn't fetch {LATEST}: GitHub answered 302")
    );
    assert_eq!(away.asked().len(), 1);
}

#[test]
fn no_tag_reaches_another_address() {
    let github = GitHub::answering(&[(
        LATEST,
        &format!("answer 302 '{}'", of("v1%2F..%2F..%2Fx", DESCRIPTION)),
    )]);
    let refused = "a release's tag holds only letters, digits, and ._+/-, without ..";
    assert_eq!(
        failed(github.release(REPO, None)),
        format!("{REPO}'s release v1/../../x can't be installed: {refused}")
    );
    assert_eq!(github.asked().len(), 1);
    for tag in ["v1?x", "../x", "v1 2", "v1#", ""] {
        assert!(failed(github.release(REPO, Some(tag))).ends_with(refused));
    }
    assert_eq!(github.asked().len(), 1);
}

#[test]
fn what_has_no_release_to_consider_says_so() {
    let nothing = GitHub::answering(&[]);
    let no_archive = GitHub::answering(&[(&of("v1", DESCRIPTION), "printf a; answer 200 ''")]);
    let folder = nothing.dir.path().join("plain");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(DESCRIPTION), "{}").unwrap();
    for (github, from, rev) in [
        (&nothing, REPO, None),
        (&nothing, REPO, Some("v1")),
        (&no_archive, REPO, Some("v1")),
        (&nothing, "https://gitlab.com/kim/queue", None),
        (&nothing, folder.to_str().unwrap(), None),
        (&nothing, "/nowhere/at/all", None),
    ] {
        let said = github.fetcher.release(from, rev).unwrap_err();
        assert_eq!(said, Stopped::NoRelease, "{from}");
    }
    assert_eq!(nothing.asked().len(), 2);
}

#[test]
fn a_network_or_server_failure_is_never_taken_for_no_release() {
    let offline = "echo 'curl: (6) Could not resolve host: github.com' >&2; answer 000 ''; exit 6";
    let github = GitHub::answering(&[(LATEST, offline)]);
    assert_eq!(
        failed(github.release(REPO, None)),
        format!("couldn't fetch {LATEST}: curl: (6) Could not resolve host: github.com")
    );
    for at in [LATEST.to_owned(), of("v1", DESCRIPTION)] {
        let broken = GitHub::answering(&[(&at, "answer 503 ''; exit 22")]);
        let rev = (at != LATEST).then_some("v1");
        assert_eq!(
            failed(broken.release(REPO, rev)),
            format!("couldn't fetch {at}: GitHub answered 503")
        );
    }
    let cut = GitHub::answering(&[(
        &of("v1", DESCRIPTION),
        "printf half; answer 200 ''; echo 'curl: (18) transfer closed' >&2; exit 18",
    )]);
    assert!(failed(cut.release(REPO, Some("v1"))).ends_with("curl: (18) transfer closed"));
    let mut gone = GitHub::answering(&[]);
    gone.fetcher.curl = gone.dir.path().join("no-curl");
    assert!(failed(gone.release(REPO, None)).starts_with("couldn't fetch "));
}

#[test]
fn reading_stops_at_the_limit_and_curl_with_it() {
    let github = GitHub::answering(&[
        (
            &of("v1", DESCRIPTION),
            "while :; do printf 'more and more and more'; done",
        ),
        (&of("v1", ARCHIVE), "printf b; answer 200 ''"),
    ]);
    let (_, files) = github.release(REPO, Some("v1")).unwrap();
    assert_eq!(files.description.len(), 65);
}

#[test]
fn a_folder_with_both_files_works_in_place_of_an_address() {
    let github = GitHub::answering(&[]);
    let folder = github.dir.path().join("packed");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(DESCRIPTION), "described").unwrap();
    std::fs::write(folder.join(ARCHIVE), "a".repeat(500)).unwrap();
    let from = folder.to_str().unwrap();
    let real = folder.canonicalize().unwrap();
    let (asked, files) = github.fetcher.release(from, None).unwrap();
    assert_eq!(asked, Asked::Folder(real.clone()));
    assert_eq!(files.description, b"described");
    assert_eq!(files.archive.len(), 129);
    assert_eq!(
        failed(github.fetcher.release(from, Some("v1"))),
        format!(
            "{} is a folder, so there's no tag to choose there; leave out --rev",
            real.display()
        )
    );
    assert!(github.asked().is_empty());
}

#[test]
fn a_host_that_wasnt_reached_is_told_from_one_that_answered() {
    for (does, reached) in [
        ("answer 000 ''; exit 6", false),
        ("answer 000 ''; exit 7", false),
        ("answer 000 ''; exit 28", false),
        ("answer 000 ''; exit 35", false),
        ("answer 000 ''; exit 60", false),
        ("printf half; answer 200 ''; exit 56", false),
        ("printf half; answer 200 ''; exit 18", true),
        ("answer 503 ''; exit 22", true),
        ("answer 403 ''; exit 56", true),
    ] {
        let github = GitHub::answering(&[(&of("v1", DESCRIPTION), does)]);
        let stopped = github.fetcher.release(REPO, Some("v1")).unwrap_err();
        let unreached = matches!(stopped, Stopped::Unreached(_));
        assert_eq!(unreached, !reached, "{does}: {stopped:?}");
    }
    let mut gone = GitHub::answering(&[]);
    gone.fetcher.curl = gone.dir.path().join("no-curl");
    let stopped = gone.fetcher.release(REPO, None).unwrap_err();
    assert!(matches!(stopped, Stopped::Unreached(_)), "{stopped:?}");
}

#[test]
fn a_curl_that_hangs_is_stopped_at_the_limit_with_what_it_started() {
    let mut github = GitHub::answering(&[(LATEST, "sleep 20 & sleep 20")]);
    github.fetcher.description.time = Duration::from_millis(50);
    let started = Instant::now();
    assert_eq!(
        github.release(REPO, None).unwrap_err(),
        Stopped::Unreached(format!("couldn't fetch {LATEST}: it took too long"))
    );
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_description_is_read_without_its_archive() {
    let github = GitHub::answering(&[
        (
            LATEST,
            &format!("answer 302 '{}'", of("v0.3.0", DESCRIPTION)),
        ),
        (
            &of("v0.3.0", DESCRIPTION),
            "printf described; answer 200 ''",
        ),
    ]);
    let (asked, described) = github.fetcher.described_on_github(REPO, None).unwrap();
    assert_eq!(
        asked,
        Asked::Release {
            repo: REPO.to_owned(),
            tag: "v0.3.0".to_owned()
        }
    );
    assert_eq!(described, b"described");
    assert_eq!(github.asked().len(), 2);

    let folder = github.dir.path().join("packed");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(DESCRIPTION), "described").unwrap();
    assert_eq!(
        github.fetcher.described_in(&folder, None).unwrap_err(),
        Stopped::NoRelease
    );
    std::fs::write(folder.join(ARCHIVE), "archived").unwrap();
    let (asked, described) = github.fetcher.described_in(&folder, None).unwrap();
    assert_eq!(asked, Asked::Folder(folder.canonicalize().unwrap()));
    assert_eq!(described, b"described");
    assert_eq!(github.asked().len(), 2);
}
