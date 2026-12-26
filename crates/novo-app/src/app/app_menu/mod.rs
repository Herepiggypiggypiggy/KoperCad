//! The app menu (docs/design/visual-redesign.md section 5.1). The mark opens one
//! two-pane menu: the eight areas on the left, the commands of the area under the
//! pointer on the right, a search field on top that filters across all areas, and
//! About and Preferences in the footer. It reads the same registry layout as the
//! menu bar (`novo_workflow::menus`), so a command is in the bar and here or in
//! neither, and it takes its icon and short label from the presentation table of
//! `novo-theme`. The full sentence of a command is the tooltip.
//!
//! The menu words in the top bar are a setting (`Settings::show_menu_names`).

use std::collections::HashSet;

use eframe::egui;
use novo_theme::icons;
use novo_theme::presentation;
use novo_workflow::commands::CommandInfo;
use novo_workflow::menus::{self, MENUS, MenuItem};

use super::NovoApp;

/// Width of the whole menu, of the area list, in points.
const WIDTH: f32 = 640.0;
const AREAS_WIDTH: f32 = 176.0;
/// One row, in points.
const ROW: f32 = 28.0;

/// What the app menu remembers between frames.
#[derive(Default)]
pub(super) struct AppMenu {
    /// The area shown on the right (an index into [`MENUS`]).
    pub(super) area: usize,
    /// The search text; empty shows the area.
    pub(super) filter: String,
    /// The highlighted row of the right pane (arrow keys, Enter).
    pub(super) row: usize,
    /// Whether the arrow keys move in the right pane (else in the area list).
    pub(super) in_rows: bool,
    /// Groups ("3D", "Open") unfolded in the right pane.
    pub(super) expanded: HashSet<&'static str>,
    /// The popup was open last frame.
    pub(super) was_open: bool,
    /// The search field takes the focus once, in the first frame.
    fresh: bool,
    /// A button elsewhere in the bar asks for the menu at this area (an
    /// index into [`MENUS`]); the next frame opens it.
    pub(super) open_at: Option<usize>,
}

/// One line of the right pane.
#[derive(Clone, Copy)]
pub(super) enum Entry {
    Command {
        info: &'static CommandInfo,
        /// Inside an unfolded group.
        indent: bool,
    },
    /// A submenu of the area, folded or unfolded.
    Group {
        name: &'static str,
        count: usize,
        open: bool,
    },
    Separator,
    /// A big tile for one command (File pane: New, Open, Open example, Import,
    /// Export, Print). It runs the command like a row does.
    Tile {
        info: &'static CommandInfo,
    },
    /// A small heading over the rows or tiles that follow. Not selectable.
    Label(&'static str),
    /// A recent project, an index into the settings' recent list.
    Recent(usize),
}

/// The commands the File pane shows as tiles at its top, and as tiles under
/// "Move data in and out".
const FILE_TOP_TILES: [&str; 3] = ["file.new", "file.open", "file.example"];
const FILE_DATA_TILES: [&str; 3] = [
    "file.import_centre",
    "file.export_centre",
    "export.print_preview",
];
/// Recent projects the File pane lists.
pub(super) const RECENT_SHOWN: usize = 3;

/// The icon of an area, a generic one (the electrical icons belong to commands).
fn area_icon(menu: &str) -> &'static str {
    match menu {
        "File" => icons::FILE,
        "Edit" => icons::PENCIL_SIMPLE,
        "Draw" => icons::PENCIL_LINE,
        "View" => icons::EYE,
        "Check" => icons::CHECK_CIRCLE,
        "Reports" => icons::FILE_TEXT,
        "Simulate" => icons::PLAY,
        _ => icons::QUESTION,
    }
}

/// The key that, with Alt, picks an area: the first letter of its name (the
/// eight are all different).
fn mnemonic(menu: &str) -> Option<egui::Key> {
    match menu.chars().next()? {
        'F' => Some(egui::Key::F),
        'E' => Some(egui::Key::E),
        'D' => Some(egui::Key::D),
        'V' => Some(egui::Key::V),
        'C' => Some(egui::Key::C),
        'R' => Some(egui::Key::R),
        'S' => Some(egui::Key::S),
        'H' => Some(egui::Key::H),
        _ => None,
    }
}

