use crate::mozaic_catalog::{
    About, BuildingToolsNoted, ChangeOpened, CheckoutNoted, CommentsNoted, CoreChangesNoted,
    DropProgress, DropProgressReply, Extension, ExtensionRestarted, ExtensionStopped,
    ExtensionsLoaded, Guide, GuideReply, GuideText, Image, ImageReply, Installed, KeepPanel,
    KeepPanelReply, KeptPanels, LetGoPanel, LetGoPanelReply, LoadProblems, NoteBuildingTools,
    NoteBuildingToolsReply, NoteCheckout, NoteCheckoutReply, NoteComments, NoteCommentsReply,
    NoteCoreChanges, NoteCoreChangesReply, NotePreview, NotePreviewReply, NoteProgress,
    NoteProgressReply, NoteReads, NoteReadsReply, NoteSavedScripts, NoteSavedScriptsReply,
    NoteUpdateReview, NoteUpdateReviewReply, NoteUpdates, NoteUpdatesReply, NotedUpdates,
    OpenChange, OpenChangeReply, OpenStoreEntry, OpenStoreEntryReply, PACKAGE, PanelKept,
    PanelLetGo, PickView, PickViewReply, PreviewNoted, PrintGuide, PrintGuideReply, Progress,
    ProgressDropped, ProgressNoted, Reactor, ReadGuide, ReadGuideReply, ReadWit, ReadWitReply,
    ReadsNoted, RefreshStore, RefreshStoreReply, SavedScriptsNoted, Settings, Show, ShowMe,
    ShowMeInterrupted, ShowMeReply, ShowReply, Shown, Source, StoppedExtensions, Store, Template,
    TemplatesFound, UpdateNotes, UpdateReviewNoted, UpdatesNoted, WitDocs, WitDocsReply, WitText,
};
use crate::{about, adds, asking, folder, guide, inbox, panels, parts, problems, showme};
use crate::{fetching, store};
use mozaic_reactor::{Restarted, Showing};
use mozaic_ui::Printed;
use mozaic_wit_json::{Answer, Event, WitResult};
use serde_json::json;
use std::cell::RefCell;
use std::time::Duration;

const WIT: &str = "wit";
const GUIDE: &str = "guide";
const MANIFEST: &str = "mozaic.toml";
const TEMPLATES: &str = "templates";
const PICTURE: &str = "picture";
const CHANGE: &str = "change";
const INSTALLED: &str = "installed";
const STORE: &str = "store";
const DEFAULT_CONFIG: &str = "~/.config/mozaic";
const FORWARDED: [&str; 4] = [
    "MOZAIC_SOCKET",
    "MOZAIC_CONFIG_DIR",
    "MOZAIC_CACHE_DIR",
    "MOZAIC_SDK",
];

const SHOW_WITHIN: Duration = Duration::from_secs(60);
const ASK_WITHIN: Duration = Duration::from_secs(12 * 60);
const WINDOW: &str = "mozaic:window";
const KEPT_PANELS: usize = 20;

thread_local! {
    static READ_STORES: RefCell<Option<Vec<Store>>> = const { RefCell::new(None) };
}

fn remember_stores(read: &[Store]) {
    READ_STORES.with(|kept| {
        let mut kept = kept.borrow_mut();
        let settled = store::settled(kept.as_deref().unwrap_or_default(), read.to_vec());
        *kept = Some(settled);
    });
}

fn stores_read() -> Result<Option<Vec<Store>>, String> {
    let kept = READ_STORES.with(|kept| kept.borrow().clone());
    if kept.is_none() {
        let Settings { store_links, .. } = mozaic_reactor::settings()?;
        mozaic_reactor::spawn(async move {
            remember_stores(&fetching::stores(&store_links).await.stores);
        });
    }
    Ok(kept)
}

#[derive(Default)]
pub struct Pages {
    progress: Vec<Progress>,
    comments: Vec<CommentsNoted>,
    panels: Vec<(String, String)>,
}

fn mirrored(stream: &str, name: &str, progress: &Progress) -> Result<(), String> {
    if folder::name(&progress.folder) != name {
        return Ok(());
    }
    let noted = ProgressNoted {
        progress: progress.clone(),
    };
    mozaic_reactor::emit(stream, &noted, None)
}

