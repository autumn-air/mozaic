use std::collections::HashMap;

use mozaic_agent::SavedScripts;

use crate::mozaic_tune::ScriptsNoted;
use crate::words::fingerprint;

const STREAM: &str = crate::mozaic_tune::PACKAGE;
const KEY: &str = "saved scripts";

pub fn note(
    announced: &mut HashMap<&'static str, String>,
    names: Vec<String>,
    caused_by: &str,
) -> Result<(), String> {
    announced.insert(KEY, fingerprint(&names.join("\n")));
    mozaic_reactor::emit(STREAM, &ScriptsNoted { names }, Some(caused_by))
}

pub fn read(announced: &mut HashMap<&'static str, String>, caused_by: &str) -> Result<(), String> {
    let Ok(saved) = mozaic_reactor::query(mozaic_agent::PACKAGE, &SavedScripts {}) else {
        return Ok(());
    };
    let names: Vec<String> = saved.into_iter().map(|each| each.script.name).collect();
    let unchanged = announced.get(KEY) == Some(&fingerprint(&names.join("\n")));
    if unchanged || (names.is_empty() && !announced.contains_key(KEY)) {
        return Ok(());
    }
    note(announced, names, caused_by)
}
