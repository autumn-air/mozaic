use std::os::unix::fs::PermissionsExt;
use std::sync::{Condvar, Mutex};

use serde_json::json;

use super::*;
use crate::downloads::{self, snapshot};
use crate::package::{ARCHIVE, DESCRIPTION, Held};
use crate::prebuilt::tests::{COMMIT, Home, REPO, WIT, home, queue};
use crate::share::PINNED;
use crate::updating::tests as updates;

const QUEUE: &str = "kim:queue";
const LATEST: &str = "https://github.com/kim/queue/releases/latest/download/mozaic-extension.json";
const TAGGED: &str = "https://github.com/kim/queue/releases/download/v0.4.0/mozaic-extension.json";
const ON_GITHUB: &str = "https://github.com/kim/pr-watch";
const HOUR: Duration = Duration::from_secs(60 * 60);

struct Outside {
    dir: tempfile::TempDir,
    program: PathBuf,
}

fn stand_in(script: &str) -> Outside {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("program");
    let asked = dir.path().join("asked");
    let text = format!(
        "#!/bin/sh\nprintf '%s' \"$*\" | tr '\\n' ' ' >> '{0}'\necho >> '{0}'\n{script}\n",
        asked.display()
    );
    std::fs::write(&program, text).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Outside { dir, program }
}