fn comments_mirrored(stream: &str, name: &str, noted: &CommentsNoted) -> Result<(), String> {
    if folder::name(&noted.folder) != name {
        return Ok(());
    }
    mozaic_reactor::emit(stream, noted, None)
}

fn change_panel_opened(
    pages: &mut Pages,
    stream: &str,
    id: &str,
    name: &str,
) -> Result<(), String> {
    mozaic_reactor::emit(
        stream,
        &ChangeOpened {
            name: name.to_owned(),
        },
        Some(id),
    )?;
    let installed = mozaic_reactor::query(PACKAGE, &Installed {})?;
    if let Some(extension) = folder::changing(&installed, name) {
        let loaded = ExtensionsLoaded {
            extensions: vec![extension.clone()],
            problems: None,
        };
        mozaic_reactor::emit(stream, &loaded, Some(id))?;
    }
    for progress in &pages.progress {
        mirrored(stream, name, progress)?;
    }
    for noted in &pages.comments {
        comments_mirrored(stream, name, noted)?;
    }
    pages.panels.retain(|(each, _)| each != stream);
    pages.panels.push((stream.to_owned(), name.to_owned()));
    let surplus = pages.panels.len().saturating_sub(KEPT_PANELS);
    pages.panels.drain(..surplus);
    Ok(())
}

fn change_panel_shown(stream: String, name: String) -> Result<(), String> {
    let showing = Showing {
        key: Some(name.clone()),
        beside: Some(stream),
        line: None,
    };
    mozaic_reactor::show_panel(Some(CHANGE), &json!({ "name": name }), showing)
}

fn wit_text(folder: &str) -> Result<WitText, String> {
    let content = mozaic_reactor::content::put(WIT, wit_files(folder)?.as_bytes())?;
    Ok(WitText { content })
}

fn guide_text(name: &str) -> Result<GuideText, String> {
    let content = mozaic_reactor::content::put(GUIDE, guide_of(Some(name), None)?.as_bytes())?;
    Ok(GuideText { content })
}

fn about_of(pkg: &str, folder: &str) -> Option<crate::mozaic_catalog::AboutRead> {
    let file = std::path::Path::new(folder).join(about::FILE);
    let markdown = std::fs::read_to_string(file).ok()?;
    Some(about::read(pkg, folder, &markdown))
}

fn shows_of(pkg: &str, folder: &str) -> Option<crate::mozaic_catalog::ShowsRead> {
    let file = std::path::Path::new(folder).join(MANIFEST);
    let manifest = std::fs::read_to_string(file).ok()?;
    adds::read(pkg, &manifest)
        .inspect_err(|reason| eprintln!("catalog: couldn't read {pkg}'s manifest: {reason}"))
        .ok()
}

fn features_of(pkg: &str, folder: &str) -> Option<crate::mozaic_catalog::FeaturesRead> {
    let file = std::path::Path::new(folder).join(MANIFEST);
    let manifest = std::fs::read_to_string(file).ok()?;
    adds::features(pkg, &manifest)
        .inspect_err(|reason| eprintln!("catalog: couldn't read {pkg}'s features: {reason}"))
        .ok()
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

fn manifest_text(folder: &str) -> Result<String, String> {
    let file = std::path::Path::new(folder).join(MANIFEST);
    std::fs::read_to_string(&file)
        .map_err(|error| format!("couldn't read {}: {error}", file.display()))
}

fn wit_files(folder: &str) -> Result<String, String> {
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
    Ok(texts.join("\n"))
}

fn source_word(extension: &Extension) -> Option<&'static str> {
    match extension.source {
        Source::Shipped => None,
        Source::Yours if folder::is_download(extension) => Some("downloaded"),
        Source::Yours => Some("yours"),
        Source::Linked => Some("linked"),
    }
}

fn installed_by_name() -> Result<Vec<Extension>, String> {
    let mut installed = mozaic_reactor::query(PACKAGE, &Installed {})?;
    installed.sort_by(|a, b| short_name(&a.pkg).cmp(short_name(&b.pkg)));
    Ok(installed)
}

