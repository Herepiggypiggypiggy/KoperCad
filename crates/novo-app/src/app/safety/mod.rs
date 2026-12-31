//! "Safety functions" (Check menu, `check.safety`): the ISO 13849-1
//! performance level of a machine safety function. Pick the risk graph
//! (S, F, P) for the required PL, describe each subsystem (category, the
//! parts of each channel with MTTFd or B10d, DCavg, CCF) and read PFHd and
//! the achieved PL, with the series total against the requirement.
//!
//! This is a calculation aid, not a certification: the engine's own
//! disclaimer is shown in the window. The functions and the calculator are kept
//! in the project; use "Copy as text" to put the result in the documentation.

use std::cell::Cell;
use std::fmt::Write as _;

use eframe::egui;
use novo_safety::{
    Category, Combined, Component, DISCLAIMER, Frequency, PerformanceLevel, Probability, Severity,
    Subsystem, SubsystemResult, combine_series, mttfd_from_b10d, operations_per_year,
    replace_after_years, required_pl, wear_out_years,
};
use novo_theme::widgets;

use super::{Level, NovoApp};

thread_local! {
    /// Bumped when another project takes over, so a row one lesson opened is closed again for the
    /// next: egui remembers what is open by id (walk R2CC-2). Per thread: the UI has one.
    static OPEN_EPOCH: Cell<u64> = const { Cell::new(0) };
}

/// A new project: every row goes back to how it starts.
pub(in crate::app) fn forget_open_rows() {
    OPEN_EPOCH.set(OPEN_EPOCH.get() + 1);
}

/// The part of a row's id that changes with the project.
pub(in crate::app) fn open_epoch() -> u64 {
    OPEN_EPOCH.get()
}

pub(in crate::app) mod calc;
pub(in crate::app) mod doc;
mod functions;
pub(in crate::app) mod report;
mod stopping;
mod stopping_sim;
#[cfg(test)]
pub(in crate::app) use functions::{rating_text, sff_note, test_text};
#[cfg(test)]
pub(in crate::app) use stopping::STOPPING_KEY;
pub(in crate::app) mod risk;
mod spec_ui;
pub(in crate::app) mod validation_ui;
pub(in crate::app) use validation_ui::REVEALED;

/// How a part's reliability is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PartBasis {
    /// MTTFd in years, from the maker.
    Mttfd,
    /// B10d in cycles; MTTFd follows from the duty.
    B10d,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PartInput {
    pub name: String,
    pub basis: PartBasis,
    pub value: f64,
}

impl PartInput {
    fn new(name: &str) -> Self {
        PartInput {
            name: name.to_owned(),
            basis: PartBasis::Mttfd,
            value: 30.0,
        }
    }

