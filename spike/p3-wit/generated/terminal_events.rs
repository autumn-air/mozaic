use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! decimal_string_int {
    ($name:ident, $inner:ty) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name(pub $inner);

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map($name).map_err(serde::de::Error::custom)
            }
        }
    };
}

decimal_string_int!(U64, u64);
decimal_string_int!(S64, i64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct F32(pub f32);

impl Serialize for F32 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f32(self.0)
    }
}

impl<'de> Deserialize<'de> for F32 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let narrow = f64::deserialize(deserializer)? as f32;
        if narrow.is_finite() { Ok(F32(narrow)) } else { Err(serde::de::Error::custom("number is outside the f32 range")) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum WitResult<T, E> {
    Ok { value: T },
    Err { value: E },
}

pub type SessionId = String;

pub type BlockId = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StreamKind {
    Stdout,
    Stderr,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockFlags {
    pub collapsed: bool,
    pub pinned: bool,
    pub has_error: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockStarted {
    pub session: SessionId,
    pub block: BlockId,
    pub command: String,
    pub cwd: String,
    pub started_at_ms: U64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockExited {
    pub session: SessionId,
    pub block: BlockId,
    pub exit_code: Option<i32>,
    pub duration_ms: U64,
    pub flags: BlockFlags,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutputChunk {
    pub block: BlockId,
    pub stream: StreamKind,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cursor {
    pub line: S64,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum CwdSource {
    Prompt,
    Process { value: u32 },
    Manual { value: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CwdChanged {
    pub session: SessionId,
    pub path: String,
    pub source: CwdSource,
    pub cursor: Option<Cursor>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sample {
    pub data: Vec<u8>,
    pub ratio: f64,
    pub scale: F32,
    pub small: i8,
    pub medium: u16,
    pub first: char,
    pub span: (u32, i16,),
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum Event {
    BlockStarted(BlockStarted),
    BlockExited(BlockExited),
    Output(OutputChunk),
    CwdChanged(CwdChanged),
    Sample(Sample),
    Cleared,
    Renamed { value: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum RunError {
    SessionNotFound { value: SessionId },
    SessionBusy,
    Rejected { value: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunReply {
    pub outcome: WitResult<BlockId, RunError>,
    pub ack: WitResult<(), String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fixture {
    pub events: Vec<Event>,
    pub replies: Vec<RunReply>,
}