impl Outside {
    fn asked(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("asked"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn nobody() -> Outside {
    stand_in("echo 'nothing should be asked' >&2; exit 1")
}

fn looking<'a>(paths: &'a Paths, curl: &'a Path, git: &'a Path) -> Looking<'a> {
    Looking {
        paths,
        curl,
        git,
        limit: LIMIT,
        local: false,
        on_disk: OnDisk::read(paths, None).unwrap(),
    }
}

fn only(looking: &Looking<'_>) -> Entry {
    let (found, _) = theirs(looking.paths, &[], || true).unwrap();
    let mut entries = looking.entries(&found);
    assert_eq!(entries.len(), 1);
    entries.remove(0)
}

fn told(entry: &Entry) -> (State, Option<bool>, Option<&str>) {
    (entry.state, entry.reached, entry.said.as_deref())
}

fn version(version: &str, uses: &str) -> Held {
    let mut files = queue();
    let wit = WIT.replace("0.3.0", version);
    files.insert("wit/queue.wit".to_owned(), wit.into_bytes());
    let manifest = String::from_utf8(files["mozaic.toml"].clone()).unwrap();
    let manifest = format!("{uses}{manifest}");
    files.insert("mozaic.toml".to_owned(), manifest.into_bytes());
    files
}

fn without_the_network(home: &Home) -> Entry {
    let nobody = nobody();
    let entry = only(&looking(&home.paths, &nobody.program, &nobody.program));
    assert_eq!(nobody.asked(), Vec::<String>::new());
    entry
}

fn with_queue() -> (Home, PathBuf, String) {
    let home = home();
    let (from, digest) = home.packed("releases", &queue());
    home.added(&from);
    (home, from, digest)
}

fn from_github(home: &Home, tag: &str, pinned: bool) {
    let mut record = installed::record(&home.folder()).unwrap();
    record.source = Source::Github {
        tag: tag.to_owned(),
        pinned,
    };
    installed::keep(&home.folder(), &record).unwrap();
}

#[test]
fn a_newer_release_in_a_folder_is_ready_and_nothing_changes() {
    let (home, from, before) = with_queue();
    let entry = without_the_network(&home);
    assert_eq!(told(&entry), (State::Current, None, None));
    assert_eq!(entry.line(), "kim:queue 0.3.0: up to date");

    let (_, now) = home.packed("releases", &version("0.4.0", ""));
    std::fs::write(from.join(ARCHIVE), "").unwrap();
    let held = snapshot(home.dir.path());
    let entry = without_the_network(&home);
    assert_eq!(snapshot(home.dir.path()), held);
    assert_eq!(
        serde_json::to_value(&entry).unwrap(),
        json!({
            "name": QUEUE,
            "folder": home.folder(),
            "from": from,
            "have": {"id": before, "label": "0.3.0"},
            "latest": {"id": now, "label": "0.4.0"},
            "state": "ready",
            "reached": null,
            "said": null,
        })
    );
    assert_eq!(
        entry.line(),
        "kim:queue 0.3.0 → 0.4.0: mozaic ext update kim:queue"
    );
}

#[test]
fn an_older_release_is_named_and_one_changed_in_place_shows_its_digests() {
    let (home, from, before) = with_queue();
    home.packed("releases", &version("0.2.0", ""));
    let older = format!(
        "the release in {} is 0.2.0, older than the 0.3.0 you have",
        from.display()
    );
    let entry = without_the_network(&home);
    assert_eq!(told(&entry), (State::Current, None, Some(older.as_str())));
    assert_eq!(entry.line(), format!("kim:queue 0.3.0: {older}"));

    let (_, now) = home.packed("releases", &version("0.3.0", "# fixed\n"));
    let entry = without_the_network(&home);
    let changed = format!(
        "the release in {} was changed after you installed it",
        from.display()
    );
    assert_eq!(told(&entry), (State::Ready, None, Some(changed.as_str())));
    assert_eq!(entry.have.label, before[..12]);
    assert_eq!(entry.latest.as_ref().unwrap().label, now[..12]);
    assert_eq!(
        entry.line(),
        format!(
            "kim:queue {} → {}: mozaic ext update kim:queue ({changed})",
            &before[..12],
            &now[..12]
        )
    );
}

#[test]
fn a_release_waits_for_what_it_works_with() {
    let (home, _, _) = with_queue();
    let yours = home.paths.your_extensions();
    downloads::holding(&yours.join("notes"), "kim:notes", "0.2.0");
    for (uses, optional, release, state, said) in [
        ("mozaic = \">=0.3\"", &[][..], None, State::Ready, None),
        (
            "mozaic = \">=0.3\"",
            &[],
            Some("0.2.0"),
            State::Waits,
            Some("it works with Mozaic >=0.3, and this is Mozaic 0.2.0"),
        ),
        ("mozaic = \">=0.3\"", &[], Some("0.3.1"), State::Ready, None),
        ("\"kim:notes\" = \">=0.2\"", &[], None, State::Ready, None),
        (
            "\"kim:notes\" = \">=0.3\"",
            &[],
            None,
            State::Waits,
            Some("it works with kim:notes >=0.3, and 0.2.0 is installed"),
        ),
        (
            "\"kim:notes\" = \">=0.2\"",
            &["kim:notes"],
            None,
            State::Ready,
            None,
        ),
        (
            "\"kim:notes\" = \">=0.3\"",
            &["kim:notes"],
            None,
            State::Ready,
            None,
        ),
    ] {
        let (from, _) = home.packed("releases", &version("0.4.0", ""));
        let path = from.join(DESCRIPTION);
        let text = std::fs::read_to_string(&path).unwrap();
        let mut described: serde_json::Value = serde_json::from_str(&text).unwrap();
        let uses_table: toml::Table = uses.parse().unwrap();
        described["uses"] = serde_json::to_value(uses_table).unwrap();
        described["optional"] = json!(optional);
        std::fs::write(&path, described.to_string()).unwrap();
        let nobody = nobody();
        let looking = Looking {
            on_disk: OnDisk::read(&home.paths, release).unwrap(),
            ..looking(&home.paths, &nobody.program, &nobody.program)
        };
        let entry = only(&looking);
        assert_eq!(told(&entry), (state, None, said), "{uses} {release:?}");
        if let Some(said) = said {
            assert_eq!(entry.line(), format!("kim:queue 0.3.0 → 0.4.0: {said}"));
        }
    }
}

#[test]
fn the_copy_that_runs_is_the_one_a_range_is_held_to() {
    let home = home();
    let version_of = |paths: &Paths| {
        let on_disk = OnDisk::read(paths, None).unwrap();
        on_disk.versions.get("kim:notes").map(ToString::to_string)
    };
    assert_eq!(version_of(&home.paths), None);
    downloads::installed(home.dir.path(), "kim:notes", "0.9.0");
    let installed = home.paths.installed();
    assert!(installed.join("kim-notes").is_dir());
    assert_eq!(version_of(&home.paths).as_deref(), Some("0.9.0"));
    downloads::holding(&home.paths.builtins.join("notes"), "kim:notes", "0.5.0");
    assert_eq!(version_of(&home.paths).as_deref(), Some("0.5.0"));
    let fork = home.paths.your_extensions().join("my-notes");
    downloads::holding(&fork, "kim:notes", "0.4.0");
    let old = fork.join("wit/history");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("notes.wit"), "package kim:notes@0.1.0;\n").unwrap();
    assert_eq!(version_of(&home.paths).as_deref(), Some("0.4.0"));
}

