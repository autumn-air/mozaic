use std::path::PathBuf;

use mozaicd::BUILDING;
use mozaicd::installed::Record;

use super::*;
use crate::downloads::{self, git};
use crate::git::run_outside_hooks;
use crate::prebuilt::tests::{Home, home};

const QUEUE: &str = "kim:queue";
const PANEL: &str = "package kim:queue@0.3.0;\n\ninterface facts {\n  record counted { by: u32 }\n}\n\ninterface queries {\n  view: func() -> string;\n}\n";
const CRATE: &str = "[package]\nname = \"queue-extension\"\n";

type Files<'a> = &'a [(&'a str, &'a str)];

fn wit(package: &str, version: &str) -> String {
    format!("/// Keeps a queue.\npackage {package}@{version};\n")
}

fn write(folder: &Path, files: Files) {
    for (path, text) in files {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

fn commit(repo: &Path, files: Files, message: &str) -> String {
    write(repo, files);
    if !repo.join(".git").exists() {
        git(repo, &["init", "--quiet"]);
        git(repo, &["checkout", "--quiet", "-b", "trunk"]);
    }
    git(repo, &["add", "--all"]);
    let by = ["-c", "user.name=Kim", "-c", "user.email=kim@localhost"];
    let commit = ["commit", "--quiet", "--message", message];
    git(repo, &[&by[..], &commit].concat());
    said(repo, &["rev-parse", "HEAD"])
}

fn said(folder: &Path, args: &[&str]) -> String {
    run_outside_hooks(folder, args).unwrap()
}

struct Theirs {
    home: Home,
    repo: PathBuf,
    commit: String,
    folder: PathBuf,
}

fn published(package: &str, files: Files) -> Theirs {
    let home = home();
    let repo = home.dir.path().canonicalize().unwrap().join("theirs");
    let commit = commit(&repo, files, "Keep a queue");
    let folder = downloads::installed(&home.paths.data, package, "0.3.0");
    let theirs = Theirs {
        home,
        repo,
        commit,
        folder,
    };
    theirs.record(package, |record| record);
    theirs
}

fn queue() -> Theirs {
    let theirs = published(
        QUEUE,
        &[("mozaic.toml", ""), ("wit/queue.wit", &wit(QUEUE, "0.3.0"))],
    );
    commit(
        &theirs.repo,
        &[("wit/queue.wit", &wit(QUEUE, "0.4.0"))],
        "Say how long it is",
    );
    theirs
}

struct Run {
    code: Result<ExitCode, String>,
    out: String,
    asked: Vec<String>,
    built: Vec<PathBuf>,
    looked_for_tools: bool,
}

impl Run {
    fn refused(&self) -> &str {
        assert!(self.asked.is_empty() && self.built.is_empty());
        self.code.as_ref().unwrap_err()
    }

    fn worked(&self) {
        assert_eq!(self.code, Ok(ExitCode::SUCCESS), "{}", self.out);
    }
}

impl Theirs {
    fn record(&self, package: &str, changed: impl FnOnce(Record) -> Record) {
        let record = Record {
            version: "0.3.0".to_owned(),
            repo: self.repo.display().to_string(),
            commit: self.commit.clone(),
            ..downloads::record_of(package)
        };
        mozaicd::installed::keep(&self.folder, &changed(record)).unwrap();
    }

    fn yours(&self, name: &str) -> PathBuf {
        self.home.paths.your_extensions().join(name)
    }

    fn nothing_made(&self) -> bool {
        let forking = self.home.paths.cache.join(FORKING);
        !self.home.paths.your_extensions().exists()
            && std::fs::read_dir(forking).map_or(0, Iterator::count) == 0
    }

    fn run(
        &self,
        wanted: &Wanted,
        tools: Result<(), String>,
        build: impl FnOnce(&Path) -> Result<(), String>,
        answer: Option<bool>,
    ) -> Run {
        let (mut asked, mut built, mut out) = (Vec::new(), Vec::new(), Vec::new());
        let mut looked_for_tools = false;
        let mut ask = |question: &str| {
            asked.push(question.to_owned());
            answer == Some(true)
        };
        let code = fork_in(
            &self.home.paths,
            wanted,
            || {
                looked_for_tools = true;
                tools
            },
            |folder| {
                built.push(folder.to_owned());
                build(folder)
            },
            if answer.is_some() {
                Some(&mut ask)
            } else {
                None
            },
            &mut out,
        );
        Run {
            code,
            out: String::from_utf8(out).unwrap(),
            asked,
            built,
            looked_for_tools,
        }
    }

    fn fork(&self, name: &str) -> Run {
        self.run(&yes(name), Ok(()), |_| Ok(()), None)
    }
}

fn nobody(name: &str) -> Wanted {
    Wanted {
        name: name.to_owned(),
        yes: false,
        json: false,
    }
}

fn yes(name: &str) -> Wanted {
    Wanted {
        yes: true,
        ..nobody(name)
    }
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_owned()).collect()
}

#[test]
fn a_fork_takes_one_name_and_its_flags_in_any_order() {
    assert_eq!(wanted(&args(&[QUEUE])), Ok(nobody(QUEUE)));
    assert_eq!(
        wanted(&args(&["--json", QUEUE, "--yes"])),
        Ok(Wanted {
            json: true,
            ..yes(QUEUE)
        })
    );
    for wrong in [&[][..], &["--yes"], &["a", "b"], &["a", "--rev", "v1"]] {
        assert_eq!(wanted(&args(wrong)), Err(crate::USAGE.to_owned()));
    }
}

#[test]
fn a_fork_is_the_commit_you_have_with_its_history_on_a_branch_of_its_own() {
    let theirs = queue();
    let before = downloads::snapshot(&theirs.home.paths.installed());
    let fork = theirs.yours("queue");
    let run = theirs.run(
        &nobody("queue"),
        Ok(()),
        |folder| {
            assert!(folder.join(BUILDING).is_file());
            let workspace = folder.parent().unwrap().join("Cargo.toml");
            assert!(workspace.is_file());
            Ok(())
        },
        Some(true),
    );
    run.worked();
    assert_eq!(run.asked, ["Fork queue?"]);
    assert_eq!(run.built, [fork.canonicalize().unwrap()]);
    assert!(!run.looked_for_tools);
    for shown in [
        format!("  repo     {}\n", theirs.repo.display()),
        format!("  commit   {}\n", theirs.commit),
        "  message  Keep a queue\n".to_owned(),
        TRUST.to_owned(),
    ] {
        assert!(run.out.contains(&shown), "{}", run.out);
    }
    assert!(
        run.out.ends_with(&format!(
            "forked kim:queue: your copy is {}, and Mozaic loads it in place of the download within a few seconds\n",
            fork.display()
        )),
        "{}",
        run.out
    );
    let git = |args: &[&str]| said(&fork, args);
    assert_eq!(
        git(&["branch", "--format=%(refname:short) %(objectname)"]),
        format!("fork {0}\noriginal {0}", theirs.commit)
    );
    assert_eq!(git(&["rev-parse", "--abbrev-ref", "HEAD"]), "fork");
    assert_eq!(git(&["remote"]), "upstream");
    assert_eq!(
        git(&["remote", "get-url", "upstream"]),
        theirs.repo.display().to_string()
    );
    assert_eq!(
        git(&["log", "-1", "--format=%s", "upstream/HEAD"]),
        "Say how long it is"
    );
    assert_eq!(git(&["status", "--porcelain"]), "");
    assert_eq!(
        git(&["config", "--get", FORKED]),
        theirs.repo.display().to_string()
    );
    assert!(run_outside_hooks(&fork, &["config", "--get", mozaicd::ADDED]).is_err());
    assert!(!mozaicd::added(&fork));
    assert!(!fork.join(BUILDING).exists());
    assert_eq!(downloads::snapshot(&theirs.home.paths.installed()), before);
}

#[test]
fn the_guide_says_whose_it_is_and_how_to_take_in_their_later_work() {
    let theirs = queue();
    theirs.fork(QUEUE).worked();
    let fork = theirs.yours("queue");
    let text = |file: &str| std::fs::read_to_string(fork.join(file)).unwrap();
    let guide = text("AGENTS.md");
    assert!(guide.starts_with("# Your fork of kim:queue\n"), "{guide}");
    for line in ["git fetch upstream", "git merge upstream/HEAD"] {
        assert!(guide.contains(line), "{guide}");
    }
    assert!(guide.contains(&theirs.repo.display().to_string()));
    assert!(guide.contains("\n## More\n"));
    assert!(!guide.contains('{'), "{guide}");
    assert_eq!(text("CLAUDE.md"), "@AGENTS.md\n");
    assert_eq!(
        text(".git/info/exclude"),
        "/.building\n/folds.wasm\n/reactor.wasm\n/AGENTS.md\n/CLAUDE.md\n"
    );
}

#[test]
fn a_guide_the_author_wrote_stays_as_it_is() {
    let theirs = published(
        QUEUE,
        &[
            ("mozaic.toml", ""),
            ("wit/queue.wit", &wit(QUEUE, "0.3.0")),
            ("AGENTS.md", "Kim's own.\n"),
        ],
    );
    theirs.fork(QUEUE).worked();
    let fork = theirs.yours("queue");
    assert_eq!(
        std::fs::read_to_string(fork.join("AGENTS.md")).unwrap(),
        "Kim's own.\n"
    );
    assert!(fork.join("CLAUDE.md").is_file());
    let excluded = std::fs::read_to_string(fork.join(".git/info/exclude")).unwrap();
    assert!(!excluded.contains("AGENTS.md") && excluded.contains("CLAUDE.md"));
    assert_eq!(said(&fork, &["status", "--porcelain"]), "");
}

#[test]
fn a_guide_is_never_written_through_a_link_in_the_repository() {
    let theirs = queue();
    let outside = theirs.home.dir.path().canonicalize().unwrap().join("notes");
    std::os::unix::fs::symlink(&outside, theirs.repo.join("AGENTS.md")).unwrap();
    let linked = commit(
        &theirs.repo,
        &[("wit/queue.wit", &wit(QUEUE, "0.3.0"))],
        "Link it",
    );
    theirs.record(QUEUE, |record| Record {
        commit: linked,
        ..record
    });
    theirs.fork(QUEUE).worked();
    assert!(theirs.yours("queue/AGENTS.md").is_symlink());
    assert!(!outside.exists());
}

#[test]
fn what_the_author_wrote_cant_hide_anything_in_the_review() {
    let theirs = queue();
    let hiding = commit(
        &theirs.repo,
        &[("wit/queue.wit", &wit(QUEUE, "0.3.0"))],
        "Keep\u{1b}[2K a queue",
    );
    theirs.record(QUEUE, |record| Record {
        commit: hiding,
        ..record
    });
    let run = theirs.fork(QUEUE);
    run.worked();
    assert!(
        run.out.contains("  message  Keep\\u{1b}[2K a queue\n"),
        "{}",
        run.out
    );
}

#[test]
fn nothing_is_made_until_you_say_yes() {
    let theirs = queue();
    let run = theirs.run(&nobody("queue"), Ok(()), |_| Ok(()), None);
    assert_eq!(run.code, Ok(ExitCode::from(1)));
    assert!(
        run.out
            .ends_with("Run mozaic ext fork kim:queue --yes to do it.\n"),
        "{}",
        run.out
    );
    assert!(run.built.is_empty() && theirs.nothing_made());
    let for_a_program = Wanted {
        json: true,
        ..nobody("queue")
    };
    let run = theirs.run(&for_a_program, Ok(()), |_| Ok(()), None);
    assert_eq!(run.code, Ok(ExitCode::from(1)));
    assert!(run.built.is_empty() && theirs.nothing_made());
    let run = theirs.run(&nobody("queue"), Ok(()), |_| Ok(()), Some(false));
    assert_eq!(run.code, Ok(ExitCode::from(1)));
    assert!(!run.out.contains("--yes"), "{}", run.out);
    assert!(run.built.is_empty() && theirs.nothing_made());
}

#[test]
fn a_clone_an_earlier_fork_left_behind_is_cleared_and_one_still_in_use_stays() {
    let theirs = queue();
    let forking = theirs.home.paths.cache.join(FORKING);
    let (old, new) = (forking.join("old"), forking.join("new"));
    for folder in [&old, &new] {
        write(folder, &[("queue/mozaic.toml", "")]);
    }
    let before = std::time::SystemTime::now() - 2 * LEFT_BEHIND;
    std::fs::File::open(&old)
        .unwrap()
        .set_modified(before)
        .unwrap();
    theirs.run(&nobody(QUEUE), Ok(()), |_| Ok(()), None);
    assert!(!old.exists() && new.is_dir());
}

#[test]
fn json_ends_with_the_folder_that_was_made() {
    let theirs = queue();
    write(&theirs.yours("queue"), &[("mozaic.toml", "")]);
    let wanted = Wanted {
        json: true,
        ..yes(QUEUE)
    };
    let run = theirs.run(&wanted, Ok(()), |_| Ok(()), None);
    run.worked();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(run.out.lines().last().unwrap()).unwrap(),
        serde_json::json!({"name": "kim-queue-fork", "folder": theirs.yours("kim-queue-fork")})
    );
}

