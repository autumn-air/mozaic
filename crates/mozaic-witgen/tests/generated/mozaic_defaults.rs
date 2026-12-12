use mozaic_wit_json::{F32, U64, WitResult};
use serde::{Deserialize, Serialize};

pub type Label = String;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Marks {
    pub bold: bool,
    pub faint: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Calm,
    Loud,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
pub enum Shape {
    Dot,
    Line { value: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plain {
    pub name: Label,
    pub count: U64,
    pub ratio: F32,
    pub tags: Vec<String>,
    pub note: Option<Tone>,
    pub marks: Marks,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Nested {
    pub inner: Plain,
    pub extra: Option<Shape>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mood {
    #[default]
    Plain,
    Odd,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
pub enum Pick {
    #[default]
    None,
    One { value: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
pub enum Carried {
    One { value: String },
    Named { value: String },
}

impl Default for Carried {
    fn default() -> Self {
        Carried::Named { value: Default::default() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithMarkedEnum {
    pub mood: Mood,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithMarkedVariant {
    pub pick: Pick,
    pub carried: Carried,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithEnum {
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithVariant {
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithNestedEnum {
    pub inner: WithEnum,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithChar {
    pub letter: char,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithResult {
    pub outcome: WitResult<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendPlain {
    pub value: Plain,
}

pub type SendPlainReply = WitResult<(), ()>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendNested {
    pub value: Nested,
}

pub type SendNestedReply = WitResult<(), ()>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendWithEnum {
    pub value: WithEnum,
}

pub type SendWithEnumReply = WitResult<(), ()>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendWithMarkedEnum {
    pub value: WithMarkedEnum,
}

pub type SendWithMarkedEnumReply = WitResult<(), ()>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendWithMarkedVariant {
    pub value: WithMarkedVariant,
}

pub type SendWithMarkedVariantReply = WitResult<(), ()>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendWithVariant {
    pub value: WithVariant,
}

pub type SendWithVariantReply = WitResult<(), ()>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendWithNestedEnum {
    pub value: WithNestedEnum,
}

pub type SendWithNestedEnumReply = WitResult<(), ()>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendWithChar {
    pub value: WithChar,
}

pub type SendWithCharReply = WitResult<(), ()>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendWithResult {
    pub value: WithResult,
}

pub type SendWithResultReply = WitResult<(), ()>;

impl mozaic_wit_json::Request for SendPlain {
    const TYPE: &'static str = "mozaic:defaults/send-plain";
    type Reply = SendPlainReply;
}

impl mozaic_wit_json::Request for SendNested {
    const TYPE: &'static str = "mozaic:defaults/send-nested";
    type Reply = SendNestedReply;
}

impl mozaic_wit_json::Request for SendWithEnum {
    const TYPE: &'static str = "mozaic:defaults/send-with-enum";
    type Reply = SendWithEnumReply;
}

impl mozaic_wit_json::Request for SendWithMarkedEnum {
    const TYPE: &'static str = "mozaic:defaults/send-with-marked-enum";
    type Reply = SendWithMarkedEnumReply;
}

impl mozaic_wit_json::Request for SendWithMarkedVariant {
    const TYPE: &'static str = "mozaic:defaults/send-with-marked-variant";
    type Reply = SendWithMarkedVariantReply;
}

impl mozaic_wit_json::Request for SendWithVariant {
    const TYPE: &'static str = "mozaic:defaults/send-with-variant";
    type Reply = SendWithVariantReply;
}

impl mozaic_wit_json::Request for SendWithNestedEnum {
    const TYPE: &'static str = "mozaic:defaults/send-with-nested-enum";
    type Reply = SendWithNestedEnumReply;
}

impl mozaic_wit_json::Request for SendWithChar {
    const TYPE: &'static str = "mozaic:defaults/send-with-char";
    type Reply = SendWithCharReply;
}

impl mozaic_wit_json::Request for SendWithResult {
    const TYPE: &'static str = "mozaic:defaults/send-with-result";
    type Reply = SendWithResultReply;
}

pub trait Reactor {
    fn send_plain(&mut self, event: mozaic_wit_json::Event<SendPlain>) -> Result<mozaic_wit_json::Answer<SendPlainReply>, String>;
    fn send_nested(&mut self, event: mozaic_wit_json::Event<SendNested>) -> Result<mozaic_wit_json::Answer<SendNestedReply>, String>;
    fn send_with_enum(&mut self, event: mozaic_wit_json::Event<SendWithEnum>) -> Result<mozaic_wit_json::Answer<SendWithEnumReply>, String>;
    fn send_with_marked_enum(&mut self, event: mozaic_wit_json::Event<SendWithMarkedEnum>) -> Result<mozaic_wit_json::Answer<SendWithMarkedEnumReply>, String>;
    fn send_with_marked_variant(&mut self, event: mozaic_wit_json::Event<SendWithMarkedVariant>) -> Result<mozaic_wit_json::Answer<SendWithMarkedVariantReply>, String>;
    fn send_with_variant(&mut self, event: mozaic_wit_json::Event<SendWithVariant>) -> Result<mozaic_wit_json::Answer<SendWithVariantReply>, String>;
    fn send_with_nested_enum(&mut self, event: mozaic_wit_json::Event<SendWithNestedEnum>) -> Result<mozaic_wit_json::Answer<SendWithNestedEnumReply>, String>;
    fn send_with_char(&mut self, event: mozaic_wit_json::Event<SendWithChar>) -> Result<mozaic_wit_json::Answer<SendWithCharReply>, String>;
    fn send_with_result(&mut self, event: mozaic_wit_json::Event<SendWithResult>) -> Result<mozaic_wit_json::Answer<SendWithResultReply>, String>;
}

pub fn react<R: Reactor>(reactor: &mut R, event: &str) -> Result<Option<mozaic_wit_json::Answer<String>>, String> {
    let event = mozaic_wit_json::Event::parse(event)?;
    match event.type_name.as_str() {
        "mozaic:defaults/send-plain" => reactor.send_plain(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-nested" => reactor.send_nested(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-with-enum" => reactor.send_with_enum(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-with-marked-enum" => reactor.send_with_marked_enum(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-with-marked-variant" => reactor.send_with_marked_variant(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-with-variant" => reactor.send_with_variant(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-with-nested-enum" => reactor.send_with_nested_enum(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-with-char" => reactor.send_with_char(event.decode()?)?.encode().map(Some),
        "mozaic:defaults/send-with-result" => reactor.send_with_result(event.decode()?)?.encode().map(Some),
        other => Err(format!("this reactor doesn't react to `{other}`")),
    }
}

pub const PACKAGE: &str = "mozaic:defaults";

pub trait Upcasters {}

pub const VERSIONS: &[&str] = &["0.1.0"];

pub fn upcast<U: Upcasters>(_type_name: &str, version: &str, payload: String) -> serde_json::Result<String> {
    if VERSIONS.contains(&version) {
        Ok(payload)
    } else {
        Err(<serde_json::Error as serde::de::Error>::custom(format!("unknown version {version}")))
    }
}
