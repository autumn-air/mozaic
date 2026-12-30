use mozaic_reactor::Restarted;
use mozaic_wit_json::{Answer, Event};

use crate::docking::{Rails, closed, dock_key, docked_with, docked_without, opened, railed};
use crate::mozaic_canvas::{
    ArrangeLeftRail, ArrangeLeftRailReply, ArrangeRightRail, ArrangeRightRailReply,
    ArrangeSections, ArrangeSectionsReply, ArrangeTopRail, ArrangeTopRailReply, Camera,
    CameraMoved, CollapseGroup, CollapseGroupReply, CollapsePanel, CollapsePanelReply, DockPanel,
    DockPanelReply, DockPanels, DockPanelsReply, Docked, GroupCollapsed, Layout, MoveCamera,
    MoveCameraReply, PanelCollapsed, PanelPlaced, PanelScale, PanelSizing, PanelsDocked,
    PanelsPlaced, PlacePanel, PlacePanelReply, PlacePanels, PlacePanelsReply, Placed, RailEditor,
    RailEditorReply, Reactor, RememberSize, RememberSizeReply, RememberedSize, ScaleText,
    ScaleTextReply, SectionsArranged, SetKindLook, SetKindLookReply, SetKindSize, SetKindSizeReply,
    SetTabs, SetTabsReply, Settings, ShowAs, ShowAsReply, SizeEditor, SizeEditorReply, SizeKind,
    SizeRemembered, Tabs, TabsChanged, TextScaled, UndockPanel, UndockPanelReply, UseSizeForNew,
    UseSizeForNewReply, UseTextForKind, UseTextForKindReply, ViewChanged,
};

const SMALLEST: (u32, u32) = (160, 100);
const ZOOMS: std::ops::RangeInclusive<u32> = 10..=400;
const RENAMED: [(&str, &str); 1] = [("explain", "mozaic:agent/explain")];

#[derive(Default)]
pub struct Canvas;

fn renamed(keys: &[String]) -> Option<Vec<String>> {
    let now: Vec<String> = keys
        .iter()
        .map(|key| {
            RENAMED
                .iter()
                .find(|(old, _)| old == key)
                .map_or_else(|| key.clone(), |(_, new)| (*new).to_owned())
        })
        .collect();
    (now != keys).then_some(now)
}

fn too_small(w: u32, h: u32) -> Option<String> {
    (w < SMALLEST.0 || h < SMALLEST.1).then(|| {
        format!(
            "a panel is at least {} × {}, not {w} × {h}",
            SMALLEST.0, SMALLEST.1
        )
    })
}

fn resized(
    kind: &SizeKind,
    opens: Option<PanelSizing>,
    width: u32,
    height: u32,
    text: Option<u32>,
) -> Result<(), String> {
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    let sizes = crate::sizes::resized(settings.panel_sizes, kind, opens, width, height, text)?;
    mozaic_reactor::save_setting(&["panel-sizes"], &sizes)
}

fn follow_starting(kind: &SizeKind) -> Result<(), String> {
    let settings = mozaic_reactor::settings_or(Settings::defaults);
    let sizes = crate::sizes::followed(settings.panel_sizes, kind);
    mozaic_reactor::save_setting(&["panel-sizes"], &sizes)
}

fn arranged_rail(setting: &str, order: &[String], current: &[String]) -> Result<(), String> {
    mozaic_reactor::save_setting(&[setting], &crate::rails::arranged(order, current))
}

impl Reactor for Canvas {
    fn size_editor(
        &mut self,
        _event: Event<SizeEditor>,
    ) -> Result<Answer<SizeEditorReply>, String> {
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        Ok(Answer::Now(SizeEditorReply::Ok {
            value: crate::sizes::editor(&settings.panel_sizes),
        }))
    }

    fn set_kind_look(
        &mut self,
        event: Event<SetKindLook>,
    ) -> Result<Answer<SetKindLookReply>, String> {
        let SetKindLook {
            kind,
            opens,
            width,
            height,
            text,
            follow,
        } = event.payload;
        let saved = if follow == Some(true) {
            follow_starting(&kind)
        } else {
            resized(&kind, Some(opens), width, height, Some(text))
        };
        Ok(Answer::Now(match saved {
            Ok(()) => SetKindLookReply::Ok { value: () },
            Err(value) => SetKindLookReply::Err { value },
        }))
    }