/// The lines of one area: its commands, its submenus as groups (their rows
/// follow while unfolded), its separators.
#[cfg(test)]
pub(super) fn area_entries(menu: &str, expanded: &HashSet<&'static str>) -> Vec<Entry> {
    area_entries_with(menu, expanded, 0)
}

/// [`area_entries`] with `recent` recent projects listed in the File pane.
pub(super) fn area_entries_with(
    menu: &str,
    expanded: &HashSet<&'static str>,
    recent: usize,
) -> Vec<Entry> {
    let plain = plain_area_entries(menu, expanded);
    if menu == "File" {
        file_pane(plain, recent)
    } else {
        plain
    }
}

/// The File pane as designed (docs/design/visual-redesign.md, board "App
/// menu"): tiles for the three ways to start, the recent projects, the
/// everyday rows, then tiles for moving data in and out. Every command of the
/// plain list is still here; only its place and look change.
fn file_pane(plain: Vec<Entry>, recent: usize) -> Vec<Entry> {
    let tile_ids: Vec<&str> = FILE_TOP_TILES
        .iter()
        .chain(&FILE_DATA_TILES)
        .copied()
        .collect();
    let find = |id: &str| -> Option<&'static CommandInfo> {
        menus::drawn("File")
            .into_iter()
            .find_map(|item| match item {
                MenuItem::Command(c) if c.id == id => Some(c),
                MenuItem::Submenu { items, .. } => items.into_iter().find(|c| c.id == id),
                _ => None,
            })
    };
    let tiles = |ids: &[&str]| -> Vec<Entry> {
        ids.iter()
            .filter_map(|id| find(id))
            .map(|info| Entry::Tile { info })
            .collect()
    };
    // What the folded "Open" group no longer holds.
    let taken_from_open = menus::drawn("File")
        .into_iter()
        .find_map(|item| match item {
            MenuItem::Submenu {
                name: "Open",
                items,
            } => Some(items.iter().filter(|c| tile_ids.contains(&c.id)).count()),
            _ => None,
        })
        .unwrap_or(0);
    let mut out = tiles(&FILE_TOP_TILES);
    if recent > 0 {
        out.push(Entry::Label("Recent"));
        out.extend((0..recent).map(Entry::Recent));
    }
    out.push(Entry::Separator);
    let mut data_done = false;
    for entry in plain {
        match entry {
            Entry::Command { info, .. } if tile_ids.contains(&info.id) => continue,
            Entry::Group {
                name: "Open",
                count,
                open,
            } => out.push(Entry::Group {
                name: "Open",
                count: count.saturating_sub(taken_from_open),
                open,
            }),
            other => {
                let after_close =
                    matches!(other, Entry::Command { info, .. } if info.id == "file.close");
                out.push(other);
                if after_close {
                    out.push(Entry::Label("Move data in and out"));
                    out.extend(tiles(&FILE_DATA_TILES));
                    data_done = true;
                }
            }
        }
    }
    if !data_done {
        out.push(Entry::Label("Move data in and out"));
        out.extend(tiles(&FILE_DATA_TILES));
    }
    // A separator never leads or doubles.
    out.dedup_by(|a, b| matches!((a, b), (Entry::Separator, Entry::Separator)));
    while matches!(out.last(), Some(Entry::Separator)) {
        out.pop();
    }
    out
}

fn plain_area_entries(menu: &str, expanded: &HashSet<&'static str>) -> Vec<Entry> {
    let mut out = Vec::new();
    for item in menus::drawn(menu) {
        match item {
            MenuItem::Separator => {
                if !matches!(out.last(), None | Some(Entry::Separator)) {
                    out.push(Entry::Separator);
                }
            }
            MenuItem::Command(info) => out.push(Entry::Command {
                info,
                indent: false,
            }),
            MenuItem::Submenu { name, items } => {
                let open = expanded.contains(name);
                out.push(Entry::Group {
                    name,
                    count: items.len(),
                    open,
                });
                if open {
                    out.extend(
                        items
                            .into_iter()
                            .map(|info| Entry::Command { info, indent: true }),
                    );
                }
            }
        }
    }
    while matches!(out.last(), Some(Entry::Separator)) {
        out.pop();
    }
    out
}

