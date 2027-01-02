use crate::mozaic_catalog::{
    AboutRead, AboutReply, BuildingToolsNoted, ChangeKeyReply, ChangeOpened, ChangePanelReply,
    ChangedFile, Checkout, CheckoutNoted, CommentsNoted, CoreChangesNoted, Extension,
    ExtensionRestarted, ExtensionStopped, ExtensionsLoaded, FeaturesRead, Fold, InstalledReply,
    KeptPanelsReply, LastUpdateReviewReply, LoadProblemsReply, NotePreview, NoteProgress,
    NotedUpdates, Offered, Outcome, PanelFound, PanelKept, PanelLetGo, Preview, PreviewNoted,
    Progress, ProgressDropped, ProgressNoted, ReadsNoted, SavedScript, SavedScriptsNoted,
    SectionReply, ShowMeAsked, ShowMeFailed, ShowMeInterrupted, Shown, ShownMe, ShowsRead, Source,
    Stop, StoppedExtensionsReply, Store, StoreAboutRead, StoresFetched, Template, TemplatesFound,
    Upcasters, UpdateNotesReply, UpdateReview, UpdateReviewNoted, UpdatesNoted, Upstream, Used,
    v0_1_0, v0_2_0, v0_3_0, v0_4_0, v0_5_0, v0_6_0, v0_7_0, v0_8_0,
};
use crate::showme::Kept;
use mozaic_ui::Here;
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::folder;
use crate::page;
use crate::store_page;
use crate::updates::Noted;

const KEPT_ABOUTS: usize = 20;

const DEVTOOLS: &str = "mozaic:devtools";

#[derive(Default, Serialize, Deserialize)]
pub struct Catalog {
    extensions: Vec<Extension>,
    #[serde(default)]
    problems: Vec<String>,
    #[serde(default)]
    stops: Vec<Stop>,
    shown: Option<String>,
    #[serde(default)]
    progress: Vec<Progress>,
    #[serde(default)]
    templates: Vec<Template>,
    #[serde(default)]
    preview: Option<Preview>,
    #[serde(default)]
    checkout: Option<Checkout>,
    #[serde(default)]
    core_changes: Option<String>,
    #[serde(default)]
    tools: Option<BuildingToolsNoted>,
    #[serde(default)]
    abouts: Vec<AboutRead>,
    #[serde(default)]
    shows: Vec<ShowsRead>,
    #[serde(default)]
    features: Vec<FeaturesRead>,
    #[serde(default)]
    change: Option<String>,
    #[serde(default)]
    scripts: Vec<SavedScript>,
    #[serde(default)]
    stores: Vec<Store>,
    #[serde(default)]
    fetched: Option<String>,
    #[serde(default)]
    store_abouts: Vec<StoreAboutRead>,
    #[serde(default, flatten)]
    show_me: Kept,
    #[serde(default)]
    comments: Vec<CommentsNoted>,
    #[serde(default)]
    reads: Vec<ReadsNoted>,
    #[serde(default)]
    panels: Vec<PanelFound>,
    #[serde(default)]
    kept_panels: Vec<String>,
    #[serde(default)]
    updates: Option<NotedUpdates>,
    #[serde(default)]
    update_review: Option<UpdateReview>,
}

impl Fold for Catalog {
    fn extensions_loaded(&mut self, event: Event<ExtensionsLoaded>) -> Result<(), String> {
        let ExtensionsLoaded {
            extensions,
            problems,
        } = event.payload;
        self.panels.retain(|panel| {
            extensions
                .iter()
                .any(|each| each.pkg == panel.pkg && !folder::is_download(each))
        });
        self.extensions = extensions;
        self.problems = problems.unwrap_or_default();
        Ok(())
    }

    fn extension_stopped(&mut self, event: Event<ExtensionStopped>) -> Result<(), String> {
        let ExtensionStopped { stop } = event.payload;
        self.stops.retain(|each| each.pkg != stop.pkg);
        self.stops.push(stop);
        Ok(())
    }

    fn extension_restarted(&mut self, event: Event<ExtensionRestarted>) -> Result<(), String> {
        self.stops.retain(|each| each.pkg != event.payload.pkg);
        Ok(())
    }

    fn shown(&mut self, event: Event<Shown>) -> Result<(), String> {
        self.shown = event.payload.pkg;
        Ok(())
    }

    fn progress_noted(&mut self, event: Event<ProgressNoted>) -> Result<(), String> {
        let progress = event.payload.progress;
        self.progress.retain(|each| each.folder != progress.folder);
        self.progress.push(progress);
        Ok(())
    }

    fn progress_dropped(&mut self, event: Event<ProgressDropped>) -> Result<(), String> {
        let folder = event.payload.folder;
        self.progress.retain(|each| each.folder != folder);
        Ok(())
    }

    fn preview_noted(&mut self, event: Event<PreviewNoted>) -> Result<(), String> {
        self.preview = Some(event.payload.preview);
        Ok(())
    }

    fn checkout_noted(&mut self, event: Event<CheckoutNoted>) -> Result<(), String> {
        self.checkout = event.payload.checkout;
        Ok(())
    }

    fn core_changes_noted(&mut self, event: Event<CoreChangesNoted>) -> Result<(), String> {
        self.core_changes = event.payload.checkout;
        Ok(())
    }

    fn building_tools_noted(&mut self, event: Event<BuildingToolsNoted>) -> Result<(), String> {
        self.tools = Some(event.payload);
        Ok(())
    }

    fn templates_found(&mut self, event: Event<TemplatesFound>) -> Result<(), String> {
        self.templates = event.payload.templates;
        Ok(())
    }

    fn about_read(&mut self, event: Event<AboutRead>) -> Result<(), String> {
        let about = event.payload;
        self.abouts.retain(|each| each.pkg != about.pkg);
        self.abouts.push(about);
        Ok(())
    }

    fn shows_read(&mut self, event: Event<ShowsRead>) -> Result<(), String> {
        let shows = event.payload;
        self.shows.retain(|each| each.pkg != shows.pkg);
        self.shows.push(shows);
        Ok(())
    }

    fn features_read(&mut self, event: Event<FeaturesRead>) -> Result<(), String> {
        let FeaturesRead { pkg, features } = event.payload;
        self.features.retain(|each| each.pkg != pkg);
        self.features.push(FeaturesRead {
            pkg,
            features: crate::adds::newest_first(features),
        });
        Ok(())
    }

    fn change_opened(&mut self, event: Event<ChangeOpened>) -> Result<(), String> {
        self.change = Some(event.payload.name);
        Ok(())
    }

    fn shown_me(&mut self, event: Event<ShownMe>) -> Result<(), String> {
        self.show_me.answered(event.payload);
        Ok(())
    }

