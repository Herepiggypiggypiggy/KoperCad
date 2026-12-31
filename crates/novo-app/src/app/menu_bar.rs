//! The menu bar (docs/design/workspaces.md §5). It draws what
//! `novo_workflow::menus` lays out from the command registry; nothing in it
//! is a menu entry of its own except the list of recent projects. Wide
//! windows show the eight menus in the top bar; narrow ones fold them into
//! the mark's menu as submenus.

use eframe::egui;
use novo_workflow::commands::{self, CommandInfo};
use novo_workflow::menus::{self, MENUS, MenuItem};

use super::{Leaving, NovoApp};
use crate::actions::Action;

/// Windows at least this wide (effective points) show the menu names in
/// the top bar; the rest of the bar gives way first (see [`TopBarFit`]).
pub(super) const MENU_BAR_FROM: f32 = 1100.0;

/// How much the rest of the top bar gives up at a window width, so the menu
/// words still fit at 1366 (§5.3): the search button shrinks, the project
/// name is cut, and the switcher falls back to short names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TopBarFit {
    /// The search button's text and minimum width.
    pub(super) search: &'static str,
    pub(super) search_width: f32,
    /// Longest project name shown in the breadcrumb, in characters.
    pub(super) name_chars: usize,
    /// Which workspace buttons show their name (section 3.1).
    pub(super) segment_names: super::workspace::SegmentNames,
    /// The "What's new" pill is in the bar; below [`ICON_ONLY_BELOW`] it
    /// makes way, the Help menu still opens it.
    pub(super) whats_new_pill: bool,
}

/// Window width in points under which the top bar spends icons instead of
/// words (a 1366 x 768 screen at 200 % scaling is 683 points wide).
pub(super) const ICON_ONLY_BELOW: f32 = 760.0;

impl TopBarFit {
    pub(super) fn at(width: f32) -> TopBarFit {
        let (search, search_width) = if width >= 1700.0 {
            ("Search or run", 240.0)
        } else if width >= 1500.0 {
            ("Search", 0.0)
        } else {
            ("", 0.0)
        };
        TopBarFit {
            search,
            search_width,
            name_chars: if width >= 1700.0 { 32 } else { 14 },
            segment_names: if width >= 1300.0 {
                super::workspace::SegmentNames::All
            } else if width >= ICON_ONLY_BELOW {
                super::workspace::SegmentNames::Current
            } else {
                super::workspace::SegmentNames::None
            },
            whats_new_pill: width >= ICON_ONLY_BELOW,
        }
    }
}

/// The sentence a few export commands carry in their tooltip (what the
/// output is, what it is for).
pub(super) fn hint_for(id: &str) -> Option<&'static str> {
    Some(match id {
        "export.sheets" | "export.sheets_csv" => super::SHEETS_HINT,
        "export.assembly" => super::ASSEMBLY_HINT,
        "export.handover" => super::HANDOVER_HINT,
        "export.workpack" => super::WORKPACK_HINT,
        "export.workshop" => super::WORKSHOP_HINT,
        "export.scale_check" => super::SCALE_CHECK_HINT,
        "export.bench_packet" => super::BENCH_PACKET_HINT,
        "export.kitting" => super::KITTING_HINT,
        _ => return None,
    })
}

impl NovoApp {
    /// Whether the menus are words in the top bar this frame.
    pub(super) fn menu_bar_wide(&self) -> bool {
        self.bar_width() >= MENU_BAR_FROM
    }

    /// The window width as the top bar has to read it: Touch density makes the words, buttons and
    /// gaps about a quarter wider, so the bar drops its optional parts as if the window were
    /// narrower by that much (otherwise the Search button and Help run off the right edge). From
    /// 1500 points up the bar has room to spare at Touch density too, so it keeps the full fit
    /// there (the long Search field and the longer project name).
    ///
    /// At the 1700 edge the bar follows the layout's size class, which has a hysteresis band: the
    /// long Search field and project name do not flip back and forth while the window edge is
    /// dragged across 1700.
    pub(super) fn bar_width(&self) -> f32 {
        use super::layout_presets::{HYSTERESIS, SizeClass, WIDE_FROM};
        let width = match self.settings.density_choice() {
            novo_theme::Density::Touch if self.window_width < 1500.0 => self.window_width / 1.25,
            _ => self.window_width,
        };
        match self.size_class {
            Some(SizeClass::Wide) if (WIDE_FROM - HYSTERESIS..WIDE_FROM).contains(&width) => {
                WIDE_FROM
            }
            Some(SizeClass::Regular) if (WIDE_FROM..WIDE_FROM + HYSTERESIS).contains(&width) => {
                WIDE_FROM - 0.1
            }
            _ => width,
        }
    }

