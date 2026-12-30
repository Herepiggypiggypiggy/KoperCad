//! The Export, Import, Start, Project and Numbering centres (lane V4,
//! `docs/design/visual-redesign.md` section 6): one window each for every
//! format the program writes, every file it brings in, every template or
//! example a project can start from, the settings of the project, and the
//! numbering of wires, devices and I/O. The commands are tiles with their
//! icon and a sentence, grouped by what they are for; picking one shows what
//! it does and the one button that does it. File > Export..., File >
//! Import..., File > Templates and examples..., File > Project settings...
//! and Edit > Numbering... open them, and so do the command field and the app
//! menu search.
//!
//! Where the user finds them: those File rows and Edit > Numbering..., or
//! Ctrl+K and "export", "import", "templates", "project settings" or
//! "numbering". Every command still runs from the command field by its own
//! name.

use eframe::egui;
use novo_theme::{icons, presentation, widgets};
use novo_workflow::centres::{self, Centre, Section};
use novo_workflow::commands::{self, CommandInfo};

use super::NovoApp;

mod preview_cache;
pub(super) mod start_preview;

/// The window class of every centre (window framework v2): it replaces the
/// canvas area, never floats over the drawing, and Escape closes it.
const CLASS: super::window2::WindowClass = super::window2::WindowClass::Centre;

const TILE_HEIGHT: f32 = 64.0;
const TILE_MIN_WIDTH: f32 = 250.0;
const DETAIL_WIDTH: f32 = 280.0;
const FOOTER: f32 = 44.0;

/// The width of the right bar. The Start centre shows a preview there, so it
/// grows with the window; the others keep a fixed bar.
fn detail_width(kind: Centre, total: f32) -> f32 {
    if kind == Centre::Start {
        (total * 0.32).clamp(300.0, 640.0)
    } else {
        DETAIL_WIDTH
    }
}

/// What a centre remembers while it is open.
#[derive(Debug, Clone)]
pub(super) struct CentreWindow {
    pub kind: Centre,
    pub query: String,
    pub selected: Option<&'static str>,
    /// The search field takes the keyboard on the first frame and again after
    /// a tile is picked, so typing keeps narrowing the list.
    shown: bool,
    last_selected: Option<&'static str>,
}

impl CentreWindow {
    fn new(kind: Centre) -> Self {
        Self {
            kind,
            query: String::new(),
            selected: None,
            shown: false,
            last_selected: None,
        }
    }
}

/// The tiles that match `query`, group by group; a group with none is left
/// out. The words are matched in the label, the short label, the sentence,
/// the keywords and the group name.
pub(super) fn visible(
    kind: Centre,
    query: &str,
) -> Vec<(&'static Section, Vec<&'static CommandInfo>)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    kind.sections()
        .iter()
        .filter_map(|section| {
            let rows: Vec<&CommandInfo> = section
                .ids
                .iter()
                .filter_map(|id| commands::get(id))
                .filter(|info| {
                    let hay = format!(
                        "{} {} {} {} {}",
                        info.label,
                        presentation::short_label(info.id).unwrap_or(""),
                        centres::describe(info.id),
                        info.keywords.join(" "),
                        section.name
                    )
                    .to_lowercase();
                    words.iter().all(|w| hay.contains(w.as_str()))
                })
                .collect();
            (!rows.is_empty()).then_some((section, rows))
        })
        .collect()
}

impl NovoApp {
    /// Opens a centre with nothing picked.
    pub(super) fn open_centre(&mut self, kind: Centre) {
        // An export toast ("Open folder") would sit under the window; the
        // centre's own result line says the same.
        self.dismiss_toasts();
        self.wb.shell.centre = Some(CentreWindow::new(kind));
    }

