//! Workspaces (docs/design/workspaces.md): what the canvas area shows and
//! which panels are home there. One is current; each remembers its own
//! panels, so leaving the Cabinet and coming back finds the drawer and the
//! outline as they were.

use eframe::egui;

use super::workbench::Drawer;
use super::{NovoApp, OutlineMode};

/// The places the window can be in. Schematic and Cabinet are built; the
/// others have their switcher chip now (disabled, saying why) and gain
/// their content in later steps of the design's plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Workspace {
    #[default]
    Schematic,
    Cabinet,
    View3d,
    Reports,
    Commissioning,
}

impl Workspace {
    /// In switcher order (Ctrl+1 to Ctrl+5 once the keys move).
    pub(crate) const ALL: [Workspace; 5] = [
        Workspace::Schematic,
        Workspace::Cabinet,
        Workspace::View3d,
        Workspace::Reports,
        Workspace::Commissioning,
    ];

    /// Stable id, kept in the settings file.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Workspace::Schematic => "schematic",
            Workspace::Cabinet => "cabinet",
            Workspace::View3d => "3d",
            Workspace::Reports => "reports",
            Workspace::Commissioning => "commissioning",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Workspace> {
        Workspace::ALL.into_iter().find(|w| w.id() == id)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Workspace::Schematic => "Schematic",
            Workspace::Cabinet => "Cabinet",
            Workspace::View3d => "3D",
            Workspace::Reports => "Reports",
            Workspace::Commissioning => "Commissioning",
        }
    }

    /// The command that opens it (`view.cabinet`), as the menu and the
    /// switcher run it.
    pub(crate) fn command(self) -> &'static str {
        match self {
            Workspace::Schematic => "view.schematic",
            Workspace::Cabinet => "view.cabinet",
            Workspace::View3d => "view.3d",
            Workspace::Reports => "view.reports",
            Workspace::Commissioning => "view.commissioning",
        }
    }

    /// Whether the workspace has any content yet.
    fn is_built(self) -> bool {
        matches!(
            self,
            Workspace::Schematic
                | Workspace::Cabinet
                | Workspace::View3d
                | Workspace::Reports
                | Workspace::Commissioning
        )
    }
}

pub(super) fn outline_mode_id(mode: OutlineMode) -> &'static str {
    match mode {
        OutlineMode::Pages => "pages",
        OutlineMode::Issues => "issues",
        OutlineMode::Changes => "changes",
        OutlineMode::Commissioning => "commissioning",
    }
}

pub(super) fn outline_mode_from_id(id: &str) -> OutlineMode {
    match id {
        "issues" => OutlineMode::Issues,
        "changes" => OutlineMode::Changes,
        "commissioning" => OutlineMode::Commissioning,
        _ => OutlineMode::Pages,
    }
}

pub(super) fn drawer_id(drawer: Drawer) -> &'static str {
    match drawer {
        Drawer::Terminals => "terminals",
        Drawer::Cables => "cables",
        Drawer::Devices => "devices",
    }
}

pub(super) fn drawer_from_id(id: &str) -> Option<Drawer> {
    match id {
        "terminals" => Some(Drawer::Terminals),
        "cables" => Some(Drawer::Cables),
        "devices" => Some(Drawer::Devices),
        _ => None,
    }
}

impl NovoApp {
    /// The workspace on screen.
    pub(crate) fn workspace(&self) -> Workspace {
        self.workspace
    }