/// Every command of every area whose label, short label, id or keywords hold
/// all the words of `filter`: those named by the words first, then those found
/// by a keyword or id, each group in menu order.
pub(super) fn search_entries(filter: &str) -> Vec<Entry> {
    let words: Vec<String> = filter
        .split_whitespace()
        .map(|w| w.to_lowercase())
        .collect();
    // Commands whose own name holds every word come before those found only by
    // a keyword or the id, so Enter on "pdf" runs "Export PDF".
    let mut named = Vec::new();
    let mut by_keyword = Vec::new();
    let mut seen = HashSet::new();
    // The commands of the Export and Import centres have no menu row, but a search for
    // "pdf" still finds them: they follow the menu rows, in the centre's order.
    let menu_rows = MENUS
        .iter()
        .flat_map(|menu| menus::entries(menu).into_iter().map(|(info, _)| info));
    let centre_rows = novo_workflow::centres::centre_ids().filter_map(novo_workflow::commands::get);
    // And the panes and windows whose button moved to a rail or a toolbar: "Terminals" found
    // nothing here while Ctrl+K found it.
    let moved_rows = novo_workflow::commands::COMMANDS
        .iter()
        .filter(|c| menus::moved_out(c.id));
    for info in menu_rows.chain(centre_rows).chain(moved_rows) {
        if !seen.insert(info.id) {
            continue;
        }
        let name = format!(
            "{} {}",
            info.label,
            presentation::short_label(info.id).unwrap_or("")
        )
        .to_lowercase();
        let hay = format!("{name} {} {}", info.id, info.keywords.join(" ")).to_lowercase();
        let entry = Entry::Command {
            info,
            indent: false,
        };
        if words.iter().all(|w| name.contains(w.as_str())) {
            named.push(entry);
        } else if words.iter().all(|w| hay.contains(w.as_str())) {
            by_keyword.push(entry);
        }
    }
    named.extend(by_keyword);
    named
}

/// "View > 3D": where a command sits in the menus.
fn path_of(info: &CommandInfo) -> String {
    if novo_workflow::centres::replaces_menu_row(info.id) {
        let centre = novo_workflow::centres::Centre::of(info.id);
        return match centre {
            Some(novo_workflow::centres::Centre::Import) => "File > Import",
            Some(novo_workflow::centres::Centre::Start) => "File > Templates and examples",
            Some(novo_workflow::centres::Centre::Project) => "File > Project settings",
            Some(novo_workflow::centres::Centre::Numbering) => "Edit > Numbering",
            Some(novo_workflow::centres::Centre::Parts) => "Edit > Part tools",
            _ => "File > Export",
        }
        .to_owned();
    }
    match menus::place(info) {
        Some(menus::MenuPlace {
            menu,
            submenu: Some(sub),
        }) => format!("{menu} > {sub}"),
        Some(place) => place.menu.to_owned(),
        None if menus::moved_out(info.id) => "Toolbar or side rail".to_owned(),
        None => String::new(),
    }
}

impl NovoApp {
    /// Whether the menu words are in the top bar this frame: a wide window
    /// and the setting.
    pub(super) fn menu_names_shown(&self) -> bool {
        self.menu_bar_wide() && self.settings.show_menu_names()
    }

