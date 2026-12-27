//! Electrical simulation in the app: the values the live view (Shift+L)
//! shows (volts on a wire, amps and kW per load) and the "Simulate motor
//! start" window (Ctrl+K, "Simulate"): speed and line current against time
//! for direct, star-delta, auto-transformer and soft starting.
//!
//! The numbers come from novo-sim's analog solver and motor model. They are
//! a model: loads are linear, conductors ideal, a motor's equivalent circuit
//! is fitted to its nameplate, and values the drawing lacks are typical ones
//! that the window lists.

use eframe::egui;
use novo_core::{Netlist, Project, SymbolId};
use novo_sim::PoleState;
use novo_sim::analog::Complex;
use novo_sim::analog::motor::{
    Changeover, Load, Motor, Stage, StartResult, Starter, Supply, start,
};
use novo_sim::network::{Analysis, Note, NoteKind, Reading, analyse, motor_of};
use novo_sim::transformer;
use novo_theme::kit::{
    PropertyRow, Provenance, SimQuality, SimRunState, SimSection, sim_run_bar, sim_section, switch,
};
use novo_theme::{tokens, widgets};

pub(in crate::app) mod chip;
pub(in crate::app) mod flags;
mod start_link;

/// The analysis for one project revision and pole state, solved again only
/// when either changed.
#[derive(Default)]
pub(super) struct SimState {
    cache: Option<(u64, PoleState, Analysis)>,
    pub(super) motor_open: bool,
    motor: Option<SymbolId>,
    /// The motor whose drawing properties were last taken into the inputs below.
    seeded: Option<SymbolId>,
    starter: StarterChoice,
    load: LoadChoice,
    /// Percent of rated torque the load takes.
    load_percent: f64,
    /// Load inertia as a multiple of the motor's own.
    load_inertia: f64,
    /// Supply short-circuit current in kA; 0 is a stiff supply.
    ik_ka: f64,
    run: Option<Run>,
    run_key: Option<RunKey>,
    /// Run section: how fine the time step is.
    quality: SimQuality,
    /// Run section: solve again whenever an input changes.
    auto: bool,
    /// Display section: the two curves.
    hide_speed: bool,
    hide_current: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum StarterChoice {
    #[default]
    Direct,
    StarDelta,
    AutoTransformer,
    SoftStart,
}

impl StarterChoice {
    const ALL: [StarterChoice; 4] = [
        StarterChoice::Direct,
        StarterChoice::StarDelta,
        StarterChoice::AutoTransformer,
        StarterChoice::SoftStart,
    ];

    fn label(self) -> &'static str {
        match self {
            StarterChoice::Direct => "Direct on line",
            StarterChoice::StarDelta => "Star-delta",
            StarterChoice::AutoTransformer => "Auto-transformer (65 %)",
            StarterChoice::SoftStart => "Soft starter (40 % to 100 % in 8 s)",
        }
    }