fn fixed_in(installed: &[Extension], pkg: &str) -> Option<inbox::FixedIn> {
    let extension = installed.iter().find(|each| each.pkg == pkg)?;
    let yours = extension.source != Source::Shipped && !folder::is_download(extension);
    Some(yours.then(|| folder::name(&extension.folder).to_owned()))
}

fn take_up_inbox() -> Result<(), String> {
    let unloaded = mozaic_reactor::query(PACKAGE, &LoadProblems {})?;
    let stops = mozaic_reactor::query(PACKAGE, &StoppedExtensions {})?;
    let installed = installed_by_name()?;
    inbox::take_up(
        problems::read(&unloaded),
        inbox::still_installed(stops, |pkg| fixed_in(&installed, pkg)),
        mozaic_reactor::query(PACKAGE, &UpdateNotes {})?.updates,
    );
    Ok(())
}

fn docs_folder(sdk: Option<&str>) -> String {
    sdk.map_or_else(
        || "docs/extensions in the Mozaic checkout".to_owned(),
        |sdk| format!("{sdk}/docs/extensions"),
    )
}

fn guide_index() -> Result<String, String> {
    let installed = installed_by_name()?;
    let lines: Vec<guide::Line> = installed
        .iter()
        .map(|extension| guide::Line {
            name: short_name(&extension.pkg),
            pkg: &extension.pkg,
            version: &extension.version,
            source: source_word(extension),
            doc: extension.description.as_deref().unwrap_or(""),
            facts: extension.facts.len(),
            requests: extension.requests.len(),
            queries: extension.queries.len(),
            places: manifest_text(&extension.folder)
                .ok()
                .map_or(0, |text| guide::places(&text)),
            settings: extension.settings,
        })
        .collect();
    let sdk = std::env::var("MOZAIC_SDK").ok();
    let templates: Vec<String> = sdk
        .as_deref()
        .and_then(|sdk| templates(sdk).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|template| template.name)
        .collect();
    let docs = docs_folder(sdk.as_deref());
    let config = std::env::var("MOZAIC_CONFIG_DIR").unwrap_or_else(|_| DEFAULT_CONFIG.to_owned());
    let stores = stores_read()?;
    Ok(guide::index(
        &lines,
        &guide::Where {
            templates: &templates,
            docs: &docs,
            config: &config,
            stores: stores.as_deref(),
        },
    ))
}

fn short_name(pkg: &str) -> &str {
    pkg.rsplit(':').next().unwrap_or(pkg)
}

fn guide_tables(asked: Option<&str>) -> Result<String, String> {
    let installed = installed_by_name()?;
    let manifests: Vec<String> = installed
        .iter()
        .map(|extension| manifest_text(&extension.folder).unwrap_or_default())
        .collect();
    let listed: Vec<parts::Installed> = installed
        .iter()
        .zip(&manifests)
        .map(|(extension, manifest)| parts::Installed {
            name: short_name(&extension.pkg),
            pkg: &extension.pkg,
            manifest,
        })
        .collect();
    let sdk = std::env::var("MOZAIC_SDK").ok();
    parts::tables(&parts::words(asked), &listed, &docs_folder(sdk.as_deref()))
}

fn guide_of(name: Option<&str>, part: Option<&str>) -> Result<String, String> {
    let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
        return match part {
            Some(_) => Err("name an extension to ask for one of its parts".to_owned()),
            None => guide_index(),
        };
    };
    match name {
        parts::TABLES => return guide_tables(part),
        parts::BLOCKS => return parts::blocks(&parts::words(part)),
        parts::RECIPES => return parts::recipes(&parts::words(part)),
        _ => {}
    }
    let found = mozaic_reactor::query(
        PACKAGE,
        &About {
            name: name.to_owned(),
        },
    )?;
    let Some(extension) = found else {
        return Err(format!(
            "no installed extension is called {name}; `mozaic guide` lists them"
        ));
    };
    let wit = wit_files(&extension.folder)?;
    let manifest = manifest_text(&extension.folder)?;
    guide::extension(
        &guide::Reading {
            name: short_name(&extension.pkg),
            pkg: &extension.pkg,
            version: &extension.version,
            folder: &extension.folder,
            wit: &wit,
            manifest: &manifest,
            rust: extension.source != Source::Shipped && !folder::is_download(&extension),
            download: folder::is_download(&extension),
        },
        part,
    )
}

