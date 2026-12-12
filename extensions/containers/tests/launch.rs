use mozaic_containers::{Chip, LaunchShell, More, Placement, Runtime, ShellPlaced, WhichRuntime};
use mozaic_test::Rig;
use mozaic_wit_json::WitResult;

#[test]
fn a_terminal_in_a_docker_folder_starts_in_its_container_and_one_elsewhere_stays_on_this_mac() {
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().join("app");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    let folder = folder.display().to_string();
    let settings = format!("[extensions.\"mozaic:containers\"]\nfolders = [{folder:?}]\n");
    let rig = Rig::with_settings(&["extensions/containers", "extensions/terminal"], &settings);
    let cwd = format!("{folder}/src");
    let launched = rig.request(
        "terminal:a",
        &LaunchShell {
            cwd: cwd.clone(),
            rebuild: true,
        },
    );
    let WitResult::Ok {
        value: Some(launch),
    } = launched
    else {
        panic!("{launched:?}")
    };
    assert!(
        launch.shell.starts_with("docker:mozaic-app-"),
        "{}",
        launch.shell
    );
    assert_eq!(launch.program, "/bin/sh");
    for wanted in [
        ("MOZAIC_CONTAINER_FOLDER", folder.as_str()),
        ("MOZAIC_CONTAINER_CWD", cwd.as_str()),
        ("MOZAIC_CONTAINER_REBUILD", "1"),
    ] {
        let wanted = (wanted.0.to_owned(), wanted.1.to_owned());
        assert!(launch.env.contains(&wanted), "{:?}", launch.env);
    }
    rig.wait_for::<ShellPlaced>("terminal:a", |placed| placed.container.is_some());
    let placed = rig.query("terminal:a", &Placement {}).unwrap();
    assert_eq!(placed.folder, folder);
    let chip = rig.query("terminal:a", &Chip {}).unwrap();
    assert_eq!(chip.text, "Docker");
    let placing = chip.placing.as_ref().unwrap();
    assert_eq!((placing.quiet.as_ref(), placing.inline), (None, true));
    let labels: Vec<&str> = chip.menu.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(labels, ["This Mac"]);
    assert_eq!(chip.more.as_deref(), Some("more"));
    assert_eq!(
        rig.query("terminal:a", &WhichRuntime {}),
        Some(Runtime::Docker)
    );

    let elsewhere = rig.request(
        "terminal:b",
        &LaunchShell {
            cwd: work.path().display().to_string(),
            rebuild: false,
        },
    );
    assert_eq!(elsewhere, WitResult::Ok { value: None });
    rig.wait_for::<ShellPlaced>("terminal:b", |placed| placed.container.is_none());
    assert_eq!(rig.query("terminal:b", &Placement {}), None);
    let mac = rig.query("terminal:b", &Chip {}).unwrap();
    assert_eq!(mac.text, "This Mac");
    assert!(matches!(
        mac.placing.unwrap().quiet,
        Some(mozaic_ui::Quiet::MenuOnly)
    ));
}

#[test]
fn a_terminal_in_an_apple_folder_starts_in_apples_container_and_the_chip_says_so() {
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().display().to_string();
    let settings = format!("[extensions.\"mozaic:containers\"]\napple-folders = [{folder:?}]\n");
    let rig = Rig::with_settings(&["extensions/containers", "extensions/terminal"], &settings);
    let launched = rig.request(
        "terminal:a",
        &LaunchShell {
            cwd: folder.clone(),
            rebuild: false,
        },
    );
    let WitResult::Ok {
        value: Some(launch),
    } = launched
    else {
        panic!("{launched:?}")
    };
    assert!(
        launch.shell.starts_with("apple:mozaic-"),
        "{}",
        launch.shell
    );
    rig.wait_for::<ShellPlaced>("terminal:a", |placed| placed.container.is_some());
    assert_eq!(
        rig.query("terminal:a", &WhichRuntime {}),
        Some(Runtime::Apple)
    );
    assert_eq!(
        rig.query("terminal:a", &Chip {}).unwrap().text,
        "Apple container"
    );
}

#[test]
fn the_menu_lists_each_runtime_with_what_the_checking_script_found() {
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().display().to_string();
    let settings = format!("[extensions.\"mozaic:containers\"]\napple-folders = [{folder:?}]\n");
    let rig = Rig::with_settings(&["extensions/containers", "extensions/terminal"], &settings);
    rig.request(
        "terminal:a",
        &LaunchShell {
            cwd: folder,
            rebuild: false,
        },
    );
    rig.wait_for::<ShellPlaced>("terminal:a", |placed| placed.container.is_some());
    let asked = rig.request_driving("terminal:a", &More {}, |check| {
        assert_eq!(check.program, "/bin/sh");
        check.send_line("docker=stopped");
        check.send_line("apple=running");
        check.exit(Some(0));
    });
    let WitResult::Ok { value: entries } = asked else {
        panic!("{asked:?}")
    };
    let said: Vec<(&str, bool)> = entries
        .iter()
        .map(|entry| (entry.label.as_str(), entry.current))
        .collect();
    assert_eq!(
        said,
        [
            ("Docker", false),
            ("Apple container", true),
            ("Rebuild container", false)
        ]
    );
    assert!(
        entries[0]
            .description
            .as_deref()
            .unwrap()
            .starts_with("Not running")
    );
}
