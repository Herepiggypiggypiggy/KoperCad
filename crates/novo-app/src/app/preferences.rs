//! The Preferences window: per-user settings that are not the project's.

use eframe::egui;
use novo_canvas::model::NoteDensity;
use novo_editor::tool::ConnectMode;

use std::time::Instant;

use super::NovoApp;
use crate::settings::{XrefFade, XrefView};

impl NovoApp {
    pub(super) fn preferences_dialog(&mut self, ctx: &egui::Context) {
        let status_bar_help = self.with_key(
            "The line at the bottom with the hint, selection, cursor and saved state. Focus mode hides it for a moment",
            "view.focus",
        );
        let references_help = self.with_key(
            "Overlap fades only the ones that sit on a wire, a symbol or text they cannot move away from. Faded fades all of them. Hidden removes them from the screen. The ones of the selected or hovered symbol stay clear, and the PDF always prints them in full. The key steps through the four",
            "view.toggle_references",
        );
        if !self.wb.shell.preferences {
            return;
        }
        let mut mode = self.settings.connect_mode();
        let mut carries = !self.settings.move_leaves_wires;
        let mut calm = self.settings.reduce_motion;
        let mut company = self.settings.company_macros.clone();
        let mut symbols = self.settings.symbol_folder.clone();
        let mut reload_symbols = false;
        let mut density = self.settings.xref_density();
        let mut show_spare = !self.settings.xref_hide_spare;
        let mut part_numbers = !self.settings.part_numbers_off;
        let mut show_pins = !self.settings.hide_pin_numbers;
        let mut xref_view = self.settings.xref_view();
        let mut xref_fade = XrefFade::from_id(&self.settings.xref_fade);
        let mut theme = self.settings.theme_choice();
        let mut ui_density = self.settings.density_choice();
        let mut high_contrast = self.settings.high_contrast();
        let mut autosave = self.settings.autosave_interval().as_secs() as u32;
        let mut dock_labels = self.settings.dock_labels();
        let mut menu_names = self.settings.show_menu_names();
        let mut ui_scale = self.settings.ui_scale_factor().to_bits();
        let mut text_floor = self.settings.text_floor_px() as u32;
        let mut light_animation = self.settings.light_animation;
        let mut tooltip_wait = self.settings.tooltip_delay().to_bits();
        let mut status_bar = !self.settings.hide_status_bar;
        let mut tools_left = self.settings.tools_left;
        let find = self.wb.shell.preferences_find.take();
        if let Some((section, frames @ 2..)) = &find {
            self.wb.shell.preferences_find = Some((section.clone(), frames - 1));
            ctx.request_repaint();
        }
        let find = find.map(|(section, _)| section);
        let mut page_3d = self.wb.shell.preferences_3d;
        let mut prefs_3d = self.settings.view3d.clone();
        let mut trackpad = self.settings.trackpad_pans;
        let on_now = super::preferences_3d::on_now(&self.view3d.controls);
        // A running lesson draws the facing wires whatever is chosen here.
        let lesson_running = self.learn.running().is_some();
        let width = novo_theme::dialog_width::MEDIUM;
        let modal = super::panel::modal_fill(
            ctx,
            "preferences",
            "Preferences",
            [width, 900.0],
            |ui| {
                let mut page = usize::from(page_3d);
                novo_theme::widgets::segmented(ui, &mut page, &["General", "3D view"]);
                page_3d = page == 1;
                ui.add_space(4.0);
                super::panel::fill_above(ui, 76.0, |ui| {
                    if page_3d {
                        super::preferences_3d::page(ui, &mut prefs_3d, &mut trackpad, &on_now);
                        return;
                    }
                    scroll_here(ui, "Connections", find.as_deref());
                    section(ui, "Connections", true);
                    ui.add_enabled_ui(!lesson_running, |ui| {
                        choice(
                            ui,
                            "Auto connections",
                            "Wires between facing free pins after you place or move a symbol.",
                            &mut mode,
                            &[
                                (ConnectMode::Draw, "Draw them"),
                                (ConnectMode::Ask, "Ask me"),
                                (ConnectMode::Never, "Never"),
                            ],
                        );
                    });
                    if lesson_running {
                        ui.weak("A lesson is running: facing wires are drawn.");
                    }
                    choice(
                        ui,
                        "Moving a symbol",
                        "Shift always does the other one.",
                        &mut carries,
                        &[(false, "Leaves its wires"), (true, "Takes its wires along")],
                    );
                    scroll_here(ui, "Appearance", find.as_deref());
                    section(ui, "Appearance", false);
                    choice(
                        ui,
                        "Theme",
                        "System follows the light or dark setting of your computer.",
                        &mut theme,
                        &[
                            (novo_theme::ThemeChoice::Dark, "Dark"),
                            (novo_theme::ThemeChoice::Light, "Light"),
                            (novo_theme::ThemeChoice::System, "System"),
                        ],
                    );
                    choice(
                        ui,
                        "Contrast",
                        "High uses pure black or white surfaces, full-strength text and outlines, and heavier lines, in the dark or the light theme.",
                        &mut high_contrast,
                        &[(false, "Standard"), (true, "High")],
                    );
                    let densities = novo_theme::Density::ALL.map(|d| (d, d.label()));
                    choice(
                        ui,
                        "Density",
                        "Compact fits more on a small screen; Touch has large controls for a tablet (the same as View > Touch layout).",
                        &mut ui_density,
                        &densities,
                    );
                    choice(
                        ui,
                        "Menu names in the top bar",
                        "Shown puts File, Edit, Draw and the other menu words next to the mark. Hidden leaves only the mark: its menu holds the same commands, and F10 opens it.",
                        &mut menu_names,
                        &[(true, "Shown"), (false, "Hidden")],
                    );
                    choice(
                        ui,
                        "Words on the tool dock",
                        "Auto shows a word beside each icon when the drawing has room. Hover always shows the name and key.",
                        &mut dock_labels,
                        &[
                            (crate::settings::DockLabels::Auto, "Auto"),
                            (crate::settings::DockLabels::Always, "Always"),
                            (crate::settings::DockLabels::Never, "Icons only"),
                        ],
                    );
                    choice(
                        ui,
                        "Schematic tools",
                        "Bottom puts Select, Place, Connect and the rest in a bar under the drawing. Left puts them in a column beside it.",
                        &mut tools_left,
                        &[(false, "Bottom"), (true, "Left")],
                    );
                    choice(
                        ui,
                        "Status bar",
                        &status_bar_help,
                        &mut status_bar,
                        &[(true, "Shown"), (false, "Hidden")],
                    );
                    choice(
                        ui,
                        "Interface size",
                        "On top of Windows scaling. Raise it if text is small on a high resolution screen; lower it on a small laptop screen.",
                        &mut ui_scale,
                        &[
                            (0.9_f32.to_bits(), "90%"),
                            (1.0_f32.to_bits(), "100%"),
                            (1.25_f32.to_bits(), "125%"),
                            (1.5_f32.to_bits(), "150%"),
                            (2.0_f32.to_bits(), "200%"),
                        ],
                    );
                    choice(
                        ui,
                        "Smallest text on the drawing",
                        "On screen only, not in the PDF. Smaller tags and numbers are enlarged to this, or left out when there is no room.",
                        &mut text_floor,
                        &[(9, "Standard"), (11, "Larger"), (13, "Largest")],
                    );
                    choice(
                        ui,
                        "Animations",
                        "Light draws fans, live flow and the 3D spin half as often, which is easier on a slow computer or on battery. Reduce motion stops them.",
                        &mut light_animation,
                        &[(false, "Smooth"), (true, "Light")],
                    );
                    choice(
                        ui,
                        "Tooltips open",
                        "How long the pointer rests on a control before its name, key and help line show.",
                        &mut tooltip_wait,
                        &[
                            (0.15_f32.to_bits(), "Quickly"),
                            (0.5_f32.to_bits(), "Normally"),
                            (1.5_f32.to_bits(), "Slowly"),
                        ],
                    );
                    scroll_here(ui, "Saving", find.as_deref());
                    section(ui, "Saving", false);
                    choice(
                        ui,
                        "Autosave every",
                        "How often changes are written to the project file and its recovery file. Shorter loses less after a crash.",
                        &mut autosave,
                        &[
                            (10, "10 s"),
                            (30, "30 s"),
                            (60, "1 min"),
                            (120, "2 min"),
                            (300, "5 min"),
                        ],
                    );
                    scroll_here(ui, "Cross references", find.as_deref());
                    section(ui, "Cross references", false);
                    choice(
                        ui,
                        "Contact table under a coil",
                        "One row per contact with its symbol, pins and page.column. Compact fits more on a busy sheet.",
                        &mut density,
                        &[
                            (NoteDensity::Full, "Full"),
                            (NoteDensity::Compact, "Compact"),
                        ],
                    );
                    choice(
                        ui,
                        "Part numbers on the drawing",
                        "Whether a part you assign to a device is written next to its tag (maker and type) so the panel builder sees it at once. A device with no choice of its own follows this; each device can turn it on or off in the Inspector, and Delete removes a selected part number.",
                        &mut part_numbers,
                        &[(true, "Write"), (false, "Leave off")],
                    );
                    choice(
                        ui,
                        "Pin numbers on symbols",
                        "The terminal numbers of a device (13/14, A1/A2) next to its connection points, as on a printed schematic. Hide them for a cleaner screen.",
                        &mut show_pins,
                        &[(true, "Show"), (false, "Hide")],
                    );
                    choice(
                        ui,
                        "Spare contacts in the table",
                        "Contacts the device has (its contacts.* properties) that no symbol draws, dim at the end of the table. Their numbers continue the EN 50005 sequence of the drawn ones; they are not read from the part.",
                        &mut show_spare,
                        &[(true, "Show"), (false, "Hide")],
                    );
                    choice(
                        ui,
                        "Cross references on screen",
                        &references_help,
                        &mut xref_view,
                        &[
                            (XrefView::Full, "Full"),
                            (XrefView::Overlap, "Overlap"),
                            (XrefView::Faded, "Faded"),
                            (XrefView::Hidden, "Hidden"),
                        ],
                    );
                    choice(
                        ui,
                        "How strongly they fade",
                        "Light is about half the opacity, medium a quarter, strong an eighth.",
                        &mut xref_fade,
                        &[
                            (XrefFade::Light, "Light"),
                            (XrefFade::Medium, "Medium"),
                            (XrefFade::Strong, "Strong"),
                        ],
                    );
                    scroll_here(ui, "Macros", find.as_deref());
                    section(ui, "Macros", false);
                    row_title(
                        ui,
                        "Company macro folder",
                        "A shared folder of macros, e.g. on a network drive. The Macros window lists it and offers newer revisions of macros a project was built from.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Choose...").clicked()
                            && let Some(dir) = crate::dialogs::FileDialog::new()
                                .set_title("Company macro folder")
                                .pick_folder()
                        {
                            company = Some(dir);
                        }
                        if company.is_some() && ui.button("Clear").clicked() {
                            company = None;
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    company
                                        .as_ref()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_else(|| "None".into()),
                                )
                                .weak(),
                            )
                            .truncate(),
                        );
                    });
                    scroll_here(ui, "Symbols", find.as_deref());
                    section(ui, "Symbols", false);
                    row_title(
                        ui,
                        "My symbol folder",
                        "Your own symbols, one .toml file each; the id inside must be the file's path below this folder without .toml (my/pump for my/pump.toml) and category is the folder it sits in (my). They appear in the insert search next to the built-in ones. A symbol placed from here is not drawn on a computer without the folder.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Choose...").clicked()
                            && let Some(dir) = crate::dialogs::FileDialog::new()
                                .set_title("My symbol folder")
                                .pick_folder()
                        {
                            symbols = Some(dir);
                        }
                        if symbols.is_some() && ui.button("Clear").clicked() {
                            symbols = None;
                        }
                        if symbols.is_some() && ui.button("Reload").clicked() {
                            reload_symbols = true;
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    symbols
                                        .as_ref()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_else(|| "None".into()),
                                )
                                .weak(),
                            )
                            .truncate(),
                        );
                    });
                    if let Some(line) = self.wb.custom_symbols.summary() {
                        ui.weak(line);
                    }
                    let problems = &self.wb.custom_symbols.problems;
                    if problems.len() > 1 {
                        ui.weak(format!("{} problems", problems.len()));
                    }
                    for problem in problems.iter().take(MAX_PROBLEM_ROWS) {
                        // "2 symbol issue(s)\n  my/x: ..." is shown as the file and its reasons.
                        let body: Vec<&str> = problem
                            .lines()
                            .filter(|l| !l.contains("symbol issue(s)"))
                            .map(str::trim)
                            .collect();
                        let first = body.first().copied().unwrap_or(problem.as_str());
                        let title = first.split(": ").next().unwrap_or("Symbol file");
                        let title: String = title
                            .chars()
                            .rev()
                            .take(60)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect();
                        super::flags::shell::inline_flag(
                            ui,
                            false,
                            false,
                            &title,
                            &body.join("\n"),
                        );
                    }
                    if problems.len() > MAX_PROBLEM_ROWS {
                        ui.weak(format!("and {} more", problems.len() - MAX_PROBLEM_ROWS));
                    }
                    scroll_here(ui, "Simulation", find.as_deref());
                    section(ui, "Simulation", false);
                    ui.checkbox(&mut calm, "Reduce motion");
                    hint(
                        ui,
                        "The live view switches states at once and shows an arrow on running motors instead of spinning them. Fans and air in the 3D view stand still.",
                    );
                });
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    novo_theme::widgets::primary_button(ui, "Done").clicked()
                })
                .inner
            },
        );
        self.wb.shell.preferences_3d = page_3d;
        self.settings.view3d = prefs_3d;
        self.settings.trackpad_pans = trackpad;
        if mode != self.settings.connect_mode() {
            self.settings.set_connect_mode(mode);
        }
        self.settings.appearance_theme = theme.id().into();
        self.settings.appearance_density = ui_density.id().into();
        self.settings.appearance_contrast = if high_contrast { "high" } else { "" }.into();
        self.settings.set_dock_labels(dock_labels);
        if menu_names != self.settings.show_menu_names() {
            self.settings.menu_names = Some(menu_names);
        }
        self.settings.hide_status_bar = !status_bar;
        self.settings.tools_left = tools_left;
        self.settings.ui_scale = (f32::from_bits(ui_scale) * 100.0).round() as u32;
        self.settings.text_floor = if text_floor > 9 { text_floor } else { 0 };
        self.settings.light_animation = light_animation;
        self.settings.tooltip_wait = match f32::from_bits(tooltip_wait) {
            w if w < 0.5 => "quick",
            w if w > 0.5 => "slow",
            _ => "",
        }
        .into();
        self.settings.xref_hide_spare = !show_spare;
        self.settings.part_numbers_off = !part_numbers;
        self.settings.hide_pin_numbers = !show_pins;
        self.settings.xref_view = xref_view.id().into();
        self.settings.xref_fade = xref_fade.id().into();
        if density != self.settings.xref_density() {
            self.settings.xref_density = density.id().into();
        }
        if autosave != self.settings.autosave_interval().as_secs() as u32 {
            self.settings.autosave_seconds = autosave;
            self.backend
                .set_autosave_interval(self.settings.autosave_interval());
            // A shorter wait takes effect now, not after the old one.
            self.next_tick = Instant::now();
        }
        self.settings.company_macros = company;
        if symbols != self.settings.symbol_folder || reload_symbols {
            self.settings.symbol_folder = symbols;
            self.wb.custom_symbols.key = None;
        }
        self.settings.move_leaves_wires = !carries;
        self.settings.reduce_motion = calm;
        if modal.inner || modal.should_close() {
            self.wb.shell.preferences = false;
        }
    }
}

