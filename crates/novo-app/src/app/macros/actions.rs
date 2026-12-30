//! Macros in the drawing: `macro.save` stores the selection in the user's
//! macro library, `macro.place` picks one from it and puts it on the
//! current page with the next free tags (docs/design/macros.md). The
//! engine is `novo_workflow::macro_place` over `novo_parts::MacroLibrary`;
//! the library window with rename, delete, import and export is
//! `macro.browser`.
//!
//! The Place window previews before it changes anything: the tags the
//! devices will take, wire numbers kept or cleared, and clashes. A placed
//! macro lands to the right of what is on the page and is selected, so it
//! can be moved with the usual keys. On a drawn page it lands in the part of
//! the page on screen when there is room there, and the view follows it when
//! there is not.

use eframe::egui;
use novo_core::{AnyId, BlockDefinition, Record, Value};
use novo_parts::{MacroEntry, MacroFile, MacroLibrary};
use novo_workflow::macro_place::{self, PartRef, PlaceOptions, Report, WireNumbers};

use crate::app::{Level, NovoApp, count_words, supply_feeds};

/// Gap between the drawing and a placed macro, in mm.
const PLACE_GAP: f64 = 20.0;

/// What the Save macro window holds while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SaveDraft {
    pub name: String,
    pub description: String,
    pub error: Option<String>,
    /// The name is taken: the window offers to replace that macro.
    pub exists: bool,
    focused: bool,
}

/// What the Place macro preview was computed for, and its result.
struct Shown {
    key: (String, u64, bool, bool, Vec<(String, Value)>),
    definition: BlockDefinition,
    report: Result<Report, String>,
}

/// State of the Place macro window.
pub(crate) struct PlaceWindow {
    pub(in crate::app) open: bool,
    pub(in crate::app) library: Option<MacroLibrary>,
    started: bool,
    /// What the command field searches, read again every few seconds.
    palette: (
        Option<std::time::Instant>,
        Vec<novo_workflow::palette::MacroEntry>,
    ),
    pub(in crate::app) query: String,
    pub(in crate::app) selected: Option<String>,
    keep_numbers: bool,
    /// The parts the picked macro carries, and whether to assign them.
    parts: Vec<PartRef>,
    /// What the circuit leaves to connect, from the macro file's notes.
    pub(in crate::app) connect: String,
    carry_parts: bool,
    values: Vec<(String, Value)>,
    /// Where the picked circuit's devices sit on a plate, if it says.
    mounting: Option<novo_parts::MountingView>,
    shown: Option<Shown>,
    status: String,
    /// A circuit on the pointer, waiting for its click.
    pub(in crate::app) ghost: Option<Ghost>,
    /// Where the ghost was on screen when Options opened the form: the
    /// form places there, in the view as the docked form leaves it.
    anchor: Option<egui::Pos2>,
}

/// A circuit following the pointer as a ghost until a click places it.
pub(crate) struct Ghost {
    pub(in crate::app) path: String,
    pub(in crate::app) name: String,
    definition: BlockDefinition,
    options: PlaceOptions,
    /// How many copies one click places, side by side (`dol 4kW x3`).
    copies: usize,
    /// The pointer's last place on the drawing, on screen.
    pub(in crate::app) screen: Option<egui::Pos2>,
    /// The ghost is drawn moved from the pointer to stay on the sheet.
    pub(in crate::app) moved: bool,
}

/// The distance between copies placed side by side; on the grid like the first.
fn copy_step(bounds: macro_place::Bounds, grid: f64) -> f64 {
    let step = bounds.size.0 + PLACE_GAP;
    if grid > 0.0 {
        (step / grid).ceil() * grid
    } else {
        step
    }
}

/// The box of all the copies, so that the sheet keeps the whole row on the page and not
/// only the first one (the later copies ran off the right edge).
fn row_bounds(mut bounds: macro_place::Bounds, copies: usize, grid: f64) -> macro_place::Bounds {
    bounds.size.0 += copy_step(bounds, grid) * copies.saturating_sub(1) as f64;
    bounds
}

/// Where a circuit held at the pointer `at` lands: its origin, with the top-left
/// of what it draws kept on the sheet, and the origin (not the box corner, whose
/// offset is rarely a multiple of the step) on the grid. Also whether the sheet
/// moved it from the pointer. The ghost is drawn at this origin and the click
/// places it there, so what is drawn is what lands.
pub(in crate::app) fn ghost_landing(
    at: novo_core::Point,
    bounds: macro_place::Bounds,
    size: Option<(f64, f64)>,
    grid: f64,
) -> (novo_core::Point, bool) {
    let reach = macro_place::SYMBOL_REACH;
    let want = novo_core::Point::new(at.x - reach, at.y - reach);
    let top_left = macro_place::fit_on_sheet(want, bounds.size, size, 0.0);
    let moved = (top_left.x - want.x).abs() > 0.5 || (top_left.y - want.y).abs() > 0.5;
    // Where the far edge of the sheet pushed it back, the grid step goes back
    // too: rounding to the nearest step would put it over the frame again.
    let snap = |v: f64, pushed_back: bool| {
        if grid <= 0.0 {
            v
        } else if pushed_back {
            (v / grid + 1e-6).floor() * grid
        } else {
            (v / grid).round() * grid
        }
    };
    let origin = novo_core::Point::new(
        snap(top_left.x - bounds.min.x, top_left.x < want.x - 0.5),
        snap(top_left.y - bounds.min.y, top_left.y < want.y - 0.5),
    );
    (origin, moved)
}

use novo_parts::connect_note;

impl PlaceWindow {
    /// The macros as the command field searches them. The starters are put
    /// in the library the first time; the list is read from disk at most
    /// every few seconds, not on every keystroke.
    pub(crate) fn palette_entries(&mut self) -> Vec<novo_workflow::palette::MacroEntry> {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(5);
        if self.palette.0.is_some_and(|at| at.elapsed() < EVERY) {
            return self.palette.1.clone();
        }
        let Some(library) = &self.library else {
            return Vec::new();
        };
        if !self.started {
            self.started = true;
            if let Err(e) = library.install_standard() {
                self.status = format!("Starter macros: {e}");
            }
        }
        let entries = library
            .search("")
            .into_iter()
            .map(|e| novo_workflow::palette::MacroEntry {
                words: format!("{} {}", e.tags.join(" "), e.description).to_lowercase(),
                detail: e.description,
                folder: e.folder,
                name: e.name,
            })
            .collect();
        self.palette = (Some(std::time::Instant::now()), entries);
        self.palette.1.clone()
    }

