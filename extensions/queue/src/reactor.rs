use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event};

use crate::mozaic_queue::{
    Add, AddReply, Changes, Item, ItemAdded, ItemChanged, ItemDropped, ItemMoved, ItemShown,
    ListItems, Move, MoveCard, MoveCardReply, MoveReply, Newcomer, Origin, PACKAGE, Reactor, Show,
    ShowReply, Stage, Update, UpdateReply,
};
use crate::page;

const STREAM: &str = PACKAGE;
const SLUG_LENGTH: usize = 48;
const NO_TITLE: &str = "an item needs a title";
const NO_ITEMS: &str = "there is nothing to add";
const NOTHING_TO_CHANGE: &str = "there is nothing to change";

#[derive(Default)]
pub struct Writer;

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for letter in title.trim().chars().flat_map(char::to_lowercase) {
        if letter.is_alphanumeric() {
            slug.push(letter);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let short: String = slug.chars().take(SLUG_LENGTH).collect();
    short.trim_end_matches('-').to_owned()
}

fn free_id(title: &str, taken: &[String]) -> String {
    let base = slug(title);
    let mut id = base.clone();
    let mut count = 1;
    while taken.contains(&id) {
        count += 1;
        id = format!("{base}-{count}");
    }
    id
}

fn blank(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

fn item_for(newcomer: Newcomer, id: String) -> Item {
    Item {
        id,
        title: newcomer.title.trim().to_owned(),
        summary: blank(newcomer.summary),
        said: blank(newcomer.said),
        asked: blank(newcomer.asked),
        project: blank(newcomer.project),
        stage: newcomer.stage.unwrap_or(Stage::Idea),
        size: newcomer.size,
        restarts: newcomer.restarts,
        numbers: blank(newcomer.numbers),
        brief: blank(newcomer.brief),
        sketch: blank(newcomer.sketch),
        origin: newcomer.origin.unwrap_or(Origin::Asked),
        note: blank(newcomer.note),
        question: blank(newcomer.question),
        touches: newcomer.touches,
    }
}

fn items_for(newcomers: Vec<Newcomer>, mut taken: Vec<String>) -> Result<Vec<Item>, String> {
    if newcomers.is_empty() {
        return Err(NO_ITEMS.to_owned());
    }
    newcomers
        .into_iter()
        .map(|newcomer| {
            if slug(&newcomer.title).is_empty() {
                return Err(NO_TITLE.to_owned());
            }
            let id = free_id(&newcomer.title, &taken);
            taken.push(id.clone());
            Ok(item_for(newcomer, id))
        })
        .collect()
}

fn ids_on_the_queue() -> Result<Vec<String>, String> {
    let items = mozaic_reactor::query(STREAM, &ListItems { stage: None })?;
    Ok(items.into_iter().map(|item| item.id).collect())
}

fn on_the_queue(id: &str) -> Result<(), String> {
    if ids_on_the_queue()?.iter().any(|each| each == id) {
        Ok(())
    } else {
        Err(format!("no item {id}"))
    }
}

fn relocation(id: String, stage: Stage, place: Option<u32>, caused_by: &str) -> Result<(), String> {
    on_the_queue(&id)?;
    if stage == Stage::Dropped {
        mozaic_reactor::emit(STREAM, &ItemDropped { id }, Some(caused_by))
    } else {
        mozaic_reactor::emit(STREAM, &ItemMoved { id, stage, place }, Some(caused_by))
    }
}

fn changes_of(update: &Update) -> Changes {
    Changes {
        said: update.said.clone(),
        summary: update.summary.clone(),
        size: update.size,
        restarts: update.restarts,
        numbers: update.numbers.clone(),
        brief: update.brief.clone(),
        sketch: update.sketch.clone(),
        note: update.note.clone(),
        question: update.question.clone(),
    }
}

fn is_empty(changes: &Changes) -> bool {
    changes.said.is_none()
        && changes.summary.is_none()
        && changes.size.is_none()
        && changes.restarts.is_none()
        && changes.numbers.is_none()
        && changes.brief.is_none()
        && changes.sketch.is_none()
        && changes.note.is_none()
        && changes.question.is_none()
}

fn updated(update: Update, caused_by: &str) -> Result<(), String> {
    let changes = changes_of(&update);
    if is_empty(&changes) && update.stage.is_none() {
        return Err(NOTHING_TO_CHANGE.to_owned());
    }
    on_the_queue(&update.id)?;
    if !is_empty(&changes) {
        let id = update.id.clone();
        mozaic_reactor::emit(STREAM, &ItemChanged { id, changes }, Some(caused_by))?;
    }
    match update.stage {
        Some(stage) => relocation(update.id, stage, None, caused_by),
        None => Ok(()),
    }
}

fn card_dropped(payload: MoveCard, caused_by: &str) -> Result<(), String> {
    let items = mozaic_reactor::query(STREAM, &ListItems { stage: None })?;
    let (stage, place) = page::dropped(
        &items,
        &payload.card,
        &payload.column,
        payload.before.as_deref(),
    )?;
    relocation(payload.card, stage, place, caused_by)
}

impl Restarted for Writer {}

impl Reactor for Writer {
    fn add(&mut self, event: Event<Add>) -> Result<Answer<AddReply>, String> {
        let added = ids_on_the_queue()
            .and_then(|taken| items_for(event.payload.items, taken))
            .and_then(|items| {
                items.into_iter().try_fold(Vec::new(), |mut ids, item| {
                    ids.push(item.id.clone());
                    mozaic_reactor::emit(STREAM, &ItemAdded { item }, Some(&event.id))?;
                    Ok(ids)
                })
            });
        Ok(Answer::Now(match added {
            Ok(value) => AddReply::Ok { value },
            Err(value) => AddReply::Err { value },
        }))
    }

    fn update(&mut self, event: Event<Update>) -> Result<Answer<UpdateReply>, String> {
        Ok(Answer::Now(match updated(event.payload, &event.id) {
            Ok(()) => UpdateReply::Ok { value: () },
            Err(value) => UpdateReply::Err { value },
        }))
    }

    fn show(&mut self, event: Event<Show>) -> Result<Answer<ShowReply>, String> {
        let shown = ItemShown {
            id: event.payload.id,
        };
        Ok(Answer::Now(
            match mozaic_reactor::emit(STREAM, &shown, Some(&event.id)) {
                Ok(()) => ShowReply::Ok { value: () },
                Err(value) => ShowReply::Err { value },
            },
        ))
    }

    fn move_card(&mut self, event: Event<MoveCard>) -> Result<Answer<MoveCardReply>, String> {
        Ok(Answer::Now(match card_dropped(event.payload, &event.id) {
            Ok(()) => MoveCardReply::Ok { value: () },
            Err(value) => MoveCardReply::Err { value },
        }))
    }

    fn r#move(&mut self, event: Event<Move>) -> Result<Answer<MoveReply>, String> {
        let Move { id, stage, place } = event.payload;
        Ok(Answer::Now(match relocation(id, stage, place, &event.id) {
            Ok(()) => MoveReply::Ok { value: () },
            Err(value) => MoveReply::Err { value },
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn newcomer(title: &str) -> Newcomer {
        Newcomer {
            title: title.to_owned(),
            summary: None,
            said: Some("  ".to_owned()),
            asked: None,
            project: None,
            stage: None,
            size: None,
            restarts: None,
            numbers: None,
            brief: None,
            sketch: None,
            origin: None,
            note: None,
            question: None,
            touches: Vec::new(),
        }
    }

    #[test]
    fn a_title_becomes_a_short_lowercase_id() {
        assert_eq!(
            slug("  Link click: Mozaic, browser, or ask! "),
            "link-click-mozaic-browser-or-ask"
        );
        assert_eq!(slug("???"), "");
        assert!(slug(&"word ".repeat(30)).len() <= 48);
    }

    #[test]
    fn a_title_taken_gets_a_number() {
        let taken = vec!["fix".to_owned(), "fix-2".to_owned()];
        assert_eq!(free_id("Fix", &taken), "fix-3");
        assert_eq!(free_id("Other", &taken), "other");
    }

    #[test]
    fn a_list_of_newcomers_becomes_items_with_their_own_ids_and_defaults() {
        let items = items_for(vec![newcomer("Same"), newcomer("Same")], Vec::new()).unwrap();
        assert_eq!(items[0].id, "same");
        assert_eq!(items[1].id, "same-2");
        assert_eq!(items[0].stage, Stage::Idea);
        assert_eq!(items[0].origin, Origin::Asked);
        assert_eq!(items[0].said, None);
    }

    #[test]
    fn a_newcomer_keeps_its_summary_trimmed_and_a_blank_one_is_none() {
        let mut described = newcomer("Described");
        described.summary = Some("  Shows what each item is. ".to_owned());
        let mut blank = newcomer("Blank");
        blank.summary = Some(" ".to_owned());
        let items = items_for(vec![described, blank], Vec::new()).unwrap();
        assert_eq!(
            items[0].summary.as_deref(),
            Some("Shows what each item is.")
        );
        assert_eq!(items[1].summary, None);
    }

    #[test]
    fn an_update_of_only_her_words_or_the_summary_is_a_change() {
        let update = |said: Option<&str>, summary: Option<&str>| Update {
            id: "a".to_owned(),
            stage: None,
            size: None,
            restarts: None,
            numbers: None,
            brief: None,
            sketch: None,
            note: None,
            question: None,
            said: said.map(str::to_owned),
            summary: summary.map(str::to_owned),
        };
        let words = changes_of(&update(Some("Make it so"), None));
        assert!(!is_empty(&words));
        assert_eq!(words.said.as_deref(), Some("Make it so"));
        let summary = changes_of(&update(None, Some("What it is.")));
        assert!(!is_empty(&summary));
        assert_eq!(summary.summary.as_deref(), Some("What it is."));
        assert!(is_empty(&changes_of(&update(None, None))));
    }

    #[test]
    fn nothing_to_add_or_no_title_is_refused() {
        assert!(items_for(Vec::new(), Vec::new()).is_err());
        assert!(items_for(vec![newcomer("  ")], Vec::new()).is_err());
    }
}
