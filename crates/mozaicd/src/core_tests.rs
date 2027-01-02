use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use anyhow::anyhow;
use mozaic_host::{Claim, ReactorNotice, SystemProcesses, Unanswered};
use tempfile::TempDir;

use super::{Core, Notices, Wiring, ready};
use crate::{Paths, Settings};

const FOLD: &str = include_str!("../../../fixtures/components/fold.wat");
const REACTOR: &str = include_str!("../../../fixtures/components/reactor.wat");
const DIVIDES: &str = "i32.const 1 i32.const 0 i32.div_u drop unreachable";
const IN_THE_WAY: &str = "File exists (os error 17)";

struct Folder {
    paths: Paths,
    _dir: TempDir,
}

impl Folder {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut paths = Paths::under(dir.path(), &repo);
        paths.builtins = dir.path().join("builtins");
        for folder in [&paths.builtins, &paths.your_extensions()] {
            std::fs::create_dir_all(folder).unwrap();
        }
        Folder { paths, _dir: dir }
    }

    fn root(&self, yours: bool, name: &str) -> PathBuf {
        if yours {
            self.paths.your_extensions().join(name)
        } else {
            self.paths.builtins.join(name)
        }
    }

    fn extension(&self, yours: bool, name: &str) -> PathBuf {
        let root = self.root(yours, name);
        std::fs::create_dir_all(root.join("wit")).unwrap();
        std::fs::write(
            root.join("wit").join(format!("{name}.wit")),
            format!(
                "package t:{name}@0.1.0; interface settings {{ record settings {{ size: u32 }} }}"
            ),
        )
        .unwrap();
        build(&root, 1, FOLD, REACTOR);
        root
    }

    fn rebuild(&self, yours: bool, name: &str) {
        build(
            &self.root(yours, name),
            2,
            &FOLD.replace("unreachable", DIVIDES),
            &format!("{REACTOR}\n"),
        );
    }

    fn data(&self, name: &str) -> PathBuf {
        self.paths.extension_data(&format!("t:{name}"))
    }

    fn block(&self, name: &str) {
        let data = self.data(name);
        if data.is_dir() {
            std::fs::remove_dir_all(&data).unwrap();
        }
        std::fs::create_dir_all(data.parent().unwrap()).unwrap();
        std::fs::write(data, "in the way").unwrap();
    }

    fn unblock(&self, name: &str) {
        std::fs::remove_file(self.data(name)).unwrap();
    }

    fn blocked(&self, name: &str) -> String {
        format!("creating {}: {IN_THE_WAY}", self.data(name).display())
    }

    async fn open(&self) -> (Core, Notices) {
        Core::open(&self.paths, &Settings::default(), wiring())
            .await
            .unwrap_or_else(|error| panic!("opening: {error:#}"))
    }
}

fn build(root: &Path, size: u32, folds: &str, reactor: &str) {
    std::fs::write(
        root.join("mozaic.toml"),
        format!("[settings]\nsize = {size}\n"),
    )
    .unwrap();
    std::fs::write(root.join("folds.wasm"), folds).unwrap();
    std::fs::write(root.join("reactor.wasm"), reactor).unwrap();
}

fn wiring() -> Wiring {
    Wiring {
        emitted: Arc::new(|_| {}),
        live: Arc::new(|_, _, _| {}),
        notify: Arc::new(|_, _, _| {}),
        show_panel: Arc::new(|_| {}),
        save_settings: Arc::new(|_, _| {
            mozaic_reply::Reply::ready(Err(anyhow!("these tests don't save settings")))
        }),
        processes: Arc::new(SystemProcesses::default()),
        answered: HashMap::new(),
    }
}

fn started(package: &str) -> ReactorNotice {
    ReactorNotice::Started {
        package: package.to_owned(),
    }
}

fn stopped(package: &str, reason: &str) -> ReactorNotice {
    ReactorNotice::Failed {
        package: package.to_owned(),
        reason: format!("it couldn't start: {reason}"),
    }
}

fn heard(notices: &Notices) -> Vec<ReactorNotice> {
    notices.reactors.try_iter().map(Result::unwrap).collect()
}

fn listed(core: &Core) -> Vec<String> {
    core.installed().into_iter().map(|each| each.pkg).collect()
}

async fn fold_trap(core: &Core) -> String {
    match core.ask("t", "t:one/anything", "{}").await.unwrap() {
        Err(Unanswered::Failed(reason)) => reason,
        other => panic!("the fixture's fold traps, and this answered {other:?}"),
    }
}

#[tokio::test]
async fn one_that_cant_start_is_reported_and_the_others_run() {
    let folder = Folder::new();
    folder.extension(false, "one");
    folder.extension(true, "two");
    folder.extension(true, "three");
    folder.block("one");
    folder.block("two");
    let (core, notices) = folder.open().await;
    assert_eq!(
        notices.stopped,
        [
            stopped("t:one", &folder.blocked("one")),
            stopped("t:two", &folder.blocked("two")),
        ]
    );
    assert_eq!(heard(&notices), [started("t:three")]);
    assert_eq!(listed(&core), ["t:one", "t:three", "t:two"]);
    assert!(core.problems().is_empty(), "{:?}", core.problems());
}

