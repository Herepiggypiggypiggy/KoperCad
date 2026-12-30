//! What the process windows share (Pump pit, Air unit, Filter plant): a process that the motors of the live view
//! drive and whose level or temperature works the switches of the drawing.

use std::collections::{BTreeMap, VecDeque};

use eframe::egui;
use novo_core::{Device, Project, SymbolId, Value};
use novo_examples::pumping::pit::{PUMP_KEY, PumpRun, Trouble};
use novo_sim::recorder::Recorder;
use novo_sim::{Direction, MotorRun, PoleState};

use super::live::LiveView;
use super::process_window::Scope;
use super::workbench::SimWindows;

/// The page a kit plant carries its reset and Start buttons on.
const START_PAGE: &str = "Emergency stop, reset and start";

/// Whether the plant still waits for its reset and Start: it has the page and the run latch
/// `-K65` of that page is not in.
pub(super) fn waits_for_start(live: &LiveView, project: &Project) -> bool {
    live.on
        && project.pages().any(|p| p.title == START_PAGE)
        && !live
            .energized_tags(project)
            .iter()
            .any(|t| t.ends_with("-K65"))
}

/// The line a process window shows while nothing can run for want of a Start.
pub(super) fn start_note(ui: &mut egui::Ui) {
    let warn = ui.visuals().warn_fg_color;
    ui.colored_label(
        warn,
        format!(
            "Control supply off: press Reset (S60), then Start (S61), on the page {START_PAGE}."
        ),
    );
}

/// How much faster than the clock a process and the circuit can run.
const FACTORS: [f64; 3] = [1.0, 10.0, 60.0];
/// Longest step between two solutions of the circuit, s: a sped up timer is late by no more.
const SOLVE_STEP_S: f64 = 1.0;
/// The same while a PLC program scans: longer scans it would cut short.
const SCAN_STEP_S: f64 = 0.1;

/// The time factor of the process windows: one for all of them, because the circuit they share
/// runs on it too.
#[derive(Default)]
pub(super) struct ProcessClock {
    /// Index into [`FACTORS`].
    factor: usize,
    /// Time the circuit went on in this frame, s, while a process runs: the protective devices
    /// keep up with it.
    frame_s: Option<f64>,
}

impl ProcessClock {
    /// The time of this frame for what else follows the circuit; `None` when no process runs.
    pub fn take_frame(&mut self) -> Option<f64> {
        self.frame_s.take()
    }

    fn count(&mut self, seconds: f64) {
        *self.frame_s.get_or_insert(0.0) += seconds;
    }
}

#[cfg(test)]
impl ProcessClock {
    pub fn set_factor_for_test(&mut self, factor: f64) {
        self.factor = FACTORS.iter().position(|f| *f == factor).expect("offered");
    }
}

/// Lets the open processes run for one frame, each step on the last solution, and returns the time
/// the frame's own solution has to cover. `machine_runs`: a hoist or drive run steps the circuit
/// itself, so the processes keep its clock.
pub(super) fn advance(
    windows: &mut SimWindows,
    live: &mut LiveView,
    project: &Project,
    dt: f64,
    machine_runs: bool,
) -> f64 {
    let idle = if machine_runs { 0.0 } else { dt };
    if !(live.on && any_runs(windows)) {
        return idle;
    }
    let factor = if machine_runs {
        1.0
    } else {
        FACTORS[windows.process.factor.min(FACTORS.len() - 1)]
    };
    let longest = if live.plc.is_running() {
        SCAN_STEP_S
    } else {
        SOLVE_STEP_S
    };
    // A frame that took long (a dialog, a slow disk) does not make the process jump.
    let time = dt.clamp(0.0, 0.1) * factor;
    windows.process.count(time);
    let steps = (time / longest).ceil().max(1.0) as usize;
    let step = time / steps as f64;
    for i in 0..steps {
        if i > 0 && !machine_runs {
            live.solved(project, step);
        }
        step_all(windows, live, project, step);
        if live.recorder.open {
            record_all(windows, &mut live.recorder.rec);
        }
    }
    if machine_runs { 0.0 } else { step }
}

fn record_all(windows: &SimWindows, recorder: &mut Recorder) {
    windows.pump_pit.record(recorder);
    windows.booster_set.record(recorder);
    windows.cooling_loop.record(recorder);
    windows.dosing_tank.record(recorder);
    windows.air_unit.record(recorder);
    windows.filter_plant.record(recorder);
}

