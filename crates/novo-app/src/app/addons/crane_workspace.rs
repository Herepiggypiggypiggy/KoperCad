//! The Crane workspace: the "Crane project" wizard laid out as a workbench instead of a stepped
//! dialog.
//!
//! Left the answer rail: one group per page of the wizard in design order, each with a one-line
//! summary of its answers and a count of what is wrong; one group is open at a time. In the
//! middle the page set the answers would make (a tree by function code) and the selected page
//! drawn as it will be. On the right the explain pane: every designed
//! value with the basis it comes from. Below, the problems strip and the Create row.
//!
//! The page set, the values and the problems come from the same generator that Create runs
//! (`crane_run::crane_preview`), so nothing shown here is a second opinion. Nothing is drawn.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use eframe::egui;
use novo_addons::Content;
use novo_drive::sizing::drive_design::Basis;
use novo_theme::widgets;
use serde_json::Value;

use super::crane_run::{
    PICKS_KEY, PartRow, Preview, PreviewItem, Rendered, crane_preview, render_page_set,
};
use super::wizard_window::WizardWindow;
use crate::app::centre::start_preview::{PreviewSheet, paint_sheet};

/// The generator whose wizard opens as a workspace.
pub(super) const GENERATOR: &str = "generate.crane_std";

/// The drawn sheets and parts of one project, by page name: filled by a worker thread.
type Drawn = Arc<Mutex<Option<Result<Rendered, String>>>>;

/// What the workspace remembers while it is open.
pub(in crate::app) struct Workspace {
    /// The add-ons' kit files, copied when the window opened.
    content: Content,
    /// The rail group that is open (index into the wizard's shown pages).
    pub(super) open: usize,
    /// The open group changed: the rail scrolls its header to the top on the next frame.
    pub(super) scroll_to_open: bool,
    /// The page number picked in the page tree.
    pub(super) selected: Option<(usize, u32)>,
    /// The answers (as JSON text) the preview below was made for.
    key: String,
    pub(super) preview: Result<Preview, String>,
    /// The person has looked at the points to check and wants to create anyway.
    pub(super) accepted: bool,
    /// The sheets of each project of the preview, drawn off the UI thread.
    drawn: Vec<Drawn>,
    /// How far the selected page is zoomed (1 = fits the view) and where it is moved to.
    zoom: f32,
    pan: egui::Vec2,
    /// Parts picked in the preview: `<project>|<tag>` to (manufacturer, order number).
    picks: BTreeMap<String, (String, String)>,
    /// The right pane: 0 what follows, 1 saved configurations.
    side: usize,
    saved: super::crane_configs::State,
}

impl Workspace {
    pub(super) fn new(content: Content) -> Workspace {
        Workspace {
            content,
            open: 0,
            scroll_to_open: false,
            selected: None,
            key: String::new(),
            preview: Ok(Preview::default()),
            accepted: false,
            drawn: Vec::new(),
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            picks: BTreeMap::new(),
            side: 0,
            saved: super::crane_configs::State::default(),
        }
    }

    /// The drawn sheet of page `number` of project `project`: `None` while it is being drawn.
    fn sheet(&self, project: usize, number: u32) -> Option<Result<PreviewSheet, String>> {
        let slot = self.drawn.get(project)?.lock().ok()?;
        match slot.as_ref()? {
            Ok(all) => Some(
                all.sheets
                    .get(&number.to_string())
                    .cloned()
                    .ok_or_else(|| "This page has no drawing.".to_owned()),
            ),
            Err(why) => Some(Err(why.clone())),
        }
    }

