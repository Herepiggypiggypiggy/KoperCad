//! Wire numbering: the Wire numbering window (scheme, preview, conflicts)
//! and the palette commands over `novo-numbering`.
//!
//! Where the user finds it: Ctrl+K "wire numbering" opens the window,
//! "number wires" fills what has no number, "renumber wires" starts over
//! with a preview, "check wire numbers" lists duplicates and gaps, and
//! "number wire 105" types a number on the selected wire's net and locks it.
//! The window's Numbers tab lists every net: click a number to type another
//! (fixed, one undo step), Unlock releases it. Nets on revision-locked pages
//! are shown as such and no run touches them.

use eframe::egui;
use novo_core::{AnyId, PageId, WireId};
use novo_numbering::{
    Conflict, ConflictKind, Mode, Plan, Reason, Scheme, SchemeKind, Scope, Severity,
};

use super::{Level, NovoApp};

/// Which wires the window works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScopeChoice {
    Project,
    ThisPage,
    Selection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    /// Every net with its number: see, type, fix and release.
    Numbers,
    Preview,
    Conflicts,
}

/// Which rows the Numbers tab lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Fixed,
    Problems,
    Unnumbered,
}

/// How the Numbers tab orders its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Order {
    Reading,
    Number,
    Potential,
}

/// A change made in the Numbers tab, applied after the window is drawn.
enum RowEdit {
    Type(WireId, String),
    Unlock(WireId),
}

/// The Wire numbering window while it is open.
pub(crate) struct NumberingWindow {
    filter: Filter,
    order: Order,
    /// The net whose number is being typed, with the text so far.
    editing: Option<(WireId, String, bool)>,
    /// The scheme and mode block is open: closed on the Numbers tab so the list has the height.
    settings_open: bool,
    scheme: Scheme,
    /// The scheme the project stored when the window last looked: a change made
    /// elsewhere (Undo) is followed, so the window never shows choices the
    /// project no longer has (F27-3).
    loaded: Scheme,
    mode: Mode,
    scope: ScopeChoice,
    pub(super) tab: Tab,
    /// The plan for the inputs it was made from, at project revision `.0`.
    shown: Option<Shown>,
}

struct Shown {
    revision: u64,
    scheme: Scheme,
    mode: Mode,
    scope: Scope,
    plan: Plan,
}

/// Why the Number button cannot be pressed, when it cannot.
pub(super) fn number_blocked(plan: &novo_numbering::Plan) -> Option<&'static str> {
    plan.is_empty().then_some("Nothing to change")
}

