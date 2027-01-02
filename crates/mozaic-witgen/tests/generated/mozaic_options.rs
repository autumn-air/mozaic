use serde::{Deserialize, Serialize};

pub type MaybeNote = Option<String>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marks {
    pub bold: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aliased: MaybeNote,
    pub marks: Marks,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum Picked {
    Row(Row),
    Note { value: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Nested {
    pub notes: Vec<Option<String>>,
    pub pair: (Option<u32>, u32,),
    pub picked: Picked,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowAdded {
    pub row: Row,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rows {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: MaybeNote,
}

pub type RowsReply = Vec<Row>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NestedRows {}

pub type NestedRowsReply = Nested;

impl mozaic_wit_json::Fact for RowAdded {
    const TYPE: &'static str = "mozaic:options/row-added";
}

impl mozaic_wit_json::Query for Rows {
    const TYPE: &'static str = "mozaic:options/rows";
    type Reply = RowsReply;
}

impl mozaic_wit_json::Query for NestedRows {
    const TYPE: &'static str = "mozaic:options/nested-rows";
    type Reply = NestedRowsReply;
}

pub trait Fold: Default + serde::Serialize + serde::de::DeserializeOwned {
    fn row_added(&mut self, event: mozaic_wit_json::Event<RowAdded>) -> Result<(), String>;
    fn rows(&self, after: Option<u32>, note: MaybeNote) -> RowsReply;
    fn nested_rows(&self) -> NestedRowsReply;
}

pub fn apply<F: Fold>(state: &mut F, event: &str) -> Result<(), String> {
    let event = mozaic_wit_json::Event::parse(event)?;
    match event.type_name.as_str() {
        "mozaic:options/row-added" => state.row_added(event.decode()?),
        other => Err(format!("this fold doesn't fold `{other}`")),
    }
}

pub fn query<F: Fold>(state: &F, name: &str, args: &str) -> Result<String, String> {
    match name {
        "mozaic:options/rows" => {
            let asked: Rows = mozaic_wit_json::decode(args)?;
            mozaic_wit_json::encode(&state.rows(asked.after, asked.note))
        }
        "mozaic:options/nested-rows" => {
            mozaic_wit_json::decode::<NestedRows>(args)?;
            mozaic_wit_json::encode(&state.nested_rows())
        }
        other => Err(format!("this fold has no query `{other}`")),
    }
}

pub const PACKAGE: &str = "mozaic:options";

pub trait Upcasters {}

pub const VERSIONS: &[&str] = &["0.2.0"];

pub fn upcast<U: Upcasters>(_type_name: &str, version: &str, payload: String) -> serde_json::Result<String> {
    if VERSIONS.contains(&version) {
        Ok(payload)
    } else {
        Err(<serde_json::Error as serde::de::Error>::custom(format!("unknown version {version}")))
    }
}
