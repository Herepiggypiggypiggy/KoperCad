//! The protection view: trip curves of the project's protective devices on
//! one log-log plot, selectivity between each device and the one behind it,
//! and the short-circuit current rating of the panel (novo-checks,
//! `protection`).
//!
//! Open it from the command palette (Ctrl+K, "Protection") or the View
//! menu. Everything is read from the project: devices with a rated current
//! and a protection symbol, their data from properties (`trip_curve`,
//! `breaking_capacity_ka`, `trip_class`, `sccr_ka`, ...), the prospective
//! current from the project property `supply.short_circuit_ka`, which the
//! fault-current box in the window writes back (one undo step) so it is
//! still there when the project is reopened. Maker
//! selectivity and back-up tables are the person's own file,
//! `protection-tables.json` in the KoperCAD folder under `%APPDATA%`, never
//! bundled. What the analysis had to assume is listed in the window.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use novo_checks::Severity;
use novo_checks::protection::devices::MakerTables;
use novo_checks::protection::map::{
    CellClass, SelectivityMap, StarterRow, StarterVerdict, starter_rows,
};
use novo_checks::protection::model::{
    self, ProjectDevice, SUPPLY_SHORT_CIRCUIT_KA, Study, StudyReport,
};
use novo_checks::protection::plot::{self, CableCurve, CoordinationPlot, MotorStart};
use novo_checks::protection::sccr::{self, Source as SccrSource};
use novo_checks::protection::selectivity::{Backup, BackupBasis, Basis, Settings, Verdict};
use novo_core::{DeviceId, Value};
use novo_theme::tokens;

use super::{Level, NovoApp};

/// File name inside the KoperCAD folder under `%APPDATA%`.
pub const TABLES_FILE: &str = "protection-tables.json";

/// `%APPDATA%\KoperCAD\protection-tables.json` (the platform's data folder
/// elsewhere).
pub fn tables_path() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(TABLES_FILE),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Curves,
    Selectivity,
    Map,
    Rating,
}