impl NovoApp {
    /// Opens the window; `mode` and `tab` decide what it shows first.
    pub(super) fn open_numbering(&mut self, mode: Mode, tab: Tab) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let scheme = Scheme::load(doc.project());
        // Renumbering starts over, so it opens on the whole project: on a selection of one wire
        // the preview had nothing to change (SC-01).
        let scope = if mode == Mode::Renumber || self.selected_wires().is_empty() {
            ScopeChoice::Project
        } else {
            ScopeChoice::Selection
        };
        self.wb.engineering.numbering = Some(NumberingWindow {
            filter: Filter::All,
            order: Order::Reading,
            editing: None,
            settings_open: tab != Tab::Numbers,
            loaded: scheme.clone(),
            scheme,
            mode,
            scope,
            tab,
            shown: None,
        });
    }

    /// The wires in the canvas selection.
    pub(super) fn selected_wires(&self) -> Vec<WireId> {
        self.selection_or_picked_wire()
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(w),
                _ => None,
            })
            .collect()
    }

    /// "Number wires": numbers every net that has no number with the
    /// project's scheme, or only the selected wires' nets. Existing numbers
    /// are never touched. One undo step.
    pub(super) fn number_wires(&mut self) {
        let picked = self.selected_wires();
        let scope = if picked.is_empty() {
            Scope::Project
        } else {
            Scope::Wires(picked)
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let scheme = Scheme::load(doc.project());
        let plan = novo_numbering::plan(doc.project(), &scheme, Mode::Fill, &scope);
        if plan.is_empty() {
            self.message(Level::Info, "All wires are numbered");
            return;
        }
        let summary = plan.summary();
        match doc.transact("Number wires", |tx| plan.apply(tx)) {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(Level::Info, format!("Wire numbers: {summary}"));
            }
            Err(e) => self.message(Level::Error, format!("Number wires: {e}")),
        }
    }

    /// "Number wire 105": types a number on the selected wire's net and
    /// locks it against numbering runs. An empty number clears it.
    pub(super) fn set_wire_number(&mut self, argument: Option<&str>) {
        let Some(&wire) = self.selected_wires().first() else {
            self.message(Level::Info, "Select a wire first");
            self.learn_command_failed("wires.set_number");
            return;
        };
        let Some(argument) = argument else {
            // From the menu there is no number yet: ask for it. The step ticks when the number is
            // set, not when the prompt opens (walk 2, F28-2).
            self.learn_command_failed("wires.set_number");
            self.wb.engineering.number_prompt = Some(String::new());
            return;
        };
        self.set_wire_number_of(wire, argument);
    }

    /// Types `number` on the net of `wire` and locks it: one undo step.
    pub(super) fn set_wire_number_of(&mut self, wire: WireId, number: &str) {
        let number = number.trim().to_owned();
        // The command ran from the command field with its number, or the prompt confirmed: take
        // the event back below when the number is refused.
        self.learn_command("wires.set_number");
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Set wire number", |tx| {
            novo_numbering::set_number(tx, wire, &number)
        }) {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                let text = if number.is_empty() {
                    "Wire number cleared".to_owned()
                } else {
                    format!("Wire number {number} is fixed: numbering runs leave it alone")
                };
                self.message(Level::Info, text);
            }
            // A refusal already starts with "Wire number: ".
            Err(e @ novo_core::ModelError::Refused { .. }) => {
                self.message(Level::Warning, e.to_string());
                self.learn_command_failed("wires.set_number");
                self.learn.refused_wire = Some(wire);
                self.learn_signal("wire_number_refused");
            }
            Err(e) => {
                self.message(Level::Warning, format!("Wire number: {e}"));
                self.learn_command_failed("wires.set_number");
            }
        }
    }

    /// The one-field "Set wire number" prompt (Edit > Set wire number).
    pub(super) fn number_prompt_window(&mut self, ctx: &egui::Context) {
        let Some(mut text) = self.wb.engineering.number_prompt.take() else {
            return;
        };
        let mut open = true;
        let mut done = false;
        let mut cancel = false;
        super::panel::dialog(ctx, "Set wire number", [320.0, 130.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                ui.label("Number for the selected wire's net (empty clears it):");
                let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(200.0));
                // Read the keys before asking for focus again: a request in the same frame hides
                // that the field was just left, so Enter and Escape would do nothing.
                let left = edit.lost_focus();
                let enter = left && ui.input(|i| i.key_pressed(egui::Key::Enter));
                cancel = left && ui.input(|i| i.key_pressed(egui::Key::Escape));
                if !edit.has_focus() && !left && ui.memory(|m| m.focused().is_none()) {
                    edit.request_focus();
                }
                ui.horizontal(|ui| {
                    done = ui.button("Set").clicked() || enter;
                });
            });
        if cancel {
            return;
        }
        if done {
            self.learn_command("wires.set_number");
            self.set_wire_number(Some(&text));
        } else if open {
            self.wb.engineering.number_prompt = Some(text);
        }
    }

    /// "Unlock wire number": numbering runs may change the selected wires'
    /// nets again.
    pub(super) fn unlock_wire_number(&mut self) {
        let wires = self.selected_wires();
        self.unlock_wires(&wires);
    }

    fn unlock_wires(&mut self, wires: &[WireId]) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let locked: Vec<WireId> = wires
            .iter()
            .copied()
            .filter(|&w| novo_numbering::is_locked(doc.project(), w))
            .collect();
        if locked.is_empty() {
            self.message(Level::Info, "No selected wire has a fixed number");
            return;
        }
        let result = doc.transact("Unlock wire number", |tx| {
            locked
                .iter()
                .try_for_each(|&w| novo_numbering::unlock(tx, w))
        });
        match result {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(Level::Info, "Wire number unlocked");
            }
            Err(e) => self.message(Level::Error, format!("Unlock wire number: {e}")),
        }
    }

    pub(super) fn numbering_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.numbering.take() else {
            return;
        };
        let selected = self.selected_wires();
        let page = self.current_page;
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        // The stored scheme changed under the window (Undo of a numbering that saved
        // it): show what the project has now and drop the mode picked for the old
        // scheme. A change the window made itself leaves both alone.
        let stored_now = Scheme::load(project);
        if stored_now != win.loaded {
            if stored_now != win.scheme {
                win.scheme = stored_now.clone();
                win.mode = Mode::default();
            }
            win.loaded = stored_now;
        }
        let scope = match win.scope {
            ScopeChoice::Project => Scope::Project,
            ScopeChoice::ThisPage => Scope::Pages(page.into_iter().collect::<Vec<PageId>>()),
            ScopeChoice::Selection => Scope::Wires(selected.clone()),
        };
        let stale = win.shown.as_ref().is_none_or(|s| {
            s.revision != project.revision()
                || s.scheme != win.scheme
                || s.mode != win.mode
                || s.scope != scope
        });
        if stale {
            let plan = novo_numbering::plan(project, &win.scheme, win.mode, &scope);
            win.shown = Some(Shown {
                revision: project.revision(),
                scheme: win.scheme.clone(),
                mode: win.mode,
                scope: scope.clone(),
                plan,
            });
        }
        let stored = Scheme::load(project) != win.scheme;
        let mut open = true;
        let mut apply = false;
        let mut save_only = false;
        let mut reveal: Option<WireId> = None;
        let mut row_edit: Option<RowEdit> = None;
        let window = super::panel::dialog(ctx, "Wire numbering", [560.0, 620.0])
            .tall()
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                let mode_name = match win.mode {
                    Mode::Fill => "number new wires",
                    Mode::FillStrict => "also fix off-scheme",
                    Mode::Renumber => "renumber all",
                };
                let wires_name = match win.scope {
                    ScopeChoice::Project => "whole project".to_owned(),
                    ScopeChoice::ThisPage => "this page".to_owned(),
                    ScopeChoice::Selection => format!("selection ({} selected)", selected.len()),
                };
                let summary = format!(
                    "{}, {mode_name}, {wires_name}",
                    win.scheme.kind.label().to_lowercase()
                );
                // Collapsed by default so the net list gets the height. The
                // summary is a line of its own: in the header it was one long
                // line that made the whole window wider than a docked strip.
                let header = egui::CollapsingHeader::new("Scheme and mode")
                    .id_salt("wirenum_settings")
                    .open(Some(win.settings_open))
                    .show(ui, |ui| {
                        novo_theme::widgets::section_label(ui, "Scheme");
                        scheme_ui(ui, &mut win.scheme);
                        ui.add_space(8.0);
                        novo_theme::widgets::section_label(ui, "What to number");
                        let modes = [Mode::Fill, Mode::FillStrict, Mode::Renumber];
                        let mut mode = modes.iter().position(|m| *m == win.mode).unwrap_or(0);
                        let names = ["Number new wires", "Also fix off-scheme", "Renumber all"];
                        if ui.available_width() < 440.0 {
                            // Three segments need about 440 px; a docked window
                            // is narrower, so they were cut off.
                            // One row each, so every choice stays on screen.
                            for (i, name) in names.iter().enumerate() {
                                if ui
                                    .selectable_label(mode == i, *name)
                                    .on_hover_text(mode_help(modes[i]))
                                    .clicked()
                                {
                                    win.mode = modes[i];
                                }
                            }
                        } else if novo_theme::widgets::segmented(ui, &mut mode, &names) {
                            win.mode = modes[mode];
                        }
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Wires");
                            let scopes = [
                                ScopeChoice::Project,
                                ScopeChoice::ThisPage,
                                ScopeChoice::Selection,
                            ];
                            let mut scope =
                                scopes.iter().position(|s| *s == win.scope).unwrap_or(0);
                            if novo_theme::widgets::segmented(
                                ui,
                                &mut scope,
                                &["Project", "This page", "Selection"],
                            ) {
                                let allowed = match scopes[scope] {
                                    ScopeChoice::Project => true,
                                    ScopeChoice::ThisPage => page.is_some(),
                                    ScopeChoice::Selection => !selected.is_empty(),
                                };
                                if allowed {
                                    win.scope = scopes[scope];
                                }
                            }
                            if page.is_none() {
                                ui.weak("This page: open a page first");
                            } else if selected.is_empty() {
                                super::window_help::add(
                                    ctx,
                                    "Selection: select wires on the drawing first.",
                                );
                            }
                        });
                    });
                super::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "numbering.scheme",
                    "Scheme and mode",
                    &header.header_response,
                );
                if header.header_response.clicked() {
                    win.settings_open = !win.settings_open;
                }
                ui.weak(summary);
                let Some(shown) = win.shown.take() else {
                    return;
                };
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let label = match win.mode {
                        Mode::Renumber => "Renumber",
                        _ => "Number",
                    };
                    // The accent fill would hide the disabled look, so a plan with nothing to do
                    // draws a plain disabled button that says why.
                    let number = match number_blocked(&shown.plan) {
                        None => novo_theme::widgets::primary_button(ui, label),
                        Some(why) => ui
                            .add_enabled(false, egui::Button::new(label))
                            .on_disabled_hover_text(why),
                    };
                    super::cabinet::bar::note_ctx(
                        ui.ctx(),
                        "numbering.apply",
                        "Number button",
                        &number,
                    );
                    if number.clicked() {
                        apply = true;
                    }
                    if ui
                        .add_enabled(stored, egui::Button::new("Save scheme only"))
                        .clicked()
                    {
                        save_only = true;
                    }
                });
                ui.add_space(8.0);
                super::window_help::add(ctx, shown.plan.scope_note());
                let conflicts = shown.plan.conflicts.len();
                let mut tab = match win.tab {
                    Tab::Numbers => 0,
                    Tab::Preview => 1,
                    Tab::Conflicts => 2,
                };
                if novo_theme::widgets::tabs(
                    ui,
                    &mut tab,
                    &[
                        &format!("Numbers ({})", shown.plan.groups.len()),
                        "Preview",
                        &format!("Conflicts ({conflicts})"),
                    ],
                ) {
                    win.tab = [Tab::Numbers, Tab::Preview, Tab::Conflicts][tab];
                }
                if win.tab == Tab::Numbers {
                    numbers_ui(ui, &mut win, &shown.plan, &mut reveal, &mut row_edit);
                } else {
                    ui.weak(shown.plan.preview_summary());
                    if win.tab == Tab::Conflicts && win.scope != ScopeChoice::Project {
                        // The count covers every net, not only the ones in scope (F29-2).
                        ui.weak(
                            "Conflicts are counted over the whole project, so a page you did \
not touch can show them, and a numbering of one scope does not clear the rest.",
                        );
                    }
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| match win.tab {
                            Tab::Conflicts => conflicts_ui(ui, &shown.plan.conflicts, &mut reveal),
                            _ => preview_ui(ui, &shown.plan, &mut reveal),
                        });
                }
                win.shown = Some(shown);
            });
        if window.is_some() {
            for name in lesson_signals(&win) {
                self.learn_signal(name);
            }
        }
        if let Some(window) = window {
            super::cabinet::bar::note_rect(
                ctx,
                "numbering.window",
                "Wire numbering window",
                window.response.rect,
                false,
            );
        }
        if let Some(wire) = reveal {
            self.reveal_wire(wire);
        }
        match row_edit {
            Some(RowEdit::Type(wire, text)) => self.set_wire_number_of(wire, &text),
            Some(RowEdit::Unlock(wire)) => self.unlock_wires(&[wire]),
            None => {}
        }
        if apply || save_only {
            self.apply_numbering(&mut win, apply);
        }
        // Esc belongs to the "Set wire number" prompt while it is open.
        let prompt_open = self.wb.engineering.number_prompt.is_some();
        if open && (prompt_open || !ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.wb.engineering.numbering = Some(win);
        } else {
            self.learn_signal("wire_numbering_closed");
        }
    }

    /// Opens a wire's page and selects it.
    fn reveal_wire(&mut self, wire: WireId) {
        let Some(page) = self
            .backend
            .document()
            .and_then(|d| d.project().wire(wire).map(|w| w.page))
        else {
            return;
        };
        self.show_page(page);
        self.wb.jump.item = Some((page, AnyId::Wire(wire)));
    }

    /// Saves the window's scheme and, with `numbers`, applies its plan: one
    /// undo step.
    pub(super) fn apply_numbering(&mut self, win: &mut NumberingWindow, numbers: bool) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(shown) = win.shown.take() else {
            return;
        };
        let scheme = win.scheme.clone();
        let label = if numbers {
            "Number wires"
        } else {
            "Wire numbering scheme"
        };
        let result = doc.transact(label, |tx| {
            let n = if numbers { shown.plan.apply(tx)? } else { 0 };
            scheme.store(tx)?;
            Ok(n)
        });
        match result {
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let text = if numbers {
                    format!("Wire numbers: {}", shown.plan.summary())
                } else {
                    "Numbering scheme saved".to_owned()
                };
                let _ = n;
                if numbers {
                    self.learn_signal("wire_numbers_applied");
                    if win.scope == ScopeChoice::Project {
                        self.learn_signal("wire_numbers_project");
                    }
                }
                self.message(Level::Info, text);
            }
            Err(e) => self.message(Level::Error, format!("Wire numbering: {e}")),
        }
    }
}