    /// Why `workspace` cannot be opened now, or `None` when it can. The
    /// switcher shows the reason as the tooltip of its disabled chip.
    pub(crate) fn workspace_unavailable(&self, workspace: Workspace) -> Option<&'static str> {
        match workspace {
            Workspace::Schematic => None,
            Workspace::Cabinet if !self.is_open() => Some("Open a project first"),
            Workspace::Cabinet => None,
            Workspace::Reports if !self.is_open() => Some("Open a project first"),
            Workspace::Reports => None,
            Workspace::View3d if !self.is_open() => Some("Open a project first"),
            Workspace::View3d => None,
            Workspace::Commissioning if !self.is_open() => Some("Open a project first"),
            Workspace::Commissioning => None,
        }
    }

    /// Leaves the current workspace, keeping its panels as they are, and
    /// shows `workspace` with the panels it was left with. Does nothing for
    /// the current one or one that is unavailable.
    pub(crate) fn switch_workspace(&mut self, workspace: Workspace) {
        if workspace == self.workspace || !workspace.is_built() {
            return;
        }
        if let Some(reason) = self.workspace_unavailable(workspace) {
            // A key or the command field gave no sign why nothing happened.
            self.message(super::Level::Info, reason);
            return;
        }
        if self.split.active() {
            if super::split::splittable(workspace) {
                self.go_to_in_split(workspace);
                return;
            }
            self.end_split();
        }
        let left_commissioning = self.workspace == Workspace::Commissioning;
        // A warning or an error is about the work done where it was raised; it
        // does not follow the person to the next workspace (it stays in the
        // log). Info toasts and the file toast of an export fade on their own.
        for m in &mut self.messages {
            if m.level != super::Level::Info {
                m.dismissed = true;
            }
        }
        // The live view draws over the schematic, the plate and the 3D view, and
        // stays on between them; elsewhere it does not wait switched on for the
        // next visit.
        if !matches!(
            workspace,
            Workspace::Schematic | Workspace::Cabinet | Workspace::View3d
        ) {
            self.wb.live.leave();
        }
        self.store_layout();
        self.workspace = workspace;
        self.settings.last_workspace = workspace.id().to_owned();
        self.slot = self.slot_for(workspace);
        self.settings.last_slot = self.slot.id().to_owned();
        let layout = self.layout_of(self.slot);
        self.apply_layout(&layout);
        // Commissioning is the schematic page, read-only, with the
        // commissioning panel (design section 3.5): the mode goes on and
        // off with the workspace.
        if workspace == Workspace::Commissioning {
            self.enter_commissioning();
        } else if left_commissioning {
            self.leave_commissioning();
        }
        // The selection travels (§6): a row picked in Reports opens the
        // drawing on its page with the device selected.
        if workspace == Workspace::Schematic
            && let Some(place) = self.wb.jump.pending
            && Some(place.page) != self.current_page
        {
            self.show_page(place.page);
            self.wb.jump.pending = Some(place);
        }
    }

    /// After the last project opened: back to the workspace it was left in,
    /// when that is available.
    pub(super) fn restore_workspace_at_start(&mut self) {
        if let Some(slot) = super::layout_presets::Slot::from_id(&self.settings.last_slot)
            && slot.workspace() == Workspace::Schematic
        {
            self.schematic_slot = slot;
        }
        if let Some(last) = Workspace::from_id(&self.settings.last_workspace)
            && self.workspace_unavailable(last).is_none()
        {
            self.switch_workspace(last);
        }
        self.land_on_cabinet_when_only_cabinet();
        self.restore_split();
    }

    /// A project that holds a cabinet and no schematic page opens in Cabinet
    /// (the project tree's landing rule), not on an empty schematic.
    pub(super) fn land_on_cabinet_when_only_cabinet(&mut self) {
        if self.workspace != Workspace::Schematic {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let tree = super::project_tree::build(doc.project());
        let Some((_, super::project_tree::Open::Cabinet { structure, .. })) = tree.landing(None)
        else {
            return;
        };
        let item = super::outline::tree::CabinetItem::Cabinet;
        self.open_cabinet_item(structure, &item);
    }

    /// The segment in the top bar (docs/design/visual-redesign.md section 3.1): one icon
    /// button per workspace in a single track. The current one is on the accent
    /// wash and shows its name; `names` says whether the others do too. A button
    /// that cannot open yet stays visible and says why on hover. Every button
    /// carries the full name for the accessibility tree and the QA harness, shown
    /// or not.
    pub(super) fn workspace_switcher(
        &mut self,
        ui: &mut egui::Ui,
        names: SegmentNames,
    ) -> Option<Workspace> {
        let pal = crate::theme::ui_palette();
        let mut picked = None;
        let height = super::top_bar::TILE_HEIGHT;
        // The track behind the five buttons.
        let track = ui.painter().add(egui::Shape::Noop);
        let start = ui.cursor().min;
        let mut right = start.x;
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.add_space(2.0);
        // The five workspaces, then Learn: a place of its own that takes the
        // whole window but is not one of the workspaces (it has no panels).
        // Six icons instead of five: a little narrower, so the bar still fits at 683 points.
        let icon_width = 30.0;
        let chips = Workspace::ALL.map(Some).into_iter().chain([None]);
        // With every name shown, all tiles share the width of the longest name
        // plus a margin, so Commissioning does not dwarf the others.
        let equal_width = (names == SegmentNames::All).then(|| {
            let font = egui::FontId::proportional(11.5);
            let widest = chips
                .clone()
                .map(|chip| {
                    let text =
                        chip.map_or_else(|| self.learn.say("learn"), |w| w.label().to_owned());
                    ui.painter()
                        .layout_no_wrap(text, font.clone(), pal.text_secondary)
                        .size()
                        .x
                })
                .fold(0.0_f32, f32::max);
            equal_tile_width(widest, self.bar_width())
        });
        for chip in chips {
            let reason = chip.and_then(|w| self.workspace_unavailable(w));
            let current = match chip {
                Some(w) => w == self.workspace && !self.learn.window,
                None => self.learn.window,
            };
            let show_name = match names {
                SegmentNames::All => true,
                SegmentNames::Current => current,
                SegmentNames::None => false,
            };
            let label_text = chip.map_or_else(|| self.learn.say("learn"), |w| w.label().to_owned());
            let label = label_text.as_str();
            let font = egui::FontId::proportional(11.5);
            let color = if reason.is_some() {
                pal.text_tertiary
            } else if current {
                pal.text_strong
            } else {
                pal.text_secondary
            };
            let galley =
                show_name.then(|| ui.painter().layout_no_wrap(label.to_owned(), font, color));
            let width = equal_width.unwrap_or_else(|| {
                galley
                    .as_ref()
                    .map_or(icon_width, |g| (g.size().x + 10.0).max(44.0))
            });
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(width, height),
                if reason.is_none() {
                    egui::Sense::click_and_drag()
                } else {
                    egui::Sense::hover()
                },
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    reason.is_none(),
                    current,
                    label,
                )
            });
            let rounding = egui::CornerRadius::same(8);
            if current {
                ui.painter().rect_filled(rect, rounding, pal.accent_wash);
            } else if reason.is_none() && response.hovered() {
                ui.painter().rect_filled(rect, rounding, pal.hover);
            }
            if current {
                // The active tile is also marked by a bar under it, not by colour alone.
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(rect.left() + 8.0, rect.bottom() - 3.0),
                        egui::vec2(rect.width() - 16.0, 2.0),
                    ),
                    1.0,
                    pal.accent,
                );
            }
            if response.has_focus() {
                ui.painter().rect_stroke(
                    rect,
                    rounding,
                    egui::Stroke::new(if pal.high_contrast { 2.5 } else { 2.0 }, pal.accent),
                    egui::StrokeKind::Inside,
                );
            }
            chip.map_or(
                novo_theme::presentation::Glyph::Phosphor(novo_theme::icons::GRADUATION_CAP),
                |w| w.glyph(),
            )
            .paint(
                ui.painter(),
                egui::Rect::from_center_size(
                    egui::pos2(
                        rect.center().x,
                        rect.top() + if galley.is_some() { 15.0 } else { height / 2.0 },
                    ),
                    egui::Vec2::splat(22.0),
                ),
                if current { pal.accent } else { color },
            );
            if let Some(galley) = galley {
                ui.painter().galley(
                    egui::pos2(
                        rect.center().x - galley.size().x / 2.0,
                        rect.bottom() - galley.size().y - 5.0,
                    ),
                    galley,
                    color,
                );
            }
            right = rect.right();
            // Dragged onto the work area, a view splits it (app/split).
            if let Some(w) = chip.filter(|w| super::split::splittable(*w))
                && reason.is_none()
            {
                if response.drag_started_by(egui::PointerButton::Primary) {
                    self.split.dragging = Some(w);
                }
                response.context_menu(|ui| {
                    if ui.button("Open to the right").clicked() {
                        self.open_in_split(w, None, super::split::layout::Zone::Right);
                        ui.close();
                    }
                    if ui.button("Open below").clicked() {
                        self.open_in_split(w, None, super::split::layout::Zone::Bottom);
                        ui.close();
                    }
                });
            }
            if response.clicked() {
                match chip {
                    Some(w) => {
                        // Leaving Learn for a workspace.
                        if self.learn.window {
                            self.close_learn_space();
                        }
                        picked = Some(w);
                    }
                    None => {
                        if self.learn.window {
                            self.close_learn_space();
                        } else {
                            self.learn.window = true;
                        }
                    }
                }
            }
            let (anchor, name) = match chip {
                Some(Workspace::Schematic) => ("switcher.schematic", "Schematic chip"),
                Some(Workspace::Cabinet) => ("switcher.cabinet", "Cabinet chip"),
                Some(Workspace::View3d) => ("switcher.view3d", "3D chip"),
                Some(Workspace::Reports) => ("switcher.reports", "Reports chip"),
                Some(Workspace::Commissioning) => ("switcher.commissioning", "Commissioning chip"),
                None => ("switcher.learn", "Learn chip"),
            };
            self.anchor(anchor, response.rect, name);
            let command = chip.map_or("help.learn", Workspace::command);
            let mut tip = crate::app::tips::rich(&self.wb.keymap, label, command);
            if let Some(reason) = reason {
                tip = tip.note(reason);
            }
            tip.show(response);
        }
        ui.add_space(2.0);
        let outer = egui::Rect::from_min_max(
            egui::pos2(start.x, ui.cursor().top()),
            egui::pos2(right + 2.0, ui.cursor().top() + height),
        );
        ui.painter().set(
            track,
            egui::Shape::rect_filled(outer, egui::CornerRadius::same(8), pal.control),
        );
        picked
    }
}

