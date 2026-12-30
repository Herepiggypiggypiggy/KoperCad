//! The Wire test tab of Commissioning mode: the point-to-point continuity
//! and insulation test sheet (novo-commissioning `test_sheet`), worked at the
//! bench in wiring order. A reading is typed against the expected value; a
//! miss opens a punch item and fails the wire's Continuity check, so the
//! Checks tab and the Punch tab follow without a second entry. The wires
//! nobody has measured stay listed in red: the dead wire cross-check.
//!
//! Expected values are planning values from the drawing, not a compliance
//! test record; the tab and the printed sheet say so.

use std::rc::Rc;

use eframe::egui;
use novo_commissioning::{
    BuildPlan, CheckKind, ContinuityInput, PointState, ReadingInput, Target, TestSheet, Verdict,
    point_state, record_reading, test_progress, untested,
};
use novo_core::{Project, WireId};
use novo_theme::{Palette, icons, space, widgets};

use super::file_name;
use super::flags::job;
use super::{CommissioningMode, now};
use crate::app::cabinet::bar::note_ctx;
use crate::app::{Level, NovoApp};

/// What the tab asks the app to do after the frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum TestAction {
    WritePdf,
}

/// State of the tab: the sheet kept for the revision, the wire being
/// measured and the two fields being typed.
#[derive(Default)]
pub(in crate::app) struct TestState {
    sheet: Option<(u64, Rc<TestSheet>)>,
    pub(in crate::app) selected: Option<WireId>,
    pub(in crate::app) continuity: String,
    pub(in crate::app) insulation: String,
    /// What the last Record did, shown under the form.
    pub(in crate::app) last: String,
}

