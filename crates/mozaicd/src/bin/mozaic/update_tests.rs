use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::*;
use crate::downloads;
use crate::package::{ARCHIVE, DESCRIPTION, Held};
use crate::prebuilt::tests::{COMMIT, Home, MANIFEST, REPO, WIT, home, named, queue};

const QUEUE: &str = "kim:queue";
const NEXT_COMMIT: &str = "ffffffffffffffffffffffffffffffffffffffff";
const PEEK: &str = "  /// The first one.\n  peek: func() -> string;\n";
const UNREAD: &str =
    "Facts it recorded at 0.4.0 can't be read by 0.3.0, so it may stop until you update again.\n";

fn file(files: &mut Held, path: &str, text: &str) {
    files.insert(path.to_owned(), text.as_bytes().to_vec());
}

fn queue_at(version: &str) -> Held {
    let mut files = queue();
    file(&mut files, "wit/queue.wit", &WIT.replace("0.3.0", version));
    files
}

fn next() -> Held {
    let mut files = queue_at("0.4.0");
    let wit = WIT.replace("0.3.0", "0.4.0").replace(
        "interface queries {\n",
        &format!("interface queries {{\n{PEEK}"),
    );
    file(&mut files, "wit/queue.wit", &wit);
    file(
        &mut files,
        "mozaic.toml",
        &format!("{MANIFEST}\n[[tool]]\nfunction = \"peek\"\nreads = true\n"),
    );
    file(&mut files, "lines.wasm", "another engine");
    files
}

fn nobody() -> Wanted {
    Wanted {
        name: QUEUE.to_owned(),
        ..Wanted::default()
    }
}

fn from(folder: &Path) -> Wanted {
    Wanted {
        from: Some(folder.to_owned()),
        ..nobody()
    }
}

fn yes(wanted: Wanted) -> Wanted {
    Wanted {
        yes: true,
        ..wanted
    }
}

fn json(wanted: Wanted) -> Wanted {
    Wanted {
        json: true,
        ..wanted
    }
}

fn download(home: &Home) -> Download {
    match installed::find(&home.paths, QUEUE) {
        Ok(Some(Found::Download(download))) => download,
        other => panic!("{other:?}"),
    }
}

fn updating<'a>(home: &'a Home, curl: Option<&Path>) -> Updating<'a> {
    Updating {
        paths: &home.paths,
        fetcher: Fetcher {
            curl: curl.unwrap_or(Path::new("/no/curl")).to_owned(),
            ..Fetcher::default()
        },
        wait: Duration::ZERO,
    }
}

type Done = (Result<ExitCode, String>, String);

fn told(run: impl FnOnce(&mut dyn Write) -> Result<ExitCode, String>) -> Done {
    let mut out = Vec::new();
    let done = run(&mut out);
    (done, String::from_utf8(out).unwrap())
}

fn update(home: &Home, wanted: &Wanted, answer: Answer) -> Done {
    told(|out| updating(home, None).update(&download(home), wanted, answer, out))
}

fn refused(home: &Home, wanted: &Wanted) -> String {
    let before = downloads::snapshot(&home.folder());
    let (done, out) = update(home, wanted, None);
    assert_eq!(out, "");
    assert_eq!(downloads::snapshot(&home.folder()), before);
    done.unwrap_err()
}

fn back(home: &Home, yes: bool, answer: Answer) -> Done {
    told(|out| updating(home, None).back(&download(home), yes, answer, out))
}

fn version(home: &Home) -> String {
    let record = record(home);
    assert!(package::holds_only(&home.folder(), &record.files).unwrap());
    record.version
}

fn record(home: &Home) -> Record {
    installed::record(&home.folder()).unwrap()
}

fn unconfirmed(home: &Home) -> Vec<String> {
    match pins::unconfirmed(&home.folder(), &[]) {
        None => Vec::new(),
        Some(pins::Unconfirmed::Tools(tools)) => tools,
        Some(pins::Unconfirmed::All) => panic!("nothing is confirmed"),
    }
}

fn answering<'a>(
    answers: &'a [bool],
    asked: &'a mut Vec<String>,
) -> impl FnMut(&str) -> bool + use<'a> {
    move |question| {
        asked.push(question.to_owned());
        answers[asked.len() - 1]
    }
}

