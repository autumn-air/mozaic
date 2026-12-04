use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use mozaic_log::{Reader, StoredRow};
use mozaic_window::{
    Activity, ActivityItem, ActivityKind, ActivityRecord, ActivityShows, ToWindow, WatchActivity,
};
use mozaic_wit_json::{REPLY_SUFFIX, U64};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::server::{Outbox, State, problem, send};

const EVERY: Duration = Duration::from_millis(500);
const BATCH: usize = 200;
const TAIL_BYTES: u64 = 256 * 1024;

pub fn kind_of(type_name: &str, payload: &str, fact: bool) -> ActivityKind {
    if type_name.ends_with(REPLY_SUFFIX) {
        let answered = serde_json::from_str::<Value>(payload).unwrap_or_default();
        return match answered["_tag"].as_str() {
            Some("err") => ActivityKind::Refused,
            Some("failed") => ActivityKind::Failed,
            _ => ActivityKind::Reply,
        };
    }
    if fact {
        ActivityKind::Fact
    } else {
        ActivityKind::Request
    }
}

fn items(state: &State, rows: Vec<StoredRow>) -> Vec<ActivityItem> {
    rows.into_iter()
        .map(|row| {
            let fact = state.core.logs_fact(&row.source, &row.type_name);
            item(row, fact)
        })
        .collect()
}

fn item(row: StoredRow, fact: bool) -> ActivityItem {
    ActivityItem::Record(ActivityRecord {
        seq: U64(row.seq),
        ts: U64(row.ts),
        kind: kind_of(&row.type_name, &row.payload, fact),
        event: row.id.to_string(),
        strm: row.stream,
        source: row.source,
        typ: row.type_name,
        caused_by: row.caused_by.map(|id| id.to_string()),
        payload: row.payload,
    })
}

fn sent(outbox: &Outbox, id: u32, items: Vec<ActivityItem>) {
    send(outbox, &ToWindow::Activity(Activity { id, items }));
}

pub fn complete_lines(partial: &mut String, read: &str) -> Vec<String> {
    partial.push_str(read);
    let Some(end) = partial.rfind('\n') else {
        return Vec::new();
    };
    let rest = partial.split_off(end + 1);
    let lines = partial.lines().map(ToOwned::to_owned).collect();
    *partial = rest;
    lines
}

pub fn last_lines(lines: Vec<String>, count: usize) -> Vec<String> {
    let skip = lines.len().saturating_sub(count);
    lines.into_iter().skip(skip).collect()
}

async fn follow_records(
    state: &State,
    outbox: &Outbox,
    watch: &WatchActivity,
) -> anyhow::Result<()> {
    let reader: Reader = state.core.reader()?;
    let first = reader.latest_of_package(&watch.pkg, watch.count as usize)?;
    let mut last = first.last().map_or(0, |row| row.seq);
    sent(outbox, watch.id, items(state, first));
    loop {
        tokio::time::sleep(EVERY).await;
        let rows = reader.of_package_since(&watch.pkg, last, BATCH)?;
        if let Some(row) = rows.last() {
            last = row.seq;
            sent(outbox, watch.id, items(state, rows));
        }
    }
}

async fn read_after(path: &Path, offset: u64) -> std::io::Result<(String, u64)> {
    let mut file = match tokio::fs::File::open(path).await {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((String::new(), 0));
        }
        Err(error) => return Err(error),
    };
    let length = file.metadata().await?.len();
    let from = if length < offset { 0 } else { offset };
    file.seek(std::io::SeekFrom::Start(from)).await?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).await?;
    Ok((
        String::from_utf8_lossy(&bytes).into_owned(),
        from + bytes.len() as u64,
    ))
}

async fn follow_log(state: &State, outbox: &Outbox, watch: &WatchActivity) -> anyhow::Result<()> {
    let path = mozaic_host::stderr_log(&state.paths.logs(), &watch.pkg);
    let length = tokio::fs::metadata(&path)
        .await
        .map_or(0, |file| file.len());
    let mut offset = length.saturating_sub(TAIL_BYTES);
    let mut partial = String::new();
    let (read, next) = read_after(&path, offset).await?;
    offset = next;
    let mut lines = complete_lines(&mut partial, &read);
    if offset > TAIL_BYTES && !lines.is_empty() {
        lines.remove(0);
    }
    let first = last_lines(lines, watch.count as usize);
    sent(
        outbox,
        watch.id,
        first
            .into_iter()
            .map(|value| ActivityItem::Line { value })
            .collect(),
    );
    loop {
        tokio::time::sleep(EVERY).await;
        let (read, next) = read_after(&path, offset).await?;
        if next < offset {
            partial.clear();
        }
        offset = next;
        let lines = complete_lines(&mut partial, &read);
        if !lines.is_empty() {
            sent(
                outbox,
                watch.id,
                lines
                    .into_iter()
                    .map(|value| ActivityItem::Line { value })
                    .collect(),
            );
        }
    }
}

pub async fn follow(state: Arc<State>, outbox: Outbox, watch: WatchActivity) {
    let followed = match watch.shows {
        ActivityShows::Records => follow_records(&state, &outbox, &watch).await,
        ActivityShows::Log => follow_log(&state, &outbox, &watch).await,
    };
    if let Err(error) = followed {
        problem(
            &outbox,
            Some(watch.id),
            format!("following {}: {error:#}", watch.pkg),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_hands_on_whole_lines_and_keeps_the_rest_for_later() {
        let mut partial = String::new();
        assert_eq!(complete_lines(&mut partial, "one\ntw"), ["one"]);
        assert_eq!(partial, "tw");
        assert!(complete_lines(&mut partial, "o").is_empty());
        assert_eq!(complete_lines(&mut partial, "\nthree\n"), ["two", "three"]);
        assert_eq!(partial, "");
    }

    #[test]
    fn a_record_is_a_fact_a_request_or_how_one_was_answered() {
        assert_eq!(
            kind_of("mozaic:git/changed", "{}", true),
            ActivityKind::Fact
        );
        assert_eq!(
            kind_of("mozaic:git/status", "{}", false),
            ActivityKind::Request
        );
        let answered = |tag| format!(r#"{{"_tag":"{tag}","value":null}}"#);
        let reply = |tag| kind_of("mozaic:git/status#reply", &answered(tag), false);
        assert_eq!(reply("ok"), ActivityKind::Reply);
        assert_eq!(reply("err"), ActivityKind::Refused);
        assert_eq!(reply("failed"), ActivityKind::Failed);
    }

    #[test]
    fn the_first_look_shows_only_the_latest_lines() {
        let lines = ["a", "b", "c"].map(ToOwned::to_owned).to_vec();
        assert_eq!(last_lines(lines.clone(), 2), ["b", "c"]);
        assert_eq!(last_lines(lines, 10).len(), 3);
    }
}