/// A typed number: comma or point, no negative, finite.
pub(in crate::app) fn parse_number(text: &str) -> Option<f64> {
    let v: f64 = text.trim().replace(',', ".").parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// A continuity reading typed in ohms, or what is wrong with it.
fn ohm_reading(text: &str) -> Result<f64, String> {
    match parse_number(text) {
        Some(v) if v > MAX_OHM => Err(format!(
            "{} ohm is not a reading: a wire over {MAX_OHM:.0} ohm is open, press Open circuit",
            text.trim()
        )),
        Some(v) => Ok(v),
        None => Err("Type the ohms as a number, for example 0.12".to_owned()),
    }
}

/// An insulation reading typed in megohms, or what is wrong with it.
fn megohm_reading(text: &str) -> Result<f64, String> {
    match parse_number(text) {
        Some(v) if v > MAX_MEGOHM => Err(format!(
            "{} megohm is more than a tester shows: check the number (limit {MAX_MEGOHM:.0})",
            text.trim()
        )),
        Some(v) => Ok(v),
        None => Err("Type the megohms as a number, for example 50".to_owned()),
    }
}

/// The largest continuity reading taken as a number, ohms. A wire that
/// reads more is open: the Open button records that.
const MAX_OHM: f64 = 100_000.0;
/// The largest insulation reading taken as a number, megohms (testers stop
/// at a few thousand).
const MAX_MEGOHM: f64 = 100_000.0;

impl CommissioningMode {
    /// The sheet for the project as it is now and the settings kept.
    pub(in crate::app) fn test_sheet(&mut self, project: &Project) -> Rc<TestSheet> {
        let revision = self.cache_revision(project);
        if let Some((r, sheet)) = &self.test.sheet
            && *r == revision
            && sheet.settings == self.store.test_settings()
        {
            return Rc::clone(sheet);
        }
        let plan = self.plan(project);
        let sheet = Rc::new(TestSheet::of(
            project,
            &BuildPlan::of(project),
            &plan,
            self.store.test_settings(),
        ));
        self.test.sheet = Some((revision, Rc::clone(&sheet)));
        sheet
    }

    /// Records what is typed for the selected wire. Returns false when
    /// nothing valid was typed.
    pub(in crate::app) fn record_typed(&mut self, project: &Project, open: bool) -> bool {
        let sheet = self.test_sheet(project);
        let Some(point) = self.test.selected.and_then(|w| sheet.point(w)) else {
            return false;
        };
        let typed_c = self.test.continuity.trim();
        let typed_i = self.test.insulation.trim();
        let continuity = if open {
            Some(ContinuityInput::Open)
        } else if typed_c.is_empty() {
            None
        } else {
            match ohm_reading(typed_c) {
                Ok(v) => Some(ContinuityInput::Ohm(v)),
                Err(why) => {
                    self.test.last = why;
                    return false;
                }
            }
        };
        let insulation_mohm = if typed_i.is_empty() {
            None
        } else {
            match megohm_reading(typed_i) {
                Ok(v) => Some(v),
                Err(why) => {
                    self.test.last = why;
                    return false;
                }
            }
        };
        if continuity.is_none() && insulation_mohm.is_none() {
            self.test.last = "Type a reading first".to_owned();
            return false;
        }
        let r = record_reading(
            &mut self.store,
            point,
            ReadingInput {
                continuity,
                insulation_mohm,
            },
            &self.who,
            &now(),
        );
        self.dirty = true;
        let missed = r.verdicts.continuity == Some(Verdict::Miss)
            || r.verdicts.insulation == Some(Verdict::Miss);
        self.test.last = if missed {
            "MISS: a punch item is open on the Punch tab".to_owned()
        } else if point.number.is_empty() {
            "Recorded".to_owned()
        } else {
            // The form has already moved on: say which wire this was.
            format!("Recorded (wire {})", point.number)
        };
        self.test.continuity.clear();
        self.test.insulation.clear();
        // Carry on with the next wire nobody has measured.
        let seq = point.seq;
        let next = untested(&sheet, &self.store)
            .into_iter()
            .find(|p| p.seq > seq)
            .or_else(|| untested(&sheet, &self.store).into_iter().next())
            .map(|p| p.wire);
        if let Some(next) = next {
            self.select_test_wire(project, next);
        }
        true
    }

    pub(in crate::app) fn select_test_wire(&mut self, project: &Project, wire: WireId) {
        self.test.selected = Some(wire);
        self.test.continuity.clear();
        self.test.insulation.clear();
        if let Some(w) = project.wire(wire) {
            self.reveal_wire = Some((w.page, wire));
        }
        self.selected = Some(Target::Wire(wire));
    }
}

/// A stored reading as a row says it: `open (max 0.23 ohm)` becomes
/// `open, limit 0.23 ohm`, `0.12 ohm (max 0.23)` becomes `0.12 ohm, limit 0.23 ohm`.
pub(in crate::app) fn reading_text(value: &str) -> String {
    let Some((head, tail)) = value.split_once(" (max ") else {
        return value.to_owned();
    };
    let limit = tail.trim_end_matches(')');
    let limit = if limit.ends_with("ohm") {
        limit.to_owned()
    } else {
        format!("{limit} ohm")
    };
    format!("{head}, limit {limit}")
}

fn state_mark(p: &Palette, state: PointState) -> (&'static str, egui::Color32) {
    match state {
        PointState::NotTested => (icons::CIRCLE, p.error),
        PointState::Partial => (icons::CHECK_CIRCLE, p.warning),
        PointState::Complete => (icons::CHECK_CIRCLE, p.success),
        PointState::Miss => (icons::WARNING_OCTAGON, p.error),
    }
}

/// Rows of the wiring order list that show at once.
const LIST_ROWS: f32 = 6.0;

/// The whole tab scrolls, so the wiring order list never shares the panel's
/// last rows with the button below it.
pub(in crate::app) fn test_tab(
    ui: &mut egui::Ui,
    mode: &mut CommissioningMode,
    project: &Project,
) -> Option<TestAction> {
    // The dock clips what is wider than it: keep the bar inside the visible part.
    let width = (ui.clip_rect().right() - ui.max_rect().left())
        .min(ui.available_width())
        .max(120.0);
    // A solid bar, so it shows on the dark panel and the list is seen to scroll.
    ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical()
        .id_salt("test_tab")
        .auto_shrink([false, false])
        .max_width(width)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.set_max_width(width - 14.0);
            test_tab_body(ui, mode, project)
        })
        .inner
}