/// What the window remembers.
pub(super) struct ProtectionState {
    pub(super) open: bool,
    pub(super) tab: Tab,
    /// Devices drawn on the plot.
    pub(super) shown: BTreeSet<DeviceId>,
    /// The study, read again when the project changes.
    pub(super) study: Option<(u64, Study)>,
    /// Supply current being typed or dragged, kA, until it is saved.
    supply_override: Option<f64>,
    /// The supply box changed and is saved when it is let go.
    supply_dirty: bool,
    /// Edits to write to the project after the window is drawn.
    pending: Vec<Edit>,
    /// Entry boxes of the limiter table while they are edited.
    buffers: HashMap<(DeviceId, &'static str), String>,
    tables: MakerTables,
    tables_note: Option<String>,
    tables_loaded: bool,
    /// The analyses, for the study and supply current they were run on.
    pub(super) results: Option<Results>,
    /// The single-line diagram at a project revision: the cables and motors
    /// behind each device.
    line: Option<(u64, novo_checks::single_line::SingleLine)>,
    /// Draw the cable damage curves of the ticked devices.
    pub(super) show_cables: bool,
    /// Draw the motor starts behind the ticked devices.
    pub(super) show_motors: bool,
    /// Where the tabs and the supply box were drawn, for the lesson pointer.
    marks: Vec<(&'static str, egui::Rect, &'static str, bool)>,
}

/// One change the window asks of the project.
pub(super) enum Edit {
    /// Supply short-circuit current, kA (`None` or zero clears it).
    Supply(Option<f64>),
    /// A text entry on a device: the property key and what was typed.
    Device(DeviceId, &'static str, String),
    /// A flag on a device.
    Flag(DeviceId, &'static str, bool),
}

/// A device's own limiter-credit entries, as text for the boxes.
pub(super) struct LimiterRow {
    id: DeviceId,
    tag: String,
    fuse: bool,
    limiting: bool,
    let_through: String,
    peak_ka: String,
    i2t: String,
}

fn property_text(props: &novo_core::Properties, key: &str) -> String {
    match props.get(key) {
        Some(Value::Text(t)) => t.clone(),
        Some(Value::Float(f)) => f.to_string(),
        Some(Value::Int(i)) => i.to_string(),
        _ => String::new(),
    }
}

fn limiter_rows(project: &novo_core::Project, study: &Study) -> Vec<LimiterRow> {
    study
        .devices
        .iter()
        .filter_map(|d| {
            let props = &project.device(d.id)?.properties;
            Some(LimiterRow {
                id: d.id,
                tag: d.tag.clone(),
                fuse: d.kind == model::DeviceType::Fuse,
                limiting: matches!(props.get(model::CURRENT_LIMITING), Some(Value::Bool(true))),
                let_through: property_text(props, model::LET_THROUGH),
                peak_ka: property_text(props, model::WITHSTAND_PEAK_KA),
                i2t: property_text(props, model::WITHSTAND_I2T),
            })
        })
        .collect()
}

/// Reads a limiter-credit entry: empty clears it, a let-through table is
/// checked the way the engine reads it, the withstand values must be
/// positive numbers.
pub(super) fn limiter_value(key: &str, text: &str) -> Result<Option<Value>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if key == model::LET_THROUGH {
        model::parse_let_through(text)?;
        return Ok(Some(Value::Text(text.to_string())));
    }
    text.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| Some(Value::Float(v)))
        .ok_or_else(|| format!("\"{text}\" is not a positive number"))
}

pub(super) struct Results {
    revision: u64,
    supply_ka: Option<f64>,
    pub(super) chain: StudyReport,
    /// Every pair on every chain, with the fault current behind it.
    pub(super) map: SelectivityMap,
    /// The coordination row of each motor starter.
    pub(super) starters: Vec<StarterRow>,
    pub(super) rating: sccr::Report,
    /// Cable damage curves, motor starts and the checks against them.
    pub(super) plot: CoordinationPlot,
}

impl ProtectionState {
    pub(super) fn new() -> Self {
        Self {
            open: false,
            tab: Tab::Curves,
            shown: BTreeSet::new(),
            study: None,
            supply_override: None,
            supply_dirty: false,
            pending: Vec::new(),
            buffers: HashMap::new(),
            tables: MakerTables::default(),
            tables_note: None,
            tables_loaded: false,
            results: None,
            line: None,
            show_cables: true,
            show_motors: true,
            marks: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn set_supply_for_test(&mut self, ka: Option<f64>) {
        self.supply_override = ka;
        self.supply_dirty = true;
    }

    fn load_tables(&mut self) {
        if self.tables_loaded {
            return;
        }
        self.tables_loaded = true;
        let Some(path) = tables_path() else { return };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        match MakerTables::from_json(&text) {
            Ok(t) => {
                self.tables_note = Some(format!(
                    "{} maker table rows from {}",
                    t.rows.len(),
                    path.display()
                ));
                self.tables = t;
            }
            Err(e) => {
                self.tables_note = Some(format!("Could not read {}: {e}", path.display()));
            }
        }
    }
}

use novo_theme::data::SERIES;

impl NovoApp {
    /// The "Protection" window.
    pub(super) fn protection_window(&mut self, ctx: &egui::Context) {
        if !self.protection.open {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            self.protection.open = false;
            return;
        };
        let state = &mut self.protection;
        state.load_tables();
        let revision = project.revision();
        if state.study.as_ref().is_none_or(|(r, _)| *r != revision) {
            let study = Study::read(project, &project.netlist());
            // New devices appear on the plot; devices that went are dropped.
            let ids: BTreeSet<DeviceId> = study.devices.iter().map(|d| d.id).collect();
            state.shown.retain(|id| ids.contains(id));
            let first_time = state.study.is_none();
            if first_time {
                state.shown = ids.iter().copied().take(SERIES.len()).collect();
            }
            state.study = Some((revision, study));
            state.results = None;
        }
        let Some((_, study)) = state.study.as_ref() else {
            return;
        };
        let mut study = study.clone();
        if let Some(k) = state.supply_override {
            study.supply_ka = Some(k);
        }
        if state.line.as_ref().is_none_or(|(r, _)| *r != revision) {
            state.line = Some((revision, novo_reports::single_line::build(project)));
        }
        let stale = state
            .results
            .as_ref()
            .is_none_or(|r| r.revision != revision || r.supply_ka != study.supply_ka);
        if stale {
            state.results = Some(Results {
                revision,
                supply_ka: study.supply_ka,
                chain: study.report(&state.tables, &Settings::default()),
                map: SelectivityMap::build(&study, &state.tables, &Settings::default()),
                starters: starter_rows(&study, project),
                rating: study.sccr(&project.info().name),
                plot: state
                    .line
                    .as_ref()
                    .map(|(_, line)| CoordinationPlot::read(project, &study, line))
                    .unwrap_or_default(),
            });
        }
        let rows = limiter_rows(project, &study);
        let mut open = true;
        super::panel::dialog(ctx, "Protection", [920.0, 600.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| show(ui, state, &study, &rows));
        state.open = open;
        let marks = std::mem::take(&mut state.marks);
        let edits = std::mem::take(&mut state.pending);
        for (id, rect, label, clicked) in marks {
            self.anchor_clicked(id, rect, label, clicked);
        }
        for edit in edits {
            self.apply_protection_edit(edit);
        }
    }

    /// Writes one entry of the Protection window as one undo step; a
    /// refused entry is shown.
    pub(super) fn apply_protection_edit(&mut self, edit: Edit) -> bool {
        match edit {
            Edit::Supply(ka) => {
                self.learn_signal("supply_current_set");
                let value = ka.filter(|k| k.is_finite() && *k > 0.0).map(Value::Float);
                let done = self.edit_project("Set supply short-circuit current", |tx| {
                    novo_checks::standards::set_info_property(tx, SUPPLY_SHORT_CIRCUIT_KA, value)
                });
                self.protection.supply_override = None;
                self.protection.supply_dirty = false;
                done
            }
            Edit::Device(id, key, text) => match limiter_value(key, &text) {
                Ok(value) => {
                    self.protection.buffers.remove(&(id, key));
                    self.edit_project("Set limiter credit data", |tx| {
                        tx.set_property(id, key, value)
                    })
                }
                Err(why) => {
                    self.message(Level::Warning, format!("{key}: {why}"));
                    false
                }
            },
            Edit::Flag(id, key, on) => self.edit_project("Set current-limiting type", |tx| {
                tx.set_property(id, key, on.then_some(Value::Bool(true)))
            }),
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut ProtectionState, study: &Study, rows: &[LimiterRow]) {
    ui.horizontal(|ui| {
        for (tab, label, id) in [
            (Tab::Curves, "Curves", "protection.tab.curves"),
            (Tab::Selectivity, "Selectivity", "protection.tab.selectivity"),
            (Tab::Map, "Map", "protection.tab.map"),
            (Tab::Rating, "Panel rating", "protection.tab.rating"),
        ] {
            let segment = novo_theme::widgets::segment(ui, label, state.tab == tab);
            state.marks.push((id, segment.rect, label, segment.clicked()));
            if segment.clicked() {
                state.tab = tab;
            }
        }
        ui.add_space(16.0);
        ui.label("Fault current at the supply");
        let mut k = state.supply_override.or(study.supply_ka).unwrap_or(0.0);
        let before = k;
        let response = ui
            .add(
                novo_theme::kit::NumberField::new(&mut k)
                    .range(0.0..=1000.0)
                    .step(0.1)
                    .unit("kA"),
            )
            .on_hover_text(
                "Saved in the project as supply.short_circuit_ka when you let go (one undo step). Zero clears it. Also in Check > Electrical inputs.",
            );
        state
            .marks
            .push(("protection.supply", response.rect, "Fault current box", false));
        if (k - before).abs() > f64::EPSILON {
            state.supply_override = (k > 0.0).then_some(k);
            state.supply_dirty = true;
            state.results = None;
        }
        if state.supply_dirty && novo_theme::kit::number_committed(ui, &response) {
            state.pending.push(Edit::Supply(state.supply_override));
        }
    });
    if let Some(note) = &state.tables_note {
        ui.weak(note);
    }
    ui.separator();
    if study.devices.is_empty() {
        ui.add_space(8.0);
        ui.label("No protective devices with a rated current yet.");
        ui.weak(
            "Place fuses, breakers or overload relays and give each a rated current (property rated_current_a, or from its part). Trip curve, breaking capacity and class are read from the same place.",
        );
        return;
    }
    match state.tab {
        Tab::Curves => curves_tab(ui, state, study),
        Tab::Selectivity => selectivity_tab(ui, state, study),
        Tab::Map => map_tab(ui, state, study),
        Tab::Rating => rating_tab(ui, state, study, rows),
    }
}

fn color_of(index: usize) -> Color32 {
    SERIES[index % SERIES.len()]
}

fn status_color(status: plot::Status) -> Color32 {
    let p = crate::theme::ui_palette();
    match status {
        plot::Status::Pass => p.success,
        plot::Status::Warning => p.warning,
        plot::Status::Fail => p.error,
    }
}

fn status_word(status: plot::Status) -> &'static str {
    match status {
        plot::Status::Pass => "OK",
        plot::Status::Warning => "Check",
        plot::Status::Fail => "Fails",
    }
}

/// The cable and motor curves to draw, with their device's colour.
struct Overlay<'a> {
    cables: Vec<(&'a CableCurve, Color32)>,
    motors: Vec<(&'a MotorStart, Color32)>,
}

fn curves_tab(ui: &mut egui::Ui, state: &mut ProtectionState, study: &Study) {
    // Taken out so the lists can change `state` while the data is read.
    let results = state.results.take();
    let data = results.as_ref().map(|r| &r.plot);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(230.0);
            novo_theme::widgets::section_label(ui, "DEVICES");
            egui::ScrollArea::vertical()
                .id_salt("protection_devices")
                .max_height(ui.available_height() - 4.0)
                .show(ui, |ui| {
                    for (i, d) in study.devices.iter().enumerate() {
                        let mut on = state.shown.contains(&d.id);
                        ui.horizontal(|ui| {
                            let swatch = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover()).0;
                            ui.painter().rect_filled(swatch, 2.0, color_of(i));
                            if ui.checkbox(&mut on, "").changed() {
                                if on {
                                    state.shown.insert(d.id);
                                } else {
                                    state.shown.remove(&d.id);
                                }
                            }
                            let r = ui.label(format!("{}  {}", d.tag, d.device.curve.label));
                            if !d.assumed.is_empty() {
                                r.on_hover_text(d.assumed.join("\n"));
                                ui.weak("(estimate)");
                            }
                            if let Some(status) = data.and_then(|p| p.status_of(i)) {
                                ui.colored_label(status_color(status), status_word(status));
                            }
                        });
                    }
                    if let Some(data) = data
                        && (!data.cables.is_empty() || !data.motors.is_empty())
                    {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            novo_theme::widgets::section_label(ui, "ALSO DRAW");
                            novo_theme::widgets::help_mark(ui, &CoordinationPlot::basis().join("\n\n"));
                        });
                        ui.checkbox(&mut state.show_cables, "Cable damage curves");
                        ui.checkbox(&mut state.show_motors, "Motor starts");
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            novo_theme::widgets::section_label(ui, "AGAINST CABLE AND MOTOR");
                            novo_theme::widgets::help_mark(
                                ui,
                                "Band limits, not maker curves. Not a protection design or a safety function. Cable time: heating formula on the section in the diagram.",
                            );
                        });
                        ui.weak("Estimate from typical values");
                        for c in &data.checks {
                            let Some(d) = study.devices.get(c.device) else {
                                continue;
                            };
                            if !state.shown.contains(&d.id) {
                                continue;
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.colored_label(status_color(c.status), status_word(c.status));
                                ui.label(format!("{} \u{2192} {}", d.tag, c.subject))
                                    .on_hover_text(&c.text);
                            });
                        }
                    }
                    ui.add_space(6.0);
                    ui.weak("* assumed, hover");
                });
        });
        ui.separator();
        let ik_a = study.supply_ka.map(|k| k * 1000.0);
        let series: Vec<(&ProjectDevice, Color32)> = study
            .devices
            .iter()
            .enumerate()
            .filter(|(_, d)| state.shown.contains(&d.id))
            .map(|(i, d)| (d, color_of(i)))
            .collect();
        let shown = |i: usize| {
            study
                .devices
                .get(i)
                .is_some_and(|d| state.shown.contains(&d.id))
        };
        let overlay = data.map_or(
            Overlay {
                cables: Vec::new(),
                motors: Vec::new(),
            },
            |p| Overlay {
                cables: if state.show_cables {
                    p.cables
                        .iter()
                        .filter(|c| shown(c.device))
                        .map(|c| (c, color_of(c.device)))
                        .collect()
                } else {
                    Vec::new()
                },
                motors: if state.show_motors {
                    p.motors
                        .iter()
                        .filter_map(|m| {
                            let nearest = *m.devices.iter().find(|d| shown(**d))?;
                            Some((m, color_of(nearest)))
                        })
                        .collect()
                } else {
                    Vec::new()
                },
            },
        );
        plot(ui, &series, &overlay, ik_a);
    });
    state.results = results;
}