    /// The devices of a page with their parts, once the page set is drawn.
    fn parts(&self, project: usize, number: u32) -> Vec<PartRow> {
        let Some(slot) = self.drawn.get(project).and_then(|d| d.lock().ok()) else {
            return Vec::new();
        };
        match slot.as_ref() {
            Some(Ok(all)) => all
                .parts
                .get(&number.to_string())
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Starts one worker per project to draw its pages; a newer refresh makes theirs stale (the
    /// slots are replaced, a late worker writes into a slot nobody reads).
    fn draw_in_background(&mut self, ctx: &egui::Context) {
        self.drawn.clear();
        let Ok(preview) = &self.preview else {
            return;
        };
        for texts in preview.texts.clone() {
            let slot: Drawn = Arc::default();
            self.drawn.push(slot.clone());
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = render_page_set(&texts);
                if let Ok(mut s) = slot.lock() {
                    *s = Some(result);
                }
                ctx.request_repaint();
            });
        }
    }

    /// Makes the preview again when the answers changed since it was made.
    pub(super) fn refresh(&mut self, ctx: &egui::Context, params: &BTreeMap<String, Value>) {
        let key = serde_json::to_string(params).unwrap_or_default();
        if key == self.key {
            return;
        }
        self.key = key;
        self.accepted = false;
        self.preview = crane_preview(&self.content, params).map_err(|e| match e {
            super::crane_run::CraneRunError::NoKit(what) => {
                format!("The crane kit has no {what} installed.")
            }
            super::crane_run::CraneRunError::Failed(why) => why,
        });
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
        self.draw_in_background(ctx);
    }
}

/// How a value is known: the dot beside it in the explain pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dot {
    /// Picked by the person or read from a table row.
    Chosen,
    /// Worked out by a rule or a calculation.
    Calculated,
    /// Needs the engineer's eye.
    Check,
}

pub(super) fn dot_of(basis: Basis) -> Dot {
    match basis {
        Basis::Chosen | Basis::Catalogue => Dot::Chosen,
        Basis::Derived | Basis::Calculated | Basis::Fixed => Dot::Calculated,
        Basis::ToCheck => Dot::Check,
    }
}

impl Dot {
    pub(super) fn word(self) -> &'static str {
        match self {
            Dot::Chosen => "chosen or from a table",
            Dot::Calculated => "calculated",
            Dot::Check => "check",
        }
    }

    fn color(self, pal: &novo_theme::Palette) -> egui::Color32 {
        match self {
            Dot::Chosen => pal.success,
            Dot::Calculated => pal.info,
            Dot::Check => pal.warning,
        }
    }
}

/// One line for the closed group: the first few answers that say something.
pub(super) fn summary(window: &WizardWindow, page: usize) -> String {
    window
        .wizard
        .review(&window.answers, &window.picks())
        .into_iter()
        .filter(|l| l.page == page && !matches!(l.value.as_str(), "-" | "Off" | "0 rows"))
        .take(3)
        .map(|l| l.value)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The values of one crane part, grouped as the explain pane lists them.
pub(super) fn items_by_motion(preview: &Preview) -> Vec<(String, Vec<&PreviewItem>)> {
    let mut out: Vec<(String, Vec<&PreviewItem>)> = Vec::new();
    for i in &preview.items {
        let name = if preview.items.iter().any(|o| o.crane != i.crane) {
            format!("Crane {} · {}", i.crane, i.motion)
        } else {
            i.motion.clone()
        };
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => v.push(i),
            None => out.push((name, vec![i])),
        }
    }
    out
}

/// Draws the workspace; returns whether it stays open and the generator's parameters when Create
/// was pressed and is allowed.
pub(super) fn draw(
    ctx: &egui::Context,
    window: &mut WizardWindow,
) -> (bool, Option<BTreeMap<String, Value>>) {
    let screen = ctx.content_rect().size();
    let size = [
        (screen.x - 48.0).clamp(640.0, 1400.0),
        (screen.y - 120.0).clamp(420.0, 900.0),
    ];
    let title = window.wizard.title.clone();
    let mut done = None;
    let mut run = |ui: &mut egui::Ui| body(ctx, ui, window, &mut done);
    let modal = super::super::panel::modal_fill(ctx, "addon_wizard", title, size, &mut run);
    (!modal.should_close_keeping_clicks_outside(), done)
}

