use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::downloads;
use crate::package::{ARCHIVE, DESCRIPTION, Held, Listed};

pub const REPO: &str = "https://github.com/kim/queue";
pub const COMMIT: &str = "1a2b3c4d5e6f1a2b3c4d5e6f1a2b3c4d5e6f1a2b";
pub const WIT: &str = "/// Keeps a queue.\npackage kim:queue@0.3.0;\n\ninterface facts {\n  record queued { what: string }\n}\n\ninterface folds {\n  use facts.{queued};\n}\n\ninterface queries {\n  /// The list.\n  look: func() -> list<string>;\n}\n";
const FOLD: &str = include_str!("../../../../../fixtures/components/fold.wat");
pub const MANIFEST: &str = "[[tool]]\nfunction = \"look\"\nreads = true\n\n[[script-engine]]\nlanguage = \"lines\"\nfile = \"lines.wasm\"\ndescription = \"One call a line.\"\n";

pub struct Home {
    pub dir: TempDir,
    pub paths: Paths,
}

pub fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let paths = Paths {
        builtins: dir.path().join("builtins"),
        ..Paths::under(dir.path(), &repo)
    };
    std::fs::create_dir_all(&paths.builtins).unwrap();
    Home { dir, paths }
}

pub fn held(files: &[(&str, &str)]) -> Held {
    files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect()
}

pub fn queue() -> Held {
    let mut files = held(&[
        ("mozaic.toml", MANIFEST),
        ("wit/queue.wit", WIT),
        ("lines.wasm", "engine"),
    ]);
    files.insert("folds.wasm".to_owned(), wat::parse_str(FOLD).unwrap());
    files
}

pub fn named(package: &str) -> Held {
    held(&[
        ("mozaic.toml", ""),
        ("wit/x.wit", &format!("package {package}@0.1.0;\n")),
    ])
}

fn nobody(from: &Path) -> Wanted {
    Wanted {
        from: from.display().to_string(),
        rev: None,
        expect: None,
        yes: false,
        json: false,
    }
}

fn yes(from: &Path) -> Wanted {
    Wanted {
        yes: true,
        ..nobody(from)
    }
}

impl Home {
    pub fn packed(&self, name: &str, files: &Held) -> (PathBuf, String) {
        self.packed_from(name, files, REPO, COMMIT)
    }

    pub fn packed_from(
        &self,
        name: &str,
        files: &Held,
        repo: &str,
        commit: &str,
    ) -> (PathBuf, String) {
        let folder = self.dir.path().canonicalize().unwrap().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let archive = package::archived(files).unwrap();
        let release = Release::of(files, repo, commit, &archive).unwrap();
        std::fs::write(folder.join(ARCHIVE), archive).unwrap();
        std::fs::write(folder.join(DESCRIPTION), release.written().unwrap()).unwrap();
        (folder, release.archive.sha256)
    }

    pub fn added(&self, from: &Path) {
        assert_eq!(self.add(&yes(from), None).0, Ok(ExitCode::SUCCESS));
    }

    fn add(&self, wanted: &Wanted, answer: Answer) -> (Result<ExitCode, String>, String) {
        let adding = Adding {
            paths: &self.paths,
            fetcher: Fetcher::default(),
            wait: Duration::ZERO,
        };
        let mut out = Vec::new();
        let done = adding
            .add(wanted, answer, &mut out)
            .map_err(|stopped| match stopped {
                Stopped::Failed(why) | Stopped::Unreached(why) => why,
                Stopped::NoRelease => "no release".to_owned(),
            });
        (done, String::from_utf8(out).unwrap())
    }

    fn refused(&self, wanted: &Wanted) -> String {
        let (done, out) = self.add(wanted, None);
        assert_eq!(out, "");
        done.unwrap_err()
    }

    pub fn folder(&self) -> PathBuf {
        self.paths.installed().join("kim-queue")
    }