fn all_confirmed(home: &Home) {
    let mut record = record(home);
    record.tools = pins::definitions(&home.folder(), &[]).unwrap();
    record.reads_confirmed = vec!["look".to_owned()];
    installed::keep(&home.folder(), &record).unwrap();
}

fn at_0_3_with_0_4_packed() -> (Home, PathBuf, String) {
    let home = home();
    let (first, _) = home.packed("first", &queue());
    home.added(&first);
    all_confirmed(&home);
    let (second, digest) = home.packed_from("second", &next(), REPO, NEXT_COMMIT);
    (home, second, digest)
}

#[test]
fn an_update_shows_what_is_new_and_waits_for_a_yes() {
    let (home, second, digest) = at_0_3_with_0_4_packed();
    let before = downloads::snapshot(&home.folder());
    let kept = record(&home);
    let (done, out) = update(&home, &from(&second), None);
    assert_eq!(done, Ok(ExitCode::from(1)));
    let link = format!("{REPO}/compare/{COMMIT}...{NEXT_COMMIT}");
    let opening = format!(
        "kim:queue would go from 0.3.0 to 0.4.0\nWhat changed in its source: {link}\nkim:queue 0.4.0, from the release files in {}\n  Its author built these files. They say they used commit ffffffffffff of {REPO}.\n",
        second.display()
    );
    assert!(out.starts_with(&opening), "{out}");
    for line in [
        "  a tool Claude can call: look\n",
        "  new: a tool Claude can call: peek\n",
        "  new: peek\n",
        "The tool peek is new\n",
        "The script engine lines changed\n",
    ] {
        assert!(out.contains(line), "{line}: {out}");
    }
    assert!(!out.contains("The tool look"), "{out}");
    let run = format!(
        "Run mozaic ext update kim:queue --from {} --expect {digest} --yes to update it.\n",
        second.display()
    );
    assert!(out.ends_with(&run), "{out}");
    let (done, out) = update(&home, &json(from(&second)), None);
    assert_eq!(done, Ok(ExitCode::from(1)));
    assert_eq!(
        out.lines().last().unwrap(),
        format!(
            "{{\"result\":\"update\",\"from\":\"0.3.0\",\"to\":\"0.4.0\",\"id\":\"{digest}\",\"link\":\"{link}\"}}"
        )
    );
    assert_eq!(downloads::snapshot(&home.folder()), before);
    assert_eq!(record(&home), kept);
}

