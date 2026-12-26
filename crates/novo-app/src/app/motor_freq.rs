//! Motor at variable frequency (`sim.motor_curves`, Simulate > Motor at variable frequency):
//! torque-speed curves of a motor of the drawing on a V/f drive, with the breakdown torque,
//! the torque within a current limit and the field weakening region (lane L2b, engine
//! `novo_drive::induction`).
//!
//! The motor's equivalent circuit is the one the Simulate motor start window fits to the
//! nameplate; this window runs it at other frequencies, with reactances scaled by frequency and
//! the voltage from the drive's V/f law (base frequency, boost, shape).

use eframe::egui;
use novo_core::{Project, SymbolId};
use novo_drive::drive::{VfCurve, VfShape};
use novo_drive::induction::{
    Circuit, FrequencyRow, InductionMotor, Region, SelfVentilation, Supply, TorqueLimitedBy,
};
use novo_drive::motor::Direction;
use novo_sim::analog::motor::{Connection, Motor};
use novo_sim::network::motor_of;
use novo_theme::kit::{SimRunState, SimSection, sim_run_bar, sim_section, switch};
use novo_theme::tokens;

use super::model_labels::{self, Model};

/// What the window remembers.
pub(crate) struct MotorFreq {
    pub(super) open: bool,
    motor: Option<SymbolId>,
    /// Base frequency of the V/f law; 0 follows the motor's rated frequency.
    base_hz: f64,
    boost_v: f64,
    quadratic: bool,
    /// Current limit of the drive, percent of the motor's rated current.
    limit_percent: f64,
    max_hz: f64,
    /// Standstill cooling of a self-ventilated motor, percent of the rated losses.
    cooling_percent: f64,
    show_continuous: bool,
    /// Run section: solve again whenever an input changes.
    auto: bool,
    cache: Option<(Key, Result<View, String>)>,
}

impl Default for MotorFreq {
    fn default() -> Self {
        Self {
            open: false,
            motor: None,
            base_hz: 0.0,
            boost_v: 0.0,
            quadratic: false,
            limit_percent: 150.0,
            max_hz: 100.0,
            cooling_percent: 40.0,
            show_continuous: true,
            auto: true,
            cache: None,
        }
    }
}

#[derive(Clone, PartialEq)]
struct Key {
    revision: u64,
    motor: SymbolId,
    base: u32,
    boost: u32,
    quadratic: bool,
    limit: u32,
    max_hz: u32,
    cooling: u32,
}

/// Everything the window draws.
pub(crate) struct View {
    pub tag_note: Vec<String>,
    pub motor: InductionMotor,
    pub rated_current_a: f64,
    pub rows: Vec<FrequencyRow>,
    /// `(frequency, torque-speed curve in (rpm, N m))`.
    pub curves: Vec<(f64, Vec<(f64, f64)>)>,
}

/// The induction model for a motor of the drawing, from the circuit the motor start window
/// fits: per winding values become per phase of the equivalent star.
pub(crate) fn induction_of(m: &Motor) -> Result<InductionMotor, String> {
    let k = match m.connection {
        Connection::Star => 1.0,
        Connection::Delta => 1.0 / 3.0,
    };
    InductionMotor::new(
        Circuit::new(m.r1 * k, m.x1 * k, m.r2 * k, m.x2 * k, m.xm * k),
        2 * m.pole_pairs,
        m.rated_ll,
        m.hz,
        m.rated_rpm,
    )
    .map_err(|e| e.to_string())
}