/// Problem rows listed under the symbol folder; the rest are counted.
const MAX_PROBLEM_ROWS: usize = 40;

/// Scrolls the window to the section about to be drawn when `find` names it.
fn scroll_here(ui: &mut egui::Ui, title: &str, find: Option<&str>) {
    if find == Some(title) {
        ui.scroll_to_cursor(Some(egui::Align::TOP));
    }
}

/// A section: a caption-caps label, with extra space above (except the first).
pub(super) fn section(ui: &mut egui::Ui, title: &str, first: bool) {
    ui.add_space(if first { 4.0 } else { 14.0 });
    novo_theme::widgets::section_label(ui, title);
    ui.add_space(4.0);
}

fn hint(ui: &mut egui::Ui, text: &str) {
    super::window_help::add(ui.ctx(), text);
}

pub(super) fn row_title(ui: &mut egui::Ui, label: &str, text: &str) {
    // One "?" per window: the help of every setting is a paragraph behind the
    // "?" in the Preferences header; hovering the name shows the same line.
    let row = ui.label(label);
    if !text.is_empty() {
        row.on_hover_text(text);
        super::window_help::add(ui.ctx(), format!("{label}: {text}"));
    }
    ui.add_space(4.0);
}

/// One setting: its name, a line of help and the choices as a segmented
/// control.
pub(super) fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    help: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    row_title(ui, label, help);
    let mut index = options.iter().position(|(v, _)| v == value).unwrap_or(0);
    let labels: Vec<&str> = options.iter().map(|(_, l)| *l).collect();
    if novo_theme::widgets::segmented(ui, &mut index, &labels) {
        *value = options[index].0;
    }
    ui.add_space(8.0);
}