    fn show_me_asked(&mut self, event: Event<ShowMeAsked>) -> Result<(), String> {
        let ShowMeAsked { pkg, feature } = event.payload;
        self.show_me.asked(&pkg, &feature);
        Ok(())
    }

    fn show_me_failed(&mut self, event: Event<ShowMeFailed>) -> Result<(), String> {
        let ShowMeFailed { pkg, feature, why } = event.payload;
        self.show_me.failed(&pkg, &feature, &why);
        Ok(())
    }

    fn show_me_interrupted(&mut self, event: Event<ShowMeInterrupted>) -> Result<(), String> {
        self.show_me.interrupted(&event.payload.reason);
        Ok(())
    }

    fn comments_noted(&mut self, event: Event<CommentsNoted>) -> Result<(), String> {
        let noted = event.payload;
        self.comments.retain(|each| each.folder != noted.folder);
        self.comments.push(noted);
        Ok(())
    }

    fn reads_noted(&mut self, event: Event<ReadsNoted>) -> Result<(), String> {
        let noted = event.payload;
        self.reads.retain(|each| each.folder != noted.folder);
        self.reads.push(noted);
        Ok(())
    }

    fn stores_fetched(&mut self, event: Event<StoresFetched>) -> Result<(), String> {
        let StoresFetched { stores, fetched } = event.payload;
        self.stores = crate::store::settled(&self.stores, stores);
        self.fetched = Some(fetched);
        Ok(())
    }

    fn store_about_read(&mut self, event: Event<StoreAboutRead>) -> Result<(), String> {
        let about = event.payload;
        self.store_abouts.retain(|each| each.link != about.link);
        self.store_abouts.push(about);
        let surplus = self.store_abouts.len().saturating_sub(KEPT_ABOUTS);
        self.store_abouts.drain(..surplus);
        Ok(())
    }

    fn panel_found(&mut self, event: Event<PanelFound>) -> Result<(), String> {
        let found = event.payload;
        self.panels.retain(|each| each.pkg != found.pkg);
        self.panels.push(found);
        Ok(())
    }

    fn panel_kept(&mut self, event: Event<PanelKept>) -> Result<(), String> {
        let PanelKept { pkg } = event.payload;
        if !self.kept_panels.contains(&pkg) {
            self.kept_panels.push(pkg);
        }
        Ok(())
    }

    fn saved_scripts_noted(&mut self, event: Event<SavedScriptsNoted>) -> Result<(), String> {
        self.scripts = event.payload.scripts;
        Ok(())
    }

    fn updates_noted(&mut self, event: Event<UpdatesNoted>) -> Result<(), String> {
        self.updates = Some(event.payload.noted_updates);
        Ok(())
    }

    fn update_review_noted(&mut self, event: Event<UpdateReviewNoted>) -> Result<(), String> {
        self.update_review = Some(event.payload.review);
        Ok(())
    }

    fn panel_let_go(&mut self, event: Event<PanelLetGo>) -> Result<(), String> {
        let PanelLetGo { pkg } = event.payload;
        self.panels.retain(|each| each.pkg != pkg);
        self.kept_panels.retain(|each| *each != pkg);
        Ok(())
    }

    fn kept_panels(&self) -> KeptPanelsReply {
        self.kept_panels.clone()
    }

    fn update_notes(&self) -> UpdateNotesReply {
        self.updates.clone().unwrap_or_else(|| NotedUpdates {
            checked: String::new(),
            updates: Vec::new(),
        })
    }

    fn last_update_review(&self) -> LastUpdateReviewReply {
        self.update_review.clone()
    }

    fn installed(&self) -> InstalledReply {
        self.extensions.clone()
    }

    fn load_problems(&self) -> LoadProblemsReply {
        self.problems.clone()
    }

    fn stopped_extensions(&self) -> StoppedExtensionsReply {
        self.stops.clone()
    }

    fn about(&self, name: String) -> AboutReply {
        let wanted = name.trim();
        self.extensions
            .iter()
            .find(|extension| {
                extension.pkg == wanted || extension.pkg.rsplit(':').next() == Some(wanted)
            })
            .cloned()
    }

    fn change_panel(&self) -> ChangePanelReply {
        self.change
            .as_deref()
            .and_then(|name| copy_panel(&self.extensions, &self.progress, &self.comments, name))
            .unwrap_or_default()
    }

    fn change_key(&self) -> ChangeKeyReply {
        self.change.clone()
    }

    fn section(&self, here: Here) -> SectionReply {
        let customizable = self
            .extensions
            .iter()
            .any(|extension| extension.pkg == DEVTOOLS);
        let unloaded = crate::problems::read(&self.problems);
        let known = page::Known {
            extensions: &self.extensions,
            progress: &self.progress,
            templates: &self.templates,
            preview: self.preview.as_ref(),
            checkout: self.checkout.as_ref(),
            core_changes: self.core_changes.as_deref(),
            abouts: &self.abouts,
            features: &self.features,
            shown_me: &self.show_me,
            reads: &self.reads,
            comments: &self.comments,
            shows: &self.shows,
            unloaded: &unloaded,
            stops: &self.stops,
            tools: self.tools.as_ref(),
            panels: &self.panels,
            kept_panels: &self.kept_panels,
            scripts: &self.scripts,
            updates: Noted::of(self.updates.as_ref(), self.update_review.as_ref()),
            store: store_page::Known {
                stores: &self.stores,
                fetched: self.fetched.as_deref(),
                abouts: &self.store_abouts,
                customizable,
            },
            customizable,
        };
        let shown = page::shown(
            self.shown.as_deref(),
            &self.extensions,
            &unloaded,
            customizable,
        );
        page::section(&known, shown, here.chosen.as_deref())
    }
}

fn copy_panel(
    extensions: &[Extension],
    progress: &[Progress],
    comments: &[CommentsNoted],
    name: &str,
) -> Option<Vec<mozaic_ui::Block>> {
    let progress = progress
        .iter()
        .find(|each| folder::name(&each.folder) == name)?;
    let shipped = folder::changing(extensions, name)?;
    let made = shipped.source != Source::Shipped && !shipped.replaces_shipped;
    let shown = Extension {
        source: if made { shipped.source } else { Source::Yours },
        replaces_shipped: !made,
        folder: progress.folder.clone(),
        ..shipped.clone()
    };
    let noted = comments
        .iter()
        .find(|noted| noted.folder == progress.folder)
        .map_or(&[][..], |noted| noted.comments.as_slice());
    Some(crate::yours::panel(&shown, name, progress, noted))
}