fn any_runs(windows: &SimWindows) -> bool {
    windows.pump_pit.runs()
        || windows.booster_set.runs()
        || windows.cooling_loop.runs()
        || windows.dosing_tank.runs()
        || windows.air_unit.runs()
        || windows.filter_plant.runs()
}

fn step_all(windows: &mut SimWindows, live: &mut LiveView, project: &Project, dt: f64) {
    windows.pump_pit.advance(live, project, dt);
    windows.booster_set.advance(live, project, dt);
    windows.cooling_loop.advance(live, project, dt);
    windows.dosing_tank.advance(live, project, dt);
    windows.air_unit.advance(live, project, dt);
    windows.filter_plant.advance(live, project, dt);
}

/// Lets the open processes and the circuit run `seconds` of process time at once, as waiting beside
/// the window does (a lesson's `live_process`), or until the coil of the device `until` pulls in or
/// drops out. False when none runs.
pub(super) fn run_for(
    windows: &mut SimWindows,
    live: &mut LiveView,
    project: &Project,
    seconds: f64,
    until: Option<&str>,
) -> bool {
    if !(live.on && any_runs(windows)) {
        return false;
    }
    let pulled = |live: &LiveView| {
        until.map(|coil| {
            live.energized_tags(project)
                .iter()
                .any(|tag| tag.ends_with(coil))
        })
    };
    let before = pulled(live);
    for _ in 0..(seconds / SOLVE_STEP_S).ceil() as usize {
        step_all(windows, live, project, SOLVE_STEP_S);
        live.solved(project, SOLVE_STEP_S);
        windows.process.count(SOLVE_STEP_S);
        if until.is_some() && pulled(live) != before {
            break;
        }
    }
    true
}

/// Minutes of process time a trend shows.
pub(super) const TREND_MIN: f64 = 30.0;
/// A trend keeps a point per this many seconds of process time.
const TREND_STEP_S: f64 = 5.0;

/// A text property, trimmed.
pub(super) fn text<'a>(properties: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    match properties.get(key) {
        Some(Value::Text(t)) => Some(t.trim()),
        _ => None,
    }
}

/// The short form of a tag (`-M11`), as the drawing prints it.
pub(super) fn short(tag: &str) -> &str {
    tag.rfind('-').map_or(tag, |i| &tag[i..])
}

/// The contacts of a device that the process works.
pub(super) struct Sensor {
    pub tag: String,
    /// Symbol, group and whether the contact is closed at rest.
    contacts: Vec<(SymbolId, usize, bool)>,
}

impl Sensor {
    pub fn of(project: &Project, device: &Device, rest: &PoleState) -> Sensor {
        Sensor {
            tag: device.tag.to_string(),
            contacts: project
                .symbols_of_device(device.id)
                .iter()
                .flat_map(|s| (0..s.pass_through.len()).map(|g| (s.id, g, rest.is_closed(s.id, g))))
                .collect(),
        }
    }

    /// Puts its contacts in the position for "what it watches is the case".
    pub fn hold(&self, live: &mut LiveView, held: bool) {
        for (symbol, group, rest) in &self.contacts {
            live.poles.set(*symbol, *group, *rest != held);
        }
    }
}

