use mozaic_log::StoredRow;
use mozaic_wit_json::Event;
use serde_json::value::RawValue;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentEvent {
    seq: u64,
    stream: String,
    type_name: String,
    envelope: String,
}

impl CurrentEvent {
    pub(crate) fn new(row: StoredRow) -> anyhow::Result<Self> {
        let event = Event {
            id: row.id.to_string(),
            seq: row.seq,
            ts: row.ts,
            stream: row.stream,
            source: row.source,
            caused_by: row.caused_by.map(|id| id.to_string()),
            type_name: row.type_name,
            version: row.version,
            payload: RawValue::from_string(row.payload)?,
        };
        let envelope = serde_json::to_string(&event)?;
        Ok(CurrentEvent {
            seq: event.seq,
            stream: event.stream,
            type_name: event.type_name,
            envelope,
        })
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn stream(&self) -> &str {
        &self.stream
    }

    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    pub fn envelope(&self) -> &str {
        &self.envelope
    }
}
