use crate::about;
use crate::mozaic_catalog::{
    CheckoutNoted, DropProgress, DropProgressReply, ExtensionsLoaded, Image, ImageReply,
    NoteCheckout, NoteCheckoutReply, NotePreview, NotePreviewReply, NoteProgress,
    NoteProgressReply, PACKAGE, PreviewNoted, ProgressDropped, ProgressNoted, Reactor, ReadWit,
    ReadWitReply, Show, ShowReply, Shown, Template, TemplatesFound, WitDocs, WitDocsReply, WitText,
};
use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event};

const WIT: &str = "wit";
const TEMPLATES: &str = "templates";
const PICTURE: &str = "picture";

#[derive(Default)]
pub struct Pages;

fn wit_text(folder: &str) -> Result<WitText, String> {
    let wit = std::path::Path::new(folder).join(WIT);
    let listed = std::fs::read_dir(&wit)
        .map_err(|error| format!("couldn't read {}: {error}", wit.display()))?;
    let mut files: Vec<std::path::PathBuf> = listed
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == WIT))
        .collect();
    files.sort();
    let texts = files
        .iter()
        .map(|path| {
            std::fs::read_to_string(path)
                .map_err(|error| format!("couldn't read {}: {error}", path.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let content = mozaic_reactor::content::put(WIT, texts.join("\n").as_bytes())?;
    Ok(WitText { content })
}

fn about_of(pkg: &str, folder: &str) -> Option<crate::mozaic_catalog::AboutRead> {
    let file = std::path::Path::new(folder).join(about::FILE);
    let markdown = std::fs::read_to_string(file).ok()?;
    Some(about::read(pkg, folder, &markdown))
}

fn picture(path: &str) -> Result<mozaic_common::ContentRef, String> {
    if !about::shown(path) {
        return Err(format!("{path} isn't a screenshot"));
    }
    let bytes = std::fs::read(path).map_err(|error| format!("couldn't read {path}: {error}"))?;
    mozaic_reactor::content::put(PICTURE, &bytes)
}

fn templates(sdk: &str) -> Result<Vec<Template>, String> {
    let folder = std::path::Path::new(sdk).join(TEMPLATES);
    let listed = std::fs::read_dir(&folder)
        .map_err(|error| format!("couldn't read {}: {error}", folder.display()))?;
    let mut names: Vec<String> = listed
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().join("mozaic.toml").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names.into_iter().map(|name| Template { name }).collect())
}

impl Reactor for Pages {
    fn extensions_loaded(&mut self, event: Event<ExtensionsLoaded>) -> Result<(), String> {
        for extension in &event.payload.extensions {
            if let Some(read) = about_of(&extension.pkg, &extension.folder) {
                mozaic_reactor::emit(&event.stream, &read, Some(&event.id))?;
            }
        }
        Ok(())
    }

    fn image(&mut self, event: Event<Image>) -> Result<Answer<ImageReply>, String> {
        Ok(Answer::Now(match picture(&event.payload.path) {
            Ok(value) => ImageReply::Ok { value },
            Err(value) => ImageReply::Err { value },
        }))
    }

    fn note_progress(
        &mut self,
        event: Event<NoteProgress>,
    ) -> Result<Answer<NoteProgressReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = ProgressNoted {
            progress: payload.progress,
        };
        mozaic_reactor::record(&stream, &id, Ok(noted), ())
    }

    fn note_preview(
        &mut self,
        event: Event<NotePreview>,
    ) -> Result<Answer<NotePreviewReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = PreviewNoted {
            preview: payload.preview,
        };
        mozaic_reactor::record(&stream, &id, Ok(noted), ())
    }

    fn note_checkout(
        &mut self,
        event: Event<NoteCheckout>,
    ) -> Result<Answer<NoteCheckoutReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = CheckoutNoted {
            checkout: payload.checkout,
        };
        mozaic_reactor::record(&stream, &id, Ok(noted), ())
    }

    fn drop_progress(
        &mut self,
        event: Event<DropProgress>,
    ) -> Result<Answer<DropProgressReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let dropped = ProgressDropped {
            folder: payload.folder,
        };
        mozaic_reactor::record(&stream, &id, Ok(dropped), ())
    }

    fn show(&mut self, event: Event<Show>) -> Result<Answer<ShowReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        mozaic_reactor::emit(&stream, &Shown { pkg: payload.pkg }, Some(&id))?;
        Ok(Answer::Now(ShowReply::Ok { value: () }))
    }

    fn read_wit(&mut self, event: Event<ReadWit>) -> Result<Answer<ReadWitReply>, String> {
        Ok(Answer::Now(match wit_text(&event.payload.folder) {
            Ok(value) => ReadWitReply::Ok { value },
            Err(value) => ReadWitReply::Err { value },
        }))
    }

    fn wit_docs(&mut self, event: Event<WitDocs>) -> Result<Answer<WitDocsReply>, String> {
        let WitDocs { path, content } = event.payload;
        let reply = mozaic_reactor::content::read(&content)
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| format!("{path} isn't text")))
            .map(|text| crate::wit_docs::documented(&text));
        Ok(Answer::Now(match reply {
            Ok(value) => WitDocsReply::Ok { value },
            Err(value) => WitDocsReply::Err { value },
        }))
    }
}

impl Restarted for Pages {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        let Ok(sdk) = std::env::var("MOZAIC_SDK") else {
            return Ok(());
        };
        match templates(&sdk) {
            Ok(templates) => mozaic_reactor::emit(PACKAGE, &TemplatesFound { templates }, None),
            Err(reason) => {
                eprintln!("catalog: {reason}");
                Ok(())
            }
        }
    }
}
