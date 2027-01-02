use std::cell::RefCell;

use super::*;
use crate::updating::tests::{
    self as updates, Home, Kind, NAME, NOTIFIES, built_as, commit, git, looks, put, source,
    with_an_update,
};

type Done = (Result<ExitCode, String>, String);

const REACTOR: &str = include_str!("../../../../../fixtures/components/reactor.wat");
const READS: &str = "[[tool]]\nfunction = \"section\"\nreads = true\n";
const ENGINE: &str = "[[script-engine]]\nlanguage = \"lines\"\nfile = \"lines.wasm\"\ndescription = \"One call a line.\"\n";

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_owned()).collect()
}

fn nothing_added() -> Home {
    let home = with_an_update(Kind::Crate);
    std::fs::remove_dir_all(&home.folder).unwrap();
    home
}

fn built_new(folder: &Path) -> Result<(), String> {
    built_as(folder, "new folds", Some(NOTIFIES))
}

fn never_built(_: &Path) -> Result<(), String> {
    panic!("nothing may be built")
}

fn head(folder: &Path) -> String {
    git(folder, &["rev-parse", "HEAD"])
}

fn url(home: &Home) -> String {
    home.theirs.display().to_string()
}

fn add_of(home: &Home) -> Wanted {
    Wanted {
        what: url(home),
        ..Wanted::default()
    }
}

fn update_of() -> Wanted {
    Wanted {
        what: NAME.to_owned(),
        ..Wanted::default()
    }
}

fn expecting(wanted: Wanted, commit: &str) -> Wanted {
    Wanted {
        expect: Some(commit.to_owned()),
        yes: true,
        ..wanted
    }
}

fn told(run: impl FnOnce(&mut dyn Write) -> Result<ExitCode, String>) -> Done {
    let mut out = Vec::new();
    let done = run(&mut out);
    (done, String::from_utf8(out).unwrap())
}

fn added(
    home: &Home,
    wanted: &Wanted,
    build: &dyn Fn(&Path) -> Result<(), String>,
    answer: Answer,
) -> Done {
    told(|out| updates::sources(home, build).add(wanted, answer, out))
}

fn updated(
    home: &Home,
    wanted: &Wanted,
    build: &dyn Fn(&Path) -> Result<(), String>,
    answer: Answer,
) -> Done {
    let after = &mut |_| Ok(());
    told(|out| updates::sources(home, build).update(wanted, answer, out, after))
}

fn nothing_staged(home: &Home) {
    let left: Vec<_> = std::fs::read_dir(home.paths.cache.join(ADDING))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, [".lock"]);
}

#[test]
fn a_commit_other_than_the_one_reviewed_is_refused_before_anything_is_built() {
    let another = "0".repeat(40);
    let refused = |now: &str| {
        Err(format!(
            "pr-watch changed after you looked at it: it's at {now} now, not {another}; look at it again"
        ))
    };
    let home = with_an_update(Kind::Crate);
    let (before, now) = (looks(&home), head(&home.theirs));
    let (done, _) = updated(&home, &expecting(update_of(), &another), &never_built, None);
    assert_eq!(done, refused(&now));
    assert_eq!(looks(&home), before);
    nothing_staged(&home);

    let home = nothing_added();
    let wanted = expecting(add_of(&home), &another);
    let (done, _) = added(&home, &wanted, &never_built, None);
    assert_eq!(done, refused(&head(&home.theirs)));
    assert!(!home.folder.exists());
    nothing_staged(&home);
}