fn fmt_current(a: f64) -> String {
    if a >= 1000.0 {
        let k = a / 1000.0;
        if k >= 100.0 {
            format!("{k:.0} kA")
        } else if k >= 10.0 {
            format!("{k:.1} kA")
        } else {
            format!("{k:.2} kA")
        }
    } else if a >= 100.0 {
        format!("{a:.0} A")
    } else {
        format!("{a:.1} A")
    }
}

fn fmt_time(s: f64) -> String {
    if !s.is_finite() {
        "no limit".to_string()
    } else if s < 1.0 {
        format!("{:.0} ms", s * 1000.0)
    } else if s < 120.0 {
        format!("{s:.1} s")
    } else if s < 7200.0 {
        format!("{:.0} min", s / 60.0)
    } else {
        format!("{:.1} h", s / 3600.0)
    }
}

/// The decade labels along an axis.
fn decade_label_current(exp: i32) -> String {
    fmt_current(10f64.powi(exp))
}

fn decade_label_time(exp: i32) -> String {
    let s = 10f64.powi(exp);
    if s < 1.0 {
        format!("{:.0} ms", s * 1000.0)
    } else if s < 60.0 {
        format!("{s:.0} s")
    } else if s < 3600.0 {
        format!("{:.0} min", s / 60.0)
    } else {
        format!("{:.0} h", s / 3600.0)
    }
}

