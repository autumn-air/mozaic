use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_queue::{
    Changes, Fold, Item, ItemAdded, ItemChanged, ItemDropped, ItemMoved, ItemShown, ListItemsReply,
    NextReply, SectionReply, Size, Stage, Upcasters, WaitingReply,
};
use crate::page;

const STAGES: [Stage; 9] = [
    Stage::Idea,
    Stage::Sketch,
    Stage::Waiting,
    Stage::Next,
    Stage::Building,
    Stage::Checking,
    Stage::Merged,
    Stage::OnHold,
    Stage::Dropped,
];

fn column(stage: &Stage) -> usize {
    STAGES
        .iter()
        .position(|each| each == stage)
        .unwrap_or(STAGES.len())
}

fn rank(size: &Size) -> u8 {
    match size {
        Size::S => 1,
        Size::M => 2,
        Size::L => 3,
    }
}

fn fits(item: &Item, size: &Size, avoid: &[String]) -> bool {
    let small_enough = item
        .size
        .as_ref()
        .is_none_or(|needed| rank(needed) <= rank(size));
    small_enough && !item.touches.iter().any(|touched| avoid.contains(touched))
}

fn text(old: Option<String>, change: Option<String>) -> Option<String> {
    match change {
        Some(change) if change.is_empty() => None,
        Some(change) => Some(change),
        None => old,
    }
}

fn change(item: &mut Item, changes: Changes) {
    let Changes {
        size,
        restarts,
        numbers,
        brief,
        sketch,
        note,
        question,
    } = changes;
    item.size = size.or_else(|| item.size.take());
    item.restarts = restarts.or_else(|| item.restarts.take());
    item.numbers = text(item.numbers.take(), numbers);
    item.brief = text(item.brief.take(), brief);
    item.sketch = text(item.sketch.take(), sketch);
    item.note = text(item.note.take(), note);
    item.question = text(item.question.take(), question);
}

#[derive(Default, Serialize, Deserialize)]
pub struct Queue {
    items: Vec<Item>,
    #[serde(default)]
    shown: Option<String>,
}

impl Queue {
    fn position(&self, id: &str) -> Result<usize, String> {
        self.items
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(|| format!("no item {id}"))
    }

    fn put(&mut self, mut item: Item, stage: Stage, place: Option<u32>) {
        item.stage = stage;
        let mut before = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, each)| each.stage == item.stage);
        let at = match place {
            Some(place) => before.nth(place as usize),
            None => None,
        };
        let index = match at {
            Some((index, _)) => index,
            None => self
                .items
                .iter()
                .rposition(|each| each.stage == item.stage)
                .map_or_else(
                    || {
                        self.items
                            .iter()
                            .position(|each| column(&each.stage) > column(&item.stage))
                            .unwrap_or(self.items.len())
                    },
                    |last| last + 1,
                ),
        };
        self.items.insert(index, item);
    }

    fn relocate(&mut self, id: &str, stage: Stage, place: Option<u32>) -> Result<(), String> {
        let index = self.position(id)?;
        let item = self.items.remove(index);
        self.put(item, stage, place);
        Ok(())
    }

    fn ordered(&self, stage: Option<&Stage>) -> Vec<Item> {
        self.items
            .iter()
            .filter(|item| stage.is_none_or(|stage| &item.stage == stage))
            .cloned()
            .collect()
    }
}

impl Fold for Queue {
    fn item_added(&mut self, event: Event<ItemAdded>) -> Result<(), String> {
        let item = event.payload.item;
        if self.items.iter().any(|each| each.id == item.id) {
            return Err(format!("item {} is already on the queue", item.id));
        }
        let stage = item.stage;
        self.put(item, stage, None);
        Ok(())
    }

    fn item_changed(&mut self, event: Event<ItemChanged>) -> Result<(), String> {
        let ItemChanged { id, changes } = event.payload;
        let index = self.position(&id)?;
        change(&mut self.items[index], changes);
        Ok(())
    }

    fn item_moved(&mut self, event: Event<ItemMoved>) -> Result<(), String> {
        let ItemMoved { id, stage, place } = event.payload;
        self.relocate(&id, stage, place)
    }

    fn item_dropped(&mut self, event: Event<ItemDropped>) -> Result<(), String> {
        self.relocate(&event.payload.id, Stage::Dropped, None)
    }

    fn item_shown(&mut self, event: Event<ItemShown>) -> Result<(), String> {
        self.shown = event.payload.id;
        Ok(())
    }

    fn section(&self) -> SectionReply {
        page::section(&self.items, self.shown.as_deref())
    }

    fn waiting(&self) -> WaitingReply {
        page::waiting_on_you(&self.items)
    }

    fn list_items(&self, stage: Option<Stage>) -> ListItemsReply {
        self.ordered(stage.as_ref())
    }

    fn next(&self, size: Size, avoid: Vec<String>) -> NextReply {
        self.items
            .iter()
            .filter(|item| item.stage == Stage::Next)
            .find(|item| fits(item, &size, &avoid))
            .cloned()
    }
}

impl Upcasters for Queue {}

#[cfg(test)]
mod tests {
    use mozaic_fold::testing::Folded;
    use serde_json::{Value, json};

    use super::*;

    fn folded() -> Folded<Queue> {
        mozaic_fold::folded!(Queue, crate::mozaic_queue)
    }