    /// The mark, with a caret: the one button that opens the app menu. `open`
    /// opens it from the keyboard (F10).
    pub(super) fn mark(&mut self, ui: &mut egui::Ui, open: bool) {
        let pal = crate::theme::ui_palette();
        let text = egui::RichText::new(format!("{} {}", super::APP_NAME, icons::CARET_DOWN))
            .strong()
            .color(pal.text_strong);
        let button = ui.add(egui::Button::new(text).frame(false));
        // Frameless, so the keyboard focus needs its own ring: Enter opens
        // the menu from here (PW-C-002).
        if button.has_focus() {
            ui.painter().rect_stroke(
                button.rect.expand(4.0),
                egui::CornerRadius::same(6),
                ui.visuals().selection.stroke,
                egui::StrokeKind::Inside,
            );
        }
        self.anchor_response("menu.project", &button, super::APP_NAME);
        let popup_id = egui::Popup::default_response_id(&button);
        if open {
            egui::Popup::open_id(ui.ctx(), popup_id);
        }
        // The command field takes the keys once it is up (Ctrl+K over an open menu), so the
        // menu goes: otherwise its Enter ran the menu's first row, New project (RW-70).
        if self.wb.field.is_open() {
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
        let is_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        if is_open && !self.wb.shell.app_menu.was_open {
            let menu = &mut self.wb.shell.app_menu;
            menu.filter.clear();
            menu.row = 0;
            menu.in_rows = false;
            menu.fresh = true;
            self.learn_event(novo_learn::Event::Opened("menu.project".to_owned()));
        }
        self.wb.shell.app_menu.was_open = is_open;
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.app_menu_ui(ui));
        button.on_hover_text(format!("Menu ({})", "F10"));
    }

    /// The Help icon button of the top bar: the app menu at its Help area. With
    /// the menu words in the bar the Help menu is already there.
    pub(super) fn help_button(&mut self, ui: &mut egui::Ui) {
        if self.menu_names_shown() || !self.is_open() {
            return;
        }
        let response = super::top_bar::tile(ui, icons::QUESTION, Some("Help"), true);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Help"));
        self.anchor_response("help.button", &response, "Help");
        if response.on_hover_text("Help and lessons").clicked() {
            self.wb.shell.app_menu.open_at = MENUS.iter().position(|m| *m == "Help");
        }
    }

    /// The lines of the right pane now.
    fn app_menu_entries(&self) -> Vec<Entry> {
        let menu = &self.wb.shell.app_menu;
        if menu.filter.trim().is_empty() {
            area_entries_with(
                MENUS[menu.area.min(MENUS.len() - 1)],
                &menu.expanded,
                self.settings.recent_projects.len().min(RECENT_SHOWN),
            )
        } else {
            search_entries(&menu.filter)
        }
    }

    fn app_menu_ui(&mut self, ui: &mut egui::Ui) {
        let pal = crate::theme::ui_palette();
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);

