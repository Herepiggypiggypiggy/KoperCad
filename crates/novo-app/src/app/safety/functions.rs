//! The "Project safety functions" part of the Safety window (`check.safety`,
//! Check > Safety functions): sensor, logic and actuator blocks whose parts
//! are bound to devices of the project by tag. B10d or MTTFd is typed in or
//! taken from the bound device (properties `b10d_cycles`, `mttfd_years`).
//! The achieved PL against the required one is shown here and raised as
//! Problems in the Issues list when it falls short.
//!
//! Calculation aid, not a certification: see the disclaimer in the window.

use eframe::egui;
use novo_checks::safety::{
    B10D_CYCLES, Basis, Block, FUNCTIONS_KEY, MTTFD_YEARS, PartRef, Rating, Role, SafetyFunction,
    encode, functions, rate,
};
use novo_core::Project;
use novo_theme::kit::DragUi as _;
use novo_theme::widgets;

use crate::app::NovoApp;

/// The working copy of the stored functions.
#[derive(Debug, Default)]
pub(in crate::app) struct BoundFunctions {
    pub list: Vec<SafetyFunction>,
    pub selected: usize,
    /// Edited and not yet written to the project.
    pub dirty: bool,
    /// Validation plans and records of the functions.
    pub validation: super::validation_ui::ValidationState,
    /// What the last "From drawing" assumed or could not follow.
    pub notes: Vec<String>,
    /// Function sets of the running add-ons, offered under "From add-on set".
    pub sets: Vec<novo_checks::safety_set::SafetySet>,
    /// Controls drawn this frame for the lesson pointer: anchor id, where, name. The window
    /// registers them once the dialog is drawn (this section has no app to call).
    pub anchors: Vec<(&'static str, egui::Rect, &'static str)>,
    /// The controls the open lesson step points at: the window scrolls one of them into view
    /// when it sits below or above what the scroll area shows.
    pub reveal: Vec<String>,
    /// The `reveal` the window last scrolled for, and how many frames it tried.
    pub revealed_for: Vec<String>,
    pub reveal_tries: u32,
    /// Anchored controls pressed this frame, for lesson checks that wait for a click.
    pub clicked: Vec<&'static str>,
}