#[test]
fn a_release_that_isnt_this_extensions_any_more_says_so() {
    let (home, from, _) = with_queue();
    let other = String::from_utf8(queue()["wit/queue.wit"].clone()).unwrap();
    let mut files = queue();
    let other = other.replace("kim:queue@0.3.0", "kim:other@0.4.0");
    files.insert("wit/queue.wit".to_owned(), other.into_bytes());
    home.packed("releases", &files);
    let entry = without_the_network(&home);
    let said = "its release now holds kim:other, not kim:queue";
    assert_eq!(told(&entry), (State::Failed, None, Some(said)));
    assert_eq!(entry.latest, None);
    assert_eq!(
        entry.line(),
        format!("kim:queue 0.3.0: couldn't check: {said}")
    );

    let moved = "https://github.com/new/queue";
    home.packed_from("releases", &version("0.4.0", ""), moved, COMMIT);
    let entry = without_the_network(&home);
    assert_eq!(entry.state, State::Failed);
    let said = entry.said.unwrap();
    assert!(
        said.contains(&format!("its release names {moved}")),
        "{said}"
    );

    std::fs::write(from.join(DESCRIPTION), "{").unwrap();
    assert_eq!(without_the_network(&home).state, State::Failed);
    std::fs::remove_dir_all(&from).unwrap();
    let entry = without_the_network(&home);
    let said = format!(
        "{} has no prebuilt release Mozaic can install",
        from.display()
    );
    assert_eq!(told(&entry), (State::Failed, None, Some(said.as_str())));
}

#[test]
fn what_you_or_mozaic_keep_where_it_is_is_held_without_a_request() {
    let (home, _, _) = with_queue();
    from_github(&home, "v0.3.0", true);
    let entry = without_the_network(&home);
    let said = "it's pinned at v0.3.0; mozaic ext update kim:queue --rev <tag> moves it";
    assert_eq!(told(&entry), (State::Held, None, Some(said)));
    assert_eq!(entry.from, REPO);
    assert_eq!(entry.line(), format!("kim:queue 0.3.0: {said}"));

    downloads::holding(&home.paths.builtins.join("queue"), QUEUE, "0.5.0");
    let said = "Mozaic ships kim:queue now, so this download is off; mozaic ext remove kim:queue takes it away";
    assert_eq!(
        told(&without_the_network(&home)),
        (State::Held, None, Some(said))
    );
}

#[test]
fn looking_locally_asks_nobody() {
    let (home, _, _) = with_queue();
    from_github(&home, "v0.3.0", false);
    let source = updates::with_an_update(updates::Kind::Crate);
    let asked = nobody();
    for paths in [&home.paths, &source.paths] {
        let looking = Looking {
            local: true,
            ..looking(paths, &asked.program, &asked.program)
        };
        let entry = only(&looking);
        assert_eq!(told(&entry), (State::Unchecked, None, None));
        assert_eq!(entry.latest, None);
        assert!(entry.line().ends_with(": not checked"));
    }
    assert_eq!(asked.asked(), Vec::<String>::new());
}

#[test]
fn a_record_that_cant_be_read_fails_by_itself() {
    let (home, _, _) = with_queue();
    let record = home.paths.installed().join(".records/kim-queue.json");
    std::fs::write(record, "{").unwrap();
    let entry = without_the_network(&home);
    assert_eq!((entry.state, entry.reached), (State::Failed, None));
    assert_eq!(entry.have.label, "0.3.0");
    let said = entry.said.unwrap();
    assert!(said.starts_with("what Mozaic kept about kim:queue can't be read"));
}