/// The numbers for one motor and one V/f law (`None` base frequency = the motor's own).
pub(crate) fn compute(motor: &Motor, notes: &[String], p: &Params) -> Result<View, String> {
    let im = induction_of(motor)?;
    let base = if p.base_hz > 0.0 { p.base_hz } else { motor.hz };
    let mut vf = VfCurve::new(motor.rated_ll, base);
    vf.shape = if p.quadratic {
        VfShape::Quadratic
    } else {
        VfShape::ConstantTorque
    };
    vf.boost_v = p.boost_v;
    vf.boost_end_hz = base / 2.0;
    let supply =
        Supply::new(motor.hz, motor.rated_ll, Direction::Positive).map_err(|e| e.to_string())?;
    let rated = im
        .at_slip(&supply, im.rated_slip())
        .map_err(|e| e.to_string())?;
    let rated_current_a = rated.stator_current_a;
    let limit = p.limit_percent / 100.0 * rated_current_a;
    let cooling = SelfVentilation {
        standstill_loss_fraction: (p.cooling_percent / 100.0).clamp(0.0, 1.0),
    };
    let mut freqs: Vec<f64> = [
        2.0, 5.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 75.0, 87.0, 100.0,
    ]
    .into_iter()
    .chain([base, motor.hz])
    .filter(|f| *f > 0.0 && *f <= p.max_hz)
    .collect();
    freqs.sort_by(f64::total_cmp);
    freqs.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    let mut rows = Vec::new();
    for &f in &freqs {
        rows.push(
            im.frequency_row(&vf, f, limit, &cooling)
                .map_err(|e| e.to_string())?,
        );
    }
    let mut curves = Vec::new();
    for f in curve_frequencies(base, motor.hz, p.max_hz) {
        let s = Supply::new(f, vf.volts_for_frequency(f), Direction::Positive)
            .map_err(|e| e.to_string())?;
        curves.push((
            f,
            im.torque_speed_curve(&s, 160).map_err(|e| e.to_string())?,
        ));
    }
    Ok(View {
        tag_note: notes.to_vec(),
        motor: im,
        rated_current_a,
        rows,
        curves,
    })
}

/// The frequencies drawn as curves: a few below base, base, and the top of the range.
fn curve_frequencies(base: f64, rated_hz: f64, max_hz: f64) -> Vec<f64> {
    let mut f: Vec<f64> = [0.1, 0.5, 1.0]
        .into_iter()
        .map(|x| x * base.max(rated_hz))
        .chain([max_hz])
        .filter(|f| *f > 0.0 && *f <= max_hz)
        .collect();
    f.sort_by(f64::total_cmp);
    f.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    f
}

/// The inputs of [`compute`].
#[derive(Clone, Copy)]
pub(crate) struct Params {
    pub base_hz: f64,
    pub boost_v: f64,
    pub quadratic: bool,
    pub limit_percent: f64,
    pub max_hz: f64,
    pub cooling_percent: f64,
}

impl MotorFreq {
    fn params(&self) -> Params {
        Params {
            base_hz: self.base_hz,
            boost_v: self.boost_v,
            quadratic: self.quadratic,
            limit_percent: self.limit_percent,
            max_hz: self.max_hz,
            cooling_percent: self.cooling_percent,
        }
    }
}

impl super::NovoApp {
    /// Another project or lesson: every setting is back at its default and the
    /// window is closed. Settings left by the lesson before made the next one
    /// state numbers the table did not show (build 8 walk).
    pub(super) fn reset_motor_curves(&mut self) {
        self.wb.sim_windows.motor_freq = MotorFreq::default();
    }

    /// `sim.motor_curves`: opens or closes the window. It opens with the usual settings on
    /// the motor picked last: a boost or the squared law left from before made the table
    /// differ from what a lesson says it shows (B7-159).
    pub(super) fn toggle_motor_curves(&mut self) {
        let window = &mut self.wb.sim_windows.motor_freq;
        if window.open {
            window.open = false;
        } else {
            *window = MotorFreq {
                open: true,
                motor: window.motor,
                ..MotorFreq::default()
            };
        }
    }

