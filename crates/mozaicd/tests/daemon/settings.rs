use crate::common;

use std::time::Duration;

use common::{Client, Daemon};
use mozaic_window::{
    ApplyPreset, ListContributions, RemovePreset, RenamePreset, SavePreset, SaveSetting, ToDaemon,
    ToWindow, Watch, WatchSettings,
};
use serde_json::Value;

async fn ask_current_session(client: &mut Client, id: u32) -> ToWindow {
    client
        .send(&ToDaemon::Watch(Watch {
            id,
            strm: "terminal:settings".into(),
            query: "mozaic:terminal/current-session".into(),
            args: "{}".into(),
        }))
        .await;
    client
        .until(|message| match message {
            ToWindow::Answer(answer) if answer.id == id => Some(message.clone()),
            ToWindow::Unanswered(unanswered) if unanswered.id == id => Some(message.clone()),
            _ => None,
        })
        .await
}

async fn eventually(client: &mut Client, first_id: u32, done: impl Fn(&ToWindow) -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    let mut id = first_id;
    loop {
        let answer = ask_current_session(client, id).await;
        if done(&answer) {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the settings never took effect: {answer:?}"
        );
        id += 1;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn a_fold_budget_in_settings_applies_and_is_named_when_it_runs_out() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    assert!(matches!(
        ask_current_session(&mut client, 1).await,
        ToWindow::Answer(_)
    ));
    std::fs::create_dir_all(&daemon.paths.config).unwrap();
    std::fs::write(
        daemon.paths.settings(),
        "[folds.\"mozaic:terminal\"]\nmemory = \"16KB\"\n",
    )
    .unwrap();
    eventually(&mut client, 10, |answer| match answer {
        ToWindow::Unanswered(unanswered) => unanswered.reason.contains("comes from your settings"),
        _ => false,
    })
    .await;
    std::fs::remove_file(daemon.paths.settings()).unwrap();
    eventually(&mut client, 100, |answer| {
        matches!(answer, ToWindow::Answer(_))
    })
    .await;
}

#[tokio::test]
#[ignore = "loads target/extensions/terminal/folds.wasm, which the real tier builds"]
async fn an_unreadable_settings_file_is_reported_and_the_last_settings_stay() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    std::fs::create_dir_all(&daemon.paths.config).unwrap();
    std::fs::write(
        daemon.paths.settings(),
        "[terminal]\nkeep-prompt-eol = true\n",
    )
    .unwrap();
    let error = client
        .until(|message| match message {
            ToWindow::Error(problem) => Some(problem.reason.clone()),
            _ => None,
        })
        .await;
    assert!(error.contains("settings.toml"), "{error}");
    assert!(error.contains("keeping the last settings"), "{error}");
    assert!(matches!(
        ask_current_session(&mut client, 1).await,
        ToWindow::Answer(_)
    ));
}

#[tokio::test]
#[ignore = "loads the built extensions, which the real tier builds"]
async fn an_extension_setting_that_doesnt_fit_is_reported_and_its_default_stays() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    std::fs::create_dir_all(&daemon.paths.config).unwrap();
    std::fs::write(
        daemon.paths.settings(),
        "[extensions.\"mozaic:agent\"]\nwhen-shell-moves = \"wander\"\n\n[extensions.\"mozaic:nope\"]\non = true\n",
    )
    .unwrap();
    let mut problems = Vec::new();
    while problems.len() < 2 {
        let problem = client
            .until(|message| match message {
                ToWindow::Error(problem) => Some(problem.reason.clone()),
                _ => None,
            })
            .await;
        problems.push(problem);
    }
    problems.sort();
    assert_eq!(
        problems,
        [
            "settings for `mozaic:agent`: .when-shell-moves: unknown choice `wander`, expected one of note, stay-put, new-session; using its defaults",
            "settings for `mozaic:nope`: no installed extension is named that",
        ]
    );
}