    /// Draws the open centre in the canvas area, in place of the drawing: a
    /// back button, its title and `?`, then the tiles (window class
    /// `Centre`, readiness plan 5.3). `true` when a centre is open and was
    /// drawn, so the caller skips the canvas. Back and Escape close it.
    pub(super) fn centre_canvas(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(mut state) = self.wb.shell.centre.take() else {
            return false;
        };
        let mut run: Option<&'static str> = None;
        let mut close = false;
        let pal = crate::theme::ui_palette();
        egui::Frame::new()
            .fill(pal.panel)
            .inner_margin(egui::Margin::symmetric(24, 12))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(format!("{} Back", icons::ARROW_LEFT)).small())
                        .on_hover_text(crate::app::tips::hover(
                            ui.ctx(),
                            "Back to the drawing",
                            "edit.escape",
                        ))
                        .clicked()
                    {
                        close = true;
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(state.kind.title()).heading());
                    // The one "?" of the window, from what the body said last frame.
                    if let Some(help) = super::window_help::text(ui.ctx(), "centre") {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            super::window_help::mark(ui, &help);
                        });
                    }
                });
                ui.separator();
                let ctx = ui.ctx().clone();
                super::window_help::scope(&ctx, "centre", || {
                    self.centre_body(ui, &mut state, &mut run, &mut close);
                });
            });
        let ctx = ui.ctx().clone();
        if CLASS.esc_closes() && !close && !egui::Popup::is_any_open(&ctx) {
            close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        }
        if let Some(id) = run {
            self.wb.engineering.site_builder_full = id == "sim.factory";
            self.settings.remember_action(id);
            self.wb.queued.push(id);
        } else if !close {
            self.wb.shell.centre = Some(state);
        }
        true
    }

    fn centre_body(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut CentreWindow,
        run: &mut Option<&'static str>,
        close: &mut bool,
    ) {
        match state.kind {
            Centre::Import => super::window_help::add(
                ui.ctx(),
                "Pick what to bring in. Parts imports work without a project; the rest need one open.",
            ),
            Centre::Export => super::window_help::add(
                ui.ctx(),
                "Pick a format. Export is never blocked: the summary lists the warnings that remain.",
            ),
            _ => {}
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut state.query)
                .hint_text(state.kind.search_hint())
                .desired_width(f32::INFINITY),
        );
        if !state.shown {
            search.request_focus();
            state.shown = true;
        }
        if state.selected != state.last_selected {
            state.last_selected = state.selected;
            search.request_focus();
        }
        if search.changed()
            && let Some(sel) = state.selected
            && !visible(state.kind, &state.query)
                .iter()
                .any(|(_, rows)| rows.iter().any(|r| r.id == sel))
        {
            state.selected = None;
        }
        ui.add_space(6.0);
        let height = (ui.available_height() - FOOTER).max(120.0);
        let width = ui.available_width();
        ui.allocate_ui_with_layout(
            egui::vec2(width, height),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                // The row holds the list, a separator and the detail, with an item
                // spacing around each: counting less than they take made the
                // window a few points wider every frame.
                let gaps = 3.0 * ui.spacing().item_spacing.x + 1.0;
                let detail_width = detail_width(state.kind, width);
                let list_width = (width - detail_width - gaps).max(260.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(list_width, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("centre_tiles")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if state.kind == Centre::Start {
                                    self.start_cards(ui, state, run, height);
                                } else {
                                    self.centre_tiles(ui, state, run);
                                }
                            });
                    },
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(detail_width, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.centre_detail(ui, state),
                );
            },
        );
        ui.add_space(6.0);
        let selected_ok = state
            .selected
            .and_then(commands::get)
            .is_some_and(|info| self.command_unavailable(info).is_none());
        let latest = (state.kind == Centre::Export)
            .then(|| self.recent_outputs(1).into_iter().next())
            .flatten();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let go = ui
                .add_enabled_ui(selected_ok, |ui| {
                    widgets::primary_button(
                        ui,
                        state
                            .selected
                            .map_or(state.kind.idle_button(), |id| state.kind.button(id)),
                    )
                })
                .inner;
            if go.clicked()
                || (selected_ok
                    && !search.has_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || (selected_ok
                    && search.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                *run = state.selected;
            }
            if widgets::ghost_button(ui, "Close").clicked() {
                *close = true;
            }
            if let Some(record) = &latest {
                self.result_line(ui, record);
            }
        });
    }

    /// The line after an export: what was written, how long ago, and the
    /// buttons that open the folder or the file. It stays until the next
    /// export, also when the centre is opened again.
    fn result_line(&mut self, ui: &mut egui::Ui, record: &novo_workflow::outputs::OutputRecord) {
        let pal = crate::theme::ui_palette();
        let mut line = novo_workflow::outputs::result_line(record, super::outputs::now_secs());
        if self.output_is_stale(record) {
            line.push_str(" · project changed since");
        }
        if ui
            .add(egui::Button::new("Open folder").small())
            .on_hover_text(record.folder().display().to_string())
            .clicked()
        {
            self.open_output(record.folder());
        }
        let width = (ui.available_width() - 8.0).max(60.0);
        let mut job = egui::text::LayoutJob::simple(
            line,
            egui::TextStyle::Small.resolve(ui.style()),
            pal.text_secondary,
            width,
        );
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.label(job)
            .on_hover_text(record.path.display().to_string());
    }

    /// The last thing the selected command wrote, with its buttons.
    fn last_output_of(&mut self, ui: &mut egui::Ui, id: &str) {
        let pal = crate::theme::ui_palette();
        let Some(record) = self
            .recent_outputs(usize::MAX)
            .into_iter()
            .find(|r| r.command == id)
        else {
            return;
        };
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Last output").strong());
        ui.label(
            egui::RichText::new(novo_workflow::outputs::result_line(
                &record,
                super::outputs::now_secs(),
            ))
            .small()
            .color(pal.text_secondary),
        )
        .on_hover_text(record.path.display().to_string());
        let stale = self.output_is_stale(&record);
        if stale {
            ui.label(
                egui::RichText::new("Project changed since")
                    .small()
                    .color(pal.warning),
            );
        }
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("Open folder").small()).clicked() {
                self.open_output(record.folder());
            }
            if record.path.is_file() && ui.add(egui::Button::new("Open file").small()).clicked() {
                self.open_output(&record.path);
            }
        });
        if stale
            && let Some(info) = commands::get(id)
            && ui.add(egui::Button::new("Export again").small()).clicked()
        {
            self.settings.remember_action(info.id);
            self.wb.queued.push(info.id);
        }
    }

    /// Nothing picked in the Export centre: where output goes, and the
    /// recent outputs of this project.
    fn output_overview(&mut self, ui: &mut egui::Ui) {
        let pal = crate::theme::ui_palette();
        ui.label(egui::RichText::new("Output folder").strong());
        let chosen = self.chosen_output_folder();
        let shown = chosen
            .clone()
            .or_else(|| self.default_output_dir())
            .map_or_else(|| "Documents".to_owned(), |p| p.display().to_string());
        ui.label(
            egui::RichText::new(shown.clone())
                .small()
                .color(pal.text_secondary),
        )
        .on_hover_text(if chosen.is_some() {
            "Chosen for this project"
        } else {
            "The default: next to the project or in Documents"
        });
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("Choose...").small()).clicked()
                && let Some(dir) = crate::dialogs::FileDialog::new().pick_folder()
            {
                self.set_output_folder(Some(dir));
            }
            if chosen.is_some() && ui.add(egui::Button::new("Default").small()).clicked() {
                self.set_output_folder(None);
            }
            if ui.add(egui::Button::new("Open").small()).clicked() {
                self.open_output(&std::path::PathBuf::from(&shown));
            }
        });
        let recent = self.recent_outputs(8);
        if recent.is_empty() {
            return;
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new("Recent output").strong());
        let now = super::outputs::now_secs();
        for record in recent {
            // Name above, time below: a long file name or the "changed since"
            // tag never widens the window.
            ui.vertical(|ui| {
                let clicked = ui
                    .add(
                        egui::Button::new(record.name())
                            .small()
                            .frame(false)
                            .truncate(),
                    )
                    .on_hover_text(record.path.display().to_string())
                    .clicked();
                let mut when = novo_workflow::outputs::ago(now, record.at);
                if self.output_is_stale(&record) {
                    when.push_str(" · changed since");
                }
                ui.add(
                    egui::Label::new(egui::RichText::new(when).small().color(pal.text_tertiary))
                        .truncate(),
                );
                if clicked {
                    self.open_output(record.folder());
                }
            });
        }
    }

    fn centre_tiles(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut CentreWindow,
        run: &mut Option<&'static str>,
    ) {
        let pal = crate::theme::ui_palette();
        let groups = visible(state.kind, &state.query);
        if groups.is_empty() {
            ui.add_space(24.0);
            ui.label(
                egui::RichText::new(match state.kind {
                    Centre::Export => "No format matches. Try pdf, dxf, excel, bench or plc.",
                    Centre::Import => "Nothing matches. Try dxf, eplan, parts, excel or plc.",
                    Centre::Start => "Nothing matches. Try crane, pump, motor control or plc.",
                    Centre::Project => {
                        "Nothing matches. Try standard, rules, options or languages."
                    }
                    Centre::Numbering => "Nothing matches. Try wires, devices, tags or I/O.",
                    Centre::Parts => "Nothing matches. Try catalog, assign, describe or unused.",
                })
                .color(pal.text_secondary),
            );
            return;
        }
        let gap = 6.0;
        let width = ui.available_width() - 8.0;
        let columns = ((width + gap) / (TILE_MIN_WIDTH + gap)).floor().max(1.0) as usize;
        let tile_width = (width - gap * (columns as f32 - 1.0)) / columns as f32;
        for (section, rows) in groups {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(section.name).strong());
            super::window_help::add(ui.ctx(), format!("{}: {}", section.name, section.about));
            ui.add_space(4.0);
            for line in rows.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for info in line {
                        self.centre_tile(ui, state, run, info, tile_width);
                    }
                });
                ui.add_space(gap);
            }
        }
    }

    fn centre_tile(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut CentreWindow,
        run: &mut Option<&'static str>,
        info: &'static CommandInfo,
        width: f32,
    ) {
        let pal = crate::theme::ui_palette();
        let reason = self.command_unavailable(info);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, TILE_HEIGHT), egui::Sense::click());
        let short = presentation::short_label(info.id).unwrap_or(info.label);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, reason.is_none(), short)
        });
        let picked = state.selected == Some(info.id);
        let fill = if picked {
            pal.accent_wash
        } else if response.hovered() {
            pal.hover
        } else {
            pal.control
        };
        let stroke = if picked {
            egui::Stroke::new(1.5, pal.accent)
        } else {
            egui::Stroke::new(1.0, pal.border_subtle)
        };
        ui.painter()
            .rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
        let (ink, soft) = if reason.is_none() {
            (pal.text_primary, pal.text_secondary)
        } else {
            (pal.text_tertiary, pal.text_tertiary)
        };
        presentation::glyph(info.id).paint(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 22.0, rect.center().y),
                egui::Vec2::splat(20.0),
            ),
            soft,
        );
        let mut title = egui::text::LayoutJob::simple(
            short.to_owned(),
            egui::TextStyle::Body.resolve(ui.style()),
            ink,
            (rect.width() - 52.0).max(20.0),
        );
        title.wrap.max_rows = 1;
        title.wrap.break_anywhere = true;
        let title = ui.painter().layout_job(title);
        ui.painter()
            .galley(egui::pos2(rect.left() + 44.0, rect.top() + 9.0), title, ink);
        // A tile that cannot be used says why in its second line.
        let second = match &reason {
            Some(why) => why.to_string(),
            None => centres::describe(info.id).to_owned(),
        };
        let mut job = egui::text::LayoutJob::simple(
            second,
            egui::TextStyle::Small.resolve(ui.style()),
            soft,
            (rect.width() - 52.0).max(20.0),
        );
        job.wrap.max_rows = 2;
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(
            egui::pos2(rect.left() + 44.0, rect.top() + 33.0),
            galley,
            soft,
        );
        self.anchor(&format!("cmd.{}", info.id), rect, info.label);
        let response = match &reason {
            Some(why) => response.on_hover_text(format!("{}: {why}", info.label)),
            None => response.on_hover_text(info.label),
        };
        if response.clicked() {
            state.selected = Some(info.id);
            self.learn_event(novo_learn::Event::Clicked(format!("cmd.{}", info.id)));
        }
        if response.double_clicked() && reason.is_none() {
            *run = Some(info.id);
        }
    }

    fn centre_detail(&mut self, ui: &mut egui::Ui, state: &CentreWindow) {
        let pal = crate::theme::ui_palette();
        ui.add_space(4.0);
        let Some(info) = state.selected.and_then(commands::get) else {
            if state.kind == Centre::Start {
                start_preview_block(ui, None);
            }
            if state.kind == Centre::Export {
                egui::ScrollArea::vertical()
                    .id_salt("output_overview")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.output_overview(ui));
                return;
            }
            ui.add_space(24.0);
            super::window_help::add(
                ui.ctx(),
                match state.kind {
                    Centre::Export => "Choose a format on the left to see what it writes.",
                    Centre::Import => "Choose an item on the left to see what it brings in.",
                    Centre::Start => "Choose a template or example on the left to see what it is.",
                    Centre::Project => "Choose a setting on the left to see what it does.",
                    Centre::Numbering => "Choose an action on the left to see what it numbers.",
                    Centre::Parts => "Choose a tool on the left to see what it does to the parts.",
                }
                .to_owned(),
            );
            return;
        };
        if state.kind == Centre::Start {
            start_preview_block(ui, Some(info.id));
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            presentation::glyph(info.id).show(ui, 28.0, pal.accent);
            ui.label(
                egui::RichText::new(presentation::short_label(info.id).unwrap_or(info.label))
                    .heading(),
            );
        });
        ui.add_space(6.0);
        if presentation::short_label(info.id).is_some_and(|short| short != info.label) {
            ui.label(egui::RichText::new(info.label).color(pal.text_primary));
            ui.add_space(4.0);
        }
        ui.label(egui::RichText::new(centres::describe(info.id)).color(pal.text_secondary));
        if state.kind == Centre::Start {
            start_facts(ui, info.id);
        }
        if let Some(hint) = super::menu_bar::hint_for(info.id) {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(hint).small().color(pal.text_secondary));
        }
        if let Some(keys) = self.command_shortcut_text(ui.ctx(), info.id) {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!("{} {keys}", icons::KEYBOARD))
                    .small()
                    .color(pal.text_tertiary),
            );
        }
        if state.kind == Centre::Export {
            self.last_output_of(ui, info.id);
        }
        if let Some(reason) = self.command_unavailable(info) {
            ui.add_space(10.0);
            super::flags::shell::inline_flag(ui, false, false, "Not available now", reason);
        }
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(match state.kind {
                Centre::Export => "Any export also runs from Ctrl+K by its name.",
                Centre::Import => "Any import also runs from Ctrl+K by its name.",
                Centre::Start => "Any template or example also runs from Ctrl+K by its name.",
                Centre::Project => "Any setting also runs from Ctrl+K by its name.",
                Centre::Numbering => "Any numbering command also runs from Ctrl+K by its name.",
                Centre::Parts => "Any part tool also runs from Ctrl+K by its name.",
            })
            .small()
            .color(pal.text_tertiary),
        );
    }
}