fn github(description: &str) -> Outside {
    let outside = stand_in(&format!(
        "for url; do :; done\nanswer() {{ printf '\\nmozaic-answered %s %s\\n' \"$1\" \"$2\" >&2; }}\ncase \"$url\" in\n'{LATEST}') answer 302 '{TAGGED}' ;;\n'{TAGGED}') cat \"$(dirname \"$0\")/description\"; answer 200 '' ;;\n*) answer 404 ''; exit 22 ;;\nesac"
    ));
    std::fs::write(outside.dir.path().join("description"), description).unwrap();
    outside
}

#[test]
fn a_release_on_github_is_described_without_its_archive() {
    let (home, _, _) = with_queue();
    from_github(&home, "v0.3.0", false);
    let (from, _) = home.packed("newer", &version("0.4.0", ""));
    let described = std::fs::read_to_string(from.join(DESCRIPTION)).unwrap();
    let curl = github(&described);
    let git = nobody();
    let entry = only(&looking(&home.paths, &curl.program, &git.program));
    assert_eq!(told(&entry), (State::Ready, Some(true), None));
    assert_eq!(entry.latest.unwrap().label, "0.4.0");
    let asked = curl.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(!asked.iter().any(|line| line.contains(ARCHIVE)));

    from_github(&home, "v0.4.0", false);
    let (from, _) = home.packed("newer", &version("0.3.0", "# fixed\n"));
    let described = std::fs::read_to_string(from.join(DESCRIPTION)).unwrap();
    let curl = github(&described);
    let entry = only(&looking(&home.paths, &curl.program, &git.program));
    let said = "release v0.4.0 was changed after you installed it";
    assert_eq!(told(&entry), (State::Ready, Some(true), Some(said)));

    let (from, _) = home.packed("newer", &version("0.2.0", ""));
    let described = std::fs::read_to_string(from.join(DESCRIPTION)).unwrap();
    let curl = github(&described);
    let entry = only(&looking(&home.paths, &curl.program, &git.program));
    let said = "the latest release is 0.2.0, older than the 0.3.0 you have";
    assert_eq!(told(&entry), (State::Current, Some(true), Some(said)));
}

#[test]
fn a_host_that_couldnt_be_reached_is_told_from_one_that_answered() {
    let (home, _, _) = with_queue();
    from_github(&home, "v0.3.0", false);
    let missing = "printf '\\nmozaic-answered 404 \\n' >&2; exit 22".to_owned();
    let broken = "printf '\\nmozaic-answered 500 \\n' >&2; exit 22".to_owned();
    let stopped = |code: i32| (format!("echo 'curl: ({code}) no' >&2; exit {code}"), false);
    let unreached = [5, 6, 7, 28, 35, 51, 52, 55, 56, 60].map(stopped);
    let answers = [(missing, true), (broken, true)];
    for (script, reached) in answers.into_iter().chain(unreached) {
        let curl = stand_in(&script);
        let git = nobody();
        let entry = only(&looking(&home.paths, &curl.program, &git.program));
        assert_eq!(
            (entry.state, entry.reached),
            (State::Failed, Some(reached)),
            "{script}"
        );
        assert!(!entry.said.unwrap().contains('\n'));
    }
}

fn hangs() -> Outside {
    stand_in("sleep 20 &\necho $! > \"$(dirname \"$0\")/child\"\nwait")
}

fn stops_at_the_limit(paths: &Paths, outside: &Outside) {
    let started = Instant::now();
    let looking = Looking {
        limit: Duration::from_millis(50),
        ..looking(paths, &outside.program, &outside.program)
    };
    let entry = only(&looking);
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!((entry.state, entry.reached), (State::Failed, Some(false)));
    let said = entry.said.unwrap();
    assert!(said.ends_with(TOO_LONG), "{said}");
}

#[test]
fn one_that_hangs_is_given_up_on_at_its_limit() {
    let (home, _, _) = with_queue();
    from_github(&home, "v0.3.0", false);
    stops_at_the_limit(&home.paths, &hangs());
    let source = updates::with_an_update(updates::Kind::Crate);
    from_a_host(&source);
    stops_at_the_limit(&source.paths, &hangs());
}

fn from_a_host(home: &updates::Home) {
    updates::git(&home.folder, &["remote", "set-url", "origin", ON_GITHUB]);
}

