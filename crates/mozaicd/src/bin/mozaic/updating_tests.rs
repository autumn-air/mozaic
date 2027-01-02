use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::process::{Command, ExitCode};

use mozaicd::Paths;

use super::*;
use crate::share::{Sources, Wanted};
use crate::staging::WAIT;

pub const NAME: &str = "pr-watch";
const TOOL: &str = "[[tool]]\nfunction = \"section\"\n";
pub const IGNORED: &str = "/.building\n/folds.wasm\n/reactor.wasm\n";
const WATCHES: &str = r#"(module (import "mozaic:reactor/host@0.1.0" "watch" (func)))"#;
pub const NOTIFIES: &str = r#"(module (import "mozaic:reactor/host@0.1.0" "notify" (func)))"#;
pub const BEFORE_ITS_DONE: [Step; 5] = [
    Step::Kept,
    Step::Marked,
    Step::Reset,
    Step::Placed,
    Step::Recorded,
];
const PUTTING_BACK: [Step; 3] = [Step::BackReset, Step::BackPlaced, Step::BackRecorded];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Crate,
    Panel,
}

pub struct Home {
    pub dir: tempfile::TempDir,
    pub paths: Paths,
    pub theirs: PathBuf,
    pub folder: PathBuf,
}

#[derive(Debug, PartialEq)]
pub struct Looks {
    pub head: String,
    config: Vec<Option<String>>,
    files: BTreeMap<PathBuf, Vec<u8>>,
}

fn run(program: &str, folder: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let output = command.current_dir(folder).args(args).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    output.status.success().then_some(said)
}

pub fn git(folder: &Path, args: &[&str]) -> String {
    run("git", folder, args).unwrap_or_else(|| panic!("git {args:?} failed"))
}