    fn component(&self, nop: f64) -> Component {
        match self.basis {
            PartBasis::Mttfd => Component::new(&self.name, self.value),
            PartBasis::B10d => Component::new(&self.name, mttfd_from_b10d(self.value, nop)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct SubsystemInput {
    pub name: String,
    pub category: Category,
    pub channel1: Vec<PartInput>,
    pub channel2: Vec<PartInput>,
    pub dc_percent: f64,
    pub ccf: u32,
}

impl SubsystemInput {
    fn new(name: &str) -> Self {
        SubsystemInput {
            name: name.to_owned(),
            category: Category::C3,
            channel1: vec![PartInput::new("Part 1")],
            channel2: Vec::new(),
            dc_percent: 90.0,
            ccf: 65,
        }
    }

    pub(super) fn calculate(&self, nop: f64) -> SubsystemResult {
        Subsystem {
            name: self.name.clone(),
            category: self.category,
            channel1: self.channel1.iter().map(|p| p.component(nop)).collect(),
            channel2: self.channel2.iter().map(|p| p.component(nop)).collect(),
            dc_avg_percent: self.dc_percent,
            ccf_score: self.ccf,
        }
        .calculate()
    }
}

/// What the window holds.
#[derive(Debug)]
pub(super) struct SafetyWindow {
    pub severity: Severity,
    pub frequency: Frequency,
    pub avoidance: Probability,
    pub days: f64,
    pub hours: f64,
    pub cycle_s: f64,
    pub subsystems: Vec<SubsystemInput>,
    /// The functions bound to project devices, kept in the project.
    pub bound: functions::BoundFunctions,
    /// Safe distance and safe stop section.
    pub stopping: stopping::StopInputs,
    /// 0: functions and calculator, 1: safe distance and stop.
    pub view: usize,
}

impl Default for SafetyWindow {
    fn default() -> Self {
        SafetyWindow {
            severity: Severity::S2,
            frequency: Frequency::F1,
            avoidance: Probability::P1,
            days: 220.0,
            hours: 16.0,
            cycle_s: 600.0,
            subsystems: vec![
                SubsystemInput::new("Input (E-stop)"),
                SubsystemInput::new("Logic (safety relay)"),
                SubsystemInput::new("Output (contactors)"),
            ],
            bound: Default::default(),
            stopping: Default::default(),
            view: 0,
        }
    }
}

impl SafetyWindow {
    pub(super) fn required(&self) -> PerformanceLevel {
        required_pl(self.severity, self.frequency, self.avoidance)
    }

    pub(super) fn nop(&self) -> f64 {
        operations_per_year(self.days, self.hours, self.cycle_s)
    }

    /// Per-subsystem results and their series total.
    pub(super) fn results(&self) -> (Vec<SubsystemResult>, Option<Combined>) {
        let nop = self.nop();
        let each: Vec<SubsystemResult> = self.subsystems.iter().map(|s| s.calculate(nop)).collect();
        let total = (!each.is_empty()).then(|| combine_series(&each));
        (each, total)
    }

    /// Whether the series total reaches the required PL.
    pub(super) fn meets(&self) -> Option<bool> {
        let (_, total) = self.results();
        total.map(|t| t.pl >= self.required())
    }

    pub(super) fn text(&self) -> String {
        let (each, total) = self.results();
        let mut out = format!("Safety function\nRequired {}\n", self.required());
        for (s, r) in self.subsystems.iter().zip(&each) {
            let _ = writeln!(
                out,
                "  {} (category {}): MTTFd {:.1} years, PFHd {:.2e} /h, {}",
                s.name,
                s.category.label(),
                r.mttfd_years,
                r.pfhd,
                r.pl
            );
            for p in s.channel1.iter().chain(&s.channel2) {
                if p.basis == PartBasis::B10d {
                    let _ = writeln!(out, "    {}: {}", p.name, wear_text(p.value, self.nop()));
                }
            }
            for p in &r.problems {
                let _ = writeln!(out, "    Problem: {}", p.message);
            }
        }
        if let Some(t) = total {
            let _ = writeln!(out, "Total PFHd {:.2e} /h, achieved {}", t.pfhd, t.pl);
        }
        let _ = writeln!(out, "{DISCLAIMER}");
        out
    }
}

/// Wear-out line of a part given by B10d: when to replace it.
fn wear_text(b10d: f64, nop: f64) -> String {
    let t10d = wear_out_years(b10d, nop);
    if t10d >= 1.0e6 {
        return "no wear-out limit (replace at 20 y, estimate)".to_owned();
    }
    let replace = replace_after_years(b10d, nop);
    if t10d < 20.0 {
        format!("wear-out {t10d:.1} y: replace after {replace:.1} y (estimate)")
    } else {
        format!("wear-out {t10d:.0} y: replace at 20 y (estimate)")
    }
}

fn pl_text(pl: PerformanceLevel) -> String {
    format!("{pl}")
}

impl NovoApp {
    pub(super) fn toggle_safety(&mut self) {
        match self.wb.engineering.safety.take() {
            Some(win) => {
                if win.bound.dirty {
                    self.store_safety_functions(&win.bound.list);
                }
                if win.bound.validation.dirty {
                    self.store_safety_validation(&win.bound.validation.list);
                }
                self.wb.engineering.safety = Some(win);
                self.store_safety_calculator();
                self.wb.engineering.safety = None;
            }
            None if self.is_open() => {
                let mut win = SafetyWindow::default();
                if let Some(d) = self.backend.document() {
                    calc::load(&mut win, d.project());
                    win.stopping.load(d.project());
                }
                self.wb.engineering.safety = Some(win);
            }
            None => {}
        }
    }

    pub(super) fn safety_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.safety.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        win.bound.sync(&project);
        win.bound.reveal = self
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .and_then(|s| s.point.as_ref())
            .and_then(|t| t.ui.as_ref())
            .map(|u| u.ids().iter().map(|id| (*id).to_owned()).collect())
            .unwrap_or_default();
        win.bound.sets.clone_from(&self.wb.addons.safety_sets);
        let mut open = true;
        let mut copy = None;
        let mut export = None;
        let mut doc_action: Option<usize> = None;
        let mut tab_clicked: Option<&'static str> = None;
        super::panel::dialog(ctx, "Safety functions", [700.0, 900.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Pick the risk graph for the required performance level, describe each \
subsystem (category, channel parts with MTTFd or B10d, DCavg, CCF) and read PFHd and the achieved \
PL against the requirement. A calculation aid, not a certification. Copy as text puts the result \
in the documentation.",
                );
                super::window_help::add(
                    ctx,
                    "PFHd of categories 2 to 4 is a model (estimate). The two-channel formula is \
                     calibrated to three worked examples of IFA Report 2/2017 (17, 21, 22), not to \
                     the table of ISO 13849-1; values can differ from SISTEMA. Check functions that \
                     matter with SISTEMA or the standard.",
                );
                if win.view == 0 {
                    functions::result_line(ui, &project, &mut win.bound);
                }
                // The banner follows the route of the selected function.
                let sil = win
                    .bound
                    .list
                    .get(win.bound.selected)
                    .is_some_and(|f| f.sil_route());
                super::dialog_ui::wrapped_line(
                    ui,
                    crate::theme::ui_palette().warning,
                    if sil {
                        novo_safety::SIL_DISCLAIMER
                    } else {
                        DISCLAIMER
                    },
                );
                super::dialog_ui::hint(
                    ui,
                    if sil {
                        "IEC 62061 route for the selected function. Project safety functions are kept in the project; the free calculator below is ISO 13849-1."
                    } else {
                        "ISO 13849-1. Project safety functions are kept in the project; the free calculator below is kept in the project too."
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    for (i, (label, hint)) in [
                        ("Export documentation pack (PDF)", "<project> safety documentation.pdf next to the project file (Documents\\KoperCAD until the project is saved), in the project's report language. Also part of the handover package"),
                        ("Export exchange file (CSV)", "KoperCAD's own layout: every function, block and part with the numbers SISTEMA asks for"),
                        ("Import exchange file (CSV)", "Functions in the file replace functions of the same name; others stay"),
                        ("Import parts data (CSV)", "Columns name or device, b10d_cycles, mttfd_years, response_ms: sets the value and the response time (ms) on matching parts"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let button = ui.button(*label).on_hover_text(*hint);
                        if i == 0 {
                            validation_ui::reveal(
                                ui,
                                &mut win.bound.validation.reveal,
                                "safety.doc_pack",
                                button.rect,
                            );
                            crate::app::cabinet::bar::note_ctx(
                                ui.ctx(),
                                "safety.doc_pack",
                                "Export documentation pack",
                                &button,
                            );
                        }
                        if button.clicked() {
                            doc_action = Some(i);
                        }
                    }
                });
                ui.separator();
                ui.add_space(12.0);
                let view_before = win.view;
                // Wrapping row: a docked window about 300 px wide is narrower than both tabs
                // side by side, and a row that runs on makes the whole window scroll sideways.
                let mut tab_rects = Vec::new();
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in ["Functions and calculator", "Safe distance and stop"]
                        .into_iter()
                        .enumerate()
                    {
                        let response = widgets::segment(ui, label, win.view == i);
                        tab_rects.push((response.rect, response.clicked()));
                        if response.clicked() {
                            win.view = i;
                        }
                    }
                });
                if win.view != view_before {
                    tab_clicked = Some(["safety.tab.functions", "safety.tab.distance"][win.view.min(1)]);
                }
                for ((id, name), (rect, _)) in [
                    ("safety.tab.functions", "Functions and calculator"),
                    ("safety.tab.distance", "Safe distance and stop"),
                ]
                .into_iter()
                .zip(tab_rects)
                {
                    win.bound.anchors.push((id, rect, name));
                }
                ui.separator();
                win.stopping.wear_rect = None;
                if win.view == 1 {
                    stopping::section(ui, &mut win.stopping, &mut copy, &mut win.bound.anchors);
                    win.bound.reveal_lesson_target(ui);
                } else {
                    functions::section(ui, &project, &mut win.bound, &mut copy, &mut export);
                    win.bound.reveal_lesson_target(ui);
                    ui.separator();
                    widgets::section_label(ui, "Calculator (not bound to devices)");
                    body(ui, &mut win, &mut copy);
                }
                // A control scrolled out of the pane gets no ring: it was drawn over
                // whatever lies beside it, such as the lesson card (TW-1). The anchor
                // stays, so "Do it for me" still reaches the control.
                let seen = ui.clip_rect();
                self.learn.scrolled_away = win
                    .bound
                    .anchors
                    .iter()
                    .map(|(_, rect, _)| *rect)
                    .filter(|rect| !seen.contains(rect.center()))
                    .collect();
            });
        for (id, rect, name) in std::mem::take(&mut win.bound.anchors) {
            self.anchor(id, rect, name);
        }
        if let Some(rect) = win.stopping.wear_rect {
            self.anchor("safety.wear", rect, "Wear %");
        }
        // A lesson step asks for Wear % 50 on the second tab.
        if win.view == 1 && win.stopping.wear_is(50.0) {
            self.learn_signal("safety_wear_50");
        }
        for id in std::mem::take(&mut win.bound.clicked)
            .into_iter()
            .chain(tab_clicked)
        {
            self.learn_event(novo_learn::Event::Clicked(id.to_owned()));
        }
        if let Some(i) = doc_action {
            if win.bound.dirty && self.store_safety_functions(&win.bound.list) {
                win.bound.dirty = false;
            }
            match i {
                0 => {
                    self.export_safety_doc();
                }
                1 => self.export_safety_exchange(),
                2 => self.import_safety_exchange(false),
                _ => self.import_safety_exchange(true),
            }
            // An import changes the stored functions: show them.
            win.bound.dirty = false;
        }
        if let Some(sheets) = export {
            // The report shows what is stored, so write any pending edit first.
            if win.bound.dirty && self.store_safety_functions(&win.bound.list) {
                win.bound.dirty = false;
            }
            if sheets {
                // The window's button is the same action as the palette command: a lesson that
                // waits for the command ticks on either.
                self.learn_command("export.safety_sheets");
                self.export_safety_sheets();
            } else {
                self.export_safety_report();
            }
        }
        if std::mem::take(&mut win.bound.validation.export_requested) {
            // The record reads what is stored, so write any pending edit first.
            if win.bound.validation.dirty
                && self.store_safety_validation(&win.bound.validation.list)
            {
                win.bound.validation.dirty = false;
            }
            self.wb.engineering.safety = Some(win);
            self.export_safety_validation();
            win = self.wb.engineering.safety.take().expect("put back above");
        }
        if let Some(text) = copy {
            ctx.copy_text(text);
            self.message(Level::Info, "Safety function copied as text");
        }
        if open {
            self.wb.engineering.safety = Some(win);
            self.commit_safety_functions(ctx);
            self.commit_safety_validation(ctx);
            self.commit_safety_calculator(ctx);
        } else {
            if win.bound.dirty {
                self.store_safety_functions(&win.bound.list);
            }
            if win.bound.validation.dirty {
                self.store_safety_validation(&win.bound.validation.list);
            }
            self.wb.engineering.safety = Some(win);
            self.store_safety_calculator();
            self.wb.engineering.safety = None;
        }
    }
}

/// A few exclusive choices as one segmented control.
fn segment<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) {
    let mut index = options.iter().position(|(v, _)| v == value).unwrap_or(0);
    let labels: Vec<&str> = options.iter().map(|(_, l)| *l).collect();
    functions::wrap_before(ui, 190.0);
    if widgets::segmented(ui, &mut index, &labels) {
        *value = options[index].0;
    }
}

