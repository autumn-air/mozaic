use mozaic_wit_json::{Bytes, F32, F64, S64, U64, WitResult};
use serde::{Deserialize, Serialize};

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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockStarted {
    pub session: SessionId,
    pub block: BlockId,
    pub command: String,
    pub cwd: String,
    pub started_at_ms: U64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cursor {
    pub line: S64,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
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
    pub data: Bytes,
    pub byte: u8,
    pub ratio: F64,
    pub scale: F32,
    pub small: i8,
    pub medium: u16,
    pub first: char,
    pub span: (u32, i16,),
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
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
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fixture {
    pub events: Vec<Event>,
    pub replies: Vec<RunReply>,
}

pub const PACKAGE: &str = "mozaic:terminal";
