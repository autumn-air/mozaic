use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ulid::Ulid;

pub(crate) struct Stamper {
    last_ts: u64,
    last_id: Option<Ulid>,
}

impl Stamper {
    pub fn new(last_ts: u64, last_id: Option<Ulid>) -> Self {
        Stamper { last_ts, last_id }
    }

    pub fn stamp(&mut self, now_ms: u64) -> (u64, Ulid) {
        let ts = now_ms.max(self.last_ts);
        let id = match self.last_id {
            Some(last) if last.timestamp_ms() >= ts => last.increment().unwrap_or_else(|next| next),
            _ => Ulid::from_datetime(UNIX_EPOCH + Duration::from_millis(ts)),
        };
        self.last_ts = ts;
        self.last_id = Some(id);
        (ts, id)
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_never_goes_backwards() {
        let mut stamper = Stamper::new(0, None);
        let (first, _) = stamper.stamp(2_000);
        let (second, _) = stamper.stamp(1_000);
        assert_eq!((first, second), (2_000, 2_000));
    }

    #[test]
    fn ids_increase_within_one_millisecond() {
        let mut stamper = Stamper::new(0, None);
        let ids: Vec<Ulid> = (0..1_000).map(|_| stamper.stamp(5_000).1).collect();
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(ids.iter().all(|id| id.timestamp_ms() == 5_000));
    }

    #[test]
    fn ids_keep_increasing_after_a_restart_in_the_same_millisecond() {
        let mut before = Stamper::new(0, None);
        let (ts, last) = before.stamp(7_000);
        let mut after = Stamper::new(ts, Some(last));
        assert!(after.stamp(7_000).1 > last);
    }

    #[test]
    fn a_stepped_back_clock_still_gives_increasing_ids() {
        let mut stamper = Stamper::new(0, None);
        let (_, first) = stamper.stamp(9_000);
        let (ts, second) = stamper.stamp(8_000);
        assert_eq!(ts, 9_000);
        assert!(second > first);
    }
}