fn body(ui: &mut egui::Ui, win: &mut SafetyWindow, copy: &mut Option<String>) {
    // The bar is drawn beside the content; leaving room for it keeps this area from being a
    // fraction of a point wider than the pane, which showed a sideways scrollbar for nothing.
    let room = (ui.available_width() - ui.spacing().scroll.allocated_width() - 2.0).max(100.0);
    let docked = super::panel::is_docked(ui.ctx(), "Safety functions");
    let mut content = |ui: &mut egui::Ui| {
        widgets::section_label(ui, "Required performance level (risk graph, annex A)");
        ui.horizontal_wrapped(|ui| {
            ui.label("Severity");
            segment(
                ui,
                &mut win.severity,
                &[(Severity::S1, "S1 slight"), (Severity::S2, "S2 serious")],
            );
            ui.label("Exposure");
            segment(
                ui,
                &mut win.frequency,
                &[(Frequency::F1, "F1 seldom"), (Frequency::F2, "F2 frequent")],
            );
            ui.label("Avoidance");
            segment(
                ui,
                &mut win.avoidance,
                &[
                    (Probability::P1, "P1 possible"),
                    (Probability::P2, "P2 scarcely"),
                ],
            );
        });
        ui.strong(format!("Required: {}", pl_text(win.required())));
        widgets::section_label(ui, "Duty (for parts given by B10d)");
        ui.horizontal_wrapped(|ui| {
            ui.label("Days per year");
            ui.add(
                novo_theme::kit::NumberField::new(&mut win.days)
                    .range(1.0..=366.0)
                    .decimals(4),
            );
            ui.label("Hours per day");
            ui.add(
                novo_theme::kit::NumberField::new(&mut win.hours)
                    .range(0.1..=24.0)
                    .decimals(4),
            );
            ui.end_row();
            ui.label("Cycle s");
            ui.add(
                novo_theme::kit::NumberField::new(&mut win.cycle_s)
                    .range(0.1..=86_400.0)
                    .decimals(4),
            );
        });
        ui.weak(format!("{:.0} operations per year", win.nop()));
        let nop = win.nop();
        let mut remove = None;
        for (i, s) in win.subsystems.iter_mut().enumerate() {
            subsystem(ui, i, s, nop, &mut remove);
        }
        if let Some(i) = remove {
            win.subsystems.remove(i);
        }
        if ui.button("Add subsystem").clicked() {
            let n = win.subsystems.len() + 1;
            win.subsystems
                .push(SubsystemInput::new(&format!("Subsystem {n}")));
        }
        ui.separator();
        let (_, total) = win.results();
        if let Some(t) = total {
            let ok = win.meets().unwrap_or(false);
            let color = if ok {
                crate::theme::ui_palette().success
            } else {
                crate::theme::ui_palette().error
            };
            ui.colored_label(
                color,
                format!(
                    "Series total: PFHd {:.2e} /h, achieved {} against required {}: {}",
                    t.pfhd,
                    pl_text(t.pl),
                    pl_text(win.required()),
                    if ok { "met" } else { "NOT met" }
                ),
            );
        }
        if ui.button("Copy as text").clicked() {
            *copy = Some(win.text());
        }
    };
    // Docked, the pane scrolls the whole window: a scroll area of its own inside it drew its
    // bar beside the content and made the pane 10 px wider than offered (a sideways bar).
    if docked {
        content(ui);
    } else {
        egui::ScrollArea::vertical()
            .max_width(room)
            .show(ui, content);
    }
}

