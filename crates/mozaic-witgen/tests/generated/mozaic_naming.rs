use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Any {
    pub r#type: String,
    #[serde(rename = "self")]
    pub self_: u32,
    pub r#gen: bool,
    pub r#try: Option<u32>,
    #[serde(rename = "URLPath")]
    pub url_path: String,
    #[serde(rename = "pathURL")]
    pub path_url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[serde(rename = "URLCase")]
    URLCase,
    #[serde(rename = "self")]
    Self_,
    Plain,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
pub enum Shape {
    #[serde(rename = "URLBox")]
    URLBox { value: u32 },
    #[serde(rename = "self")]
    Self_,
    #[serde(rename = "crate")]
    Crate { value: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Marks {
    #[serde(rename = "URLSeen")]
    pub url_seen: bool,
    #[serde(rename = "super")]
    pub super_: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Strategy {
    pub just: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Noted {
    pub item: Any,
    pub mode: Mode,
    pub shape: Shape,
    pub marks: Marks,
    pub strategy: Strategy,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Lookup {
    pub state: u32,
    pub args: String,
    pub asked: u32,
}

pub type LookupReply = u32;

impl mozaic_wit_json::Fact for Noted {
    const TYPE: &'static str = "mozaic:naming/noted";
}

impl mozaic_wit_json::Query for Lookup {
    const TYPE: &'static str = "mozaic:naming/lookup";
    type Reply = LookupReply;
}

pub trait Fold: Default + serde::Serialize + serde::de::DeserializeOwned {
    fn noted(&mut self, event: mozaic_wit_json::Event<Noted>) -> Result<(), String>;
    fn lookup(&self, state: u32, args: String, asked: u32) -> LookupReply;
}

pub fn apply<F: Fold>(state: &mut F, event: &str) -> Result<(), String> {
    let event = mozaic_wit_json::Event::parse(event)?;
    match event.type_name.as_str() {
        "mozaic:naming/noted" => state.noted(event.decode()?),
        other => Err(format!("this fold doesn't fold `{other}`")),
    }
}

pub fn query<F: Fold>(state: &F, name: &str, args: &str) -> Result<String, String> {
    match name {
        "mozaic:naming/lookup" => {
            let asked: Lookup = mozaic_wit_json::decode(args)?;
            mozaic_wit_json::encode(&state.lookup(asked.state, asked.args, asked.asked))
        }
        other => Err(format!("this fold has no query `{other}`")),
    }
}

pub const PACKAGE: &str = "mozaic:naming";

pub trait Upcasters {}

pub const VERSIONS: &[&str] = &["0.1.0"];

pub fn upcast<U: Upcasters>(_type_name: &str, version: &str, payload: String) -> serde_json::Result<String> {
    if VERSIONS.contains(&version) {
        Ok(payload)
    } else {
        Err(<serde_json::Error as serde::de::Error>::custom(format!("unknown version {version}")))
    }
}
