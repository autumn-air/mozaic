use std::collections::BTreeMap;

use mozaic_ui::{
    Block, CodePlaces, Does, EmptyState, Entry, Item, Mark, ReferencesFound, SectionHeading, Sent,
    Tone,
};
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::mozaic_language_servers::{
    ChipReply, DiagnosticsReply, DocumentClosed, DocumentOpened, Fold, Located, MarksReply,
    Problem, ProblemsPublished, ReferencesNameReply, ReferencesPanelReply, ReferencesShown, Report,
    Reported, Server, ServerMissing, ServerStarted, ServerStopped, ServersLost, Severity,
    StoppedWhy, Upcasters,
};

const MOST_DOCUMENTS: usize = 500;
const MOST_REPORTED: usize = 100;
const MOST_MESSAGE: usize = 400;
const MOST_PLACES: usize = 100;

#[derive(Clone, Serialize, Deserialize)]
enum Standing {
    Running,
    Stopped(StoppedWhy),
    Missing { install: Option<String> },
}

#[derive(Clone, Serialize, Deserialize)]
struct Known {
    server: Server,
    standing: Standing,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Servers {
    servers: BTreeMap<String, Known>,
    documents: BTreeMap<String, String>,
    problems: BTreeMap<String, Vec<Problem>>,
    #[serde(default)]
    shown: Option<ReferencesFound>,
}

fn tone_of(severity: Severity) -> Tone {
    match severity {
        Severity::Error => Tone::Bad,
        Severity::Warning => Tone::Warn,
        Severity::Information => Tone::Info,
    }
}

fn mark(problem: &Problem) -> Mark {
    let message = match &problem.code {
        Some(code) => format!("{code}: {}", problem.message),
        None => problem.message.clone(),
    };
    Mark {
        line: problem.line,
        column: Some(problem.column),
        tone: tone_of(problem.severity),
        message,
    }
}

fn severity_rank(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Information => 2,
    }
}

fn shortened(message: &str) -> String {
    match message.char_indices().nth(MOST_MESSAGE) {
        Some((end, _)) => format!("{}…", &message[..end]),
        None => message.to_owned(),
    }
}

fn located(path: &str, problem: &Problem) -> Located {
    Located {
        path: path.to_owned(),
        severity: problem.severity,
        line: problem.line,
        column: problem.column,
        message: shortened(&mark(problem).message),
        code: problem.code.clone(),
    }
}

fn entry(label: &str, description: Option<&str>, does: Does) -> Entry {
    Entry {
        label: label.to_owned(),
        description: description.map(str::to_owned),
        current: false,
        fold: None,
        does,
        shortcut: None,
    }
}

fn asks(request: &str, key: &str) -> Does {
    Does::Request(Sent {
        request: request.to_owned(),
        payload: json!({ "server": key }).to_string(),
    })
}

fn program_of(command: &str) -> &str {
    command.rsplit('/').next().unwrap_or(command)
}

fn running_menu(server: &Server) -> Vec<Entry> {
    vec![
        entry(
            &format!("Running · stops after {} idle minutes", server.idle_minutes),
            Some(&server.folder),
            Does::Heading,
        ),
        entry("Restart", None, asks("restart", &server.key)),
        entry("Stop", None, asks("stop", &server.key)),
    ]
}

fn stopped_menu(server: &Server, why: StoppedWhy) -> Vec<Entry> {
    let said = match why {
        StoppedWhy::Idle => "Stopped when it went unused",
        StoppedWhy::You => "You stopped it",
        StoppedWhy::Exited => "It ended by itself",
    };
    vec![
        entry(said, Some(&server.folder), Does::Heading),
        entry("Start", None, asks("start", &server.key)),
        entry("Restart", None, asks("restart", &server.key)),
    ]
}