impl BoundFunctions {
    /// Scrolls the control the lesson points at into view, once the controls are drawn: once per
    /// step, and never against the person's own scrolling.
    pub(in crate::app) fn reveal_lesson_target(&mut self, ui: &mut egui::Ui) {
        if self.reveal != self.revealed_for {
            self.revealed_for.clone_from(&self.reveal);
            self.reveal_tries = 0;
        }
        if self.reveal_tries >= 60 || ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO) {
            self.reveal_tries = 60;
            return;
        }
        for (id, rect, _) in &self.anchors {
            if self.reveal.iter().any(|r| r == id) {
                if ui.clip_rect().contains_rect(*rect) {
                    self.reveal_tries = 60;
                } else {
                    self.reveal_tries += 1;
                    // Vertical only: centring on the sideways axis too left the window
                    // scrolled to the right with its left labels and checkboxes off screen.
                    let clip = ui.clip_rect();
                    let target = egui::Rect::from_x_y_ranges(clip.x_range(), rect.y_range());
                    ui.scroll_to_rect(target, Some(egui::Align::Center));
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    /// Takes the stored functions again when nothing is being edited, so
    /// undo and redo show up in the window.
    pub(in crate::app) fn sync(&mut self, project: &Project) {
        self.validation.sync(project);
        if !self.dirty {
            let stored = functions(project);
            if stored != self.list {
                self.list = stored;
            }
        }
        if self.selected >= self.list.len() {
            self.selected = self.list.len().saturating_sub(1);
        }
    }
}

/// Starts a new line in a wrapping row when less than `need` points are left. The docked pane
/// only wraps what knows its size before it is laid out, so rows of custom fields ran off the
/// edge and widened every line under them (B7-271).
pub(super) fn wrap_before(ui: &mut egui::Ui, need: f32) {
    if ui.available_size_before_wrap().x < need {
        ui.end_row();
    }
}

/// The note that the SFF of a block is assumed. It belongs to the IEC 62061 route only: a block of
/// the ISO 13849-1 route has no SFF to assume (walk PC2-309).
pub(in crate::app) fn sff_note(rating: &Rating, block: usize) -> Option<String> {
    let r = rating.sil_blocks.get(block)?.as_ref()?;
    (rating.sil_route && r.sff_assumed).then(|| {
        format!(
            "SFF {:.0} % is an assumption (50 % + 50 % of the diagnostic coverage), not an analysis: IEC 62061 asks for one (6.7.7).",
            r.sff_percent
        )
    })
}

/// Test interval line of a category 2 block.
pub(in crate::app) fn test_text(b: &novo_checks::safety::BlockRating) -> Option<String> {
    b.test_interval_s.map(|t| {
        format!("test channel: test at least every {t:.1} s (100 times the demand rate, estimate)")
    })
}

/// Text of one rating for "Copy as text".
pub(in crate::app) fn rating_text(rating: &Rating) -> String {
    use std::fmt::Write as _;
    let mut out = format!(
        "Safety function \"{}\": required {}\n",
        rating.name,
        if rating.sil_route {
            rating.required_sil.to_string()
        } else {
            rating.required.to_string()
        }
    );
    if rating.sil_route {
        out.push_str("  Route: IEC 62061 (estimate)\n");
    }
    for why in &rating.stop {
        let _ = writeln!(out, "  Stop: {why}");
    }
    for why in &rating.limited_by {
        let _ = writeln!(out, "  Limited by: {why}");
    }
    for (b, sil) in rating.blocks.iter().zip(&rating.sil_blocks) {
        if rating.sil_route {
            match sil {
                Some(r) => {
                    let _ = writeln!(
                        out,
                        "  {} {}: PFH {:.2e} /h, {} (SFF {:.0} %{}, HFT {})",
                        b.role.label(),
                        b.name,
                        r.pfh,
                        r.sil,
                        r.sff_percent,
                        if r.sff_assumed { " assumed" } else { "" },
                        r.hft
                    );
                }
                None => {
                    let _ = writeln!(out, "  {} {}: not rated", b.role.label(), b.name);
                }
            }
            for text in &b.binding {
                let _ = writeln!(out, "    {text}");
            }
            continue;
        }
        match &b.result {
            Some(r) => {
                let _ = writeln!(
                    out,
                    "  {} {}: PFHd {:.2e} /h, {}",
                    b.role.label(),
                    b.name,
                    r.pfhd,
                    r.pl
                );
            }
            None => {
                let _ = writeln!(out, "  {} {}: not rated", b.role.label(), b.name);
            }
        }
        for text in &b.binding {
            let _ = writeln!(out, "    {text}");
        }
        for text in b
            .wear_out
            .iter()
            .map(String::as_str)
            .chain(test_text(b).as_deref())
        {
            let _ = writeln!(out, "    {text}");
        }
    }
    if let Some(t) = rating.sil_total.as_ref().filter(|_| rating.sil_route) {
        let _ = writeln!(
            out,
            "  Total PFH {:.2e} /h, achieved {}: {}",
            t.pfh,
            t.sil,
            if rating.met() == Some(true) {
                "met"
            } else {
                "NOT met"
            }
        );
        let _ = writeln!(out, "{}", novo_safety::SIL_DISCLAIMER);
        return out;
    }
    match &rating.total {
        Some(t) => {
            let _ = writeln!(
                out,
                "  Total PFHd {:.2e} /h, achieved {}: {}",
                t.pfhd,
                t.pl,
                if rating.met() == Some(true) {
                    "met"
                } else {
                    "NOT met"
                }
            );
        }
        None => {
            let _ = writeln!(out, "  Not rated until every part has data and a device");
        }
    }
    let _ = writeln!(out, "{}", novo_safety::DISCLAIMER);
    out
}

/// "From add-on set": one menu row per function of every set of a running add-on. Picking one
/// adds it to the project's functions under a name that is not taken yet.
fn add_from_sets(ui: &mut egui::Ui, state: &mut BoundFunctions) {
    let mut picked: Option<(usize, usize)> = None;
    ui.menu_button("From add-on set", |ui| {
        for (si, set) in state.sets.iter().enumerate() {
            ui.label(format!("{} ({})", set.title, set.addon_name));
            for (fi, f) in set.functions.iter().enumerate() {
                let row = ui.button(&f.function.name);
                let row = if f.requirement.is_empty() {
                    row
                } else {
                    row.on_hover_text(&f.requirement)
                };
                if row.clicked() {
                    picked = Some((si, fi));
                    ui.close();
                }
            }
        }
    });
    if let Some((si, fi)) = picked {
        let mut function = state.sets[si].functions[fi].function.clone();
        function.name = novo_checks::safety_set::unique_name(&state.list, &function.name);
        state.notes = vec![format!(
            "{} added from {}. Bind its parts to the devices of the drawing; the risk graph values are a starting point to confirm",
            function.name, state.sets[si].title
        )];
        state.list.push(function);
        state.selected = state.list.len() - 1;
        state.dirty = true;
    }
}

/// "Set coverage": for each add-on set with at least one function added, what is still open.
fn set_coverage(ui: &mut egui::Ui, project: &Project, state: &BoundFunctions) {
    for set in &state.sets {
        let Some(rows) = novo_checks::safety_set::coverage(project, set, &state.list) else {
            continue;
        };
        let done = rows.iter().filter(|r| r.done()).count();
        let title = format!("Set coverage: {} ({done} of {})", set.title, rows.len());
        crate::app::dialog_ui::hint(ui, &title);
        for r in rows.iter().filter(|r| !r.done()) {
            crate::app::dialog_ui::hint(ui, &format!("{}: {}", r.name, r.text()));
        }
    }
}

/// Draws the section. `copy` receives the text for the clipboard.
fn warn_colour() -> egui::Color32 {
    crate::theme::ui_palette().warning
}

/// The result of the selected function, drawn first in the window: beside a lesson card the pane
/// shows about 300 px, and under the name it was a screen below the fold (walk AC-05).
pub(in crate::app) fn result_line(
    ui: &mut egui::Ui,
    project: &Project,
    state: &mut BoundFunctions,
) {
    let Some(f) = state.list.get(state.selected) else {
        return;
    };
    let rating = rate(project, f);
    let warn = warn_colour();
    let (required, rated) = if rating.sil_route {
        (
            if rating.required_sil == novo_safety::Sil::None {
                "none".to_owned()
            } else {
                rating.required_sil.to_string()
            },
            rating.sil_total.as_ref().map(|t| {
                let level = if t.sil == novo_safety::Sil::None {
                    "no SIL claimed".to_owned()
                } else {
                    t.sil.to_string()
                };
                format!("{level} (PFH {:.2e} /h)", t.pfh)
            }),
        )
    } else {
        (
            rating.required.to_string(),
            rating
                .total
                .as_ref()
                .map(|t| format!("{} (PFHd {:.2e} /h)", t.pl, t.pfhd)),
        )
    };
    match rated {
        Some(text) => {
            let ok = rating.met() == Some(true);
            crate::app::model_labels::badge(ui, crate::app::model_labels::Model::Pfhd);
            let line = crate::app::dialog_ui::wrapped_line(
                ui,
                if ok {
                    crate::theme::ui_palette().success
                } else {
                    crate::theme::ui_palette().error
                },
                format!(
                    "Achieved {text} against required {required}: {}",
                    if ok { "met" } else { "NOT met" }
                ),
            );
            state
                .anchors
                .push(("safety.achieved", line.rect, "Achieved against required"));
        }
        None => {
            crate::app::dialog_ui::wrapped_line(
                ui,
                warn,
                format!("Required {required}. Not rated until every part has a device and data."),
            );
        }
    }
}

pub(in crate::app) fn section(
    ui: &mut egui::Ui,
    project: &Project,
    state: &mut BoundFunctions,
    copy: &mut Option<String>,
    export: &mut Option<bool>,
) {
    widgets::section_label(ui, "Project safety functions");
    crate::app::dialog_ui::hint(
        ui,
        &format!(
            "Bound to devices by tag; stored in the project ({FUNCTIONS_KEY}) and listed in Issues when the level is not met. Set {B10D_CYCLES} or {MTTFD_YEARS} on a device or its part to take the number from there."
        ),
    );
    if novo_checks::safety::unreadable(project) && !state.dirty {
        ui.colored_label(
            crate::theme::ui_palette().error,
            "The stored safety functions cannot be read. Editing here replaces them.",
        );
    }
    // Wrapped: with a few dozen functions the row would run off the window.
    ui.horizontal_wrapped(|ui| {
        for (i, f) in state.list.iter().enumerate() {
            if ui.selectable_label(state.selected == i, &f.name).clicked() {
                state.selected = i;
            }
        }
        let new_function = ui.button("New safety function");
        state
            .anchors
            .push(("safety.new_function", new_function.rect, "New safety function"));
        if new_function.clicked() {
            let n = state.list.len() + 1;
            state
                .list
                .push(SafetyFunction::new(format!("Safety function {n}")));
            state.selected = state.list.len() - 1;
            state.dirty = true;
        }
        let from_drawing = ui.button("From drawing").on_hover_text(
            "Adds a function for each safety relay in the drawing that has none: inputs, relay and output contactors from the wiring",
        );
        state
            .anchors
            .push(("safety.from_drawing", from_drawing.rect, "From drawing"));
        if from_drawing.clicked() {
            let found = novo_checks::safety_link::missing(project, &state.list);
            if !found.is_empty() {
                state.selected = state.list.len();
                state.dirty = true;
                state.notes = found.iter().flat_map(|p| p.notes.clone()).collect();
                state.list.extend(found.into_iter().map(|p| p.function));
            } else {
                state.notes = vec!["No safety relay without a function found".to_owned()];
            }
        }
    });
    if !state.sets.is_empty() {
        add_from_sets(ui, state);
        set_coverage(ui, project, state);
    }
    for n in &state.notes {
        crate::app::dialog_ui::hint(ui, n);
    }
    let devices: Vec<String> = {
        let mut v: Vec<String> = project.devices().map(|d| d.tag.to_string()).collect();
        v.sort();
        v.dedup();
        v
    };
    let Some(f) = state.list.get_mut(state.selected) else {
        crate::app::dialog_ui::hint(ui, "No safety function yet.");
        return;
    };
    let rating = rate(project, f);
    let mut changed = false;
    let mut remove = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("Name");
        // Wide enough for the whole name of the example's function (walk finding F24-2),
        // leaving room for the button beside it.
        let width = (ui.available_width() - 130.0).clamp(200.0, 440.0);
        changed |= ui
            .add(egui::TextEdit::singleline(&mut f.name).desired_width(width))
            .changed();
        if ui.button("Delete function").clicked() {
            remove = true;
        }
    });
    let warn = warn_colour();
    ui.horizontal_wrapped(|ui| {
        row_name(ui, "Severity");
        changed |= choice_anchored(
            ui,
            "",
            &mut f.severity,
            &["S1", "S2"],
            [("safety.severity.s1", "S1"), ("safety.severity.s2", "S2")],
            &mut state.anchors,
        );
        changed |= choice_anchored(
            ui,
            "Exposure",
            &mut f.frequency,
            &["F1", "F2"],
            [("safety.exposure.f1", "F1"), ("safety.exposure.f2", "F2")],
            &mut state.anchors,
        );
        changed |= choice_anchored(
            ui,
            "Avoidance",
            &mut f.avoidance,
            &["P1", "P2"],
            [("safety.avoidance.p1", "P1"), ("safety.avoidance.p2", "P2")],
            &mut state.anchors,
        );
    });
    ui.horizontal_wrapped(|ui| {
        let mut route = usize::from(f.sil_route());
        row_name(ui, "Route");
        let (route_changed, route_rects) =
            widgets::segmented_with_rects(ui, &mut route, &["ISO 13849-1", "IEC 62061"]);
        for ((id, name), (rect, _)) in [
            ("safety.route.pl", "ISO 13849-1"),
            ("safety.route.sil", "IEC 62061"),
        ]
        .into_iter()
        .zip(route_rects)
        {
            state.anchors.push((id, rect, name));
        }
        if route_changed {
            f.route = if route == 1 { "sil" } else { "pl" }.to_owned();
            changed = true;
        }
        if f.sil_route() {
            // "from PL" follows the risk graph; 0 to 3 is typed by the user.
            let mut at = f.required_sil.map_or(0, |n| usize::from(n) + 1);
            if novo_theme::kit::dropdown_sized(
                ui,
                ("safety_req_sil", 0, 0, "sil"),
                &mut at,
                &[
                    "Required SIL from risk graph",
                    "SIL 0",
                    "SIL 1",
                    "SIL 2",
                    "SIL 3",
                ],
                190.0,
            )
            .1
            {
                f.required_sil = at.checked_sub(1).map(|n| n as u8);
                changed = true;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        row_name(ui, "Stop function");
        let mut kind = match f.kind.as_str() {
            "estop" => 0,
            "protective" => 1,
            _ => 2,
        };
        let (kind_changed, kind_rects) = widgets::segmented_with_rects(
            ui,
            &mut kind,
            &["Emergency stop", "Protective stop", "Other"],
        );
        for ((id, name), (rect, _)) in [
            ("safety.stop.estop", "Emergency stop"),
            ("safety.stop.protective", "Protective stop"),
            ("safety.stop.other", "Other"),
        ]
        .into_iter()
        .zip(kind_rects)
        {
            state.anchors.push((id, rect, name));
        }
        if kind_changed {
            f.kind = ["estop", "protective", "other"][kind].to_owned();
            changed = true;
        }
        let mut at = f.stop_category.map_or(0, |n| usize::from(n) + 1);
        wrap_before(ui, 180.0);
        let (category_box, category_changed) = novo_theme::kit::dropdown_sized(
            ui,
            ("safety_stop_cat", 0, 0, "cat"),
            &mut at,
            &[
                "Stop category not stated",
                "Stop category 0",
                "Stop category 1",
                "Stop category 2",
            ],
            170.0,
        );
        state
            .anchors
            .push(("safety.stop.category", category_box.rect, "Stop category"));
        // The entries are drawn only while the list is open.
        for (index, rect) in
            novo_theme::kit::dropdown_entry_rects(ui, ("safety_stop_cat", 0, 0, "cat"))
        {
            let (id, name) = [
                ("safety.stop.category.none", "Stop category not stated"),
                ("safety.stop.category.c0", "Stop category 0"),
                ("safety.stop.category.c1", "Stop category 1"),
                ("safety.stop.category.c2", "Stop category 2"),
            ][index];
            state.anchors.push((id, rect, name));
        }
        if category_changed {
            f.stop_category = at.checked_sub(1).map(|n| n as u8);
            changed = true;
        }
    });
    // The delay has its own row, not the Reset row it is not part of (PC2-129).
    if f.stop_category == Some(1) {
        ui.horizontal(|ui| {
            row_name(ui, "Stop delay s");
            let mut d = f.stop_delay_s.unwrap_or(0.0);
            if ui
                .add(
                    novo_theme::kit::NumberField::new(&mut d)
                        .range(0.0..=3600.0)
                        .decimals(4),
                )
                .changed()
            {
                f.stop_delay_s = (d > 0.0).then_some(d);
                changed = true;
            }
        });
    }
    if f.kind != "other" || f.stop_category.is_some() {
        ui.horizontal_wrapped(|ui| {
            row_name(ui, "Reset");
            changed |= choice_anchored(
                ui,
                "",
                &mut f.reset,
                &["manual", "auto"],
                [
                    ("safety.reset.manual", "manual"),
                    ("safety.reset.auto", "auto"),
                ],
                &mut state.anchors,
            );
            let latching = ui.checkbox(&mut f.latching, "Latching");
            state
                .anchors
                .push(("safety.latching", latching.rect, "Latching"));
            changed |= latching.changed();
            let restarts = ui.checkbox(&mut f.restart_on_reset, "Restarts on reset");
            state.anchors.push((
                "safety.restart_on_reset",
                restarts.rect,
                "Restarts on reset",
            ));
            changed |= restarts.changed();
        });
    }
    // What the stop side says is wrong sits under the stop controls it is about.
    for why in &rating.stop {
        ui.colored_label(warn, why);
    }
    changed |= super::spec_ui::spec_section(ui, f, &rating, project);
    ui.horizontal_wrapped(|ui| {
        row_name(ui, "Days per year");
        changed |= ui
            .add(
                novo_theme::kit::NumberField::new(&mut f.days)
                    .range(1.0..=366.0)
                    .decimals(4),
            )
            .changed();
        wrap_before(ui, 220.0);
        ui.label("Hours per day");
        changed |= ui
            .add(
                novo_theme::kit::NumberField::new(&mut f.hours)
                    .range(0.1..=24.0)
                    .decimals(4),
            )
            .changed();
        wrap_before(ui, 185.0);
        ui.label("Cycle s");
        let cycle = ui.add(
            novo_theme::kit::NumberField::new(&mut f.cycle_s)
                .range(0.1..=86_400.0)
                .decimals(4),
        );
        state
            .anchors
            .push(("safety.duty.cycle", cycle.rect, "Cycle s"));
        changed |= cycle.changed();
    });
    ui.horizontal_wrapped(|ui| {
        row_name(ui, "Devices in series").on_hover_text("Devices in series on one input pair");
        changed |= novo_theme::kit::integer_field(ui, &mut f.series_devices, "", 0..=99).changed();
        let mut fb = usize::from(f.feedback == Some(true)) + 2 * usize::from(f.feedback.is_none());
        new_line_unless_room(ui, 300.0);
        ui.label("Contactor feedback");
        if widgets::segmented(ui, &mut fb, &["No", "Yes", "Not stated"]) {
            f.feedback = [Some(false), Some(true), None][fb];
            changed = true;
        }
        let mut days = f.test_interval_days.unwrap_or(0.0);
        wrap_before(ui, 200.0);
        ui.label("Test interval, days");
        if ui
            .add(
                novo_theme::kit::NumberField::new(&mut days)
                    .range(0.0..=3650.0)
                    .decimals(4),
            )
            .changed()
        {
            f.test_interval_days = (days > 0.0).then_some(days);
            changed = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        let sets = ["Not stated", "NC", "NC+NC", "NC+NO"];
        let mut at = sets
            .iter()
            .position(|t| f.contact_set.as_deref() == Some(*t))
            .unwrap_or(0);
        row_name(ui, "Input contacts");
        if widgets::segmented(ui, &mut at, &sets) {
            f.contact_set = (at > 0).then(|| sets[at].to_owned());
            changed = true;
        }
        let mut mirror = usize::from(f.mirror_contacts == Some(true))
            + 2 * usize::from(f.mirror_contacts.is_none());
        wrap_before(ui, 270.0);
        ui.label("Mirror contacts");
        if widgets::segmented(ui, &mut mirror, &["No", "Yes", "Not stated"]) {
            f.mirror_contacts = [Some(false), Some(true), None][mirror];
            changed = true;
        }
        new_line_unless_room(ui, 200.0);
        changed |= ui
            .checkbox(&mut f.single_locking_unit, "One guard-locking unit")
            .changed();
    });
    let mut drop_exclusion = None;
    for (i, x) in f.fault_exclusions.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Fault exclusion");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut x.what).desired_width(180.0))
                .changed();
            wrap_before(ui, 310.0);
            ui.label("Reason");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut x.reason).desired_width(260.0))
                .changed();
            if ui.button("Remove").clicked() {
                drop_exclusion = Some(i);
            }
        });
    }
    if let Some(i) = drop_exclusion {
        f.fault_exclusions.remove(i);
        changed = true;
    }
    if ui.button("Add fault exclusion").clicked() {
        f.fault_exclusions
            .push(novo_checks::safety::FaultExclusion {
                what: String::new(),
                reason: String::new(),
            });
        changed = true;
    }
    let mut remove_block = None;
    for (i, block) in f.blocks.iter_mut().enumerate() {
        let shown = rating.blocks.get(i);
        let title = format!(
            "{} · {} · {}",
            block.role.label(),
            block.name,
            if rating.sil_route {
                rating
                    .sil_blocks
                    .get(i)
                    .and_then(|b| b.as_ref())
                    .map_or("not rated".to_owned(), |r| r.sil.to_string())
            } else {
                shown
                    .and_then(|b| b.result.as_ref())
                    .map_or("not rated".to_owned(), |r| r.pl.to_string())
            }
        );
        egui::CollapsingHeader::new(title)
            .id_salt(("safety_block", i, super::open_epoch()))
            .default_open(true)
            .show(ui, |ui| {
                changed |= stable(ui, ("block", i), |ui| {
                    block_ui(ui, i, block, &devices, &mut state.anchors)
                });
                // A circuit without a logic unit (a stop that breaks the contactors directly)
                // has no logic block to rate, so a block can be taken away again.
                if ui.button("Remove block").clicked() {
                    remove_block = Some(i);
                }
                if let Some(b) = shown {
                    for text in &b.binding {
                        crate::app::dialog_ui::wrapped_line(
                            ui,
                            crate::theme::ui_palette().warning,
                            text,
                        );
                    }
                    for text in b.wear_out.iter().cloned().chain(test_text(b)) {
                        ui.weak(text);
                    }
                    if let Some(note) = sff_note(&rating, i) {
                        ui.weak(note);
                    }
                }
            });
    }
    if let Some(i) = remove_block {
        f.blocks.remove(i);
        changed = true;
    }
    ui.horizontal_wrapped(|ui| {
        for role in [Role::Sensor, Role::Logic, Role::Actuator] {
            if ui
                .button(format!("Add {}", role.label().to_lowercase()))
                .clicked()
            {
                f.blocks.push(Block::new(role, role.label()));
                changed = true;
            }
        }
    });
    for why in &rating.stop {
        crate::app::dialog_ui::wrapped_line(ui, warn, why);
    }
    for (n, why) in rating.limited_by.iter().enumerate() {
        let line = crate::app::dialog_ui::wrapped_line(ui, warn, format!("Limited by: {why}"));
        if n == 0 {
            state
                .anchors
                .push(("safety.limited_by", line.rect, "Limited by"));
        }
    }
    if rating.sil_route {
        crate::app::dialog_ui::explained(
            ui,
            "Model, not a measurement",
            novo_safety::SIL_DISCLAIMER,
        );
    } else {
        crate::app::model_labels::note(ui, crate::app::model_labels::Model::Pfhd);
    }
    ui.horizontal_wrapped(|ui| {
        let copy_button = ui.button("Copy function as text");
        state
            .anchors
            .push(("safety.copy", copy_button.rect, "Copy function as text"));
        if copy_button.clicked() {
            state.clicked.push("safety.copy");
            *copy = Some(format!(
                "{}{}",
                rating_text(&rating),
                super::spec_ui::spec_text(project, f, &rating)
            ));
        }
        if ui
            .button("Export summary (PDF)")
            .on_hover_text("Writes <project> safety.pdf next to the project file (Documents\\KoperCAD until the project is saved)")
            .clicked()
        {
            *export = Some(false);
        }
        if ui
            .button("Export one sheet per function (PDF)")
            .on_hover_text(
                "One page per safety function for the technical file: <project> safety sheets.pdf next to the project file (Documents\\KoperCAD until the project is saved). A model estimate, not a certification",
            )
            .clicked()
        {
            *export = Some(true);
        }
    });
    super::validation_ui::section(ui, project, f, &mut state.validation, copy);
    if remove {
        let at = state.selected;
        state.list.remove(at);
        changed = true;
    }
    state.dirty |= changed;
}