impl NovoApp {
    /// The Start centre's list: each template and example is a card with its
    /// icon, name and sentence; the preview is in the right bar. The cards are as many and as big as fill the
    /// list at the window's size (`start_preview::grid`).
    fn start_cards(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut CentreWindow,
        run: &mut Option<&'static str>,
        height: f32,
    ) {
        let groups = visible(state.kind, &state.query);
        if groups.is_empty() {
            // Add-on templates that match are shown on their own; else the usual empty note.
            let width = ui.available_width() - 10.0;
            let shown = self.start_addon_cards(ui, &state.query, (1, width, 56.0));
            if shown == 0 {
                self.centre_tiles(ui, state, run);
            }
            return;
        }
        if let Some(picked) = state.selected {
            start_preview::request(ui.ctx(), &[picked], Some(picked));
        }
        let gap = 10.0;
        let width = ui.available_width() - 10.0;
        let counts: Vec<usize> = groups.iter().map(|(_, rows)| rows.len()).collect();
        let (columns, card) = start_preview::grid(width, height, &counts, gap);
        let mut addon_cards_done = false;
        let grid_card = (columns, card, start_preview::card_height(card));
        for (section, rows) in groups {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(section.name).strong());
            super::window_help::add(ui.ctx(), format!("{}: {}", section.name, section.about));
            ui.add_space(4.0);
            for line in rows.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for info in line {
                        self.start_card(ui, state, run, info, card);
                    }
                });
                ui.add_space(gap);
            }
            // Templates of running add-ons follow the program's own, one section per add-on.
            if section.name == "Templates" {
                addon_cards_done = true;
                self.start_addon_cards(ui, &state.query, grid_card);
            }
        }
        if !addon_cards_done {
            self.start_addon_cards(ui, &state.query, grid_card);
        }
    }

    fn start_card(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut CentreWindow,
        run: &mut Option<&'static str>,
        info: &'static CommandInfo,
        width: f32,
    ) {
        let pal = crate::theme::ui_palette();
        let reason = self.command_unavailable(info);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(width, start_preview::card_height(width)),
            egui::Sense::click(),
        );
        let short = presentation::short_label(info.id).unwrap_or(info.label);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, reason.is_none(), short)
        });
        let picked = state.selected == Some(info.id);
        let fill = if picked {
            pal.accent_wash
        } else if response.hovered() {
            pal.hover
        } else {
            pal.control
        };
        let stroke = if picked {
            egui::Stroke::new(1.5, pal.accent)
        } else {
            egui::Stroke::new(1.0, pal.border_subtle)
        };
        ui.painter()
            .rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
        let (title_size, small_size) = start_preview::type_sizes(width);
        let (ink, soft) = if reason.is_none() {
            (pal.text_primary, pal.text_secondary)
        } else {
            (pal.text_tertiary, pal.text_tertiary)
        };
        // The icon grows with the card.
        let glyph = (rect.height() * 0.4).round();
        presentation::glyph(info.id).paint(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 14.0 + glyph / 2.0, rect.center().y),
                egui::Vec2::splat(glyph),
            ),
            soft,
        );
        let text_left = rect.left() + 14.0 + glyph + 12.0;
        let text_width = (rect.right() - 10.0 - text_left).max(20.0);
        let mut title = egui::text::LayoutJob::simple(
            short.to_owned(),
            egui::FontId::proportional(title_size),
            ink,
            text_width,
        );
        title.wrap.max_rows = 1;
        title.wrap.break_anywhere = true;
        let title = ui.painter().layout_job(title);
        let title_height = title.size().y;
        let second = match &reason {
            Some(why) => why.to_string(),
            None => centres::describe(info.id).to_owned(),
        };
        let mut job = egui::text::LayoutJob::simple(
            second,
            egui::FontId::proportional(small_size),
            soft,
            text_width,
        );
        job.wrap.max_rows = 2;
        let galley = ui.painter().layout_job(job);
        // Title and description as one block, centred in the card.
        let block = title_height + 4.0 + galley.size().y;
        let top = rect.center().y - block / 2.0;
        ui.painter().galley(egui::pos2(text_left, top), title, ink);
        ui.painter().galley(
            egui::pos2(text_left, top + title_height + 4.0),
            galley,
            soft,
        );
        self.anchor(&format!("cmd.{}", info.id), rect, info.label);
        let response = match &reason {
            Some(why) => response.on_hover_text(format!("{}: {why}", info.label)),
            None => response.on_hover_text(info.label),
        };
        if response.clicked() {
            state.selected = Some(info.id);
            self.learn_event(novo_learn::Event::Clicked(format!("cmd.{}", info.id)));
        }
        if response.double_clicked() && reason.is_none() {
            *run = Some(info.id);
        }
    }
}