    fn holds_nothing(&self) {
        let installed = self.paths.installed();
        let left: Vec<PathBuf> = downloads::snapshot(&installed)
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| !path.ends_with(".lock") && !path.ends_with(".staging"))
            .collect();
        assert_eq!(left, Vec::<PathBuf>::new());
    }
}

fn review_of(folder: &Path, digest: &str, size: &str) -> String {
    format!(
        "kim:queue 0.3.0, from the release files in {}\n  Its author built these files. They say they used commit 1a2b3c4d5e6f of {REPO}.\n  Mozaic hasn't checked the files against that source.\n  4 files, {size}, sha256 {digest}\nkim:queue 0.3.0\n  Keeps a queue.\nIt can\n  only keep its own records and answer what it's asked\nIt adds\n  a language your agent's scripts can run in: lines, on an engine from lines.wasm\n  a tool Claude can call: look\nThese tools are named read-only; your agent can call them without asking when Quiet reads is on, but only once you confirm them, which the question after this review asks\n  look\nOnce your agent has read text others wrote and something private, it asks before every call to one of these tools\n",
        folder.display()
    )
}

#[test]
fn a_release_is_reviewed_and_waits_for_a_yes_with_nothing_installed() {
    let home = home();
    let (from, digest) = home.packed("my release", &queue());
    let size = std::fs::metadata(from.join(ARCHIVE)).unwrap().len();
    let size = storage::size(size);
    let (done, out) = home.add(&nobody(&from), None);
    assert_eq!(done, Ok(ExitCode::from(1)));
    let review = review_of(&from, &digest, &size);
    assert_eq!(
        out,
        format!(
            "{review}Run mozaic ext add '{}' --prebuilt --expect {digest} --yes to add it.\n",
            from.display()
        )
    );
    home.holds_nothing();
    let json = Wanted {
        json: true,
        ..nobody(&from)
    };
    let (done, out) = home.add(&json, None);
    assert_eq!(done, Ok(ExitCode::from(1)));
    assert_eq!(
        out,
        format!(
            "{review}{{\"result\":\"add\",\"from\":null,\"to\":\"0.3.0\",\"id\":\"{digest}\",\"link\":null}}\n"
        )
    );
    home.holds_nothing();
}