fn printed_guide(args: &[String]) -> Result<Printed, String> {
    let (name, part) = match args {
        [] => (None, None),
        [name, names @ ..] if parts::is_part(name) => (Some(name.as_str()), Some(names.join(" "))),
        [name] => (Some(name.as_str()), None),
        [name, part] => (Some(name.as_str()), Some(part.clone())),
        _ => {
            return Err(
                "mozaic guide takes an extension's name and, after it, a part, or tables, blocks, or recipes and the names of some"
                    .to_owned(),
            );
        }
    };
    let text = guide_of(name, part.as_deref())?;
    Ok(Printed { text, code: 0 })
}

fn refresh(stream: String, cause: String) -> Result<(), String> {
    let Settings { store_links, .. } = mozaic_reactor::settings()?;
    mozaic_reactor::spawn(async move {
        let fetched = fetching::stores(&store_links).await;
        remember_stores(&fetched.stores);
        if let Err(reason) = mozaic_reactor::emit(&stream, &fetched, Some(&cause)) {
            eprintln!("catalog: couldn't note the store: {reason}");
        }
    });
    Ok(())
}

fn shown_me(event: Event<ShowMe>) -> Result<Answer<ShowMeReply>, String> {
    let Event {
        id,
        stream,
        payload,
        ..
    } = event;
    let (extension, line) = asking::found(
        &installed_by_name()?,
        |extension| features_of(&extension.pkg, &extension.folder),
        &payload.pkg,
        &payload.feature,
    )?;
    let places = asking::Places::from_env()?;
    let file = places.kept_at(&extension.pkg, &line.id);
    if asking::is_asking(&extension.pkg, &line.id) {
        return Err(showme::ALREADY.to_owned());
    }
    if asking::plan(payload.again, std::path::Path::new(&file).is_file()) == asking::Plan::Open {
        mozaic_reactor::spawn(asking::open_kept(id, stream, file));
        return Ok(Answer::Later(SHOW_WITHIN));
    }
    if !asking::begin(&extension.pkg, &line.id) {
        return Err(showme::ALREADY.to_owned());
    }
    mozaic_reactor::emit(&stream, &showme::asked(&extension.pkg, &line.id), Some(&id))?;
    mozaic_reactor::spawn(asking::ask(asking::Ask {
        request: id,
        stream,
        places,
        extension,
        line,
        model: asking::model(),
    }));
    Ok(Answer::Later(ASK_WITHIN))
}

fn sweep_panels(stream: &str, cause: &str, extensions: &[Extension]) -> Result<(), String> {
    let found: Vec<_> = extensions.iter().filter_map(panels::found).collect();
    if found.is_empty() {
        return Ok(());
    }
    for panel in &found {
        mozaic_reactor::emit(stream, panel, Some(cause))?;
    }
    let kept = mozaic_reactor::query(PACKAGE, &KeptPanels {})?;
    let now = panels::now_ms();
    for panel in found {
        if panels::expired(now, panel.changed.0, kept.contains(&panel.pkg)) {
            letting_go(stream, cause, &panel.pkg)?;
        }
    }
    Ok(())
}

fn mozaic_command(args: &[&str]) -> Result<mozaic_reactor::Command, String> {
    let var = |name: &str| std::env::var(name).map_err(|_| format!("{name} isn't set"));
    let mozaic = format!("{}/mozaic", var("MOZAIC_BIN")?);
    let script = ["-c", "\"$0\" \"$@\" 2>&1", &mozaic];
    let mut command = mozaic_reactor::Command::new("/bin/sh", &[&script[..], args].concat(), "/");
    command.env = forwarded(var)?;
    Ok(command)
}

fn forwarded(
    var: impl Fn(&str) -> Result<String, String>,
) -> Result<Vec<(String, String)>, String> {
    FORWARDED
        .iter()
        .map(|name| Ok(((*name).to_owned(), var(name)?)))
        .collect()
}