    /// F10 moves the focus to the menu bar (the first menu when the bar
    /// is words, else the mark); arrows then walk it and Enter opens one.
    /// Returns whether the key was pressed this frame.
    pub(super) fn menu_key_pressed(&self, ctx: &egui::Context) -> bool {
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F10))
    }

    /// The menu names, left to right, in the top bar.
    ///
    /// egui's menu bar takes all the width it is given, which would push
    /// the switcher and search off the bar, so it gets the width its menus
    /// measured last frame (a first guess on the first).
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui, focus: bool) {
        let rect = egui::Rect::from_min_size(
            ui.cursor().min,
            egui::vec2(self.menu_bar_width, ui.available_height()),
        );
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                for (n, menu) in MENUS.iter().enumerate() {
                    if let Some(button) = self.menu(ui, menu, focus && n == 0) {
                        left = left.min(button.left());
                        right = right.max(button.right());
                    }
                }
            });
        });
        if right > left {
            let measured = right - left + ui.spacing().item_spacing.x;
            if (measured - self.menu_bar_width).abs() > 0.5 {
                self.menu_bar_width = measured;
                ui.ctx().request_repaint();
            }
        }
    }

    /// One menu as a button (in the bar) or a submenu (in the mark's menu).
    /// A menu with no commands is left out.
    fn menu(&mut self, ui: &mut egui::Ui, menu: &'static str, focus: bool) -> Option<egui::Rect> {
        let items = menus::drawn(menu);
        if items.is_empty() {
            return None;
        }
        // A long menu (File) scrolls instead of running off a short screen. Only a
        // menu that would not fit is wrapped, so the others lay out as before.
        let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let separators = items
            .iter()
            .filter(|i| matches!(i, MenuItem::Separator))
            .count();
        let wanted = (items.len() - separators) as f32 * row + separators as f32 * 10.0;
        let room = (ui.ctx().content_rect().height() - 80.0).max(200.0);
        let scrolls = wanted > room;
        let response = ui.menu_button(menu, |ui| {
            if scrolls {
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .show(ui, |ui| {
                        self.menu_rows(ui, &items);
                        self.addon_menu_rows(ui, menu);
                    });
            } else {
                self.menu_rows(ui, &items);
                self.addon_menu_rows(ui, menu);
            }
        });
        self.anchor(&format!("menu.{menu}"), response.response.rect, menu);
        if focus {
            response.response.request_focus();
        }
        // The menu bar draws its buttons without outlines, so the keyboard
        // focus needs its own ring: Enter opens what has it (PW-C-002).
        if response.response.has_focus() {
            ui.painter().rect_stroke(
                response.response.rect,
                egui::CornerRadius::same(6),
                ui.visuals().selection.stroke,
                egui::StrokeKind::Inside,
            );
        }
        Some(response.response.rect)
    }

    /// The rows of one menu.
    fn menu_rows(&mut self, ui: &mut egui::Ui, items: &[MenuItem]) {
        for item in items {
            match item {
                MenuItem::Separator => {
                    ui.separator();
                }
                MenuItem::Command(info) => {
                    self.command_row(ui, info);
                    if info.id == "help.learn" {
                        self.paths_menu(ui);
                    }
                }
                MenuItem::Submenu { name, items } => {
                    // The lesson steps only exist while a lesson runs;
                    // outside one they would be permanently greyed.
                    if *name == "Lesson"
                        && items.iter().all(|i| self.command_unavailable(i).is_some())
                    {
                        continue;
                    }
                    // A long submenu (View > 3D has dozens of rows) scrolls
                    // inside the window instead of running off its edge.
                    // The submenu opens level with its row, so only the room below
                    // that row is available; the scroll bar stays visible so a cut list
                    // shows that it goes on.
                    let room =
                        (ui.ctx().content_rect().bottom() - ui.cursor().top() - 12.0).max(120.0);
                    ui.menu_button(*name, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(room)
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .show(ui, |ui| {
                                for info in items {
                                    self.command_row(ui, info);
                                }
                                // File > Open > Recent is not a command of its own.
                                if *name == "Open" {
                                    self.recent_menu(ui);
                                }
                            });
                    });
                }
            }
        }
    }

    /// File > Open > Recent: the projects opened lately, newest first.
    fn recent_menu(&mut self, ui: &mut egui::Ui) {
        ui.add_enabled_ui(!self.settings.recent_projects.is_empty(), |ui| {
            ui.menu_button("Recent", |ui| {
                for path in self.settings.recent_projects.clone() {
                    if ui.button(path.display().to_string()).clicked() {
                        let ctx = ui.ctx().clone();
                        self.leave_then(&ctx, Leaving::OpenPath(path));
                        ui.close();
                    }
                }
            });
        });
    }

    /// Help > Learning paths: one row per track with `done/total`, which
    /// opens the Learn window at that track.
    fn paths_menu(&mut self, ui: &mut egui::Ui) {
        let lang = self.learn.lang;
        let drafts = self.learn.show_drafts;
        let rows: Vec<(String, String)> = self
            .learn
            .catalog
            .tracks
            .iter()
            .filter_map(|track| {
                let sum =
                    self.learn
                        .catalog
                        .track_summary(self.learn.progress(), &track.id, drafts);
                (sum.total > 0).then(|| {
                    (
                        track.id.clone(),
                        format!("{}   {}/{}", track.title(lang), sum.done, sum.total),
                    )
                })
            })
            .collect();
        let label = self.learn.say("help_paths");
        ui.add_enabled_ui(!rows.is_empty(), |ui| {
            ui.menu_button(label, |ui| {
                for (id, text) in rows {
                    if ui.button(text).clicked() {
                        self.learn.only_track = Some(id);
                        self.learn.window = true;
                        ui.close();
                    }
                }
            });
        });
    }

    /// The text of a command's row; "Next lesson" names the lesson.
    pub(super) fn command_label(&self, info: &'static CommandInfo) -> String {
        if info.id == "edit.undo" || info.id == "edit.redo" {
            // The row names the step it takes back or brings back.
            let doc = self.backend.document();
            let step = if info.id == "edit.undo" {
                doc.and_then(|d| d.undo_label())
            } else {
                doc.and_then(|d| d.redo_label())
            };
            return match step {
                Some(step) if !step.is_empty() => format!("{} {step}", info.label),
                _ => info.label.to_owned(),
            };
        }
        if info.id != "help.next_lesson" {
            return info.label.to_owned();
        }
        let Some(entry) = self.learn.offered() else {
            return self.learn.say("help_all_done");
        };
        let title = entry.lesson.title(self.learn.lang);
        let running = self.learn.running() == Some(entry.lesson.id.as_str());
        let under_way = matches!(
            self.learn.progress().standing(&entry.lesson),
            novo_learn::Standing::InProgress { .. }
        );
        let key = if running || under_way {
            "help_continue"
        } else {
            "help_next"
        };
        self.learn.say_with(key, &[("lesson", title)])
    }

    /// One command: its label, its key on the right, greyed with the
    /// reason as the tooltip when it cannot run now. A click queues it, as
    /// a key press does, and closes the menu.
    fn command_row(&mut self, ui: &mut egui::Ui, info: &'static CommandInfo) {
        let reason = self.command_unavailable(info);
        let mut button = egui::Button::new(self.command_label(info));
        if let Some(keys) = self.command_shortcut_text(ui.ctx(), info.id) {
            button = button.shortcut_text(keys);
        }
        // A switch of the 3D view shows its one value, as its button does.
        if let Some(option) = crate::app::view3d::options::ViewOption::from_command(info.id) {
            button = button.selected(self.view3d_option(option));
        }
        let response = ui.add_enabled(reason.is_none(), button);
        self.anchor(&format!("cmd.{}", info.id), response.rect, info.label);
        let response = match hint_for(info.id) {
            Some(hint) => response.on_hover_text(hint),
            None => response,
        };
        if let Some(reason) = reason {
            response.on_disabled_hover_text(reason);
        } else if response.clicked() {
            self.settings.remember_action(info.id);
            self.wb.queued.push(info.id);
            ui.close();
        }
    }

    /// Why a command cannot run now, from its needs and the shell's own
    /// rules for the action behind it.
    pub(super) fn command_unavailable(&self, info: &CommandInfo) -> Option<&'static str> {
        if let Err(reason) = commands::availability(info, &self.command_context()) {
            return Some(reason);
        }
        if !super::workbench::app_runs(info.id) {
            return Some(if self.wb.keymap.shortcut_text(info.id).is_some() {
                "Works with its key on the drawing, not from the menu yet"
            } else {
                "Not in the app yet"
            });
        }
        if matches!(
            info.id,
            "file.remove_background" | "view.background" | "view.background_place"
        ) && !self.has_background()
        {
            return Some("This page has no DXF background");
        }
        match info.id {
            "file.import_controller" if !self.addon_enabled(super::addons::CONTROLLERS_ADDON) => {
                return Some(super::addons::CONTROLLERS_NEEDED);
            }
            "export.plc_csv"
            | "export.plc_plcopen"
            | "export.plc_tia"
            | "export.plc_studio5000"
                if self.has_no_plc_cards() =>
            {
                return Some("The project has no PLC cards. Add one: Ctrl+K, add card DI16 DQ8");
            }
            "proposal.accept" if self.page_proposals().is_empty() => {
                return Some("No proposal on this page");
            }
            "proposal.accept_all" if self.all_proposals_empty() => {
                return Some("No proposals to accept");
            }
            "xref.link" if self.selected_symbol_count() != 2 => {
                return Some("Select a contact and its coil first (Shift+click)");
            }
            _ => {}
        }
        match Action::from_id(info.id) {
            Some(action) if !self.is_enabled(action) => Some("Not available now"),
            _ => None,
        }
    }

    fn has_no_plc_cards(&self) -> bool {
        self.backend
            .document()
            .is_some_and(|doc| super::plc::has_no_cards(doc.project()))
    }

    /// `text` and, in brackets, the command's key when it has one.
    pub(super) fn with_key(&self, text: &str, command: &str) -> String {
        match self.wb.keymap.shortcut_text(command) {
            Some(key) => format!("{text} ({key})"),
            None => text.to_owned(),
        }
    }

    /// The key shown beside a command: the keymap's first chord, else the
    /// action's own shortcut.
    pub(super) fn command_shortcut_text(&self, ctx: &egui::Context, id: &str) -> Option<String> {
        self.wb.keymap.shortcut_text(id).or_else(|| {
            Action::from_id(id)
                .and_then(Action::shortcut)
                .map(|s| ctx.format_shortcut(&s))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_hint_carries_the_key_the_keymap_has() {
        let dir = tempfile::tempdir().unwrap();
        let d = Drive::new(&dir.path().join("untitled"));
        assert_eq!(d.app.with_key("Live", "sim.live"), "Live (Shift+L)");
        assert_eq!(d.app.with_key("Live", "no.such"), "Live");
    }

    #[test]
    fn a_menu_pick_runs_the_command() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        // What the Cabinet row does when clicked: the id is queued, then run.
        d.app.wb.queued.push("view.cabinet");
        d.frame();
        assert_eq!(d.app.workspace(), crate::app::workspace::Workspace::Cabinet);
    }

    #[test]
    fn a_row_the_app_cannot_run_is_greyed_with_a_reason() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        for menu in MENUS {
            for (info, _) in menus::entries(menu) {
                if !super::super::workbench::app_runs(info.id) {
                    assert!(
                        d.app.command_unavailable(info).is_some(),
                        "{} is in the {menu} menu, not run by the app, and not greyed",
                        info.id
                    );
                }
            }
        }
    }

    #[test]
    fn unavailable_commands_say_why() {
        let dir = tempfile::tempdir().unwrap();
        let d = Drive::new(&dir.path().join("untitled"));
        let save = commands::get("file.save").unwrap();
        assert_eq!(d.app.command_unavailable(save), Some("No project is open"));
        let new = commands::get("file.new").unwrap();
        assert_eq!(d.app.command_unavailable(new), None);
    }

    /// Audit C-08: Paste, Accept proposal(s) and Link cross reference are
    /// greyed, with a reason, while there is nothing to act on.
    #[test]
    fn edit_and_draw_rows_with_nothing_to_act_on_are_greyed() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        for id in [
            "edit.paste",
            "proposal.accept",
            "proposal.accept_all",
            "xref.link",
        ] {
            let info = commands::get(id).unwrap();
            assert!(d.app.command_unavailable(info).is_some(), "{id}");
        }
    }
}