        // The search field takes what is typed from the first frame.
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.wb.shell.app_menu.filter)
                .hint_text(format!("{} Search all menus", icons::MAGNIFYING_GLASS))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.wb.shell.app_menu.fresh) {
            search.request_focus();
        }
        if search.changed() {
            self.wb.shell.app_menu.row = 0;
            self.wb.shell.app_menu.in_rows = !self.wb.shell.app_menu.filter.trim().is_empty();
        }
        ui.add_space(4.0);

        let searching = !self.wb.shell.app_menu.filter.trim().is_empty();
        let entries = self.app_menu_entries();
        let runnable: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !matches!(e, Entry::Separator | Entry::Label(_)))
            .map(|(i, _)| i)
            .collect();
        self.app_menu_keys(ui.ctx(), &entries, &runnable, searching);

        let height = (ui.ctx().content_rect().height() - 190.0).clamp(220.0, 620.0);
        ui.horizontal_top(|ui| {
            // The areas.
            ui.allocate_ui_with_layout(
                egui::vec2(AREAS_WIDTH, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    for (n, menu) in MENUS.iter().enumerate() {
                        let current = !searching && n == self.wb.shell.app_menu.area;
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), ROW),
                            egui::Sense::click(),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::Button,
                                true,
                                current,
                                *menu,
                            )
                        });
                        if response.hovered() || response.clicked() {
                            self.wb.shell.app_menu.area = n;
                            if !self.wb.shell.app_menu.filter.is_empty() && response.clicked() {
                                self.wb.shell.app_menu.filter.clear();
                            }
                        }
                        paint_row(ui, rect, current, response.hovered());
                        let fg = if current {
                            pal.text_strong
                        } else {
                            pal.text_primary
                        };
                        ui.painter().text(
                            egui::pos2(rect.left() + 18.0, rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            area_icon(menu),
                            egui::FontId::proportional(16.0),
                            if current { pal.accent } else { fg },
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 36.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            *menu,
                            egui::TextStyle::Body.resolve(ui.style()),
                            fg,
                        );
                        if !self.menu_names_shown() {
                            self.anchor(&format!("menu.{menu}"), rect, menu);
                        }
                    }
                },
            );
            // A hairline between the panes, as tall as they are (a separator
            // would take the whole height the popup could have).
            let (line, _) = ui.allocate_exact_size(egui::vec2(1.0, height), egui::Sense::hover());
            ui.painter().rect_filled(line, 0, pal.border_subtle);
            // The commands.
            ui.allocate_ui_with_layout(
                egui::vec2(WIDTH - AREAS_WIDTH - 14.0, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if entries.is_empty() {
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new(
                                        "Nothing in the menus matches. Ctrl+K searches everything.",
                                    )
                                    .color(pal.text_secondary),
                                );
                            }
                            let mut n = 0;
                            while n < entries.len() {
                                if matches!(entries[n], Entry::Tile { .. }) {
                                    let end = (n..entries.len())
                                        .find(|&k| !matches!(entries[k], Entry::Tile { .. }))
                                        .unwrap_or(entries.len());
                                    self.app_menu_tiles(ui, &entries, n..end, &runnable);
                                    n = end;
                                    continue;
                                }
                                let highlighted = self.wb.shell.app_menu.in_rows
                                    && runnable.get(self.wb.shell.app_menu.row) == Some(&n);
                                self.app_menu_entry(ui, entries[n], n, highlighted, searching);
                                n += 1;
                            }
                        });
                },
            );
        });

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(format!("{} About", icons::INFO)).clicked() {
                self.wb.queued.push("help.about");
                ui.close();
            }
            if ui.button(format!("{} Preferences", icons::GEAR)).clicked() {
                self.wb.queued.push("app.preferences");
                ui.close();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                super::window_help::mark(ui, "Arrow keys and Enter; Alt+letter picks an area");
            });
        });
    }

    /// Arrow keys, Enter and Alt+letter while the menu is open.
    fn app_menu_keys(
        &mut self,
        ctx: &egui::Context,
        entries: &[Entry],
        runnable: &[usize],
        searching: bool,
    ) {
        let (down, up, left, right, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                // Left and right belong to the text cursor while there is text.
                !searching && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                !searching && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        });
        for (n, menu) in MENUS.iter().enumerate() {
            if let Some(key) = mnemonic(menu)
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, key))
            {
                let state = &mut self.wb.shell.app_menu;
                state.area = n;
                state.filter.clear();
                state.row = 0;
                state.in_rows = true;
            }
        }
        let state = &mut self.wb.shell.app_menu;
        let count = runnable.len();
        if state.in_rows {
            if down && count > 0 {
                state.row = (state.row + 1).min(count - 1);
            }
            if up {
                if state.row == 0 {
                    // Back to the field (search) or the areas.
                    state.in_rows = searching;
                } else {
                    state.row -= 1;
                }
            }
            if left {
                state.in_rows = false;
            }
        } else {
            if down && !searching {
                state.area = (state.area + 1).min(MENUS.len() - 1);
            }
            if up && !searching {
                state.area = state.area.saturating_sub(1);
            }
            if (right || (down && searching)) && count > 0 {
                state.in_rows = true;
                state.row = 0;
            }
        }
        if state.row >= count.max(1) {
            state.row = count.saturating_sub(1);
        }
        if enter {
            // Enter in the field runs the first result; Enter on the right pane runs the
            // highlighted row; on the areas it moves to the right pane.
            let at = if state.in_rows || searching {
                runnable
                    .get(if state.in_rows { state.row } else { 0 })
                    .copied()
            } else {
                state.in_rows = count > 0;
                state.row = 0;
                None
            };
            if let Some(entry) = at.and_then(|i| entries.get(i).copied()) {
                match entry {
                    Entry::Command { info, .. } => {
                        if self.command_unavailable(info).is_none() {
                            self.settings.remember_action(info.id);
                            self.wb.queued.push(info.id);
                            egui::Popup::close_all(ctx);
                        }
                    }
                    Entry::Group { name, .. } => {
                        let state = &mut self.wb.shell.app_menu;
                        if !state.expanded.remove(name) {
                            state.expanded.insert(name);
                        }
                    }
                    Entry::Tile { info } => {
                        if self.command_unavailable(info).is_none() {
                            self.settings.remember_action(info.id);
                            self.wb.queued.push(info.id);
                            egui::Popup::close_all(ctx);
                        }
                    }
                    Entry::Recent(i) => {
                        self.open_recent_from_menu(ctx, i);
                        egui::Popup::close_all(ctx);
                    }
                    Entry::Separator | Entry::Label(_) => {}
                }
            }
        }
    }

    /// Opens the `i`th recent project (the menu's Recent list).
    fn open_recent_from_menu(&mut self, ctx: &egui::Context, i: usize) {
        if let Some(path) = self.settings.recent_projects.get(i).cloned() {
            self.leave_then(ctx, super::Leaving::OpenPath(path));
        }
    }

    /// One line of the right pane.
    fn app_menu_entry(
        &mut self,
        ui: &mut egui::Ui,
        entry: Entry,
        _n: usize,
        highlighted: bool,
        searching: bool,
    ) {
        let pal = crate::theme::ui_palette();
        match entry {
            Entry::Separator => {
                ui.add_space(2.0);
                ui.separator();
                ui.add_space(2.0);
            }
            Entry::Label(text) => {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(text.to_uppercase())
                        .size(11.0)
                        .extra_letter_spacing(1.0)
                        .color(pal.text_secondary),
                );
                ui.add_space(2.0);
            }
            Entry::Tile { .. } => {}
            Entry::Recent(i) => {
                let Some(path) = self.settings.recent_projects.get(i).cloned() else {
                    return;
                };
                let name = path
                    .file_stem()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                let place = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        format!("Open {name}"),
                    )
                });
                paint_row(ui, rect, highlighted, response.hovered());
                ui.painter().text(
                    egui::pos2(rect.left() + 18.0, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    icons::FILE,
                    egui::FontId::proportional(16.0),
                    pal.text_secondary,
                );
                let galley = ui.painter().text(
                    egui::pos2(rect.left() + 36.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &name,
                    egui::TextStyle::Body.resolve(ui.style()),
                    pal.text_primary,
                );
                if !place.is_empty() {
                    let width = ui
                        .painter()
                        .layout_no_wrap(
                            place.clone(),
                            egui::TextStyle::Small.resolve(ui.style()),
                            pal.text_tertiary,
                        )
                        .size()
                        .x;
                    if galley.right() + 16.0 + width < rect.right() - 8.0 {
                        ui.painter().text(
                            egui::pos2(rect.right() - 8.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            place,
                            egui::TextStyle::Small.resolve(ui.style()),
                            pal.text_tertiary,
                        );
                    }
                }
                let clicked = response.clicked();
                response.on_hover_text(path.display().to_string());
                if clicked {
                    let ctx = ui.ctx().clone();
                    self.open_recent_from_menu(&ctx, i);
                    ui.close();
                }
            }
            Entry::Group { name, count, open } => {
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        format!(
                            "{name}, {count} commands, {}",
                            if open { "open" } else { "folded" }
                        ),
                    )
                });
                paint_row(ui, rect, highlighted, response.hovered());
                let chevron = if open {
                    icons::CARET_DOWN
                } else {
                    icons::CARET_RIGHT
                };
                ui.painter().text(
                    egui::pos2(rect.left() + 18.0, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    chevron,
                    egui::FontId::proportional(14.0),
                    pal.text_secondary,
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 36.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    name,
                    egui::TextStyle::Body.resolve(ui.style()),
                    pal.text_primary,
                );
                ui.painter().text(
                    egui::pos2(rect.right() - 8.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    if count == 1 {
                        "1 command".to_owned()
                    } else {
                        format!("{count} commands")
                    },
                    egui::TextStyle::Small.resolve(ui.style()),
                    pal.text_tertiary,
                );
                if response.clicked() {
                    let expanded = &mut self.wb.shell.app_menu.expanded;
                    if !expanded.remove(name) {
                        expanded.insert(name);
                    }
                }
            }
            Entry::Command { info, indent } => {
                let reason = self.command_unavailable(info);
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW),
                    if reason.is_some() {
                        egui::Sense::hover()
                    } else {
                        egui::Sense::click()
                    },
                );
                let enabled = reason.is_none();
                let accessible = presentation::short_label(info.id).unwrap_or(info.label);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, accessible)
                });
                paint_row(ui, rect, highlighted, enabled && response.hovered());
                let left = rect.left() + if indent { 18.0 } else { 0.0 };
                let color = if enabled {
                    pal.text_primary
                } else {
                    pal.text_tertiary
                };
                presentation::glyph(info.id).paint(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(left + 18.0, rect.center().y),
                        egui::Vec2::splat(16.0),
                    ),
                    if enabled { pal.text_secondary } else { color },
                );
                let short = presentation::short_label(info.id).unwrap_or(info.label);
                let label = if info.id == "help.next_lesson" {
                    self.command_label(info)
                } else {
                    short.to_owned()
                };
                let galley = ui.painter().text(
                    egui::pos2(left + 36.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &label,
                    egui::TextStyle::Body.resolve(ui.style()),
                    color,
                );
                let mut right = rect.right() - 8.0;
                if let Some(keys) = self.command_shortcut_text(ui.ctx(), info.id) {
                    let galley = ui.painter().text(
                        egui::pos2(right, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        keys,
                        egui::FontId::monospace(egui::TextStyle::Small.resolve(ui.style()).size),
                        pal.text_tertiary,
                    );
                    right = galley.left() - 10.0;
                }
                // The reason a grey row is grey, in words, when it fits.
                if let Some(reason) = reason {
                    let width = ui
                        .painter()
                        .layout_no_wrap(
                            reason.to_owned(),
                            egui::TextStyle::Small.resolve(ui.style()),
                            pal.text_tertiary,
                        )
                        .size()
                        .x;
                    if galley.right() + 16.0 + width < right {
                        ui.painter().text(
                            egui::pos2(right, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            reason,
                            egui::TextStyle::Small.resolve(ui.style()),
                            pal.text_tertiary,
                        );
                        right -= width + 10.0;
                    }
                }
                if searching {
                    let path = path_of(info);
                    if galley.right() + 16.0 < right {
                        ui.painter().text(
                            egui::pos2(right, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            path,
                            egui::TextStyle::Small.resolve(ui.style()),
                            pal.text_secondary,
                        );
                    }
                }
                if let Some(option) = crate::app::view3d::options::ViewOption::from_command(info.id)
                    && self.view3d_option(option)
                {
                    ui.painter().text(
                        egui::pos2(rect.right() - 8.0, rect.top() + 4.0),
                        egui::Align2::RIGHT_TOP,
                        icons::CHECK,
                        egui::FontId::proportional(10.0),
                        pal.accent,
                    );
                }
                self.anchor(&format!("cmd.{}", info.id), rect, info.label);
                // The tooltip carries the full sentence, then the reason it is grey.
                let mut tip = if short == info.label {
                    String::new()
                } else {
                    info.label.to_owned()
                };
                if let Some(hint) = super::menu_bar::hint_for(info.id) {
                    if !tip.is_empty() {
                        tip.push_str("\n\n");
                    }
                    tip.push_str(hint);
                }
                if let Some(reason) = reason {
                    if !tip.is_empty() {
                        tip.push_str("\n\n");
                    }
                    tip.push_str(reason);
                }
                let response = if tip.is_empty() {
                    response
                } else {
                    response.on_hover_text(tip)
                };
                if enabled && response.clicked() {
                    self.settings.remember_action(info.id);
                    self.wb.queued.push(info.id);
                    ui.close();
                }
            }
        }
    }
}