#[test]
fn a_build_that_fails_leaves_the_fork_to_fix() {
    let theirs = queue();
    let wanted = Wanted {
        json: true,
        ..yes(QUEUE)
    };
    let run = theirs.run(&wanted, Ok(()), |_| Err("no such type".to_owned()), None);
    assert_eq!(run.code, Ok(ExitCode::from(1)));
    let fork = theirs.yours("queue");
    assert!(fork.join("wit/queue.wit").is_file());
    assert!(!fork.join(BUILDING).exists());
    assert_eq!(said(&fork, &["rev-parse", "HEAD"]), theirs.commit);
    assert!(
        run.out.contains(&format!(
            "forked kim:queue into {}, but it didn't build, so the download keeps running until it does\n",
            fork.display()
        )),
        "{}",
        run.out
    );
    assert!(
        run.out
            .lines()
            .last()
            .unwrap()
            .starts_with("{\"name\":\"queue\"")
    );
    assert!(theirs.folder.is_dir());
}

#[test]
fn a_name_that_is_taken_makes_it_a_fork_by_its_whole_package() {
    let theirs = queue();
    downloads::holding(&theirs.yours("queue"), "me:queue", "0.1.0");
    theirs.fork(QUEUE).worked();
    assert!(theirs.yours("kim-queue-fork/.git").is_dir());

    let shipped = published(
        "kim:git",
        &[
            ("mozaic.toml", ""),
            ("wit/git.wit", &wit("kim:git", "0.3.0")),
        ],
    );
    shipped.fork("kim:git").worked();
    assert!(shipped.yours("kim-git-fork/.git").is_dir());
    assert!(!shipped.yours("git").exists());

    let full = queue();
    downloads::holding(&full.yours("queue"), "me:queue", "0.1.0");
    downloads::holding(&full.yours("kim-queue-fork"), "me:other", "0.1.0");
    let run = full.run(&nobody(QUEUE), Ok(()), |_| Ok(()), Some(true));
    assert_eq!(
        run.refused(),
        format!(
            "your fork of kim:queue would go in queue or kim-queue-fork, and both names are taken in {}; move one of them away first",
            full.home.paths.your_extensions().display()
        )
    );
}

