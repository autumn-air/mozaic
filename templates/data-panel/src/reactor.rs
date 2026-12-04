use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event};

use crate::me_word_count::{CountFile, CountFileReply, Counted, Reactor};

#[derive(Default)]
pub struct Counter;

fn counted(path: String, text: &str) -> Counted {
    let size = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    Counted {
        lines: size(text.lines().count()),
        words: size(text.split_whitespace().count()),
        characters: size(text.chars().count()),
        path,
    }
}

impl Restarted for Counter {}

impl Reactor for Counter {
    fn count_file(&mut self, event: Event<CountFile>) -> Result<Answer<CountFileReply>, String> {
        let path = event.payload.path;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                let value = format!("couldn't read {path}: {error}");
                return Ok(Answer::Now(CountFileReply::Err { value }));
            }
        };
        mozaic_reactor::emit(&event.stream, &counted(path, &text), Some(&event.id))?;
        Ok(Answer::Now(CountFileReply::Ok { value: () }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_counts_its_lines_words_and_characters() {
        let counts = counted("notes.md".to_owned(), "two words\nand three more\n");
        assert_eq!((counts.lines, counts.words, counts.characters), (2, 5, 25));
    }
}