#[test]
fn a_yes_without_a_terminal_confirms_no_new_read_tool_and_no_changed_engine() {
    let (home, second, digest) = at_0_3_with_0_4_packed();
    let wanted = Wanted {
        expect: Some(digest.clone()),
        ..json(yes(from(&second)))
    };
    let (done, out) = update(&home, &wanted, None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    let mut after: Vec<&str> = out.lines().rev().take(5).collect();
    after.reverse();
    assert_eq!(
        after[..4],
        [
            "scripts can't run on the lines engine until you run mozaic ext tools kim:queue in a terminal of your own",
            "kim:queue marks these tools as reads: peek",
            "your agent will ask before each use of peek; mozaic ext reads kim:queue on lets it call kim:queue's read tools without asking",
            "updated kim:queue to 0.4.0; Mozaic loads it within a few seconds",
        ]
    );
    assert!(after[4].starts_with("{\"result\":\"updated\",\"from\":\"0.3.0\",\"to\":\"0.4.0\""));
    assert_eq!(version(&home), "0.4.0");
    let record = record(&home);
    assert_eq!(record.reads_confirmed, ["look"]);
    assert_eq!(record.commit, NEXT_COMMIT);
    assert_eq!(record.archive.sha256, digest);
    assert_eq!(record.source, Source::Folder { path: second });
    assert_eq!(unconfirmed(&home), ["script-engine lines"]);
    let staging = home.paths.installed().join(".staging");
    assert_eq!(std::fs::read_dir(staging).unwrap().count(), 0);
}

#[test]
fn at_a_terminal_it_asks_to_update_and_then_about_the_read_tools_that_are_new() {
    for (answers, at, reads) in [
        (&[false][..], "0.3.0", &["look"][..]),
        (&[true, false], "0.4.0", &["look"]),
        (&[true, true], "0.4.0", &["look", "peek"]),
    ] {
        let (home, second, _) = at_0_3_with_0_4_packed();
        let mut asked = Vec::new();
        let mut answer = answering(answers, &mut asked);
        let (done, out) = update(&home, &from(&second), Some(&mut answer));
        drop(answer);
        assert!(done.is_ok());
        assert!(!out.contains("Run mozaic ext update"), "{out}");
        assert_eq!(
            asked,
            ["Update kim:queue?", reads::QUESTION][..answers.len()]
        );
        assert_eq!(version(&home), at);
        assert_eq!(record(&home).reads_confirmed, reads);
        assert_eq!(unconfirmed(&home), Vec::<String>::new());
    }
}

#[test]
fn a_yes_to_a_read_tool_covers_it_only_while_it_is_the_same_tool() {
    let (home, _, _) = at_0_3_with_0_4_packed();
    let mut changed = queue_at("0.4.0");
    let wit = WIT
        .replace("0.3.0", "0.4.0")
        .replace("look: func()", "look: func(what: string)");
    file(&mut changed, "wit/queue.wit", &wit);
    let (folder, _) = home.packed("changed", &changed);
    let (done, out) = update(&home, &yes(from(&folder)), None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(out.contains("The tool look changed\n"), "{out}");
    assert!(
        out.contains("your agent will ask before each use of look;"),
        "{out}"
    );
    assert!(record(&home).reads_confirmed.is_empty());
    let (again, _) = home.packed("again", &queue_at("0.5.0"));
    let mut same = queue_at("0.5.0");
    file(&mut same, "wit/queue.wit", &wit.replace("0.4.0", "0.5.0"));
    let (same, _) = home.packed("same", &same);
    assert_ne!(again, same);
    let (_, out) = update(&home, &yes(from(&same)), None);
    assert!(!out.contains("marks these tools as reads"), "{out}");
    assert!(record(&home).reads_confirmed.is_empty());
}

#[test]
fn what_is_there_already_is_up_to_date() {
    let (home, _, _) = at_0_3_with_0_4_packed();
    let digest = record(&home).archive.sha256;
    let wanted = nobody();
    assert_eq!(
        update(&home, &wanted, None),
        (
            Ok(ExitCode::SUCCESS),
            "kim:queue is up to date at 0.3.0\n".to_owned()
        )
    );
    assert_eq!(
        update(&home, &json(wanted), None).1,
        format!(
            "kim:queue is up to date at 0.3.0\n{{\"result\":\"current\",\"from\":\"0.3.0\",\"to\":\"0.3.0\",\"id\":\"{digest}\",\"link\":null}}\n"
        )
    );
}

#[test]
fn files_you_changed_are_put_back_even_at_the_same_version() {
    let (home, _, _) = at_0_3_with_0_4_packed();
    let wit = home.folder().join("wit/queue.wit");
    std::fs::write(&wit, WIT.replace("The list", "A list")).unwrap();
    assert_eq!(unconfirmed(&home), ["look"]);
    let (done, out) = update(&home, &yes(nobody()), None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(
        out.starts_with("The files in kim:queue's folder were changed after you installed it; updating puts the release's in their place\nkim:queue 0.3.0, from"),
        "{out}"
    );
    assert_eq!(std::fs::read_to_string(&wit).unwrap(), WIT);
    assert_eq!(version(&home), "0.3.0");
    assert_eq!(unconfirmed(&home), Vec::<String>::new());
    assert_eq!(
        back(&home, true, None).0.unwrap_err(),
        "the kim:queue 0.3.0 that Mozaic kept isn't as it was installed, so it can't be gone back to"
    );
    assert_eq!(version(&home), "0.3.0");
}

#[test]
fn a_release_changed_at_the_same_version_says_so_before_its_review() {
    let (home, _, _) = at_0_3_with_0_4_packed();
    let mut files = queue();
    file(&mut files, "ABOUT.md", "More words.");
    let (first, _) = home.packed("first", &files);
    let (_, out) = update(&home, &nobody(), None);
    let changed = format!(
        "the release in {} was changed after you installed it\nkim:queue 0.3.0, from",
        first.display()
    );
    assert!(out.starts_with(&changed), "{out}");
    let (other, _) = home.packed("other", &files);
    let (_, out) = update(&home, &from(&other), None);
    let another = format!(
        "the release in {} holds another 0.3.0 than the one you have\n",
        other.display()
    );
    assert!(out.starts_with(&another), "{out}");
}

#[test]
fn an_older_release_is_installed_only_when_it_is_named() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    update(&home, &yes(from(&second)), None).0.unwrap();
    home.packed("second", &queue());
    let (done, out) = update(&home, &yes(nobody()), None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    let second = second.display();
    assert_eq!(
        out,
        format!(
            "the release in {second} is 0.3.0, older than the 0.4.0 you have; pass --from {second} to go back\n"
        )
    );
    assert_eq!(version(&home), "0.4.0");
    let named = yes(from(Path::new(&second.to_string())));
    let (done, out) = update(&home, &named, None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(out.contains(UNREAD), "{out}");
    assert_eq!(version(&home), "0.3.0");
}

#[test]
fn another_package_or_another_repository_is_refused() {
    let (home, _, _) = at_0_3_with_0_4_packed();
    let (other, _) = home.packed("other", &named("kim:other"));
    assert_eq!(
        refused(&home, &yes(from(&other))),
        format!(
            "the release in {} can't be installed: it holds kim:other, not kim:queue",
            other.display()
        )
    );
    let elsewhere = "https://github.com/new/home";
    let (moved, _) = home.packed_from("moved", &next(), elsewhere, COMMIT);
    assert_eq!(
        refused(&home, &yes(from(&moved))),
        format!(
            "the release in {} can't be installed: its release names {elsewhere}; add it from there, after mozaic ext remove kim:queue. Its data stays.",
            moved.display()
        )
    );
    let (same, _) = home.packed_from("same", &next(), "https://github.com/Kim/Queue", COMMIT);
    assert_eq!(
        update(&home, &yes(from(&same)), None).0,
        Ok(ExitCode::SUCCESS)
    );
}

#[test]
fn an_archive_other_than_the_one_reviewed_isnt_installed() {
    let (home, second, now) = at_0_3_with_0_4_packed();
    let wanted = Wanted {
        expect: Some("0".repeat(64)),
        ..yes(from(&second))
    };
    let why = refused(&home, &wanted);
    assert!(
        why.contains(&format!(
            "changed after you looked at it: it's at {now} now"
        )),
        "{why}"
    );
}

#[test]
fn a_release_that_wouldnt_load_is_refused_and_the_old_one_stays() {
    let (home, _, _) = at_0_3_with_0_4_packed();
    let mut files = next();
    file(
        &mut files,
        "mozaic.toml",
        "[uses]\n\"kim:other\" = \">=0.3\"\n",
    );
    file(
        &mut files,
        "wit/queue.wit",
        "package kim:queue@0.4.0;\n\ninterface reacts {\n  use kim:other/facts@0.3.0.{queued};\n}\n",
    );
    files.remove("folds.wasm");
    files.remove("lines.wasm");
    let (late, _) = home.packed("late", &files);
    let why = refused(&home, &yes(from(&late)));
    assert!(
        why.ends_with("it works with kim:other >=0.3, which isn't installed"),
        "{why}"
    );
    assert_eq!(version(&home), "0.3.0");
}

#[test]
fn a_version_that_cant_be_read_is_updated_with_nothing_marked_new() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    std::fs::write(home.folder().join("wit/queue.wit"), "package").unwrap();
    let (done, out) = update(&home, &yes(from(&second)), None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(
        out.contains(
            "\nThe version you have can't be read, so nothing is marked new.\nkim:queue 0.4.0\n"
        ),
        "{out}"
    );
    assert!(!out.contains("  new: "), "{out}");
    assert!(out.contains("The tool peek is new\n"), "{out}");
    assert_eq!(version(&home), "0.4.0");
}

#[test]
fn a_download_without_its_record_cant_be_updated() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    let kept = home.paths.installed().join(".records/kim-queue.json");
    std::fs::write(kept, "{").unwrap();
    for done in [
        update(&home, &yes(from(&second)), None),
        back(&home, true, None),
    ] {
        let why = done.0.unwrap_err();
        assert!(
            why.starts_with(
                "what Mozaic kept about kim:queue can't be read, so it can't be updated ("
            ) && why.ends_with("; remove it and add it again. Its data stays."),
            "{why}"
        );
    }
}

#[test]
fn a_record_or_files_that_change_while_it_asks_stop_the_update() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    let mut turns_reads_off = |_: &str| {
        let mut record = record(&home);
        record.reads_confirmed = Vec::new();
        installed::keep(&home.folder(), &record).unwrap();
        true
    };
    let (done, _) = update(&home, &from(&second), Some(&mut turns_reads_off));
    assert_eq!(
        done.unwrap_err(),
        "kim:queue changed while you were looking at it; run it again"
    );
    assert!(record(&home).reads_confirmed.is_empty());
    let staging = home.paths.installed().join(".staging");
    let mut tampers = |_: &str| {
        let folder = std::fs::read_dir(&staging).unwrap().next().unwrap();
        let file = folder.unwrap().path().join("files/lines.wasm");
        std::fs::write(file, "a third").unwrap();
        true
    };
    let (done, _) = update(&home, &from(&second), Some(&mut tampers));
    assert!(
        done.unwrap_err()
            .contains("changed after they were checked")
    );
    assert_eq!(version(&home), "0.3.0");
    let mut removes_it = |_: &str| {
        if home.folder().exists() {
            download(&home).trash(&home.paths).unwrap();
        }
        true
    };
    let (done, _) = update(&home, &from(&second), Some(&mut removes_it));
    assert!(done.unwrap_err().contains("changed while"));
    assert!(!home.folder().exists());
}

#[test]
fn a_fork_is_told_from_the_download_under_it() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    let yours = home.paths.your_extensions();
    let fork = downloads::holding(&yours.join("queue"), QUEUE, "0.5.0");
    let args = |name: &str| vec![name.to_owned()];
    assert_eq!(
        of_a_download(&home.paths, &args("queue")).unwrap_err(),
        "queue is your fork of kim:queue; mozaic ext update kim:queue updates the download under it"
    );
    let (done, out) = update(&home, &yes(from(&second)), None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(
        out.ends_with(&format!(
            "updated kim:queue to 0.4.0; your fork in {} keeps running\n",
            fork.display()
        )),
        "{out}"
    );
    downloads::holding(&yours.join("mine"), "me:mine", "0.1.0");
    assert_eq!(of_a_download(&home.paths, &args("mine")), Ok(None));
    assert_eq!(of_a_download(&home.paths, &args("nothing")), Ok(None));
    std::os::unix::fs::symlink(&fork, yours.join("linked")).unwrap();
    assert_eq!(of_a_download(&home.paths, &args("linked")), Ok(None));
}

#[test]
fn going_back_and_then_back_again_returns_to_the_newer_one() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    let first = record(&home);
    assert_eq!(
        back(&home, true, None).0.unwrap_err(),
        "there's no earlier kim:queue to go back to"
    );
    update(&home, &yes(from(&second)), None).0.unwrap();
    let newer = record(&home);
    let (done, out) = back(&home, false, None);
    assert_eq!(done, Ok(ExitCode::from(1)));
    assert_eq!(
        out,
        format!(
            "{UNREAD}Run mozaic ext update kim:queue --back --yes to go back from 0.4.0 to 0.3.0.\n"
        )
    );
    for (answer, at) in [(false, "0.4.0"), (true, "0.3.0")] {
        let mut asked = Vec::new();
        let answers = [answer];
        let mut asks = answering(&answers, &mut asked);
        let (done, out) = back(&home, false, Some(&mut asks));
        drop(asks);
        assert!(done.is_ok() && out.starts_with(UNREAD), "{out}");
        assert_eq!(asked, ["Go back from 0.4.0 to 0.3.0?"]);
        assert_eq!(version(&home), at);
    }
    assert_eq!(record(&home), first);
    assert_eq!(unconfirmed(&home), Vec::<String>::new());
    assert_eq!(
        back(&home, true, None),
        (
            Ok(ExitCode::SUCCESS),
            "kim:queue is back at 0.4.0; Mozaic loads it within a few seconds\n".to_owned()
        )
    );
    assert_eq!(version(&home), "0.4.0");
    assert_eq!(record(&home), newer);
    assert_eq!(unconfirmed(&home), ["script-engine lines"]);
}

#[test]
fn going_back_doesnt_turn_on_read_tools_you_turned_off_since() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    update(&home, &yes(from(&second)), None).0.unwrap();
    let mut newer = record(&home);
    newer.reads_confirmed = Vec::new();
    installed::keep(&home.folder(), &newer).unwrap();
    let (_, out) = back(&home, true, None);
    assert!(
        out.contains("your agent will ask before each use of look;"),
        "{out}"
    );
    assert_eq!(version(&home), "0.3.0");
    assert!(record(&home).reads_confirmed.is_empty());
}