    pub(super) fn motor_freq_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim_windows.motor_freq.open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let motors: Vec<SymbolId> = project
            .symbols()
            .filter(|s| novo_sim::is_motor(s))
            .map(|s| s.id)
            .collect();
        let name = |id: SymbolId| symbol_tag(project, id);
        let sim_flags = self.sim_flags_of(super::sim::flags::MOTOR_FREQ);
        let mut flag_click = None;
        let flags_ui = &mut self.wb.flags;
        let state = &mut self.wb.sim_windows.motor_freq;
        if state.motor.is_none_or(|m| !motors.contains(&m)) {
            state.motor = motors.first().copied();
        }
        let mut open = true;
        super::panel::dialog(ctx, "Motor at variable frequency", [620.0, 600.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Torque-speed curves of a motor of the drawing on a V/f drive, with the \
breakdown torque, the torque within a current limit and the field weakening region. The motor \
circuit is fitted to the nameplate, so it is an estimate, not a measurement.",
                );
                let Some(symbol) = state.motor else {
                    ui.weak("The project has no motor. Place one and give it a power (kW).");
                    return;
                };
                sim_section(ui, "motor_freq", SimSection::Setup, true, |ui| {
                    controls(ui, state, &motors, &name);
                });
                sim_section(ui, "motor_freq", SimSection::Run, true, |ui| {
                    let key = Key {
                        revision: project.revision(),
                        motor: symbol,
                        base: (state.base_hz * 10.0) as u32,
                        boost: (state.boost_v * 10.0) as u32,
                        quadratic: state.quadratic,
                        limit: (state.limit_percent * 10.0) as u32,
                        max_hz: (state.max_hz * 10.0) as u32,
                        cooling: (state.cooling_percent * 10.0) as u32,
                    };
                    let stale = state.cache.as_ref().is_none_or(|(k, _)| *k != key);
                    let out =
                        sim_run_bar(ui, "Run", None, Some(&mut state.auto), SimRunState::Idle);
                    if out.run || state.cache.is_none() || (stale && state.auto) {
                        let params = state.params();
                        let netlist = project.netlist();
                        let result = motor_of(project, &netlist, symbol).and_then(|(m, notes)| {
                            let texts: Vec<String> = notes.into_iter().map(|n| n.text).collect();
                            compute(&m, &texts, &params)
                        });
                        let drafts = match &result {
                            Err(why) => {
                                let device = project
                                    .symbol(symbol)
                                    .and_then(|s| s.device())
                                    .map(|d| d.raw().to_string());
                                vec![super::sim::flags::motor_freq_draft(
                                    &name(symbol),
                                    device,
                                    why,
                                )]
                            }
                            Ok(_) => Vec::new(),
                        };
                        super::sim::flags::set_flags(
                            flags_ui,
                            super::sim::flags::MOTOR_FREQ,
                            drafts,
                        );
                        ui.ctx().request_repaint();
                        state.cache = Some((key, result));
                    } else if stale {
                        ui.label(
                            egui::RichText::new("Out of date: press Run")
                                .small()
                                .color(crate::theme::ui_palette().text_secondary),
                        );
                    }
                });
                sim_section(ui, "motor_freq", SimSection::Result, true, |ui| {
                    if let Some(c) = super::sim::flags::strip(ui, &sim_flags) {
                        flag_click = Some(c);
                    }
                    if let Some(Ok(view)) = state.cache.as_ref().map(|(_, r)| r) {
                        show(ui, view, state.show_continuous, state.cooling_percent);
                    }
                });
                sim_section(ui, "motor_freq", SimSection::Display, true, |ui| {
                    switch(ui, &mut state.show_continuous, "Self-ventilated limit");
                });
            });
        if flag_click.is_some() {
            self.wb.flags.open = flag_click;
        }
        if !open {
            self.wb.sim_windows.motor_freq.open = false;
        }
    }
}

fn controls(
    ui: &mut egui::Ui,
    state: &mut MotorFreq,
    motors: &[SymbolId],
    name: &dyn Fn(SymbolId) -> String,
) {
    ui.horizontal(|ui| {
        ui.label("Motor");
        let mut owned: Vec<String> = motors.iter().map(|&m| name(m)).collect();
        // With no motor chosen the field says "none" (entry 0, not a choice) instead of the first motor.
        let none = state.motor.is_none() && !owned.is_empty();
        if none {
            owned.insert(0, "none".to_owned());
        }
        let labels: Vec<&str> = owned.iter().map(String::as_str).collect();
        let offset = usize::from(none);
        let mut at = if none {
            0
        } else {
            motors
                .iter()
                .position(|&m| Some(m) == state.motor)
                .unwrap_or(0)
        };
        if labels.is_empty() {
            ui.weak("none");
        } else if novo_theme::kit::dropdown(ui, "motor_freq_motor", &mut at, &labels)
            && at >= offset
        {
            state.motor = Some(motors[at - offset]);
        }
    });
    // One or two fields a row: a narrow dock clipped the unit words.
    ui.horizontal(|ui| {
        ui.label("Base frequency, Hz (0 = use the motor's)");
        ui.add(
            novo_theme::kit::NumberField::new(&mut state.base_hz)
                .range(0.0..=400.0)
                .unit("Hz"),
        );
    });
    ui.horizontal(|ui| {
        ui.add(
            novo_theme::kit::NumberField::new(&mut state.boost_v)
                .range(0.0..=60.0)
                .unit("V boost")
                .width(120.0),
        );
        ui.checkbox(&mut state.quadratic, "V/f squared (fan, pump)");
    });
    ui.horizontal(|ui| {
        ui.add(
            novo_theme::kit::NumberField::new(&mut state.limit_percent)
                .range(50.0..=400.0)
                .unit("% current limit")
                .width(160.0),
        );
        ui.add(
            novo_theme::kit::NumberField::new(&mut state.max_hz)
                .range(10.0..=400.0)
                .unit("Hz top"),
        );
    });
    if state.show_continuous {
        // In a row of its own: a number field takes all the height it is given.
        ui.horizontal(|ui| {
            ui.add(
                novo_theme::kit::NumberField::new(&mut state.cooling_percent)
                    .range(0.0..=100.0)
                    .unit("% cooling at standstill")
                    .width(220.0),
            );
        });
    }
}