fn test_tab_body(
    ui: &mut egui::Ui,
    mode: &mut CommissioningMode,
    project: &Project,
) -> Option<TestAction> {
    let p = Palette::of(ui);
    let sheet = mode.test_sheet(project);
    let mut action = None;
    if sheet.points.is_empty() {
        ui.weak("This project has no wires to test yet");
        return None;
    }
    let progress = test_progress(&sheet, &mode.store);
    let mut notes = vec![
        "Design aid: expected values are planning values from the drawing, not a compliance test record."
            .to_owned(),
    ];
    // Wire-it and the cut list count connections: one drawn through several wires is one.
    let bench = novo_reports::wire_it_plan(project).steps.len();
    if bench != progress.total {
        notes.push(format!(
            "The bench cut list and Wire-it count connections ({bench}), not drawn wires, so the numbers can differ."
        ));
    }
    notes.push("Zero the test leads first. For OL or over range press Open circuit.".to_owned());
    // Wrapping: "1 part read" made this line wider than the strip and widened the pane (B7-456).
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "{} wires in the drawing: {}",
                progress.total,
                tested_text(&progress)
            ))
            .strong(),
        );
        crate::app::window_help::mark(ui, &notes.join("\n\n"));
    });
    if progress.not_tested > 0 {
        ui.label(
            egui::RichText::new(format!(
                "{} wire(s) not tested yet (dead wire check)",
                progress.not_tested
            ))
            .color(p.error),
        );
    } else if progress.part == 0 {
        ui.label(egui::RichText::new("Every wire of the drawing is tested").color(p.success));
    }
    // Above the list so it stays in view on a low screen.
    let w = ui.button("Write test sheet PDF");
    note_ctx(
        ui.ctx(),
        "commissioning.test_pdf",
        "Write test sheet PDF",
        &w,
    );
    if w.clicked() {
        action = Some(TestAction::WritePdf);
    }
    ui.add_space(space::S);

    // Expected values.
    let mut settings = mode.store.test_settings();
    let before = settings;
    egui::CollapsingHeader::new("Expected values")
        .id_salt("test_settings")
        .show(ui, |ui| {
            ui.checkbox(&mut settings.insulation, "Also read insulation");
            ui.horizontal(|ui| {
                ui.label("Test voltage");
                novo_theme::kit::integer_field(ui, &mut settings.insulation_volts, "V", 24..=1000);
            });
            ui.horizontal(|ui| {
                ui.label("Least insulation");
                ui.add(
                    novo_theme::kit::NumberField::new(&mut settings.min_insulation_mohm)
                        .range(0.1..=1000.0)
                        .step(0.1)
                        .unit("Mohm"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Contact allowance");
                ui.add(
                    novo_theme::kit::NumberField::new(&mut settings.contact_ohm)
                        .range(0.0..=1.0)
                        .step(0.01)
                        .unit("ohm"),
                );
            });
            crate::app::window_help::mark(
                ui,
                "Wire resistance is copper at 20 C from the drawn length, times a 1.25 margin.",
            );
        });
    if settings != before {
        mode.store.set_test_settings(settings);
        mode.dirty = true;
    }

    // The wire being measured.
    if mode.test.selected.is_none_or(|w| sheet.point(w).is_none()) {
        let first = untested(&sheet, &mode.store)
            .first()
            .map(|p| p.wire)
            .or_else(|| sheet.points.first().map(|p| p.wire));
        mode.test.selected = first;
        if let Some(w) = first {
            mode.selected = Some(Target::Wire(w));
        }
    }
    if let Some(point) = mode.test.selected.and_then(|w| sheet.point(w)) {
        ui.separator();
        let name = if point.number.is_empty() {
            point.kind.short()
        } else {
            point.number.clone()
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("#{}  {name}", point.seq)).strong());
            if !point.hint.is_empty() {
                crate::app::window_help::mark(ui, &point.hint);
            }
        });
        ui.label(
            egui::RichText::new(format!("{} -> {}", point.from, point.to))
                .small()
                .color(p.text_secondary),
        );
        let mut record = false;
        let mut open = false;
        ui.horizontal(|ui| {
            ui.label(format!("Continuity {}", point.expected.continuity_text()));
        });
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut mode.test.continuity)
                    .hint_text("ohm")
                    .desired_width(80.0),
            );
            note_ctx(ui.ctx(), "commissioning.test_ohm", "Continuity reading", &r);
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                record = true;
            }
            let o = ui
                .button("Open circuit")
                .on_hover_text("The meter showed no connection: a miss");
            note_ctx(ui.ctx(), "commissioning.test_open", "Open circuit", &o);
            open = o.clicked();
        });
        if point.expected.insulation.is_some() {
            ui.label(format!("Insulation {}", point.expected.insulation_text()));
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut mode.test.insulation)
                        .hint_text("Mohm")
                        .desired_width(80.0),
                );
                note_ctx(
                    ui.ctx(),
                    "commissioning.test_mohm",
                    "Insulation reading",
                    &r,
                );
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    record = true;
                }
            });
            // A safety line: stays on screen, not behind a "?".
            ui.weak("Disconnect electronics and surge arresters before an insulation test");
        }
        let b = ui.button("Record");
        note_ctx(ui.ctx(), "commissioning.test_record", "Record button", &b);
        if b.clicked() {
            record = true;
        }
        if (record || open) && !mode.record_typed(project, open) && mode.test.last.is_empty() {
            mode.test.last = "Type a reading first".to_owned();
        }
        if !mode.test.last.is_empty() {
            let missed = mode.test.last.starts_with("MISS");
            ui.label(
                egui::RichText::new(&mode.test.last)
                    .small()
                    .color(if missed { p.error } else { p.text_secondary }),
            );
        }
    }

    ui.separator();
    widgets::section_label(ui, "Wiring order");
    let mut pick = None;
    // Whole rows only: a half row behind the edge reads as a layout fault, and
    // the bar stays visible so the list is known to scroll. The row pitch is
    // the one measured on the last frame.
    let pitch_id = egui::Id::new("test_list_pitch");
    let pitch: f32 = ui
        .ctx()
        .data(|d| d.get_temp(pitch_id))
        .unwrap_or_else(|| ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
    // Six whole rows, less the gap that trails the last one.
    let height = LIST_ROWS * pitch - ui.spacing().item_spacing.y;
    let mut first_rows: Vec<f32> = Vec::new();
    egui::ScrollArea::vertical()
        .id_salt("test_list")
        .auto_shrink([false, true])
        .max_height(height)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            for point in &sheet.points {
                let state = point_state(&mode.store, point);
                let (icon, colour) = state_mark(p, state);
                let name = if point.number.is_empty() {
                    point.kind.short()
                } else {
                    point.number.clone()
                };
                let selected = mode.test.selected == Some(point.wire);
                let shown = |kind| {
                    mode.store.record(Target::Wire(point.wire), kind).map(|r| {
                        if r.value.is_empty() && r.state == novo_commissioning::CheckState::Passed {
                            "ticked on Checks".to_owned()
                        } else {
                            reading_text(&r.value)
                        }
                    })
                };
                let insulation = mode
                    .store
                    .insulation(point.wire)
                    .map(|r| format!("{} Mohm{}", r.mohm, if r.ok { "" } else { ", too low" }));
                let reading = row_reading(shown(CheckKind::Continuity), insulation);
                let row = ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(icon).color(colour));
                    let text = if reading.is_empty() {
                        format!("{}.  Wire {name}", point.seq)
                    } else {
                        format!("{}.  Wire {name}, {reading}", point.seq)
                    };
                    // Cut at the pane edge instead of widening the pane (B7-456);
                    // the whole row is in the hover text.
                    ui.add(egui::Button::selectable(selected, &text).truncate())
                        .on_hover_text(format!(
                            "{text}\n{} -> {}\nContinuity {}",
                            point.from,
                            point.to,
                            point.expected.continuity_text()
                        ))
                });
                if first_rows.len() < 2 {
                    first_rows.push(row.response.rect.top());
                }
                if row.inner.clicked() {
                    pick = Some(point.wire);
                }
            }
        });
    if let [a, b] = first_rows[..] {
        ui.ctx().data_mut(|d| d.insert_temp(pitch_id, b - a));
    }
    if let Some(w) = pick {
        mode.test.last.clear();
        mode.select_test_wire(project, w);
    }
    action
}