fn with_git(home: &updates::Home) -> Entry {
    let curl = nobody();
    let adding = home.paths.cache.join("adding");
    let in_review = || adding.is_dir().then(|| snapshot(&adding));
    let before = in_review();
    let entry = only(&looking(&home.paths, &curl.program, Path::new(git::GIT)));
    assert_eq!(in_review(), before);
    let checking = home.paths.cache.join(CHECKING);
    let left = std::fs::read_dir(checking).into_iter().flatten().count();
    assert_eq!(left, 0);
    entry
}

#[test]
fn a_newer_commit_is_ready_and_the_folder_isnt_touched() {
    for kind in [updates::Kind::Crate, updates::Kind::Panel] {
        let home = updates::with_an_update(kind);
        let manifest = home.folder.join("mozaic.toml");
        let opened = std::fs::File::open(&manifest).unwrap();
        opened.set_modified(SystemTime::now() - HOUR).unwrap();
        let before = snapshot(&home.paths.your_extensions());
        let entry = with_git(&home);
        assert_eq!(snapshot(&home.paths.your_extensions()), before);
        assert_eq!(told(&entry), (State::Ready, None, None), "{kind:?}");
        let [have, latest] =
            [&home.folder, &home.theirs].map(|folder| updates::git(folder, &["rev-parse", "HEAD"]));
        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            json!({
                "name": "pr-watch",
                "folder": home.folder,
                "from": home.theirs,
                "have": {"id": have, "label": "0.1.0"},
                "latest": {"id": latest, "label": "0.2.0"},
                "state": "ready",
                "reached": null,
                "said": null,
            })
        );
        updates::git(&home.theirs, &["reset", "--quiet", "--hard", "HEAD~1"]);
        let entry = with_git(&home);
        assert_eq!(told(&entry), (State::Current, None, None));
        assert_eq!(entry.line(), "pr-watch 0.1.0: up to date");
    }
}

#[test]
fn a_commit_with_the_same_version_shows_both_commits() {
    let home = updates::with_an_update(updates::Kind::Crate);
    updates::git(&home.theirs, &["reset", "--quiet", "--hard", "HEAD~1"]);
    updates::put(&home.theirs, "ABOUT.md", "More.\n");
    let now = updates::commit(&home.theirs, "Second");
    let entry = with_git(&home);
    let have = updates::git(&home.folder, &["rev-parse", "HEAD"]);
    assert_eq!(entry.state, State::Ready);
    assert_eq!(entry.have.label, have[..12]);
    assert_eq!(entry.latest.unwrap().label, now[..12]);
}

#[test]
fn a_newer_commit_waits_for_what_it_works_with_unless_it_is_optional() {
    let home = updates::with_an_update(updates::Kind::Crate);
    let notes = home.paths.your_extensions().join("notes");
    downloads::holding(&notes, "kim:notes", "0.2.0");
    updates::put(
        &home.theirs,
        "mozaic.toml",
        "[uses]\n\"kim:notes\" = \">=0.3\"\n",
    );
    updates::commit(&home.theirs, "Third");
    let entry = with_git(&home);
    let said = "it works with kim:notes >=0.3, and 0.2.0 is installed";
    assert_eq!(told(&entry), (State::Waits, None, Some(said)));

    let wit =
        "package acme:pr-watch@0.3.0;\n\nworld optional {\n  import kim:notes/facts@0.2.0;\n}\n";
    updates::put(&home.theirs, "wit/pr-watch.wit", wit);
    updates::commit(&home.theirs, "Fourth");
    let entry = with_git(&home);
    assert_eq!(told(&entry), (State::Ready, None, None));
}

