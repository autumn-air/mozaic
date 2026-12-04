use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event};

use crate::me_jot::{Jot, JotReply, Noted, PACKAGE, Reactor};

const STREAM: &str = PACKAGE;

#[derive(Default)]
pub struct Writer;

fn note(text: &str) -> Result<String, String> {
    let note = text.trim();
    if note.is_empty() {
        return Err("a note needs some text".to_owned());
    }
    Ok(note.to_owned())
}

impl Restarted for Writer {}

impl Reactor for Writer {
    fn jot(&mut self, event: Event<Jot>) -> Result<Answer<JotReply>, String> {
        let text = match note(&event.payload.text) {
            Ok(text) => text,
            Err(value) => return Ok(Answer::Now(JotReply::Err { value })),
        };
        mozaic_reactor::emit(STREAM, &Noted { text }, Some(&event.id))?;
        Ok(Answer::Now(JotReply::Ok { value: () }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_trimmed_and_an_empty_one_refused() {
        assert_eq!(
            note("  Pinned node to 24\n"),
            Ok("Pinned node to 24".to_owned())
        );
        assert!(note("   ").is_err());
    }
}