/// What the open window shows, for the lesson steps that ask the learner to
/// set it up: a step ticks on the state asked for, not on any click.
fn lesson_signals(win: &NumberingWindow) -> impl Iterator<Item = &'static str> {
    let by_page = win.scheme.kind == SchemeKind::ByPage;
    [
        (win.settings_open, "wire_numbering_scheme_open"),
        (
            by_page && win.mode == Mode::Renumber,
            "wire_numbering_by_page_all",
        ),
        (
            by_page && win.scope == ScopeChoice::ThisPage,
            "wire_numbering_by_page_this",
        ),
        (win.tab == Tab::Preview, "wire_numbers_preview"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
}

/// The most characters of the sample line shown; the rest is in the tooltip.
const SAMPLE_CHARS: usize = 22;

fn scheme_ui(ui: &mut egui::Ui, scheme: &mut Scheme) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Scheme");
        let kinds: Vec<(SchemeKind, &str)> =
            SchemeKind::ALL.iter().map(|k| (*k, k.label())).collect();
        let labels: Vec<&str> = kinds.iter().map(|k| k.1).collect();
        let mut at = kinds.iter().position(|k| k.0 == scheme.kind).unwrap_or(0);
        if novo_theme::kit::dropdown_sized(ui, "wirenum_scheme", &mut at, &labels, 110.0).1 {
            scheme.kind = kinds[at].0;
        }
        // One line however long the prefix is: a wrapped sample pushed the
        // Renumber row below the window's bottom edge.
        let sample = scheme.sample();
        let short: String = if sample.chars().count() > SAMPLE_CHARS {
            sample.chars().take(SAMPLE_CHARS).chain(['…']).collect()
        } else {
            sample.clone()
        };
        ui.add(egui::Label::new(egui::RichText::new(short).weak()).truncate())
            .on_hover_text(sample);
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Prefix");
        ui.add(egui::TextEdit::singleline(&mut scheme.prefix).desired_width(48.0));
        ui.label("Separator");
        ui.add(egui::TextEdit::singleline(&mut scheme.separator).desired_width(32.0));
    });
    // Its own row: in a docked column the last box was cut off (PC2-113).
    ui.horizontal_wrapped(|ui| {
        ui.label("Start");
        novo_theme::kit::integer_field_sized(ui, &mut scheme.start, "", 0..=99_999, Some(48.0));
        ui.label("Step");
        novo_theme::kit::integer_field_sized(ui, &mut scheme.step, "", 1..=1000, Some(48.0));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Digits");
        novo_theme::kit::integer_field_sized(ui, &mut scheme.digits, "", 1..=8, Some(48.0));
    });
    ui.horizontal_wrapped(|ui| {
        // Only By potential names wires after what they carry; elsewhere the box does
        // nothing, so it is greyed out (PC2-120).
        let by_potential = scheme.kind == SchemeKind::ByPotential;
        ui.add_enabled(
            by_potential,
            egui::Checkbox::new(&mut scheme.bare_potentials, "PE and N keep their name"),
        )
        .on_hover_text("PE, N and PEN wires are numbered PE, N, PEN on every net")
        .on_disabled_hover_text("Only the By potential scheme numbers wires by name");
        ui.checkbox(&mut scheme.reuse_gaps, "Reuse freed numbers")
            .on_hover_text("A deleted wire's number may go to a new wire");
    });
}