fn letting_go(stream: &str, cause: &str, pkg: &str) -> Result<(), String> {
    let installed = installed_by_name()?;
    let extension = installed
        .iter()
        .find(|extension| extension.pkg == pkg && panels::found(extension).is_some())
        .ok_or_else(|| format!("{pkg} isn't a panel extension of yours"))?;
    let command = mozaic_command(&panels::removal(&extension.folder))?;
    let (stream, cause, pkg) = (stream.to_owned(), cause.to_owned(), pkg.to_owned());
    mozaic_reactor::spawn(async move {
        let output = mozaic_reactor::Process::run(&command).await;
        if !output.succeeded() {
            eprintln!("catalog: couldn't let go of {pkg}: {}", output.tail(3));
            return;
        }
        if let Err(reason) = mozaic_reactor::emit(&stream, &PanelLetGo { pkg }, Some(&cause)) {
            eprintln!("catalog: couldn't note the panel let go: {reason}");
        }
    });
    Ok(())
}

fn shown(stream: &str, pkg: Option<String>, cause: &str) -> Result<(), String> {
    mozaic_reactor::emit(stream, &Shown { pkg }, Some(cause))
}

impl Reactor for Pages {
    fn extensions_loaded(&mut self, event: Event<ExtensionsLoaded>) -> Result<(), String> {
        inbox::follow(problems::read(
            event.payload.problems.as_deref().unwrap_or_default(),
        ));
        let on_a_panel = self.panels.iter().any(|(panel, _)| *panel == event.stream);
        if !on_a_panel {
            for (panel, name) in &self.panels {
                let loaded = folder::changing(&event.payload.extensions, name);
                if let Some(extension) = loaded {
                    let told = ExtensionsLoaded {
                        extensions: vec![extension.clone()],
                        problems: None,
                    };
                    mozaic_reactor::emit(panel, &told, None)?;
                }
            }
        }
        for extension in &event.payload.extensions {
            if let Some(read) = about_of(&extension.pkg, &extension.folder) {
                mozaic_reactor::emit(&event.stream, &read, Some(&event.id))?;
            }
            if let Some(read) = shows_of(&extension.pkg, &extension.folder) {
                mozaic_reactor::emit(&event.stream, &read, Some(&event.id))?;
            }
            if let Some(read) = features_of(&extension.pkg, &extension.folder) {
                mozaic_reactor::emit(&event.stream, &read, Some(&event.id))?;
            }
        }
        sweep_panels(&event.stream, &event.id, &event.payload.extensions)
    }

    fn extension_stopped(&mut self, event: Event<ExtensionStopped>) -> Result<(), String> {
        let ExtensionStopped { stop } = event.payload;
        let fixed_in = fixed_in(&installed_by_name()?, &stop.pkg).unwrap_or_default();
        inbox::stopped(stop, fixed_in);
        Ok(())
    }

    fn extension_restarted(&mut self, event: Event<ExtensionRestarted>) -> Result<(), String> {
        inbox::running(&event.payload.pkg);
        Ok(())
    }