#[test]
fn a_repository_that_no_longer_holds_it_says_what_it_holds() {
    let home = updates::with_an_update(updates::Kind::Crate);
    let url = home.theirs.display().to_string();
    let failing = |said: String| {
        updates::commit(&home.theirs, "Next");
        let entry = with_git(&home);
        assert_eq!(told(&entry), (State::Failed, None, Some(said.as_str())));
        assert_eq!(entry.latest, None);
    };
    let wit = "package acme:other@0.3.0;\n";
    updates::put(&home.theirs, "wit/pr-watch.wit", wit);
    failing(format!("{url} now holds acme:other, not pr-watch"));
    std::fs::remove_file(home.theirs.join("wit/pr-watch.wit")).unwrap();
    failing("its WIT can't be read: wit/ needs one WIT file, or one named pr-watch.wit".to_owned());
    std::fs::remove_file(home.theirs.join("mozaic.toml")).unwrap();
    failing(format!(
        "{url} has no mozaic.toml at its root, so it isn't an extension"
    ));
    std::fs::remove_dir_all(&home.theirs).unwrap();
    let entry = with_git(&home);
    assert_eq!((entry.state, entry.reached), (State::Failed, None));
    updates::git(&home.folder, &["remote", "remove", "origin"]);
    let entry = with_git(&home);
    let said = "pr-watch wasn't added from a git URL, so there's nothing to update it from";
    assert_eq!(told(&entry), (State::Failed, None, Some(said)));
}

#[test]
fn a_folder_with_your_changes_or_a_pin_is_held() {
    let home = updates::with_an_update(updates::Kind::Crate);
    updates::git(&home.folder, &["config", PINNED, "v1"]);
    let entry = with_git(&home);
    let pinned = "it's pinned at v1; mozaic ext update pr-watch --rev <tag> moves it";
    assert_eq!(told(&entry), (State::Held, None, Some(pinned)));
    updates::git(&home.folder, &["config", "--unset", PINNED]);

    updates::put(&home.folder, "mozaic.toml", "# mine\n");
    let entry = with_git(&home);
    let changes = "it has changes of yours that an update would lose";
    assert_eq!(told(&entry), (State::Held, None, Some(changes)));
    updates::commit(&home.folder, "Mine");
    let entry = with_git(&home);
    assert_eq!(told(&entry), (State::Held, None, Some(changes)));
}

#[test]
fn git_says_whether_the_host_was_reached_and_why_in_one_line() {
    let home = updates::with_an_update(updates::Kind::Crate);
    from_a_host(&home);
    let no_read = "fatal: Could not read from remote repository.\n\nPlease make sure you have the correct access rights\nand the repository exists.";
    for (said, reached, why) in [
        (
            "fatal: unable to access 'https://github.com/kim/pr-watch/': Could not resolve host: github.com".to_owned(),
            false,
            "unable to access 'https://github.com/kim/pr-watch/': Could not resolve host: github.com",
        ),
        (
            "fatal: unable to access 'https://github.com/kim/pr-watch/': The requested URL returned error: 403".to_owned(),
            true,
            "unable to access 'https://github.com/kim/pr-watch/': The requested URL returned error: 403",
        ),
        (
            "remote: Repository not found.\nfatal: repository 'https://github.com/kim/pr-watch/' not found".to_owned(),
            true,
            "repository 'https://github.com/kim/pr-watch/' not found",
        ),
        (
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled".to_owned(),
            true,
            "could not read Username for 'https://github.com': terminal prompts disabled",
        ),
        (
            format!("ssh: Could not resolve hostname github.com: nodename nor servname provided\n{no_read}"),
            false,
            "ssh: Could not resolve hostname github.com: nodename nor servname provided",
        ),
        (
            format!("ssh: connect to host github.com port 22: Operation timed out\n{no_read}"),
            false,
            "ssh: connect to host github.com port 22: Operation timed out",
        ),
        (
            format!("git@github.com: Permission denied (publickey).\n{no_read}"),
            true,
            "git@github.com: Permission denied (publickey).",
        ),
        (
            format!("Host key verification failed.\n{no_read}"),
            true,
            "Host key verification failed.",
        ),
        (String::new(), true, "git didn't say why"),
    ] {
        let git = stand_in(&format!("cat >&2 <<'SAID'\n{said}\nSAID\nexit 128"));
        let curl = nobody();
        let entry = only(&looking(&home.paths, &curl.program, &git.program));
        assert_eq!(told(&entry), (State::Failed, Some(reached), Some(why)));
    }
}