#[test]
fn going_back_from_a_version_that_cant_be_read_turns_on_no_read_tool() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    update(&home, &yes(from(&second)), None).0.unwrap();
    let mut newer = record(&home);
    newer.reads_confirmed = Vec::new();
    installed::keep(&home.folder(), &newer).unwrap();
    std::fs::write(home.folder().join("mozaic.toml"), "[[").unwrap();
    back(&home, true, None).0.unwrap();
    assert_eq!(version(&home), "0.3.0");
    assert!(record(&home).reads_confirmed.is_empty());
}

#[test]
fn an_earlier_version_that_wouldnt_load_isnt_gone_back_to() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    update(&home, &yes(from(&second)), None).0.unwrap();
    let previous = home.paths.installed().join(".previous");
    let folder = previous.join("kim-queue");
    std::fs::write(folder.join("mozaic.toml"), "brand-new = true\n").unwrap();
    let kept = previous.join("kim-queue.json");
    let mut record: Record = serde_json::from_slice(&std::fs::read(&kept).unwrap()).unwrap();
    record.files = downloads::files_in(&folder);
    std::fs::write(&kept, serde_json::to_vec(&record).unwrap()).unwrap();
    let why = back(&home, true, None).0.unwrap_err();
    assert!(
        why.starts_with("kim:queue 0.3.0 can't run in this Mozaic: "),
        "{why}"
    );
    assert_eq!(version(&home), "0.4.0");
}