#[cfg(test)]
mod stack_tests {
    use super::super::gate1_tests::Drive;
    use crate::actions::Action;
    use eframe::egui;

    #[test]
    fn opening_preferences_closes_the_floating_enclosure_panel() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.app.sizing.panel_open = true;
        d.app.wb.queued.push("app.preferences");
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(683.0, 384.0),
                )),
                ..Default::default()
            };
            let app = &mut d.app;
            let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
            out.textures_delta.clear();
        }
        assert!(d.app.wb.shell.preferences);
        assert!(!d.app.sizing.panel_open);
    }
}

#[cfg(test)]
mod tests {
    /// The palette keeps its own list of settings: a label renamed or moved here would
    /// otherwise leave Ctrl+K opening the wrong place without a word.
    #[test]
    fn every_setting_the_palette_lists_is_in_its_section_here() {
        let source = include_str!("preferences.rs");
        let drawn = &source[..source.find("mod tests {").unwrap()];
        for (name, section) in novo_workflow::palette::preference_settings() {
            let title = format!("\"{section}\"");
            let start = drawn
                .match_indices("    scroll_here(ui,")
                .find(|(i, _)| drawn[*i..].lines().take(4).any(|l| l.contains(&title)))
                .unwrap_or_else(|| panic!("no section {section}"))
                .0;
            let body = &drawn[start + 1..];
            let body = &body[..body.find("    scroll_here(ui,").unwrap_or(body.len())];
            assert!(
                body.contains(&format!("\"{name}\"")),
                "{name} is not under {section} in Preferences"
            );
        }
    }
}