pub fn put(folder: &Path, name: &str, text: &str) {
    let path = folder.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

pub fn commit(folder: &Path, message: &str) -> String {
    git(folder, &["add", "--all"]);
    let name = ["-c", "user.name=T", "-c", "user.email=t@localhost"];
    let args = [&name[..], &["commit", "--quiet", "--message", message]].concat();
    git(folder, &args);
    git(folder, &["rev-parse", "HEAD"])
}

fn crate_wit(version: &str) -> String {
    format!(
        "package acme:pr-watch@{version};\n\ninterface requests {{\n  /// The rows at {version}.\n  section: func() -> result<_, string>;\n}}\n"
    )
}

fn panel_wit(version: &str) -> String {
    format!(
        "package acme:pr-watch@{version};\n\ninterface facts {{\n  /// A line at {version}.\n  record line-added {{\n    text: string,\n  }}\n}}\n\ninterface queries {{\n  /// The lines at {version}.\n  section: func() -> string;\n}}\n"
    )
}

pub fn source(theirs: &Path, kind: Kind, version: &str) {
    match kind {
        Kind::Crate => {
            put(theirs, ".gitignore", IGNORED);
            put(theirs, "wit/pr-watch.wit", &crate_wit(version));
        }
        Kind::Panel => {
            put(theirs, ".gitignore", &format!("{IGNORED}/wit/\n"));
            put(theirs, panel::SOURCE, &panel_wit(version));
            put(theirs, panel::CODE, &format!("// {version}\n"));
        }
    }
    put(theirs, "mozaic.toml", &format!("{TOOL}# {version}\n"));
}

pub fn built_as(folder: &Path, folds: &str, reactor: Option<&str>) -> Result<(), String> {
    put(folder, "folds.wasm", folds);
    if let Some(reactor) = reactor {
        std::fs::write(
            folder.join("reactor.wasm"),
            wat::parse_str(reactor).unwrap(),
        )
        .unwrap();
    }
    if panel::is_panel(folder) {
        panel::write_installed(folder)?;
    }
    Ok(())
}

pub fn built_new(folder: &Path) -> Result<(), String> {
    built_as(folder, "new folds", Some(NOTIFIES))
}

fn confirmed(home: &Home) {
    let dirs = crate::bump::wit_dirs(&home.paths).unwrap();
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    let tools = pins::definitions(&home.folder, &dirs).unwrap();
    assert_eq!(tools.len(), 1);
    pins::pin(&home.folder, &tools).unwrap();
}

fn added(kind: Kind, reactor: Option<&str>) -> Home {
    let dir = tempfile::tempdir().unwrap();
    let sdk = dir.path().join("sdk");
    std::fs::create_dir_all(sdk.join("wit")).unwrap();
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    std::fs::copy(workspace, sdk.join("Cargo.toml")).unwrap();
    let paths = Paths::under(dir.path(), &sdk);
    let theirs = dir.path().join("theirs");
    std::fs::create_dir_all(&theirs).unwrap();
    git(&theirs, &["init", "--quiet"]);
    source(&theirs, kind, "0.1.0");
    let sha = commit(&theirs, "First");
    let yours = paths.your_extensions();
    std::fs::create_dir_all(&yours).unwrap();
    let url = theirs.display().to_string();
    git(&yours, &["clone", "--quiet", &url, NAME]);
    let folder = yours.join(NAME);
    git(&folder, &["config", ADDED, &url]);
    git(&folder, &["config", COMMIT, &sha]);
    built_as(&folder, "old folds", reactor).unwrap();
    let home = Home {
        dir,
        paths,
        theirs,
        folder,
    };
    confirmed(&home);
    home
}

pub fn with_an_update(kind: Kind) -> Home {
    let home = added(kind, Some(WATCHES));
    source(&home.theirs, kind, "0.2.0");
    put(&home.theirs, "ABOUT.md", "New in this version.\n");
    commit(&home.theirs, "Second");
    home
}

pub fn looks(home: &Home) -> Looks {
    let keys = [COMMIT, ADDED, PINNED, pins::PINNED];
    let files = files_under(&home.folder)
        .unwrap()
        .into_iter()
        .filter(|path| !path.starts_with(home.folder.join(".git")))
        .map(|path| {
            let bytes = std::fs::read(&path).unwrap();
            (path.strip_prefix(&home.folder).unwrap().to_owned(), bytes)
        })
        .collect();
    Looks {
        head: git(&home.folder, &["rev-parse", "HEAD"]),
        config: keys.map(|key| config(&home.folder, key)).to_vec(),
        files,
    }
}

fn settled(home: &Home) {
    assert_eq!(config(&home.folder, UPDATING), None);
    assert!(!home.folder.join(KEPT).exists());
    assert_eq!(git(&home.folder, &["status", "--porcelain"]), "");
}

pub fn sources<'a>(home: &'a Home, build: &'a dyn Fn(&Path) -> Result<(), String>) -> Sources<'a> {
    Sources {
        paths: &home.paths,
        wait: Duration::ZERO,
        build,
        loads: &|_, _, _| Ok(()),
    }
}

fn updated_with(
    home: &Home,
    rev: Option<&str>,
    mut agree: impl FnMut() -> bool,
    after: After<'_>,
) -> Result<ExitCode, String> {
    let wanted = Wanted {
        what: NAME.to_owned(),
        build: true,
        rev: rev.map(str::to_owned),
        ..Wanted::default()
    };
    let mut answer = |question: &str| question.starts_with("Update ") && agree();
    let out = &mut std::io::sink();
    sources(home, &built_new).update(&wanted, Some(&mut answer), out, after)
}

fn updated_at_once(
    home: &Home,
    build: &dyn Fn(&Path) -> Result<(), String>,
    after: After<'_>,
) -> Result<ExitCode, String> {
    let wanted = Wanted {
        what: NAME.to_owned(),
        yes: true,
        ..Wanted::default()
    };
    sources(home, build).update(&wanted, None, &mut std::io::sink(), after)
}

fn updated(home: &Home, yes: bool) -> Result<ExitCode, String> {
    updated_with(home, None, || yes, &mut |_| Ok(()))
}

pub fn stopped_after(home: &Home, yes: bool, last: Step, failing: Option<Step>) {
    let reached = Cell::new(false);
    let stopped = catch_unwind(AssertUnwindSafe(|| {
        updated_with(home, None, || yes, &mut |step| {
            if step == last {
                reached.set(true);
                resume_unwind(Box::new(()));
            }
            if failing == Some(step) {
                return Err("no space left".to_owned());
            }
            Ok(())
        })
    }));
    assert!(stopped.is_err() && reached.get(), "{last:?}");
}

fn has_the_new_version(home: &Home, kind: Kind) {
    settled(home);
    let now = looks(home);
    let newest = git(&home.theirs, &["rev-parse", "HEAD"]);
    assert_eq!(now.head, newest);
    assert_eq!(now.config[0].as_deref(), Some(newest.as_str()));
    assert_eq!(now.files[Path::new("folds.wasm")], b"new folds");
    assert_eq!(
        now.files[Path::new("reactor.wasm")],
        wat::parse_str(NOTIFIES).unwrap()
    );
    let wit = String::from_utf8_lossy(&now.files[Path::new("wit/pr-watch.wit")]).into_owned();
    assert!(wit.contains("@0.2.0"), "{wit}");
    assert_eq!(wit.contains("record-line-added"), kind == Kind::Panel);
    let tools = pins::pinned(&home.folder).unwrap().unwrap();
    assert!(tools["section"].contains("at 0.2.0"), "{tools:?}");
}

#[test]
fn an_update_brings_the_new_source_build_and_tools() {
    for kind in [Kind::Crate, Kind::Panel] {
        let home = with_an_update(kind);
        assert_eq!(updated(&home, true), Ok(ExitCode::SUCCESS));
        has_the_new_version(&home, kind);
        let workspace = home.paths.your_extensions().join("Cargo.toml");
        assert!(workspace.is_file());
    }
}

fn stopped_at_each_step(kind: Kind) {
    let home = with_an_update(kind);
    let before = looks(&home);
    for last in BEFORE_ITS_DONE {
        stopped_after(&home, true, last, None);
        assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
        assert_eq!(looks(&home), before, "{kind:?} {last:?}");
        assert_eq!(config(&home.folder, UPDATING), None);
    }
    stopped_after(&home, true, Step::Reset, None);
    assert_eq!(updated(&home, true), Ok(ExitCode::SUCCESS));
    has_the_new_version(&home, kind);
}

#[test]
fn an_update_stopped_at_any_step_leaves_the_old_version_for_the_next_one() {
    stopped_at_each_step(Kind::Crate);
}

#[test]
fn a_panels_update_stopped_at_any_step_leaves_the_old_version_for_the_next_one() {
    stopped_at_each_step(Kind::Panel);
}

#[test]
fn an_update_stopped_once_its_mark_is_gone_is_done() {
    let home = with_an_update(Kind::Crate);
    stopped_after(&home, true, Step::Unmarked, None);
    assert!(home.folder.join(KEPT).exists());
    assert_eq!(updated(&home, false), Ok(ExitCode::SUCCESS));
    std::fs::remove_dir_all(home.folder.join(KEPT)).unwrap();
    has_the_new_version(&home, Kind::Crate);
}

#[test]
fn a_step_that_fails_puts_the_old_version_back_at_once_and_says_why() {
    for kind in [Kind::Crate, Kind::Panel] {
        let home = with_an_update(kind);
        let before = looks(&home);
        for failing in [Step::Reset, Step::Placed, Step::Recorded] {
            let said = updated_with(&home, None, || true, &mut |step| {
                if step == failing {
                    return Err("no space left".to_owned());
                }
                Ok(())
            })
            .unwrap_err();
            assert_eq!(
                said,
                format!(
                    "pr-watch couldn't be updated, so {} was put back: no space left",
                    short(&before.head)
                )
            );
            assert_eq!(looks(&home), before, "{kind:?} {failing:?}");
            settled(&home);
        }
    }
}

fn put_back_twice(kind: Kind) {
    let home = with_an_update(kind);
    let before = looks(&home);
    for last in PUTTING_BACK {
        stopped_after(&home, true, last, Some(Step::Recorded));
        assert!(config(&home.folder, UPDATING).is_some());
        assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
        assert_eq!(looks(&home), before, "{kind:?} {last:?}");
        settled(&home);
    }
}

#[test]
fn putting_the_old_version_back_can_be_stopped_and_done_again() {
    put_back_twice(Kind::Crate);
}

#[test]
fn putting_an_old_panel_back_can_be_stopped_and_done_again() {
    put_back_twice(Kind::Panel);
}

#[test]
fn what_couldnt_be_put_back_is_put_back_by_the_next_update() {
    let home = with_an_update(Kind::Crate);
    let before = looks(&home);
    let said = updated_with(&home, None, || true, &mut |step| match step {
        Step::Placed => Err("no space left".to_owned()),
        Step::BackPlaced => Err("still none".to_owned()),
        _ => Ok(()),
    })
    .unwrap_err();
    assert_eq!(
        said,
        format!(
            "pr-watch couldn't be updated (no space left), and {} couldn't be put back (still none); run mozaic ext update pr-watch to put it back",
            short(&before.head)
        )
    );
    assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
    assert_eq!(looks(&home), before);
}

#[test]
fn a_built_file_only_one_version_has_goes_with_it() {
    let home = added(Kind::Crate, None);
    source(&home.theirs, Kind::Crate, "0.2.0");
    commit(&home.theirs, "Second");
    let before = looks(&home);
    assert!(!before.files.contains_key(Path::new("reactor.wasm")));
    stopped_after(&home, true, Step::Recorded, None);
    assert!(home.folder.join("reactor.wasm").is_file());
    assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
    assert_eq!(looks(&home), before);

    assert_eq!(updated(&home, true), Ok(ExitCode::SUCCESS));
    source(&home.theirs, Kind::Crate, "0.3.0");
    commit(&home.theirs, "Third");
    let build = |folder: &Path| built_as(folder, "newest folds", None);
    updated_at_once(&home, &build, &mut |_| Ok(())).unwrap();
    assert!(!home.folder.join("reactor.wasm").exists());
    settled(&home);
}

#[test]
fn a_panel_that_becomes_a_crate_leaves_none_of_its_built_wit() {
    let home = added(Kind::Panel, Some(WATCHES));
    for gone in [panel::SOURCE, panel::CODE] {
        std::fs::remove_file(home.theirs.join(gone)).unwrap();
    }
    source(&home.theirs, Kind::Crate, "0.2.0");
    std::fs::rename(
        home.theirs.join("wit/pr-watch.wit"),
        home.theirs.join("wit/main.wit"),
    )
    .unwrap();
    commit(&home.theirs, "A crate now");
    let before = looks(&home);
    for last in [Step::Marked, Step::Reset, Step::Placed] {
        stopped_after(&home, true, last, None);
        assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
        assert_eq!(looks(&home), before, "{last:?}");
    }
    stopped_after(&home, true, Step::Marked, None);
    put(&home.folder, "wit/main.wit", "pack");
    assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
    assert_eq!(looks(&home), before);
    assert_eq!(updated(&home, true), Ok(ExitCode::SUCCESS));
    settled(&home);
    let wit = files_under(&home.folder.join(WIT)).unwrap();
    assert_eq!(wit, [home.folder.join("wit/main.wit")]);
}

fn command_in(said: &str) -> String {
    let (_, rest) = said
        .split_once("to put the old version back, run ")
        .unwrap();
    let (command, rest) = rest.split_once(", then ").unwrap();
    assert_eq!(rest, "mozaic ext update pr-watch");
    command.to_owned()
}

#[test]
fn a_folder_changed_since_an_update_was_cut_short_is_left_alone() {
    let edited = |home: &Home| put(&home.folder, "mozaic.toml", "# mine\n");
    let committed = |home: &Home| {
        edited(home);
        commit(&home.folder, "Mine");
    };
    for change in [&edited as &dyn Fn(&Home), &committed] {
        let home = with_an_update(Kind::Crate);
        let before = looks(&home);
        stopped_after(&home, true, Step::Placed, None);
        change(&home);
        let mine = looks(&home);
        let said = updated(&home, true).unwrap_err();
        assert_eq!(
            said,
            format!(
                "pr-watch's last update was cut short, and its folder has changed since; to put the old version back, run git -C {} reset --hard {}, then mozaic ext update pr-watch",
                home.folder.display(),
                before.head
            )
        );
        assert_eq!(looks(&home), mine);
        run("sh", home.dir.path(), &["-c", &command_in(&said)]).unwrap();
        assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
        assert_eq!(looks(&home), before);
    }
}

fn leave_locks(home: &Home) {
    let branch = git(&home.folder, &["symbolic-ref", "HEAD"]);
    for left in ["index", "config", "HEAD", &branch] {
        put(&home.folder, &format!("{GIT}/{left}.lock"), "");
    }
}

#[test]
fn the_command_shown_mends_a_folder_git_was_stopped_in_the_middle_of_changing() {
    let home = with_an_update(Kind::Crate);
    let before = looks(&home);
    stopped_after(&home, true, Step::Marked, None);
    put(&home.folder, "ABOUT.md", "New in");
    put(&home.folder, "mozaic.toml", "");
    leave_locks(&home);
    let said = updated(&home, true).unwrap_err();
    let command = command_in(&said);
    assert_eq!(command.matches("rm -f ").count(), 4, "{command}");
    assert_eq!(command.matches("reset --hard ").count(), 2, "{command}");
    run("sh", home.dir.path(), &["-c", &command]).unwrap();
    assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
    assert_eq!(looks(&home), before);
}

#[test]
fn a_file_of_yours_waits_to_be_moved_before_the_old_version_is_put_back() {
    let home = with_an_update(Kind::Crate);
    let before = looks(&home);
    stopped_after(&home, true, Step::Placed, None);
    put(&home.folder, "notes.txt", "mine");
    assert_eq!(updated(&home, true).unwrap_err(), unsaved(NAME));
    std::fs::remove_file(home.folder.join("notes.txt")).unwrap();
    assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
    assert_eq!(looks(&home), before);
}

#[test]
fn locks_git_left_when_it_was_stopped_dont_keep_the_old_version_away() {
    let home = with_an_update(Kind::Crate);
    let before = looks(&home);
    stopped_after(&home, true, Step::Reset, None);
    leave_locks(&home);
    assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
    assert_eq!(looks(&home), before);
    settled(&home);
    assert!(home.folder.join(LOCK).is_file());
}

#[test]
fn a_version_that_doesnt_build_leaves_the_old_one_untouched() {
    let home = with_an_update(Kind::Crate);
    let before = looks(&home);
    let fails = |_: &Path| Err("it doesn't compile".to_owned());
    let said = updated_at_once(&home, &fails, &mut |step| panic!("{step:?}"));
    assert_eq!(said, Err("it doesn't compile".to_owned()));
    assert_eq!(looks(&home), before);
    settled(&home);
}

#[test]
fn a_version_that_cant_be_read_is_updated_to_one_that_can() {
    let missing =
        "package acme:pr-watch@0.1.0;\n\nworld uses {\n  import acme:gone/queries@0.1.0;\n}\n";
    for wit in [missing, "package acme:pr-watch@0.1.0;\n\ninterface {"] {
        for unconfirmed in [false, true] {
            let home = with_an_update(Kind::Crate);
            put(&home.folder, "wit/pr-watch.wit", wit);
            let broken = commit(&home.folder, "Broken");
            git(&home.folder, &["config", COMMIT, &broken]);
            if unconfirmed {
                git(&home.folder, &["config", "--unset", pins::PINNED]);
            }
            assert_eq!(updated(&home, true), Ok(ExitCode::SUCCESS), "{wit}");
            has_the_new_version(&home, Kind::Crate);
        }
    }
}

#[test]
fn another_update_that_is_still_running_is_named() {
    let busy = "another update of pr-watch is running; try again when it's done";
    let home = with_an_update(Kind::Crate);
    let before = looks(&home);
    let hold = || {
        let lock = File::create(home.folder.join(LOCK)).unwrap();
        lock.try_lock().unwrap();
        lock
    };
    let held = hold();
    assert_eq!(updated(&home, true).unwrap_err(), busy);
    drop(held);

    let mut held = None;
    let said = updated_with(
        &home,
        None,
        || {
            held = Some(hold());
            true
        },
        &mut |_| Ok(()),
    );
    assert_eq!(said.unwrap_err(), busy);
    assert_eq!(looks(&home), before);
    settled(&home);
}

#[test]
fn an_update_goes_on_once_the_one_it_waits_for_ends() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(GIT)).unwrap();
    let held = locked(dir.path(), NAME, Duration::ZERO).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(LOOK_AGAIN);
            drop(held);
        });
        assert!(locked(dir.path(), NAME, WAIT).is_ok());
    });
}