fn parts(ui: &mut egui::Ui, id: (&str, usize), list: &mut Vec<PartInput>, nop: f64) {
    let mut remove = None;
    for (i, p) in list.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(140.0));
            // A segmented control is a group and does not wrap by itself.
            functions::wrap_before(ui, 240.0);
            segment(
                ui,
                &mut p.basis,
                &[
                    (PartBasis::Mttfd, "MTTFd (years)"),
                    (PartBasis::B10d, "B10d (cycles)"),
                ],
            );
            // The field is a group of its own that does not wrap by itself: without this it ran
            // past the pane when the row was nearly full, and the window scrolled sideways.
            functions::wrap_before(ui, 130.0);
            ui.add(
                novo_theme::kit::NumberField::new(&mut p.value)
                    .range(0.001..=1.0e9)
                    .step(1.0)
                    .decimals(4),
            );
            if p.basis == PartBasis::B10d {
                ui.weak(wear_text(p.value, nop));
            }
            if ui.button("Remove").clicked() {
                remove = Some(i);
            }
        });
        let _ = id;
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if ui.button("Add part").clicked() {
        let n = list.len() + 1;
        list.push(PartInput::new(&format!("Part {n}")));
    }
}

fn subsystem(
    ui: &mut egui::Ui,
    index: usize,
    s: &mut SubsystemInput,
    nop: f64,
    remove: &mut Option<usize>,
) {
    let result = s.calculate(nop);
    let title = format!(
        "{} · category {} · {}",
        s.name,
        s.category.label(),
        pl_text(result.pl)
    );
    egui::CollapsingHeader::new(title)
        .id_salt(("safety_subsystem", index, open_epoch()))
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(200.0));
                functions::wrap_before(ui, 200.0);
                ui.label("Category");
                segment(
                    ui,
                    &mut s.category,
                    &[
                        (Category::B, Category::B.label()),
                        (Category::C1, Category::C1.label()),
                        (Category::C2, Category::C2.label()),
                        (Category::C3, Category::C3.label()),
                        (Category::C4, Category::C4.label()),
                    ],
                );
                if ui.button("Remove subsystem").clicked() {
                    *remove = Some(index);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("DCavg %");
                ui.add(
                    novo_theme::kit::NumberField::new(&mut s.dc_percent)
                        .range(0.0..=99.9)
                        .decimals(4),
                );
                ui.label("CCF score");
                novo_theme::kit::integer_field(ui, &mut s.ccf, "", 0..=100);
            });
            ui.label("Channel 1");
            parts(ui, ("c1", index), &mut s.channel1, nop);
            ui.label("Channel 2 (blank: same as channel 1)");
            parts(ui, ("c2", index), &mut s.channel2, nop);
            ui.label(format!(
                "MTTFd {:.1} years, DCavg {:?}, PFHd {:.2e} /h, {}",
                result.mttfd_years,
                result.dc,
                result.pfhd,
                pl_text(result.pl)
            ));
            for p in &result.problems {
                ui.colored_label(crate::theme::ui_palette().error, &p.message);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worn_out_part_says_when_to_replace_it() {
        assert_eq!(
            wear_text(1e5, 21_120.0),
            "wear-out 4.7 y: replace after 4.7 y (estimate)"
        );
        assert_eq!(
            wear_text(1.37e6, 52.0),
            "wear-out 26346 y: replace at 20 y (estimate)"
        );
        assert_eq!(
            wear_text(1e5, 0.0),
            "no wear-out limit (replace at 20 y, estimate)"
        );
        let mut w = SafetyWindow::default();
        w.subsystems[0].channel1[0].basis = PartBasis::B10d;
        w.subsystems[0].channel1[0].value = 1e5;
        w.days = 220.0;
        w.hours = 16.0;
        w.cycle_s = 600.0;
        assert!(w.text().contains("replace after 4.7 y"), "{}", w.text());
    }

    #[test]
    fn the_risk_graph_gives_the_required_level() {
        let mut w = SafetyWindow {
            severity: Severity::S2,
            frequency: Frequency::F2,
            avoidance: Probability::P2,
            ..SafetyWindow::default()
        };
        assert_eq!(w.required(), PerformanceLevel::E);
        w.severity = Severity::S1;
        w.frequency = Frequency::F1;
        w.avoidance = Probability::P1;
        assert_eq!(w.required(), PerformanceLevel::A);
    }

    #[test]
    fn b10d_parts_use_the_duty_to_get_their_mttfd() {
        let nop = SafetyWindow::default().nop();
        let w = SafetyWindow {
            subsystems: vec![SubsystemInput {
                name: "Contactor".into(),
                category: Category::C3,
                channel1: vec![PartInput {
                    name: "K1".into(),
                    basis: PartBasis::B10d,
                    value: 2_000_000.0,
                }],
                channel2: Vec::new(),
                dc_percent: 99.0,
                ccf: 70,
            }],
            ..SafetyWindow::default()
        };
        let r = w.subsystems[0].calculate(nop);
        let expected = mttfd_from_b10d(2_000_000.0, nop).min(100.0);
        assert!((r.mttfd_years - expected).abs() < 1e-6, "{r:?}");
        assert!(w.text().contains("Required PL"));
        assert!(w.text().contains("Calculation aid only"));
    }

    #[test]
    fn a_weak_subsystem_fails_the_requirement_and_says_why() {
        let w = SafetyWindow {
            severity: Severity::S2,
            frequency: Frequency::F2,
            avoidance: Probability::P2,
            subsystems: vec![SubsystemInput {
                name: "Weak".into(),
                category: Category::B,
                channel1: vec![PartInput {
                    name: "Switch".into(),
                    basis: PartBasis::Mttfd,
                    value: 4.0,
                }],
                channel2: Vec::new(),
                dc_percent: 0.0,
                ccf: 0,
            }],
            ..SafetyWindow::default()
        };
        assert_eq!(w.meets(), Some(false));
    }
}