#[test]
fn an_update_cut_short_is_finished_first_and_can_still_be_gone_back_from() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    let first = record(&home);
    let installed = home.paths.installed();
    let staged = installed.join(".staging/cut");
    std::fs::create_dir_all(&staged).unwrap();
    let files = staged.join("files");
    for (path, bytes) in next() {
        let file = files.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    let new = Record {
        version: "0.4.0".to_owned(),
        files: downloads::files_in(&files),
        archive: installed::Archive {
            size: 1,
            sha256: home.packed("second", &next()).1,
        },
        ..first.clone()
    };
    swap::tests::cut_short(&installed, &staged, &new);
    let (done, out) = update(&home, &from(&second), None);
    assert_eq!(
        (done, &*out),
        (Ok(ExitCode::SUCCESS), "kim:queue is up to date at 0.4.0\n")
    );
    assert!(!staged.exists());
    assert_eq!(back(&home, true, None).0, Ok(ExitCode::SUCCESS));
    assert_eq!(version(&home), "0.3.0");
    assert_eq!(record(&home), first);
}

#[test]
fn an_update_that_cant_keep_the_old_version_leaves_what_the_next_command_needs() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    let first = record(&home);
    let previous = home.paths.installed().join(".previous");
    std::fs::write(&previous, "").unwrap();
    let why = update(&home, &yes(from(&second)), None).0.unwrap_err();
    assert!(
        why.starts_with("kim:queue was left half changed: "),
        "{why}"
    );
    std::fs::remove_file(&previous).unwrap();
    let (_, out) = update(&home, &nobody(), None);
    assert!(out.starts_with("kim:queue is up to date"), "{out}");
    back(&home, true, None).0.unwrap();
    assert_eq!(version(&home), "0.3.0");
    assert_eq!(record(&home), first);
}

