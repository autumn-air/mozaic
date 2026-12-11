use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Started {
    pub command: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Finished {
    pub exit_code: i32,
}

impl mozaic_wit_json::Fact for Started {
    const TYPE: &'static str = "fixture:shell/started";
}

impl mozaic_wit_json::Fact for Finished {
    const TYPE: &'static str = "fixture:shell/finished";
}

pub const PACKAGE: &str = "fixture:shell";

pub trait Upcasters {}

pub const VERSIONS: &[&str] = &["0.1.0"];

pub fn upcast<U: Upcasters>(_type_name: &str, version: &str, payload: String) -> serde_json::Result<String> {
    if VERSIONS.contains(&version) {
        Ok(payload)
    } else {
        Err(<serde_json::Error as serde::de::Error>::custom(format!("unknown version {version}")))
    }
}
