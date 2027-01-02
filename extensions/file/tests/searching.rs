use mozaic_file::{Search, SearchFinished, SearchName, SearchStarted};
use mozaic_test::Rig;
use mozaic_wit_json::WitResult;
use serde_json::{Value, json};

fn drawn(rig: &Rig, folder: &str) -> Value {
    let here = mozaic_ui::Here {
        workspace: Some("workspace:a".to_owned()),
        home: "/Users/me".to_owned(),
        panels: Vec::new(),
        chosen: None,
        folders: Some(vec![folder.to_owned()]),
    };
    serde_json::to_value(rig.query("panel:search", &mozaic_file::SearchPanel { here })).unwrap()
}

fn search(folder: &str, text: &str) -> Search {
    Search {
        folders: vec![folder.to_owned()],
        text: text.to_owned(),
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_search_hands_the_text_to_the_shell_as_an_argument_and_draws_what_it_found() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().display().to_string();
    let rig = Rig::new(&["extensions/file"]);
    let cwd = folder.clone();
    let searched: WitResult<(), String> = rig.request_driving(
        "panel:search",
        &search(&folder, "$(touch made)\n"),
        move |process| {
            assert_eq!(process.cwd, cwd);
            assert!(process.args.contains(&"$(touch made)".to_owned()));
            assert!(!process.args[1].contains("touch"));
            process.send_line("./a.sh\t3\t1\techo $(touch made)");
            process.exit(Some(0));
        },
    );
    assert_eq!(searched, WitResult::Ok { value: () });
    assert_eq!(
        rig.query("panel:search", &SearchName {}),
        "Search · $(touch made)"
    );
    let blocks = drawn(&rig, &folder);
    assert_eq!(blocks[0]["openText"], "$(touch made)");
    assert_eq!(blocks[1]["title"], "1 match in 1 file");
    assert_eq!(blocks[2]["places"][0]["path"], format!("{folder}/a.sh"));
    assert_eq!(blocks[2]["places"][0]["line"], json!(3));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_search_that_cannot_run_says_why_and_an_empty_one_clears() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().display().to_string();
    let rig = Rig::new(&["extensions/file"]);
    let failed: WitResult<(), String> =
        rig.request_driving("panel:search", &search(&folder, "xy"), |process| {
            process.exit(Some(4));
        });
    assert_eq!(failed, WitResult::Ok { value: () });
    assert!(drawn(&rig, &folder).to_string().contains("needs git"));
    let cleared: WitResult<(), String> = rig.request("panel:search", &search(&folder, " "));
    assert_eq!(cleared, WitResult::Ok { value: () });
    assert_eq!(drawn(&rig, &folder).as_array().unwrap().len(), 1);
    assert_eq!(rig.query("panel:search", &SearchName {}), "Search");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_new_search_stops_the_one_before_it_and_keeps_nothing_of_it() {
    let one = tempfile::tempdir().unwrap();
    let two = tempfile::tempdir().unwrap();
    let folder = one.path().display().to_string();
    let rig = Rig::new(&["extensions/file"]);
    let first = Search {
        folders: vec![folder.clone(), two.path().display().to_string()],
        text: "old".to_owned(),
    };
    let processes = std::sync::atomic::AtomicUsize::new(0);
    let (old, new) = rig.request_interrupted(
        ("panel:search", &first),
        ("panel:search", &search(&folder, "")),
        |process| {
            if processes.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                mozaic_test::until("the old search to be stopped", || {
                    process.killed().then_some(())
                });
            }
            process.send_line("./old.txt\t1\t1\told");
            process.exit(Some(0));
        },
    );
    assert_eq!(old, WitResult::Ok { value: () });
    assert_eq!(new, WitResult::Ok { value: () });
    assert_eq!(drawn(&rig, &folder).as_array().unwrap().len(), 1);
    assert!(rig.facts::<SearchFinished>("panel:search").is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn one_character_searches_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().display().to_string();
    let rig = Rig::new(&["extensions/file"]);
    for _ in 0..2 {
        let searched: WitResult<(), String> = rig.request("panel:search", &search(&folder, "w"));
        assert_eq!(searched, WitResult::Ok { value: () });
    }
    assert!(drawn(&rig, &folder).to_string().contains("2 characters"));
    assert_eq!(rig.facts::<SearchStarted>("panel:search").len(), 1);
    assert!(rig.facts::<SearchFinished>("panel:search").is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn the_same_text_is_recorded_again_only_when_what_it_finds_changed() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().display().to_string();
    let rig = Rig::new(&["extensions/file"]);
    let run = |lines: &'static [&'static str]| {
        let searched: WitResult<(), String> =
            rig.request_driving("panel:search", &search(&folder, "cart"), move |process| {
                for line in lines {
                    process.send_line(line);
                }
                process.exit(Some(0));
            });
        assert_eq!(searched, WitResult::Ok { value: () });
    };
    let recorded = || {
        (
            rig.facts::<SearchStarted>("panel:search").len(),
            rig.facts::<SearchFinished>("panel:search").len(),
        )
    };
    run(&["./a.ts\t1\t1\tcart", "./a.ts\t2\t1\tcart"]);
    run(&["./a.ts\t1\t1\tcart", "./a.ts\t2\t1\tcart"]);
    assert_eq!(recorded(), (1, 1));
    let finished = rig.facts::<SearchFinished>("panel:search");
    assert_eq!(finished[0].files.len(), 1);
    assert_eq!(finished[0].files[0].lines.len(), 2);
    run(&["./a.ts\t1\t1\tcart"]);
    assert_eq!(recorded(), (1, 2));
    assert_eq!(drawn(&rig, &folder)[1]["title"], "1 match in 1 file");
}