impl NovoApp {
    /// Writes the test sheet PDF next to the project (`<project> test
    /// sheet.pdf`), replacing only a file of this program's own making.
    pub(in crate::app) fn export_test_sheet(&mut self) -> Option<std::path::PathBuf> {
        let (dir, stem) = self.export_base()?;
        let path = crate::app::pdf::replaceable_path(&dir.join(format!("{stem} test sheet.pdf")));
        self.export_test_sheet_to(&path)
    }

    pub(in crate::app) fn export_test_sheet_to(
        &mut self,
        path: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        self.load_commissioning();
        let name = self.machine_title().unwrap_or_default();
        let choice = self.machine_variant();
        let project = self.backend.document().map(|d| d.project())?;
        let project: &Project = choice.as_deref().unwrap_or(project);
        let revision = project.revision();
        let mode = self.wb.modes.commissioning.as_mut()?;
        let sheet = mode.test_sheet(project);
        let output = novo_commissioning::test_sheet_report(&sheet, &mode.store, revision);
        if sheet.points.is_empty() {
            self.message(Level::Info, "There are no wires to put on a test sheet.");
            return None;
        }
        let options = novo_pdf::ReportPdfOptions {
            title: format!("{name}  Continuity and insulation test sheet"),
            row_mm: output
                .sections
                .iter()
                .map(|s| (s.key.clone(), novo_commissioning::build_sheet_row_mm(s)))
                .collect(),
            language: self.report_translator(),
            ..novo_pdf::ReportPdfOptions::default()
        };
        let bytes = novo_pdf::export_report_pdf(&[&output], &options);
        let replaced = path.exists();
        match crate::app::pdf::write_replacing(path, &bytes) {
            Ok(()) => {
                self.job_ok(job::TEST_SHEET);
                let verb = if replaced { "Replaced" } else { "Exported" };
                self.message_file(format!("{verb} {}", file_name(path)), path);
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_error(job::TEST_SHEET, "Test sheet not exported", &e, true);
                None
            }
        }
    }
}