#[test]
fn a_command_that_finds_the_downloads_busy_changes_nothing() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    let installed = home.paths.installed();
    let changing = staging::alone(&installed, Duration::ZERO).unwrap();
    assert!(refused(&home, &yes(from(&second))).starts_with("another mozaic ext command"));
    drop(changing);
    let mut alone = None;
    let mut starts_another = |_: &str| {
        alone.get_or_insert_with(|| staging::alone(&installed, Duration::ZERO).unwrap());
        true
    };
    let (done, _) = update(&home, &from(&second), Some(&mut starts_another));
    assert!(done.unwrap_err().starts_with("another mozaic ext command"));
    drop(alone);
    assert_eq!(version(&home), "0.3.0");
}

struct GitHub {
    curl: PathBuf,
}

impl GitHub {
    fn of(home: &Home) -> Self {
        let root = home.dir.path().join("github");
        std::fs::create_dir_all(&root).unwrap();
        let curl = root.join("curl");
        std::fs::write(
            &curl,
            format!(
                "#!/bin/sh\nfor url; do :; done\nanswer() {{ printf '\\nmozaic-answered %s %s\\n' \"$1\" \"$2\" >&2; }}\ncase \"$url\" in\n{REPO}/releases/latest/*) answer 302 \"{REPO}/releases/download/$(cat '{0}/latest')/{DESCRIPTION}\" ;;\n{REPO}/releases/download/*)\n  file=\"{0}/${{url#*/releases/download/}}\"\n  [ -f \"$file\" ] || {{ answer 404 ''; exit 22; }}\n  cat \"$file\"; answer 200 '' ;;\n*) answer 500 ''; exit 22 ;;\nesac\n",
                root.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
        GitHub { curl }
    }

    fn releases(&self, tag: &str, packed: &Path) {
        let root = self.curl.parent().unwrap();
        let at = root.join(tag);
        std::fs::create_dir_all(&at).unwrap();
        for name in [DESCRIPTION, ARCHIVE] {
            std::fs::copy(packed.join(name), at.join(name)).unwrap();
        }
        std::fs::write(root.join("latest"), tag).unwrap();
    }

    fn update(&self, home: &Home, wanted: &Wanted) -> Done {
        told(|out| updating(home, Some(&self.curl)).update(&download(home), wanted, None, out))
    }
}

fn rev(tag: &str) -> Wanted {
    Wanted {
        rev: Some(tag.to_owned()),
        ..nobody()
    }
}

fn from_github(home: &Home, pinned: bool) {
    let source = Source::Github {
        tag: "v0.3.0".to_owned(),
        pinned,
    };
    let record = Record {
        source,
        ..record(home)
    };
    installed::keep(&home.folder(), &record).unwrap();
}

fn github(tag: &str, pinned: bool) -> Source {
    Source::Github {
        tag: tag.to_owned(),
        pinned,
    }
}

#[test]
fn a_download_from_github_follows_its_latest_release_and_a_pinned_one_stays() {
    let (home, second, digest) = at_0_3_with_0_4_packed();
    from_github(&home, true);
    let hub = GitHub::of(&home);
    hub.releases("v0.3.0", &home.dir.path().join("first"));
    hub.releases("v0.4.0", &second);
    assert_eq!(
        hub.update(&home, &yes(nobody())),
        (
            Ok(ExitCode::SUCCESS),
            "kim:queue is pinned at v0.3.0; pass --rev to move it\nkim:queue is up to date at 0.3.0\n"
                .to_owned()
        )
    );
    let (done, out) = hub.update(&home, &rev("v0.4.0"));
    assert_eq!(done, Ok(ExitCode::from(1)));
    assert!(
        out.ends_with(&format!(
            "Run mozaic ext update kim:queue --rev v0.4.0 --expect {digest} --yes to update it.\n"
        )),
        "{out}"
    );
    hub.update(&home, &yes(rev("v0.4.0"))).0.unwrap();
    assert_eq!(record(&home).source, github("v0.4.0", true));
    let mut files = next();
    file(&mut files, "ABOUT.md", "More words.");
    let (changed, digest) = home.packed("changed", &files);
    hub.releases("v0.4.0", &changed);
    let (_, out) = hub.update(&home, &yes(nobody()));
    assert!(
        out.contains("release v0.4.0 was changed after you installed it\n"),
        "{out}"
    );
    assert_eq!(record(&home).archive.sha256, digest);
    assert_eq!(record(&home).source, github("v0.4.0", true));
    let (home, second, digest) = at_0_3_with_0_4_packed();
    from_github(&home, false);
    let hub = GitHub::of(&home);
    hub.releases("v0.3.0", &home.dir.path().join("first"));
    hub.releases("v0.4.0", &second);
    let (_, out) = hub.update(&home, &nobody());
    assert!(
        out.ends_with(&format!(
            "Run mozaic ext update kim:queue --expect {digest} --yes to update it.\n"
        )),
        "{out}"
    );
    hub.update(&home, &yes(nobody())).0.unwrap();
    assert_eq!(record(&home).source, github("v0.4.0", false));
    hub.releases("v0.3.0", &home.dir.path().join("first"));
    assert_eq!(
        hub.update(&home, &yes(nobody())),
        (
            Ok(ExitCode::SUCCESS),
            "the latest release is 0.3.0, older than the 0.4.0 you have; pass --rev v0.3.0 to go back\n"
                .to_owned()
        )
    );
    hub.update(&home, &yes(rev("v0.3.0"))).0.unwrap();
    assert_eq!(version(&home), "0.3.0");
    assert_eq!(record(&home).source, github("v0.3.0", true));
}

#[test]
fn a_download_from_github_never_comes_from_anywhere_else() {
    let (home, second, _) = at_0_3_with_0_4_packed();
    from_github(&home, false);
    assert_eq!(
        refused(&home, &yes(from(&second))),
        "kim:queue came from GitHub; remove it first to try one from a folder. Its data stays."
    );
    let hub = GitHub::of(&home);
    let (done, out) = hub.update(&home, &rev("v9"));
    assert_eq!((done, &*out), (Ok(ExitCode::from(NO_RELEASE)), ""));
    assert_eq!(
        no_release(&record(&home), &rev("v9")),
        format!(
            "{REPO} has no prebuilt release named v9 Mozaic can install, so kim:queue stays at 0.3.0"
        )
    );
    let mut elsewhere = record(&home);
    elsewhere.repo = second.display().to_string();
    installed::keep(&home.folder(), &elsewhere).unwrap();
    assert!(refused(&home, &yes(nobody())).ends_with("which isn't on GitHub"));
}

#[test]
fn a_folder_that_holds_no_release_now_says_how_to_name_another() {
    let (home, _, _) = at_0_3_with_0_4_packed();
    let first = home.dir.path().canonicalize().unwrap().join("first");
    std::fs::remove_dir_all(&first).unwrap();
    assert_eq!(
        update(&home, &yes(nobody()), None).0,
        Ok(ExitCode::from(NO_RELEASE))
    );
    assert_eq!(
        no_release(&record(&home), &nobody()),
        format!(
            "{} has no prebuilt release Mozaic can install, so kim:queue stays at 0.3.0; --from <folder> names another",
            first.display()
        )
    );
}

#[test]
fn its_flags_are_read_and_going_back_takes_only_a_yes() {
    let args =
        |list: &[&str]| -> Vec<String> { list.iter().map(|arg| (*arg).to_owned()).collect() };
    let digest = "a".repeat(64);
    let full = args(&[
        "--json",
        QUEUE,
        "--from=/a b",
        "--expect",
        &digest,
        "--rev",
        "v1",
        "--build",
        "--yes",
    ]);
    assert_eq!(
        wanted(&full).unwrap(),
        Wanted {
            name: QUEUE.to_owned(),
            rev: Some("v1".to_owned()),
            from: Some("/a b".into()),
            expect: Some(digest.clone()),
            yes: true,
            json: true,
            back: false,
        }
    );
    let back = Wanted {
        back: true,
        ..yes(nobody())
    };
    assert_eq!(wanted(&args(&[QUEUE, "--back", "--yes"])), Ok(back));
    for wrong in [
        &["--back"][..],
        &[QUEUE, "--from"],
        &[QUEUE, "--prebuilt"],
        &[QUEUE, "--back", "--json"],
        &[QUEUE, "--back", "--rev", "v1"],
        &[QUEUE, "--back", "--from", "/a"],
        &[QUEUE, "--back", "--expect", &digest],
    ] {
        assert_eq!(wanted(&args(wrong)).unwrap_err(), crate::USAGE, "{wrong:?}");
    }
}