fn body(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    window: &mut WizardWindow,
    done: &mut Option<BTreeMap<String, Value>>,
) {
    let pal = crate::theme::ui_palette();
    if !window.wizard.help.is_empty() {
        super::super::window_help::add(ctx, window.wizard.help.clone());
    }
    let params = window.current_params();
    let Some(ws) = window.workspace.as_mut() else {
        return;
    };
    ws.refresh(ctx, &params);
    let problems = window.all_problems();
    let (preview, accepted) = window
        .workspace
        .as_ref()
        .map(|w| (w.preview.clone(), w.accepted))
        .unwrap_or((Ok(Preview::default()), false));
    let to_check = match &preview {
        Ok(p) => {
            p.problems.len()
                + p.checks.len()
                + p.items
                    .iter()
                    .filter(|i| dot_of(i.basis) == Dot::Check)
                    .count()
        }
        Err(_) => 0,
    } + window.estimated().len();
    let mut create = false;
    let mut accept = accepted;
    // Create row, then the problems strip above it.
    egui::Panel::bottom("crane_ws_actions")
        .frame(egui::Frame::NONE)
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.add_space(6.0);
            // What the last Create found wrong with the project it made (a short circuit).
            if let Some(why) = &window.refused {
                ui.label(egui::RichText::new(why).color(pal.error));
            }
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("From {}", window.addon_name))
                        .small()
                        .color(pal.text_tertiary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let blocked = !problems.is_empty() || preview.is_err();
                    let needs_ok = to_check > 0 && !accept;
                    ui.add_enabled_ui(!blocked && !needs_ok, |ui| {
                        create = widgets::primary_button(ui, &window.wizard.submit).clicked();
                    });
                    if to_check > 0 && !blocked {
                        let text = format!(
                            "I have looked at the {to_check} point{} to check",
                            if to_check == 1 { "" } else { "s" }
                        );
                        ui.checkbox(&mut accept, text);
                    }
                });
            });
        });
    egui::Panel::bottom("crane_ws_problems")
        .frame(egui::Frame::NONE)
        .show_separator_line(true)
        .show(ui, |ui| {
            problems_strip(ui, window, &problems, &preview, to_check)
        });
    egui::Panel::left("crane_ws_rail")
        .default_size(340.0)
        .size_range(260.0..=460.0)
        .resizable(true)
        .show(ui, |ui| rail(ctx, ui, window, &problems));
    egui::Panel::right("crane_ws_explain")
        .default_size(300.0)
        .size_range(220.0..=440.0)
        .resizable(true)
        .show(ui, |ui| side_pane(ui, window, &preview));
    egui::Panel::left("crane_ws_tree")
        .default_size(230.0)
        .size_range(170.0..=360.0)
        .resizable(true)
        .show(ui, |ui| page_tree(ui, window, &preview));
    egui::CentralPanel::default().show(ui, |ui| sheet_view(ui, window, &preview));
    if let Some(ws) = window.workspace.as_mut() {
        ws.accepted = accept;
    }
    if create {
        *done = window.create_workspace();
        if let (Some(params), Some(ws)) = (done.as_mut(), window.workspace.as_ref())
            && !ws.picks.is_empty()
        {
            let picks: serde_json::Map<String, Value> = ws
                .picks
                .iter()
                .map(|(k, (m, o))| (k.clone(), serde_json::json!([m, o])))
                .collect();
            params.insert(PICKS_KEY.into(), Value::Object(picks));
        }
    }
}

/// The answer rail: one group per page, one open at a time.
fn rail(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    window: &mut WizardWindow,
    problems: &[novo_addons::kit_content::wizard::Problem],
) {
    let pal = crate::theme::ui_palette();
    widgets::section_label(ui, "Answers");
    let pages = window.pages();
    let open_now = window
        .workspace
        .as_ref()
        .map_or(0, |w| w.open)
        .min(pages.len().saturating_sub(1));
    let mut open_next = open_now;
    let scroll_now = window.workspace.as_ref().is_some_and(|w| w.scroll_to_open);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (n, page) in pages.iter().enumerate() {
                let bad = problems
                    .iter()
                    .filter(|p| {
                        page.fields
                            .iter()
                            .any(|&i| window.wizard.fields.get(i).is_some_and(|f| f.id == p.field))
                    })
                    .count();
                let is_open = n == open_now;
                let sum = summary(window, n);
                let head = widgets::row_of_height(ui, is_open, 44.0, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&page.title).strong());
                            if bad > 0 {
                                ui.label(
                                    egui::RichText::new(format!("{bad} to fix"))
                                        .small()
                                        .color(pal.error),
                                );
                            }
                        });
                        if !is_open && !sum.is_empty() {
                            ui.label(egui::RichText::new(&sum).small().color(pal.text_secondary));
                        }
                    });
                });
                if is_open && scroll_now {
                    head.scroll_to_me(Some(egui::Align::TOP));
                }
                if head.clicked() {
                    open_next = if is_open { usize::MAX } else { n };
                }
                if is_open {
                    ui.add_space(4.0);
                    group_fields(ctx, ui, window, page, problems);
                    ui.add_space(8.0);
                }
            }
        });
    if let Some(ws) = window.workspace.as_mut() {
        ws.scroll_to_open = open_next != open_now;
        ws.open = open_next;
    }
}