#[tokio::test]
#[ignore = "loads the built extensions, which the real tier builds"]
async fn a_window_watching_an_extensions_settings_hears_each_change() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let settings = |id| {
        ToDaemon::WatchSettings(WatchSettings {
            id,
            pkg: "mozaic:agent".into(),
        })
    };
    client.send(&settings(5)).await;
    let answered = |message: &ToWindow| match message {
        ToWindow::Answer(answer) if answer.id == 5 => {
            Some(serde_json::from_str::<Value>(&answer.answer).unwrap())
        }
        _ => None,
    };
    let defaults = client.until(answered).await;
    assert_eq!(defaults["whenShellMoves"], "note");
    assert_eq!(defaults["toolCalls"], "last");
    assert_eq!(defaults["usageWarnings"]["warnAt"], 75);
    std::fs::create_dir_all(&daemon.paths.config).unwrap();
    std::fs::write(
        daemon.paths.settings(),
        "[extensions.\"mozaic:agent\"]\ntool-calls = \"all\"\n",
    )
    .unwrap();
    let changed = client.until(answered).await;
    assert_eq!(changed["toolCalls"], "all");
    assert_eq!(changed["usageWarnings"]["warnAt"], 75);
    client
        .send(&ToDaemon::WatchSettings(WatchSettings {
            id: 6,
            pkg: "mozaic:diagram".into(),
        }))
        .await;
    let refused = client
        .until(|message| match message {
            ToWindow::Unanswered(unanswered) if unanswered.id == 6 => {
                Some(unanswered.reason.clone())
            }
            _ => None,
        })
        .await;
    assert_eq!(refused, "`mozaic:diagram` declares no settings");
}

fn save(id: u32, pkg: &str, key: &str, value: &str) -> ToDaemon {
    ToDaemon::SaveSetting(SaveSetting {
        id,
        pkg: pkg.into(),
        key: vec![key.into()],
        value: value.into(),
    })
}

async fn refusal(client: &mut Client, id: u32) -> String {
    client
        .until(|message| match message {
            ToWindow::Error(problem) if problem.id == Some(id) => Some(problem.reason.clone()),
            _ => None,
        })
        .await
}

#[tokio::test]
#[ignore = "loads the built extensions, which the real tier builds"]
async fn a_window_saves_a_setting_into_your_file_keeping_what_you_wrote() {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    let mine = "# mine\n[terminal]\nkeep-prompt-eol-mark = true\n";
    std::fs::create_dir_all(&daemon.paths.config).unwrap();
    std::fs::write(daemon.paths.settings(), mine).unwrap();
    client
        .send(&ToDaemon::WatchSettings(WatchSettings {
            id: 1,
            pkg: "mozaic:terminal".into(),
        }))
        .await;
    let new_panel = |message: &ToWindow| match message {
        ToWindow::Answer(answer) if answer.id == 1 => {
            Some(serde_json::from_str::<Value>(&answer.answer).unwrap()["newPanel"].clone())
        }
        _ => None,
    };
    assert_eq!(client.until(new_panel).await, "alwaysNew");
    client
        .send(&save(2, "mozaic:terminal", "newPanel", "\"oneShared\""))
        .await;
    let (mut saved, mut now) = (false, None);
    while !saved || now.is_none() {
        let message = client.receive().await;
        saved |= matches!(message, ToWindow::Saved { value: 2 });
        now = now.or_else(|| new_panel(&message));
    }
    assert_eq!(now.unwrap(), "oneShared");
    let written = std::fs::read_to_string(daemon.paths.settings()).unwrap();
    assert_eq!(
        written,
        format!("{mine}\n[extensions.\"mozaic:terminal\"]\nnew-panel = \"one-shared\"\n")
    );

    client
        .send(&save(3, "mozaic:terminal", "newPanel", "\"sideways\""))
        .await;
    assert_eq!(
        refusal(&mut client, 3).await,
        "settings for `mozaic:terminal`: .new-panel: unknown case `sideways`, expected one of alwaysNew, newOrExisting, oneShared"
    );
    client
        .send(&save(4, "mozaic:diagram", "newPanel", "\"oneShared\""))
        .await;
    assert_eq!(
        refusal(&mut client, 4).await,
        "settings for `mozaic:diagram`: it has no settings"
    );
    assert_eq!(
        std::fs::read_to_string(daemon.paths.settings()).unwrap(),
        written
    );
}