#[test]
fn the_commit_reviewed_goes_in_and_isnt_a_pin() {
    let home = with_an_update(Kind::Crate);
    let now = head(&home.theirs);
    let (done, _) = updated(&home, &expecting(update_of(), &now), &built_new, None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert_eq!(looks(&home).head, now);
    assert_eq!(pin_of(&home.folder), None);

    let home = nothing_added();
    let now = head(&home.theirs);
    let (done, _) = added(&home, &expecting(add_of(&home), &now), &built_new, None);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert_eq!(head(&home.folder), now);
    assert_eq!(pin_of(&home.folder), None);
    nothing_staged(&home);
}

#[test]
fn what_to_run_next_names_the_commit_you_looked_at() {
    let home = with_an_update(Kind::Crate);
    let now = head(&home.theirs);
    let builds = |wanted: Wanted| Wanted {
        build: true,
        ..wanted
    };
    let rev = Wanted {
        rev: Some(now.clone()),
        ..update_of()
    };
    for (wanted, run) in [
        (
            update_of(),
            format!("update pr-watch --expect {now} --yes to build and update it."),
        ),
        (
            builds(rev),
            format!("update pr-watch --rev {now} --expect {now} --yes to update it."),
        ),
    ] {
        let (done, said) = updated(&home, &wanted, &built_new, None);
        assert_eq!(done, Ok(ExitCode::from(1)));
        assert!(
            said.ends_with(&format!("\nRun mozaic ext {run}\n")),
            "{said}"
        );
    }
    let home = nothing_added();
    let (url, now) = (url(&home), head(&home.theirs));
    for (wanted, what) in [
        (add_of(&home), "build and add it"),
        (builds(add_of(&home)), "add it"),
    ] {
        let (_, said) = added(&home, &wanted, &built_new, None);
        let run = format!("\nRun mozaic ext add {url} --expect {now} --yes to {what}.\n");
        assert!(said.ends_with(&run), "{said}");
    }
}

#[test]
fn json_asks_nothing_and_ends_with_where_it_got_to() {
    let steps = |wanted: Wanted| {
        let wanted = Wanted {
            json: true,
            ..wanted
        };
        let build = Wanted {
            build: true,
            ..wanted.clone()
        };
        let yes = Wanted {
            yes: true,
            ..wanted.clone()
        };
        [wanted, build, yes]
    };
    let says = |(done, said): Done, code: u8, result: &str, from: Option<&str>, id: &str| {
        assert_eq!(done, Ok(ExitCode::from(code)), "{said}");
        let last: serde_json::Value = serde_json::from_str(said.lines().last().unwrap()).unwrap();
        assert_eq!(
            last,
            serde_json::json!({"result": result, "from": from, "to": "0.2.0", "id": id, "link": null})
        );
        assert!(!said.contains("Run mozaic ext"), "{said}");
    };
    let mut nobody = |question: &str| panic!("{question}");
    let results = [("build", 1), ("add", 1), ("added", 0)];

    let home = nothing_added();
    put(&home.theirs, "mozaic.toml", READS);
    let now = commit(&home.theirs, "Reads");
    for (wanted, (result, code)) in steps(add_of(&home)).iter().zip(results) {
        let done = added(&home, wanted, &built_new, Some(&mut nobody));
        says(done, code, result, None, &now);
    }
    assert!(reads::held_back(&home.folder));

    let home = with_an_update(Kind::Crate);
    let now = head(&home.theirs);
    let results = [("build", 1), ("update", 1), ("updated", 0)];
    for (wanted, (result, code)) in steps(update_of()).iter().zip(results) {
        let done = updated(&home, wanted, &built_new, Some(&mut nobody));
        says(done, code, result, Some("0.1.0"), &now);
    }
    let [wanted, ..] = steps(update_of());
    let done = updated(&home, &wanted, &never_built, Some(&mut nobody));
    says(done, 0, "current", Some("0.2.0"), &now);
}

#[test]
fn at_a_terminal_each_question_is_asked_in_turn() {
    let home = nothing_added();
    put(&home.theirs, "mozaic.toml", READS);
    commit(&home.theirs, "Reads");
    let asked = RefCell::new(Vec::new());
    let mut yes = |question: &str| {
        asked.borrow_mut().push(question.to_owned());
        true
    };
    let (done, said) = added(&home, &add_of(&home), &built_new, Some(&mut yes));
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(!said.contains("Run mozaic ext"), "{said}");
    assert!(!reads::held_back(&home.folder));
    source(&home.theirs, Kind::Crate, "0.3.0");
    commit(&home.theirs, "Third");
    let (done, said) = updated(&home, &update_of(), &built_new, Some(&mut yes));
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(said.contains("\n+# 0.3.0\n"), "{said}");
    assert_eq!(
        asked.take(),
        [
            "Build pr-watch?",
            "Add pr-watch?",
            reads::QUESTION,
            "Read the whole code diff?",
            "Build the update of pr-watch?",
            "Update pr-watch?",
        ]
    );
}

#[test]
fn yes_at_a_terminal_lets_no_read_tool_or_script_engine_through() {
    let home = nothing_added();
    let offers = |engine: &str| {
        put(&home.theirs, "mozaic.toml", &format!("{READS}{ENGINE}"));
        put(&home.theirs, "lines.wasm", engine);
        commit(&home.theirs, engine);
    };
    let yes = |wanted: Wanted| Wanted {
        yes: true,
        ..wanted
    };
    let mut only_the_diff = |question: &str| {
        assert_eq!(question, "Read the whole code diff?");
        false
    };
    offers("one");
    let (done, said) = added(
        &home,
        &yes(add_of(&home)),
        &built_new,
        Some(&mut only_the_diff),
    );
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(reads::held_back(&home.folder));
    assert!(said.contains(&waiting(NAME, "lines")), "{said}");
    offers("two");
    let (done, said) = updated(
        &home,
        &yes(update_of()),
        &built_new,
        Some(&mut only_the_diff),
    );
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert!(said.contains(&waiting(NAME, "lines")), "{said}");
}

#[test]
fn an_updates_link_compares_the_two_commits_on_github_and_nowhere_else() {
    for url in [
        "https://github.com/kim/pr-watch.git",
        "git@github.com:kim/pr-watch",
    ] {
        assert_eq!(
            compared(url, "aa", "bb").as_deref(),
            Some("https://github.com/kim/pr-watch/compare/aa...bb")
        );
    }
    for url in ["https://gitlab.com/kim/pr-watch", "/Users/kim/pr-watch"] {
        assert_eq!(compared(url, "aa", "bb"), None);
    }
}

fn in_this_mozaic(home: &Home) -> Home {
    let dir = tempfile::tempdir().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let paths = Paths {
        builtins: dir.path().join("builtins"),
        ..Paths::under(home.dir.path(), &repo)
    };
    std::fs::create_dir_all(&paths.builtins).unwrap();
    Home {
        dir,
        paths,
        theirs: home.theirs.clone(),
        folder: home.folder.clone(),
    }
}

fn updated_in_this_mozaic(home: &Home, reactor: &str, yes: bool) -> Done {
    let home = in_this_mozaic(home);
    let build = |folder: &Path| {
        let wasm = wat::parse_str(reactor).unwrap();
        std::fs::write(folder.join("reactor.wasm"), wasm).map_err(|error| error.to_string())
    };
    let wanted = Wanted {
        build: true,
        yes,
        ..update_of()
    };
    let sources = Sources {
        loads: &mozaicd::check_folder,
        ..updates::sources(&home, &build)
    };
    told(|out| sources.update(&wanted, None, out, &mut |_| Ok(())))
}

#[test]
fn a_version_that_builds_but_doesnt_load_leaves_the_old_one_untouched() {
    let home = with_an_update(Kind::Crate);
    let before = looks(&home);
    for yes in [false, true] {
        let (done, said) = updated_in_this_mozaic(&home, "(component)", yes);
        assert_eq!(
            done.unwrap_err(),
            "pr-watch 0.2.0 can't run in this Mozaic: its reactor was built for a different Mozaic: no export `handle` found"
        );
        assert!(!said.contains("It can"), "{said}");
        assert_eq!(looks(&home), before);
    }
    let (done, _) = updated_in_this_mozaic(&home, REACTOR, true);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert_eq!(looks(&home).head, head(&home.theirs));
}

#[test]
fn a_version_whose_uses_cant_be_read_is_updated_to_one_that_can() {
    let home = with_an_update(Kind::Crate);
    put(&home.folder, "mozaic.toml", "[uses]\nmozaic = \"newest\"\n");
    let broken = commit(&home.folder, "Broken");
    git(&home.folder, &["config", COMMIT, &broken]);
    let (done, _) = updated_in_this_mozaic(&home, REACTOR, true);
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert_eq!(looks(&home).head, head(&home.theirs));
}

#[test]
fn another_add_of_the_same_repository_never_changes_what_this_one_built() {
    let home = nothing_added();
    let shown = head(&home.theirs);
    let meanwhile = |folder: &Path| {
        built_new(folder)?;
        source(&home.theirs, Kind::Crate, "0.3.0");
        commit(&home.theirs, "Third");
        let builds = Wanted {
            build: true,
            ..add_of(&home)
        };
        let another = |folder: &Path| built_as(folder, "another's folds", None);
        let (done, said) = added(&home, &builds, &another, None);
        assert_eq!(done, Ok(ExitCode::from(1)), "{said}");
        Ok(())
    };
    let wanted = Wanted {
        yes: true,
        ..add_of(&home)
    };
    let (done, said) = added(&home, &wanted, &meanwhile, None);
    assert_eq!(done, Ok(ExitCode::SUCCESS), "{said}");
    assert!(said.contains(&format!("commit   {shown}")), "{said}");
    assert_eq!(head(&home.folder), shown);
    let folds = std::fs::read(home.folder.join("folds.wasm")).unwrap();
    assert_eq!(folds, b"new folds");
    assert_eq!(git(&home.folder, &["status", "--porcelain"]), "");
}

#[test]
fn one_added_while_the_question_waited_stays_as_it_is() {
    let home = nothing_added();
    let mut elsewhere = |question: &str| {
        if question == "Add pr-watch?" {
            let wanted = Wanted {
                yes: true,
                ..add_of(&home)
            };
            added(&home, &wanted, &built_new, None).0.unwrap();
        }
        true
    };
    let (done, _) = added(&home, &add_of(&home), &built_new, Some(&mut elsewhere));
    assert_eq!(
        done.unwrap_err(),
        "pr-watch is yours already; mozaic ext update pr-watch takes in its changes"
    );
}

#[test]
fn each_commit_is_built_at_a_path_cargo_has_built_no_other_commit_at() {
    let home = nothing_added();
    put(&home.theirs, MANIFEST, "[package]\nname = \"x\"\n");
    let first = commit(&home.theirs, "A crate");
    let staged = || Staged::of(&home.paths, &url(&home), None, Duration::ZERO).unwrap();
    let before = staged();
    put(&home.theirs, "ABOUT.md", "More.\n");
    let second = commit(&home.theirs, "More");
    let after = staged();
    for (staged, sha) in [(&before, &first), (&after, &second)] {
        staged.write_workspace(&home.paths).unwrap();
        assert_eq!(head(&staged.folder), *sha);
        let root = staged.staging.folder();
        let text = std::fs::read_to_string(root.join(MANIFEST)).unwrap();
        let workspace: toml::Table = text.parse().unwrap();
        let member = format!("{sha}/{}", repo_name(&url(&home)));
        assert_eq!(root.join(&member), staged.folder);
        assert_eq!(
            workspace["workspace"]["members"],
            toml::Value::Array(vec![member.into()])
        );
        assert!(root.join(".cargo/config.toml").is_file());
    }
}

fn exported(wasm: &[u8]) -> Vec<String> {
    wasmparser::Parser::new(0)
        .parse_all(wasm)
        .filter_map(|payload| match payload.unwrap() {
            wasmparser::Payload::ExportSection(exports) => Some(exports),
            _ => None,
        })
        .flatten()
        .map(|export| export.unwrap().name.to_owned())
        .collect()
}

#[test]
#[ignore = "runs cargo"]
fn a_commit_cloned_before_another_was_built_is_still_built_from_its_own_code() {
    let home = nothing_added();
    put(
        &home.theirs,
        MANIFEST,
        "[package]\nname = \"x\"\nedition = \"2024\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n",
    );
    let target = home.dir.path().join("target");
    let staged = ["first", "second"].map(|name| {
        let code = format!("#[unsafe(no_mangle)]\npub extern \"C\" fn {name}() {{}}\n");
        put(&home.theirs, "src/lib.rs", &code);
        commit(&home.theirs, name);
        let staged = Staged::of(&home.paths, &url(&home), None, Duration::ZERO).unwrap();
        staged.write_workspace(&home.paths).unwrap();
        (name, staged)
    });
    for (name, staged) in &staged {
        let output = crate::tools::command("cargo")
            .current_dir(&staged.folder)
            .args(["build", "--quiet", "--offline", "--target"])
            .arg("wasm32-unknown-unknown")
            .arg("--target-dir")
            .arg(&target)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let wasm = std::fs::read(target.join("wasm32-unknown-unknown/debug/x.wasm")).unwrap();
        assert!(exported(&wasm).iter().any(|own| own == name), "{name}");
    }
}

#[test]
fn expect_takes_a_whole_commit_and_json_goes_with_any_step() {
    let sha = "A1".repeat(20);
    let parsed = wanted(&args(&["url", "--build", "--json", "--expect", &sha])).unwrap();
    assert_eq!(
        parsed,
        Wanted {
            what: "url".to_owned(),
            expect: Some("a1".repeat(20)),
            build: true,
            json: true,
            ..Wanted::default()
        }
    );
    assert_eq!(
        wanted(&args(&["url", "--expect=a1b2c3"])).unwrap_err(),
        "\"a1b2c3\" isn't a commit's whole id, which has 40 hex digits"
    );
    for refused in [
        &["url", "--expect"][..],
        &["pr-watch", "--back"],
        &["pr-watch", "--from", "/x"],
    ] {
        assert_eq!(wanted(&args(refused)).unwrap_err(), crate::USAGE);
    }
}
