use mozaic_wit_json::{WitResult};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Noted {
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Note {
    pub text: String,
}

pub type NoteReply = WitResult<(), String>;

impl mozaic_wit_json::Fact for Noted {
    const TYPE: &'static str = "fixture:watcher/noted";
}

impl mozaic_wit_json::Request for Note {
    const TYPE: &'static str = "fixture:watcher/note";
    type Reply = NoteReply;
}

pub trait Reactor {
    fn started(&mut self, event: mozaic_wit_json::Event<fixture_shell::Started>) -> Result<(), String>;
    fn shell_finished(&mut self, event: mozaic_wit_json::Event<fixture_shell::Finished>) -> Result<(), String>;
    fn noted(&mut self, event: mozaic_wit_json::Event<Noted>) -> Result<(), String>;
    fn note(&mut self, event: mozaic_wit_json::Event<Note>) -> Result<mozaic_wit_json::Answer<NoteReply>, String>;
}

pub fn react<R: Reactor>(reactor: &mut R, event: &str) -> Result<Option<mozaic_wit_json::Answer<String>>, String> {
    let event = mozaic_wit_json::Event::parse(event)?;
    match event.type_name.as_str() {
        "fixture:shell/started" => reactor.started(event.decode()?).map(|()| None),
        "fixture:shell/finished" => reactor.shell_finished(event.decode()?).map(|()| None),
        "fixture:watcher/noted" => reactor.noted(event.decode()?).map(|()| None),
        "fixture:watcher/note" => reactor.note(event.decode()?)?.encode().map(Some),
        other => Err(format!("this reactor doesn't react to `{other}`")),
    }
}

pub const PACKAGE: &str = "fixture:watcher";

pub trait Upcasters {}

pub const VERSIONS: &[&str] = &["0.1.0"];

pub fn upcast<U: Upcasters>(_type_name: &str, version: &str, payload: String) -> serde_json::Result<String> {
    if VERSIONS.contains(&version) {
        Ok(payload)
    } else {
        Err(<serde_json::Error as serde::de::Error>::custom(format!("unknown version {version}")))
    }
}