    pub(crate) fn new(library: Option<MacroLibrary>) -> Self {
        PlaceWindow {
            open: false,
            library,
            started: false,
            palette: (None, Vec::new()),
            query: String::new(),
            selected: None,
            keep_numbers: false,
            parts: Vec::new(),
            connect: String::new(),
            carry_parts: true,
            values: Vec::new(),
            mounting: None,
            shown: None,
            status: String::new(),
            ghost: None,
            anchor: None,
        }
    }

    /// Files in the library that are not readable macros, one line each, so a
    /// macro is never silently missing from the list (a search shows only
    /// what matches).
    pub(in crate::app) fn problem_rows(&self) -> Vec<String> {
        if !self.query.trim().is_empty() {
            return Vec::new();
        }
        self.library
            .as_ref()
            .map(|l| {
                l.problems()
                    .iter()
                    .map(super::browser::problem_line)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn entries(&self) -> Vec<MacroEntry> {
        self.library
            .as_ref()
            .map(|l| l.search(&self.query))
            .unwrap_or_default()
    }

    fn options(&self) -> PlaceOptions {
        PlaceOptions {
            parts: if self.carry_parts {
                self.parts.clone()
            } else {
                Vec::new()
            },
            values: self.values.clone(),
            wire_numbers: if self.keep_numbers {
                WireNumbers::Keep
            } else {
                WireNumbers::Clear
            },
            grid: None,
        }
    }

    /// Picks a macro and loads its parameters with their defaults.
    pub(in crate::app) fn select(&mut self, path: &str) {
        self.selected = Some(path.to_owned());
        self.shown = None;
        let file = self.library.as_ref().and_then(|l| l.load(path).ok());
        self.parts = file
            .as_ref()
            .and_then(|f| f.extra.get("parts"))
            .map(macro_place::parts_from_json)
            .unwrap_or_default();
        self.mounting = file.as_ref().and_then(|f| f.mounting());
        self.connect = file
            .as_ref()
            .and_then(|f| f.extra.get("notes"))
            .and_then(|n| n.as_str())
            .map(connect_note)
            .unwrap_or_default();
        self.values = file
            .map(|f| {
                f.definition
                    .parameters
                    .iter()
                    .map(|p| (p.name.clone(), p.default.clone()))
                    .collect()
            })
            .unwrap_or_default();
    }
}

impl PlaceWindow {
    /// The preview line of the picked macro, once it is computed.
    #[cfg(test)]
    pub(in crate::app) fn preview_text(&self) -> Option<String> {
        match &self.shown.as_ref()?.report {
            Ok(report) => Some(describe(report)),
            Err(reason) => Some(reason.clone()),
        }
    }
}

impl Default for PlaceWindow {
    fn default() -> Self {
        PlaceWindow::new(MacroLibrary::user())
    }
}

/// Shown in the Place window under the preview of a macro with PLC channel
/// symbols: the symbols alone give no addresses, so the I/O list and PLC
/// overview stay empty.
const PLC_CARD_NOTE: &str = "Symbols only, no I/O addresses";

/// The "?" text that goes with [`PLC_CARD_NOTE`].
const PLC_CARD_HELP: &str =
    "Symbols only: no addresses or I/O list until you add a PLC card (Draw > Add PLC card).";

/// Whether the macro draws PLC input or output channels (not just a supply
/// or CPU), which need a registered card to show in the I/O list.
pub(crate) fn draws_plc_channels(definition: &BlockDefinition) -> bool {
    definition.members.iter().any(|m| {
        matches!(m, Record::Symbol(s) if
            s.symbol.0.starts_with("iec/plc/")
                && (s.symbol.0.ends_with("_input") || s.symbol.0.ends_with("_output")))
    })
}

/// How many of the placed symbols have their origin outside the sheet.
fn off_sheet_count(project: &novo_core::Project, page: novo_core::PageId, ids: &[AnyId]) -> usize {
    let Some(page) = project.page(page) else {
        return 0;
    };
    let (w, h) = page.format.size_mm();
    ids.iter()
        .filter_map(|id| match id {
            AnyId::Symbol(s) => project.symbol(*s),
            _ => None,
        })
        .filter(|s| {
            let o = s.placement.origin;
            o.x < 0.0 || o.y < 0.0 || o.x > w || o.y > h
        })
        .count()
}

/// The preview line: what a placement will do.
pub(crate) fn describe(report: &Report) -> String {
    let tags: Vec<String> = report.tags.iter().map(|t| t.to_string()).collect();
    let mut text = if tags.is_empty() {
        "No devices".to_owned()
    } else {
        format!("Takes {}", tags.join(", "))
    };
    if !report.kept_wire_numbers.is_empty() {
        text += &format!(" · wire numbers {}", report.kept_wire_numbers.join(", "));
    } else if report.cleared_wires > 0 {
        text += &format!(" · {} wires without a number", report.cleared_wires);
    }
    if !report.clashes.is_empty() {
        text += &format!(" · already used: {}", report.clashes.join(", "));
    }
    if report.parts_assigned > 0 {
        let n = report.parts_assigned;
        text += &format!(" · {n} {} assigned", if n == 1 { "part" } else { "parts" });
    }
    text
}

/// Takes the potential feeds and interruption points out of a selection: they are the page's
/// connections to the rest of the project, not part of the circuit, so a macro leaves them behind.
/// Says what was left out, `None` when nothing was.
fn leave_out_connections(
    project: &novo_core::Project,
    selection: &mut Vec<AnyId>,
) -> Option<String> {
    use novo_core::SymbolRole;
    let (mut feeds, mut jumps) = (0, 0);
    selection.retain(|id| {
        let AnyId::Symbol(s) = id else { return true };
        match project.symbol(*s).map(|s| &s.role) {
            Some(SymbolRole::PotentialFeed { .. }) => feeds += 1,
            Some(SymbolRole::Interruption { .. }) => jumps += 1,
            _ => return true,
        }
        false
    });
    let found = counted(&[
        (feeds, "potential feed", "potential feeds"),
        (jumps, "interruption point", "interruption points"),
    ]);
    (!found.is_empty())
        .then(|| format!("Left out {found}: they connect the page to the rest of the project."))
}

/// "2 terminals, 1 potential feed", skipping what there is none of.
fn counted(kinds: &[(usize, &str, &str)]) -> String {
    let said: Vec<String> = kinds
        .iter()
        .filter(|(n, ..)| *n > 0)
        .map(|&(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
        .collect();
    said.join(", ")
}

/// Why the selection cannot be a macro when it holds terminals: they belong
/// to the whole project's strips, so two placements would be tied together.
/// `None` when it holds none.
fn project_wide_in(project: &novo_core::Project, selection: &[AnyId]) -> Option<String> {
    use novo_core::SymbolRole;
    let terminals = selection
        .iter()
        .filter(|id| {
            let AnyId::Symbol(s) = id else { return false };
            let role = project.symbol(*s).map(|s| &s.role);
            matches!(role, Some(SymbolRole::Terminal { .. }))
        })
        .count();
    if terminals == 0 {
        return None;
    }
    let found = counted(&[(terminals, "terminal", "terminals")]);
    Some(format!(
        "The selection holds {found}, which belong to the whole project and cannot be in a macro. Deselect them (Ctrl+click) and save again."
    ))
}

impl NovoApp {
    /// `macro.save`: asks for a name and stores the selection as a macro.
    pub(in crate::app) fn open_macro_save(&mut self, name: Option<&str>) {
        let selection = self.selection();
        if selection.is_empty() {
            self.message(Level::Info, "Select the circuit to save as a macro first");
            return;
        }
        let hint = name
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| self.suggested_macro_name(&selection));
        self.wb.macro_windows.save = Some(SaveDraft {
            name: hint,
            description: String::new(),
            error: None,
            exists: false,
            focused: false,
        });
    }

    /// The description of the first selected device, or `macro`.
    fn suggested_macro_name(&self, selection: &[AnyId]) -> String {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return "macro".into();
        };
        selection
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => project.symbol(*s),
                _ => None,
            })
            .filter_map(|s| match s.role {
                novo_core::SymbolRole::Device { device, .. } => project.device(device),
                _ => None,
            })
            .map(|d| d.description.trim().to_owned())
            .find(|d| !d.is_empty())
            .unwrap_or_else(|| "macro".into())
    }

    pub(in crate::app) fn macro_save_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.wb.macro_windows.save.take() else {
            return;
        };
        let mut save = false;
        let mut replace = false;
        if !draft.focused {
            // Docked under the Learn card and the Inspector, the form's Save sat below the
            // fold at 1366: the Inspector folds while the form opens.
            crate::app::panel_dock::set_folded(ctx, "inspector", true);
        }
        let mut save_button = None;
        let modal =
            crate::app::panel::modal(ctx, "macro_save", "Save as macro", [380.0, 0.0], |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Keeps the selected circuit in your library, to place on any page.",
                );
                ui.add_space(8.0);
                ui.label("Name");
                let text = ui.add(
                    egui::TextEdit::singleline(&mut draft.name)
                        .hint_text("Motor starter")
                        .desired_width(f32::INFINITY),
                );
                // A window's first frame is laid out hidden and drops a focus
                // request: ask until the field has it, once.
                if !draft.focused {
                    if text.has_focus() {
                        draft.focused = true;
                    } else {
                        text.request_focus();
                        ui.ctx().request_repaint();
                    }
                }
                if text.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                ui.add_space(6.0);
                ui.label("Description");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.description).desired_width(f32::INFINITY),
                );
                if let Some(error) = &draft.error {
                    ui.add_space(4.0);
                    novo_theme::widgets::banner(
                        ui,
                        novo_theme::widgets::Level::Error,
                        error,
                        |_| {},
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let button = ui
                        .add_enabled_ui(!draft.name.trim().is_empty(), |ui| {
                            novo_theme::widgets::primary_button(ui, "Save")
                        })
                        .inner;
                    if button.clicked() {
                        save = true;
                    }
                    save_button = Some(button);
                    if draft.exists
                        && ui
                            .button(format!("Replace “{}”", draft.name.trim()))
                            .clicked()
                    {
                        replace = true;
                    }
                    ui.weak("Enter saves · Esc cancels");
                });
            });
        if let Some(button) = &save_button {
            // Enter in the name field saves as the button does: either is the learner confirming.
            self.anchor_clicked(
                "macro.save_confirm",
                button.rect,
                "Save macro",
                save || replace,
            );
        }
        if modal.should_close() {
            return;
        }
        if replace {
            self.submit_macro_replace(draft);
        } else if save {
            self.submit_macro_save(draft);
        } else {
            self.wb.macro_windows.save = Some(draft);
        }
    }

    /// Captures the selection and writes it to the library. On a refusal
    /// the window stays, saying why.
    pub(crate) fn submit_macro_save(&mut self, draft: SaveDraft) {
        self.write_macro(draft, false);
    }

    /// Writes the selection over the macro of the same name; its revision
    /// goes up by one.
    pub(crate) fn submit_macro_replace(&mut self, draft: SaveDraft) {
        self.write_macro(draft, true);
    }

    fn write_macro(&mut self, mut draft: SaveDraft, replace: bool) {
        let name = draft.name.trim().to_owned();
        let result = self.save_selection_as_macro(&name, draft.description.trim(), replace);
        match result {
            Ok((path, left_out)) => {
                let mut said = format!("Saved macro {path}");
                if let Some(left_out) = left_out {
                    said = format!("{said}. {left_out}");
                }
                self.message(Level::Info, said);
                self.learn_signal("macro_saved");
                self.learn_file(crate::app::learn::files::FileWork::Written, "");
            }
            Err((reason, exists)) => {
                draft.error = Some(reason);
                draft.exists = exists;
                self.wb.macro_windows.save = Some(draft);
            }
        }
    }

    /// Saves, or with `replace` writes over the macro of that name. The
    /// error says whether the name was taken.
    fn save_selection_as_macro(
        &mut self,
        name: &str,
        description: &str,
        replace: bool,
    ) -> Result<(String, Option<String>), (String, bool)> {
        let plain = |e: String| (e, false);
        let mut selection = self.selection();
        let project = self
            .backend
            .document()
            .map(|d| d.project())
            .ok_or_else(|| plain("No project is open".into()))?;
        let left_out = leave_out_connections(project, &mut selection);
        if selection.is_empty() {
            return Err(plain(
                "Select a circuit: feeds and interruption points cannot be a macro on their own."
                    .into(),
            ));
        }
        if let Some(reason) = project_wide_in(project, &selection) {
            return Err(plain(reason));
        }
        let definition = macro_place::capture(project, name, description, &selection)
            .map_err(|e| plain(e.to_string()))?;
        let library = self
            .wb
            .macro_windows
            .place
            .library
            .as_ref()
            .ok_or_else(|| plain("There is no macro folder on this computer".into()))?;
        let parts = macro_place::captured_parts(project, &definition);
        let mut file = MacroFile::new(definition).with_author(self.settings.initials.clone());
        // Carried parts make the file format version 2.
        file.set_parts(
            &parts
                .iter()
                .map(|p| novo_parts::MacroPart {
                    device: p.device.raw(),
                    manufacturer: p.manufacturer.clone(),
                    order_number: p.order_number.clone(),
                    type_number: p.type_number.clone(),
                    description: p.description.clone(),
                })
                .collect::<Vec<_>>(),
        );
        if replace {
            // The file `save` refused is the top-level macro of this name;
            // its path comes from the library, not from the raw name, which
            // `save` cleans (a `/` becomes `_`).
            let (entries, _) = library.list();
            let path = entries
                .into_iter()
                .find(|e| e.folder.is_empty() && e.name == file.name)
                .map(|e| e.path)
                .ok_or_else(|| plain(format!("No macro called {name} to replace")))?;
            library
                .replace(&path, &file)
                .map_err(|e| plain(e.to_string()))?;
            return Ok((path, left_out));
        }
        let saved = library.save("", &file).map_err(|e| {
            let exists = matches!(e, novo_parts::MacroError::Exists(_));
            let text = if exists {
                format!("A macro called {name} already exists")
            } else {
                e.to_string()
            };
            (text, exists)
        })?;
        Ok((saved, left_out))
    }

    /// `macro.place`: opens the window that picks a macro and previews it.
    pub(in crate::app) fn open_macro_place(&mut self, query: Option<&str>) {
        let win = &mut self.wb.macro_windows.place;
        win.status.clear();
        if let Some(query) = query {
            win.query = query.trim().to_owned();
        }
        if !win.started {
            win.started = true;
            if let Some(Err(e)) = win.library.as_ref().map(|l| l.install_standard()) {
                win.status = format!("Starter macros: {e}");
            }
        }
        // A circuit picked by its whole name is already chosen: the preview
        // shows.
        if let Some(name) = query.map(str::trim) {
            let found = win
                .entries()
                .into_iter()
                .find(|e| e.name.eq_ignore_ascii_case(name));
            if let Some(entry) = found {
                win.select(&entry.path);
            }
        }
        win.open = true;
    }

    pub(in crate::app) fn macro_place_window(&mut self, ctx: &egui::Context) {
        if !self.wb.macro_windows.place.open {
            self.wb.macro_windows.place.anchor = None;
            ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("macro_place_search_focused")));
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            // Esc clears the search first, then closes the window.
            if self.wb.macro_windows.place.query.is_empty() {
                self.wb.macro_windows.place.open = false;
                return;
            }
            self.wb.macro_windows.place.query.clear();
        }
        let page = self.macro_target_page();
        let view = self.macro_view(page);
        // Recompute the preview when the pick, the options or the drawing
        // changed; the clone behind it is not paid for on every frame.
        if let (Some(project), Some(page)) = (self.backend.document().map(|d| d.project()), page) {
            let win = &mut self.wb.macro_windows.place;
            if let Some(path) = win.selected.clone() {
                let key = (
                    path.clone(),
                    project.revision(),
                    win.keep_numbers,
                    win.carry_parts,
                    win.values.clone(),
                );
                if win.shown.as_ref().is_none_or(|s| s.key != key) {
                    let loaded = win
                        .library
                        .as_ref()
                        .ok_or_else(|| "No macro folder".to_owned())
                        .and_then(|l| l.definition_for_project(&path).map_err(|e| e.to_string()));
                    win.shown = loaded.ok().map(|definition| {
                        let (origin, _) = macro_place::origin_in_view(
                            project,
                            page,
                            macro_place::definition_bounds(&definition),
                            &view,
                            PLACE_GAP,
                        );
                        let report = macro_place::preview(
                            project,
                            &definition,
                            page,
                            origin,
                            &win.options(),
                        )
                        .map_err(|e| e.to_string());
                        Shown {
                            key,
                            definition,
                            report,
                        }
                    });
                }
            } else {
                // Nothing picked: no preview left over from an earlier pick.
                win.shown = None;
            }
        }
        let mut open = true;
        let mut pick: Option<String> = None;
        let mut place = false;
        let can_place = page.is_some();
        let win = &mut self.wb.macro_windows.place;
        let entries = win.entries();
        let problems = win.problem_rows();
        let mut search_rect = None;
        let window = crate::app::panel::dialog(ctx, "Place macro", [420.0, 580.0])
            .tall()
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                // A name in front, so the field can be pointed at once it holds text (B5-36).
                let search = ui
                    .horizontal(|ui| {
                        let label = ui.label("Search");
                        ui.add(
                            egui::TextEdit::singleline(&mut win.query)
                                .hint_text("Search macros")
                                .desired_width(f32::INFINITY),
                        )
                        .labelled_by(label.id)
                    })
                    .inner;
                search_rect = Some(search.rect);
                // Typing starts in the field, not in the canvas shortcuts.
                let focused = egui::Id::new("macro_place_search_focused");
                // Ask until the field really holds focus: the first frames after the command
                // palette closes can hand it back.
                if !ui.data(|d| d.get_temp::<bool>(focused)).unwrap_or(false) {
                    if search.has_focus() {
                        ui.data_mut(|d| d.insert_temp(focused, true));
                    } else {
                        search.request_focus();
                        ui.ctx().request_repaint();
                    }
                }
                ui.add_space(4.0);
                for line in &problems {
                    ui.colored_label(crate::theme::ui_palette().error, line);
                }
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .show(ui, |ui| {
                        if entries.is_empty() && problems.is_empty() {
                            ui.weak("No macros");
                            crate::app::window_help::add(
                                ui.ctx(),
                                "Select a circuit and use Save as macro.",
                            );
                        }
                        let mut folder: Option<&str> = None;
                        for entry in &entries {
                            if folder != Some(entry.folder.as_str()) {
                                folder = Some(entry.folder.as_str());
                                if !entry.folder.is_empty() {
                                    novo_theme::widgets::section_label(ui, &entry.folder);
                                }
                            }
                            let selected = win.selected.as_deref() == Some(entry.path.as_str());
                            let clicked = novo_theme::widgets::row(ui, selected, |ui| {
                                ui.label(
                                    egui::RichText::new(&entry.name)
                                        .family(novo_theme::fonts::strong_family()),
                                );
                            })
                            .on_hover_text(&entry.description)
                            .clicked();
                            if clicked {
                                pick = Some(entry.path.clone());
                            }
                        }
                    });
                ui.separator();
                // The details scroll so the Place button below stays on screen.
                egui::ScrollArea::vertical()
                    .id_salt("place_details")
                    .auto_shrink([false, true])
                    .max_height((ui.available_height() - 80.0).max(220.0))
                    // Docked in a short pane this showed nothing of the picked macro's
                    // boxes (B7-403, PC2-290): it keeps a height and the pane scrolls.
                    .min_scrolled_height(220.0)
                    .show(ui, |ui| match &win.shown {
                        None if win.selected.is_some() && !can_place => {
                            ui.weak("Open a drawing page to place this macro");
                        }
                        None if win.selected.is_some() => {
                            ui.weak("Could not read this macro");
                        }
                        None => {
                            ui.weak("No macro picked");
                            crate::app::window_help::add(
                                ui.ctx(),
                                "Pick a macro to see what it will do.",
                            );
                        }
                        Some(shown) => {
                            if !shown.definition.description.is_empty() {
                                crate::app::window_help::add(
                                    ui.ctx(),
                                    shown.definition.description.clone(),
                                );
                            }
                            // What to connect, in the open: a hover alone was
                            // never read.
                            if !win.connect.is_empty() {
                                ui.add(
                                    egui::Label::new(egui::RichText::new(&win.connect).weak())
                                        .wrap(),
                                );
                                // An example to start from, said where the circuit is
                                // chosen, not only in a note nobody opens.
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(novo_parts::EXAMPLE_CAVEAT).weak(),
                                    )
                                    .wrap(),
                                );
                            }
                            for parameter in &shown.definition.parameters {
                                if let Some((_, value)) =
                                    win.values.iter_mut().find(|(n, _)| *n == parameter.name)
                                {
                                    ui.horizontal(|ui| {
                                        ui.label(&parameter.name);
                                        match value {
                                            Value::Float(v) => {
                                                ui.add(novo_theme::kit::NumberField::new(v));
                                            }
                                            Value::Int(v) => {
                                                novo_theme::kit::integer_field(
                                                    ui,
                                                    v,
                                                    "",
                                                    i64::MIN..=i64::MAX,
                                                );
                                            }
                                            Value::Bool(v) => {
                                                ui.checkbox(v, "");
                                            }
                                            Value::Text(v) => {
                                                ui.text_edit_singleline(v);
                                            }
                                        }
                                        if !parameter.description.is_empty() {
                                            crate::app::window_help::add(
                                                ui.ctx(),
                                                format!(
                                                    "{}: {}",
                                                    parameter.name, parameter.description
                                                ),
                                            );
                                        }
                                    });
                                }
                            }
                            if let Some(view) = &win.mounting {
                                let texts: Vec<(String, String)> = win
                                    .values
                                    .iter()
                                    .map(|(n, v)| {
                                        let v = match v {
                                            Value::Float(v) => v.to_string(),
                                            Value::Int(v) => v.to_string(),
                                            Value::Bool(v) => v.to_string(),
                                            Value::Text(v) => v.clone(),
                                        };
                                        (n.clone(), v)
                                    })
                                    .collect();
                                egui::CollapsingHeader::new(super::mounting::HEADER)
                                    .id_salt("place_mounting")
                                    .show(ui, |ui| super::mounting::show(ui, view, &texts));
                            }
                            ui.checkbox(&mut win.keep_numbers, "Keep the macro's wire numbers");
                            if !win.parts.is_empty() {
                                let n = win.parts.len();
                                let label = format!(
                                    "Assign its {n} {}",
                                    if n == 1 { "part" } else { "parts" }
                                );
                                ui.checkbox(&mut win.carry_parts, label);
                            }
                            match &shown.report {
                                Ok(report) => {
                                    ui.label(describe(report));
                                    if draws_plc_channels(&shown.definition) {
                                        crate::app::window_help::add(ui.ctx(), PLC_CARD_HELP);
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(PLC_CARD_NOTE)
                                                    .color(crate::theme::ui_palette().warning),
                                            )
                                            .wrap(),
                                        );
                                    }
                                }
                                Err(reason) => {
                                    novo_theme::widgets::banner(
                                        ui,
                                        novo_theme::widgets::Level::Error,
                                        reason,
                                        |_| {},
                                    );
                                }
                            }
                        }
                    });
                if !win.status.is_empty() {
                    ui.weak(&win.status);
                }
                ui.add_space(6.0);
                let ready = can_place && win.shown.as_ref().is_some_and(|s| s.report.is_ok());
                let button = ui
                    .add_enabled_ui(ready, |ui| novo_theme::widgets::primary_button(ui, "Place"))
                    .inner
                    .on_disabled_hover_text("Open a page and pick a macro");
                super::super::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "macro.place_button",
                    "Place button",
                    &button,
                );
                if button.clicked() {
                    place = true;
                }
            });
        if let Some(window) = window {
            self.anchor("macro.place", window.response.rect, "Place macro");
            if let Some(rect) = search_rect {
                self.anchor("macros.place_search", rect, "Search macros");
            }
        }
        if let Some(path) = pick {
            self.wb.macro_windows.place.select(&path);
        }
        if place {
            self.pick_up_picked_macro();
        }
        if !open {
            self.wb.macro_windows.place.open = false;
        }
    }

    /// Where on `page` a macro can go: the part on screen, where the pointer
    /// last was on the drawing, the sheet and the grid step. Nothing is on
    /// screen when another page is shown.
    pub(in crate::app) fn macro_view(
        &self,
        page: Option<novo_core::PageId>,
    ) -> macro_place::PlaceView {
        let Some(view) = self.canvas.schematic_ref() else {
            return macro_place::PlaceView::default();
        };
        let mut place = macro_place::PlaceView {
            grid: view.editor.grid,
            ..Default::default()
        };
        let Some(page) = page.filter(|&p| Some(p) == self.current_page) else {
            return place;
        };
        let viewport = &view.canvas.viewport;
        let corner = |v: novo_canvas::Vec2| {
            let w = viewport.screen_to_world(v);
            novo_core::Point::new(f64::from(w.x), f64::from(w.y))
        };
        place.visible = Some((corner(novo_canvas::Vec2::ZERO), corner(viewport.size)));
        // The pointer is on the palette or the Place button by now: where it
        // last was on this page's drawing is where the person was aiming.
        place.pointer = self
            .wb
            .pointer
            .last
            .filter(|&(p, _)| p == page)
            .map(|(_, at)| at);
        // Options from a circuit ghost: where the ghost was on screen, which
        // is the same drawing point unless the docked form moved the view.
        if let (Some(anchor), Some((_, rect))) = (
            self.wb.macro_windows.place.anchor,
            self.wb.pointer.canvas_area,
        ) {
            let local = anchor - rect.min;
            let w = viewport.screen_to_world(novo_canvas::Vec2::new(local.x, local.y));
            place.pointer = Some(novo_core::Point::new(f64::from(w.x), f64::from(w.y)));
        }
        place.sheet = self
            .backend
            .document()
            .and_then(|d| d.project().page(page).map(|p| p.format.size_mm()));
        place
    }

    /// The page a macro goes on: the open page, or the first drawing page
    /// when the open page is generated from the model.
    pub(in crate::app) fn macro_target_page(&self) -> Option<novo_core::PageId> {
        let current = self.current_page?;
        let project = self.backend.document()?.project();
        let generated =
            |p: &novo_core::Page| matches!(p.kind, novo_core::PageKind::Generated { .. });
        match project.page(current) {
            Some(p) if !generated(p) => Some(current),
            _ => project
                .pages_in_order()
                .into_iter()
                .find(|p| !generated(p))
                .map(|p| p.id),
        }
    }

    /// `Target::Macro` from Ctrl+K or Q: the circuit follows the pointer as a
    /// ghost and a click places it. The Place macro window stays reachable
    /// from the strip beside the ghost, for parameters.
    pub(in crate::app) fn begin_macro_ghost(&mut self, name: &str) {
        self.begin_macro_ghost_with(name, 1, &[]);
    }

    /// The same with typed values (`4kW`, `400V`) for the parameters of that
    /// unit and a number of copies (`x3`) placed side by side by one click.
    pub(in crate::app) fn begin_macro_ghost_with(
        &mut self,
        name: &str,
        copies: usize,
        typed: &[String],
    ) {
        let Some(page) = self.macro_target_page() else {
            self.open_macro_place(Some(name));
            return;
        };
        let win = &mut self.wb.macro_windows.place;
        if !win.started {
            win.started = true;
            if let Some(Err(e)) = win.library.as_ref().map(|l| l.install_standard()) {
                win.status = format!("Starter macros: {e}");
            }
        }
        let Some(entry) = win
            .library
            .as_ref()
            .and_then(|l| l.search("").into_iter().find(|e| e.name == name))
        else {
            self.open_macro_place(Some(name));
            return;
        };
        win.select(&entry.path);
        let loaded = win
            .library
            .as_ref()
            .and_then(|l| l.definition_for_project(&entry.path).ok())
            .map(|mut d| {
                // The installed copy of a shipped starter has the same typed and calculated
                // parameters as the shipped one.
                novo_workflow::parametric::enrich_starter(&mut d);
                d
            });
        let Some(definition) = loaded else {
            self.open_macro_place(Some(name));
            return;
        };
        let mut options = win.options();
        for token in typed {
            let digits = token
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .count();
            let (number, unit) = token.split_at(digits);
            let Some(param) = novo_workflow::parametric::params(&definition)
                .into_iter()
                .find(|p| p.spec.unit.eq_ignore_ascii_case(unit))
            else {
                continue;
            };
            let value = match number.parse::<i64>() {
                Ok(n) if !matches!(param.default, novo_core::Value::Float(_)) => {
                    novo_core::Value::Int(n)
                }
                _ => match number.parse::<f64>() {
                    Ok(f) => novo_core::Value::Float(f),
                    Err(_) => continue,
                },
            };
            options.values.retain(|(n, _)| *n != param.name);
            options.values.push((param.name, value));
        }
        // Calculated parameters (the rated current) follow from the typed values.
        let asked: Vec<_> = novo_workflow::parametric::asked_values(&definition, &options.values)
            .into_iter()
            .collect();
        if let Ok(all) = novo_workflow::parametric::resolve(
            &definition,
            &asked,
            &novo_workflow::expr::Vars::default(),
        ) {
            options.values = all;
        }
        if !self.start_macro_ghost(
            page,
            entry.path,
            entry.name.clone(),
            definition,
            options,
            copies,
        ) {
            self.open_macro_place(Some(name));
        }
    }

    /// The Place button of the Place macro window: the picked circuit, with
    /// the values of the form, follows the pointer like one from Ctrl+K, and a
    /// click on the sheet places it (Esc drops it). When there is no drawing
    /// to hold it, it is placed in the part of the page on screen as before.
    pub(in crate::app) fn pick_up_picked_macro(&mut self) {
        // The form was opened from a ghost with Options: the person already
        // chose the spot, so Place puts it there.
        if self.wb.macro_windows.place.anchor.is_some() {
            self.place_picked_macro();
            return;
        }
        let win = &self.wb.macro_windows.place;
        let (Some(path), Some(shown)) = (win.selected.clone(), win.shown.as_ref()) else {
            self.refuse(
                Level::Warning,
                "Nothing was placed: pick a macro in the list first",
            );
            return;
        };
        let definition = shown.definition.clone();
        let options = win.options();
        let name = definition.name.clone();
        let Some(page) = self.macro_target_page() else {
            self.place_picked_macro();
            return;
        };
        if self.start_macro_ghost(page, path, name.clone(), definition, options, 1) {
            self.message(
                Level::Info,
                format!("Click on the sheet to place {name} · Esc cancels"),
            );
            // The window steps aside so the sheet shows; Options on the
            // ghost's strip brings it back.
            self.wb.macro_windows.place.open = false;
        } else {
            self.place_picked_macro();
        }
    }

    /// Puts `definition` on the pointer as a ghost; `false` when nothing can
    /// be drawn to follow it (no drawing on screen).
    fn start_macro_ghost(
        &mut self,
        page: novo_core::PageId,
        path: String,
        name: String,
        definition: BlockDefinition,
        mut options: PlaceOptions,
        copies: usize,
    ) -> bool {
        // The ghost is drawn as it will land: on the editor's grid.
        if let Some(view) = self.canvas.schematic() {
            options.grid = Some(view.editor.grid);
        }
        let outline = self
            .backend
            .document()
            .and_then(|d| ghost_outline(d.project(), &definition, page, &options));
        let (Some((symbols, paths)), Some(view)) = (outline, self.canvas.schematic()) else {
            return false;
        };
        // The pointer holds the top-left of what the circuit draws, so the
        // ghost sits under the cursor.
        let bounds = macro_place::definition_bounds(&definition);
        let reach = macro_place::SYMBOL_REACH;
        let anchor = novo_core::Point::new(bounds.min.x + reach, bounds.min.y + reach);
        view.editor.begin_paste(symbols, paths, anchor);
        self.wb.clip.pending = None;
        self.wb.macro_windows.place.ghost = Some(Ghost {
            path,
            name,
            definition,
            options,
            copies: copies.max(1),
            screen: None,
            moved: false,
        });
        true
    }

    /// Every frame: keeps the ghost on the sheet and clear of the title
    /// block, the way the click will place it, so what is drawn is what lands.
    pub(in crate::app) fn keep_macro_ghost_on_sheet(&mut self) {
        let Some(ghost) = &self.wb.macro_windows.place.ghost else {
            return;
        };
        let bounds = macro_place::definition_bounds(&ghost.definition);
        let copies = ghost.copies;
        let size = self
            .macro_target_page()
            .and_then(|p| self.backend.document()?.project().page(p))
            .map(|p| p.format.size_mm());
        let Some(view) = self.canvas.schematic() else {
            return;
        };
        let grid = view.editor.grid;
        let landing = view.editor.cursor().map(|at| {
            let (origin, moved) = ghost_landing(at, row_bounds(bounds, copies, grid), size, grid);
            let reach = macro_place::SYMBOL_REACH;
            let hold = novo_core::Point::new(
                origin.x + bounds.min.x + reach,
                origin.y + bounds.min.y + reach,
            );
            (hold, moved)
        });
        view.editor.hold_paste_at(landing.map(|(h, _)| h));
        let moved = landing.is_some_and(|(_, moved)| moved);
        if let Some(ghost) = self.wb.macro_windows.place.ghost.as_mut() {
            ghost.moved = moved;
        }
    }

    /// The click that places the ghost circuit, or the Esc that dropped it.
    /// `true` when the ghost took the click.
    pub(in crate::app) fn after_macro_ghost(&mut self) -> bool {
        if self.wb.macro_windows.place.ghost.is_none() {
            return false;
        }
        let Some(view) = self.canvas.schematic() else {
            return false;
        };
        let at = view.editor.take_paste_request();
        let pasting = view.editor.pasting();
        let grid = view.editor.grid;
        match at {
            Some(at) => {
                if let Some(ghost) = self.wb.macro_windows.place.ghost.take() {
                    // A click outside the sheet drops the ghost and changes
                    // nothing, and says so.
                    let size = self
                        .macro_target_page()
                        .and_then(|p| self.backend.document()?.project().page(p))
                        .map(|p| p.format.size_mm());
                    if size.is_some_and(|(w, h)| at.x < 0.0 || at.y < 0.0 || at.x > w || at.y > h) {
                        self.refuse(
                            Level::Warning,
                            format!(
                                "{} was not placed: the click was outside the sheet. Pick it up again and click on the sheet",
                                ghost.name
                            ),
                        );
                        return true;
                    }
                    // The click puts the top-left of what the circuit draws
                    // there, kept on the sheet and clear of the title block,
                    // with the origin on the grid: where the ghost was drawn.
                    let bounds = macro_place::definition_bounds(&ghost.definition);
                    let row = row_bounds(bounds, ghost.copies, grid);
                    let (origin, _) = ghost_landing(at, row, size, grid);
                    let step = copy_step(bounds, grid);
                    let more: Vec<novo_core::Point> = (1..ghost.copies)
                        .map(|n| novo_core::Point::new(origin.x + step * n as f64, origin.y))
                        .collect();
                    self.place_definition(ghost.definition, ghost.options, Some(origin), &more);
                }
            }
            // Esc, another tool or another page put the circuit down.
            None if !pasting => {
                if let Some(ghost) = self.wb.macro_windows.place.ghost.take() {
                    self.message(Level::Info, format!("{} was not placed", ghost.name));
                }
            }
            None => {}
        }
        true
    }

    /// `macro.place`: the form. While a circuit is on the pointer (the
    /// status bar chip runs this command) the form opens on that circuit.
    pub(in crate::app) fn macro_place_command(&mut self, argument: Option<&str>) {
        let Some(ghost) = self.wb.macro_windows.place.ghost.take() else {
            self.open_macro_place(argument);
            return;
        };
        if let Some(view) = self.canvas.schematic() {
            view.editor.leave_tool();
        }
        self.open_macro_place(Some(&ghost.name));
        self.wb.macro_windows.place.anchor = ghost.screen;
        self.wb.macro_windows.place.select(&ghost.path);
    }

    /// The name of the circuit on the pointer, for the status bar chip, and
    /// whether it is drawn moved to fit the sheet.
    pub(in crate::app) fn macro_ghost_name(&self) -> Option<(&str, bool)> {
        self.wb
            .macro_windows
            .place
            .ghost
            .as_ref()
            .map(|g| (g.name.as_str(), g.moved))
    }

    /// Places what the window previewed, as one undo step, and selects it.
    pub(in crate::app) fn place_picked_macro(&mut self) {
        let Some(shown) = self.wb.macro_windows.place.shown.take() else {
            return;
        };
        let options = self.wb.macro_windows.place.options();
        self.place_definition(shown.definition, options, None, &[]);
    }

    /// Places `definition` as one undo step and selects it: at `at` when the
    /// person clicked there, else in the part of the page on screen.
    fn place_definition(
        &mut self,
        definition: BlockDefinition,
        options: PlaceOptions,
        at: Option<novo_core::Point>,
        more: &[novo_core::Point],
    ) {
        let dol = definition.name == "dol-starter";
        let Some(page) = self.macro_target_page() else {
            self.refuse_tool(Level::Error,
                "Could not place: the project has no drawing page, only generated pages. Add a page first.",
            );
            return;
        };
        // A macro never lands on a generated page (contents, lists): the
        // first drawing page takes it, and the canvas goes there.
        let moved = self.current_page != Some(page);
        let view = self.macro_view(Some(page));
        // What lands is put on the editor's grid, symbols, junctions and wire
        // corners, whatever the macro was drawn on.
        let mut options = options;
        options.grid = Some(view.grid);
        self.wb.macro_windows.place.anchor = None;
        let name = definition.name.clone();
        let plc_note = draws_plc_channels(&definition);
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let (origin, _) = match at {
            Some(at) => (at, false),
            None => macro_place::origin_in_view(
                doc.project(),
                page,
                macro_place::definition_bounds(&definition),
                &view,
                PLACE_GAP,
            ),
        };
        // The supply circuit in a drawing with no supply: feed its open points.
        let feed_supply =
            name == supply_feeds::SUPPLY_MACRO && !supply_feeds::has_supply(doc.project());
        let mut fed = 0;
        let mut joined = 0;
        let mut copies = Vec::new();
        let result = doc.transact("Place macro", |tx| {
            let placed = macro_place::place_macro(tx, definition.clone(), page, origin, &options)?;
            if feed_supply {
                fed = supply_feeds::feed_open_points(tx, page, placed.instance)?;
            }
            // The supply and the circuit it feeds, in either order.
            joined = supply_feeds::join_starter(tx, page, placed.instance)?;
            // `dol 4kW x3`: the other copies go in the same undo step.
            for &at in more {
                let copy = macro_place::place_macro(tx, definition.clone(), page, at, &options)?;
                supply_feeds::join_starter(tx, page, copy.instance)?;
                copies.push(copy.instance);
            }
            // The wires it brought are numbered by the engine, as the
            // wires of a hand-drawn circuit are; numbers already there stay.
            let scheme = novo_numbering::Scheme::load(tx.project());
            novo_numbering::plan(
                tx.project(),
                &scheme,
                novo_numbering::Mode::Fill,
                &novo_numbering::Scope::Pages(vec![page]),
            )
            .apply(tx)?;
            Ok(placed)
        });
        match result {
            Ok((placed, changes)) => {
                let ids: Vec<AnyId> = copies
                    .iter()
                    .chain([&placed.instance])
                    .filter_map(|&inst| doc.project().block_instance(inst))
                    .flat_map(|i| i.members.iter().map(|m| m.actual))
                    .collect();
                // Symbols that landed beyond the sheet edge print nowhere.
                let off_sheet = off_sheet_count(doc.project(), page, &ids);
                self.changed_outside_canvas(&changes);
                self.learn_signal("macro_placed");
                // The macros lesson asks for this one by name (B7-36).
                if dol {
                    self.learn_signal("dol_starter_placed");
                }
                if moved {
                    self.show_page(page);
                }
                if let Some(view) = self.canvas.schematic() {
                    view.select_ids(&ids);
                    // No room where the person was looking: the view follows. A view too far
                    // out to read what was placed comes closer too (walk on build 8: left at
                    // 25 %). A readable view that already holds it does not move.
                    view.canvas
                        .reveal(ids.iter().map(|&id| novo_canvas::model::item_id(id)));
                }
                let text = if plc_note {
                    format!(
                        "Placed {name} (symbols only: use Draw > Add PLC card for addresses) · {}",
                        describe(&placed.report)
                    )
                } else if fed > 0 && joined > 0 {
                    format!(
                        "Placed {name}, L1 L2 L3 N PE fed · {} joined to the starter's open entries · {}",
                        count_words::wires(joined),
                        describe(&placed.report)
                    )
                } else if fed > 0 {
                    format!(
                        "Placed {name}, L1 L2 L3 N PE fed · now wire its outputs to the starter · {}",
                        describe(&placed.report)
                    )
                } else if joined > 0 {
                    format!(
                        "Placed {name}, {} joined to the Three-phase supply · {}",
                        count_words::wires(joined),
                        describe(&placed.report)
                    )
                } else {
                    format!("Placed {name} · {}", describe(&placed.report))
                };
                // What the circuit leaves for the person to connect, so the
                // warnings it brings are no surprise.
                let open = self
                    .problems()
                    .iter()
                    .filter(|p| {
                        p.kind == novo_checks::ProblemKind::UnconnectedPin
                            && p.at.iter().any(|a| ids.contains(a))
                    })
                    .count();
                let text = if open > 0 && !plc_note {
                    format!(
                        "{text} · {open} {} to connect to a supply (see the Issues list)",
                        if open == 1 { "point" } else { "points" }
                    )
                } else {
                    text
                };
                if off_sheet > 0 {
                    self.refuse(
                        Level::Warning,
                        format!(
                            "{name}: {off_sheet} {} outside the page edge; move {} onto the sheet or use a bigger page",
                            if off_sheet == 1 { "symbol is" } else { "symbols are" },
                            if off_sheet == 1 { "it" } else { "them" }
                        ),
                    );
                }
                // One toast: what was placed, then the parts offer. Two toasts
                // replaced each other and the "Placed ..." line was never read.
                // A card from an earlier placement is out of date: one at a time.
                self.retire_parts_card();
                match self.devices_without_part_note() {
                    // The status line skips a message with a button, so it gets its own:
                    // without it "Click on the sheet to place" stayed up (MAC-STATUS).
                    Some(note) => {
                        self.message(Level::Info, text.clone());
                        self.raise_action(
                            format!("{text} · {note}"),
                            crate::app::MessageAction::ChooseParts,
                        );
                    }
                    None => self.message(Level::Info, text),
                }
                self.wb.macro_windows.place.open = false;
            }
            Err(e) => {
                self.wb.macro_windows.place.status = format!("Could not place: {e}");
                self.refuse_tool(Level::Error, format!("Could not place {name}: {e}"));
            }
        }
    }
}