async fn a_new_build_that_cant_start_leaves_the_old_one(yours: bool, line: &str) {
    let folder = Folder::new();
    let root = folder.extension(yours, "one");
    let (core, notices) = folder.open().await;
    assert_eq!(heard(&notices), [started("t:one")]);
    let before = core.extensions();
    let trap = fold_trap(&core).await;

    folder.rebuild(yours, "one");
    folder.block("one");
    let line = line
        .replace("{folder}", &root.display().to_string())
        .replace("{reason}", &folder.blocked("one"));
    for _ in 0..2 {
        let reloaded = core
            .reload(&folder.paths, &Settings::default())
            .await
            .unwrap();
        assert!(reloaded.packages.is_empty(), "{:?}", reloaded.packages);
        assert!(reloaded.stopped.is_empty(), "{:?}", reloaded.stopped);
        assert_eq!(reloaded.problems, [line.as_str()]);
        assert_eq!(core.problems(), [line.as_str()]);
        assert!(core.extensions()[0].same_as(&before[0]));
        assert_eq!(
            core.settings_of("t:one").as_deref(),
            Some(r#"{"size":1}"#),
            "the old build has its own settings"
        );
        assert_eq!(fold_trap(&core).await, trap, "the old build's folds answer");
        assert!(matches!(
            notices.reactors.try_recv(),
            Err(TryRecvError::Empty)
        ));
    }

    folder.unblock("one");
    let reloaded = core
        .reload(&folder.paths, &Settings::default())
        .await
        .unwrap();
    assert_eq!(reloaded.packages, ["t:one"]);
    assert!(core.problems().is_empty(), "{:?}", core.problems());
    assert_eq!(core.settings_of("t:one").as_deref(), Some(r#"{"size":2}"#));
    assert_ne!(fold_trap(&core).await, trap, "the new build's folds answer");
    assert_eq!(
        heard(&notices).first(),
        Some(&ReactorNotice::Reloaded {
            package: "t:one".to_owned()
        })
    );
}

#[tokio::test]
async fn your_new_build_that_cant_start_leaves_the_old_one_running_and_is_tried_again() {
    a_new_build_that_cant_start_leaves_the_old_one(
        true,
        "your extension in {folder} didn't load: its reactor couldn't start: {reason}; the version before it stays",
    )
    .await;
}

#[tokio::test]
async fn a_shipped_new_build_that_cant_start_leaves_the_old_one_running_and_is_tried_again() {
    a_new_build_that_cant_start_leaves_the_old_one(
        false,
        "t:one's reactor couldn't start: {reason}; the version before it stays",
    )
    .await;
}

#[tokio::test]
async fn a_new_extension_that_cant_start_on_a_reload_is_reported_as_at_a_start() {
    let folder = Folder::new();
    folder.extension(false, "one");
    let (core, notices) = folder.open().await;
    folder.extension(true, "two");
    folder.extension(true, "three");
    folder.block("two");
    let reloaded = core
        .reload(&folder.paths, &Settings::default())
        .await
        .unwrap();
    assert_eq!(reloaded.stopped, [stopped("t:two", &folder.blocked("two"))]);
    assert!(reloaded.problems.is_empty(), "{:?}", reloaded.problems);
    assert_eq!(reloaded.packages, ["t:three", "t:two"]);
    assert_eq!(listed(&core), ["t:one", "t:three", "t:two"]);
    assert_eq!(heard(&notices), [started("t:one"), started("t:three")]);
}

#[tokio::test]
async fn one_whose_provider_moves_out_of_its_range_keeps_running_until_a_restart() {
    let folder = Folder::new();
    let provider = |version: &str| {
        let root = folder.extension(false, "one");
        let wit = format!("package t:one@{version}; interface types {{ type id = string; }}");
        std::fs::write(root.join("wit/one.wit"), wit).unwrap();
        std::fs::write(root.join("mozaic.toml"), "").unwrap();
    };
    provider("0.1.0");
    let two = folder.extension(true, "two");
    let manifest = "[uses]\n\"t:one\" = \"<0.2\"\n[settings]\nsize = 1\n";
    std::fs::write(two.join("mozaic.toml"), manifest).unwrap();
    let (core, notices) = folder.open().await;
    assert_eq!(heard(&notices), [started("t:one"), started("t:two")]);
    let before = core.extensions();

    provider("0.2.0");
    let off = format!(
        "your extension in {} didn't load: it works with t:one <0.2, and 0.2.0 is running",
        two.display()
    );
    let line = format!("{off}; it keeps running as it was until Mozaic restarts");
    for applied in [vec!["t:one"], vec![]] {
        let reloaded = core
            .reload(&folder.paths, &Settings::default())
            .await
            .unwrap();
        assert_eq!(reloaded.packages, applied);
        assert_eq!(reloaded.problems, [line.as_str()]);
        assert_eq!(core.problems(), [line.as_str()]);
        assert_eq!(listed(&core), ["t:one", "t:two"]);
        assert_eq!(core.extensions()[0].version(), "0.2.0");
        assert!(core.extensions()[1].same_as(&before[1]));
    }
    let heard = format!("{:?}", heard(&notices));
    assert!(
        heard.contains("t:one") && !heard.contains("t:two"),
        "{heard}"
    );
    drop(core);

    let (restarted, _notices) = folder.open().await;
    assert_eq!(listed(&restarted), ["t:one"]);
    assert_eq!(restarted.problems(), [off]);
    provider("0.1.0");
    let reloaded = restarted
        .reload(&folder.paths, &Settings::default())
        .await
        .unwrap();
    assert_eq!(reloaded.packages, ["t:one", "t:two"]);
    assert_eq!(listed(&restarted), ["t:one", "t:two"]);
    assert!(restarted.problems().is_empty());
}

#[tokio::test]
async fn one_thats_gone_keeps_running_while_the_others_reload() {
    let folder = Folder::new();
    folder.extension(true, "one");
    folder.extension(true, "two");
    let (core, notices) = folder.open().await;
    assert_eq!(heard(&notices), [started("t:one"), started("t:two")]);
    std::fs::remove_dir_all(folder.root(true, "one")).unwrap();
    folder.rebuild(true, "two");
    let line = "t:one was removed; it keeps running until Mozaic restarts";
    for applied in [vec!["t:two"], vec![]] {
        let reloaded = core
            .reload(&folder.paths, &Settings::default())
            .await
            .unwrap();
        assert_eq!(reloaded.packages, applied);
        assert_eq!(reloaded.problems, [line]);
        assert_eq!(core.problems(), [line]);
        let mut all = listed(&core);
        all.sort();
        assert_eq!(all, ["t:one", "t:two"]);
    }
    assert_eq!(core.settings_of("t:two").as_deref(), Some(r#"{"size":2}"#));
    assert_eq!(
        heard(&notices).first(),
        Some(&ReactorNotice::Reloaded {
            package: "t:two".to_owned()
        })
    );
    fold_trap(&core).await;
}

fn with_place(root: &Path, id: &str) {
    let place = format!(
        "[settings]\nsize = 1\n[[place]]\nid = \"{id}\"\nscope = \"workspace\"\nholds = \"blocks\"\ndescription = \"A menu\"\n"
    );
    std::fs::write(root.join("mozaic.toml"), place).unwrap();
}

#[tokio::test]
async fn items_follow_the_build_that_runs_when_a_new_one_cant_start() {
    let folder = Folder::new();
    with_place(&folder.extension(false, "one"), "old");
    for (name, id) in [("asks-new", "new"), ("asks-old", "old")] {
        let root = folder.extension(true, name);
        let wit = format!(
            "package t:{name}@0.1.0; interface facts {{ record seen {{ at: u64 }} }} interface folds {{ use facts.{{seen}}; }} interface queries {{ shown: func() -> string; }}"
        );
        std::fs::write(root.join("wit").join(format!("{name}.wit")), wit).unwrap();
        let item = format!("[[item]]\nplace = \"t:one/{id}\"\nquery = \"shown\"\n");
        std::fs::write(root.join("mozaic.toml"), item).unwrap();
    }
    let on = |core: &Core| -> Vec<String> {
        let items = core.contributions("item");
        items.into_iter().map(|item| item.pkg).collect()
    };
    let (core, _notices) = folder.open().await;
    let off = "t:asks-new's item is for `t:one/new`, which no loaded extension offers";
    assert_eq!(on(&core), ["t:asks-old"]);
    assert_eq!(core.problems(), [off]);

    folder.rebuild(false, "one");
    with_place(&folder.root(false, "one"), "new");
    folder.block("one");
    let reloaded = core
        .reload(&folder.paths, &Settings::default())
        .await
        .unwrap();
    assert_eq!(on(&core), ["t:asks-old"]);
    let stays = format!(
        "t:one's reactor couldn't start: {}; the version before it stays",
        folder.blocked("one")
    );
    assert_eq!(core.problems(), [stays.as_str(), off]);
    assert_eq!(reloaded.problems, core.problems());

    folder.unblock("one");
    core.reload(&folder.paths, &Settings::default())
        .await
        .unwrap();
    assert_eq!(on(&core), ["t:asks-new"]);
}

#[tokio::test(start_paused = true)]
async fn an_install_that_never_answers_is_given_up() {
    let (_answer, reply) = mozaic_reply::channel::<()>("the reactor host");
    let claim = Claim::default();
    let error = ready(reply, &claim).await.unwrap_err();
    assert_eq!(error.to_string(), "it wasn't ready within 10 seconds");
    assert!(!claim.take(), "the host can still take it");
}

#[tokio::test(start_paused = true)]
async fn an_install_the_host_is_finishing_is_waited_for() {
    let (answer, reply) = mozaic_reply::channel("the reactor host");
    let claim = Claim::default();
    assert!(claim.take());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(11)).await;
        answer.send(Ok(()));
    });
    ready(reply, &claim).await.unwrap();
}