    fn item(id: &str, stage: &str) -> Value {
        json!({"id": id, "title": id, "stage": stage, "origin": "asked", "touches": []})
    }

    fn add(folded: &mut Folded<Queue>, id: &str, stage: &str) {
        folded.fold("item-added", json!({"item": item(id, stage)}));
    }

    fn ids(folded: &Folded<Queue>, stage: &str) -> Vec<String> {
        folded
            .ask("list-items", json!({"stage": stage}))
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn items_join_the_end_of_their_column_and_list_column_by_column() {
        let mut folded = folded();
        for (id, stage) in [("a", "next"), ("b", "idea"), ("c", "next"), ("d", "merged")] {
            add(&mut folded, id, stage);
        }
        assert_eq!(ids(&folded, "next"), ["a", "c"]);
        let all = folded.ask("list-items", json!({}));
        let order: Vec<&str> = all
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect();
        assert_eq!(order, ["b", "a", "c", "d"]);
    }

    #[test]
    fn a_move_sets_the_place_in_a_column_and_across_columns() {
        let mut folded = folded();
        for id in ["a", "b", "c"] {
            add(&mut folded, id, "next");
        }
        add(&mut folded, "x", "idea");
        folded.fold(
            "item-moved",
            json!({"id": "c", "stage": "next", "place": 0}),
        );
        assert_eq!(ids(&folded, "next"), ["c", "a", "b"]);
        folded.fold(
            "item-moved",
            json!({"id": "x", "stage": "next", "place": 1}),
        );
        assert_eq!(ids(&folded, "next"), ["c", "x", "a", "b"]);
        assert!(ids(&folded, "idea").is_empty());
        folded.fold("item-moved", json!({"id": "c", "stage": "building"}));
        folded.fold("item-moved", json!({"id": "a", "stage": "building"}));
        assert_eq!(ids(&folded, "building"), ["c", "a"]);
        folded.fold(
            "item-moved",
            json!({"id": "x", "stage": "next", "place": 9}),
        );
        assert_eq!(ids(&folded, "next"), ["b", "x"]);
    }

    #[test]
    fn a_dropped_item_stays_in_the_dropped_column() {
        let mut folded = folded();
        add(&mut folded, "a", "next");
        add(&mut folded, "b", "next");
        folded.fold("item-dropped", json!({"id": "a"}));
        assert_eq!(ids(&folded, "next"), ["b"]);
        assert_eq!(ids(&folded, "dropped"), ["a"]);
    }

    #[test]
    fn a_change_sets_parts_and_an_empty_text_clears_one() {
        let mut folded = folded();
        add(&mut folded, "a", "idea");
        folded.fold(
            "item-changed",
            json!({"id": "a", "changes": {"size": "m", "numbers": "D458", "note": "first", "question": "Still wanted?"}}),
        );
        folded.fold(
            "item-changed",
            json!({"id": "a", "changes": {"note": "second", "question": ""}}),
        );
        let item = &folded.ask("list-items", json!({"stage": "idea"}))[0];
        assert_eq!(item["size"], "m");
        assert_eq!(item["numbers"], "D458");
        assert_eq!(item["note"], "second");
        assert!(item["question"].is_null());
    }

    #[test]
    fn next_answers_the_first_item_that_fits_the_lane() {
        let mut folded = folded();
        for (id, size, touches) in [
            ("big", "l", vec!["agent"]),
            ("window", "m", vec!["app"]),
            ("agents", "s", vec!["agent"]),
            ("free", "", vec![]),
        ] {
            let mut item = item(id, "next");
            if !size.is_empty() {
                item["size"] = json!(size);
            }
            item["touches"] = json!(touches);
            folded.fold("item-added", json!({"item": item}));
        }
        let first = |size: &str, avoid: Vec<&str>| {
            folded.ask("next", json!({"size": size, "avoid": avoid}))["id"]
                .as_str()
                .map(str::to_owned)
        };
        assert_eq!(first("l", vec![]).as_deref(), Some("big"));
        assert_eq!(first("m", vec![]).as_deref(), Some("window"));
        assert_eq!(first("m", vec!["app"]).as_deref(), Some("agents"));
        assert_eq!(first("s", vec!["agent"]).as_deref(), Some("free"));
        assert_eq!(first("s", vec!["agent", "app"]).as_deref(), Some("free"));
    }

    #[test]
    fn next_answers_nothing_when_nothing_fits() {
        let mut folded = folded();
        let mut big = item("big", "next");
        big["size"] = json!("l");
        folded.fold("item-added", json!({"item": big}));
        add(&mut folded, "idea", "idea");
        assert!(
            folded
                .ask("next", json!({"size": "s", "avoid": []}))
                .is_null()
        );
    }

    #[test]
    fn an_item_added_twice_or_changed_that_is_not_there_is_refused() {
        let mut folded = folded();
        add(&mut folded, "a", "idea");
        assert!(
            folded
                .try_fold("item-added", json!({"item": item("a", "idea")}))
                .is_err()
        );
        assert!(
            folded
                .try_fold("item-moved", json!({"id": "z", "stage": "next"}))
                .is_err()
        );
        assert!(
            folded
                .try_fold("item-changed", json!({"id": "z", "changes": {}}))
                .is_err()
        );
    }
}