/// A choice among a few short values, as a segmented control.
/// [`choice`] whose two segments are registered for the lesson pointer, in the order of `options`.
/// The name that starts a row, in a column of one width, so the rows' first controls line up.
fn row_name(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(NAME_COLUMN, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(NAME_COLUMN);
            ui.label(text)
        },
    )
    .inner
}

/// Width of the name column of the function rows.
const NAME_COLUMN: f32 = 120.0;

pub(super) fn choice_anchored(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    options: &[&str],
    ids: [(&'static str, &'static str); 2],
    anchors: &mut Vec<(&'static str, egui::Rect, &'static str)>,
) -> bool {
    group_wrap(ui, label, options);
    if !label.is_empty() {
        ui.label(label);
    }
    let mut index = options.iter().position(|o| value == o).unwrap_or(0);
    let (changed, rects) = widgets::segmented_with_rects(ui, &mut index, options);
    for ((id, name), (rect, _)) in ids.into_iter().zip(rects) {
        anchors.push((id, rect, name));
    }
    if changed {
        *value = options[index].to_owned();
    }
    changed
}

pub(super) fn choice(ui: &mut egui::Ui, label: &str, value: &mut String, options: &[&str]) -> bool {
    group_wrap(ui, label, options);
    if !label.is_empty() {
        ui.label(label);
    }
    let mut index = options.iter().position(|o| value == o).unwrap_or(0);
    if widgets::segmented(ui, &mut index, options) {
        *value = options[index].to_owned();
        return true;
    }
    false
}

