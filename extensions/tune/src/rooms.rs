use serde::{Deserialize, Serialize};

use crate::checks::DAY_MS;
use crate::counting::KEPT_LAST;
use crate::mozaic_tune::{Counter, CounterKind};
use mozaic_wit_json::U64;

pub const KEPT_ROOMS: usize = 24;
pub const KEPT_ROOM_DAYS: usize = 30;
pub const KEPT_KINDS_A_DAY: usize = 16;
pub const MIN_KINDS: usize = 3;
pub const MIN_KIND_DAYS: usize = 3;
pub const MIN_SET_DAYS: u32 = 3;
pub const MOST_SHOWN: usize = 5;
pub const WINDOW_DAYS: u64 = 30;

#[derive(Default, Serialize, Deserialize)]
struct Day {
    day: u64,
    kinds: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Room {
    workspace: String,
    days: Vec<Day>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Rooms {
    rooms: Vec<Room>,
}

impl Rooms {
    pub fn opened(&mut self, workspace: &str, kind: &str, ts: u64) {
        let day = ts / DAY_MS;
        let at = match self
            .rooms
            .iter()
            .position(|room| room.workspace == workspace)
        {
            Some(at) => at,
            None => {
                self.rooms.push(Room {
                    workspace: workspace.to_owned(),
                    days: Vec::new(),
                });
                if self.rooms.len() > KEPT_ROOMS {
                    self.rooms.remove(0);
                }
                self.rooms.len() - 1
            }
        };
        let room = &mut self.rooms[at];
        match room.days.iter_mut().find(|each| each.day == day) {
            Some(found) => {
                if !found.kinds.iter().any(|each| each == kind)
                    && found.kinds.len() < KEPT_KINDS_A_DAY
                {
                    found.kinds.push(kind.to_owned());
                }
            }
            None => {
                room.days.push(Day {
                    day,
                    kinds: vec![kind.to_owned()],
                });
                room.days.sort_by_key(|each| each.day);
                let extra = room.days.len().saturating_sub(KEPT_ROOM_DAYS);
                room.days.drain(..extra);
            }
        }
    }

    pub fn shown(&self, clock: u64) -> Vec<Counter> {
        let since = (clock / DAY_MS).saturating_sub(WINDOW_DAYS);
        let mut found: Vec<Counter> = self
            .rooms
            .iter()
            .filter_map(|room| room.set(since))
            .collect();
        found.sort_by_key(|counter| std::cmp::Reverse((counter.days, counter.what.len())));
        found.truncate(MOST_SHOWN);
        found
    }
}

impl Room {
    fn set(&self, since: u64) -> Option<Counter> {
        let days: Vec<&Day> = self.days.iter().filter(|each| each.day > since).collect();
        let mut kinds: Vec<String> = Vec::new();
        for day in &days {
            for kind in &day.kinds {
                if !kinds.contains(kind) {
                    kinds.push(kind.clone());
                }
            }
        }
        kinds.retain(|kind| {
            days.iter().filter(|day| day.kinds.contains(kind)).count() >= MIN_KIND_DAYS
        });
        kinds.sort();
        if kinds.len() < MIN_KINDS {
            return None;
        }
        let mut together: Vec<u64> = days
            .iter()
            .filter(|day| kinds.iter().filter(|kind| day.kinds.contains(kind)).count() >= MIN_KINDS)
            .map(|day| day.day)
            .collect();
        if (together.len() as u32) < MIN_SET_DAYS {
            return None;
        }
        together.sort_unstable_by(|a, b| b.cmp(a));
        Some(Counter {
            id: String::new(),
            kind: CounterKind::PanelSet,
            what: kinds,
            folder: Some(self.workspace.clone()),
            runs: together.len() as u32,
            days: together.len() as u32,
            last: together
                .iter()
                .take(KEPT_LAST)
                .map(|day| U64(day * DAY_MS))
                .collect(),
            names: None,
            place: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [&str; 3] = [
        "mozaic:terminal/terminal",
        "mozaic:git/changes",
        "mozaic:file/file",
    ];

    fn open_all(rooms: &mut Rooms, workspace: &str, days: &[u64], kinds: &[&str]) {
        for day in days {
            for kind in kinds {
                rooms.opened(workspace, kind, day * DAY_MS + 5);
            }
        }
    }

    #[test]
    fn the_same_panels_opened_on_three_days_in_one_workspace_are_a_set() {
        let mut rooms = Rooms::default();
        open_all(&mut rooms, "w1", &[10, 11], &KINDS);
        assert!(rooms.shown(12 * DAY_MS).is_empty());
        open_all(&mut rooms, "w1", &[12], &KINDS);
        let shown = rooms.shown(12 * DAY_MS);
        assert_eq!(shown.len(), 1);
        let set = &shown[0];
        assert_eq!(set.kind, CounterKind::PanelSet);
        assert_eq!(set.folder.as_deref(), Some("w1"));
        assert_eq!(
            set.what,
            [
                "mozaic:file/file",
                "mozaic:git/changes",
                "mozaic:terminal/terminal"
            ]
        );
        assert_eq!((set.runs, set.days), (3, 3));
        assert_eq!(set.last[0].0, 12 * DAY_MS);
    }

    #[test]
    fn fewer_than_three_kinds_or_kinds_on_different_days_are_not_a_set() {
        let mut two = Rooms::default();
        open_all(&mut two, "w1", &[1, 2, 3, 4], &KINDS[..2]);
        assert!(two.shown(4 * DAY_MS).is_empty());
        let mut apart = Rooms::default();
        open_all(&mut apart, "w1", &[1, 2, 3], &KINDS[..1]);
        open_all(&mut apart, "w1", &[4, 5, 6], &KINDS[1..2]);
        open_all(&mut apart, "w1", &[7, 8, 9], &KINDS[2..]);
        assert!(apart.shown(9 * DAY_MS).is_empty());
    }

    #[test]
    fn a_one_off_panel_is_left_out_of_the_set_and_each_workspace_is_its_own() {
        let mut rooms = Rooms::default();
        open_all(&mut rooms, "w1", &[1, 2, 3], &KINDS);
        rooms.opened("w1", "mozaic:web/web", 2 * DAY_MS);
        open_all(&mut rooms, "w2", &[1, 2], &KINDS);
        let shown = rooms.shown(3 * DAY_MS);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].what.len(), 3);
        assert_eq!(shown[0].folder.as_deref(), Some("w1"));
    }

    #[test]
    fn only_the_last_thirty_days_count() {
        let mut rooms = Rooms::default();
        open_all(&mut rooms, "w1", &[1, 2, 3], &KINDS);
        assert_eq!(rooms.shown(10 * DAY_MS).len(), 1);
        assert!(rooms.shown(40 * DAY_MS).is_empty());
    }

    #[test]
    fn what_is_remembered_stays_bounded() {
        let mut rooms = Rooms::default();
        for n in 0..100u64 {
            rooms.opened(&format!("w{n}"), "k", 1);
        }
        assert_eq!(rooms.rooms.len(), KEPT_ROOMS);
        for day in 0..100u64 {
            for kind in 0..40 {
                rooms.opened("w99", &format!("k{kind}"), day * DAY_MS);
            }
        }
        let room = rooms
            .rooms
            .iter()
            .find(|room| room.workspace == "w99")
            .unwrap();
        assert_eq!(room.days.len(), KEPT_ROOM_DAYS);
        assert!(
            room.days
                .iter()
                .all(|day| day.kinds.len() <= KEPT_KINDS_A_DAY)
        );
    }
}