#[test]
fn a_folder_that_changed_while_the_question_waited_isnt_updated() {
    let home = with_an_update(Kind::Crate);
    let mine = || {
        put(&home.folder, "mozaic.toml", "# mine\n");
        true
    };
    let said = updated_with(&home, None, mine, &mut |step| panic!("{step:?}"));
    assert_eq!(said.unwrap_err(), unsaved(NAME));
    assert_eq!(
        std::fs::read_to_string(home.folder.join("mozaic.toml")).unwrap(),
        "# mine\n"
    );

    let home = with_an_update(Kind::Crate);
    let another = || {
        source(&home.theirs, Kind::Crate, "0.3.0");
        commit(&home.theirs, "Third");
        updated(&home, true).unwrap();
        true
    };
    let said = updated_with(&home, None, another, &mut |step| panic!("{step:?}"));
    assert_eq!(
        said.unwrap_err(),
        "pr-watch changed while you were looking at it; run it again"
    );
    assert_eq!(looks(&home).head, git(&home.theirs, &["rev-parse", "HEAD"]));
}

#[test]
fn another_update_of_the_same_repository_never_changes_what_this_one_built() {
    let home = with_an_update(Kind::Crate);
    let shown = git(&home.theirs, &["rev-parse", "HEAD"]);
    let meanwhile = |folder: &Path| {
        built_new(folder)?;
        source(&home.theirs, Kind::Crate, "0.3.0");
        commit(&home.theirs, "Third");
        assert_eq!(updated(&home, false), Ok(ExitCode::from(1)));
        Ok(())
    };
    let done = updated_at_once(&home, &meanwhile, &mut |_| Ok(()));
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    assert_eq!(looks(&home).head, shown);
}