#[test]
fn a_yes_without_a_terminal_adds_it_with_its_read_tools_and_engines_unconfirmed() {
    let home = home();
    let (from, digest) = home.packed("packed", &queue());
    let wanted = Wanted {
        json: true,
        expect: Some(digest.clone()),
        ..yes(&from)
    };
    let (done, out) = home.add(&wanted, None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    let after: Vec<&str> = out.lines().rev().take(5).collect();
    assert_eq!(
        after,
        [
            &format!(
                "{{\"result\":\"added\",\"from\":null,\"to\":\"0.3.0\",\"id\":\"{digest}\",\"link\":null}}"
            ),
            "added kim:queue 0.3.0; Mozaic loads it within a few seconds",
            "your agent will ask before each of kim:queue's tools; mozaic ext reads kim:queue on lets it call the read tools without asking",
            "kim:queue marks these tools as reads: look",
            "scripts can't run on the lines engine until you run mozaic ext tools kim:queue in a terminal of your own",
        ]
    );
    let folder = home.folder();
    assert_eq!(
        std::fs::read_to_string(folder.join("wit/queue.wit")).unwrap(),
        WIT
    );
    let record = installed::record(&folder).unwrap();
    assert_eq!(record.source, Source::Folder { path: from });
    assert_eq!(
        (record.repo.as_str(), record.commit.as_str()),
        (REPO, COMMIT)
    );
    assert_eq!(record.archive.sha256, digest);
    assert_eq!(record.files.len(), 4);
    assert!(record.installed_at.starts_with("20") && record.installed_at.ends_with('Z'));
    assert_eq!(record.tools.keys().collect::<Vec<_>>(), ["look"]);
    assert!(record.reads_confirmed.is_empty());
    assert_eq!(
        pins::unconfirmed(&folder, &[]),
        Some(pins::Unconfirmed::Tools(vec![
            "script-engine lines".to_owned()
        ]))
    );
    assert!(reads::held_back(&folder));
    assert!(!home.paths.folds().exists());
    assert_eq!(
        std::fs::read_dir(home.paths.installed().join(".staging"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn at_a_terminal_it_asks_to_add_and_then_about_its_read_tools() {
    let home = home();
    let (from, _) = home.packed("packed", &queue());
    for (answers, tools, reads) in [
        (&[false][..], None, 0),
        (&[true, false], Some(2), 0),
        (&[true, true], Some(2), 1),
    ] {
        let mut asked = Vec::new();
        let mut ask = |question: &str| {
            asked.push(question.to_owned());
            answers[asked.len() - 1]
        };
        let (done, out) = home.add(&nobody(&from), Some(&mut ask));
        assert_eq!(asked[0], "Add queue?");
        assert_eq!(asked.len(), answers.len());
        assert!(!out.contains("Run mozaic ext add"), "{out}");
        let Some(tools) = tools else {
            assert_eq!(done, Ok(ExitCode::from(1)));
            home.holds_nothing();
            continue;
        };
        assert_eq!(asked[1], reads::QUESTION);
        let record = installed::record(&home.folder()).unwrap();
        assert_eq!(
            (record.tools.len(), record.reads_confirmed.len()),
            (tools, reads)
        );
        assert_eq!(pins::unconfirmed(&home.folder(), &[]), None);
        std::fs::remove_dir_all(home.folder()).unwrap();
    }
}

#[test]
fn an_archive_other_than_the_one_reviewed_is_refused() {
    let home = home();
    let (from, now) = home.packed("packed", &queue());
    let before = "0".repeat(64);
    let wanted = Wanted {
        expect: Some(before.clone()),
        ..yes(&from)
    };
    assert_eq!(
        home.refused(&wanted),
        format!(
            "queue changed after you looked at it: it's at {now} now, not {before}; look at it again"
        )
    );
    home.holds_nothing();
}

#[test]
fn a_package_that_is_there_already_is_refused() {
    let home = home();
    let (from, _) = home.packed("packed", &queue());
    let fork = home.paths.your_extensions().join("my-queue");
    downloads::holding(&fork, "kim:queue", "0.4.0");
    assert_eq!(
        home.refused(&yes(&from)),
        format!(
            "my-queue is yours already, in {}; to use the download instead, run mozaic ext remove my-queue first. Its data and settings stay.",
            fork.display()
        )
    );
    home.holds_nothing();
    std::fs::remove_dir_all(&fork).unwrap();
    downloads::holding(&fork, "me:queue", "0.4.0");
    assert_eq!(home.add(&yes(&from), None).0, Ok(ExitCode::SUCCESS));
    let before = downloads::snapshot(&home.folder());
    assert_eq!(
        home.refused(&yes(&from)),
        "kim:queue is installed already; mozaic ext update kim:queue takes in its changes"
    );
    assert_eq!(downloads::snapshot(&home.folder()), before);
}

#[test]
fn two_packages_cant_share_a_folder() {
    let home = home();
    let (first, _) = home.packed("first", &named("a-b:c"));
    let (second, _) = home.packed("second", &named("a:b-c"));
    home.add(&yes(&first), None).0.unwrap();
    assert_eq!(
        home.refused(&yes(&second)),
        format!(
            "the release in {} can't be installed: its folder, a-b-c, is taken by a-b:c",
            second.display()
        )
    );
}

#[test]
fn what_mozaic_cant_run_or_ships_itself_is_refused_before_any_review() {
    let home = home();
    let late = held(&[
        ("mozaic.toml", "[uses]\n\"kim:queue\" = \">=0.3\"\n"),
        (
            "wit/late.wit",
            "package kim:late@0.1.0;\n\ninterface reacts {\n  use kim:queue/facts@0.3.0.{queued};\n}\n",
        ),
    ]);
    downloads::holding(&home.paths.builtins.join("own"), "kim:ours", "0.1.0");
    for (name, files, reason) in [
        (
            "late",
            late,
            "it works with kim:queue >=0.3, which isn't installed",
        ),
        ("own", named("kim:ours"), "Mozaic ships kim:ours"),
        (
            "theirs",
            named("mozaic:new"),
            "only what Mozaic ships is named mozaic:",
        ),
    ] {
        let (from, _) = home.packed(name, &files);
        assert_eq!(
            home.refused(&yes(&from)),
            format!(
                "the release in {} can't be installed: {reason}",
                from.display()
            )
        );
    }
    home.holds_nothing();
}

#[test]
fn what_changes_while_it_asks_is_checked_again_after_the_yes() {
    let home = home();
    let (from, _) = home.packed("packed", &queue());
    let staging = home.paths.installed().join(".staging");
    let mut tampers = |_: &str| {
        let folder = std::fs::read_dir(&staging).unwrap().next().unwrap();
        let file = folder.unwrap().path().join("files/lines.wasm");
        std::fs::write(file, "another").unwrap();
        true
    };
    let (done, _) = home.add(&nobody(&from), Some(&mut tampers));
    assert!(
        done.unwrap_err()
            .contains("changed after they were checked")
    );
    home.holds_nothing();
    let mut adds_it_elsewhere = |_: &str| {
        if !home.folder().exists() {
            home.add(&yes(&from), None).0.unwrap();
        }
        true
    };
    let (done, _) = home.add(&nobody(&from), Some(&mut adds_it_elsewhere));
    assert!(
        done.unwrap_err()
            .starts_with("kim:queue is installed already")
    );
    assert!(
        installed::record(&home.folder())
            .unwrap()
            .reads_confirmed
            .is_empty()
    );
}

#[test]
fn nothing_goes_where_mozaic_loads_from_before_its_record_is_kept() {
    let home = home();
    let (from, _) = home.packed("packed", &named("kim:queue"));
    std::fs::create_dir_all(home.paths.installed()).unwrap();
    std::fs::write(home.paths.installed().join(".records"), "").unwrap();
    assert!(home.add(&yes(&from), None).0.is_err());
    assert!(!home.folder().exists());
}

#[test]
fn two_commands_can_wait_at_their_questions_and_both_finish() {
    let home = home();
    let (queue, _) = home.packed("packed", &queue());
    let (other, _) = home.packed("other", &named("kim:other"));
    let mut meanwhile = |_: &str| {
        let mut ask = |_: &str| true;
        let (done, _) = home.add(&nobody(&other), Some(&mut ask));
        done.is_ok()
    };
    assert_eq!(
        home.add(&nobody(&queue), Some(&mut meanwhile)).0,
        Ok(ExitCode::SUCCESS)
    );
    for name in ["kim-queue", "kim-other"] {
        installed::record(&home.paths.installed().join(name)).unwrap();
    }
}

#[test]
fn a_release_on_github_is_recorded_by_its_tag_and_whether_it_was_chosen() {
    let files = queue();
    let archive = package::archived(&files).unwrap();
    let release = Release::of(&files, REPO, COMMIT, &archive).unwrap();
    let asked = Asked::Release {
        repo: REPO.to_owned(),
        tag: "v0.3.0".to_owned(),
    };
    let mut wanted = nobody(Path::new(REPO));
    let source =
        |wanted: &Wanted| record(&release, &asked, wanted.rev.is_some(), UNIX_EPOCH).source;
    let github = |pinned| Source::Github {
        tag: "v0.3.0".to_owned(),
        pinned,
    };
    assert_eq!(source(&wanted), github(false));
    let digest = &release.archive.sha256;
    assert_eq!(
        waiting(&wanted, &asked, &release).unwrap(),
        format!("Run mozaic ext add {REPO} --prebuilt --expect {digest} --yes to add it.\n")
    );
    wanted.rev = Some("v0.3.0".to_owned());
    assert_eq!(source(&wanted), github(true));
    assert_eq!(
        waiting(&wanted, &asked, &release).unwrap(),
        format!(
            "Run mozaic ext add {REPO} --prebuilt --rev v0.3.0 --expect {digest} --yes to add it.\n"
        )
    );
    assert!(from(&release, &asked).starts_with(
        "kim:queue 0.3.0, from release v0.3.0 of https://github.com/kim/queue\n  Its author built these files. They say they used commit 1a2b3c4d5e6f.\n"
    ));
    let listed: Vec<&Listed> = release.files.iter().collect();
    assert_eq!(listed.len(), 4);
}

#[test]
fn its_flags_come_in_any_order_and_a_digest_is_one() {
    let args =
        |list: &[&str]| -> Vec<String> { list.iter().map(|arg| (*arg).to_owned()).collect() };
    let digest = "A".repeat(64);
    let full = args(&[
        "--json",
        REPO,
        "--expect",
        &digest,
        "--rev=v1",
        "--prebuilt",
        "--yes",
    ]);
    assert_eq!(
        wanted(&full).unwrap(),
        Wanted {
            from: REPO.to_owned(),
            rev: Some("v1".to_owned()),
            expect: Some("a".repeat(64)),
            yes: true,
            json: true,
        }
    );
    assert!(
        wanted(&args(&[REPO, "--prebuilt", "--expect", "abc"]))
            .unwrap_err()
            .contains("isn't a sha256")
    );
    for wrong in [
        &["--prebuilt"][..],
        &[REPO, "--prebuilt", "--expect"],
        &[REPO, "--prebuilt", "--build"],
        &[REPO, "--prebuilt", "--other"],
    ] {
        assert_eq!(wanted(&args(wrong)).unwrap_err(), crate::USAGE);
    }
    for source_only in [&[REPO, "--json"][..], &[REPO, "--expect", &digest]] {
        assert_eq!(share::add(&args(source_only)).unwrap_err(), crate::USAGE);
    }
}

#[test]
fn a_time_is_written_as_a_date_people_and_programs_read() {
    let at = |seconds: u64| written(UNIX_EPOCH + Duration::from_secs(seconds));
    assert_eq!(at(0), "1970-01-01T00:00:00Z");
    assert_eq!(at(951_782_399), "2000-02-28T23:59:59Z");
    assert_eq!(at(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(at(1_798_794_720), "2027-01-01T09:12:00Z");
    assert_eq!(at(4_107_542_400), "2100-03-01T00:00:00Z");
}

#[test]
fn a_command_that_finds_the_downloads_busy_stops_and_adds_nothing() {
    let home = home();
    let (from, _) = home.packed("packed", &queue());
    let changing = staging::alone(&home.paths.installed(), Duration::ZERO).unwrap();
    assert!(
        home.refused(&yes(&from))
            .starts_with("another mozaic ext command")
    );
    drop(changing);
    let mut alone = None;
    let mut starts_another = |_: &str| {
        alone.get_or_insert_with(|| {
            staging::alone(&home.paths.installed(), Duration::ZERO).unwrap()
        });
        true
    };
    let (done, _) = home.add(&nobody(&from), Some(&mut starts_another));
    assert!(done.unwrap_err().starts_with("another mozaic ext command"));
    drop(alone);
    home.holds_nothing();
}

#[test]
fn a_folder_without_both_files_has_no_release_and_a_broken_one_leaves_nothing() {
    let home = home();
    let (from, _) = home.packed("packed", &queue());
    std::fs::write(from.join(ARCHIVE), "another archive").unwrap();
    assert!(home.refused(&yes(&from)).contains("can't be installed"));
    home.holds_nothing();
    std::fs::remove_file(from.join(ARCHIVE)).unwrap();
    assert_eq!(home.refused(&yes(&from)), "no release");
    assert!(!home.folder().exists());
}