#[test]
fn git_is_run_so_it_never_asks_and_never_shows_a_sign_in() {
    let home = updates::with_an_update(updates::Kind::Crate);
    let signed_in = "https://me:secret@github.com/kim/pr-watch";
    updates::git(&home.folder, &["remote", "set-url", "origin", signed_in]);
    let git = stand_in(
        "env > \"$(dirname \"$0\")/env\"\necho \"fatal: repository '$3' not found\" >&2\nexit 128",
    );
    let curl = nobody();
    let entry = only(&looking(&home.paths, &curl.program, &git.program));
    assert_eq!(entry.from, ON_GITHUB);
    assert_eq!(
        entry.said.as_deref(),
        Some("repository 'https://github.com/kim/pr-watch' not found")
    );
    assert_eq!(git.asked(), [format!("ls-remote -- {signed_in} HEAD")]);
    let env = std::fs::read_to_string(git.dir.path().join("env")).unwrap();
    for set in [
        "GIT_TERMINAL_PROMPT=0",
        "GIT_ASKPASS=/usr/bin/false",
        "SSH_ASKPASS=/usr/bin/false",
        "SSH_ASKPASS_REQUIRE=force",
        "GCM_INTERACTIVE=never",
        "LC_ALL=C",
    ] {
        assert!(env.lines().any(|line| line == set), "{set}");
    }
    let yours = std::env::var_os("GIT_SSH_COMMAND").is_some();
    assert_eq!(env.contains("GIT_SSH_COMMAND="), yours);
    assert!(!env.contains("GIT_DIR="));
}

#[test]
fn an_update_cut_short_at_any_step_is_ready_and_stays_as_it_is() {
    for kind in [updates::Kind::Crate, updates::Kind::Panel] {
        let home = updates::with_an_update(kind);
        let have = updates::looks(&home).head;
        for last in updates::BEFORE_ITS_DONE {
            updates::stopped_after(&home, true, last, None);
            let before = snapshot(&home.folder);
            let entry = with_git(&home);
            assert_eq!(told(&entry), (State::Ready, None, None), "{last:?}");
            assert_eq!(entry.have.id, have, "{last:?}");
            assert_eq!(entry.have.label, "0.1.0");
            assert_eq!(snapshot(&home.folder), before, "{last:?}");
        }
        updates::put(&home.folder, "mozaic.toml", "# mine\n");
        let entry = with_git(&home);
        assert_eq!(entry.state, State::Held);
        let said = entry.said.unwrap();
        assert!(said.starts_with("pr-watch's last update was cut short, and its folder has changed since; to put the old version back, run git -C "), "{said}");
    }
}

#[test]
fn while_another_update_runs_it_isnt_held_and_nothing_waits() {
    let home = updates::with_an_update(updates::Kind::Crate);
    let have = updates::looks(&home).head;
    updates::stopped_after(&home, true, updating::Step::Reset, None);
    updates::put(&home.folder, "mozaic.toml", "half");
    let alone = std::fs::File::open(home.folder.join(updating::LOCK)).unwrap();
    alone.try_lock().unwrap();
    let entry = with_git(&home);
    assert_eq!(told(&entry), (State::Ready, None, None));
    assert_eq!(entry.have.id, have);
    drop(alone);
    assert_eq!(with_git(&home).state, State::Held);
}

#[test]
fn what_an_older_run_left_behind_is_removed_and_a_newer_ones_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let checking = dir.path().join(CHECKING);
    clean(&checking, SystemTime::now());
    let left = checking.join("left");
    std::fs::create_dir_all(left.join("in")).unwrap();
    let made = std::fs::metadata(&left).unwrap().modified().unwrap();
    for kept in [made - HOUR, made, made + HOUR] {
        clean(&checking, kept);
        assert!(left.is_dir());
    }
    clean(&checking, made + HOUR + Duration::from_secs(1));
    assert!(!left.exists());
}

#[test]
fn four_are_looked_at_together_and_keep_their_order() {
    let running = Mutex::new((0, 0));
    let more = Condvar::new();
    let items: Vec<usize> = (0..9).collect();
    let found = at_once(&items, AT_ONCE, |item| {
        {
            let mut running = running.lock().unwrap();
            running.0 += 1;
            running.1 = running.1.max(running.0);
            more.notify_all();
            let limit = Duration::from_secs(10);
            drop(more.wait_timeout_while(running, limit, |(_, most)| *most < AT_ONCE));
        }
        std::thread::sleep(Duration::from_millis(30));
        running.lock().unwrap().0 -= 1;
        item * 2
    });
    assert_eq!(found, [0, 2, 4, 6, 8, 10, 12, 14, 16]);
    assert_eq!(running.into_inner().unwrap().1, 4);
    assert!(at_once(&[0_usize; 0], AT_ONCE, |item| *item).is_empty());
}