    fn scale_text(&mut self, event: Event<ScaleText>) -> Result<Answer<ScaleTextReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = crate::sizes::checked_scale(payload.percent) {
            return Ok(Answer::Now(ScaleTextReply::Err { value }));
        }
        let scaled = PanelScale {
            scope: payload.scope,
            percent: payload.percent,
        };
        mozaic_reactor::emit(&stream, &TextScaled { scaled }, Some(&id))?;
        Ok(Answer::Now(ScaleTextReply::Ok { value: () }))
    }

    fn use_text_for_kind(
        &mut self,
        event: Event<UseTextForKind>,
    ) -> Result<Answer<UseTextForKindReply>, String> {
        let UseTextForKind { kind, percent } = event.payload;
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        let saved = crate::sizes::with_text(settings.panel_sizes, &kind, percent)
            .and_then(|sizes| mozaic_reactor::save_setting(&["panel-sizes"], &sizes));
        Ok(Answer::Now(match saved {
            Ok(()) => UseTextForKindReply::Ok { value: () },
            Err(value) => UseTextForKindReply::Err { value },
        }))
    }

    fn remember_size(
        &mut self,
        event: Event<RememberSize>,
    ) -> Result<Answer<RememberSizeReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = crate::sizes::checked(payload.width, payload.height) {
            return Ok(Answer::Now(RememberSizeReply::Err { value }));
        }
        let remembered = RememberedSize {
            kind: payload.kind,
            key: payload.key,
            width: payload.width,
            height: payload.height,
        };
        mozaic_reactor::emit(&stream, &SizeRemembered { remembered }, Some(&id))?;
        Ok(Answer::Now(RememberSizeReply::Ok { value: () }))
    }

    fn set_kind_size(
        &mut self,
        event: Event<SetKindSize>,
    ) -> Result<Answer<SetKindSizeReply>, String> {
        let SetKindSize {
            kind,
            opens,
            width,
            height,
        } = event.payload;
        Ok(Answer::Now(
            match resized(&kind, Some(opens), width, height, None) {
                Ok(()) => SetKindSizeReply::Ok { value: () },
                Err(value) => SetKindSizeReply::Err { value },
            },
        ))
    }

    fn use_size_for_new(
        &mut self,
        event: Event<UseSizeForNew>,
    ) -> Result<Answer<UseSizeForNewReply>, String> {
        let UseSizeForNew {
            kind,
            width,
            height,
        } = event.payload;
        Ok(Answer::Now(
            match resized(&kind, None, width, height, None) {
                Ok(()) => UseSizeForNewReply::Ok { value: () },
                Err(value) => UseSizeForNewReply::Err { value },
            },
        ))
    }

    fn rail_editor(&mut self, event: Event<RailEditor>) -> Result<Answer<RailEditorReply>, String> {
        Ok(Answer::Now(RailEditorReply::Ok {
            value: crate::rails::editor(&event.payload.rails),
        }))
    }

    fn arrange_left_rail(
        &mut self,
        event: Event<ArrangeLeftRail>,
    ) -> Result<Answer<ArrangeLeftRailReply>, String> {
        let current = mozaic_reactor::settings_or(Settings::defaults).left_rail;
        Ok(Answer::Now(
            arranged_rail("left-rail", &event.payload.order, &current).into(),
        ))
    }

    fn arrange_top_rail(
        &mut self,
        event: Event<ArrangeTopRail>,
    ) -> Result<Answer<ArrangeTopRailReply>, String> {
        let current = mozaic_reactor::settings_or(Settings::defaults).top_rail;
        Ok(Answer::Now(
            arranged_rail("top-rail", &event.payload.order, &current).into(),
        ))
    }

    fn arrange_right_rail(
        &mut self,
        event: Event<ArrangeRightRail>,
    ) -> Result<Answer<ArrangeRightRailReply>, String> {
        let current = mozaic_reactor::settings_or(Settings::defaults).right_rail;
        Ok(Answer::Now(
            arranged_rail("right-rail", &event.payload.order, &current).into(),
        ))
    }

    fn place_panel(&mut self, event: Event<PlacePanel>) -> Result<Answer<PlacePanelReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Some(value) = too_small(payload.w, payload.h) {
            return Ok(Answer::Now(PlacePanelReply::Err { value }));
        }
        let placed = PanelPlaced {
            placed: Placed {
                panel: payload.panel,
                x: payload.x,
                y: payload.y,
                w: payload.w,
                h: payload.h,
            },
        };
        mozaic_reactor::emit(&stream, &placed, Some(&id))?;
        Ok(Answer::Now(PlacePanelReply::Ok { value: () }))
    }

    fn move_camera(&mut self, event: Event<MoveCamera>) -> Result<Answer<MoveCameraReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if !ZOOMS.contains(&payload.zoom) {
            let value = format!(
                "zoom is {}–{}%, not {}%",
                ZOOMS.start(),
                ZOOMS.end(),
                payload.zoom
            );
            return Ok(Answer::Now(MoveCameraReply::Err { value }));
        }
        let moved = CameraMoved {
            camera: Camera {
                x: payload.x,
                y: payload.y,
                zoom: payload.zoom,
            },
        };
        mozaic_reactor::emit(&stream, &moved, Some(&id))?;
        Ok(Answer::Now(MoveCameraReply::Ok { value: () }))
    }

    fn set_tabs(&mut self, event: Event<SetTabs>) -> Result<Answer<SetTabsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let mut open: Vec<String> = Vec::new();
        for panel in payload.open {
            if !open.contains(&panel) {
                open.push(panel);
            }
        }
        if let Some(active) = payload
            .active
            .as_ref()
            .filter(|active| !open.contains(active))
        {
            let value = format!("`{active}` isn't an open tab");
            return Ok(Answer::Now(SetTabsReply::Err { value }));
        }
        let changed = TabsChanged {
            tabs: Tabs {
                open,
                active: payload.active,
                tiling: payload.tiling,
            },
        };
        mozaic_reactor::emit(&stream, &changed, Some(&id))?;
        Ok(Answer::Now(SetTabsReply::Ok { value: () }))
    }

    fn place_panels(
        &mut self,
        event: Event<PlacePanels>,
    ) -> Result<Answer<PlacePanelsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Some(value) = payload
            .panels
            .iter()
            .find_map(|placed| too_small(placed.w, placed.h))
        {
            return Ok(Answer::Now(PlacePanelsReply::Err { value }));
        }
        let placed = PanelsPlaced {
            panels: payload.panels,
        };
        mozaic_reactor::emit(&stream, &placed, Some(&id))?;
        Ok(Answer::Now(PlacePanelsReply::Ok { value: () }))
    }

    fn collapse_group(
        &mut self,
        event: Event<CollapseGroup>,
    ) -> Result<Answer<CollapseGroupReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if payload.group.trim().is_empty() {
            let value = "collapsing needs a group".to_owned();
            return Ok(Answer::Now(CollapseGroupReply::Err { value }));
        }
        let collapsed = GroupCollapsed {
            group: payload.group,
            collapsed: payload.collapsed,
        };
        mozaic_reactor::emit(&stream, &collapsed, Some(&id))?;
        Ok(Answer::Now(CollapseGroupReply::Ok { value: () }))
    }

    fn collapse_panel(
        &mut self,
        event: Event<CollapsePanel>,
    ) -> Result<Answer<CollapsePanelReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if payload.panel.trim().is_empty() {
            let value = "collapsing needs a panel".to_owned();
            return Ok(Answer::Now(CollapsePanelReply::Err { value }));
        }
        let collapsed = PanelCollapsed {
            panel: payload.panel,
            collapsed: payload.collapsed,
        };
        mozaic_reactor::emit(&stream, &collapsed, Some(&id))?;
        Ok(Answer::Now(CollapsePanelReply::Ok { value: () }))
    }

    fn arrange_sections(
        &mut self,
        event: Event<ArrangeSections>,
    ) -> Result<Answer<ArrangeSectionsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Some(sections) = &payload.sections {
            let mut seen = std::collections::BTreeSet::new();
            if let Some(odd) = sections
                .iter()
                .find(|section| section.trim().is_empty() || !seen.insert(section.as_str()))
            {
                let value = format!("a sidebar can't hold `{odd}` there");
                return Ok(Answer::Now(ArrangeSectionsReply::Err { value }));
            }
        }
        let arranged = SectionsArranged {
            sections: payload.sections,
        };
        mozaic_reactor::emit(&stream, &arranged, Some(&id))?;
        Ok(Answer::Now(ArrangeSectionsReply::Ok { value: () }))
    }

    fn dock_panels(&mut self, event: Event<DockPanels>) -> Result<Answer<DockPanelsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let mut seen = std::collections::BTreeSet::new();
        if let Some(odd) = payload
            .panels
            .iter()
            .find(|docked| docked.panel.trim().is_empty() || !seen.insert(docked.panel.as_str()))
        {
            let value = format!("a sidebar can't hold `{}` there", odd.panel);
            return Ok(Answer::Now(DockPanelsReply::Err { value }));
        }
        let docked = PanelsDocked {
            panels: payload.panels,
        };
        mozaic_reactor::emit(&stream, &docked, Some(&id))?;
        Ok(Answer::Now(DockPanelsReply::Ok { value: () }))
    }

    fn dock_panel(&mut self, event: Event<DockPanel>) -> Result<Answer<DockPanelReply>, String> {
        let Event {
            id,
            stream,
            payload: DockPanel { panel, kind, side },
            ..
        } = event;
        if panel.trim().is_empty() || kind.trim().is_empty() {
            let value = "name the panel and its kind, from the panel list".to_owned();
            return Ok(Answer::Now(DockPanelReply::Err { value }));
        }
        let docked = mozaic_reactor::query(&stream, &Docked {})?.panels;
        let panels = docked_with(docked, &panel, &kind);
        mozaic_reactor::emit(&stream, &PanelsDocked { panels }, Some(&id))?;
        let key = dock_key(&panel);
        let sections = mozaic_reactor::query(&stream, &Layout {})?.sections;
        let arranged = SectionsArranged {
            sections: Some(opened(sections, &key)),
        };
        mozaic_reactor::emit(&stream, &arranged, Some(&id))?;
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        let before = Rails {
            left: settings.left_rail,
            top: settings.top_rail,
            right: settings.right_rail,
        };
        let after = railed(before.clone(), &key, &side);
        for (setting, was, now) in [
            ("left-rail", &before.left, &after.left),
            ("top-rail", &before.top, &after.top),
            ("right-rail", &before.right, &after.right),
        ] {
            if was != now {
                mozaic_reactor::save_setting(&[setting], now)?;
            }
        }
        Ok(Answer::Now(DockPanelReply::Ok { value: () }))
    }

    fn undock_panel(
        &mut self,
        event: Event<UndockPanel>,
    ) -> Result<Answer<UndockPanelReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let docked = mozaic_reactor::query(&stream, &Docked {})?.panels;
        if !docked.iter().any(|each| each.panel == payload.panel) {
            let value = format!("`{}` isn't docked", payload.panel);
            return Ok(Answer::Now(UndockPanelReply::Err { value }));
        }
        let panels = docked_without(docked, &payload.panel);
        mozaic_reactor::emit(&stream, &PanelsDocked { panels }, Some(&id))?;
        let sections = mozaic_reactor::query(&stream, &Layout {})?.sections;
        let arranged = SectionsArranged {
            sections: Some(closed(sections, &dock_key(&payload.panel))),
        };
        mozaic_reactor::emit(&stream, &arranged, Some(&id))?;
        Ok(Answer::Now(UndockPanelReply::Ok { value: () }))
    }

    fn show_as(&mut self, event: Event<ShowAs>) -> Result<Answer<ShowAsReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let changed = ViewChanged { view: payload.view };
        mozaic_reactor::emit(&stream, &changed, Some(&id))?;
        Ok(Answer::Now(ShowAsReply::Ok { value: () }))
    }
}