/// The first page of `id` drawn into `area` (the right bar), a spinner while it is being
/// drawn, or the faint mark when it could not be drawn.
fn thumbnail(ui: &mut egui::Ui, area: egui::Rect, id: &str, faint: egui::Color32) {
    match start_preview::get(id) {
        Some(Some(preview)) => {
            if let Some(sheet) = &preview.sheet {
                start_preview::paint_sheet(&ui.painter_at(area), area, sheet);
            }
        }
        Some(None) => {
            presentation::glyph(id).paint(
                ui.painter(),
                egui::Rect::from_center_size(area.center(), egui::Vec2::splat(28.0)),
                faint,
            );
        }
        None => {
            egui::Spinner::new().size(20.0).paint_at(
                ui,
                egui::Rect::from_center_size(area.center(), egui::Vec2::splat(20.0)),
            );
        }
    }
}

/// The right bar's preview: the first page, large, in a quiet well. With
/// nothing picked the well is empty.
fn start_preview_block(ui: &mut egui::Ui, id: Option<&str>) {
    let pal = crate::theme::ui_palette();
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, (width * 0.72).round()),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(rect, 6.0, pal.panel);
    ui.painter().rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, pal.border_subtle),
        egui::StrokeKind::Inside,
    );
    match id {
        // A suite shows the plan of a plant it builds.
        Some("sim.factory") => {
            crate::app::site_builder::card_picture(ui.painter(), rect.shrink(12.0))
        }
        Some(id) => thumbnail(ui, rect.shrink(6.0), id, pal.text_tertiary),
        None => {}
    }
}

/// Pages, devices, wires and the cabinet of the picked project, as a short
/// table under the description.
fn start_facts(ui: &mut egui::Ui, id: &str) {
    let pal = crate::theme::ui_palette();
    let Some(Some(preview)) = start_preview::get(id) else {
        return;
    };
    ui.add_space(8.0);
    egui::Grid::new("start_facts")
        .num_columns(2)
        .spacing([14.0, 3.0])
        .show(ui, |ui| {
            for (name, value) in preview.facts() {
                ui.label(egui::RichText::new(name).small().color(pal.text_tertiary));
                ui.label(egui::RichText::new(value).color(pal.text_primary));
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests;