/// The switches of a plant that its process works, in the order of what they watch.
pub(super) fn sensors<W: Ord>(
    scope: &Scope,
    key: &str,
    parse: fn(&str) -> Option<W>,
) -> Vec<(W, Sensor)> {
    let project = scope.project;
    let rest = novo_sim::rest_state(project);
    let mut out: Vec<(W, Sensor)> = scope
        .devices()
        .filter_map(|d| {
            let watch = text(&d.properties, key).and_then(parse)?;
            Some((watch, Sensor::of(project, d, &rest)))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// A motor, actuator or other load of the drawing that moves the process.
pub(super) struct Part<D> {
    pub drive: D,
    symbol: SymbolId,
    pub tag: String,
    pub run: Option<MotorRun>,
}

/// The loads of a plant that move a process, in the order of what they drive.
pub(super) fn parts<D: Ord>(
    scope: &Scope,
    key: &str,
    parse: fn(&str) -> Option<D>,
    is_motor: fn(&D) -> bool,
) -> Vec<Part<D>> {
    let project = scope.project;
    let mut out: Vec<Part<D>> = scope
        .devices()
        .filter_map(|d| {
            let drive = text(&d.properties, key).and_then(parse)?;
            let motor = is_motor(&drive);
            let symbol = project
                .symbols_of_device(d.id)
                .into_iter()
                .find(|s| novo_sim::is_motor(s) == motor && s.pins.len() >= 2)?;
            Some(Part {
                drive,
                symbol: symbol.id,
                tag: d.tag.to_string(),
                run: None,
            })
        })
        .collect();
    out.sort_by(|a, b| a.drive.cmp(&b.drive));
    out
}

impl<D> Part<D> {
    /// Whether it has voltage in the last solution.
    pub fn is_fed(&self, live: &LiveView, project: &Project) -> bool {
        // The common and the command of an actuator are its outer pins.
        let outer = project
            .symbol(self.symbol)
            .map_or(1, |s| s.pins.len().saturating_sub(1)) as u16;
        live.is_fed(self.symbol, 0, outer)
    }

    /// Takes over how the motor runs, and gives its share of full speed.
    pub fn motor(&mut self, motors: &BTreeMap<SymbolId, MotorRun>) -> f64 {
        self.run = motors.get(&self.symbol).copied();
        speed(self.run)
    }
}

/// A pump of the drawing: its motor and how that runs.
pub(super) struct Pump {
    motor: SymbolId,
    pub tag: String,
    /// Rated power of the drawn motor, when the drawing or its part says it.
    pub rated_kw: Option<f64>,
    pub run: Option<MotorRun>,
}

impl Pump {
    /// Whether its motor has voltage, also when it does not turn.
    pub fn is_fed(&self) -> bool {
        matches!(self.run, Some(MotorRun::Running { .. }))
    }

    /// Takes over how the motor runs, and gives its share of full speed.
    pub fn speed(&mut self, motors: &BTreeMap<SymbolId, MotorRun>) -> f64 {
        self.run = motors.get(&self.motor).copied();
        speed(self.run)
    }
}

/// The pumps of a plant whose motors carry `process.pump` with this place, by tag.
pub(super) fn pumps(scope: &Scope, place: &str) -> Vec<Pump> {
    let mut out: Vec<Pump> = scope
        .devices()
        .filter(|d| text(&d.properties, PUMP_KEY) == Some(place))
        .filter_map(|d| {
            let symbols = scope.project.symbols_of_device(d.id);
            let motor = symbols.iter().find(|s| novo_sim::is_motor(s))?;
            Some(Pump {
                motor: motor.id,
                tag: d.tag.to_string(),
                rated_kw: novo_sim::network::motor_power_kw(scope.project, motor),
                run: None,
            })
        })
        .collect();
    out.sort_by(|a, b| a.tag.cmp(&b.tag));
    out
}

/// Starts of a pump in the hour before `now_s`.
pub(super) fn starts_within(run: &PumpRun, now_s: f64) -> usize {
    run.starts.iter().filter(|t| **t > now_s - 3600.0).count()
}

/// The pumps of a plant with what each one does. `dry`: they have no water.
pub(super) fn pump_table(
    ui: &mut egui::Ui,
    id: &str,
    pumps: &[Pump],
    runs: &[PumpRun],
    head_m: f64,
    now_s: f64,
    dry: bool,
) {
    let pal = crate::theme::ui_palette();
    egui::Grid::new(id)
        .striped(true)
        .num_columns(6)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for head in ["Pump", "", "m³/h", "Head m", "Starts/h", "kWh"] {
                ui.weak(head);
            }
            ui.end_row();
            for (pump, run) in pumps.iter().zip(runs) {
                ui.label(short(&pump.tag)).on_hover_text(&pump.tag);
                match motor_word(pump.run) {
                    ("runs", _) if run.trouble == Trouble::Jammed => {
                        ui.colored_label(pal.error, "does not turn")
                    }
                    (_, false) if run.flow_m3h < 0.0 => ui
                        .colored_label(pal.error, "water runs back")
                        .on_hover_text("Its check valve does not hold the water"),
                    ("runs", _) if dry => ui.colored_label(pal.error, "runs dry"),
                    ("runs", _) => ui.colored_label(pal.success, "runs"),
                    (word, true) => ui.colored_label(pal.error, word),
                    (word, false) => ui.weak(word),
                };
                ui.label(format!("{:.1}", run.flow_m3h));
                ui.label(if run.flow_m3h != 0.0 {
                    format!("{head_m:.1}")
                } else {
                    "0.0".into()
                });
                ui.label(starts_within(run, now_s).to_string())
                    .on_hover_text(format!(
                        "{} starts and {:.2} running hours since the water started",
                        run.starts.len(),
                        run.hours
                    ));
                ui.label(format!("{:.2}", run.shaft_kwh))
                    .on_hover_text("Energy at the pump shaft, without the losses of the motor");
                ui.end_row();
            }
        });
}

/// Share of full speed of a motor's machine. A fan or centrifugal pump that turns backwards moves
/// next to nothing: taken as nothing.
pub(super) fn speed(run: Option<MotorRun>) -> f64 {
    match run {
        Some(MotorRun::Running {
            direction: Direction::Forward,
            ..
        }) => 1.0,
        _ => 0.0,
    }
}

/// The state of a motor in a word, and whether it is worth a warning.
pub(super) fn motor_word(run: Option<MotorRun>) -> (&'static str, bool) {
    match run {
        Some(MotorRun::Running {
            direction: Direction::Reverse,
            ..
        }) => ("runs backwards", true),
        Some(MotorRun::Running { .. }) => ("runs", false),
        Some(MotorRun::PhaseLoss) => ("lost a phase", true),
        Some(MotorRun::Fault) => ("fault", true),
        Some(MotorRun::Stopped) | None => ("off", false),
    }
}

/// A value over process time.
#[derive(Default)]
pub(super) struct Trend(VecDeque<(f64, f64)>);

impl Trend {
    pub fn push(&mut self, time_s: f64, value: f64) {
        if self
            .0
            .back()
            .is_none_or(|(t, _)| time_s - t >= TREND_STEP_S)
        {
            self.0.push_back((time_s, value));
            while self
                .0
                .front()
                .is_some_and(|(t, _)| *t < time_s - TREND_MIN * 60.0)
            {
                self.0.pop_front();
            }
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    #[cfg(test)]
    pub fn values(&self) -> impl Iterator<Item = f64> + '_ {
        self.0.iter().map(|(_, v)| *v)
    }

    /// The line up to `now` in `plot`, with `y` placing a value.
    pub fn line(&self, now: (f64, f64), plot: egui::Rect, y: impl Fn(f64) -> f32) -> egui::Shape {
        let to = now.0.max(TREND_MIN * 60.0);
        let from = to - TREND_MIN * 60.0;
        let points = self
            .0
            .iter()
            .copied()
            .chain([now])
            .filter(|(t, _)| *t >= from)
            .map(|(t, v)| {
                let x = plot.left() + ((t - from) / (to - from)) as f32 * plot.width();
                egui::pos2(x, y(v))
            })
            .collect();
        egui::Shape::line(
            points,
            egui::Stroke::new(2.0, crate::theme::ui_palette().info),
        )
    }
}

/// The row that picks how fast the process runs; one response per factor.
pub(super) fn factor_row(
    ui: &mut egui::Ui,
    what: &str,
    clock: &mut ProcessClock,
) -> Vec<(String, egui::Response)> {
    ui.horizontal_wrapped(|ui| {
        ui.label("Time");
        FACTORS
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let label = format!("{f:.0}×");
                let choice = ui
                    .selectable_label(clock.factor == i, &label)
                    .on_hover_text(format!(
                        "Speeds up the {what} and the relays, timers, programs and motor \
protection of the drawing."
                    ));
                if choice.clicked() {
                    clock.factor = i;
                }
                (label, choice)
            })
            .collect()
    })
    .inner
}

/// The window of a process: it opens beside the live view's card, so the drawing it runs stays in
/// view next to it, on the layer above the live marks (like the drive run).
pub(super) fn window<'a>(
    ctx: &egui::Context,
    title: &str,
    size: [f32; 2],
    open: &'a mut bool,
) -> super::panel::Dialog<'a> {
    let width = super::panel::dialog_default_size(ctx, size).map_or(size[0], |s| s.x);
    let right = super::panel_dock::right_strip_left(ctx).unwrap_or(ctx.content_rect().max.x);
    super::panel::dialog(ctx, title, size)
        .default_pos([(right - width - 8.0).max(0.0), 60.0])
        .order(egui::Order::Foreground)
        .open(super::panel::esc(ctx, open))
}