fn group_fields(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    window: &mut WizardWindow,
    page: &novo_addons::kit_content::flow::Page,
    problems: &[novo_addons::kit_content::wizard::Problem],
) {
    let pal = crate::theme::ui_palette();
    if !page.help.is_empty() {
        super::super::dialog_ui::hint(ui, &page.help);
    }
    for note in window.notes.clone() {
        ui.label(egui::RichText::new(note).small().color(pal.text_tertiary));
    }
    if page_is_first(page) && !window.wizard.presets.is_empty() {
        presets(ui, window);
    }
    let estimated = window.estimated();
    let before = window.answers.clone();
    let mut section = String::new();
    let mut first = true;
    for &i in &page.fields {
        let f = window.wizard.fields[i].clone();
        if (f.section != section || first) && !f.section.is_empty() {
            super::super::dialog_ui::section(ui, &f.section, first);
        }
        section.clone_from(&f.section);
        first = false;
        let offered = window.options(i);
        super::content::field_row(ui, ctx, &f, &offered, &mut window.answers);
        if !f.help.is_empty() {
            ui.label(
                egui::RichText::new(&f.help)
                    .small()
                    .color(pal.text_tertiary),
            );
        }
        if estimated.iter().any(|(id, _)| id == &f.id) {
            ui.label(
                egui::RichText::new("Estimated planning value. Type the nameplate value.")
                    .small()
                    .color(pal.warning),
            );
        }
        for p in problems.iter().filter(|p| p.field == f.id) {
            ui.label(egui::RichText::new(&p.why).small().color(pal.error));
        }
    }
    if before != window.answers {
        let edited: Vec<String> = before
            .iter()
            .filter(|(k, v)| window.answers.get(*k) != Some(*v))
            .map(|(k, _)| k.clone())
            .collect();
        window.after_edit(edited.first().map_or("", String::as_str));
    }
}

/// Whether the group on screen is the first one, where the presets are offered.
fn page_is_first(page: &novo_addons::kit_content::flow::Page) -> bool {
    page.fields.first() == Some(&0)
}

/// The ready answer sets: one press fills the form, ready to create.
fn presets(ui: &mut egui::Ui, window: &mut WizardWindow) {
    let pal = crate::theme::ui_palette();
    super::super::dialog_ui::section(ui, "Start from a preset", true);
    let mut pick = None;
    if window.can_undo_preset() {
        let reset = window.reset_by_preset();
        let line = if reset.is_empty() {
            "No answer of yours was reset.".to_owned()
        } else {
            format!("The preset reset: {}", reset.join(", "))
        };
        ui.label(egui::RichText::new(line).small().color(pal.warning));
        if widgets::ghost_button(ui, "Undo preset").clicked() {
            window.undo_preset();
        }
    }
    for (i, p) in window.wizard.presets.iter().enumerate() {
        ui.horizontal(|ui| {
            if widgets::ghost_button(ui, &p.title).clicked() {
                pick = Some(i);
            }
            if window.preset == Some(i) {
                ui.label(egui::RichText::new("chosen").small().color(pal.success));
            }
        });
        if !p.help.is_empty() {
            ui.label(
                egui::RichText::new(&p.help)
                    .small()
                    .color(pal.text_tertiary),
            );
        }
    }
    if let Some(i) = pick {
        window.apply_preset(i);
    }
}

