mod common;

#[allow(dead_code)]
mod fixture_shell {
    include!("generated/fixture_shell.rs");
}

#[allow(dead_code)]
mod fixture_watcher {
    use super::fixture_shell;

    include!("generated/fixture_watcher.rs");
}

use common::generate_wit;
use std::time::Duration;

use fixture_watcher::{Note, NoteReply, Noted, Reactor, react};
use mozaic_wit_json::{Answer, Event};
use mozaic_witgen::{Catalog, WitPackage};
use serde_json::json;

#[derive(Default)]
struct Heard(Vec<String>);

impl Reactor for Heard {
    fn started(&mut self, event: Event<fixture_shell::Started>) -> Result<(), String> {
        self.0.push(format!("started {}", event.payload.command));
        Ok(())
    }

    fn shell_finished(&mut self, event: Event<fixture_shell::Finished>) -> Result<(), String> {
        self.0.push(format!("finished {}", event.payload.exit_code));
        Ok(())
    }

    fn noted(&mut self, event: Event<Noted>) -> Result<(), String> {
        self.0.push(format!("noted {}", event.payload.text));
        Ok(())
    }

    fn note(&mut self, event: Event<Note>) -> Result<Answer<NoteReply>, String> {
        self.0.push(format!("asked to note {}", event.payload.text));
        Ok(match event.payload.text.as_str() {
            "later" => Answer::Later(Duration::from_secs(5)),
            _ => Answer::Now(NoteReply::Ok { value: () }),
        })
    }
}

fn envelope(type_name: &str, payload: serde_json::Value) -> String {
    json!({
        "id": "01JC00000000000000000000000",
        "seq": 7,
        "ts": 1_793_893_530_175_u64,
        "stream": "terminal:a",
        "source": "fixture:shell",
        "causedBy": null,
        "type": type_name,
        "version": "0.1.0",
        "payload": payload,
    })
    .to_string()
}

fn refusal(dependency: &str, wit: &str) -> String {
    generate_wit(&[dependency, wit]).err().unwrap().to_string()
}

const SHELL: &str = "package t:shell@0.1.0; interface types { record when { at: u64 } } interface facts { record started { at: u64 } }";

#[test]
fn a_reactor_gets_the_facts_it_hears_from_any_package_and_its_own_requests() {
    let mut heard = Heard::default();
    for (type_name, payload) in [
        ("fixture:shell/started", json!({"command": "ls"})),
        ("fixture:shell/finished", json!({"exitCode": 1})),
        ("fixture:watcher/noted", json!({"text": "seen"})),
    ] {
        assert_eq!(react(&mut heard, &envelope(type_name, payload)), Ok(None));
    }
    assert_eq!(
        react(
            &mut heard,
            &envelope("fixture:watcher/note", json!({"text": "remember"}))
        ),
        Ok(Some(Answer::Now(r#"{"_tag":"ok","value":null}"#.into())))
    );
    assert_eq!(
        react(
            &mut heard,
            &envelope("fixture:watcher/note", json!({"text": "later"}))
        ),
        Ok(Some(Answer::Later(Duration::from_secs(5))))
    );
    assert_eq!(
        heard.0,
        [
            "started ls",
            "finished 1",
            "noted seen",
            "asked to note remember",
            "asked to note later"
        ]
    );
    assert_eq!(
        react(&mut heard, &envelope("fixture:shell/other", json!({}))).unwrap_err(),
        "this reactor doesn't react to `fixture:shell/other`"
    );
}

#[test]
fn the_catalog_lists_what_the_reactor_hears_and_the_requests_it_answers() {
    let watcher = WitPackage::load(&common::path("tests/fixtures/reacts/watcher.wit")).unwrap();
    let catalog = Catalog::new(&watcher.resolve, watcher.package).unwrap();
    assert_eq!(
        catalog.reacts(),
        [
            "fixture:shell/started",
            "fixture:shell/finished",
            "fixture:watcher/noted"
        ]
    );
    assert_eq!(catalog.requests(), ["fixture:watcher/note"]);
}

#[test]
fn reacts_only_lists_facts() {
    assert_eq!(
        refusal(
            SHELL,
            "package t:x@0.1.0; interface reacts { use t:shell/types@0.1.0.{when}; }"
        ),
        "`when` in `reacts` isn't a fact. `reacts` lists records from a package's `interface facts`"
    );
    assert_eq!(
        refusal(
            SHELL,
            "package t:x@0.1.0; interface reacts { record mine { at: u64 } }"
        ),
        "`reacts` lists facts with `use`, so `mine` can't be defined there"
    );
    assert_eq!(
        refusal(
            SHELL,
            "package t:x@0.1.0; interface reacts { ping: func(); }"
        ),
        "`reacts` lists facts with `use`, so the function `ping` can't be declared there"
    );
}

#[test]
fn a_heard_fact_and_a_request_cant_share_a_handler() {
    assert_eq!(
        refusal(
            SHELL,
            "package t:x@0.1.0; interface requests { started: func() -> result; } interface reacts { use t:shell/facts@0.1.0.{started}; }"
        ),
        "the reactor's handler `started` would be for both a heard fact and a request; rename one with `use … as`"
    );
}

#[test]
fn another_packages_type_inside_your_own_records_comes_from_its_crate() {
    let file = generate_wit(&[
        SHELL,
        "package t:x@0.1.0; interface facts { use t:shell/types@0.1.0.{when}; record seen { when: when } }",
    ])
    .unwrap();
    assert!(
        file.rust.contains("pub use t_shell::{When};"),
        "{}",
        file.rust
    );
    assert!(file.rust.contains("pub when: When,"), "{}", file.rust);
}