    fn starter(self) -> Starter {
        match self {
            StarterChoice::Direct => Starter::Direct,
            StarterChoice::StarDelta => Starter::StarDelta {
                changeover: Changeover::AtSpeed(0.85),
                open_s: 0.08,
            },
            StarterChoice::AutoTransformer => Starter::AutoTransformer {
                tap: 0.65,
                changeover: Changeover::AtSpeed(0.85),
            },
            StarterChoice::SoftStart => Starter::SoftStart {
                initial: 0.4,
                ramp_s: 8.0,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum LoadChoice {
    /// Conveyor, hoist, compressor.
    #[default]
    Constant,
    /// Fan or centrifugal pump.
    Fan,
}

impl LoadChoice {
    fn label(self) -> &'static str {
        match self {
            LoadChoice::Constant => "Constant torque (conveyor, compressor)",
            LoadChoice::Fan => "Fan or pump (torque grows with speed squared)",
        }
    }
}

struct Run {
    motor: Motor,
    notes: Vec<Note>,
    result: StartResult,
    /// What Calculations estimates for the same method, when it can.
    estimate: Option<start_link::Estimate>,
}

#[derive(PartialEq, Clone)]
struct RunKey {
    revision: u64,
    motor: SymbolId,
    starter: StarterChoice,
    load: LoadChoice,
    load_percent: u32,
    load_inertia: u32,
    ik: u32,
    quality: SimQuality,
}

/// The integration time step of a run at `quality`, seconds.
fn time_step(quality: SimQuality) -> f64 {
    match quality {
        SimQuality::Quick => 0.005,
        SimQuality::Balanced => 0.002,
        SimQuality::Thorough => 0.001,
    }
}

impl SimState {
    pub(super) fn new() -> Self {
        SimState {
            load_percent: 100.0,
            load_inertia: 1.0,
            auto: true,
            ..Default::default()
        }
    }

    /// Another project is open: nothing solved or picked for the old one stays.
    /// The analysis is keyed by revision, which two projects can share.
    pub(super) fn forget_project(&mut self) {
        self.cache = None;
        self.motor = None;
        self.seeded = None;
        self.run = None;
        self.run_key = None;
    }

    #[cfg(test)]
    pub(super) fn holds_analysis(&self) -> bool {
        self.cache.is_some()
    }

    /// The analysis under `poles`, solved only when something changed.
    pub(super) fn analysis(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        poles: &PoleState,
    ) -> &Analysis {
        let stale = self
            .cache
            .as_ref()
            .is_none_or(|(rev, p, _)| *rev != project.revision() || p != poles);
        if stale {
            let a = analyse(project, netlist, poles);
            self.cache = Some((project.revision(), poles.clone(), a));
        }
        &self.cache.as_ref().expect("solved above").2
    }
}

/// "230 V" or "24.0 V DC" or "0 V": what a net carries, for a tooltip.
pub(super) fn reading_text(r: Reading) -> String {
    if r.ac.abs() > 0.05 {
        format!("{:.0} V AC, {:.0}°", r.ac.abs(), r.ac.arg().to_degrees())
    } else if r.dc.abs() > 0.05 {
        format!("{:.1} V DC", r.dc)
    } else {
        "0 V".to_string()
    }
}

pub(super) fn power_text(watts: f64) -> String {
    if watts.abs() >= 1000.0 {
        format!("{:.2} kW", watts / 1000.0)
    } else {
        format!("{watts:.1} W")
    }
}

/// What a transformer gives under the present load: secondary voltage now
/// against no load, how loaded it is, and the dip while coils pull in.
fn transformer_rows(ui: &mut egui::Ui, analysis: &Analysis, name: &dyn Fn(SymbolId) -> String) {
    for t in &analysis.transformers {
        let estimate = if t.rating.basis.is_estimate() {
            " (estimate)"
        } else {
            ""
        };
        ui.horizontal(|ui| {
            ui.label(name(t.symbol));
            ui.weak(format!(
                "{:.1} V of {:.0} V · {:.0} % load{estimate}",
                t.loaded_v, t.no_load_v, t.load_pct
            ));
        });
        if t.current > 1e-6 && t.loaded_pct() < transformer::RUN_MIN_PCT {
            ui.label(format!("Secondary at {:.1} %", t.loaded_pct()));
        }
        let mut short = format!("Ik at secondary {:.1} kA", t.secondary_ik_ka);
        if let Some(g) = t.group {
            short = format!("{} · {}", g.label(), short);
            if let Some(k) = t.ik1_ka {
                short = format!("{short} · to earth {k:.1} kA");
            }
        }
        ui.weak(format!("{short}{estimate}"));
        if let Some(p) = t.inrush_pct {
            let text = format!("Pulling in coils: {p:.0} %{estimate}");
            if p < transformer::COIL_MIN_PCT {
                ui.label(text);
            } else {
                ui.weak(text);
            }
        }
    }
}

/// The "Electrical" block of the live card: each load's current and power,
/// what the supplies deliver, and how many numbers are assumptions.
/// Returns the motor whose "Start..." button was clicked.
pub(super) fn values_block(
    ui: &mut egui::Ui,
    project: &Project,
    analysis: &Analysis,
    name: &dyn Fn(SymbolId) -> String,
) -> Option<SymbolId> {
    let mut start = None;
    let loads: Vec<_> = analysis.loads.iter().filter(|l| l.current > 1e-6).collect();
    let motors: Vec<SymbolId> = analysis
        .loads
        .iter()
        .map(|l| l.symbol)
        .filter(|s| project.symbol(*s).is_some_and(novo_sim::is_motor))
        .collect();
    if loads.is_empty() && motors.is_empty() {
        return None;
    }
    ui.add_space(4.0);
    widgets::section_label(ui, "Electrical");
    for l in &loads {
        ui.horizontal(|ui| {
            ui.label(name(l.symbol));
            ui.weak(format!("{:.2} A · {}", l.current, power_text(l.power_w)));
        });
    }
    if loads.is_empty() {
        ui.weak("Close a contactor to see currents");
    }
    let total: f64 = analysis.supplies.iter().map(|s| s.current).sum();
    if total > 1e-6 {
        ui.weak(format!("Supply delivers {total:.1} A over all conductors"));
    }
    transformer_rows(ui, analysis, name);
    for m in motors {
        if ui
            .small_button(format!("Start {}…", name(m)))
            .on_hover_text("Simulate this motor starting: speed and current")
            .clicked()
        {
            start = Some(m);
        }
    }
    let assumed = analysis
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Assumed)
        .count();
    let missing: Vec<_> = analysis
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Missing)
        .collect();
    if assumed > 0 {
        ui.weak(format!("{assumed} value(s) assumed from typical data"))
            .on_hover_text(note_list(&analysis.notes, NoteKind::Assumed, name));
    }
    for n in missing {
        ui.colored_label(
            crate::theme::ui_palette().warning,
            format!("{}: {}", n.symbol.map(name).unwrap_or_default(), n.text),
        );
    }
    start
}

fn note_list(notes: &[Note], kind: NoteKind, name: &dyn Fn(SymbolId) -> String) -> String {
    notes
        .iter()
        .filter(|n| n.kind == kind)
        .map(|n| match n.symbol {
            Some(s) => format!("{}: {}", name(s), n.text),
            None => n.text.clone(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Rated torque basis for a load choice, N·m at synchronous speed.
fn load_for(choice: LoadChoice, motor: &Motor, percent: f64) -> Load {
    let tn = motor.rated_torque() * percent / 100.0;
    match choice {
        LoadChoice::Constant => Load::Constant(tn),
        LoadChoice::Fan => {
            let ratio = motor.rated_rpm / motor.sync_rpm();
            Load::Quadratic(tn / (ratio * ratio))
        }
    }
}

/// Typical rotor inertia of a four-pole motor, kg·m² (planning value).
fn motor_inertia(motor: &Motor) -> f64 {
    inertia_of_power(motor.rated_power_w)
}

/// The same for a rated power in watts.
fn inertia_of_power(power_w: f64) -> f64 {
    0.04 * (power_w / 7500.0).max(0.05).powf(1.46)
}

impl super::NovoApp {
    /// Opens the motor start window (Ctrl+K, "Simulate motor start").
    pub(super) fn open_motor_start(&mut self) {
        self.wb.sim.motor_open = true;
    }

    /// Opens it on `motor`.
    pub(super) fn open_motor_start_for(&mut self, motor: SymbolId) {
        self.wb.sim.motor_open = true;
        self.wb.sim.motor = Some(motor);
    }

    pub(super) fn motor_start_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim.motor_open {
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
        let sim_flags = self.sim_flags_of(flags::MOTOR_START);
        let mut flag_click = None;
        let flags_ui = &mut self.wb.flags;
        let state = &mut self.wb.sim;
        if state.motor.is_none_or(|m| !motors.contains(&m)) {
            state.motor = motors.first().copied();
        }
        // A motor opened for the first time starts from what its drawing states.
        if let Some(m) = state.motor
            && state.seeded != Some(m)
        {
            let seed = start_link::seed_of(project, m);
            if let Some(starter) = seed.starter {
                state.starter = starter;
            }
            if let Some(v) = seed.load_percent {
                state.load_percent = v.min(200.0);
            }
            if let Some(v) = seed.load_inertia {
                state.load_inertia = v;
            }
            if let Some(v) = seed.ik_ka {
                state.ik_ka = v;
            }
            state.seeded = Some(m);
        }
        let mut open = true;
        super::panel::dialog(ctx, "Simulate motor start", [560.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                let Some(motor_symbol) = state.motor else {
                    ui.weak("No motor");
                    super::window_help::note(
                        ui,
                        "The project has no motor. Place one and give it a power (kW).",
                    );
                    return;
                };
                sim_section(ui, "sim_motor_start", SimSection::Setup, true, |ui| {
                    // One name column, one control per row.
                    egui::Grid::new("sim_motor_setup")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Motor");
                            let owned: Vec<String> = motors.iter().map(|&m| name(m)).collect();
                            let labels: Vec<&str> = owned.iter().map(String::as_str).collect();
                            let mut at =
                                motors.iter().position(|&m| m == motor_symbol).unwrap_or(0);
                            if novo_theme::kit::dropdown(ui, "sim_motor", &mut at, &labels) {
                                state.motor = Some(motors[at]);
                            }
                            ui.end_row();
                            ui.label("Starter");
                            let starters: Vec<(StarterChoice, &str)> =
                                StarterChoice::ALL.iter().map(|s| (*s, s.label())).collect();
                            novo_theme::kit::dropdown_of(
                                ui,
                                "sim_starter",
                                &mut state.starter,
                                &starters,
                            );
                            ui.end_row();
                            ui.label("Load");
                            let loads: Vec<(LoadChoice, &str)> =
                                [LoadChoice::Constant, LoadChoice::Fan]
                                    .iter()
                                    .map(|l| (*l, l.label()))
                                    .collect();
                            novo_theme::kit::dropdown_of(ui, "sim_load", &mut state.load, &loads);
                            ui.end_row();
                            ui.label("Load torque");
                            ui.add(
                                novo_theme::kit::NumberField::new(&mut state.load_percent)
                                    .range(0.0..=200.0)
                                    .unit("% of rated torque")
                                    .width(232.0),
                            );
                            ui.end_row();
                            ui.label("Load inertia");
                            ui.add(
                                novo_theme::kit::NumberField::new(&mut state.load_inertia)
                                    .range(0.0..=50.0)
                                    .step(0.05)
                                    .unit("× motor inertia (load)")
                                    .width(232.0),
                            );
                            ui.end_row();
                            ui.label("Supply");
                            ui.add(
                                novo_theme::kit::NumberField::new(&mut state.ik_ka)
                                    .range(0.0..=100.0)
                                    .step(0.1)
                                    .unit("kA supply, 0 = stiff")
                                    .width(232.0),
                            );
                            ui.end_row();
                        });
                });
                sim_section(ui, "sim_motor_start", SimSection::Run, true, |ui| {
                    let key = RunKey {
                        revision: project.revision(),
                        motor: motor_symbol,
                        starter: state.starter,
                        load: state.load,
                        load_percent: (state.load_percent * 10.0) as u32,
                        load_inertia: (state.load_inertia * 100.0) as u32,
                        ik: (state.ik_ka * 100.0) as u32,
                        quality: state.quality,
                    };
                    let stale = state.run_key.as_ref() != Some(&key);
                    let out = sim_run_bar(
                        ui,
                        "Run",
                        Some(&mut state.quality),
                        Some(&mut state.auto),
                        SimRunState::Idle,
                    );
                    let key = RunKey {
                        quality: state.quality,
                        ..key
                    };
                    let stale = stale || state.run_key.as_ref() != Some(&key);
                    if out.run || state.run_key.is_none() || (stale && state.auto) {
                        let netlist = project.netlist();
                        let mut refused = None;
                        state.run = match motor_of(project, &netlist, motor_symbol) {
                            Ok((motor, notes)) => {
                                let v_ll = motor.rated_ll;
                                let supply = if state.ik_ka > 0.0 {
                                    let z = v_ll / 3f64.sqrt() / (state.ik_ka * 1000.0);
                                    let r = z / 101f64.sqrt();
                                    Supply {
                                        v_ll,
                                        source: Complex::new(r, 10.0 * r),
                                    }
                                } else {
                                    Supply::stiff(v_ll)
                                };
                                let j = motor_inertia(&motor) * (1.0 + state.load_inertia);
                                let result = start(
                                    &motor,
                                    supply,
                                    state.starter.starter(),
                                    load_for(state.load, &motor, state.load_percent),
                                    j,
                                    40.0,
                                    time_step(state.quality),
                                );
                                Some(Run {
                                    motor,
                                    notes,
                                    result,
                                    estimate: start_link::estimate_of(
                                        project,
                                        motor_symbol,
                                        state.starter,
                                    ),
                                })
                            }
                            Err(why) => {
                                refused = Some(why.to_string());
                                None
                            }
                        };
                        let tag = name(motor_symbol);
                        let device = project
                            .symbol(motor_symbol)
                            .and_then(|s| s.device())
                            .map(|d| d.raw().to_string());
                        let drafts = match &state.run {
                            Some(run) => flags::motor_start_draft(
                                &tag,
                                device,
                                run.result.stalled,
                                (run.result.start_time.is_none() && !run.result.stalled)
                                    .then_some(40.0),
                            )
                            .into_iter()
                            .collect(),
                            None => vec![flags::motor_unmodelled_draft(
                                &tag,
                                device,
                                refused.as_deref(),
                            )],
                        };
                        flags::set_flags(flags_ui, flags::MOTOR_START, drafts);
                        ui.ctx().request_repaint();
                        state.run_key = Some(key);
                    } else if stale {
                        ui.label(
                            egui::RichText::new("Out of date: press Run")
                                .small()
                                .color(crate::theme::ui_palette().text_secondary),
                        );
                    }
                });
                sim_section(ui, "sim_motor_start", SimSection::Result, true, |ui| {
                    if let Some(c) = flags::strip(ui, &sim_flags) {
                        flag_click = Some(c);
                    }
                    if let Some(run) = &state.run {
                        show_result(ui, run);
                    }
                });
                sim_section(ui, "sim_motor_start", SimSection::Display, true, |ui| {
                    let mut speed = !state.hide_speed;
                    let mut current = !state.hide_current;
                    switch(ui, &mut speed, "Speed curve");
                    switch(ui, &mut current, "Line current curve");
                    state.hide_speed = !speed;
                    state.hide_current = !current;
                });
                if let Some(run) = &state.run {
                    chart(
                        ui,
                        &run.result,
                        &run.motor,
                        !state.hide_speed,
                        !state.hide_current,
                    );
                }
            });
        if flag_click.is_some() {
            self.wb.flags.open = flag_click;
        }
        if !open {
            self.wb.sim.motor_open = false;
        }
    }
}

fn symbol_tag(project: &Project, id: SymbolId) -> String {
    project
        .symbol(id)
        .and_then(|s| s.device())
        .and_then(|d| project.device(d))
        .map_or_else(|| format!("Motor {}", id.0), |d| d.tag.to_string())
}

/// The Calculations estimate beside the simulation, with a triangle where they part.
fn estimate_beside(ui: &mut egui::Ui, e: &start_link::Estimate, r: &StartResult) {
    let sim_up = if r.stalled {
        String::from("stalls")
    } else {
        r.start_time
            .map_or_else(|| String::from("not within 40 s"), |t| format!("{t:.1} s"))
    };
    let est_up = if e.stalls {
        String::from("stalls")
    } else {
        e.start_time_s
            .map_or_else(|| String::from("-"), |t| format!("{t:.1} s"))
    };
    egui::Grid::new("sim_vs_calc")
        .num_columns(3)
        .show(ui, |ui| {
            ui.weak("");
            ui.weak("Calculations");
            ui.weak("Simulation");
            ui.end_row();
            ui.label("Up to speed");
            ui.label(est_up);
            ui.label(sim_up);
            ui.end_row();
            ui.label("Peak line current");
            ui.label(format!("{:.0} A", e.peak_a));
            ui.label(format!("{:.0} A", r.peak_line_current));
            ui.end_row();
        });
    if start_link::disagree(e, r.start_time, r.stalled, r.peak_line_current) {
        ui.horizontal(|ui| {
            let tri = crate::app::flags::inline::triangle(
                ui,
                novo_flags::Severity::Yellow,
                false,
                "The estimate and the simulation part by more than a third",
            );
            crate::app::flags::inline::detail_popup(&tri, &[]);
            ui.label("Estimate and simulation differ");
        });
    }
}

/// The key numbers of a run, one PropertyRow each (at most six), then the
/// notes of the analysis.
fn show_result(ui: &mut egui::Ui, run: &Run) {
    let r = &run.result;
    let m = &run.motor;
    let rated = m.rated_current();
    let (bd, _) = m.breakdown();
    let from = "motor model fitted to the nameplate";
    let row = |ui: &mut egui::Ui, label: &str, value: String| {
        PropertyRow::new(label)
            .label_width(150.0)
            .pill(Provenance::Estimate, from)
            .show(ui, |ui| ui.label(value));
    };
    let up = if r.stalled {
        String::from("stalls")
    } else {
        r.start_time.map_or_else(
            || String::from("not within 40 s"),
            |t| format!("{t:.1} s, {:.0} rpm", r.final_rpm),
        )
    };
    row(ui, "Up to speed", up);
    row(
        ui,
        "Peak line current",
        format!(
            "{:.0} A ({:.1} × rated {:.1} A)",
            r.peak_line_current,
            r.peak_line_current / rated,
            rated
        ),
    );
    row(ui, "Let-through I²t", format!("{:.0} kA²s", r.i2t / 1e6));
    row(
        ui,
        "Locked rotor torque",
        format!("{:.1} × rated", m.locked_rotor_torque() / m.rated_torque()),
    );
    row(
        ui,
        "Breakdown torque",
        format!("{:.1} × rated", bd / m.rated_torque()),
    );
    if let Some(e) = &run.estimate {
        estimate_beside(ui, e, r);
    }
    super::window_help::note(ui, "Estimated from the motor's nameplate data.");
    for n in &run.notes {
        super::window_help::note(ui, &n.text);
    }
    super::model_labels::badge(ui, super::model_labels::Model::MotorStart);
    super::model_labels::note(ui, super::model_labels::Model::MotorStart);
}

/// Speed (green) and line current (accent) against time.
fn chart(ui: &mut egui::Ui, r: &StartResult, m: &Motor, show_speed: bool, show_current: bool) {
    // As tall as the dialog allows (less the notes under it), so the time
    // axis is not cut off on a small screen.
    let height = (ui.available_height() - 70.0).clamp(130.0, 220.0);
    let size = egui::vec2(ui.available_width().max(300.0), height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, crate::theme::ui_palette().panel);
    let plot = rect.shrink2(egui::vec2(46.0, 18.0));
    let t_end = r
        .start_time
        .map_or(r.samples.last().map_or(1.0, |s| s.t), |t| {
            (t * 1.4).max(1.0)
        })
        .min(r.samples.last().map_or(1.0, |s| s.t));
    let i_max = r.peak_line_current.max(1.0) * 1.1;
    let n_max = m.sync_rpm();
    let at = |t: f64, frac: f64| {
        egui::pos2(
            plot.left() + (t / t_end) as f32 * plot.width(),
            plot.bottom() - frac as f32 * plot.height(),
        )
    };
    for k in 0..=4 {
        let f = f64::from(k) / 4.0;
        let y = at(0.0, f).y;
        p.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            egui::Stroke::new(1.0, crate::theme::ui_palette().border_subtle),
        );
        p.text(
            egui::pos2(plot.left() - 4.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{:.0}", f * n_max),
            egui::FontId::proportional(tokens::FONT_SMALL),
            crate::theme::ui_palette().success,
        );
        p.text(
            egui::pos2(plot.right() + 4.0, y),
            egui::Align2::LEFT_CENTER,
            format!("{:.0}", f * i_max),
            egui::FontId::proportional(tokens::FONT_SMALL),
            crate::theme::ui_palette().accent,
        );
    }
    p.text(
        egui::pos2(plot.left(), rect.top() + 2.0),
        egui::Align2::LEFT_TOP,
        "rpm",
        egui::FontId::proportional(tokens::FONT_SMALL),
        crate::theme::ui_palette().success,
    );
    p.text(
        egui::pos2(plot.right(), rect.top() + 2.0),
        egui::Align2::RIGHT_TOP,
        "A",
        egui::FontId::proportional(tokens::FONT_SMALL),
        crate::theme::ui_palette().accent,
    );
    p.text(
        egui::pos2(plot.right(), plot.bottom() + 4.0),
        egui::Align2::RIGHT_TOP,
        format!("{t_end:.1} s"),
        egui::FontId::proportional(tokens::FONT_SMALL),
        crate::theme::ui_palette().text_secondary,
    );
    let stride = (r.samples.len() / 600).max(1);
    let shown = r
        .samples
        .iter()
        .step_by(stride)
        .take_while(|s| s.t <= t_end);
    let speed: Vec<_> = shown.clone().map(|s| at(s.t, s.rpm / n_max)).collect();
    let current: Vec<_> = shown
        .clone()
        .map(|s| at(s.t, s.line_current / i_max))
        .collect();
    if show_speed {
        p.add(egui::Shape::line(
            speed,
            egui::Stroke::new(2.0, crate::theme::ui_palette().success),
        ));
    }
    if show_current {
        p.add(egui::Shape::line(
            current,
            egui::Stroke::new(2.0, crate::theme::ui_palette().accent),
        ));
    }
    // Where a two-stage starter changes over.
    if let Some(s) = r.samples.iter().find(|s| s.stage != Stage::First) {
        let x = at(s.t, 0.0).x;
        p.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
            egui::Stroke::new(1.0, crate::theme::ui_palette().text_secondary),
        );
        p.text(
            egui::pos2(x + 3.0, plot.top()),
            egui::Align2::LEFT_TOP,
            "changeover",
            egui::FontId::proportional(tokens::FONT_SMALL),
            crate::theme::ui_palette().text_secondary,
        );
    }
    if let Some(pos) = response.hover_pos()
        && plot.contains(pos)
    {
        let t = f64::from((pos.x - plot.left()) / plot.width()) * t_end;
        if let Some(s) = r.samples.iter().find(|s| s.t >= t) {
            response.on_hover_text(format!(
                "{:.2} s · {:.0} rpm · {:.0} A · motor {:.0} N·m, load {:.0} N·m",
                s.t, s.rpm, s.line_current, s.motor_torque, s.load_torque
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod alu309_claims_tests;
    mod chip;
    mod flags;
    mod start_link;
    use novo_sim::analog::motor::{Connection, Nameplate};

    fn motor() -> Motor {
        Motor::from_nameplate(Nameplate {
            power_w: 7_500.0,
            v_ll: 400.0,
            hz: 50.0,
            rpm: 1_450.0,
            current: 14.6,
            power_factor: 0.83,
            efficiency: 0.893,
            lr_current_ratio: 7.0,
            connection: Connection::Delta,
        })
        .unwrap()
    }

    #[test]
    fn readings_and_power_read_in_plain_units() {
        let ac = Reading {
            dc: 0.0,
            ac: Complex::polar(230.9, -2.0943951),
        };
        assert_eq!(reading_text(ac), "231 V AC, -120°");
        let dc = Reading {
            dc: 24.0,
            ac: Complex::ZERO,
        };
        assert_eq!(reading_text(dc), "24.0 V DC");
        assert_eq!(reading_text(Reading::default()), "0 V");
        assert_eq!(power_text(8_395.0), "8.39 kW");
        assert_eq!(power_text(2.4), "2.4 W");
    }

    #[test]
    fn a_fan_load_takes_rated_torque_at_rated_speed() {
        let m = motor();
        let ws = m.omega_sync();
        let wr = m.rated_rpm * 2.0 * std::f64::consts::PI / 60.0;
        let t = load_for(LoadChoice::Fan, &m, 100.0).torque(wr, ws);
        assert!((t - m.rated_torque()).abs() < 1e-6);
        let t = load_for(LoadChoice::Constant, &m, 50.0).torque(0.0, ws);
        assert!((t - 0.5 * m.rated_torque()).abs() < 1e-9);
    }

    #[test]
    fn typical_inertia_grows_with_power() {
        let m = motor();
        assert!((motor_inertia(&m) - 0.04).abs() < 1e-9);
        let mut big = m;
        big.rated_power_w = 90_000.0;
        assert!(motor_inertia(&big) > 1.0);
    }
}