/// In a wrapping row: moves a label and its segmented control to a new line when they do not fit
/// on this one together (the Severity, Exposure and Avoidance groups ran about 12 px past a docked
/// pane, which then scrolled sideways).
fn group_wrap(ui: &mut egui::Ui, label: &str, options: &[&str]) {
    let text = |t: &str| {
        ui.painter()
            .layout_no_wrap(
                t.to_owned(),
                egui::TextStyle::Button.resolve(ui.style()),
                ui.visuals().text_color(),
            )
            .size()
            .x
    };
    let items: f32 = options.iter().map(|o| text(o) + 16.0).sum();
    let need = if label.is_empty() {
        0.0
    } else {
        text(label) + 8.0
    } + items
        + 12.0;
    new_line_unless_room(ui, need);
}

/// Runs `add` in a `Ui` whose ids depend only on `key`. An egui widget id counts the widgets
/// added before it, so a line that appears above a field (the rating once a value completes it)
/// moved the field's id, and the edit under way ended after the first digit (walk PC2-63).
fn stable<R>(
    ui: &mut egui::Ui,
    key: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let id = egui::Id::new(("safety_stable", key, super::open_epoch()));
    ui.scope_builder(egui::UiBuilder::new().id(id), add).inner
}

/// In a wrapping row: starts a new line when less than `need` is left on this one. egui wraps only
/// plain widgets; a segmented control or a drop-down is a group of them and ran past the right edge
/// of a docked pane instead of moving down (walk batch 41).
fn new_line_unless_room(ui: &mut egui::Ui, need: f32) {
    // A wrapping row reports the whole width as available: measure from the cursor.
    if ui.max_rect().max.x - ui.cursor().min.x < need {
        ui.end_row();
    }
}