fn missing_menu(server: &Server, install: Option<&str>) -> Vec<Entry> {
    let mut menu = vec![entry(
        &format!("{} isn't on your PATH", server.command),
        Some("Syntax colors still work"),
        Does::Heading,
    )];
    if let Some(line) = install {
        menu.push(entry(
            "Copy install line",
            Some(line),
            Does::Copy {
                value: line.to_owned(),
            },
        ));
    }
    menu.push(entry(
        "Check again",
        Some("After installing it"),
        asks("restart", &server.key),
    ));
    menu.push(entry(
        "Change the command in Settings → Language servers",
        None,
        Does::Heading,
    ));
    menu
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn references_heading(references: &ReferencesFound) -> Block {
    let files = references
        .places
        .iter()
        .map(|place| place.path.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let total = references.total as usize;
    let shown = references.places.len();
    let count = if shown < total {
        format!(
            "the first {shown} of {total} in {}",
            counted(files, "file", "files")
        )
    } else {
        format!("{} in {}", total, counted(files, "file", "files"))
    };
    Block::Section(SectionHeading {
        rename: None,
        title: format!("References to {}", references.word),
        count: Some(count),
        folds: None,
        closed: None,
        sort: None,
        actions: Vec::new(),
        priority: None,
        remember: None,
        check: None,
    })
}

fn nothing_shown() -> Block {
    Block::Empty(EmptyState {
        icon: Some("server".to_owned()),
        title: "No references yet".to_owned(),
        detail: Some(
            "Right-click a name in a file and pick Find references, or press ⇧F12, and where it's used shows here."
                .to_owned(),
        ),
        action: None,
    })
}

fn chip_of(known: &Known) -> Item {
    let server = &known.server;
    let (detail, tone, menu) = match &known.standing {
        Standing::Running => ("running", Tone::Ok, running_menu(server)),
        Standing::Stopped(why) => ("stopped", Tone::Idle, stopped_menu(server, *why)),
        Standing::Missing { install } => (
            "not found",
            Tone::Idle,
            missing_menu(server, install.as_deref()),
        ),
    };
    Item {
        text: program_of(&server.command).to_owned(),
        detail: Some(detail.to_owned()),
        tone: Some(tone),
        menu,
        more: None,
        popover: None,
        placing: None,
    }
}

impl Servers {
    fn settle(&mut self, server: Server, standing: Standing) {
        self.servers
            .insert(server.key.clone(), Known { server, standing });
    }

    fn forget_problems_of(&mut self, key: &str) {
        let held: Vec<&String> = self
            .documents
            .iter()
            .filter(|(_, served)| *served == key)
            .map(|(path, _)| path)
            .collect();
        let paths: Vec<String> = held.into_iter().cloned().collect();
        for path in paths {
            self.problems.remove(&path);
        }
    }
}

impl Fold for Servers {
    fn server_started(&mut self, event: Event<ServerStarted>) -> Result<(), String> {
        self.settle(event.payload.server, Standing::Running);
        Ok(())
    }

    fn server_stopped(&mut self, event: Event<ServerStopped>) -> Result<(), String> {
        let ServerStopped { key, why } = event.payload;
        self.forget_problems_of(&key);
        if let Some(known) = self.servers.get_mut(&key) {
            known.standing = Standing::Stopped(why);
        }
        Ok(())
    }

    fn server_missing(&mut self, event: Event<ServerMissing>) -> Result<(), String> {
        let ServerMissing { server, install } = event.payload;
        self.settle(server, Standing::Missing { install });
        Ok(())
    }

    fn document_opened(&mut self, event: Event<DocumentOpened>) -> Result<(), String> {
        let document = event.payload.document;
        if self.documents.len() >= MOST_DOCUMENTS
            && !self.documents.contains_key(&document.path)
            && let Some(oldest) = self.documents.keys().next().cloned()
        {
            self.documents.remove(&oldest);
            self.problems.remove(&oldest);
        }
        self.documents.insert(document.path, document.server);
        Ok(())
    }

    fn document_closed(&mut self, event: Event<DocumentClosed>) -> Result<(), String> {
        self.documents.remove(&event.payload.path);
        self.problems.remove(&event.payload.path);
        Ok(())
    }

    fn problems_published(&mut self, event: Event<ProblemsPublished>) -> Result<(), String> {
        let Reported { path, problems } = event.payload.reported;
        if problems.is_empty() {
            self.problems.remove(&path);
        } else if self.documents.contains_key(&path) {
            self.problems.insert(path, problems);
        }
        Ok(())
    }

    fn references_shown(&mut self, event: Event<ReferencesShown>) -> Result<(), String> {
        let mut references = event.payload.references;
        references.places.truncate(MOST_PLACES);
        self.shown = Some(references);
        Ok(())
    }

    fn servers_lost(&mut self, _event: Event<ServersLost>) -> Result<(), String> {
        *self = Servers::default();
        Ok(())
    }

    fn marks(&self, path: String) -> MarksReply {
        self.problems
            .get(&path)
            .map(|problems| problems.iter().map(mark).collect())
            .unwrap_or_default()
    }

    fn diagnostics(
        &self,
        path: Option<String>,
        first_line: Option<u32>,
        last_line: Option<u32>,
    ) -> DiagnosticsReply {
        let lines = first_line.unwrap_or(1)..=last_line.unwrap_or(u32::MAX);
        let mut found: Vec<Located> = self
            .problems
            .iter()
            .filter(|(held, _)| path.as_ref().is_none_or(|wanted| wanted == *held))
            .flat_map(|(held, problems)| {
                problems
                    .iter()
                    .filter(|problem| lines.contains(&problem.line))
                    .map(|problem| located(held, problem))
            })
            .collect();
        found.sort_by_key(|one| (severity_rank(one.severity), one.path.clone(), one.line));
        let total = found.len() as u32;
        found.truncate(MOST_REPORTED);
        Report {
            problems: found,
            total,
        }
    }

    fn chip(&self, path: String) -> ChipReply {
        let key = self.documents.get(&path)?;
        self.servers.get(key).map(chip_of)
    }

    fn references_name(&self) -> ReferencesNameReply {
        match &self.shown {
            Some(references) => format!("References · {}", references.word),
            None => "References".to_owned(),
        }
    }

    fn references_panel(&self) -> ReferencesPanelReply {
        match &self.shown {
            Some(references) => vec![
                references_heading(references),
                Block::CodePlaces(CodePlaces {
                    places: references.places.clone(),
                }),
            ],
            None => vec![nothing_shown()],
        }
    }
}

impl Upcasters for Servers {}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn server(key: &str, command: &str) -> Value {
        json!({"key": key, "language": "rust", "command": command, "folder": "/work", "idleMinutes": 10})
    }

    fn problem(severity: &str, line: u32, code: Value, message: &str) -> Value {
        json!({"severity": severity, "line": line, "column": 5, "message": message, "code": code})
    }

    fn opened(folded: &mut mozaic_fold::testing::Folded<Servers>, path: &str, key: &str) {
        folded.fold(
            "document-opened",
            json!({"document": {"path": path, "server": key}}),
        );
    }

    fn published(
        folded: &mut mozaic_fold::testing::Folded<Servers>,
        path: &str,
        problems: Vec<Value>,
    ) {
        folded.fold(
            "problems-published",
            json!({"reported": {"path": path, "problems": problems}}),
        );
    }

    fn running() -> mozaic_fold::testing::Folded<Servers> {
        let mut folded = mozaic_fold::folded!(Servers, crate::mozaic_language_servers);
        folded.fold(
            "server-started",
            json!({"server": server("k", "/bin/rust-analyzer")}),
        );
        opened(&mut folded, "/work/a.rs", "k");
        folded
    }

    #[test]
    fn problems_become_marks_in_their_tones_with_the_code_in_front() {
        let mut folded = running();
        published(
            &mut folded,
            "/work/a.rs",
            vec![
                problem("error", 3, json!("E0308"), "mismatched types"),
                problem("warning", 4, Value::Null, "unused variable"),
                problem("information", 9, Value::Null, "see also"),
            ],
        );
        let marks = folded.ask("marks", json!({"path": "/work/a.rs"}));
        assert_eq!(marks[0]["tone"], "bad");
        assert_eq!(marks[0]["line"], 3);
        assert_eq!(marks[0]["column"], 5);
        assert_eq!(marks[0]["message"], "E0308: mismatched types");
        assert_eq!(marks[1]["tone"], "warn");
        assert_eq!(marks[1]["message"], "unused variable");
        assert_eq!(marks[2]["tone"], "info");
        assert_eq!(
            folded.ask("marks", json!({"path": "/work/b.rs"})),
            json!([])
        );
    }

    #[test]
    fn what_a_server_says_again_replaces_what_it_said_and_an_empty_list_clears_it() {
        let mut folded = running();
        published(
            &mut folded,
            "/work/a.rs",
            vec![problem("error", 1, Value::Null, "one")],
        );
        published(
            &mut folded,
            "/work/a.rs",
            vec![problem("error", 2, Value::Null, "two")],
        );
        let marks = folded.ask("marks", json!({"path": "/work/a.rs"}));
        assert_eq!(
            (marks.as_array().unwrap().len(), marks[0]["line"].clone()),
            (1, json!(2))
        );
        published(&mut folded, "/work/a.rs", vec![]);
        assert_eq!(
            folded.ask("marks", json!({"path": "/work/a.rs"})),
            json!([])
        );
    }

    #[test]
    fn problems_for_a_file_no_panel_holds_are_not_kept() {
        let mut folded = running();
        published(
            &mut folded,
            "/work/other.rs",
            vec![problem("error", 1, Value::Null, "x")],
        );
        assert_eq!(
            folded.ask("marks", json!({"path": "/work/other.rs"})),
            json!([])
        );
        published(
            &mut folded,
            "/work/a.rs",
            vec![problem("error", 1, Value::Null, "x")],
        );
        folded.fold("document-closed", json!({"path": "/work/a.rs"}));
        assert_eq!(
            folded.ask("marks", json!({"path": "/work/a.rs"})),
            json!([])
        );
        assert_eq!(
            folded.ask("chip", json!({"path": "/work/a.rs"})),
            Value::Null
        );
    }

    #[test]
    fn a_stopped_server_takes_its_files_problems_with_it_and_says_why_in_the_chip() {
        let mut folded = running();
        published(
            &mut folded,
            "/work/a.rs",
            vec![problem("error", 1, Value::Null, "x")],
        );
        folded.fold("server-stopped", json!({"key": "k", "why": "idle"}));
        assert_eq!(
            folded.ask("marks", json!({"path": "/work/a.rs"})),
            json!([])
        );
        let chip = folded.ask("chip", json!({"path": "/work/a.rs"}));
        assert_eq!(chip["detail"], "stopped");
        assert_eq!(chip["menu"][0]["label"], "Stopped when it went unused");
        assert_eq!(chip["menu"][0]["does"]["_tag"], "heading");
        assert_eq!(chip["menu"][1]["label"], "Start");
        assert_eq!(chip["menu"][1]["does"]["request"], "start");
        assert_eq!(chip["menu"][2]["label"], "Restart");
    }

    #[test]
    fn the_chip_of_a_running_server_names_its_command_and_offers_restart_and_stop() {
        let folded = running();
        let chip = folded.ask("chip", json!({"path": "/work/a.rs"}));
        assert_eq!(chip["text"], "rust-analyzer");
        assert_eq!(chip["detail"], "running");
        assert_eq!(chip["tone"], "ok");
        assert_eq!(
            chip["menu"][0]["label"],
            "Running · stops after 10 idle minutes"
        );
        assert_eq!(chip["menu"][0]["does"]["_tag"], "heading");
        assert_eq!(chip["menu"][1]["does"]["request"], "restart");
        assert_eq!(chip["menu"][1]["does"]["payload"], r#"{"server":"k"}"#);
        assert_eq!(chip["menu"][2]["does"]["request"], "stop");
    }

    #[test]
    fn a_missing_command_is_said_quietly_with_the_setting_and_the_install_line() {
        let mut folded = mozaic_fold::folded!(Servers, crate::mozaic_language_servers);
        folded.fold(
            "server-missing",
            json!({"server": server("m", "rust-analyzer"), "install": "rustup component add rust-analyzer"}),
        );
        opened(&mut folded, "/work/a.rs", "m");
        let chip = folded.ask("chip", json!({"path": "/work/a.rs"}));
        assert_eq!(chip["tone"], "idle");
        assert_eq!(chip["detail"], "not found");
        assert_eq!(chip["menu"][0]["label"], "rust-analyzer isn't on your PATH");
        assert_eq!(
            chip["menu"][1]["does"]["value"],
            "rustup component add rust-analyzer"
        );
        assert_eq!(chip["menu"][2]["label"], "Check again");
        assert_eq!(
            chip["menu"][3]["label"],
            "Change the command in Settings → Language servers"
        );
    }

    #[test]
    fn a_missing_command_with_no_known_install_line_offers_no_copy() {
        let mut folded = mozaic_fold::folded!(Servers, crate::mozaic_language_servers);
        folded.fold(
            "server-missing",
            json!({"server": server("m", "pylsp"), "install": null}),
        );
        opened(&mut folded, "/work/a.rs", "m");
        let chip = folded.ask("chip", json!({"path": "/work/a.rs"}));
        let labels: Vec<&str> = chip["menu"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["label"].as_str().unwrap())
            .collect();
        assert!(!labels.contains(&"Copy install line"));
    }

    #[test]
    fn a_restart_of_the_extension_forgets_every_server_and_file() {
        let mut folded = running();
        published(
            &mut folded,
            "/work/a.rs",
            vec![problem("error", 1, Value::Null, "x")],
        );
        folded.fold("servers-lost", json!({"reason": "reloaded"}));
        assert_eq!(
            folded.ask("chip", json!({"path": "/work/a.rs"})),
            Value::Null
        );
        assert_eq!(
            folded.ask("marks", json!({"path": "/work/a.rs"})),
            json!([])
        );
    }

    #[test]
    fn the_files_kept_are_bounded_dropping_the_first_by_name() {
        let mut folded = running();
        for at in 0..MOST_DOCUMENTS + 5 {
            opened(&mut folded, &format!("/work/f{at:04}.rs"), "k");
        }
        assert_eq!(
            folded.ask("chip", json!({"path": "/work/a.rs"})),
            Value::Null
        );
        assert_ne!(
            folded.ask(
                "chip",
                json!({"path": format!("/work/f{:04}.rs", MOST_DOCUMENTS + 4)})
            ),
            Value::Null
        );
    }

    fn opened_with_problems(folded: &mut mozaic_fold::testing::Folded<Servers>) {
        opened(folded, "/work/b.rs", "k");
        published(
            folded,
            "/work/a.rs",
            vec![
                problem("warning", 2, Value::Null, "unused"),
                problem("error", 8, json!("E1"), "bad"),
            ],
        );
        published(
            folded,
            "/work/b.rs",
            vec![problem("error", 1, Value::Null, "worse")],
        );
    }

    #[test]
    fn the_diagnostics_of_every_open_file_list_errors_first_with_file_line_severity_and_message() {
        let mut folded = running();
        opened_with_problems(&mut folded);
        let said = folded.ask("diagnostics", json!({}));
        assert_eq!(said["total"], 3);
        let found = said["problems"].as_array().unwrap();
        let lines: Vec<(&str, u64, &str, &str)> = found
            .iter()
            .map(|one| {
                (
                    one["path"].as_str().unwrap(),
                    one["line"].as_u64().unwrap(),
                    one["severity"].as_str().unwrap(),
                    one["message"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            lines,
            vec![
                ("/work/a.rs", 8, "error", "E1: bad"),
                ("/work/b.rs", 1, "error", "worse"),
                ("/work/a.rs", 2, "warning", "unused"),
            ]
        );
    }

    #[test]
    fn the_diagnostics_of_one_file_can_be_cut_to_a_range_of_lines() {
        let mut folded = running();
        opened_with_problems(&mut folded);
        let whole = folded.ask("diagnostics", json!({"path": "/work/a.rs"}));
        assert_eq!(whole["problems"].as_array().unwrap().len(), 2);
        let cut = folded.ask(
            "diagnostics",
            json!({"path": "/work/a.rs", "firstLine": 5, "lastLine": 9}),
        );
        assert_eq!(cut["total"], 1);
        assert_eq!(cut["problems"][0]["line"], 8);
        let none = folded.ask("diagnostics", json!({"path": "/work/c.rs"}));
        assert_eq!(none, json!({"problems": [], "total": 0}));
    }

    #[test]
    fn the_diagnostics_are_bounded_and_say_how_many_there_were() {
        let mut folded = running();
        let many: Vec<Value> = (1..=MOST_REPORTED as u32 + 20)
            .map(|line| problem("error", line, Value::Null, &"x".repeat(MOST_MESSAGE + 50)))
            .collect();
        published(&mut folded, "/work/a.rs", many);
        let said = folded.ask("diagnostics", json!({}));
        assert_eq!(said["total"], MOST_REPORTED + 20);
        let found = said["problems"].as_array().unwrap();
        assert_eq!(found.len(), MOST_REPORTED);
        assert_eq!(
            found[0]["message"].as_str().unwrap().chars().count(),
            MOST_MESSAGE + 1
        );
    }

    fn place(path: &str, line: u32) -> Value {
        json!({"path": path, "line": line, "column": 5, "end": 10, "text": "    greet();"})
    }

    fn shown(
        folded: &mut mozaic_fold::testing::Folded<Servers>,
        word: &str,
        places: Vec<Value>,
        total: u32,
    ) {
        folded.fold(
            "references-shown",
            json!({"references": {"word": word, "places": places, "total": total}}),
        );
    }

    #[test]
    fn a_references_panel_is_named_for_its_word_and_lists_its_places_under_a_count() {
        let mut folded = mozaic_fold::folded!(Servers, crate::mozaic_language_servers);
        shown(
            &mut folded,
            "greet",
            vec![
                place("/w/main.rs", 2),
                place("/w/main.rs", 3),
                place("/w/a.rs", 1),
            ],
            3,
        );
        assert_eq!(
            folded.ask("references-name", json!({})),
            "References · greet"
        );
        let body = folded.ask("references-panel", json!({}));
        assert_eq!(body[0]["title"], "References to greet");
        assert_eq!(body[0]["count"], "3 in 2 files");
        assert_eq!(body[0]["_tag"], "section");
        assert_eq!(body[1]["_tag"], "codePlaces");
        let places = body[1]["places"].as_array().unwrap();
        assert_eq!(places.len(), 3);
        assert_eq!(places[2]["path"], "/w/a.rs");
    }

    #[test]
    fn a_new_answer_takes_the_place_of_the_last_and_a_cut_list_says_so() {
        let mut folded = mozaic_fold::folded!(Servers, crate::mozaic_language_servers);
        shown(&mut folded, "greet", vec![place("/w/a.rs", 1)], 1);
        assert_eq!(
            folded.ask("references-panel", json!({}))[0]["count"],
            "1 in 1 file"
        );
        let many: Vec<Value> = (1..=MOST_PLACES as u32 + 5)
            .map(|line| place("/w/b.rs", line))
            .collect();
        shown(&mut folded, "shout", many, 400);
        assert_eq!(
            folded.ask("references-name", json!({})),
            "References · shout"
        );
        let body = folded.ask("references-panel", json!({}));
        assert_eq!(
            body[0]["count"],
            format!("the first {MOST_PLACES} of 400 in 1 file")
        );
        assert_eq!(body[1]["places"].as_array().unwrap().len(), MOST_PLACES);
    }

    #[test]
    fn a_references_panel_with_nothing_shown_says_how_to_find_some() {
        let folded = mozaic_fold::folded!(Servers, crate::mozaic_language_servers);
        assert_eq!(folded.ask("references-name", json!({})), "References");
        let body = folded.ask("references-panel", json!({}));
        assert_eq!(body[0]["_tag"], "empty");
        assert_eq!(body[0]["title"], "No references yet");
    }
}