/// The page set the answers would make, as a tree by function code.
fn page_tree(ui: &mut egui::Ui, window: &mut WizardWindow, preview: &Result<Preview, String>) {
    let pal = crate::theme::ui_palette();
    widgets::section_label(ui, "Pages this makes");
    let preview = match preview {
        Ok(p) => p,
        Err(why) => {
            let waiting = !window.all_problems().is_empty();
            let (text, color) = if waiting {
                (
                    "The pages appear when the answers on the left are complete.".to_owned(),
                    pal.text_secondary,
                )
            } else {
                (why.clone(), pal.error)
            };
            ui.label(egui::RichText::new(text).color(color));
            return;
        }
    };
    if preview.pages.is_empty() {
        ui.label(
            egui::RichText::new("Answer the first group to see the pages.")
                .color(pal.text_secondary),
        );
        return;
    }
    let crane_count = preview.projects.max(1);
    ui.label(
        egui::RichText::new(format!(
            "{} pages in {} project{}",
            preview.pages.len(),
            crane_count,
            if crane_count == 1 { "" } else { "s" }
        ))
        .small()
        .color(pal.text_secondary),
    );
    let mut picked = None;
    let selected = window.workspace.as_ref().and_then(|w| w.selected);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut function = String::new();
            for p in &preview.pages {
                if p.function != function {
                    function.clone_from(&p.function);
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(format!("{} {}", p.function, p.location))
                            .small()
                            .strong()
                            .color(pal.text_secondary),
                    );
                }
                let row = widgets::row(ui, selected == Some((p.project, p.number)), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{:>3}", p.number)).color(pal.text_tertiary),
                    );
                    // A narrow column shortens the title with dots, never cuts it mid letter.
                    ui.add(egui::Label::new(&p.title).truncate())
                        .on_hover_text(&p.title);
                });
                if row.clicked() {
                    picked = Some((p.number, p.project));
                }
            }
        });
    if let (Some((n, project)), Some(ws)) = (picked, window.workspace.as_mut()) {
        ws.selected = Some((project, n));
        ws.zoom = 1.0;
        ws.pan = egui::Vec2::ZERO;
    }
}

/// The selected page, drawn as the project will show it. The wheel zooms around the pointer, a
/// drag moves the page, double click fits it again.
fn sheet_view(ui: &mut egui::Ui, window: &mut WizardWindow, preview: &Result<Preview, String>) {
    let pal = crate::theme::ui_palette();
    widgets::section_label(ui, "Page preview");
    let Some(ws) = window.workspace.as_mut() else {
        return;
    };
    let Ok(preview) = preview else {
        return;
    };
    let Some((project, number)) = ws.selected else {
        if !preview.pages.is_empty() {
            ui.label(
                egui::RichText::new("Pick a page in the list to see it drawn.")
                    .color(pal.text_secondary),
            );
        }
        return;
    };
    let title = preview
        .pages
        .iter()
        .find(|p| p.project == project && p.number == number)
        .map(|p| format!("{} {} · {}", p.function, p.location, p.title))
        .unwrap_or_default();
    ui.label(egui::RichText::new(title).small().color(pal.text_secondary));
    let rows = ws.parts(project, number);
    if !rows.is_empty() {
        egui::Panel::bottom("crane_ws_parts")
            .default_size(150.0)
            .size_range(60.0..=320.0)
            .resizable(true)
            .show(ui, |ui| parts_list(ui, ws, project, &rows));
    }
    let area = ui.available_rect_before_wrap();
    ui.advance_cursor_after_rect(area);
    // A fixed identity, so a panel opening or closing does not lose a drag.
    let id = egui::Id::new("crane_ws_sheet");
    let response = ui.interact(area, id, egui::Sense::click_and_drag());
    match ws.sheet(project, number) {
        None => {
            ui.put(
                egui::Rect::from_center_size(area.center(), egui::vec2(160.0, 24.0)),
                egui::Spinner::new(),
            );
        }
        Some(Err(why)) => {
            ui.painter().text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                why,
                egui::FontId::proportional(14.0),
                pal.error,
            );
        }
        Some(Ok(sheet)) => {
            if response.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    let old = ws.zoom;
                    ws.zoom = (old * (scroll / 300.0).exp()).clamp(1.0, 12.0);
                    // Keep the point under the pointer where it is.
                    if let Some(p) = response.hover_pos() {
                        let from_centre = p - (area.center() + ws.pan);
                        ws.pan -= from_centre * (ws.zoom / old - 1.0);
                    }
                }
            }
            if response.dragged() {
                ws.pan += response.drag_delta();
            }
            if response.double_clicked() {
                ws.zoom = 1.0;
            }
            if ws.zoom <= 1.0 {
                ws.pan = egui::Vec2::ZERO;
            }
            let big = egui::Rect::from_center_size(area.center() + ws.pan, area.size() * ws.zoom);
            paint_sheet(&ui.painter_at(area), big, &sheet);
            let chip = format!("{:.0} %", ws.zoom * 100.0);
            ui.painter().text(
                area.right_bottom() - egui::vec2(8.0, 8.0),
                egui::Align2::RIGHT_BOTTOM,
                chip,
                egui::FontId::proportional(12.0),
                pal.text_tertiary,
            );
        }
    }
}