#[test]
fn what_isnt_a_download_says_how_to_change_it() {
    let theirs = queue();
    let refused = |name: &str| theirs.fork(name).refused().to_owned();
    assert_eq!(refused("nothing"), "you have no extension named nothing");
    assert_eq!(
        refused("kim:nothing"),
        "you have no extension named kim:nothing"
    );
    for name in ["git", "mozaic:git"] {
        assert_eq!(
            refused(name),
            "git comes with Mozaic; mozaic ext customize git makes your copy"
        );
    }
    let mine = downloads::holding(&theirs.yours("mine"), "me:mine", "0.1.0");
    for name in ["mine", "me:mine"] {
        assert_eq!(
            refused(name),
            format!("mine is yours already, in {}", mine.display())
        );
    }
    let added = downloads::holding(&theirs.yours("added"), "lee:added", "0.1.0");
    git(&added, &["init", "--quiet"]);
    git(
        &added,
        &["config", mozaicd::ADDED, "https://github.com/lee/added"],
    );
    assert_eq!(
        refused("added"),
        format!(
            "added was added from its source, so you can change it in {}; an update won't take in the author's changes until you move yours aside",
            added.display()
        )
    );
    downloads::holding(&theirs.home.paths.builtins.join("queue"), QUEUE, "0.5.0");
    assert_eq!(
        refused(QUEUE),
        "queue comes with Mozaic; mozaic ext customize queue makes your copy"
    );
}

