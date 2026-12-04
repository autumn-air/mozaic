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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyledRun {
    pub text: String,
    pub fg: u32,
    pub bg: u32,
    pub flags: u16,
    pub cells: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutputLine {
    pub runs: Vec<StyledRun>,
    pub wrapped: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionStarted {
    pub shell: String,
    pub home: String,
    pub started_at_ms: U64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockStarted {
    pub block: u32,
    pub command: String,
    pub cwd: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockFinished {
    pub block: u32,
    pub command: String,
    pub cwd: String,
    pub exit_code: Option<i32>,
    pub duration_ms: u32,
    pub hidden_lines: u32,
    pub lines: Vec<OutputLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentTool {
    pub title: String,
    pub kind: String,
    pub status: String,
    pub output: String,
    pub exit_code: Option<i32>,
    pub explanation: Option<String>,
    pub input: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentTurnStarted {
    pub turn: u32,
    pub prompt: String,
    pub cwd: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum AgentPart {
    Text { value: String },
    Tool { value: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentTurnFinished {
    pub turn: u32,
    pub prompt: String,
    pub cwd: String,
    pub context_note: Option<String>,
    pub text: String,
    pub tools: Vec<AgentTool>,
    pub parts: Option<Vec<AgentPart>>,
    pub stop_reason: String,
    pub duration_ms: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum Event {
    SessionStarted(SessionStarted),
    CwdChanged { value: String },
    BlockStarted(BlockStarted),
    BlockFinished(BlockFinished),
    AgentTurnStarted(AgentTurnStarted),
    AgentTurnFinished(AgentTurnFinished),
    DocOpened { value: String },
    DocClosed,
    StreamCleared { value: U64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum StreamItem {
    Block(BlockFinished),
    Restarted(SessionStarted),
    AgentTurn(AgentTurnFinished),
    NewSession { value: U64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StreamState {
    pub items: Vec<StreamItem>,
    pub cwd: String,
    pub doc: Option<String>,
}