fn symbol_tag(project: &Project, id: SymbolId) -> String {
    project
        .symbol(id)
        .and_then(|s| s.device())
        .and_then(|d| project.device(d))
        .map_or_else(|| format!("Motor {}", id.0), |d| d.tag.to_string())
}

fn show(ui: &mut egui::Ui, v: &View, continuous: bool, cooling_percent: f64) {
    let m = &v.motor;
    let t_n = m.rated_torque_nm();
    ui.add_space(6.0);
    ui.label(format!(
        "{} poles · {:.0} V · {:.0} Hz · rated {:.1} N·m at {:.0} rpm · rated current {:.1} A",
        m.poles(),
        m.rated_v_ll(),
        m.rated_hz(),
        t_n,
        m.rated_rpm(),
        v.rated_current_a
    ));
    // The table sits right under Setup, so a change and its numbers are
    // seen together in a short dock; the curves follow.
    ui.add_space(4.0);
    table(ui, v);
    ui.add_space(4.0);
    chart(ui, v, continuous, cooling_percent);
    for n in &v.tag_note {
        ui.weak(n);
    }
    model_labels::badge(ui, Model::MotorFrequency);
    model_labels::note(ui, Model::MotorFrequency);
    ui.add_space(2.0);
    ui.collapsing("What this model leaves out", |ui| {
        for line in novo_drive::induction::LEAVES_OUT {
            ui.weak(format!("\u{2022} {line}"));
        }
    });
}

/// Colour of the n-th curve.
fn curve_colour(i: usize) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    [p.info, p.success, p.accent, p.warning, p.error][i % 5]
}