#[cfg(test)]
mod width_tests {
    use super::*;
    use crate::app::gate1_tests::Drive;

    /// One frame of the app in a window `width` points wide.
    fn frame_at(d: &mut Drive, width: f32) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 768.0),
            )),
            ..Default::default()
        };
        let app = &mut d.app;
        let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
    }

    #[test]
    fn the_top_bar_fits_from_1100_and_shows_words_at_1366() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        for width in [1920.0, 1600.0, 1366.0, 1280.0, 1100.0] {
            // Two frames: the first lays out, the second has the sizes.
            frame_at(&mut d, width);
            frame_at(&mut d, width);
            assert!(d.app.menu_bar_wide(), "menus are words at {width}");
            assert!(
                d.app.top_bar_gap >= 0.0,
                "the top bar overlaps by {} at {width}",
                -d.app.top_bar_gap
            );
        }
    }

    /// PW-B-202: with the menu words switched on, Search lay over the Pages button on a
    /// laptop screen. The room left must also hold the longer issue counts.
    #[test]
    fn with_menu_words_a_laptop_keeps_room_for_the_issue_counts() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.app.settings.menu_names = Some(true);
        d.app.settings.outline_pinned = Some(false);
        for width in [1366.0, 1440.0] {
            frame_at(&mut d, width);
            frame_at(&mut d, width);
            assert!(
                d.app.top_bar_gap >= 80.0,
                "{} points left of Search at {width}",
                d.app.top_bar_gap
            );
        }
    }

    #[test]
    fn the_top_bar_fits_with_the_longest_outline_button_label() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.app.outline_mode = super::super::OutlineMode::Commissioning;
        for width in [1280.0, 1100.0, 1000.0] {
            frame_at(&mut d, width);
            frame_at(&mut d, width);
            assert!(
                d.app.outline_toggle.is_some(),
                "the button is shown at {width}"
            );
            assert!(
                d.app.top_bar_gap >= 0.0,
                "the top bar overlaps by {} at {width}",
                -d.app.top_bar_gap
            );
        }
    }

    #[test]
    fn the_breadcrumb_stays_clear_of_search_in_every_workspace_with_the_example_open() {
        use super::super::workspace::Workspace;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        for workspace in [
            Workspace::Schematic,
            Workspace::Cabinet,
            Workspace::View3d,
            Workspace::Commissioning,
        ] {
            d.app.switch_workspace(workspace);
            // Unpinned, so the outline's own button is in the bar too.
            d.app.settings.outline_pinned = Some(false);
            for width in [1366.0, 1280.0, 1100.0] {
                frame_at(&mut d, width);
                frame_at(&mut d, width);
                assert!(
                    d.app.top_bar_gap >= 0.0,
                    "{workspace:?} at {width}: the top bar overlaps by {}",
                    -d.app.top_bar_gap
                );
            }
        }
    }

    #[test]
    fn the_top_bar_never_overlaps_at_the_widths_of_a_1366_laptop_at_125_150_and_200_percent() {
        use super::super::workspace::Workspace;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        for workspace in [
            Workspace::Schematic,
            Workspace::Cabinet,
            Workspace::View3d,
            Workspace::Commissioning,
        ] {
            d.app.switch_workspace(workspace);
            for width in [1093.0, 911.0, 683.0] {
                frame_at(&mut d, width);
                frame_at(&mut d, width);
                assert!(
                    d.app.top_bar_gap >= 0.0,
                    "{workspace:?} at {width}: the top bar overlaps by {}",
                    -d.app.top_bar_gap
                );
            }
        }
    }

    #[test]
    fn the_smallest_windows_draw_every_workspace_without_a_panic() {
        use super::super::workspace::Workspace;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        // The window floor, and 1366 x 768 at 200 %.
        for (w, h) in [(680.0, 320.0), (683.0, 384.0)] {
            for workspace in [
                Workspace::Schematic,
                Workspace::Cabinet,
                Workspace::View3d,
                Workspace::Reports,
                Workspace::Commissioning,
            ] {
                d.app.switch_workspace(workspace);
                for _ in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(w, h),
                        )),
                        ..Default::default()
                    };
                    let app = &mut d.app;
                    let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
                    out.textures_delta.clear();
                }
                assert!(
                    d.app.top_bar_gap >= 0.0,
                    "{workspace:?} at {w}x{h}: the top bar overlaps by {}",
                    -d.app.top_bar_gap
                );
            }
        }
    }

    #[test]
    fn below_1100_the_menus_fold_into_the_mark() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        frame_at(&mut d, 1000.0);
        frame_at(&mut d, 1000.0);
        assert!(!d.app.menu_bar_wide());
        assert!(d.app.top_bar_gap >= 0.0);
    }

    #[test]
    fn f10_focuses_the_first_menu() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.settings.menu_names = Some(true);
        frame_at(&mut d, 1366.0);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1366.0, 768.0),
            )),
            events: vec![egui::Event::Key {
                key: egui::Key::F10,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let app = &mut d.app;
        let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
        assert!(d.ctx.memory(|m| m.focused()).is_some(), "a menu has focus");
    }
}