/// The symbols and wires of `definition` as placed at the page origin, for
/// the ghost that follows the pointer. Computed on a copy of the project.
fn ghost_outline(
    project: &novo_core::Project,
    definition: &BlockDefinition,
    page: novo_core::PageId,
    options: &PlaceOptions,
) -> Option<(Vec<novo_core::SymbolInstance>, Vec<Vec<novo_core::Point>>)> {
    use novo_core::Endpoint;
    let mut copy = project.clone();
    let (placed, _) = copy
        .transact("Ghost", |tx| {
            macro_place::place_macro(
                tx,
                definition.clone(),
                page,
                novo_core::Point::ZERO,
                options,
            )
        })
        .ok()?;
    let instance = copy.block_instance(placed.instance)?;
    let mut symbols = Vec::new();
    let mut wires = Vec::new();
    for m in &instance.members {
        match m.actual {
            AnyId::Symbol(id) => symbols.extend(copy.symbol(id).cloned()),
            AnyId::Wire(id) => wires.extend(copy.wire(id)),
            _ => {}
        }
    }
    let position = |end: Endpoint| match end {
        Endpoint::Free { at } => Some(at),
        Endpoint::Pin { symbol, pin } => copy.symbol(symbol).and_then(|s| s.pin_position(pin)),
        Endpoint::Junction { junction } => copy.junction(junction).map(|j| j.position),
    };
    let paths = wires
        .iter()
        .filter_map(|w| {
            let mut path = vec![position(w.from)?];
            path.extend(w.route.iter().copied());
            path.push(position(w.to)?);
            Some(path)
        })
        .collect();
    Some((symbols, paths))
}

#[cfg(test)]
mod connect_note_tests {
    use novo_parts::connect_note;

    #[test]
    fn the_connect_sentence_is_picked_out_of_the_notes() {
        let notes = "The heater is on while it is humid. Mount it low. You connect: the phase above F1 and neutral. Extra.";
        assert_eq!(
            connect_note(notes),
            "You connect: the phase above F1 and neutral."
        );
        assert_eq!(
            connect_note("Only one sentence here."),
            "Only one sentence here."
        );
        assert_eq!(connect_note(""), "");
    }
}