/// What a wiring order row says was read: continuity, insulation or both.
fn row_reading(continuity: Option<String>, insulation: Option<String>) -> String {
    [
        continuity.filter(|c| !c.is_empty()),
        insulation
            .filter(|i| !i.is_empty())
            .map(|i| format!("insulation {i}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
}

/// The counts of the top line. A wire with one reading of two is not yet
/// tested: the list shows it amber.
fn tested_text(p: &novo_commissioning::TestProgress) -> String {
    let part = match p.part {
        0 => String::new(),
        n => format!("{n} part read, "),
    };
    format!("{} tested, {part}{} missed", p.complete + p.miss, p.miss)
}

#[cfg(test)]
mod tests {
    use super::{parse_number, reading_text};
    use crate::actions::Action;
    use crate::app::commissioning::Tab;
    use crate::app::gate1_tests::Drive;
    use crate::app::workspace::Workspace;
    use novo_commissioning::{CheckKind, CheckState, Target};

    fn bench() -> (tempfile::TempDir, Drive) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        d.app.switch_workspace(Workspace::Commissioning);
        for _ in 0..3 {
            d.frame();
        }
        d.app.wb.modes.commissioning.as_mut().unwrap().tab = Tab::Test;
        for _ in 0..3 {
            d.frame();
        }
        (dir, d)
    }

    #[test]
    fn a_row_with_only_an_insulation_reading_shows_it() {
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(super::row_reading(None, None), "");
        assert_eq!(
            super::row_reading(None, some("0.4 Mohm, too low")),
            "insulation 0.4 Mohm, too low"
        );
        assert_eq!(
            super::row_reading(some("0.12 ohm"), some("50 Mohm")),
            "0.12 ohm, insulation 50 Mohm"
        );
    }

    #[test]
    fn a_wire_with_one_reading_of_two_is_not_counted_as_tested() {
        let p = novo_commissioning::TestProgress {
            total: 88,
            not_tested: 85,
            part: 1,
            complete: 1,
            miss: 1,
        };
        assert_eq!(super::tested_text(&p), "2 tested, 1 part read, 1 missed");
    }

    #[test]
    fn the_tab_selects_the_first_unmeasured_wire_and_a_typed_miss_opens_a_punch_item() {
        let (_dir, mut d) = bench();
        let project = d.doc().project().clone();
        let mode = d.app.wb.modes.commissioning.as_mut().unwrap();
        let first = mode.test.selected.expect("a wire is selected");
        let sheet = mode.test_sheet(&project);
        assert_eq!(sheet.points[0].wire, first);
        mode.test.continuity = "99".into();
        assert!(mode.record_typed(&project, false));
        assert_eq!(
            mode.store.state(Target::Wire(first), CheckKind::Continuity),
            CheckState::Failed
        );
        assert_eq!(mode.store.open_punch_count(), 1);
        assert!(mode.test.last.starts_with("MISS"));
        // The tab moved on to the next wire nobody measured.
        assert_ne!(mode.test.selected, Some(first));
        assert!(mode.dirty);
    }

    /// The wire test lesson: "Recorded" and the 1.25 margin (copper at 20 °C is `COPPER_OHM_MM2_PER_M`).
    #[test]
    fn the_wire_test_lesson_quotes_the_recorded_line_and_the_expected_values() {
        let (_dir, mut d) = bench();
        let project = d.doc().project().clone();
        let mode = d.app.wb.modes.commissioning.as_mut().unwrap();
        mode.test_sheet(&project);
        mode.test.continuity = "0.05".into();
        assert!(mode.record_typed(&project, false));
        assert!(mode.test.last.starts_with("Recorded"));
        assert_eq!(mode.store.open_punch_count(), 0);
        let defaults = novo_commissioning::TestSettings::default();
        assert_eq!(defaults.margin, 1.25);
    }

    #[test]
    fn nonsense_is_refused_and_records_nothing() {
        let (_dir, mut d) = bench();
        let project = d.doc().project().clone();
        let mode = d.app.wb.modes.commissioning.as_mut().unwrap();
        mode.test.continuity = "abc".into();
        assert!(!mode.record_typed(&project, false));
        mode.test.continuity.clear();
        assert!(!mode.record_typed(&project, false));
        assert!(mode.store.is_empty());
    }

    #[test]
    fn the_exported_sheet_pdf_lands_next_to_the_project() {
        let (dir, mut d) = bench();
        let path = dir.path().join("sheet.pdf");
        let out = d.app.export_test_sheet_to(&path).expect("written");
        assert_eq!(out, path);
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn a_reading_row_spells_out_the_limit() {
        assert_eq!(reading_text("open (max 0.23 ohm)"), "open, limit 0.23 ohm");
        assert_eq!(
            reading_text("0.12 ohm (max 0.23)"),
            "0.12 ohm, limit 0.23 ohm"
        );
        assert_eq!(reading_text("fine"), "fine");
    }

    #[test]
    fn numbers_take_a_comma_or_a_point_and_refuse_nonsense() {
        assert_eq!(parse_number("0.12"), Some(0.12));
        assert_eq!(parse_number(" 0,12 "), Some(0.12));
        assert_eq!(parse_number("-1"), None);
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("NaN"), None);
        assert_eq!(parse_number("inf"), None);
        assert_eq!(parse_number(""), None);
    }
}

#[cfg(test)]
mod reading_tests {
    use super::{megohm_reading, ohm_reading};

    #[test]
    fn readings_a_meter_cannot_show_are_refused_with_a_hint() {
        // Hardware test LSC-15: 1e308 was recorded and printed in full.
        assert_eq!(ohm_reading("0,15"), Ok(0.15));
        assert_eq!(ohm_reading("0"), Ok(0.0));
        assert!(
            ohm_reading("1e308")
                .unwrap_err()
                .contains("press Open circuit")
        );
        assert!(ohm_reading("-1").is_err() && ohm_reading("abc").is_err());
        assert_eq!(megohm_reading("50"), Ok(50.0));
        assert!(
            megohm_reading("1e308")
                .unwrap_err()
                .contains("more than a tester")
        );
    }
}