impl NovoApp {
    /// A row of big tiles (File pane). Each is a command: it runs like a row,
    /// is grey with its reason when it cannot run, and is highlighted by the
    /// arrow keys.
    fn app_menu_tiles(
        &mut self,
        ui: &mut egui::Ui,
        entries: &[Entry],
        range: std::ops::Range<usize>,
        runnable: &[usize],
    ) {
        let pal = crate::theme::ui_palette();
        let gap = 8.0;
        let count = range.len().max(1) as f32;
        let width = (ui.available_width() - gap * (count - 1.0)) / count;
        let primary = range.start == 0;
        ui.add_space(2.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for n in range {
                let Entry::Tile { info } = entries[n] else {
                    continue;
                };
                let highlighted = self.wb.shell.app_menu.in_rows
                    && runnable.get(self.wb.shell.app_menu.row) == Some(&n);
                let reason = self.command_unavailable(info);
                let enabled = reason.is_none();
                let short = presentation::short_label(info.id).unwrap_or(info.label);
                let caption = tile_caption(info.id);
                let keys = self.command_shortcut_text(ui.ctx(), info.id);
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(width, 92.0),
                    if enabled {
                        egui::Sense::click()
                    } else {
                        egui::Sense::hover()
                    },
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, short)
                });
                let radius = egui::CornerRadius::same(novo_theme::radius::SURFACE);
                let fill = if highlighted || (enabled && response.hovered()) {
                    pal.hover
                } else {
                    pal.control
                };
                ui.painter().rect_filled(rect, radius, fill);
                let stroke = if highlighted {
                    egui::Stroke::new(1.5, pal.accent)
                } else if primary && n == 0 {
                    egui::Stroke::new(1.0, pal.border_control)
                } else {
                    egui::Stroke::new(1.0, pal.border_subtle)
                };
                ui.painter()
                    .rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
                let ink = if enabled {
                    pal.accent
                } else {
                    pal.text_tertiary
                };
                presentation::glyph(info.id).paint(
                    ui.painter(),
                    egui::Rect::from_min_size(
                        rect.left_top() + egui::vec2(10.0, 8.0),
                        egui::Vec2::splat(22.0),
                    ),
                    ink,
                );
                let title = ui.painter().text(
                    egui::pos2(rect.left() + 10.0, rect.top() + 40.0),
                    egui::Align2::LEFT_TOP,
                    short,
                    egui::FontId::proportional(14.0),
                    if enabled {
                        pal.text_primary
                    } else {
                        pal.text_tertiary
                    },
                );
                let small = egui::TextStyle::Small.resolve(ui.style());
                let galley = ui.painter().layout(
                    keys.clone().unwrap_or_else(|| caption.to_owned()),
                    small,
                    pal.text_secondary,
                    width - 20.0,
                );
                ui.painter().galley(
                    egui::pos2(rect.left() + 10.0, title.bottom() + 2.0),
                    galley,
                    pal.text_secondary,
                );
                self.anchor(&format!("cmd.{}", info.id), rect, info.label);
                let mut tip = caption.to_owned();
                if let Some(reason) = reason {
                    tip = format!("{reason}\n\n{tip}");
                }
                let clicked = enabled && response.clicked();
                response.on_hover_text(tip);
                if clicked {
                    self.settings.remember_action(info.id);
                    self.wb.queued.push(info.id);
                    ui.close();
                }
            }
        });
    }
}

/// One line under a tile's name (or in its tooltip).
fn tile_caption(id: &str) -> &'static str {
    match id {
        "file.new" => "Name it when you save",
        "file.open" => "A project from disk",
        "file.example" => "Finished projects to look through",
        "file.import_centre" => "DXF, parts, spreadsheet",
        "file.export_centre" => "PDF, DXF, Excel, PLC, workshop pack",
        "export.print_preview" => "Plot sets and preview",
        _ => "",
    }
}

/// The background of a row: the accent wash while highlighted, the hover
/// colour under the pointer.
fn paint_row(ui: &egui::Ui, rect: egui::Rect, highlighted: bool, hovered: bool) {
    let pal = crate::theme::ui_palette();
    let rounding = egui::CornerRadius::same(4);
    if highlighted {
        ui.painter().rect_filled(rect, rounding, pal.accent_wash);
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
        ui.painter().rect_filled(bar, 1, pal.accent);
    } else if hovered {
        ui.painter().rect_filled(rect, rounding, pal.hover);
    }
}

#[cfg(test)]
mod tests;