/// The devices of the selected page with their part. A part is blue while it is the generator's
/// or the catalogue's first fit and purple once the person picked another; the picks are assigned
/// when the project is created.
fn parts_list(ui: &mut egui::Ui, ws: &mut Workspace, project: usize, rows: &[PartRow]) {
    let pal = crate::theme::ui_palette();
    widgets::section_label(ui, "Parts on this page");
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for row in rows {
                let key = format!("{project}|{}", row.tag);
                let picked = ws.picks.get(&key).cloned();
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&row.tag).strong());
                    if !row.what.is_empty() {
                        ui.label(
                            egui::RichText::new(&row.what)
                                .small()
                                .color(pal.text_secondary),
                        );
                    }
                    // The choice starts its own line, so a narrow column cannot push it off the
                    // window edge.
                    ui.end_row();
                    let shown = match (&picked, &row.current) {
                        (Some((m, o)), _) => format!("{m} {o}"),
                        (None, Some(c)) => c.clone(),
                        (None, None) => row
                            .alternatives
                            .first()
                            .map_or("no part fits".to_owned(), |a| {
                                format!("{} {}", a.manufacturer, a.order_number)
                            }),
                    };
                    let colour = if picked.is_some() {
                        pal.accent
                    } else {
                        pal.info
                    };
                    egui::ComboBox::from_id_salt(("crane_ws_part_pick", &key))
                        .selected_text(egui::RichText::new(shown).color(colour))
                        .width((ui.available_width() - 8.0).clamp(120.0, 240.0))
                        .show_ui(ui, |ui| {
                            for a in &row.alternatives {
                                let text = format!("{}%  {}", a.percent, a.label);
                                let is = picked.as_ref().is_some_and(|(m, o)| {
                                    *m == a.manufacturer && *o == a.order_number
                                });
                                if ui
                                    .selectable_label(is, text)
                                    .on_hover_text(&a.why)
                                    .clicked()
                                {
                                    ws.picks.insert(
                                        key.clone(),
                                        (a.manufacturer.clone(), a.order_number.clone()),
                                    );
                                }
                            }
                            if picked.is_some() && ui.button("Back to the default").clicked() {
                                ws.picks.remove(&key);
                            }
                        });
                });
            }
        });
}

/// The explain pane: each designed value with its basis, grouped by crane part.
/// The right pane: the values that follow from the answers, or the saved configurations.
fn side_pane(ui: &mut egui::Ui, window: &mut WizardWindow, preview: &Result<Preview, String>) {
    let Some(ws) = window.workspace.as_mut() else {
        return;
    };
    let mut side = ws.side;
    widgets::tabs(ui, &mut side, &["What follows", "Saved"]);
    ws.side = side;
    if side == 0 {
        explain(ui, window, preview);
        return;
    }
    let content = ws.content.clone();
    let mut state = std::mem::take(&mut ws.saved);
    super::crane_configs::pane(ui, window, &mut state, preview, &content);
    if let Some(ws) = window.workspace.as_mut() {
        ws.saved = state;
    }
}

