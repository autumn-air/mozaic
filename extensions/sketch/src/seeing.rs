use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use mozaic_wit_json::WitResult;

use crate::mozaic_sketch::{
    PACKAGE, PanelTaken, PanelWanted, PicturesTaken, PicturesWanted, See, SeePanel, SketchPictures,
};

const WITHIN_MS: u32 = 15_000;
pub const WITHIN: Duration = Duration::from_millis(WITHIN_MS as u64 + 2_000);
const NONE_TAKEN: &str = "the window couldn't take pictures of it, and didn't say why";
const NOT_SENT: &str = "the window sent no pictures within 15 seconds; check that Mozaic's window is open, then ask again";

#[derive(Clone, Default)]
pub struct Seeing(Rc<RefCell<HashMap<String, Vec<String>>>>);

fn answer_of(pictures: &SketchPictures, why: Option<String>) -> WitResult<SketchPictures, String> {
    if pictures.canvas.is_none() && pictures.narrow.is_none() {
        WitResult::Err {
            value: why.unwrap_or_else(|| NONE_TAKEN.to_owned()),
        }
    } else {
        WitResult::Ok {
            value: pictures.clone(),
        }
    }
}

fn answered(id: &str, answer: &WitResult<SketchPictures, String>) {
    if let Err(reason) = mozaic_reactor::reply::<See>(id, answer) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

fn taken_fact(path: &str, pictures: SketchPictures) -> Result<(), String> {
    mozaic_reactor::emit(
        PACKAGE,
        &PicturesTaken {
            path: path.to_owned(),
            pictures,
        },
        None,
    )
}

impl Seeing {
    pub fn asked(&self, id: &str, path: &str) -> Result<(), String> {
        let first = {
            let mut waiting = self.0.borrow_mut();
            let ids = waiting.entry(path.to_owned()).or_default();
            ids.push(id.to_owned());
            ids.len() == 1
        };
        if first {
            mozaic_reactor::emit(
                PACKAGE,
                &PicturesWanted {
                    path: path.to_owned(),
                },
                Some(id),
            )?;
        }
        let seeing = self.clone();
        let (id, path) = (id.to_owned(), path.to_owned());
        mozaic_reactor::spawn(async move {
            mozaic_reactor::sleep(WITHIN_MS).await;
            seeing.gave_up(&id, &path);
        });
        Ok(())
    }

    pub fn taken(
        &self,
        path: &str,
        pictures: SketchPictures,
        why: Option<String>,
    ) -> Result<(), String> {
        let answer = answer_of(&pictures, why);
        taken_fact(path, pictures)?;
        let waiting = self.0.borrow_mut().remove(path).unwrap_or_default();
        for id in waiting {
            answered(&id, &answer);
        }
        Ok(())
    }

    fn gave_up(&self, id: &str, path: &str) {
        let (found, emptied) = {
            let mut waiting = self.0.borrow_mut();
            let Some(ids) = waiting.get_mut(path) else {
                return;
            };
            let before = ids.len();
            ids.retain(|waiter| waiter != id);
            let found = ids.len() < before;
            let emptied = ids.is_empty();
            if emptied {
                waiting.remove(path);
            }
            (found, emptied)
        };
        if !found {
            return;
        }
        if emptied
            && let Err(reason) = taken_fact(
                path,
                SketchPictures {
                    canvas: None,
                    narrow: None,
                },
            )
        {
            eprintln!("couldn't let go of the pictures wanted of {path}: {reason}");
        }
        answered(
            id,
            &WitResult::Err {
                value: NOT_SENT.to_owned(),
            },
        );
    }
}

const PANEL_NOT_TAKEN: &str =
    "the window couldn't take a picture of that panel, and didn't say why";
const PANEL_NOT_SENT: &str = "the window sent no picture within 15 seconds; check that Mozaic's window is open, then ask again";

type Wish = (String, Option<u32>);

#[derive(Clone, Default)]
pub struct SeeingPanels(Rc<RefCell<HashMap<Wish, Vec<String>>>>);

fn panel_answered(id: &str, answer: &WitResult<String, String>) {
    if let Err(reason) = mozaic_reactor::reply::<SeePanel>(id, answer) {
        eprintln!("couldn't answer {id}: {reason}");
    }
}

fn panel_taken_fact(wish: &Wish, picture: Option<String>) -> Result<(), String> {
    mozaic_reactor::emit(
        PACKAGE,
        &PanelTaken {
            panel: wish.0.clone(),
            width: wish.1,
            picture,
        },
        None,
    )
}

impl SeeingPanels {
    pub fn asked(&self, id: &str, panel: &str, width: Option<u32>) -> Result<(), String> {
        let wish = (panel.to_owned(), width);
        let first = {
            let mut waiting = self.0.borrow_mut();
            let ids = waiting.entry(wish.clone()).or_default();
            ids.push(id.to_owned());
            ids.len() == 1
        };
        if first {
            mozaic_reactor::emit(
                PACKAGE,
                &PanelWanted {
                    panel: wish.0.clone(),
                    width,
                },
                Some(id),
            )?;
        }
        let seeing = self.clone();
        let id = id.to_owned();
        mozaic_reactor::spawn(async move {
            mozaic_reactor::sleep(WITHIN_MS).await;
            seeing.gave_up(&id, &wish);
        });
        Ok(())
    }

    pub fn taken(
        &self,
        panel: &str,
        width: Option<u32>,
        picture: Option<String>,
        why: Option<String>,
    ) -> Result<(), String> {
        let wish = (panel.to_owned(), width);
        let answer = match &picture {
            Some(value) => WitResult::Ok {
                value: value.clone(),
            },
            None => WitResult::Err {
                value: why.unwrap_or_else(|| PANEL_NOT_TAKEN.to_owned()),
            },
        };
        panel_taken_fact(&wish, picture)?;
        let waiting = self.0.borrow_mut().remove(&wish).unwrap_or_default();
        for id in waiting {
            panel_answered(&id, &answer);
        }
        Ok(())
    }

    fn gave_up(&self, id: &str, wish: &Wish) {
        let (found, emptied) = {
            let mut waiting = self.0.borrow_mut();
            let Some(ids) = waiting.get_mut(wish) else {
                return;
            };
            let before = ids.len();
            ids.retain(|waiter| waiter != id);
            let found = ids.len() < before;
            let emptied = ids.is_empty();
            if emptied {
                waiting.remove(wish);
            }
            (found, emptied)
        };
        if !found {
            return;
        }
        if emptied && let Err(reason) = panel_taken_fact(wish, None) {
            eprintln!(
                "couldn't let go of the picture wanted of {}: {reason}",
                wish.0
            );
        }
        panel_answered(
            id,
            &WitResult::Err {
                value: PANEL_NOT_SENT.to_owned(),
            },
        );
    }
}