fn chart(ui: &mut egui::Ui, v: &View, continuous: bool, cooling_percent: f64) {
    let height = (ui.available_height() - 150.0).clamp(150.0, 240.0);
    let size = egui::vec2(ui.available_width().max(320.0), height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    let pal = crate::theme::ui_palette();
    p.rect_filled(rect, 4.0, pal.panel);
    let plot = rect.shrink2(egui::vec2(46.0, 20.0));
    let n_max = v
        .curves
        .iter()
        .flat_map(|(_, c)| c.iter().map(|(n, _)| *n))
        .fold(1.0f64, f64::max);
    let (mut t_min, mut t_max) = (0.0f64, v.motor.rated_torque_nm());
    for (_, c) in &v.curves {
        for (_, t) in c {
            t_min = t_min.min(*t);
            t_max = t_max.max(*t);
        }
    }
    let t_max = t_max * 1.05;
    let t_min = t_min * 1.05;
    let at = |n: f64, t: f64| {
        egui::pos2(
            plot.left() + (n / n_max) as f32 * plot.width(),
            plot.bottom() - ((t - t_min) / (t_max - t_min)) as f32 * plot.height(),
        )
    };
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    for k in 0..=4 {
        let t = t_min + (t_max - t_min) * f64::from(k) / 4.0;
        let y = at(0.0, t).y;
        p.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            egui::Stroke::new(1.0, pal.border_subtle),
        );
        p.text(
            egui::pos2(plot.left() - 4.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{:.0}", if t.abs() < 0.5 { 0.0 } else { t }),
            font.clone(),
            pal.text_secondary,
        );
    }
    p.text(
        egui::pos2(plot.left(), rect.top() + 2.0),
        egui::Align2::LEFT_TOP,
        "N·m",
        font.clone(),
        pal.text_secondary,
    );
    p.text(
        egui::pos2(plot.right(), plot.bottom() + 4.0),
        egui::Align2::RIGHT_TOP,
        format!("{n_max:.0} rpm"),
        font.clone(),
        pal.text_secondary,
    );
    // Rated torque.
    let rated_y = at(0.0, v.motor.rated_torque_nm()).y;
    p.line_segment(
        [
            egui::pos2(plot.left(), rated_y),
            egui::pos2(plot.right(), rated_y),
        ],
        egui::Stroke::new(1.0, pal.text_tertiary),
    );
    p.text(
        egui::pos2(plot.right() - 4.0, rated_y - 2.0),
        egui::Align2::RIGHT_BOTTOM,
        "rated torque",
        font.clone(),
        pal.text_tertiary,
    );
    for (i, (f, curve)) in v.curves.iter().enumerate() {
        let points: Vec<_> = curve.iter().map(|(n, t)| at(*n, *t)).collect();
        let colour = curve_colour(i);
        p.add(egui::Shape::line(points, egui::Stroke::new(2.0, colour)));
        if let Some((n, t)) = curve.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)) {
            p.text(
                at(n, t) + egui::vec2(0.0, -3.0),
                egui::Align2::CENTER_BOTTOM,
                format!("{f:.0} Hz"),
                font.clone(),
                colour,
            );
        }
    }
    if continuous {
        // Continuous torque of a self-ventilated motor against speed.
        let cool = SelfVentilation {
            standstill_loss_fraction: (cooling_percent / 100.0).clamp(0.0, 1.0),
        };
        let pts: Vec<_> = (0..=40)
            .map(|k| {
                let n = n_max * f64::from(k) / 40.0;
                at(n, v.motor.continuous_torque_nm(n, &cool))
            })
            .collect();
        p.add(egui::Shape::line(
            pts,
            egui::Stroke::new(1.0, pal.text_secondary),
        ));
        p.text(
            at(0.0, v.motor.continuous_torque_nm(0.0, &cool)) + egui::vec2(4.0, 2.0),
            egui::Align2::LEFT_TOP,
            "continuous (self-ventilated)",
            font,
            pal.text_secondary,
        );
    }
    if let Some(pos) = response.hover_pos()
        && plot.contains(pos)
    {
        let n = f64::from((pos.x - plot.left()) / plot.width()) * n_max;
        let mut text = format!("{n:.0} rpm");
        for (f, curve) in &v.curves {
            if let Some((_, t)) = curve
                .iter()
                .min_by(|a, b| (a.0 - n).abs().total_cmp(&(b.0 - n).abs()))
            {
                text.push_str(&format!(" · {f:.0} Hz: {t:.1} N·m"));
            }
        }
        response.on_hover_text(text);
    }
}