/// The log-log plot: each device a band from its fastest to its slowest trip
/// time, the supply fault current a dashed line.
fn plot(
    ui: &mut egui::Ui,
    series: &[(&ProjectDevice, Color32)],
    overlay: &Overlay<'_>,
    ik_a: Option<f64>,
) {
    let size = Vec2::new(
        ui.available_width().max(320.0),
        ui.available_height().max(300.0),
    );
    let (outer, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 4.0, crate::theme::ui_palette().sunken);
    let area = Rect::from_min_max(
        Pos2::new(outer.left() + 58.0, outer.top() + 12.0),
        Pos2::new(outer.right() - 14.0, outer.bottom() - 26.0),
    );
    // Axis ranges in decades.
    let lowest = series
        .iter()
        .map(|(d, _)| d.device.lowest_trip_a())
        .chain(overlay.cables.iter().map(|(c, _)| c.range_a().0))
        .chain(overlay.motors.iter().map(|(m, _)| m.rated_a))
        .fold(f64::INFINITY, f64::min);
    let highest = series
        .iter()
        .map(|(d, _)| d.device.rated_a() * 60.0)
        .chain(overlay.motors.iter().map(|(m, _)| m.start_a * 1.5))
        .fold(0.0, f64::max)
        .max(ik_a.unwrap_or(0.0) * 1.5);
    let x0 = if lowest.is_finite() {
        (lowest / 2.0).log10().floor() as i32
    } else {
        0
    };
    let x1 = if highest > 0.0 {
        highest.log10().ceil() as i32
    } else {
        5
    }
    .max(x0 + 2);
    let (y0, y1) = (-3, 4);
    let to_x = |i: f64| {
        area.left() + ((i.log10() - f64::from(x0)) / f64::from(x1 - x0)) as f32 * area.width()
    };
    let to_y = |t: f64| {
        area.bottom() - ((t.log10() - f64::from(y0)) / f64::from(y1 - y0)) as f32 * area.height()
    };
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    // Grid: decades strong, 2..9 faint.
    for e in x0..=x1 {
        for m in 1..10 {
            let i = m as f64 * 10f64.powi(e);
            if i.log10() > x1 as f64 {
                break;
            }
            let x = to_x(i);
            let stroke = if m == 1 {
                Stroke::new(1.0, crate::theme::ui_palette().border_strong)
            } else {
                Stroke::new(1.0, crate::theme::ui_palette().border_subtle)
            };
            painter.line_segment(
                [Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
                stroke,
            );
        }
        painter.text(
            Pos2::new(to_x(10f64.powi(e)), area.bottom() + 4.0),
            egui::Align2::CENTER_TOP,
            decade_label_current(e),
            font.clone(),
            crate::theme::ui_palette().text_tertiary,
        );
    }
    for e in y0..=y1 {
        for m in 1..10 {
            let t = m as f64 * 10f64.powi(e);
            if t.log10() > y1 as f64 {
                break;
            }
            let y = to_y(t);
            let stroke = if m == 1 {
                Stroke::new(1.0, crate::theme::ui_palette().border_strong)
            } else {
                Stroke::new(1.0, crate::theme::ui_palette().border_subtle)
            };
            painter.line_segment(
                [Pos2::new(area.left(), y), Pos2::new(area.right(), y)],
                stroke,
            );
        }
        painter.text(
            Pos2::new(area.left() - 6.0, to_y(10f64.powi(e))),
            egui::Align2::RIGHT_CENTER,
            decade_label_time(e),
            font.clone(),
            crate::theme::ui_palette().text_tertiary,
        );
    }
    let plot_painter = painter.with_clip_rect(area);
    let (lo_a, hi_a) = (10f64.powi(x0), 10f64.powi(x1));
    let n = 360;
    for (d, color) in series {
        let curve = &d.device.curve;
        let samples = curve.sample(lo_a, hi_a, n);
        let top = 10f64.powi(y1);
        let clamp = |t: f64| t.clamp(10f64.powi(y0), top);
        // Band: triangles between neighbouring samples that both have a
        // fastest time.
        let fill = novo_theme::data::with_alpha(*color, 46);
        let mut mesh = egui::Mesh::default();
        let mut prev: Option<(Pos2, Pos2)> = None;
        let mut upper: Vec<Pos2> = Vec::new();
        let mut lower: Vec<Pos2> = Vec::new();
        for s in &samples {
            if !s.t_min.is_finite() {
                prev = None;
                continue;
            }
            let x = to_x(s.current_a);
            let p_top = Pos2::new(x, to_y(clamp(s.t_max)));
            let p_bottom = Pos2::new(x, to_y(clamp(s.t_min)));
            upper.push(p_top);
            lower.push(p_bottom);
            if let Some((pt, pb)) = prev {
                let base = mesh.vertices.len() as u32;
                for p in [pt, pb, p_top, p_bottom] {
                    mesh.colored_vertex(p, fill);
                }
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 2, base + 3);
            }
            prev = Some((p_top, p_bottom));
        }
        plot_painter.add(egui::Shape::mesh(mesh));
        plot_painter.add(egui::Shape::line(upper, Stroke::new(1.6, *color)));
        let soft = novo_theme::data::with_alpha(*color, 150);
        plot_painter.add(egui::Shape::line(lower, Stroke::new(1.0, soft)));
        // Breaking capacity: a tick on the current axis.
        if d.device.icu_a.is_finite() && d.device.icu_a > lo_a && d.device.icu_a < hi_a {
            let x = to_x(d.device.icu_a);
            plot_painter.line_segment(
                [
                    Pos2::new(x, area.bottom() - 8.0),
                    Pos2::new(x, area.bottom()),
                ],
                Stroke::new(2.0, *color),
            );
        }
    }
    // Cable damage: dashed, in the colour of the device that protects it.
    for (n, (cable, color)) in overlay.cables.iter().enumerate() {
        let (from, to) = cable.range_a();
        let (from, to) = (from.max(lo_a), to.min(hi_a));
        if to <= from {
            continue;
        }
        let points: Vec<Pos2> = (0..=60)
            .map(|k| {
                let i = from * (to / from).powf(f64::from(k) / 60.0);
                Pos2::new(to_x(i), to_y(cable.i2t / (i * i)))
            })
            .collect();
        for shape in egui::Shape::dashed_line(&points, Stroke::new(1.8, *color), 7.0, 4.0) {
            plot_painter.add(shape);
        }
        plot_painter.text(
            Pos2::new(points[0].x + 4.0, points[0].y - 3.0 - 13.0 * n as f32),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "cable {} mm\u{b2}, heating formula",
                trim(cable.section_mm2)
            ),
            font.clone(),
            *color,
        );
    }
    // Motor starts: the block of starting current over starting time.
    for (motor, color) in &overlay.motors {
        let points: Vec<Pos2> = motor
            .outline()
            .into_iter()
            .map(|(i, t)| Pos2::new(to_x(i), to_y(t)))
            .collect();
        plot_painter.add(egui::Shape::line(points.clone(), Stroke::new(2.4, *color)));
        for p in &points {
            plot_painter.circle_filled(*p, 2.5, *color);
        }
        plot_painter.text(
            Pos2::new(points[1].x + 5.0, points[1].y),
            egui::Align2::LEFT_CENTER,
            format!(
                "{} start{}",
                motor.tag,
                if motor.ratio_assumed || motor.time_assumed {
                    " (assumed)"
                } else {
                    ""
                }
            ),
            font.clone(),
            *color,
        );
    }
    // The supply fault current.
    if let Some(ik) = ik_a.filter(|k| *k > lo_a && *k < hi_a) {
        let x = to_x(ik);
        let mut y = area.top();
        while y < area.bottom() {
            plot_painter.line_segment(
                [Pos2::new(x, y), Pos2::new(x, (y + 5.0).min(area.bottom()))],
                Stroke::new(1.2, crate::theme::ui_palette().error),
            );
            y += 10.0;
        }
        plot_painter.text(
            Pos2::new(x - 4.0, area.top() + 4.0),
            egui::Align2::RIGHT_TOP,
            format!("Ik {}", fmt_current(ik)),
            font.clone(),
            crate::theme::ui_palette().error,
        );
    }
    painter.rect_stroke(
        area,
        0.0,
        Stroke::new(1.0, crate::theme::ui_palette().border_strong),
        egui::StrokeKind::Inside,
    );
    if series.is_empty() {
        painter.text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            "Tick a device to see its curve",
            egui::FontId::proportional(tokens::FONT_BODY),
            crate::theme::ui_palette().text_secondary,
        );
    }
    // Crosshair and the times at the pointer's current.
    if let Some(pos) = response.hover_pos().filter(|p| area.contains(*p)) {
        painter.line_segment(
            [
                Pos2::new(pos.x, area.top()),
                Pos2::new(pos.x, area.bottom()),
            ],
            Stroke::new(1.0, crate::theme::ui_palette().text_tertiary),
        );
        let exp = x0 as f64 + (pos.x - area.left()) as f64 / area.width() as f64 * (x1 - x0) as f64;
        let i = 10f64.powf(exp);
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(egui::RichText::new(fmt_current(i)).strong());
            for (cable, color) in &overlay.cables {
                if let Some(t) = cable.time_at(i) {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            *color,
                            format!("cable {} mm\u{b2}", trim(cable.section_mm2)),
                        );
                        ui.label(format!("damaged after {}", fmt_time(t)));
                    });
                }
            }
            for (d, color) in series {
                let text = match d.device.curve.trip_time_range(i) {
                    None => "does not trip".to_string(),
                    Some((lo, hi)) => format!("{} to {}", fmt_time(lo), fmt_time(hi)),
                };
                ui.horizontal(|ui| {
                    ui.colored_label(*color, &d.tag);
                    ui.label(text);
                });
            }
        });
    }
}