fn explain(ui: &mut egui::Ui, window: &WizardWindow, preview: &Result<Preview, String>) {
    let pal = crate::theme::ui_palette();
    let Ok(preview) = preview else {
        return;
    };
    if preview.items.is_empty() {
        ui.label(
            egui::RichText::new("Drive values appear here once a drive and motor are chosen.")
                .color(pal.text_secondary),
        );
        return;
    }
    let _ = window;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (name, items) in items_by_motion(preview) {
                egui::CollapsingHeader::new(egui::RichText::new(&name).strong())
                    .id_salt(("crane_ws_part", &name))
                    .default_open(true)
                    .show(ui, |ui| {
                        for i in items {
                            let dot = dot_of(i.basis);
                            ui.horizontal_wrapped(|ui| {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(r.center(), 4.0, dot.color(pal));
                                ui.label(&i.text).on_hover_text(format!(
                                    "{}: {}",
                                    dot.word(),
                                    i.reason
                                ));
                            });
                            if !i.reason.is_empty() {
                                ui.label(
                                    egui::RichText::new(&i.reason)
                                        .small()
                                        .color(pal.text_tertiary),
                                );
                            }
                        }
                    });
            }
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "A calculation aid only, not a design approval or a certification. Check every value against the maker's data.",
                )
                .small()
                .color(pal.text_secondary),
            );
            ui.add_space(4.0);
            for dot in [Dot::Chosen, Dot::Calculated, Dot::Check] {
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot.color(pal));
                    ui.label(egui::RichText::new(dot.word()).small().color(pal.text_secondary));
                });
            }
        });
}

/// The strip above the Create row: wrong answers first, then what the generator wants looked at.
fn problems_strip(
    ui: &mut egui::Ui,
    window: &mut WizardWindow,
    problems: &[novo_addons::kit_content::wizard::Problem],
    preview: &Result<Preview, String>,
    to_check: usize,
) {
    let pal = crate::theme::ui_palette();
    ui.add_space(4.0);
    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        let estimated = window.estimated();
        if problems.is_empty() && to_check == 0 && preview.is_ok() {
            ui.label(egui::RichText::new("No problems").color(pal.success));
            return;
        }
        // The same complaint about several rows of a table is said once, with a count.
        let mut said: Vec<(String, String, String, usize)> = Vec::new();
        for p in problems {
            let label = window
                .wizard
                .fields
                .iter()
                .find(|f| f.id == p.field)
                .map_or(p.field.as_str(), |f| f.label.as_str())
                .to_owned();
            match said.iter_mut().find(|s| s.0 == label && s.2 == p.why) {
                Some(s) => s.3 += 1,
                None => said.push((label, p.field.clone(), p.why.clone(), 1)),
            }
        }
        for (label, field, why, n) in said.iter().take(4) {
            let times = if *n > 1 {
                format!(" (x{n})")
            } else {
                String::new()
            };
            if ui
                .link(egui::RichText::new(format!("{label}: {why}{times}")).color(pal.error))
                .clicked()
            {
                jump = Some(field.clone());
            }
        }
        if said.len() > 4 {
            ui.label(format!("and {} more", said.len() - 4));
        }
        if !estimated.is_empty() {
            let names: Vec<&str> = estimated.iter().map(|(_, l)| l.as_str()).collect();
            if ui
                .link(
                    egui::RichText::new(format!("To confirm (estimated): {}", names.join(", ")))
                        .color(pal.warning),
                )
                .clicked()
            {
                jump = Some(estimated[0].0.clone());
            }
        }
        if let (Err(why), true) = (preview, problems.is_empty()) {
            ui.label(egui::RichText::new(why).color(pal.error));
        }
        if let Ok(p) = preview {
            for t in p.problems.iter().take(3) {
                ui.label(egui::RichText::new(t).color(pal.warning));
            }
            if !p.checks.is_empty() {
                // The generated project fails its own design checks: say so, with the first few.
                ui.label(
                    egui::RichText::new(format!(
                        "The generated project has {} design check warning{}: {}{}",
                        p.checks.len(),
                        if p.checks.len() == 1 { "" } else { "s" },
                        p.checks[0],
                        if p.checks.len() > 1 {
                            " and more, see Check > Problems after creating"
                        } else {
                            ""
                        }
                    ))
                    .color(pal.warning),
                );
            }
            let flagged =
                to_check.saturating_sub(p.problems.len() + p.checks.len() + estimated.len());
            if flagged > 0 {
                ui.label(
                    egui::RichText::new(format!(
                        "{flagged} value(s) to check, marked in What follows"
                    ))
                    .color(pal.warning),
                );
            }
        }
    });
    ui.add_space(4.0);
    if let Some(field) = jump {
        window.open_group_of(&field);
    }
}