impl Upcasters for Catalog {
    fn extensions_loaded_0_1_0(old: v0_1_0::ExtensionsLoaded) -> v0_2_0::ExtensionsLoaded {
        v0_2_0::ExtensionsLoaded {
            extensions: old
                .extensions
                .into_iter()
                .map(|old| v0_2_0::Extension {
                    id: old.id,
                    pkg: old.pkg,
                    version: old.version,
                    description: None,
                    source: v0_2_0::Source::Shipped,
                    replaces_shipped: false,
                    folder: String::new(),
                    reactor: false,
                    facts: Vec::new(),
                    requests: Vec::new(),
                    queries: Vec::new(),
                    hears: Vec::new(),
                    settings: old.settings,
                    apps: old.apps,
                    scratches: Vec::new(),
                    tools: Vec::new(),
                })
                .collect(),
        }
    }

    fn extensions_loaded_0_2_0(old: v0_2_0::ExtensionsLoaded) -> v0_3_0::ExtensionsLoaded {
        v0_3_0::ExtensionsLoaded {
            extensions: old
                .extensions
                .into_iter()
                .map(|old| v0_3_0::Extension {
                    id: old.id,
                    pkg: old.pkg,
                    version: old.version,
                    description: old.description,
                    source: match old.source {
                        v0_2_0::Source::Shipped => v0_3_0::Source::Shipped,
                        v0_2_0::Source::Yours => v0_3_0::Source::Yours,
                        v0_2_0::Source::Linked => v0_3_0::Source::Linked,
                    },
                    replaces_shipped: old.replaces_shipped,
                    folder: old.folder,
                    reactor: old.reactor,
                    facts: old.facts.into_iter().map(offered).collect(),
                    requests: old.requests.into_iter().map(offered).collect(),
                    queries: old.queries.into_iter().map(offered).collect(),
                    hears: old.hears,
                    settings: old.settings,
                    apps: old.apps,
                    scratches: Vec::new(),
                    tools: old.tools,
                })
                .collect(),
        }
    }

    fn extensions_loaded_0_3_0(old: v0_3_0::ExtensionsLoaded) -> v0_4_0::ExtensionsLoaded {
        v0_4_0::ExtensionsLoaded {
            extensions: old
                .extensions
                .into_iter()
                .map(|old| v0_4_0::Extension {
                    id: old.id,
                    pkg: old.pkg,
                    version: old.version,
                    description: old.description,
                    source: match old.source {
                        v0_3_0::Source::Shipped => v0_4_0::Source::Shipped,
                        v0_3_0::Source::Yours => v0_4_0::Source::Yours,
                        v0_3_0::Source::Linked => v0_4_0::Source::Linked,
                    },
                    replaces_shipped: old.replaces_shipped,
                    folder: old.folder,
                    reactor: old.reactor,
                    facts: old.facts.into_iter().map(offered_0_4_0).collect(),
                    requests: old.requests.into_iter().map(offered_0_4_0).collect(),
                    queries: old.queries.into_iter().map(offered_0_4_0).collect(),
                    hears: old.hears,
                    settings: old.settings,
                    apps: old.apps,
                    scratches: old.scratches,
                    tools: old.tools,
                    uses: Vec::new(),
                })
                .collect(),
        }
    }