fn selectivity_tab(ui: &mut egui::Ui, state: &mut ProtectionState, study: &Study) {
    let Some(results) = &state.results else {
        return;
    };
    let report = &results.chain;
    match results.supply_ka {
        Some(k) => {
            ui.weak(format!(
                "The fault current at every device is taken as the supply's {} kA, an upper bound: cable impedance along the way lowers it.",
                trim(k)
            ));
        }
        None => {
            ui.colored_label(
                crate::theme::ui_palette().warning,
                "No fault current at the supply. Type one above or set supply.short_circuit_ka on the project; until then only the curves can be compared.",
            );
        }
    }
    ui.add_space(6.0);
    let mut show_pair: Option<(usize, usize)> = None;
    egui::ScrollArea::vertical()
        .id_salt("protection_selectivity")
        .show(ui, |ui| {
            if report.pairs.is_empty() {
                ui.label("No device sits behind another protective device.");
                ui.weak(
                    "Selectivity needs two protective devices in series: wire a breaker or fuse behind another (a contactor between them is fine).",
                );
            } else {
                egui::Grid::new("protection_pairs")
                    .num_columns(5)
                    .striped(true)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for h in ["Upstream", "Downstream", "Selectivity", "Back-up", ""] {
                            ui.label(egui::RichText::new(h).color(crate::theme::ui_palette().text_secondary).size(tokens::FONT_SMALL));
                        }
                        ui.end_row();
                        for p in &report.pairs {
                            let (up, down) = (&study.devices[p.upstream], &study.devices[p.downstream]);
                            ui.label(&up.tag);
                            ui.label(&down.tag);
                            let s = &p.selectivity;
                            // A gG link drawn from an estimated melting energy
                            // gives an estimate, not a guarantee: the report and
                            // `kopercad-cli calc` use the standard's 1.25 In.
                            let estimated = s.basis != Basis::MakerTable
                                && [up, down].iter().any(|d| {
                                    d.assumed.iter().any(|a| a.contains("estimated melting"))
                                });
                            let basis = match s.basis {
                                Basis::Curves => "by curves",
                                Basis::CurvesAndEnergy => "by curves and let-through energy",
                                Basis::MakerTable => "by the maker's table",
                            };
                            let basis = if estimated {
                                format!("{basis} (estimate)")
                            } else {
                                basis.to_owned()
                            };
                            match s.verdict {
                                Verdict::Total => {
                                    ui.colored_label(crate::theme::ui_palette().success, format!("Total, {basis}"))
                                }
                                Verdict::Partial => ui.colored_label(
                                    crate::theme::ui_palette().warning,
                                    format!("Up to {}, {basis}", fmt_current(s.limit_a)),
                                ),
                                Verdict::None => {
                                    ui.colored_label(crate::theme::ui_palette().error, format!("None, {basis}"))
                                }
                            };
                            match &p.backup {
                                Backup::NotNeeded => ui.weak("not needed"),
                                Backup::Covered(b) => ui.colored_label(
                                    crate::theme::ui_palette().info,
                                    match b {
                                        BackupBasis::MakerTable => "covered (maker's table)",
                                        BackupBasis::LetThrough => "covered (let-through)",
                                    },
                                ),
                                Backup::NotCovered(why) => {
                                    ui.colored_label(crate::theme::ui_palette().error, "not covered").on_hover_text(why)
                                }
                            };
                            if ui.small_button("Show curves").clicked() {
                                show_pair = Some((p.upstream, p.downstream));
                            }
                            ui.end_row();
                        }
                    });
            }
            ui.add_space(10.0);
            novo_theme::widgets::section_label(ui, "FINDINGS");
            if report.findings.is_empty() {
                ui.weak("Nothing to report.");
            }
            for f in &report.findings {
                let (glyph, color) = match f.severity {
                    Severity::Error => ("●", crate::theme::ui_palette().error),
                    Severity::Warning => ("●", crate::theme::ui_palette().warning),
                    Severity::Info => ("●", crate::theme::ui_palette().info),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(color, glyph);
                    ui.label(&f.message);
                });
            }
            ui.add_space(10.0);
            assumptions(ui, study);
        });
    if let Some((a, b)) = show_pair {
        state.shown = [study.devices[a].id, study.devices[b].id]
            .into_iter()
            .collect();
        state.tab = Tab::Curves;
    }
}

