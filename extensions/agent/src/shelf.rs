use mozaic_catalog::{NoteSavedScripts, SavedInput, SavedScript};

use crate::mozaic_agent::{ApprovedScript, PACKAGE, SavedScripts};

fn noted(approved: ApprovedScript) -> SavedScript {
    let script = approved.script;
    SavedScript {
        name: script.name,
        description: script.description,
        language: script.language,
        extension: script.extension,
        script: script.script,
        uses: script.uses,
        changes: script.changes,
        inputs: script
            .inputs
            .into_iter()
            .map(|input| SavedInput {
                name: input.name,
                about: input.about,
            })
            .collect(),
        by: approved.by,
    }
}

pub fn show() {
    mozaic_reactor::spawn(async {
        let Ok(saved) = mozaic_reactor::query(PACKAGE, &SavedScripts {}) else {
            return;
        };
        let scripts = saved.into_iter().map(noted).collect();
        let note = NoteSavedScripts { scripts };
        if let Err(reason) = mozaic_reactor::request(mozaic_catalog::PACKAGE, &note).await {
            eprintln!("agent: couldn't show the saved scripts in Extensions: {reason}");
        }
    });
}