    fn extensions_loaded_0_4_0(old: v0_4_0::ExtensionsLoaded) -> v0_5_0::ExtensionsLoaded {
        v0_5_0::ExtensionsLoaded {
            extensions: old
                .extensions
                .into_iter()
                .map(|old| v0_5_0::Extension {
                    pkg: old.pkg,
                    version: old.version,
                    description: old.description,
                    source: match old.source {
                        v0_4_0::Source::Shipped => v0_5_0::Source::Shipped,
                        v0_4_0::Source::Yours => v0_5_0::Source::Yours,
                        v0_4_0::Source::Linked => v0_5_0::Source::Linked,
                    },
                    replaces_shipped: old.replaces_shipped,
                    folder: old.folder,
                    reactor: old.reactor,
                    facts: old.facts.into_iter().map(offered_0_5_0).collect(),
                    requests: old.requests.into_iter().map(offered_0_5_0).collect(),
                    queries: old.queries.into_iter().map(offered_0_5_0).collect(),
                    hears: old.hears,
                    settings: old.settings,
                    apps: old.apps,
                    scratches: old.scratches,
                    tools: old.tools,
                    uses: old
                        .uses
                        .into_iter()
                        .map(|used| v0_5_0::Used {
                            pkg: used.pkg,
                            optional: used.optional,
                            installed: used.installed,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    fn extensions_loaded_0_5_0(old: v0_5_0::ExtensionsLoaded) -> v0_6_0::ExtensionsLoaded {
        v0_6_0::ExtensionsLoaded {
            extensions: old
                .extensions
                .into_iter()
                .map(|old| v0_6_0::Extension {
                    pkg: old.pkg,
                    version: old.version,
                    description: old.description,
                    source: match old.source {
                        v0_5_0::Source::Shipped => v0_6_0::Source::Shipped,
                        v0_5_0::Source::Yours => v0_6_0::Source::Yours,
                        v0_5_0::Source::Linked => v0_6_0::Source::Linked,
                    },
                    replaces_shipped: old.replaces_shipped,
                    folder: old.folder,
                    reactor: old.reactor,
                    facts: old.facts.into_iter().map(offered_0_6_0).collect(),
                    requests: old.requests.into_iter().map(offered_0_6_0).collect(),
                    queries: old.queries.into_iter().map(offered_0_6_0).collect(),
                    hears: old.hears,
                    settings: old.settings,
                    apps: old.apps,
                    scratches: old.scratches,
                    tools: old.tools,
                    uses: old
                        .uses
                        .into_iter()
                        .map(|used| v0_6_0::Used {
                            pkg: used.pkg,
                            optional: used.optional,
                            installed: used.installed,
                        })
                        .collect(),
                    icon: None,
                    color: None,
                })
                .collect(),
        }
    }

    fn extensions_loaded_0_7_0(old: v0_7_0::ExtensionsLoaded) -> ExtensionsLoaded {
        ExtensionsLoaded {
            problems: None,
            extensions: old
                .extensions
                .into_iter()
                .map(|old| Extension {
                    pkg: old.pkg,
                    version: old.version,
                    description: old.description,
                    source: match old.source {
                        v0_7_0::Source::Shipped => Source::Shipped,
                        v0_7_0::Source::Yours => Source::Yours,
                        v0_7_0::Source::Linked => Source::Linked,
                    },
                    replaces_shipped: old.replaces_shipped,
                    folder: old.folder,
                    reactor: old.reactor,
                    facts: old.facts.into_iter().map(current).collect(),
                    requests: old.requests.into_iter().map(current).collect(),
                    queries: old.queries.into_iter().map(current).collect(),
                    hears: old.hears,
                    settings: old.settings,
                    apps: old.apps,
                    scratches: old.scratches,
                    tools: old.tools,
                    uses: old
                        .uses
                        .into_iter()
                        .map(|used| Used {
                            pkg: used.pkg,
                            optional: used.optional,
                            installed: used.installed,
                        })
                        .collect(),
                    icon: old.icon,
                    color: old.color,
                })
                .collect(),
        }
    }

    fn note_progress_0_6_0(old: v0_6_0::NoteProgress) -> v0_7_0::NoteProgress {
        v0_7_0::NoteProgress {
            progress: progress_0_6_0(old.progress),
        }
    }

    fn progress_noted_0_6_0(old: v0_6_0::ProgressNoted) -> v0_7_0::ProgressNoted {
        v0_7_0::ProgressNoted {
            progress: progress_0_6_0(old.progress),
        }
    }

    fn note_progress_0_7_0(old: v0_7_0::NoteProgress) -> NoteProgress {
        NoteProgress {
            progress: progress_0_7_0(old.progress),
        }
    }

    fn progress_noted_0_7_0(old: v0_7_0::ProgressNoted) -> ProgressNoted {
        ProgressNoted {
            progress: progress_0_7_0(old.progress),
        }
    }

    fn note_preview_0_8_0(old: v0_8_0::NotePreview) -> NotePreview {
        NotePreview {
            preview: preview_0_8_0(old.preview),
        }
    }

    fn preview_noted_0_8_0(old: v0_8_0::PreviewNoted) -> PreviewNoted {
        PreviewNoted {
            preview: preview_0_8_0(old.preview),
        }
    }
}

fn preview_0_8_0(old: v0_8_0::Preview) -> Preview {
    Preview {
        url: old.url,
        ok: old.ok,
        added: old.added,
        said: old.said,
        needs_tools: None,
    }
}

fn outcome_0_7_0(old: v0_6_0::Outcome) -> v0_7_0::Outcome {
    v0_7_0::Outcome {
        ok: old.ok,
        said: old.said,
        output: old.output,
    }
}

fn changed_files_0_7_0(old: Vec<v0_6_0::ChangedFile>) -> Vec<v0_7_0::ChangedFile> {
    old.into_iter()
        .map(|file| v0_7_0::ChangedFile {
            path: file.path,
            patch: file.patch,
            added: file.added,
            removed: file.removed,
        })
        .collect()
}

fn progress_0_6_0(old: v0_6_0::Progress) -> v0_7_0::Progress {
    v0_7_0::Progress {
        folder: old.folder,
        building: old.building,
        built: old.built.map(outcome_0_7_0),
        tested: old.tested.map(outcome_0_7_0),
        changes: old.changes.map(changed_files_0_7_0),
        newer: old.newer.map(changed_files_0_7_0),
        upstream: old.upstream.map(|upstream| v0_7_0::Upstream {
            url: upstream.url,
            said: upstream.said,
        }),
        kept: None,
    }
}

fn outcome_0_8_0(old: v0_7_0::Outcome) -> Outcome {
    Outcome {
        ok: old.ok,
        said: old.said,
        output: old.output,
    }
}

fn changed_files_0_8_0(old: Vec<v0_7_0::ChangedFile>) -> Vec<ChangedFile> {
    old.into_iter()
        .map(|file| ChangedFile {
            path: file.path,
            patch: file.patch,
            added: file.added,
            removed: file.removed,
        })
        .collect()
}

fn progress_0_7_0(old: v0_7_0::Progress) -> Progress {
    Progress {
        folder: old.folder,
        building: old.building,
        built: old.built.map(outcome_0_8_0),
        tested: old.tested.map(outcome_0_8_0),
        changes: old.changes.map(changed_files_0_8_0),
        newer: old.newer.map(changed_files_0_8_0),
        upstream: old.upstream.map(|upstream| Upstream {
            url: upstream.url,
            said: upstream.said,
            number: None,
            state: None,
        }),
        kept: old.kept,
        made: None,
        kept_for: None,
        reviewed: false,
        ready: None,
        listed: None,
        in_store: false,
        unpushed: None,
    }
}

fn current(old: v0_7_0::Offered) -> Offered {
    Offered {
        name: old.name,
        doc: old.doc,
    }
}

fn offered_0_6_0(old: v0_5_0::Offered) -> v0_6_0::Offered {
    v0_6_0::Offered {
        name: old.name,
        doc: old.doc,
    }
}

fn offered_0_5_0(old: v0_4_0::Offered) -> v0_5_0::Offered {
    v0_5_0::Offered {
        name: old.name,
        doc: old.doc,
    }
}

fn offered_0_4_0(old: v0_3_0::Offered) -> v0_4_0::Offered {
    v0_4_0::Offered {
        name: old.name,
        doc: old.doc,
    }
}

fn offered(old: v0_2_0::Offered) -> v0_3_0::Offered {
    v0_3_0::Offered {
        name: old.name,
        doc: old.doc,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    use mozaic_fold::testing::Folded;

    fn folded() -> Folded<Catalog> {
        mozaic_fold::folded!(Catalog, crate::mozaic_catalog)
    }

    fn loaded(pkg: &str) -> Value {
        json!({"pkg": pkg, "version": "0.2.0", "description": "Does a thing.", "source": "shipped", "replacesShipped": false, "folder": "/x", "reactor": true, "facts": [{"name": "seen", "doc": null}], "requests": [], "queries": [], "hears": [], "settings": false, "apps": [], "scratches": [], "tools": [], "uses": []})
    }

    #[test]
    fn the_problems_the_daemon_noted_stay_until_the_next_note_leaves_them_out() {
        let mut folded = folded();
        assert!(folded.state.load_problems().is_empty());
        let said = "your extension in /yours/queue didn't load: it has 0 .wit files";
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git")], "problems": [said]}),
        );
        assert_eq!(folded.state.load_problems(), [said]);
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git")], "problems": []}),
        );
        assert!(folded.state.load_problems().is_empty());
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git")]}),
        );
        assert!(folded.state.load_problems().is_empty());
    }

    fn update(name: &str, state: &str) -> Value {
        json!({"name": name, "folder": "/data/installed/kim-git", "from": "https://github.com/kim/git", "have": "0.3.0", "haveId": "aa", "latest": "0.4.0", "id": "bb", "state": state})
    }

    #[test]
    fn the_updates_noted_last_replace_the_ones_before_and_read_back_whole() {
        let mut folded = folded();
        assert_eq!(
            folded.ask("update-notes", json!({})),
            json!({"checked": "", "updates": []})
        );
        folded.fold(
            "updates-noted",
            json!({"notedUpdates": {"checked": "Jan 1, 09:12", "updates": [update("kim:git", "ready"), update("jar", "held")]}}),
        );
        let later = json!({"checked": "Jan 2, 09:12", "updates": [update("kim:git", "current")]});
        folded.fold("updates-noted", json!({"notedUpdates": later}));
        assert_eq!(folded.ask("update-notes", json!({})), later);
    }

    #[test]
    fn the_list_is_drawn_with_the_updates_that_were_noted() {
        let mut folded = folded();
        let mut git = loaded("kim:git");
        git["source"] = json!("yours");
        git["folder"] = json!("/data/installed/kim-git");
        folded.fold("extensions-loaded", json!({"extensions": [git]}));
        folded.fold(
            "updates-noted",
            json!({"notedUpdates": {"checked": "Jan 1, 09:12", "updates": [update("kim:git", "ready")]}}),
        );
        let here =
            json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/me"}});
        let drawn = folded.ask("section", here).to_string();
        assert!(drawn.contains("1 update · checked Jan 1, 09:12"), "{drawn}");
    }

    fn review(name: &str, stage: &str) -> Value {
        json!({"name": name, "have": "0.3.0", "latest": "0.4.0", "id": "bb", "link": "https://github.com/kim/git/compare/aa...bb", "stage": stage, "said": "It can", "needsTools": false})
    }

    #[test]
    fn there_is_one_update_review_and_each_note_replaces_it_whole() {
        let mut folded = folded();
        assert_eq!(folded.ask("last-update-review", json!({})), Value::Null);
        for (name, stage) in [("kim:git", "looking"), ("jar", "asksToUpdate")] {
            let noted = review(name, stage);
            folded.fold("update-review-noted", json!({ "review": noted }));
            assert_eq!(folded.ask("last-update-review", json!({})), noted);
        }
    }

    #[test]
    fn the_update_page_is_drawn_from_the_review_that_was_noted() {
        let mut folded = folded();
        let mut git = loaded("kim:git");
        git["source"] = json!("yours");
        git["folder"] = json!("/data/installed/kim-git");
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [git, loaded("mozaic:devtools")]}),
        );
        folded.fold(
            "updates-noted",
            json!({"notedUpdates": {"checked": "Jan 1, 09:12", "updates": [update("kim:git", "ready")]}}),
        );
        folded.fold(
            "update-review-noted",
            json!({"review": review("kim:git", "asksToUpdate")}),
        );
        folded.fold("shown", json!({"pkg": ":update:kim:git"}));
        let here =
            json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/me"}});
        let drawn = folded.ask("section", here).to_string();
        assert!(drawn.contains("Ready to update to 0.4.0"), "{drawn}");
    }

    #[test]
    fn a_state_from_before_updates_were_noted_still_reads() {
        let mut state = serde_json::to_value(Catalog::default()).unwrap();
        for noted in ["updates", "update_review"] {
            state.as_object_mut().unwrap().remove(noted).unwrap();
        }
        let read: Catalog = serde_json::from_value(state).unwrap();
        assert!(read.update_notes().updates.is_empty());
        assert!(read.last_update_review().is_none());
    }

    #[test]
    fn an_extension_stays_stopped_until_it_is_noted_running_again() {
        let mut folded = folded();
        assert!(folded.state.stopped_extensions().is_empty());
        folded.fold(
            "extension-stopped",
            json!({"stop": {"pkg": "mozaic:git", "reason": "ran out of fuel"}}),
        );
        folded.fold(
            "extension-stopped",
            json!({"stop": {"pkg": "mozaic:git", "reason": "crashed again"}}),
        );
        folded.fold(
            "extension-stopped",
            json!({"stop": {"pkg": "mozaic:web", "reason": "crashed"}}),
        );
        let stops = folded.state.stopped_extensions();
        assert_eq!(stops.len(), 2);
        assert_eq!(
            stops
                .iter()
                .find(|stop| stop.pkg == "mozaic:git")
                .unwrap()
                .reason,
            "crashed again"
        );
        folded.fold("extension-restarted", json!({"pkg": "mozaic:git"}));
        let stops = folded.state.stopped_extensions();
        assert_eq!(stops.len(), 1);
        assert_eq!(stops[0].pkg, "mozaic:web");
    }

    #[test]
    fn the_catalog_holds_the_extensions_last_loaded_in_either_shape() {
        let mut folded = folded();
        let old = |pkg: &str| json!({"id": "dev.x", "pkg": pkg, "version": "0.1.0", "facts": 1, "requests": 0, "queries": 1, "settings": false, "apps": []});
        folded.fold_at(
            "extensions-loaded",
            "0.1.0",
            json!({"extensions": [old("mozaic:terminal"), old("mozaic:agent")]}),
        );
        assert_eq!(folded.state.installed().len(), 2);
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:terminal")]}),
        );
        let installed: Vec<String> = folded
            .state
            .installed()
            .into_iter()
            .map(|extension| extension.pkg)
            .collect();
        assert_eq!(installed, ["mozaic:terminal"]);
        let mut before_uses = loaded("mozaic:git");
        before_uses.as_object_mut().unwrap().remove("uses");
        before_uses["id"] = json!("dev.mozaic.git");
        folded.fold_at(
            "extensions-loaded",
            "0.3.0",
            json!({"extensions": [before_uses]}),
        );
        assert!(folded.state.installed()[0].uses.is_empty());
        let mut named_twice = loaded("mozaic:git");
        named_twice["id"] = json!("dev.mozaic.git");
        folded.fold_at(
            "extensions-loaded",
            "0.4.0",
            json!({"extensions": [named_twice]}),
        );
        assert_eq!(folded.state.installed()[0].pkg, "mozaic:git");
        folded.fold_at(
            "extensions-loaded",
            "0.5.0",
            json!({"extensions": [loaded("mozaic:web")]}),
        );
        let web = &folded.state.installed()[0];
        assert_eq!(
            (web.pkg.as_str(), &web.icon, &web.color),
            ("mozaic:web", &None, &None)
        );
    }