#[test]
fn only_what_you_added_from_others_is_looked_at() {
    let home = updates::with_an_update(updates::Kind::Crate);
    let yours = home.paths.your_extensions();
    downloads::holding(&yours.join("mine"), "me:mine", "0.1.0");
    downloads::git(&yours.join("mine"), &["init", "--quiet"]);
    std::os::unix::fs::symlink(&home.folder, yours.join("linked")).unwrap();
    downloads::installed(home.paths.installed().parent().unwrap(), QUEUE, "0.1.0");
    let names = |names: &[&str], git: bool| {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        theirs(&home.paths, &names, || git).map(|(found, without)| {
            let found: Vec<String> = found
                .into_iter()
                .map(|theirs| match theirs {
                    Theirs::Download(download) => download.name,
                    Theirs::Source { name, .. } => name,
                })
                .collect();
            (found, without)
        })
    };
    let told = |found: &[&str], without| {
        Ok((
            found.iter().map(|name| (*name).to_owned()).collect(),
            without,
        ))
    };
    assert_eq!(names(&[], true), told(&[QUEUE, "pr-watch"], false));
    assert_eq!(names(&[], false), told(&[QUEUE], true));
    assert_eq!(names(&["pr-watch"], true), told(&["pr-watch"], false));
    assert_eq!(
        names(&["queue", "pr-watch", QUEUE], true),
        told(&[QUEUE, "pr-watch"], false)
    );
    for name in ["mine", "linked", "gone", "kim:gone"] {
        assert_eq!(
            names(&[name], true),
            Err(format!(
                "{name} isn't an extension you added from someone else, so nothing newer can be out"
            ))
        );
    }
}

#[test]
fn the_list_is_one_line_of_json() {
    assert_eq!(json(&[]).unwrap(), "{\"format\":1,\"extensions\":[]}");
    let (home, _, _) = with_queue();
    let entry = without_the_network(&home);
    let line = json(&[entry]).unwrap();
    assert!(!line.contains('\n'));
    let keys = [
        "name", "folder", "from", "have", "latest", "state", "reached", "said",
    ];
    let at = keys.map(|key| line.find(&format!("\"{key}\":")).unwrap());
    assert!(at.is_sorted(), "{line}");
}

#[test]
fn its_arguments_are_names_and_two_flags() {
    let args =
        |args: &[&str]| -> Vec<String> { args.iter().map(|arg| (*arg).to_owned()).collect() };
    assert_eq!(
        wanted(&args(&["--json", QUEUE, "--local", "web"])),
        Ok(Wanted {
            names: args(&[QUEUE, "web"]),
            local: true,
            json: true,
        })
    );
    assert!(wanted(&args(&["--build"])).is_err());
}

#[test]
fn a_hosts_address_is_told_from_a_folders() {
    for (url, asks) in [
        (ON_GITHUB, true),
        ("git@github.com:kim/pr-watch.git", true),
        ("ssh://git@github.com/kim/pr-watch", true),
        ("file:///tmp/pr-watch", false),
        ("/tmp/a:b/pr-watch", false),
        ("../pr-watch", false),
    ] {
        assert_eq!(asks_a_host(url), asks, "{url}");
    }
    assert_eq!(without_sign_in("https://t@h/a@b"), "https://h/a@b");
    assert_eq!(without_sign_in("ssh://git@h/a"), "ssh://git@h/a");
    assert_eq!(without_sign_in("git@h:a"), "git@h:a");
}

#[test]
fn what_others_wrote_is_shown_on_one_plain_line() {
    let answer = Answer {
        state: State::Failed,
        latest: None,
        reached: Some(true),
        said: Some("one\n\u{1b}[2Jtwo\n".to_owned()),
    };
    let entry = Entry::of("a", Path::new("/a"), String::new(), At::default(), answer);
    let said = entry.said.clone().unwrap();
    assert!(!said.contains(['\n', '\u{1b}']), "{said:?}");
    assert!(entry.line().starts_with("a: couldn't check: one "));
}
