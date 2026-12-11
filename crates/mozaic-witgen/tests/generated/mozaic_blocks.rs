use mozaic_wit_json::{U64, WitResult};
use serde::{Deserialize, Serialize};

pub type BlockId = String;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Block {
    pub block: BlockId,
    pub command: String,
    pub exit_code: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
pub enum RunError {
    SessionBusy,
    Rejected { value: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockStarted {
    pub block: BlockId,
    pub command: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockExited {
    pub block: BlockId,
    pub exit_code: Option<i32>,
    pub duration_ms: U64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Run {
    pub command: String,
    pub cwd: String,
}

pub type RunReply = WitResult<BlockId, RunError>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Clear {}

pub type ClearReply = WitResult<(), ()>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionBusy {}

pub type SessionBusyReply = bool;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LastBlocks {
    pub count: u32,
}

pub type LastBlocksReply = Vec<Block>;

impl mozaic_wit_json::Fact for BlockStarted {
    const TYPE: &'static str = "mozaic:blocks/block-started";
}

impl mozaic_wit_json::Fact for BlockExited {
    const TYPE: &'static str = "mozaic:blocks/block-exited";
}

impl mozaic_wit_json::Request for Run {
    const TYPE: &'static str = "mozaic:blocks/run";
    type Reply = RunReply;
}

impl mozaic_wit_json::Request for Clear {
    const TYPE: &'static str = "mozaic:blocks/clear";
    type Reply = ClearReply;
}

impl mozaic_wit_json::Query for SessionBusy {
    const TYPE: &'static str = "mozaic:blocks/session-busy";
    type Reply = SessionBusyReply;
}

impl mozaic_wit_json::Query for LastBlocks {
    const TYPE: &'static str = "mozaic:blocks/last-blocks";
    type Reply = LastBlocksReply;
}

pub trait Fold: Default + serde::Serialize + serde::de::DeserializeOwned {
    fn block_started(&mut self, event: mozaic_wit_json::Event<BlockStarted>) -> Result<(), String>;
    fn block_exited(&mut self, event: mozaic_wit_json::Event<BlockExited>) -> Result<(), String>;
    fn session_busy(&self) -> SessionBusyReply;
    fn last_blocks(&self, count: u32) -> LastBlocksReply;
}

pub fn apply<F: Fold>(state: &mut F, event: &str) -> Result<(), String> {
    let event = mozaic_wit_json::Event::parse(event)?;
    match event.type_name.as_str() {
        "mozaic:blocks/block-started" => state.block_started(event.decode()?),
        "mozaic:blocks/block-exited" => state.block_exited(event.decode()?),
        other => Err(format!("this fold doesn't fold `{other}`")),
    }
}

pub fn query<F: Fold>(state: &F, name: &str, args: &str) -> Result<String, String> {
    match name {
        "mozaic:blocks/session-busy" => {
            mozaic_wit_json::decode::<SessionBusy>(args)?;
            mozaic_wit_json::encode(&state.session_busy())
        }
        "mozaic:blocks/last-blocks" => {
            let asked: LastBlocks = mozaic_wit_json::decode(args)?;
            mozaic_wit_json::encode(&state.last_blocks(asked.count))
        }
        other => Err(format!("this fold has no query `{other}`")),
    }
}

pub trait Reactor {
    fn run(&mut self, event: mozaic_wit_json::Event<Run>) -> Result<mozaic_wit_json::Answer<RunReply>, String>;
    fn clear(&mut self, event: mozaic_wit_json::Event<Clear>) -> Result<mozaic_wit_json::Answer<ClearReply>, String>;
}

pub fn react<R: Reactor>(reactor: &mut R, event: &str) -> Result<Option<mozaic_wit_json::Answer<String>>, String> {
    let event = mozaic_wit_json::Event::parse(event)?;
    match event.type_name.as_str() {
        "mozaic:blocks/run" => reactor.run(event.decode()?)?.encode().map(Some),
        "mozaic:blocks/clear" => reactor.clear(event.decode()?)?.encode().map(Some),
        other => Err(format!("this reactor doesn't react to `{other}`")),
    }
}

pub const PACKAGE: &str = "mozaic:blocks";

pub mod v0_1_0 {
    use mozaic_wit_json::{WitResult};
    use serde::{Deserialize, Serialize};

    pub type BlockId = String;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "_tag", rename_all = "camelCase", deny_unknown_fields)]
    pub enum RunError {
        SessionBusy,
        Rejected { value: String },
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct BlockStarted {
        pub command: String,
        pub block: BlockId,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct BlockExited {
        pub block: BlockId,
        pub exit_code: i32,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct Run {
        pub command: String,
        pub cwd: String,
    }

    pub type RunReply = WitResult<BlockId, RunError>;
}

pub trait Upcasters {
    fn block_exited_0_1_0(old: v0_1_0::BlockExited) -> BlockExited;
}

pub const VERSIONS: &[&str] = &["0.1.0", "0.2.0"];

pub fn upcast<U: Upcasters>(type_name: &str, version: &str, mut payload: String) -> serde_json::Result<String> {
    let Some(start) = VERSIONS.iter().position(|known| *known == version) else {
        return Err(<serde_json::Error as serde::de::Error>::custom(format!("unknown version {version}")));
    };
    for from in &VERSIONS[start..] {
        payload = match (type_name, *from) {
            ("mozaic:blocks/block-exited", "0.1.0") => serde_json::to_string(&U::block_exited_0_1_0(serde_json::from_str(&payload)?))?,
            _ => payload,
        };
    }
    Ok(payload)
}
