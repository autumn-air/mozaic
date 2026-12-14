use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use mozaic_file::NotesPath;
use mozaic_reactor::{Restarted, Watch};
use mozaic_wit_json::{Answer, Event, U64, WitResult};

use crate::TEXT;
use crate::mozaic_sticky::{
    CloseNote, CloseNoteReply, ContentRef, Load, LoadReply, Loaded, NewNote, NewNoteReply,
    NoteChanged, NoteColored, NoteOpened, NoteSaved, OpenNotepad, OpenNotepadReply, Path, Reactor,
    Save, SaveReply, SetColor, SetColorReply, Settings,
};
use crate::notes::{first_line, folder, made, modified, note_file, palette, read};

const FILE: &str = mozaic_file::PACKAGE;
const WITHIN: Duration = Duration::from_secs(10);

type Watched = Rc<RefCell<HashMap<String, (String, u64, Watch)>>>;

#[derive(Default)]
pub struct Notes {
    watched: Watched,
    named: HashMap<String, String>,
}

fn home() -> Result<String, String> {
    std::env::var("HOME").map_err(|_| "HOME isn't set".to_owned())
}

fn shown(stream: &str) -> Result<String, String> {
    mozaic_reactor::query(stream, &Path {})?.ok_or_else(|| "this panel has no note open".to_owned())
}

fn kept(bytes: &[u8]) -> Result<ContentRef, String> {
    mozaic_reactor::content::put(TEXT, bytes)
}

fn loaded(path: &str) -> Result<Loaded, String> {
    let at = modified(path)?;
    Ok(Loaded {
        content: kept(&read(path)?)?,
        modified: U64(at),
    })
}

fn new_sticky(at: u64) -> Result<String, String> {
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    let path = note_file(&folder(&settings.folder, &home()?)?, at);
    made(&path)?;
    Ok(path)
}

fn opened(stream: &str, id: &str, path: String) -> Result<String, String> {
    let first_line = first_line(&String::from_utf8_lossy(&read(&path)?));
    let note = NoteOpened {
        path,
        first_line: first_line.clone(),
    };
    mozaic_reactor::emit(stream, &note, Some(id))?;
    Ok(first_line)
}

async fn notepad(stream: &str, id: &str) -> Result<(), String> {
    let path = match mozaic_reactor::request(FILE, &NotesPath {}).await? {
        WitResult::Ok { value } => value,
        WitResult::Err { value } => return Err(value),
    };
    made(&path)?;
    opened(stream, id, path).map(drop)
}

async fn watching(watched: Watched, stream: String, watch: Watch) {
    while watch.changed().await {
        let Some((path, known, _)) = watched.borrow().get(&stream).cloned() else {
            return;
        };
        let Ok(now) = modified(&path) else {
            continue;
        };
        if now == known {
            continue;
        }
        if let Some(entry) = watched.borrow_mut().get_mut(&stream) {
            entry.1 = now;
        }
        if let Err(reason) = mozaic_reactor::live(&stream, &NoteChanged { modified: U64(now) }) {
            eprintln!("couldn't say {path} changed: {reason}");
        }
    }
}

impl Notes {
    fn watch(&self, stream: &str, path: &str, at: u64) {
        let mut watched = self.watched.borrow_mut();
        if let Some(seen) = watched.get_mut(stream) {
            seen.1 = at;
            return;
        }
        let watch = Watch::start(path);
        watched.insert(stream.to_owned(), (path.to_owned(), at, watch));
        mozaic_reactor::spawn(watching(Rc::clone(&self.watched), stream.to_owned(), watch));
    }

    fn save_now(
        &self,
        stream: &str,
        content: &ContentRef,
        base: Option<&str>,
    ) -> Result<(Loaded, String), String> {
        let path = shown(stream)?;
        if let Some(base) = base
            && kept(&read(&path)?)?.hash != base
        {
            return Err(format!("{path} changed on disk since you started writing"));
        }
        let bytes = mozaic_reactor::content::read(content)?;
        std::fs::write(&path, &bytes).map_err(|error| format!("couldn't save {path}: {error}"))?;
        let at = modified(&path)?;
        self.watch(stream, &path, at);
        let saved = Loaded {
            content: content.clone(),
            modified: U64(at),
        };
        Ok((saved, first_line(&String::from_utf8_lossy(&bytes))))
    }
}

impl Restarted for Notes {}

impl Reactor for Notes {
    fn new_note(&mut self, event: Event<NewNote>) -> Result<Answer<NewNoteReply>, String> {
        let Event { id, stream, ts, .. } = event;
        Ok(Answer::Now(
            match new_sticky(ts).and_then(|path| opened(&stream, &id, path)) {
                Ok(first_line) => {
                    self.named.insert(stream, first_line);
                    NewNoteReply::Ok { value: () }
                }
                Err(value) => NewNoteReply::Err { value },
            },
        ))
    }

    fn open_notepad(
        &mut self,
        event: Event<OpenNotepad>,
    ) -> Result<Answer<OpenNotepadReply>, String> {
        let Event { id, stream, .. } = event;
        mozaic_reactor::spawn(async move {
            let reply = match notepad(&stream, &id).await {
                Ok(()) => OpenNotepadReply::Ok { value: () },
                Err(value) => OpenNotepadReply::Err { value },
            };
            if let Err(reason) = mozaic_reactor::reply::<OpenNotepad>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn load(&mut self, event: Event<Load>) -> Result<Answer<LoadReply>, String> {
        let stream = event.stream;
        let result = shown(&stream).and_then(|path| {
            let now = loaded(&path)?;
            self.watch(&stream, &path, now.modified.0);
            Ok(now)
        });
        Ok(Answer::Now(match result {
            Ok(value) => LoadReply::Ok { value },
            Err(value) => LoadReply::Err { value },
        }))
    }

    fn save(&mut self, event: Event<Save>) -> Result<Answer<SaveReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        Ok(Answer::Now(
            match self.save_now(&stream, &payload.content, payload.base.as_deref()) {
                Ok((value, first_line)) => {
                    if self.named.get(&stream) != Some(&first_line) {
                        let saved = NoteSaved {
                            first_line: first_line.clone(),
                        };
                        mozaic_reactor::emit(&stream, &saved, Some(&id))?;
                        self.named.insert(stream, first_line);
                    }
                    SaveReply::Ok { value }
                }
                Err(value) => SaveReply::Err { value },
            },
        ))
    }

    fn set_color(&mut self, event: Event<SetColor>) -> Result<Answer<SetColorReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = palette(&payload.color).and_then(|()| shown(&stream).map(drop)) {
            return Ok(Answer::Now(SetColorReply::Err { value }));
        }
        let colored = NoteColored {
            color: payload.color,
        };
        mozaic_reactor::emit(&stream, &colored, Some(&id))?;
        Ok(Answer::Now(SetColorReply::Ok { value: () }))
    }

    fn close_note(&mut self, event: Event<CloseNote>) -> Result<Answer<CloseNoteReply>, String> {
        self.named.remove(&event.stream);
        let closed = self.watched.borrow_mut().remove(&event.stream);
        if let Some((_, _, watch)) = closed {
            watch.stop();
        }
        Ok(Answer::Now(CloseNoteReply::Ok { value: () }))
    }
}