fn class_color(class: CellClass) -> Color32 {
    let p = crate::theme::ui_palette();
    match class {
        CellClass::Selective => p.success,
        CellClass::Cascading => p.info,
        CellClass::Gap => p.warning,
        CellClass::Never => p.error,
    }
}

fn class_word(class: CellClass) -> &'static str {
    match class {
        CellClass::Selective => "Selective",
        CellClass::Cascading => "Cascading",
        CellClass::Gap => "Gap",
        CellClass::Never => "Never",
    }
}

/// The upstream-by-downstream map of the whole project and the starters.
fn map_tab(ui: &mut egui::Ui, state: &mut ProtectionState, study: &Study) {
    let Some(results) = &state.results else {
        return;
    };
    let map = &results.map;
    let mut show_pair: Option<(usize, usize)> = None;
    egui::ScrollArea::both()
        .id_salt("protection_map")
        .show(ui, |ui| {
            if map.cells.is_empty() {
                ui.label("No device sits behind another protective device.");
            } else {
                ui.horizontal(|ui| {
                    for class in [
                        CellClass::Selective,
                        CellClass::Cascading,
                        CellClass::Gap,
                        CellClass::Never,
                    ] {
                        let n = map.count(class);
                        ui.colored_label(class_color(class), format!("{} {n}", class_word(class)));
                        ui.add_space(8.0);
                    }
                });
                ui.add_space(4.0);
                let cols = map.columns();
                egui::Grid::new("protection_map_grid")
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("");
                        for &c in &cols {
                            ui.label(
                                egui::RichText::new(&study.devices[c].tag)
                                    .color(crate::theme::ui_palette().text_secondary)
                                    .size(tokens::FONT_SMALL),
                            );
                        }
                        ui.end_row();
                        for r in map.rows() {
                            ui.label(&study.devices[r].tag);
                            for &c in &cols {
                                let Some(cell) = map.get(r, c) else {
                                    ui.label("");
                                    continue;
                                };
                                let color = class_color(cell.class);
                                let head = match cell.class {
                                    CellClass::Selective if cell.is_tight() => {
                                        "Selective, no margin".to_owned()
                                    }
                                    CellClass::Selective => "Selective".to_owned(),
                                    _ => format!(
                                        "{} of {}",
                                        fmt_current(cell.selectivity.limit_a),
                                        cell.ik_ka.map_or("?".into(), |k| fmt_current(k * 1000.0))
                                    ),
                                };
                                let sub = if cell.is_estimate() {
                                    "(estimate)"
                                } else {
                                    "maker table"
                                };
                                let text = egui::RichText::new(format!("{head}\n{sub}"))
                                    .color(color)
                                    .size(tokens::FONT_SMALL);
                                let hover = format!(
                                    "{} behind {}: {}. Fault current {}{}. Back-up: {}.",
                                    study.devices[c].tag,
                                    study.devices[r].tag,
                                    class_word(cell.class),
                                    cell.ik_ka
                                        .map_or("not known".into(), |k| fmt_current(k * 1000.0)),
                                    if cell.ik_assumed {
                                        " (not known here: analysed up to the breaking capacity)"
                                    } else {
                                        ""
                                    },
                                    match &cell.backup {
                                        Backup::NotNeeded => "not needed".to_owned(),
                                        Backup::Covered(_) => "covered".to_owned(),
                                        Backup::NotCovered(why) => format!("not covered, {why}"),
                                    },
                                );
                                if ui
                                    .add(egui::Button::new(text).fill(color.gamma_multiply(0.12)))
                                    .on_hover_text(hover)
                                    .clicked()
                                {
                                    show_pair = Some((r, c));
                                }
                            }
                            ui.end_row();
                        }
                    });
            }
            ui.add_space(10.0);
            novo_theme::widgets::section_label(ui, "STARTERS");
            if results.starters.is_empty() {
                ui.weak("No motor starter found.");
            } else {
                egui::Grid::new("protection_starters")
                    .num_columns(6)
                    .striped(true)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for h in ["Starter", "Motor", "Fault current", "Needed", "Stated", ""] {
                            ui.label(
                                egui::RichText::new(h)
                                    .color(crate::theme::ui_palette().text_secondary)
                                    .size(tokens::FONT_SMALL),
                            );
                        }
                        ui.end_row();
                        for row in &results.starters {
                            ui.label(&row.scpd_tag);
                            ui.label(row.motors.join(", "));
                            ui.label(row.ik_ka.map_or("-".into(), |k| fmt_current(k * 1000.0)));
                            ui.label(format!(
                                "Type {}{}",
                                row.needed,
                                if row.needed_assumed { " (default)" } else { "" }
                            ));
                            ui.label(match &row.claim {
                                Some(c) => format!(
                                    "Type {}{}",
                                    c.kind,
                                    c.ka.map_or(String::new(), |k| format!(
                                        " to {}",
                                        fmt_current(k * 1000.0)
                                    ))
                                ),
                                None => "-".to_owned(),
                            });
                            let p = crate::theme::ui_palette();
                            match row.verdict {
                                StarterVerdict::Meets => ui.colored_label(p.success, "Meets"),
                                StarterVerdict::TypeTooLow => {
                                    ui.colored_label(p.warning, "Type too low")
                                }
                                StarterVerdict::BelowIk => {
                                    ui.colored_label(p.warning, "Tested below fault current")
                                }
                                StarterVerdict::BelowVoltage => {
                                    ui.colored_label(p.warning, "Tested at lower voltage")
                                }
                                StarterVerdict::NoData => ui.weak("No maker data"),
                            }
                            .on_hover_text(row.text());
                            ui.end_row();
                        }
                    });
            }
        });
    if let Some((a, b)) = show_pair {
        state.shown = [study.devices[a].id, study.devices[b].id]
            .into_iter()
            .collect();
        state.tab = Tab::Curves;
    }
}