/// The Numbers tab: every net with its number, a click types a new one,
/// the lock button releases a fixed one.
fn numbers_ui(
    ui: &mut egui::Ui,
    win: &mut NumberingWindow,
    plan: &Plan,
    reveal: &mut Option<WireId>,
    edit: &mut Option<RowEdit>,
) {
    let problem: std::collections::HashSet<WireId> = plan
        .conflicts
        .iter()
        .filter(|c| c.kind != ConflictKind::OffScheme)
        .flat_map(|c| c.wires.iter().copied())
        .collect();
    ui.horizontal_wrapped(|ui| {
        ui.label("Show");
        let filters = [
            Filter::All,
            Filter::Fixed,
            Filter::Problems,
            Filter::Unnumbered,
        ];
        let mut f = filters.iter().position(|x| *x == win.filter).unwrap_or(0);
        if novo_theme::widgets::segmented(ui, &mut f, &["All", "Fixed", "Problems", "No number"]) {
            win.filter = filters[f];
        }
    });
    ui.horizontal(|ui| {
        ui.label("Order");
        let orders = [Order::Reading, Order::Number, Order::Potential];
        let mut o = orders.iter().position(|x| *x == win.order).unwrap_or(0);
        if novo_theme::widgets::segmented(ui, &mut o, &["Reading", "Number", "Potential"]) {
            win.order = orders[o];
        }
    });
    let mut rows: Vec<&novo_numbering::GroupPlan> = plan
        .groups
        .iter()
        .filter(|g| match win.filter {
            Filter::All => true,
            Filter::Fixed => g.fixed,
            Filter::Problems => g.wires.iter().any(|w| problem.contains(w)),
            Filter::Unnumbered => g.old.is_empty(),
        })
        .collect();
    match win.order {
        Order::Reading => {}
        Order::Number => rows.sort_by_key(|g| natural_key(g.old.first().map_or("", |s| s))),
        Order::Potential => rows.sort_by(|a, b| a.potential.cmp(&b.potential)),
    }
    ui.weak(format!("{} of {} nets", rows.len(), plan.groups.len()));
    super::window_help::add(ui.ctx(), "Click a number to type another.");
    if rows.is_empty() {
        ui.weak("No net matches");
        return;
    }
    let height = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
    ui.horizontal(|ui| {
        ui.set_min_height(height);
        ui.add_sized(
            [52.0, height],
            egui::Label::new(egui::RichText::new("Page.col").weak()),
        )
        .on_hover_text("Page and column where the net starts; click a row's link to open it");
        ui.add_sized(
            [52.0, height],
            egui::Label::new(egui::RichText::new("Potential").weak()),
        )
        .on_hover_text("The potential the net carries (L1, N, PE, ...)");
        ui.weak("Number");
    });
    // The list takes what the window has left, minus the buttons below.
    let room = (ui.available_height() - 52.0).max(90.0);
    egui::ScrollArea::vertical()
        .max_height(room)
        .auto_shrink([false, true])
        .show_rows(ui, height, rows.len(), |ui, range| {
            for g in &rows[range] {
                let Some(&first) = g.wires.first() else {
                    continue;
                };
                ui.horizontal(|ui| {
                    ui.set_min_height(height);
                    let link = ui.add_sized([52.0, height], egui::Link::new(format!("p{}", g.at)));
                    if link.clicked() {
                        *reveal = Some(first);
                    }
                    ui.add_sized(
                        [52.0, height],
                        egui::Label::new(g.potential.as_deref().unwrap_or("")).truncate(),
                    );
                    let shown = if g.old.is_empty() {
                        "no number yet".to_owned()
                    } else {
                        g.old.join(" / ")
                    };
                    let editing_here = win.editing.as_ref().is_some_and(|(w, ..)| *w == first);
                    if editing_here {
                        let (_, text, fresh) = win.editing.as_mut().expect("checked");
                        let mut out = egui::TextEdit::singleline(text)
                            .desired_width(90.0)
                            .show(ui);
                        let r = out.response.clone();
                        if std::mem::take(fresh) {
                            r.request_focus();
                            // The first frame selects the old number: typing replaces it.
                            let end = egui::text::CCursor::new(text.chars().count());
                            out.state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    end,
                                )));
                            out.state.store(ui.ctx(), r.id);
                        }
                        let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if r.lost_focus() || enter {
                            // Enter, Tab or a click elsewhere takes the number; Esc does not.
                            let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            let before = g.old.first().map_or("", String::as_str);
                            if !escaped && text.trim() != before {
                                *edit = Some(RowEdit::Type(first, text.clone()));
                            }
                            win.editing = None;
                        }
                    } else if g.page_lock.is_some() {
                        ui.label(shown);
                    } else if ui.selectable_label(false, shown.clone()).clicked() {
                        let seed = g.old.first().cloned().unwrap_or_default();
                        win.editing = Some((first, seed, true));
                    }
                    if let Some(rev) = &g.page_lock {
                        ui.weak(format!("page locked ({rev})"));
                    } else if g.fixed {
                        if ui
                            .small_button("🔒 Unlock")
                            .on_hover_text("Numbering runs may change this number again")
                            .clicked()
                        {
                            *edit = Some(RowEdit::Unlock(first));
                        }
                    } else if g.old.len() > 1 {
                        ui.weak("split");
                    }
                });
            }
        });
}