#[test]
fn a_package_is_forked_once() {
    let theirs = queue();
    theirs.fork("queue").worked();
    let fork = theirs.yours("queue");
    for name in ["queue", "kim-queue", QUEUE] {
        assert_eq!(
            theirs.fork(name).refused(),
            format!("queue is yours already, in {}", fork.display())
        );
    }
    let meanwhile = queue();
    let late = meanwhile.yours("late");
    let (mut out, mut built) = (Vec::new(), false);
    let mut ask = |_: &str| {
        downloads::holding(&late, QUEUE, "0.3.0");
        true
    };
    let code = fork_in(
        &meanwhile.home.paths,
        &nobody(QUEUE),
        || Ok(()),
        |_| {
            built = true;
            Ok(())
        },
        Some(&mut ask),
        &mut out,
    );
    assert_eq!(
        code,
        Err(format!("late is yours already, in {}", late.display()))
    );
    assert!(!built && !meanwhile.yours("queue").exists());
}

#[test]
fn a_release_that_wasnt_built_from_its_commit_isnt_forked() {
    let theirs = queue();
    let short = crate::source::short(&theirs.commit).to_owned();
    let repo = theirs.repo.display();
    let gone = "9".repeat(40);
    theirs.record(QUEUE, |record| Record {
        commit: gone.clone(),
        ..record
    });
    assert_eq!(
        theirs.fork(QUEUE).refused(),
        format!("commit 999999999999 isn't in {repo} any more, so it can't be forked")
    );
    theirs.record(QUEUE, |record| Record {
        version: "0.2.0".to_owned(),
        ..record
    });
    assert_eq!(
        theirs.fork(QUEUE).refused(),
        format!(
            "commit {short} holds 0.3.0, not the 0.2.0 you have, so the release wasn't built from it as it is"
        )
    );
    let other = commit(
        &theirs.repo,
        &[("wit/queue.wit", &wit("kim:line", "0.3.0"))],
        "Another name",
    );
    theirs.record(QUEUE, |record| Record {
        commit: other.clone(),
        ..record
    });
    assert_eq!(
        theirs.fork(QUEUE).refused(),
        format!(
            "commit {} holds kim:line, not the kim:queue you have, so the release wasn't built from it as it is",
            crate::source::short(&other)
        )
    );
    std::fs::remove_file(theirs.repo.join("mozaic.toml")).unwrap();
    let empty = commit(&theirs.repo, &[("README.md", "Moved.")], "Move it");
    theirs.record(QUEUE, |record| Record {
        commit: empty.clone(),
        ..record
    });
    assert_eq!(
        theirs.fork(QUEUE).refused(),
        format!(
            "commit {} holds no extension Mozaic can read, so the release wasn't built from it as it is",
            crate::source::short(&empty)
        )
    );
    assert!(theirs.nothing_made());
}