impl Restarted for Canvas {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        let settings = mozaic_reactor::settings_or(Settings::defaults);
        let rails = [
            ("hidden-apps", &settings.hidden_apps),
            ("left-rail", &settings.left_rail),
            ("top-rail", &settings.top_rail),
            ("right-rail", &settings.right_rail),
        ];
        for (key, keys) in rails {
            if let Some(now) = renamed(keys)
                && let Err(reason) = mozaic_reactor::save_setting(&[key], &now)
            {
                eprintln!("renaming old names in {key}: {reason}");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::renamed;
    use crate::mozaic_canvas::{BracketColors, CodeColors, LinkOpening, PanelOpening, Settings};

    #[test]
    fn code_is_in_full_color_brackets_by_depth_and_a_link_asks_where_it_opens() {
        let settings = Settings::defaults();
        assert_eq!(settings.code_colors, CodeColors::Full);
        assert_eq!(settings.bracket_colors, BracketColors::ByDepth);
        assert_eq!(settings.links_you_click, LinkOpening::Ask);
    }

    #[test]
    fn panels_open_the_way_each_kind_always_did_but_definitions_and_references_peek() {
        let opening = Settings::defaults().opening_panels;
        assert_eq!(opening.files, PanelOpening::Replace);
        assert_eq!(opening.definitions, PanelOpening::Peek);
        assert_eq!(opening.references, PanelOpening::Peek);
        assert_eq!(opening.sketches, PanelOpening::Beside);
        assert_eq!(opening.web_pages, PanelOpening::Beside);
    }

    #[test]
    fn an_old_rail_name_is_saved_as_todays() {
        let keys = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            renamed(&keys(&["palette", "explain", "mozaic:attention/inbox"])),
            Some(keys(&[
                "palette",
                "mozaic:agent/explain",
                "mozaic:attention/inbox"
            ]))
        );
        assert_eq!(renamed(&keys(&["palette", "mozaic:agent/explain"])), None);
    }
}