/// Sort key that puts 2 before 10 and numbers before text.
fn natural_key(s: &str) -> Vec<(u8, u64, String)> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut n = 0u64;
            while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                n = n.saturating_mul(10).saturating_add(u64::from(d));
                chars.next();
            }
            out.push((0, n, String::new()));
        } else {
            let mut t = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_digit() {
                    break;
                }
                t.push(c);
                chars.next();
            }
            out.push((1, 0, t));
        }
    }
    out
}

fn preview_ui(ui: &mut egui::Ui, plan: &Plan, reveal: &mut Option<WireId>) {
    egui::Grid::new("wirenum_preview")
        .num_columns(4)
        .striped(true)
        .show(ui, |ui| {
            // A typed number is listed first: the preview has to show that it stays (B7-225).
            let typed = plan.groups.iter().filter(|g| g.reason == Reason::Locked);
            for g in typed.chain(plan.changed_groups()) {
                let first = g.wires.first().copied();
                if ui.link(&g.at).clicked() {
                    *reveal = first;
                }
                ui.weak(g.potential.as_deref().unwrap_or(""));
                let old = if g.old.is_empty() {
                    "no number yet".to_owned()
                } else {
                    g.old.join(" / ")
                };
                ui.label(format!("{old} → {}", g.new.as_deref().unwrap_or("(none)")));
                ui.weak(reason_text(g.reason));
                ui.end_row();
            }
        });
}