fn table(ui: &mut egui::Ui, v: &View) {
    egui::Grid::new("motor_freq_rows")
        .striped(true)
        .num_columns(7)
        .show(ui, |ui| {
            for h in [
                "Hz",
                "Volts",
                "Rated torque at",
                "Breakdown N·m",
                "Within limit N·m",
                "Flux",
                "Region",
            ] {
                ui.strong(h);
            }
            ui.end_row();
            for r in &v.rows {
                ui.label(format!("{:.0}", r.frequency_hz));
                ui.label(format!("{:.0}", r.volts_ll));
                match (r.rated_torque_rpm, r.rated_torque_current_a) {
                    (Some(rpm), Some(a)) => ui.label(format!("{rpm:.0} rpm, {a:.1} A")),
                    _ => {
                        let (slot, tip) =
                            ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        novo_theme::widgets::flag_triangle(
                            ui.painter(),
                            slot.center(),
                            13.0,
                            false,
                            false,
                            novo_theme::Palette::of(ui),
                        );
                        tip.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Label,
                                true,
                                "Warning: rated torque not reachable",
                            )
                        });
                        tip.on_hover_text("Rated torque is not reachable at this frequency")
                    }
                };
                let reach = if r.breakdown_reachable {
                    ""
                } else {
                    " (at standstill)"
                };
                ui.label(format!("{:.0}{reach}", r.breakdown_nm));
                let by = match r.limited_by {
                    TorqueLimitedBy::Current => "current",
                    TorqueLimitedBy::Breakdown => "breakdown",
                };
                ui.label(format!("{:.0} ({by})", r.current_limited_nm));
                ui.label(format!("{:.2}", r.flux_pu));
                ui.label(match r.region {
                    Region::ConstantFlux => "constant flux",
                    Region::FieldWeakening => "field weakening",
                });
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_sim::analog::motor::Motor;

    /// The 7.5 kW 400 V motor of the motor start tests, star connected.
    fn motor() -> Motor {
        Motor {
            r1: 0.9,
            x1: 1.3,
            r2: 0.6,
            x2: 1.5,
            xm: 40.0,
            hz: 50.0,
            pole_pairs: 2,
            rated_ll: 400.0,
            connection: Connection::Star,
            rated_power_w: 7500.0,
            rated_rpm: 1450.0,
        }
    }

    fn params() -> Params {
        Params {
            base_hz: 0.0,
            boost_v: 0.0,
            quadratic: false,
            limit_percent: 150.0,
            max_hz: 100.0,
            cooling_percent: 40.0,
        }
    }

    #[test]
    fn the_model_agrees_with_the_motor_start_circuit_at_the_rated_point() {
        let sim = motor();
        let im = induction_of(&sim).unwrap();
        let s = Supply::new(50.0, 400.0, Direction::Positive).unwrap();
        // Same circuit, same voltage: same air-gap torque at any slip (star: winding voltage is
        // the phase voltage).
        for slip in [0.02, 0.0333, 0.1, 0.5, 1.0] {
            let a = im.at_slip(&s, slip).unwrap().air_gap_torque_nm;
            let b = sim.torque(400.0 / 3f64.sqrt(), slip);
            assert!(
                (a - b).abs() < 1e-9 * b.abs().max(1.0),
                "slip {slip}: {a} vs {b}"
            );
        }
    }

    #[test]
    fn a_delta_motor_is_the_same_motor_at_a_third_of_the_impedance() {
        let mut d = motor();
        d.connection = Connection::Delta;
        // Winding impedance triples in delta for the same line behaviour: use 3x values.
        d.r1 *= 3.0;
        d.x1 *= 3.0;
        d.r2 *= 3.0;
        d.x2 *= 3.0;
        d.xm *= 3.0;
        let a = induction_of(&motor()).unwrap();
        let b = induction_of(&d).unwrap();
        let s = Supply::new(30.0, 240.0, Direction::Positive).unwrap();
        let (pa, pb) = (a.at_slip(&s, 0.04).unwrap(), b.at_slip(&s, 0.04).unwrap());
        assert!((pa.torque_nm - pb.torque_nm).abs() < 1e-9 * pa.torque_nm);
        assert!((pa.stator_current_a - pb.stator_current_a).abs() < 1e-9 * pa.stator_current_a);
    }

    /// A row never shows a rated-torque point that needs more current than the
    /// drive limit allows (the 100 Hz row of the golden starter did).
    #[test]
    fn a_rated_torque_point_never_needs_more_current_than_the_limit() {
        for limit_percent in [100.0, 110.0, 150.0, 200.0] {
            let p = Params {
                limit_percent,
                ..params()
            };
            let v = compute(&motor(), &[], &p).unwrap();
            let limit = limit_percent / 100.0 * v.rated_current_a;
            for r in &v.rows {
                if let Some(a) = r.rated_torque_current_a {
                    assert!(
                        a <= limit + 1e-9,
                        "{} Hz at {limit_percent} %: {a} A over the {limit} A limit",
                        r.frequency_hz
                    );
                    assert!(r.rated_torque_rpm.is_some());
                }
            }
        }
        // A tight limit takes rated torque away from the field-weakening rows.
        let tight = Params {
            limit_percent: 100.0,
            ..params()
        };
        let v = compute(&motor(), &[], &tight).unwrap();
        let at100 = v.rows.iter().find(|r| r.frequency_hz == 100.0).unwrap();
        assert!(at100.rated_torque_rpm.is_none());
    }

    /// The committed golden starter (the project the 100 Hz scenario opens): its motor's table
    /// never offers a rated-torque point beyond the 150 % drive limit, and the 100 Hz row is
    /// the one that has none.
    #[test]
    fn the_golden_starter_table_respects_the_current_limit() {
        let golden = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../novo-tests/tests/golden/v0.1-motor-starter.novo"
        );
        let dir = std::env::temp_dir().join(format!("kc-golden-vf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("golden.novo");
        std::fs::copy(golden, &copy).unwrap();
        let opened = novo_storage::Session::open(&copy).unwrap();
        let project = &opened.project;
        let netlist = project.netlist();
        let symbol = project
            .symbols()
            .find(|s| novo_sim::is_motor(s))
            .expect("the starter has a motor")
            .id;
        let (m, notes) = motor_of(project, &netlist, symbol).unwrap();
        let texts: Vec<String> = notes.into_iter().map(|n| n.text).collect();
        let v = compute(&m, &texts, &params()).unwrap();
        let limit = 1.5 * v.rated_current_a;
        for r in &v.rows {
            if let Some(a) = r.rated_torque_current_a {
                assert!(
                    a <= limit + 1e-9,
                    "{} Hz: {a} A over {limit} A",
                    r.frequency_hz
                );
            }
        }
        let at100 = v.rows.iter().find(|r| r.frequency_hz == 100.0).unwrap();
        assert!(
            at100.rated_torque_rpm.is_none(),
            "100 Hz row keeps no rated point"
        );
        drop(opened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_table_covers_the_range_and_the_curves_are_drawn() {
        let v = compute(&motor(), &[], &params()).unwrap();
        assert!(v.rows.len() >= 8);
        assert!(
            v.rows
                .windows(2)
                .all(|w| w[0].frequency_hz < w[1].frequency_hz)
        );
        assert!(v.rows.iter().any(|r| r.region == Region::FieldWeakening));
        assert!(v.curves.len() >= 3);
        for (_, c) in &v.curves {
            assert!(c.len() >= 100 && c.iter().all(|(n, t)| n.is_finite() && t.is_finite()));
        }
        // Raising the boost raises the low-frequency torque within the current limit.
        let low = |p: &Params| {
            compute(&motor(), &[], p)
                .unwrap()
                .rows
                .iter()
                .find(|r| (r.frequency_hz - 5.0).abs() < 0.01)
                .unwrap()
                .breakdown_nm
        };
        let boosted = Params {
            boost_v: 20.0,
            ..params()
        };
        assert!(low(&boosted) > low(&params()));
    }
}

#[cfg(test)]
mod reset_tests {
    use super::MotorFreq;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    /// Every field by name: a new field does not compile until it is here.
    fn fields(m: &MotorFreq) -> String {
        let MotorFreq {
            open,
            motor,
            base_hz,
            boost_v,
            quadratic,
            limit_percent,
            max_hz,
            cooling_percent,
            show_continuous,
            auto,
            cache,
        } = m;
        format!(
            "{open} {motor:?} {base_hz} {boost_v} {quadratic} {limit_percent} {max_hz} \
             {cooling_percent} {show_continuous} {auto} {}",
            cache.is_some()
        )
    }

    fn changed() -> MotorFreq {
        MotorFreq {
            open: true,
            motor: Some(novo_core::SymbolId(7)),
            base_hz: 87.0,
            boost_v: 20.0,
            quadratic: true,
            limit_percent: 100.0,
            max_hz: 200.0,
            cooling_percent: 10.0,
            show_continuous: false,
            auto: false,
            cache: None,
        }
    }

    #[test]
    fn another_project_puts_every_motor_window_setting_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.wb.sim_windows.motor_freq = changed();
        d.app.backend.new_project("Other").unwrap();
        d.app.document_replaced();
        assert_eq!(
            fields(&d.app.wb.sim_windows.motor_freq),
            fields(&MotorFreq::default())
        );
    }

    #[test]
    fn opening_the_window_again_starts_from_the_usual_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.wb.sim_windows.motor_freq = MotorFreq {
            open: false,
            ..changed()
        };
        d.app.toggle_motor_curves();
        let want = MotorFreq {
            open: true,
            motor: changed().motor,
            ..MotorFreq::default()
        };
        assert_eq!(fields(&d.app.wb.sim_windows.motor_freq), fields(&want));
        d.app.toggle_motor_curves();
        assert!(!d.app.wb.sim_windows.motor_freq.open);
    }
}