    fn kept_progress(folded: &Folded<Catalog>) -> Value {
        serde_json::to_value(&folded.state).unwrap()["progress"][0].clone()
    }

    #[test]
    fn an_old_progress_reads_with_the_new_fields_empty() {
        let mut folded = folded();
        let before_kept = json!({"progress": {"folder": "/x", "building": false, "built": {"ok": true, "said": "Built.", "output": null}, "tested": null, "changes": null, "newer": null, "upstream": {"url": "https://github.com/a/b/pull/1", "said": "Waiting for review"}}});
        folded.fold_at("progress-noted", "0.6.0", before_kept);
        let progress = kept_progress(&folded);
        assert_eq!(progress["built"]["said"], "Built.");
        assert_eq!(progress["upstream"]["said"], "Waiting for review");
        assert_eq!(progress["upstream"]["number"], Value::Null);
        assert_eq!(progress["upstream"]["state"], Value::Null);
        assert_eq!(progress["kept"], Value::Null);
        let kept = json!({"progress": {"folder": "/x", "building": false, "built": null, "tested": null, "changes": null, "newer": null, "upstream": null, "kept": "8 days"}});
        folded.fold_at("progress-noted", "0.7.0", kept);
        let progress = kept_progress(&folded);
        assert_eq!(progress["kept"], "8 days");
        for empty in ["made", "keptFor", "ready", "listed", "unpushed"] {
            assert_eq!(progress[empty], Value::Null, "{empty}");
        }
        assert_eq!(progress["reviewed"], false);
        assert_eq!(progress["inStore"], false);
    }