fn reason_text(reason: Reason) -> &'static str {
    match reason {
        Reason::Kept => "unchanged",
        Reason::Locked => "typed",
        Reason::New => "new",
        Reason::Healed => "made equal across the net",
        Reason::Replaced => "was used or off scheme",
        Reason::Renumbered => "renumbered",
        Reason::Blocked => "its number is taken",
        Reason::PageLocked => "page locked: left alone",
    }
}

fn conflicts_ui(ui: &mut egui::Ui, conflicts: &[Conflict], reveal: &mut Option<WireId>) {
    if conflicts.is_empty() {
        ui.weak("No conflicts: every net has one number and no number is used twice");
        return;
    }
    for c in conflicts {
        let kind = match c.kind {
            ConflictKind::Duplicate => "Duplicate number",
            ConflictKind::Split => "Net split",
            ConflictKind::Partial => "Partly numbered",
            ConflictKind::Unnumbered => "No number",
            ConflictKind::OffScheme => "Off scheme",
        };
        // This crate orders Info < Warning < Error, the other way round from
        // novo-checks: the words go through the one mapping.
        let word = match c.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        let severity = super::flags::inline::severity_of(word);
        let detail = [c.message.clone()];
        ui.horizontal(|ui| {
            match severity {
                Some(s) => {
                    let tri = super::flags::inline::triangle(ui, s, false, kind);
                    super::flags::inline::detail_popup(&tri, &detail);
                }
                // Information has no triangle; keep the columns aligned.
                None => {
                    ui.allocate_space(egui::vec2(20.0, 20.0));
                }
            }
            if ui.selectable_label(false, kind).clicked() {
                *reveal = c.wires.first().copied();
            }
            // What is wrong, in the row itself (was only the kind).
            ui.add(egui::Label::new(egui::RichText::new(&c.message).weak()).wrap());
        });
    }
}

/// What a numbering mode does, for its tooltip.
fn mode_help(mode: Mode) -> &'static str {
    match mode {
        Mode::Fill => "Only wires without a number; existing numbers stay.",
        Mode::FillStrict => "Numbers the scheme would not give are replaced too.",
        Mode::Renumber => "Start over in reading order; typed numbers stay.",
    }
}

#[cfg(test)]
mod tests;
