use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::me_snippet_jar::{Fold, SnippetSaved, SnippetsReply, Upcasters};

const KEPT: usize = 50;

#[derive(Default, Serialize, Deserialize)]
pub struct Jar {
    snippets: Vec<String>,
}

impl Fold for Jar {
    fn snippet_saved(&mut self, event: Event<SnippetSaved>) -> Result<(), String> {
        let text = event.payload.text;
        self.snippets.retain(|kept| *kept != text);
        self.snippets.insert(0, text);
        self.snippets.truncate(KEPT);
        Ok(())
    }

    fn snippets(&self) -> SnippetsReply {
        self.snippets.clone()
    }
}

impl Upcasters for Jar {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn snippets_come_newest_first_and_saving_one_again_moves_it_up() {
        let mut folded = mozaic_fold::folded!(Jar, crate::me_snippet_jar);
        for text in ["npm test", "git status", "npm test"] {
            folded.fold("snippet-saved", json!({ "text": text }));
        }
        assert_eq!(
            folded.ask("snippets", json!({})),
            json!(["npm test", "git status"])
        );
    }
}