type Anchors = Vec<(&'static str, egui::Rect, &'static str)>;

/// The lesson anchors of a block's category segments (`B`, `1` to `4`), DCavg and CCF fields.
fn block_anchor_ids(role: Role) -> ([(&'static str, &'static str); 5], [&'static str; 3]) {
    match role {
        Role::Sensor => (
            [
                ("safety.sensor.category.b", "Sensor category B"),
                ("safety.sensor.category.1", "Sensor category 1"),
                ("safety.sensor.category.2", "Sensor category 2"),
                ("safety.sensor.category.3", "Sensor category 3"),
                ("safety.sensor.category.4", "Sensor category 4"),
            ],
            [
                "safety.sensor.dc",
                "safety.sensor.ccf",
                "safety.sensor.value",
            ],
        ),
        Role::Logic => (
            [
                ("safety.logic.category.b", "Logic category B"),
                ("safety.logic.category.1", "Logic category 1"),
                ("safety.logic.category.2", "Logic category 2"),
                ("safety.logic.category.3", "Logic category 3"),
                ("safety.logic.category.4", "Logic category 4"),
            ],
            ["safety.logic.dc", "safety.logic.ccf", "safety.logic.value"],
        ),
        Role::Actuator => (
            [
                ("safety.actuator.category.b", "Actuator category B"),
                ("safety.actuator.category.1", "Actuator category 1"),
                ("safety.actuator.category.2", "Actuator category 2"),
                ("safety.actuator.category.3", "Actuator category 3"),
                ("safety.actuator.category.4", "Actuator category 4"),
            ],
            [
                "safety.actuator.dc",
                "safety.actuator.ccf",
                "safety.actuator.value",
            ],
        ),
    }
}

fn block_ui(
    ui: &mut egui::Ui,
    index: usize,
    block: &mut Block,
    devices: &[String],
    anchors: &mut Anchors,
) -> bool {
    let mut changed = false;
    let (category_ids, [dc_id, ccf_id, value_id]) = block_anchor_ids(block.role);
    ui.horizontal_wrapped(|ui| {
        ui.label("Name");
        changed |= ui
            .add(egui::TextEdit::singleline(&mut block.name).desired_width(160.0))
            .changed();
        ui.label("Category");
        let options = ["B", "1", "2", "3", "4"];
        let mut at = options
            .iter()
            .position(|o| block.category == *o)
            .unwrap_or(0);
        let (moved, rects) = widgets::segmented_with_rects(ui, &mut at, &options);
        for ((id, name), (rect, _)) in category_ids.into_iter().zip(rects) {
            anchors.push((id, rect, name));
        }
        if moved {
            block.category = options[at].to_owned();
            changed = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("DCavg %");
        let dc = ui.add(
            novo_theme::kit::NumberField::new(&mut block.dc_percent)
                .range(0.0..=99.9)
                .decimals(4),
        );
        anchors.push((dc_id, dc.rect, "DCavg %"));
        changed |= dc.changed();
        if matches!(block.category.as_str(), "B" | "1") {
            // ISO 13849-1: categories B and 1 take no credit for diagnostics, so the number
            // above is left out of the rating (it used to turn the PL into "below a").
            crate::app::dialog_ui::hint(ui, "not used in category B and 1");
        }
        wrap_before(ui, 170.0);
        ui.label("CCF score");
        let ccf = novo_theme::kit::integer_field(ui, &mut block.ccf, "", 0..=100);
        anchors.push((ccf_id, ccf.rect, "CCF score"));
        changed |= ccf.changed();
    });
    ui.label("Channel 1");
    changed |= parts_ui(
        ui,
        ("c1", index),
        &mut block.channel1,
        devices,
        Some((value_id, anchors)),
    );
    ui.label("Channel 2 (blank: same as channel 1)");
    changed |= parts_ui(ui, ("c2", index), &mut block.channel2, devices, None);
    changed
}

/// The number half of a part's row: own value, response time and the remove button.
fn part_numbers(
    ui: &mut egui::Ui,
    p: &mut PartRef,
    i: usize,
    value_anchor: &mut Option<(&'static str, &mut Anchors)>,
    remove: Option<&mut Option<usize>>,
    with_response: bool,
) -> bool {
    let mut changed = false;
    let mut own = p.value.is_some();
    if ui.checkbox(&mut own, "own value").changed() {
        p.value = own.then_some(0.0);
        changed = true;
    }
    if let Some(v) = p.value.as_mut() {
        let drag = ui.add_drag(
            egui::DragValue::new(v)
                .range(0.0..=1.0e9)
                .speed(1.0)
                .custom_formatter(|n, _| {
                    if n > 0.0 {
                        format!("{n}")
                    } else {
                        "enter a value".to_owned()
                    }
                })
                .custom_parser(|t| t.trim().replace(',', ".").parse().ok()),
        );
        if i == 0
            && let Some((id, anchors)) = value_anchor.as_mut()
        {
            anchors.push((*id, drag.rect, "Reliability value"));
        }
        changed |= drag.changed();
    } else {
        crate::app::dialog_ui::hint(ui, "from device");
    }
    if with_response {
        changed |= part_response(ui, p, i, remove);
    }
    changed
}

/// The response time field of a part row, and the Remove button when `remove` is given.
fn part_response(
    ui: &mut egui::Ui,
    p: &mut PartRef,
    i: usize,
    remove: Option<&mut Option<usize>>,
) -> bool {
    let mut changed = false;
    let mut ms = p.response_ms.unwrap_or(0.0);
    if ui
        .add(
            novo_theme::kit::NumberField::new(&mut ms)
                .unit("ms")
                .range(0.0..=1.0e6)
                .decimals(4)
                .width(70.0),
        )
        .on_hover_text("Response time in ms; 0 takes response_ms from the device")
        .changed()
    {
        p.response_ms = (ms > 0.0).then_some(ms);
        changed = true;
    }
    if p.response_ms.is_none() {
        crate::app::dialog_ui::hint(ui, "response from device");
    }
    if let Some(remove) = remove
        && ui.button("Remove").clicked()
    {
        *remove = Some(i);
    }
    changed
}

fn parts_ui(
    ui: &mut egui::Ui,
    id: (&str, usize),
    list: &mut Vec<PartRef>,
    devices: &[String],
    mut value_anchor: Option<(&'static str, &mut Anchors)>,
) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (i, p) in list.iter_mut().enumerate() {
        stable(ui, (id.0, id.1, i), |ui| {
            // Two lines in a narrow pane: who and on what basis, then the numbers. A wrapping row
            // lost the typing in the value box, and one long row ran off the edge (B7-271).
            let narrow = ui.max_rect().width() < 640.0;
            // In a narrow pane the row wraps, with the groups kept whole (name, device and basis
            // plus Remove are about 440 px). Wide, it stays a plain row: the value box is in it,
            // and a wrapping row loses the typing there.
            let first_row = |ui: &mut egui::Ui| {
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut p.name).desired_width(110.0))
                    .changed();
                let bound = p.device.clone().unwrap_or_default();
                let mut names: Vec<&str> = vec!["no device"];
                names.extend(devices.iter().map(String::as_str));
                let mut at = devices
                    .iter()
                    .position(|d| *d == bound)
                    .map_or(0, |n| n + 1);
                if !bound.is_empty() && at == 0 {
                    names.push(bound.as_str());
                    at = names.len() - 1;
                }
                new_line_unless_room(ui, 125.0);
                if novo_theme::kit::dropdown_sized(
                    ui,
                    (id.0, id.1, i, "device"),
                    &mut at,
                    &names,
                    110.0,
                )
                .1
                {
                    p.device = at.checked_sub(1).and_then(|n| devices.get(n)).cloned();
                    changed = true;
                }
                let mut basis = usize::from(p.basis == Basis::Mttfd);
                new_line_unless_room(ui, 130.0);
                if widgets::segmented(ui, &mut basis, &["B10d", "MTTFd"]) {
                    p.basis = if basis == 0 {
                        Basis::B10d
                    } else {
                        Basis::Mttfd
                    };
                    changed = true;
                }
                if narrow {
                    // Remove stays on the first line: with the numbers it made the second one
                    // wider than a docked pane (about 480 px) and the window scrolled sideways.
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                } else {
                    changed |= part_numbers(ui, p, i, &mut value_anchor, Some(&mut remove), true);
                }
            };
            if narrow {
                ui.horizontal_wrapped(first_row);
            } else {
                ui.horizontal(first_row);
            }
            if narrow {
                // Short lines: the whole of it was wider than a docked pane (about 440 px).
                ui.horizontal(|ui| {
                    changed |= part_numbers(ui, p, i, &mut value_anchor, None, false);
                });
                ui.horizontal(|ui| {
                    changed |= part_response(ui, p, i, None);
                });
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    if ui.button("Add part").clicked() {
        let n = list.len() + 1;
        list.push(PartRef::new(format!("Part {n}")));
        changed = true;
    }
    changed
}

impl NovoApp {
    /// Writes the edited functions into the project as one undo step, once
    /// nothing is being typed or dragged.
    pub(in crate::app) fn commit_safety_functions(&mut self, ctx: &egui::Context) {
        let Some(win) = self.wb.engineering.safety.as_ref() else {
            return;
        };
        if !win.bound.dirty
            || ctx.input(|i| i.pointer.any_down())
            || ctx.memory(|m| m.focused()).is_some()
        {
            return;
        }
        let list = win.bound.list.clone();
        let ok = self.store_safety_functions(&list);
        if let Some(win) = self.wb.engineering.safety.as_mut() {
            win.bound.dirty = !ok;
        }
    }

    /// Writes edited validation records, once nothing is being typed.
    pub(in crate::app) fn commit_safety_validation(&mut self, ctx: &egui::Context) {
        let Some(win) = self.wb.engineering.safety.as_ref() else {
            return;
        };
        if !win.bound.validation.dirty
            || ctx.input(|i| i.pointer.any_down())
            || ctx.memory(|m| m.focused()).is_some()
        {
            return;
        }
        let list = win.bound.validation.list.clone();
        let ok = self.store_safety_validation(&list);
        if let Some(win) = self.wb.engineering.safety.as_mut() {
            win.bound.validation.dirty = !ok;
        }
    }

    /// Writes `list` into the project now. Used when the window closes with
    /// an edit not yet written, so a close never loses it.
    pub(in crate::app) fn store_safety_functions(&mut self, list: &[SafetyFunction]) -> bool {
        let value = encode(list);
        self.edit_project("Safety functions", |tx| {
            novo_checks::standards::set_info_property(tx, FUNCTIONS_KEY, value)
        })
    }
}