    fn keep_panel(&mut self, event: Event<KeepPanel>) -> Result<Answer<KeepPanelReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let known = installed_by_name()?
            .iter()
            .any(|extension| extension.pkg == payload.pkg && panels::found(extension).is_some());
        let kept = if known {
            Ok(PanelKept { pkg: payload.pkg })
        } else {
            Err(format!("{} isn't a panel extension of yours", payload.pkg))
        };
        mozaic_reactor::record(&stream, &id, kept, ())
    }

    fn let_go_panel(
        &mut self,
        event: Event<LetGoPanel>,
    ) -> Result<Answer<LetGoPanelReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        Ok(Answer::Now(match letting_go(&stream, &id, &payload.pkg) {
            Ok(()) => WitResult::Ok { value: () },
            Err(value) => WitResult::Err { value },
        }))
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
        let progress = payload.progress;
        self.progress.retain(|each| each.folder != progress.folder);
        self.progress.push(progress.clone());
        for (panel, name) in &self.panels {
            if let Err(reason) = mirrored(panel, name, &progress) {
                eprintln!("catalog: couldn't update Your change for {name}: {reason}");
            }
        }
        let noted = ProgressNoted { progress };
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

    fn note_updates(
        &mut self,
        event: Event<NoteUpdates>,
    ) -> Result<Answer<NoteUpdatesReply>, String> {
        let Event {
            id,
            stream,
            payload: NoteUpdates { checked, updates },
            ..
        } = event;
        inbox::updated(updates.clone());
        let noted = UpdatesNoted {
            noted_updates: NotedUpdates { checked, updates },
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

    fn note_update_review(
        &mut self,
        event: Event<NoteUpdateReview>,
    ) -> Result<Answer<NoteUpdateReviewReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = UpdateReviewNoted {
            review: payload.review,
        };
        mozaic_reactor::record(&stream, &id, Ok(noted), ())
    }

    fn note_building_tools(
        &mut self,
        event: Event<NoteBuildingTools>,
    ) -> Result<Answer<NoteBuildingToolsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = BuildingToolsNoted {
            missing: payload.missing,
            setting_up: payload.setting_up,
        };
        mozaic_reactor::record(&stream, &id, Ok(noted), ())
    }

    fn note_comments(
        &mut self,
        event: Event<NoteComments>,
    ) -> Result<Answer<NoteCommentsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = CommentsNoted {
            folder: payload.folder,
            comments: payload.comments,
        };
        self.comments.retain(|each| each.folder != noted.folder);
        self.comments.push(noted.clone());
        for (panel, name) in &self.panels {
            if let Err(reason) = comments_mirrored(panel, name, &noted) {
                eprintln!("catalog: couldn't update Your change for {name}: {reason}");
            }
        }
        mozaic_reactor::record(&stream, &id, Ok(noted), ())
    }

    fn note_reads(&mut self, event: Event<NoteReads>) -> Result<Answer<NoteReadsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = ReadsNoted {
            folder: payload.folder,
            tools: payload.tools,
            confirmed: payload.confirmed,
        };
        mozaic_reactor::record(&stream, &id, Ok(noted), ())
    }

    fn show_me(&mut self, event: Event<ShowMe>) -> Result<Answer<ShowMeReply>, String> {
        Ok(match shown_me(event) {
            Ok(answer) => answer,
            Err(value) => Answer::Now(ShowMeReply::Err { value }),
        })
    }

    fn note_core_changes(
        &mut self,
        event: Event<NoteCoreChanges>,
    ) -> Result<Answer<NoteCoreChangesReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let noted = CoreChangesNoted {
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
        self.progress.retain(|each| each.folder != payload.folder);
        let dropped = ProgressDropped {
            folder: payload.folder,
        };
        mozaic_reactor::record(&stream, &id, Ok(dropped), ())
    }

    fn note_saved_scripts(
        &mut self,
        event: Event<NoteSavedScripts>,
    ) -> Result<Answer<NoteSavedScriptsReply>, String> {
        let noted = SavedScriptsNoted {
            scripts: event.payload.scripts,
        };
        mozaic_reactor::emit(&event.stream, &noted, Some(&event.id))?;
        Ok(Answer::Now(NoteSavedScriptsReply::Ok { value: () }))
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

    fn open_change(&mut self, event: Event<OpenChange>) -> Result<Answer<OpenChangeReply>, String> {
        let Event {
            id,
            stream,
            source,
            payload,
            ..
        } = event;
        let name = payload.name;
        if source == WINDOW {
            change_panel_opened(self, &stream, &id, &name)?;
        } else {
            change_panel_shown(stream, name)?;
        }
        Ok(Answer::Now(OpenChangeReply::Ok { value: () }))
    }

    fn pick_view(&mut self, event: Event<PickView>) -> Result<Answer<PickViewReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        match payload.chosen.as_str() {
            INSTALLED => shown(&stream, None, &id)?,
            STORE => {
                shown(&stream, Some(store::store_pkg()), &id)?;
                refresh(stream, id)?;
            }
            other => {
                let value = format!("{other} isn't a view");
                return Ok(Answer::Now(PickViewReply::Err { value }));
            }
        }
        Ok(Answer::Now(PickViewReply::Ok { value: () }))
    }

    fn open_store_entry(
        &mut self,
        event: Event<OpenStoreEntry>,
    ) -> Result<Answer<OpenStoreEntryReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let link = payload.link;
        shown(&stream, Some(store::entry_pkg(&link)), &id)?;
        mozaic_reactor::spawn(async move {
            let read = fetching::about(&link).await;
            if let Err(reason) = mozaic_reactor::emit(&stream, &read, Some(&id)) {
                eprintln!("catalog: couldn't note {link}'s about: {reason}");
            }
        });
        Ok(Answer::Now(OpenStoreEntryReply::Ok { value: () }))
    }

    fn refresh_store(
        &mut self,
        event: Event<RefreshStore>,
    ) -> Result<Answer<RefreshStoreReply>, String> {
        let Event { id, stream, .. } = event;
        Ok(Answer::Now(match refresh(stream, id) {
            Ok(()) => RefreshStoreReply::Ok { value: () },
            Err(value) => RefreshStoreReply::Err { value },
        }))
    }

    fn read_wit(&mut self, event: Event<ReadWit>) -> Result<Answer<ReadWitReply>, String> {
        Ok(Answer::Now(match wit_text(&event.payload.folder) {
            Ok(value) => ReadWitReply::Ok { value },
            Err(value) => ReadWitReply::Err { value },
        }))
    }

    fn read_guide(&mut self, event: Event<ReadGuide>) -> Result<Answer<ReadGuideReply>, String> {
        Ok(Answer::Now(WitResult::from(guide_text(
            &event.payload.name,
        ))))
    }

    fn guide(&mut self, event: Event<Guide>) -> Result<Answer<GuideReply>, String> {
        let Guide { name, part } = event.payload;
        Ok(Answer::Now(WitResult::from(guide_of(
            name.as_deref(),
            part.as_deref(),
        ))))
    }

    fn print_guide(&mut self, event: Event<PrintGuide>) -> Result<Answer<PrintGuideReply>, String> {
        Ok(Answer::Now(WitResult::from(printed_guide(
            &event.payload.args,
        ))))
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
        let interrupted = ShowMeInterrupted {
            reason: showme::INTERRUPTED.to_owned(),
        };
        if let Err(reason) = mozaic_reactor::emit(PACKAGE, &interrupted, None) {
            eprintln!("catalog: couldn't note the asks that ended: {reason}");
        }
        if let Err(reason) = take_up_inbox() {
            eprintln!("catalog: couldn't take up its Inbox items: {reason}");
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(source: Source, folder: &str) -> Extension {
        serde_json::from_value(json!({
            "pkg": "kim:queue",
            "version": "0.1.0",
            "description": null,
            "source": source,
            "replacesShipped": false,
            "folder": folder,
            "reactor": false,
            "facts": [],
            "requests": [],
            "queries": [],
            "hears": [],
            "settings": false,
            "apps": [],
            "scratches": [],
            "tools": [],
            "icon": null,
            "color": null,
            "uses": [],
        }))
        .unwrap()
    }

    #[test]
    fn the_guide_and_the_inbox_tell_a_download_from_a_folder_of_yours() {
        let cases = [
            (Source::Shipped, "/app/installed/queue", None, None),
            (
                Source::Yours,
                "/me/extensions/queue",
                Some("yours"),
                Some("queue"),
            ),
            (
                Source::Yours,
                "/me/extensions/kim-queue-fork",
                Some("yours"),
                Some("kim-queue-fork"),
            ),
            (
                Source::Yours,
                "/data/installed/kim-queue",
                Some("downloaded"),
                None,
            ),
            (Source::Linked, "/code/queue", Some("linked"), Some("queue")),
        ];
        for (source, folder, word, fixed) in cases {
            let extension = installed(source, folder);
            assert_eq!(source_word(&extension), word, "{folder}");
            assert_eq!(
                fixed_in(&[extension], "kim:queue"),
                Some(fixed.map(str::to_owned)),
                "{folder}"
            );
        }
        assert_eq!(fixed_in(&[], "kim:queue"), None);
    }

    #[test]
    fn a_command_it_runs_is_told_which_mozaic_it_belongs_to() {
        let env = forwarded(|name| Ok(format!("its {name}"))).unwrap();
        for name in [
            "MOZAIC_SOCKET",
            "MOZAIC_CONFIG_DIR",
            "MOZAIC_CACHE_DIR",
            "MOZAIC_SDK",
        ] {
            assert!(
                env.contains(&(name.to_owned(), format!("its {name}"))),
                "{name} is missing from {env:?}"
            );
        }
        assert_eq!(
            forwarded(|name| Err(format!("{name} isn't set"))),
            Err("MOZAIC_SOCKET isn't set".to_owned())
        );
    }
}