/// The width every workspace tile shares when all names show: the longest name plus a margin that is
/// roomy where the bar has space (1500 points and up) and tight at 1366, where the menu words need it.
pub(super) fn equal_tile_width(widest_name: f32, bar_width: f32) -> f32 {
    let margin = if bar_width >= 1500.0 { 20.0 } else { 4.0 };
    (widest_name + margin).max(56.0)
}

/// Which workspace buttons show their name (the current one always does, except
/// when there is no room at all).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SegmentNames {
    /// Every name: from 1500 points.
    All,
    /// Only the current one: 1100 to 1500.
    Current,
    /// Icons only: under 760 points.
    None,
}

impl Workspace {
    /// The icon of the workspace's button.
    pub(crate) fn glyph(self) -> novo_theme::presentation::Glyph {
        use novo_theme::presentation::Glyph;
        match self {
            Workspace::Schematic => Glyph::Drawn(&novo_theme::drawn::SCHEMATIC),
            Workspace::Cabinet => Glyph::Drawn(&novo_theme::drawn::CABINET),
            Workspace::View3d => Glyph::Phosphor(novo_theme::icons::CUBE),
            Workspace::Reports => Glyph::Drawn(&novo_theme::drawn::REPORT),
            Workspace::Commissioning => Glyph::Phosphor(novo_theme::icons::CLIPBOARD_TEXT),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn tiles_share_one_width_with_more_margin_on_a_wide_bar() {
        assert_eq!(equal_tile_width(83.0, 1920.0), 103.0);
        assert_eq!(equal_tile_width(83.0, 1500.0), 103.0);
        assert_eq!(equal_tile_width(83.0, 1499.0), 87.0);
        assert_eq!(equal_tile_width(83.0, 1366.0), 87.0);
        assert!(equal_tile_width(10.0, 1366.0) >= 56.0);
    }

    #[test]
    fn ids_round_trip() {
        for w in Workspace::ALL {
            assert_eq!(Workspace::from_id(w.id()), Some(w));
        }
        assert_eq!(Workspace::from_id("nope"), None);
    }

    #[test]
    fn the_3d_workspace_opens_without_a_plate_for_its_empty_state() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let w = Workspace::View3d;
        assert!(d.app.workspace_unavailable(w).is_none());
        d.app.switch_workspace(w);
        assert_eq!(d.app.workspace(), Workspace::View3d);
        assert!(d.app.workspace_unavailable(Workspace::Cabinet).is_none());
    }

    #[test]
    fn commissioning_is_a_workspace_that_turns_the_mode_on_and_off() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(
            d.app
                .workspace_unavailable(Workspace::Commissioning)
                .is_none()
        );
        d.app.switch_workspace(Workspace::Commissioning);
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Commissioning);
        assert!(d.app.commissioning_locks_edits());
        d.app.switch_workspace(Workspace::Schematic);
        d.frame();
        assert!(!d.app.commissioning_locks_edits());
        assert!(d.app.wb.modes.commissioning.is_none());
    }

    /// PC2-175: Shift+L did nothing in Commissioning; it opens the schematic with Live on.
    #[test]
    fn shift_l_in_commissioning_shows_live_on_the_schematic() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.switch_workspace(Workspace::Commissioning);
        d.frame();
        d.key(egui::Key::L, egui::Modifiers::SHIFT);
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Schematic);
        assert!(d.app.wb.live.on);
    }

    #[test]
    fn commissioning_survives_jumps_a_new_project_and_stays_locked() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.switch_workspace(Workspace::Commissioning);
        d.frame();
        // A jump from the panel shows a page without leaving.
        let page = d.app.current_page.expect("a page");
        d.app.show_page(page);
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Commissioning);
        assert!(d.app.wb.modes.commissioning.is_some());
        // A new project drops the store; the workspace loads it again and
        // the lock never lets go.
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Commissioning);
        assert!(d.app.wb.modes.commissioning.is_some());
        assert!(d.app.commissioning_locks_edits());
        // Another outline tab leaves the workspace and unlocks.
        d.app.outline_mode = OutlineMode::Pages;
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Schematic);
        assert!(!d.app.commissioning_locks_edits());
        // Closing the project leaves it too.
        d.app.switch_workspace(Workspace::Commissioning);
        d.frame();
        d.app.run(&ctx, Action::CloseProject);
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Schematic);
    }

    #[test]
    fn the_factory_builder_opens_from_the_commissioning_view() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.switch_workspace(Workspace::Commissioning);
        d.frame();
        d.app.show_or_toggle_site_builder();
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Schematic);
        assert!(d.app.wb.engineering.site_builder.is_some());
        // Left open and hidden behind another view, asking again shows it instead of closing it.
        d.app.switch_workspace(Workspace::Commissioning);
        d.frame();
        d.app.show_or_toggle_site_builder();
        d.frame();
        assert!(d.app.wb.engineering.site_builder.is_some());
        d.app.show_or_toggle_site_builder();
        assert!(d.app.wb.engineering.site_builder.is_none());
    }

    #[test]
    fn an_error_toast_does_not_follow_the_person_to_another_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.message(
            crate::app::Level::Error,
            "Cannot rename -T2: both symbols are main functions",
        );
        d.app
            .message(crate::app::Level::Warning, "A warning about the drawing");
        d.app
            .message(crate::app::Level::Info, "Placed Motor starter DOL");
        assert!(d.app.messages.iter().all(|m| !m.dismissed));
        d.app.run(&ctx, Action::ShowCabinet);
        d.frame();
        let up = |level| {
            d.app
                .messages
                .iter()
                .any(|m| m.level == level && !m.dismissed)
        };
        assert!(
            !up(crate::app::Level::Error),
            "the error left with the schematic"
        );
        assert!(!up(crate::app::Level::Warning));
        assert!(
            up(crate::app::Level::Info),
            "an info toast fades on its own"
        );
        // The log keeps them.
        assert_eq!(d.app.messages.len(), 3);
    }

    #[test]
    fn each_workspace_keeps_its_panels() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        // The schematic gets the Cables drawer and the Issues outline.
        d.app.wb.drawer = Some(Drawer::Cables);
        d.app.outline_mode = OutlineMode::Issues;
        d.app.run(&ctx, Action::ShowCabinet);
        d.frame();
        // The Cabinet starts from its default, not from the schematic's.
        assert_eq!(d.app.workspace(), Workspace::Cabinet);
        assert_eq!(d.app.wb.drawer, None);
        assert_eq!(d.app.outline_mode, OutlineMode::Pages);
        d.app.wb.drawer = Some(Drawer::Devices);
        d.app.run(&ctx, Action::ShowSchematic);
        d.frame();
        assert_eq!(d.app.wb.drawer, Some(Drawer::Cables));
        assert_eq!(d.app.outline_mode, OutlineMode::Issues);
        d.app.run(&ctx, Action::ShowCabinet);
        d.frame();
        assert_eq!(d.app.wb.drawer, Some(Drawer::Devices));
        assert_eq!(d.app.settings.last_workspace, "cabinet");
    }

    #[test]
    fn layouts_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.wb.drawer = Some(Drawer::Terminals);
        d.app.run(&ctx, Action::ShowCabinet);
        d.frame();
        let text = ron::to_string(&d.app.settings).unwrap();
        let settings: crate::settings::Settings = ron::from_str(&text).unwrap();
        let mut again = NovoApp::with_settings(
            Box::new(crate::backend::MemoryBackend::default()),
            Box::new(crate::editor_canvas::EditorCanvas::default()),
            settings,
        );
        assert_eq!(again.wb.drawer, Some(Drawer::Terminals));
        assert_eq!(again.workspace(), Workspace::Schematic);
        // No project yet, so the Cabinet is not offered back.
        again.restore_workspace_at_start();
        assert_eq!(again.workspace(), Workspace::Schematic);
    }
}