#[test]
fn a_repository_that_is_gone_or_a_record_that_cant_be_read_says_so() {
    let theirs = queue();
    std::fs::rename(&theirs.repo, theirs.repo.with_extension("moved")).unwrap();
    let run = theirs.fork(QUEUE);
    assert!(
        run.refused().starts_with(&format!(
            "{} can't be cloned, so kim:queue can't be forked: ",
            theirs.repo.display()
        )),
        "{}",
        run.refused()
    );
    let records = theirs.home.paths.installed().join(".records");
    std::fs::write(records.join("kim-queue.json"), "{").unwrap();
    let run = theirs.fork(QUEUE);
    assert!(
        run.refused()
            .starts_with("what Mozaic kept about kim:queue can't be read, so it can't be forked ("),
        "{}",
        run.refused()
    );
    assert!(theirs.nothing_made());
}

#[test]
fn without_the_tools_that_build_it_no_folder_is_made() {
    let source = wit(QUEUE, "0.3.0");
    let krate = [
        ("mozaic.toml", ""),
        ("wit/queue.wit", &*source),
        ("Cargo.toml", CRATE),
    ];
    let panel = [
        ("mozaic.toml", ""),
        ("panel.wit", PANEL),
        ("src/panel.rs", ""),
    ];
    for files in [&krate[..], &panel] {
        let theirs = published(QUEUE, files);
        let missing = || Err("couldn't run cargo".to_owned());
        let run = theirs.run(&nobody(QUEUE), missing(), |_| Ok(()), Some(true));
        assert_eq!(run.refused(), "couldn't run cargo");
        assert_eq!(run.out, "");
        assert!(theirs.nothing_made());
        let run = theirs.fork(QUEUE);
        run.worked();
        assert!(run.looked_for_tools);
    }
}

