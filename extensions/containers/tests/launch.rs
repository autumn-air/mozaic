use mozaic_containers::{
    Chip, LaunchShell, More, Placement, Runtime, ServerChips, ServerClosed, ServerOpened,
    ServerRows, ShellPlaced, StopServer, WhichRuntime,
};
use mozaic_test::Rig;
use mozaic_wit_json::WitResult;

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_terminal_in_a_docker_folder_starts_in_its_container_and_one_elsewhere_stays_on_this_mac() {
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().join("app");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    let folder = folder.display().to_string();
    let settings = format!("[extensions.\"mozaic:containers\"]\nfolders = [{folder:?}]\n");
    let rig = Rig::with_settings(
        &[
            "extensions/containers",
            "extensions/terminal",
            "extensions/attention",
        ],
        &settings,
    );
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
#[ignore = "loads built extensions, which the real tier builds"]
fn a_terminal_in_an_apple_folder_starts_in_apples_container_and_the_chip_says_so() {
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().display().to_string();
    let settings = format!("[extensions.\"mozaic:containers\"]\napple-folders = [{folder:?}]\n");
    let rig = Rig::with_settings(
        &[
            "extensions/containers",
            "extensions/terminal",
            "extensions/attention",
        ],
        &settings,
    );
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
#[ignore = "loads built extensions, which the real tier builds"]
fn the_menu_lists_each_runtime_with_what_the_checking_script_found() {
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().display().to_string();
    let settings = format!("[extensions.\"mozaic:containers\"]\napple-folders = [{folder:?}]\n");
    let rig = Rig::with_settings(
        &[
            "extensions/containers",
            "extensions/terminal",
            "extensions/attention",
        ],
        &settings,
    );
    rig.request(
        "terminal:a",
        &LaunchShell {
            cwd: folder,
            rebuild: false,
        },
    );
    rig.wait_for::<ShellPlaced>("terminal:a", |placed| placed.container.is_some());
    let _watcher = rig.spawned();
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

fn in_docker(ports: &str) -> (Rig, String) {
    in_docker_stopping(ports, 0)
}

fn in_docker_stopping(ports: &str, stop_after: u32) -> (Rig, String) {
    let work = tempfile::tempdir().unwrap().keep();
    let folder = work.display().to_string();
    let settings = format!(
        "[extensions.\"mozaic:containers\"]\nfolders = [{folder:?}]\nports = [{ports:?}]\nstop-after = {stop_after}\n"
    );
    let rig = Rig::with_settings(
        &[
            "extensions/containers",
            "extensions/terminal",
            "extensions/attention",
        ],
        &settings,
    );
    rig.request(
        "terminal:a",
        &LaunchShell {
            cwd: folder.clone(),
            rebuild: false,
        },
    );
    rig.wait_for::<ShellPlaced>("terminal:a", |placed| placed.container.is_some());
    (rig, folder)
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn what_listens_inside_a_container_gets_a_chip_that_goes_when_it_stops() {
    let (rig, _) = in_docker("5173");
    let watcher = rig.spawned();
    assert_eq!(watcher.program, "docker");
    assert_eq!(watcher.args[..3], ["exec", "-u", "0"]);
    watcher.send_line("I 172.17.0.2");
    watcher.send_line("S 5173 any 42 terminal:a node");
    watcher.send_line(".");
    rig.wait_for::<ServerOpened>("terminal:a", |opened| opened.server.port == 5173);
    let chips = rig.query("terminal:a", &ServerChips {});
    assert_eq!(chips.len(), 1);
    assert_eq!(chips[0].text, "node");
    assert_eq!(chips[0].detail.as_deref(), Some(":5173"));
    assert!(chips[0].popover.is_none());
    let labels: Vec<&str> = chips[0]
        .menu
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Open in Mozaic",
            "Open in your browser",
            "Stop node",
            "In the container"
        ]
    );
    watcher.send_line("I 172.17.0.2");
    watcher.send_line(".");
    rig.wait_for::<ServerClosed>("terminal:a", |closed| closed.port == 5173);
    assert!(rig.query("terminal:a", &ServerChips {}).is_empty());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_server_that_is_not_published_or_only_inside_says_so_in_its_menu() {
    let (rig, _) = in_docker("5173");
    let watcher = rig.spawned();
    watcher.send_line("I 172.17.0.2");
    watcher.send_line("S 8000 any 77 - python3");
    watcher.send_line(".");
    rig.wait_for::<ServerOpened>("terminal:a", |opened| opened.server.port == 8000);
    let chips = rig.query("terminal:a", &ServerChips {});
    assert_eq!(chips[0].menu[0].label, "Add 8000 to Ports and rebuild…");
    watcher.send_line("S 3000 local 78 terminal:a vite");
    watcher.send_line(".");
    rig.wait_for::<ServerOpened>("terminal:a", |opened| opened.server.port == 3000);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn two_or_more_servers_are_one_chip_that_opens_a_list_with_a_stop_on_each_row() {
    let (rig, _) = in_docker("5173");
    let watcher = rig.spawned();
    watcher.send_line("I 172.17.0.2");
    watcher.send_line("S 5173 any 42 terminal:a node");
    watcher.send_line("S 8000 any 77 - python3");
    watcher.send_line("S 3000 local 78 terminal:a vite");
    watcher.send_line(".");
    rig.wait_for::<ServerOpened>("terminal:a", |opened| opened.server.port == 3000);
    let chips = rig.query("terminal:a", &ServerChips {});
    assert_eq!(chips.len(), 1);
    assert_eq!(chips[0].text, "3 servers");
    let popover = chips[0].popover.as_ref().unwrap();
    assert_eq!(popover.text, "3 servers");
    assert_eq!(popover.query, "server-rows");
    let rows = rig.query("terminal:a", &ServerRows {});
    let mozaic_ui::Block::Listing(listing) = &rows[0] else {
        panic!("{rows:?}")
    };
    let said: Vec<(&str, Vec<&str>)> = listing
        .entries
        .iter()
        .map(|entry| {
            (
                entry.row.label.as_str(),
                entry
                    .actions
                    .iter()
                    .map(|action| action.label.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("node", vec!["Open", "Stop"]),
            ("python3", vec!["Stop"]),
            ("vite", vec!["Stop"])
        ]
    );
    assert_eq!(
        listing.entries[0].actions[1].request,
        "mozaic:containers/stop-server"
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn stopping_a_server_kills_its_process_inside_the_container() {
    let (rig, _) = in_docker("5173");
    let _watcher = rig.spawned();
    let stopped = rig.request_driving("terminal:a", &StopServer { pid: 42 }, |stop| {
        assert_eq!(stop.program, "docker");
        assert_eq!(stop.args[..3], ["exec", "-u", "0"]);
        assert_eq!(stop.args[4..], ["kill", "42"]);
        stop.exit(Some(0));
    });
    assert_eq!(stopped, WitResult::Ok { value: () });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_container_stops_after_its_wait_once_its_last_terminal_closes() {
    let (rig, _) = in_docker_stopping("", 1);
    let watcher = rig.spawned();
    rig.log(
        "terminal:a",
        &mozaic_terminal::SessionEnded { exit_code: Some(0) },
    );
    let stop = rig.spawned();
    assert_eq!(stop.program, "docker");
    assert_eq!(stop.args[0], "stop");
    assert!(stop.args[1].starts_with("mozaic-"), "{:?}", stop.args);
    stop.exit(Some(0));
    drop(watcher);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_container_is_not_stopped_when_a_terminal_joins_in_the_wait() {
    let (rig, folder) = in_docker_stopping("", 2);
    let _watcher = rig.spawned();
    rig.log(
        "terminal:a",
        &mozaic_terminal::SessionEnded { exit_code: Some(0) },
    );
    rig.request(
        "terminal:b",
        &LaunchShell {
            cwd: folder,
            rebuild: false,
        },
    );
    std::thread::sleep(std::time::Duration::from_secs(4));
    rig.log(
        "terminal:b",
        &mozaic_terminal::SessionEnded { exit_code: Some(0) },
    );
    let closed = std::time::Instant::now();
    let stop = rig.spawned();
    assert_eq!(stop.args[0], "stop");
    assert!(closed.elapsed() >= std::time::Duration::from_millis(1500));
}