fn assumptions(ui: &mut egui::Ui, study: &Study) {
    let any = study.devices.iter().any(|d| !d.assumed.is_empty());
    if !any {
        return;
    }
    egui::CollapsingHeader::new("What this assumes")
        .default_open(false)
        .show(ui, |ui| {
            for d in study.devices.iter().filter(|d| !d.assumed.is_empty()) {
                ui.label(egui::RichText::new(&d.tag).strong());
                for a in &d.assumed {
                    ui.weak(format!("  {a}"));
                }
            }
        });
}

fn rating_tab(ui: &mut egui::Ui, state: &mut ProtectionState, _study: &Study, rows: &[LimiterRow]) {
    let Some(results) = &state.results else {
        return;
    };
    let r = &results.rating;
    ui.horizontal(|ui| {
        let text = if r.panel_sccr_ka.is_finite() {
            format!("{} kA", trim(r.panel_sccr_ka))
        } else {
            "not limited".to_string()
        };
        ui.label(
            egui::RichText::new(text)
                .size(22.0)
                .color(crate::theme::ui_palette().text_primary),
        );
        ui.add_space(10.0);
        match (r.verdict, results.supply_ka) {
            (sccr::Verdict::Sufficient, Some(k)) => ui.colored_label(
                crate::theme::ui_palette().success,
                format!("at least the {} kA available", trim(k)),
            ),
            (sccr::Verdict::Insufficient, Some(k)) => ui.colored_label(
                crate::theme::ui_palette().error,
                format!("below the {} kA available", trim(k)),
            ),
            _ => ui.weak("no fault current at the supply to compare with"),
        };
    });
    ui.weak(r.marking());
    ui.add_space(6.0);
    for note in &r.notes {
        ui.label(note);
    }
    ui.add_space(8.0);
    limiter_credit(ui, &mut state.buffers, &mut state.pending, rows);
    ui.add_space(8.0);
    novo_theme::widgets::section_label(ui, "COMPONENTS, WEAKEST FIRST");
    egui::ScrollArea::vertical()
        .id_salt("protection_rating")
        .show(ui, |ui| {
            egui::Grid::new("protection_rating_rows")
                .num_columns(4)
                .striped(true)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for h in ["Component", "Where", "Effective", "Basis"] {
                        ui.label(egui::RichText::new(h).color(crate::theme::ui_palette().text_secondary).size(tokens::FONT_SMALL));
                    }
                    ui.end_row();
                    for row in &r.rows {
                        ui.label(&row.name);
                        ui.weak(&row.path);
                        if row.effective_ka.is_finite() {
                            ui.label(format!("{} kA", trim(row.effective_ka)));
                        } else {
                            ui.weak("never limits");
                        }
                        ui.weak(match row.source {
                            SccrSource::Marked => "marked on the device".to_string(),
                            SccrSource::Default => format!(
                                "no rating marked: default {} kA for its kind",
                                trim(row.own_ka)
                            ),
                            SccrSource::Combination => "tested with the protector ahead".to_string(),
                            SccrSource::CurrentLimiting => {
                                "held up by the current-limiting protector ahead".to_string()
                            }
                        });
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            super::window_help::note(
                ui,
                "Marked ratings come from the property sccr_ka on the device or its part. Defaults are the UL 508A table for unmarked parts, planning values to check against the edition in force. Terminals, busbars and the enclosure are not read from the drawing yet.",
            );
        });
}

fn trim(x: f64) -> String {
    let t = format!("{x:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The limiter credit: which protective devices limit the let-through
/// current and what each device withstands. Planning values from maker
/// data, saved on the device; with them a device behind a limiter can rate
/// higher than its own marking.
fn limiter_credit(
    ui: &mut egui::Ui,
    buffers: &mut HashMap<(DeviceId, &'static str), String>,
    pending: &mut Vec<Edit>,
    rows: &[LimiterRow],
) {
    egui::CollapsingHeader::new("Current-limiter credit")
        .default_open(false)
        .show(ui, |ui| {
            ui.weak(
                "A fuse or limiting breaker ahead can hold up a device behind it when the energy it lets through stays within what that device withstands. Enter the limiter's let-through points (rms A : peak A : A\u{b2}s, separated by ;) and, on the device behind it, what it withstands. A planning value from maker data, not a certified rating: the panel marking is the manufacturer's responsibility.",
            );
            egui::Grid::new("protection_limiter_rows")
                .num_columns(5)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for h in [
                        "Device",
                        "Limits",
                        "Let-through points",
                        "Withstands, peak kA",
                        "Withstands, A\u{b2}s",
                    ] {
                        ui.label(egui::RichText::new(h).color(crate::theme::ui_palette().text_secondary).size(tokens::FONT_SMALL));
                    }
                    ui.end_row();
                    for row in rows {
                        ui.label(&row.tag);
                        if row.fuse {
                            ui.weak("fuse");
                        } else {
                            let mut on = row.limiting;
                            if ui
                                .checkbox(&mut on, "")
                                .on_hover_text("A listed current-limiting breaker (property current_limiting)")
                                .changed()
                            {
                                pending.push(Edit::Flag(row.id, model::CURRENT_LIMITING, on));
                            }
                        }
                        for (key, shown, width, hint) in [
                            (model::LET_THROUGH, &row.let_through, 230.0, "10000:5000:5e4; 100000:20000:4e5"),
                            (model::WITHSTAND_PEAK_KA, &row.peak_ka, 70.0, ""),
                            (model::WITHSTAND_I2T, &row.i2t, 90.0, ""),
                        ] {
                            let id = egui::Id::new(("protection_limiter", row.id, key));
                            let focused = ui.memory(|m| m.has_focus(id));
                            let buffer = buffers.entry((row.id, key)).or_default();
                            if !focused {
                                buffer.clone_from(shown);
                            }
                            let response = ui
                                .add(
                                    egui::TextEdit::singleline(buffer)
                                        .id(id)
                                        .hint_text(hint)
                                        .desired_width(width),
                                )
                                .on_hover_text(key);
                            if response.lost_focus() && buffer.trim() != shown.trim() {
                                pending.push(Edit::Device(row.id, key, buffer.clone()));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}

#[cfg(test)]
mod tests;