    #[test]
    fn a_preview_noted_before_it_could_need_tools_still_reads() {
        let mut folded = folded();
        let before = json!({"preview": {"url": "https://github.com/kim/jar", "ok": true, "added": false, "said": "jar 0.1.0"}});
        folded.fold_at("preview-noted", "0.8.0", before);
        let state = serde_json::to_value(&folded.state).unwrap();
        assert_eq!(state["preview"]["said"], "jar 0.1.0");
        assert_eq!(state["preview"]["needsTools"], Value::Null);
    }

    #[test]
    fn what_building_still_misses_is_offered_until_nothing_does() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git"), loaded("mozaic:devtools")]}),
        );
        folded.fold("shown", json!({"pkg": ":new"}));
        let offered = |folded: &Folded<Catalog>| {
            let here = json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}});
            let section = folded.ask("section", here);
            section
                .as_array()
                .unwrap()
                .iter()
                .find(|block| block["_tag"] == "banner")
                .map(|banner| banner["title"].clone())
        };
        assert_eq!(offered(&folded), None);
        folded.fold(
            "building-tools-noted",
            json!({"missing": ["Rust"], "settingUp": false}),
        );
        assert_eq!(
            offered(&folded),
            Some(json!("Making extensions needs Rust"))
        );
        folded.fold(
            "building-tools-noted",
            json!({"missing": [], "settingUp": false}),
        );
        assert_eq!(offered(&folded), None);
    }

    #[test]
    fn the_answer_to_show_me_is_kept_for_each_feature_and_replaced_when_asked_again() {
        let mut folded = folded();
        let shown = |pkg: &str, feature: &str, path: &str, at: &str| json!({"pkg": pkg, "feature": feature, "path": path, "at": at});
        folded.fold(
            "shown-me",
            shown("mozaic:git", "graph", "/a.sketch.json", "17:05"),
        );
        folded.fold(
            "shown-me",
            shown("mozaic:git", "blame", "/b.sketch.json", "17:06"),
        );
        folded.fold(
            "shown-me",
            shown("mozaic:git", "graph", "/c.sketch.json", "18:00"),
        );
        let state = serde_json::to_value(&folded.state).unwrap();
        let kept = state["shown_me"].as_array().unwrap();
        assert_eq!(kept.len(), 2);
        let graph = kept.iter().find(|each| each["feature"] == "graph").unwrap();
        assert_eq!(graph["path"], "/c.sketch.json");
        assert_eq!(graph["at"], "18:00");
    }

    #[test]
    fn an_ask_is_kept_as_one_state_for_each_line_until_it_is_answered_or_fails() {
        let mut folded = folded();
        let line = |feature: &str| json!({"pkg": "mozaic:git", "feature": feature});
        folded.fold("show-me-asked", line("graph"));
        folded.fold("show-me-asked", line("blame"));
        folded.fold("show-me-asked", line("menu"));
        folded.fold(
            "shown-me",
            json!({"pkg": "mozaic:git", "feature": "graph", "path": "/a.sketch.json", "at": "17:05"}),
        );
        folded.fold(
            "show-me-failed",
            json!({"pkg": "mozaic:git", "feature": "blame", "why": "Your agent stopped"}),
        );
        folded.fold(
            "shown-me",
            json!({"pkg": "mozaic:git", "feature": "menu", "path": "", "at": "Asking your agent…"}),
        );
        let state = serde_json::to_value(&folded.state).unwrap();
        assert_eq!(state["shown_me"].as_array().unwrap().len(), 1);
        let waiting = state["waiting"].as_array().unwrap();
        let blame = waiting
            .iter()
            .find(|each| each["feature"] == "blame")
            .unwrap();
        assert_eq!(blame["failure"], "Your agent stopped");
        let menu = waiting
            .iter()
            .find(|each| each["feature"] == "menu")
            .unwrap();
        assert_eq!(menu["failure"], Value::Null);
        folded.fold("show-me-interrupted", json!({"reason": "Restarted"}));
        let state = serde_json::to_value(&folded.state).unwrap();
        let waiting = state["waiting"].as_array().unwrap();
        let menu = waiting
            .iter()
            .find(|each| each["feature"] == "menu")
            .unwrap();
        assert_eq!(menu["failure"], "Restarted");
        let blame = waiting
            .iter()
            .find(|each| each["feature"] == "blame")
            .unwrap();
        assert_eq!(blame["failure"], "Your agent stopped");
    }

    #[test]
    fn the_comments_on_a_pull_request_are_kept_for_each_folder_and_replaced_by_the_next_note() {
        let mut folded = folded();
        let comment = |id: &str| json!({"id": id, "author": "maintainer", "body": "Why?", "path": "mozaic.toml", "line": 72, "url": "https://github.com/a/b/pull/1#r1", "draft": null, "posted": false, "skipped": false});
        folded.fold(
            "comments-noted",
            json!({"folder": "/x", "comments": [comment("1"), comment("2")]}),
        );
        folded.fold(
            "comments-noted",
            json!({"folder": "/y", "comments": [comment("9")]}),
        );
        folded.fold(
            "comments-noted",
            json!({"folder": "/x", "comments": [comment("3")]}),
        );
        let state = serde_json::to_value(&folded.state).unwrap();
        let noted = state["comments"].as_array().unwrap();
        assert_eq!(noted.len(), 2);
        let x = noted.iter().find(|each| each["folder"] == "/x").unwrap();
        assert_eq!(x["comments"].as_array().unwrap().len(), 1);
        assert_eq!(x["comments"][0]["id"], "3");
        assert_eq!(x["comments"][0]["line"], 72);
    }

    #[test]
    fn the_read_tools_noted_for_a_folder_are_replaced_by_the_next_note() {
        let mut folded = folded();
        folded.fold(
            "reads-noted",
            json!({"folder": "/x", "tools": 3, "confirmed": false}),
        );
        folded.fold(
            "reads-noted",
            json!({"folder": "/y", "tools": 1, "confirmed": false}),
        );
        folded.fold(
            "reads-noted",
            json!({"folder": "/x", "tools": 3, "confirmed": true}),
        );
        let state = serde_json::to_value(&folded.state).unwrap();
        let noted = state["reads"].as_array().unwrap();
        assert_eq!(noted.len(), 2);
        let x = noted.iter().find(|each| each["folder"] == "/x").unwrap();
        assert_eq!(x["confirmed"], true);
    }

    #[test]
    fn a_comment_with_no_place_or_draft_reads_with_them_empty() {
        let mut folded = folded();
        folded.fold(
            "comments-noted",
            json!({"folder": "/x", "comments": [{"id": "1", "author": "a", "body": "Hi", "url": "u", "posted": false, "skipped": false}]}),
        );
        let state = serde_json::to_value(&folded.state).unwrap();
        let comment = &state["comments"][0]["comments"][0];
        assert_eq!(comment["path"], Value::Null);
        assert_eq!(comment["line"], Value::Null);
        assert_eq!(comment["draft"], Value::Null);
    }

    #[test]
    fn features_read_are_kept_newest_first_for_each_extension() {
        let mut folded = folded();
        let line =
            |id: &str, date: &str| json!({"id": id, "date": date, "title": id, "how": "Try it."});
        folded.fold(
            "features-read",
            json!({"pkg": "mozaic:git", "features": [line("old", "2026-11-01"), line("new", "2026-12-09"), line("mid", "2026-11-20")]}),
        );
        folded.fold(
            "features-read",
            json!({"pkg": "mozaic:web", "features": [line("w", "2026-12-01")]}),
        );
        let state = serde_json::to_value(&folded.state).unwrap();
        let ids: Vec<&str> = state["features"][0]["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| line["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["new", "mid", "old"]);
        folded.fold(
            "features-read",
            json!({"pkg": "mozaic:git", "features": [line("only", "2026-12-10")]}),
        );
        let state = serde_json::to_value(&folded.state).unwrap();
        assert_eq!(state["features"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn the_your_change_panel_has_no_key_until_a_change_is_opened() {
        let mut folded = folded();
        assert_eq!(folded.ask("change-key", json!({})), Value::Null);
        assert_eq!(folded.ask("change-panel", json!({})), json!([]));
        folded.fold("change-opened", json!({"name": "git"}));
        assert_eq!(folded.ask("change-key", json!({})), json!("git"));
        folded.fold("change-opened", json!({"name": "web"}));
        assert_eq!(folded.ask("change-key", json!({})), json!("web"));
    }

    #[test]
    fn the_your_change_panel_draws_the_copy_it_was_opened_on_before_the_copy_is_loaded() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git")]}),
        );
        folded.fold("change-opened", json!({"name": "git"}));
        assert_eq!(folded.ask("change-panel", json!({})), json!([]));
        let noted = json!({"progress": {"folder": "/me/.config/mozaic/extensions/git", "building": false, "built": {"ok": true, "said": "Built in 219 ms", "output": null}, "tested": null, "changes": null, "newer": null, "upstream": null, "kept": null, "reviewed": false, "inStore": false}});
        folded.fold("progress-noted", noted);
        let blocks = folded.ask("change-panel", json!({}));
        let blocks = blocks.as_array().unwrap();
        assert_eq!(blocks[0]["title"], "Your change to git");
        folded.fold("change-opened", json!({"name": "web"}));
        assert_eq!(folded.ask("change-panel", json!({})), json!([]));
    }

    #[test]
    fn the_your_change_panel_draws_each_comment_noted_for_the_copy_with_its_draft() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git")]}),
        );
        folded.fold("change-opened", json!({"name": "git"}));
        let folder = "/me/.config/mozaic/extensions/git";
        let upstream = json!({"url": "https://github.com/a/b/pull/7", "number": 7, "state": "changesRequested"});
        let noted = json!({"progress": {"folder": folder, "building": false, "built": null, "tested": null, "changes": null, "newer": null, "upstream": upstream, "kept": null, "reviewed": false, "inStore": false}});
        folded.fold("progress-noted", noted);
        let comment = json!({"id": "7", "author": "maintainer", "body": "Why?", "path": "mozaic.toml", "line": 72, "url": "u", "draft": "Fixed.", "posted": false, "skipped": false});
        folded.fold(
            "comments-noted",
            json!({"folder": folder, "comments": [comment]}),
        );
        let blocks = folded.ask("change-panel", json!({}));
        let text = blocks.to_string();
        assert!(text.contains("on mozaic.toml, line 72"), "{text}");
        assert!(text.contains("Your agent's draft"));
        assert!(text.contains("1 comment"));
    }

    #[test]
    fn the_panel_for_an_extension_you_made_draws_its_steps_to_the_store() {
        let mut folded = folded();
        let mut made = loaded("me:queue");
        made["source"] = json!("yours");
        made["folder"] = json!("/me/.config/mozaic/extensions/queue");
        folded.fold("extensions-loaded", json!({"extensions": [made]}));
        folded.fold("change-opened", json!({"name": "queue"}));
        let noted = json!({"progress": {"folder": "/me/.config/mozaic/extensions/queue", "building": false, "built": null, "tested": null, "changes": null, "newer": null, "upstream": null, "kept": null, "reviewed": false, "inStore": false}});
        folded.fold("progress-noted", noted);
        let blocks = folded.ask("change-panel", json!({}));
        let blocks = blocks.as_array().unwrap();
        assert_eq!(blocks[0]["title"], "On its way to the store");
    }

    #[test]
    fn the_your_change_panel_draws_a_fork_by_its_folders_name() {
        let mut folded = folded();
        let in_folder = |pkg: &str, folder: &str| {
            let mut made = loaded(pkg);
            made["source"] = json!("yours");
            made["folder"] = json!(folder);
            made
        };
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [
                loaded("mozaic:git"),
                in_folder("kim:git", "/me/extensions/kim-git-fork"),
                in_folder("kim:queue", "/data/installed/kim-queue"),
                in_folder("me:tasks", "/me/extensions/queue"),
            ]}),
        );
        for name in ["kim-git-fork", "queue"] {
            let folder = format!("/me/extensions/{name}");
            folded.fold("change-opened", json!({"name": name}));
            let noted = json!({"progress": {"folder": folder, "building": false, "built": null, "tested": null, "changes": null, "newer": null, "upstream": null, "kept": null, "reviewed": false, "inStore": false}});
            folded.fold("progress-noted", noted);
            let blocks = folded.ask("change-panel", json!({}));
            assert_eq!(blocks[0]["title"], "On its way to the store", "{name}");
        }
    }

    #[test]
    fn a_panel_you_removed_isnt_one_of_your_panels_when_its_package_is_downloaded_and_forked() {
        let mut folded = folded();
        let mut tally = loaded("kim:tally");
        tally["source"] = json!("yours");
        let mut load = |folder: &str, panel: bool| {
            tally["folder"] = json!(folder);
            folded.fold("extensions-loaded", json!({"extensions": [&tally]}));
            if panel {
                folded.fold("panel-found", json!({"pkg": "kim:tally", "changed": "1"}));
            }
            let here =
                json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/me"}});
            let listing = folded.ask("section", here);
            let blocks = listing.as_array().unwrap();
            let entry = blocks
                .iter()
                .find_map(|block| block["entries"].as_array()?.first())
                .unwrap();
            (entry["group"].clone(), entry["menu"].clone())
        };
        let (group, menu) = load("/me/extensions/tally", true);
        assert_eq!(group, "Your panels");
        assert_eq!(menu[0]["label"], "Let go");
        for (folder, group) in [
            ("/data/installed/kim-tally", "Downloaded"),
            ("/me/extensions/tally", "Yours"),
        ] {
            assert_eq!(load(folder, false), (json!(group), json!([])), "{folder}");
        }
    }

    #[test]
    fn claude_asks_about_an_extension_by_its_package_or_its_name() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git"), loaded("acme:slots")]}),
        );
        assert_eq!(
            folded.ask("about", json!({"name": "git"}))["pkg"],
            "mozaic:git"
        );
        assert_eq!(
            folded.ask("about", json!({"name": " acme:slots "}))["pkg"],
            "acme:slots"
        );
        assert_eq!(
            folded.ask("about", json!({"name": "slots"}))["pkg"],
            "acme:slots"
        );
        assert_eq!(
            folded.ask("about", json!({"name": "mozaic:gone"})),
            Value::Null
        );
    }

    #[test]
    fn the_store_view_lists_what_was_fetched_and_keeps_a_stores_list_when_it_cannot_be_read() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git")]}),
        );
        let entry = json!({"name": "pr-board", "link": "https://github.com/jlee/pr-board", "summary": "Your pull requests."});
        folded.fold(
            "stores-fetched",
            json!({"stores": [{"url": "a", "entries": [entry], "failed": null}], "fetched": "Dec 5, 14:03"}),
        );
        folded.fold(
            "stores-fetched",
            json!({"stores": [{"url": "a", "entries": [], "failed": "offline"}], "fetched": "Dec 5, 14:10"}),
        );
        folded.fold("shown", json!({"pkg": ":store"}));
        let here =
            json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}});
        let section = folded.ask("section", here);
        let blocks = section.as_array().unwrap();
        let tags: Vec<_> = blocks.iter().map(|block| block["_tag"].clone()).collect();
        assert!(tags.contains(&json!("banner")));
        let listing = blocks
            .iter()
            .find(|block| block["_tag"] == "listing")
            .unwrap();
        assert_eq!(listing["entries"][0]["row"]["label"], "pr-board");
        let heading = blocks
            .iter()
            .find(|block| block["_tag"] == "section")
            .unwrap();
        assert_eq!(heading["count"], "1 · read Dec 5, 14:10");
    }

    #[test]
    fn the_list_groups_an_extension_by_what_its_manifest_was_read_to_add() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:web"), loaded("mozaic:git")]}),
        );
        folded.fold(
            "shows-read",
            json!({"pkg": "mozaic:web", "panels": 1, "promptLine": 0, "rail": 0, "palette": 0}),
        );
        let here =
            json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}});
        let section = folded.ask("section", here);
        let blocks = section.as_array().unwrap();
        let listing = blocks
            .iter()
            .find(|block| block["_tag"] == "listing")
            .unwrap();
        let groups: Vec<_> = listing["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| (entry["row"]["label"].clone(), entry["group"].clone()))
            .collect();
        assert_eq!(
            groups,
            [
                (json!("web"), json!("Panels")),
                (json!("git"), json!("Behind the scenes")),
            ]
        );
    }

    #[test]
    fn the_app_shows_how_they_fit_together_until_an_extension_is_shown_beside_the_list() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git")]}),
        );
        let detail = |folded: &Folded<Catalog>| {
            let here = json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}});
            let section = folded.ask("section", here);
            let blocks = section.as_array().unwrap();
            let split = blocks
                .iter()
                .position(|block| block["_tag"] == "split")
                .unwrap();
            (blocks[split]["chosen"].clone(), blocks[split + 1].clone())
        };
        let (chosen, overview) = detail(&folded);
        assert_eq!(
            (chosen, overview["value"].clone()),
            (json!(false), json!("How they fit together"))
        );
        folded.fold("shown", json!({"pkg": "mozaic:git"}));
        let (chosen, back) = detail(&folded);
        assert_eq!(
            (chosen, back["_tag"].clone(), back["label"].clone()),
            (json!(true), json!("back"), json!("All extensions"))
        );
        folded.fold("shown", json!({"pkg": "mozaic:gone"}));
        assert_eq!(detail(&folded).0, json!(false));
        folded.fold("shown", json!({"pkg": null}));
        assert_eq!(detail(&folded).0, json!(false));
    }

    #[test]
    fn a_shipped_page_follows_where_devtools_says_core_changes_go() {
        let mut folded = folded();
        folded.fold(
            "extensions-loaded",
            json!({"extensions": [loaded("mozaic:git"), loaded("mozaic:devtools")]}),
        );
        folded.fold("shown", json!({"pkg": "mozaic:git"}));
        let asked = |folded: &Folded<Catalog>| {
            let here = json!({"here": {"workspace": null, "panels": [], "chosen": null, "home": "/Users/me"}});
            let section = folded.ask("section", here);
            let header = section
                .as_array()
                .unwrap()
                .iter()
                .find(|block| block["_tag"] == "header")
                .unwrap()
                .clone();
            header["primary"]["request"].clone()
        };
        assert_eq!(asked(&folded), json!("mozaic:devtools/customize"));
        folded.fold(
            "core-changes-noted",
            json!({"checkout": "/Users/me/source/mozaic"}),
        );
        assert_eq!(asked(&folded), json!("mozaic:devtools/change-core"));
        folded.fold("core-changes-noted", json!({"checkout": null}));
        assert_eq!(asked(&folded), json!("mozaic:devtools/customize"));
    }
}