#[test]
fn an_update_stopped_during_the_question_of_another_is_put_back_before_it_goes_on() {
    let home = with_an_update(Kind::Crate);
    let stops = || {
        stopped_after(&home, true, Step::Placed, None);
        true
    };
    let done = updated_with(&home, None, stops, &mut |_| Ok(()));
    assert_eq!(done, Ok(ExitCode::SUCCESS));
    has_the_new_version(&home, Kind::Crate);
}

#[test]
fn putting_back_keeps_a_pin_and_leaves_unset_what_was_never_recorded() {
    let home = with_an_update(Kind::Crate);
    git(&home.theirs, &["tag", "v2"]);
    git(&home.folder, &["config", PINNED, "v1"]);
    let before = looks(&home);
    let fails = &mut |step| match step {
        Step::Recorded => Err("no space left".to_owned()),
        _ => Ok(()),
    };
    assert!(updated_with(&home, Some("v2"), || true, fails).is_err());
    assert_eq!(looks(&home), before);

    for key in [COMMIT, ADDED, PINNED, pins::PINNED] {
        git(&home.folder, &["config", "--unset", key]);
    }
    assert!(updated_with(&home, None, || true, fails).is_err());
    let now = looks(&home);
    assert_eq!(now.config, [Some(before.head.clone()), None, None, None]);
    assert_eq!((now.head, now.files), (before.head, before.files));
}

#[test]
fn a_marker_with_nothing_kept_behind_it_says_how_to_start_over() {
    let home = with_an_update(Kind::Crate);
    stopped_after(&home, true, Step::Marked, None);
    std::fs::write(home.folder.join(KEPT).join(BEFORE), "{").unwrap();
    let before = looks(&home);
    let said = updated(&home, true).unwrap_err();
    assert!(
        said.ends_with("; run mozaic ext remove pr-watch, then add it again"),
        "{said}"
    );
    assert_eq!(looks(&home), before);
}
