use crate::common;

use common::{Client, Daemon, answer_where, built, copy_dir, watch};
use mozaic_window::{AppOpens, OfferedSection, Rail, Request, ToDaemon, ToWindow};
use serde_json::{Value, json};

#[tokio::test]
#[ignore = "loads the built devtools extension, which the real tier builds"]
async fn a_window_hears_the_sections_extensions_offer_and_reads_them() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in ["devtools", "catalog"] {
        std::os::unix::fs::symlink(built("extensions").join(name), builtins.join(name)).unwrap();
    }
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.send(&ToDaemon::ListSections { value: 1 }).await;
    let offered = client
        .until(|message| match message {
            ToWindow::Sections(listed) if listed.id == 1 => Some(listed.sections.clone()),
            _ => None,
        })
        .await;
    let catalogs: Vec<_> = offered
        .into_iter()
        .filter(|section| section.pkg == "mozaic:catalog")
        .collect();
    assert_eq!(
        catalogs,
        vec![OfferedSection {
            pkg: "mozaic:catalog".into(),
            section: "extensions".into(),
            title: "Extensions".into(),
            icon: "puzzle".into(),
            query: "mozaic:catalog/section".into(),
            strm: "mozaic:catalog".into(),
            opens: AppOpens::Sidebar,
            badge: None,
            status: None,
            rail: Some(Rail::Right),
            here: true,
        },]
    );

    watch(
        &mut client,
        2,
        "mozaic:catalog",
        "mozaic:catalog/section",
        json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}}),
    )
    .await;
    let labels = |content: &Value| -> Vec<String> {
        content
            .as_array()
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|block| block["label"].as_str().or(block["value"].as_str()))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let entries = |content: &Value| -> Vec<Value> {
        content
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| block["_tag"] == "listing")
            .flat_map(|block| block["entries"].as_array().cloned().unwrap_or_default())
            .collect()
    };
    let listed = answer_where(&mut client, 2, |content| {
        entries(content)
            .iter()
            .any(|entry| entry["row"]["label"] == "devtools")
    })
    .await;
    let devtools = entries(&listed)
        .into_iter()
        .find(|entry| entry["row"]["label"] == "devtools")
        .unwrap();
    assert_eq!(devtools["group"], "Core");
    assert_eq!(
        devtools["row"]["detail"],
        "Helps you make extensions: builds them from your checkout, makes your own copy of a shipped one to change, and rebuilds your extensions as you change them, showing how each build went."
    );

    client
        .send(&ToDaemon::Request(Request {
            id: 3,
            strm: "mozaic:catalog".into(),
            typ: "mozaic:catalog/show".into(),
            payload: json!({"pkg": "mozaic:devtools"}).to_string(),
        }))
        .await;
    let page = answer_where(&mut client, 2, |content| {
        labels(content)
            .iter()
            .any(|label| label == "All extensions")
    })
    .await;
    let header = page
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["_tag"] == "header")
        .unwrap();
    assert_eq!(header["title"], "devtools");
    let wit =
        std::fs::read_to_string(built("extensions").join("devtools/wit/devtools.wit")).unwrap();
    let version = wit
        .lines()
        .find_map(|line| line.strip_prefix("package mozaic:devtools@"))
        .unwrap()
        .trim_end_matches(';');
    assert_eq!(
        header["subtitle"],
        format!("Core · {version}, shipped with Mozaic")
    );
    let page = labels(&page);
    for expected in [
        "New extension",
        "Add from a git URL…",
        "About devtools",
        "Settings",
    ] {
        assert!(
            page.iter().any(|label| label == expected),
            "{expected} isn't on {page:?}"
        );
    }

    watch(
        &mut client,
        5,
        "mozaic:catalog",
        "mozaic:catalog/section",
        json!({"here": {"workspace": null, "panels": [], "chosen": "offers", "home": "/Users/me"}}),
    )
    .await;
    let offers = labels(&answer_where(&mut client, 5, |content| !labels(content).is_empty()).await);
    for expected in ["**request `build`**", "**query `building`**"] {
        assert!(
            offers.iter().any(|label| label.starts_with(expected)),
            "{expected} isn't on {offers:?}"
        );
    }
}

#[tokio::test]
#[ignore = "loads the built terminal, agent, and catalog extensions, which the real tier builds"]
async fn a_section_offers_its_status_and_one_whose_status_isnt_an_item_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let builtins = dir.path().join("builtins");
    std::fs::create_dir_all(&builtins).unwrap();
    for name in ["terminal", "agent", "catalog"] {
        std::os::unix::fs::symlink(built("extensions").join(name), builtins.join(name)).unwrap();
    }
    let yours = dir.path().join("config/extensions/catalog");
    copy_dir(&built("extensions/catalog"), &yours);
    let manifest = yours.join("mozaic.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let broken = text.replace(
        "title = \"Extensions\"\n",
        "title = \"My extensions\"\nstatus = \"section\"\n",
    );
    std::fs::write(&manifest, broken).unwrap();
    let daemon = Daemon::start_with(dir, |paths| paths.builtins = builtins);
    let mut client = Client::connect(&daemon.paths.socket()).await.unwrap();
    client.send(&ToDaemon::ListSections { value: 1 }).await;
    let offered = client
        .until(|message| match message {
            ToWindow::Sections(listed) if listed.id == 1 => Some(listed.sections.clone()),
            _ => None,
        })
        .await;
    let usage = offered
        .iter()
        .find(|section| section.pkg == "mozaic:agent")
        .expect("agent offers Claude usage");
    assert_eq!(
        (
            usage.title.as_str(),
            usage.query.as_str(),
            usage.status.as_deref(),
            usage.opens
        ),
        (
            "Claude usage",
            "mozaic:agent/claude-usage",
            Some("mozaic:agent/usage-status"),
            AppOpens::Popover
        )
    );
    let catalog = offered
        .iter()
        .find(|section| section.pkg == "mozaic:catalog")
        .expect("the shipped catalog loads in place of the refused copy");
    assert_eq!(
        (catalog.title.as_str(), catalog.status.as_deref()),
        ("Extensions", None)
    );
}