async fn saved(client: &mut Client, id: u32) {
    client
        .until(|message| match message {
            ToWindow::Saved { value } if *value == id => Some(()),
            ToWindow::Error(problem) if problem.id == Some(id) => panic!("{}", problem.reason),
            _ => None,
        })
        .await;
}

#[tokio::test]
#[ignore = "loads the built extensions, which the real tier builds"]
async fn a_preset_sets_its_values_in_one_edit_and_one_you_save_comes_back_as_yours_to_rename_or_remove()
 {
    let daemon = Daemon::start();
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    std::fs::create_dir_all(&daemon.paths.config).unwrap();
    std::fs::write(
        daemon.paths.settings(),
        "# mine\n[terminal]\nkeep-prompt-eol-mark = true\n",
    )
    .unwrap();
    client
        .send(&ToDaemon::ApplyPreset(ApplyPreset {
            id: 1,
            pkg: "mozaic:terminal".into(),
            preset: "quiet".into(),
        }))
        .await;
    saved(&mut client, 1).await;
    let written: toml::Table =
        toml::from_str(&std::fs::read_to_string(daemon.paths.settings()).unwrap()).unwrap();
    let terminal = &written["extensions"]["mozaic:terminal"];
    assert_eq!(terminal["density"].as_str(), Some("compact"));
    assert_eq!(terminal["keep-open"].as_integer(), Some(1));
    assert_eq!(terminal["announce-after"].as_integer(), Some(60));
    assert_eq!(terminal["chapters"]["show"].as_bool(), Some(false));
    assert!(
        std::fs::read_to_string(daemon.paths.settings())
            .unwrap()
            .starts_with("# mine\n[terminal]\nkeep-prompt-eol-mark = true\n")
    );

    client
        .send(&ToDaemon::SavePreset(SavePreset {
            id: 2,
            pkg: "mozaic:terminal".into(),
            name: "My Focus".into(),
        }))
        .await;
    saved(&mut client, 2).await;
    assert!(
        daemon
            .paths
            .presets()
            .join("mozaic-terminal/my-focus.toml")
            .is_file()
    );
    client
        .send(&ToDaemon::ListContributions(ListContributions {
            id: 3,
            kind: "preset".into(),
        }))
        .await;
    let presets: Vec<(String, bool)> = client
        .until(|message| match message {
            ToWindow::Contributions(listed) if listed.id == 3 => Some(
                listed
                    .offered
                    .iter()
                    .map(|offered| {
                        let preset: Value = serde_json::from_str(&offered.table).unwrap();
                        (
                            preset["id"].as_str().unwrap().to_owned(),
                            preset["yours"].as_bool().unwrap(),
                        )
                    })
                    .collect(),
            ),
            _ => None,
        })
        .await;
    assert!(
        presets.contains(&("quiet".to_owned(), false)),
        "{presets:?}"
    );
    assert!(
        presets.contains(&("yours/my-focus".to_owned(), true)),
        "{presets:?}"
    );

    let yours = daemon.paths.presets().join("mozaic-terminal/my-focus.toml");
    client
        .send(&ToDaemon::RenamePreset(RenamePreset {
            id: 4,
            pkg: "mozaic:terminal".into(),
            preset: "yours/my-focus".into(),
            name: "Deep Focus".into(),
        }))
        .await;
    saved(&mut client, 4).await;
    let renamed: toml::Table = toml::from_str(&std::fs::read_to_string(&yours).unwrap()).unwrap();
    assert_eq!(renamed["name"].as_str(), Some("Deep Focus"));
    client
        .send(&ToDaemon::RemovePreset(RemovePreset {
            id: 5,
            pkg: "mozaic:terminal".into(),
            preset: "yours/my-focus".into(),
        }))
        .await;
    saved(&mut client, 5).await;
    assert!(!yours.exists());
    assert!(daemon.paths.home.join(".Trash/my-focus.toml").is_file());
}