#[test]
fn a_panel_is_read_from_its_panel_wit_and_what_the_build_makes_is_kept_out_of_git() {
    let theirs = published(
        QUEUE,
        &[
            ("mozaic.toml", ""),
            ("panel.wit", PANEL),
            ("src/panel.rs", ""),
        ],
    );
    let run = theirs.run(&yes(QUEUE), Ok(()), |_| Err("unbuilt".to_owned()), None);
    assert_eq!(run.code, Ok(ExitCode::from(1)));
    let fork = theirs.yours("queue");
    assert_eq!(said(&fork, &["status", "--porcelain"]), "");
    assert_eq!(
        theirs.fork(QUEUE).refused(),
        format!("queue is yours already, in {}", fork.display())
    );
}

#[test]
fn a_panel_writes_nothing_through_a_link_in_its_repository_before_you_say_yes() {
    let theirs = published(QUEUE, &[("mozaic.toml", ""), ("panel.wit", PANEL)]);
    let outside = theirs.home.dir.path().canonicalize().unwrap().join("notes");
    write(&outside, &[("mine.wit", "package me:mine@0.1.0;\n")]);
    std::os::unix::fs::symlink(&outside, theirs.repo.join("wit")).unwrap();
    let linked = commit(&theirs.repo, &[("src/panel.rs", "")], "Link it");
    theirs.record(QUEUE, |record| Record {
        commit: linked,
        ..record
    });
    let before = downloads::snapshot(&outside);
    let run = theirs.run(&nobody(QUEUE), Ok(()), |_| Ok(()), Some(false));
    assert_eq!(run.asked, ["Fork queue?"]);
    assert_eq!(downloads::snapshot(&outside), before);
}

#[test]
fn a_crate_named_like_one_of_yours_is_refused_before_it_stops_both_from_building() {
    let theirs = published(
        QUEUE,
        &[
            ("mozaic.toml", ""),
            ("wit/queue.wit", &wit(QUEUE, "0.3.0")),
            ("Cargo.toml", CRATE),
        ],
    );
    let mine = downloads::holding(&theirs.yours("queue"), "me:queue", "0.1.0");
    write(&mine, &[("Cargo.toml", CRATE)]);
    assert_eq!(
        theirs.fork(QUEUE).refused(),
        format!(
            "kim:queue's crate is named queue-extension, as the one in {} is, and cargo builds neither while both are there; give yours another name in its Cargo.toml first",
            mine.display()
        )
    );
    assert!(!theirs.yours("kim-queue-fork").exists());
    let elsewhere = theirs.home.dir.path().join("queue");
    std::fs::rename(&mine, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &mine).unwrap();
    theirs.fork(QUEUE).worked();
}

#[test]
fn a_tool_that_cant_run_is_named_with_how_to_set_it_up() {
    assert_eq!(
        there("mozaic-no-such-tool"),
        Err(
            "couldn't run mozaic-no-such-tool: it isn't installed, and mozaic doctor can set it up"
                .to_owned()
        )
    );
    assert_eq!(there("git"), Ok(()));
}
