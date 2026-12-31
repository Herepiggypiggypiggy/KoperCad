//! Drive run (`sim.drive_run`, Simulate > Drive run): the live circuit drives the frequency
//! drive and the induction motor of a travel axis through the fixed-step loop of `novo-machine`
//! (lane L5a part 3, design `docs/design/electromechanical-loop.md`).
//!
//! A motor whose property sheet has a moving mass ("Travel drive", `trav_*` properties) is a
//! travel axis. With Live switched on, press the radio buttons of the drawing: the relays pull
//! in, the drive reads its inputs (forward, reverse, step 2), ramps the frequency, the motor
//! follows with its current and power fed back, and a limit switch bound in the property sheet
//! opens its drawn contact at its position. Badges on the motor show frequency, speed, current
//! and position.
//!
//! A motor with a hook load under "Drive hoist" (`dh_*` properties) is an open-loop drive hoist:
//! the drive's brake relay is a contact of the drawing that switches the brake contactor, the
//! drive opens the brake only when the motor current says there is torque, and the run lists what
//! it found (a hook that sank at the start, a brake that does not hold, a trip on over-voltage).
//!
//! A motor with a hook load under "Closed-loop winch" (`cw_*` properties) is a hoist behind an
//! encoder drive: torque is held at zero speed, the brake opens only after the drive proved its
//! torque, and the two STO channels, the encoder signal and the brake contactor are devices of the
//! drawing, so a defect injected there (Simulate > Defects and walk-throughs) reaches the drive.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, mpsc};

use eframe::egui;
use novo_core::{PageId, Project, Value};
use novo_machine::cl_pair_loop::{ClPairLoop, ClPairModule};
use novo_machine::cl_winch_loop::{ClWinchLoop, ClWinchModule};
use novo_machine::cl_winch_spec;
use novo_machine::commands::CommandedCircuit;
use novo_machine::cosim::StepConfig;
use novo_machine::drive_hoist_loop::{DriveHoistLoop, DriveHoistModule, FindingKind};
use novo_machine::drive_hoist_spec;
use novo_machine::duty_cycle::{self, DutyCycle, DutyEnd, DutyReport};
use novo_machine::travel_loop::{TravelLoop, TravelModule};
use novo_machine::travel_spec;
use novo_sim::is_motor;

use super::hoist_run::LiveCircuit;
use super::live::LiveView;
use super::{Level, NovoApp};
use novo_theme::kit::{SimRunState, SimSection, sim_run_bar, sim_section, switch};

/// Most ticks run in one frame, so a slow frame cannot snowball.
const MAX_TICKS: usize = 40;

/// What the Simulate > Drive run window remembers.
#[derive(Default)]
pub(crate) struct DriveRun {
    pub(super) open: bool,
    active: Option<Active>,
    duty: DutyUi,
    /// Display section: the controller's line under each row is hidden.
    hide_controller: bool,
    /// Why the last start did not run, or what it found.
    notice: Vec<(Level, String)>,
    /// Asked for again while open: bring the window to the front instead of closing it.
    raise: bool,
}

#[cfg(test)]
impl DriveRun {
    /// A run over travel axes and drive hoists, as if started (tests of the controller's machine
    /// ports).
    pub(super) fn for_test(axes: Vec<TravelModule>, hoists: Vec<DriveHoistModule>) -> Self {
        let step = StepConfig::default();
        let mut lp = TravelLoop::new(step).unwrap();
        lp.modules = axes;
        let mut hl = DriveHoistLoop::new(step).unwrap();
        hl.modules = hoists;
        Self {
            active: Some(Active {
                lp,
                hl,
                cw: ClWinchLoop::new(step).unwrap(),
                cp: ClPairLoop::new(step).unwrap(),
                acc: 0.0,
            }),
            ..Default::default()
        }
    }

    pub(super) fn axis_position_m(&self, index: usize) -> f64 {
        self.active
            .as_ref()
            .and_then(|a| a.lp.modules.get(index))
            .map_or(f64::NAN, TravelModule::position_m)
    }

    pub(super) fn axis_speed_m_s(&self, index: usize) -> f64 {
        self.active
            .as_ref()
            .and_then(|a| a.lp.modules.get(index))
            .and_then(|m| m.snapshot())
            .map_or(0.0, |s| s.speed_m_s)
    }
}

/// The duty cycle form, the job running in the background and the last result.
struct DutyUi {
    travel_m: f64,
    step: usize,
    pause_top_s: f64,
    pause_bottom_s: f64,
    cycles: u32,
    stop_when_hot: bool,
    choice: usize,
    job: Option<DutyJob>,
    result: Option<(String, Result<DutyReport, String>)>,
}

impl Default for DutyUi {
    fn default() -> Self {
        Self {
            travel_m: 3.0,
            step: 3,
            pause_top_s: 10.0,
            pause_bottom_s: 10.0,
            cycles: 30,
            stop_when_hot: true,
            choice: 0,
            job: None,
            result: None,
        }
    }
}

struct DutyJob {
    tag: String,
    total: u32,
    progress: Arc<AtomicU32>,
    rx: mpsc::Receiver<Result<DutyReport, String>>,
}

/// Every drive hoist of a project with its property text, for a duty cycle run in the
/// background (the module is built again inside the job).
fn hoist_properties(project: &Project) -> Vec<(String, BTreeMap<String, String>)> {
    project
        .devices()
        .filter(|d| d.properties.contains_key(drive_hoist_spec::DRIVE_HOIST_KEY))
        .map(|d| {
            let props = d
                .properties
                .iter()
                .map(|(k, v): (&String, &Value)| (k.clone(), v.to_string()))
                .collect();
            (d.tag.to_string(), props)
        })
        .collect()
}

fn spawn_duty(tag: String, props: BTreeMap<String, String>, cycle: DutyCycle) -> DutyJob {
    let (tx, rx) = mpsc::channel();
    let progress = Arc::new(AtomicU32::new(0));
    let seen = Arc::clone(&progress);
    let total = cycle.cycles;
    let id = tag.clone();
    std::thread::spawn(move || {
        let result = (|| {
            let get = |k: &str| props.get(k).cloned();
            let (module, _) = drive_hoist_spec::drive_hoist_from_properties(&id, &get)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "this motor has no hook load".to_owned())?;
            duty_cycle::run(module, &cycle, &mut |n| seen.store(n, Ordering::Relaxed))
                .map_err(|e| e.to_string())
        })();
        let _ = tx.send(result);
    });
    DutyJob {
        tag,
        total,
        progress,
        rx,
    }
}

fn duration_text(s: f64) -> String {
    if s >= 3600.0 {
        format!(
            "{:.0} h {:.0} min",
            (s / 3600.0).floor(),
            (s % 3600.0) / 60.0
        )
    } else if s >= 60.0 {
        format!("{:.0} min {:.0} s", (s / 60.0).floor(), s % 60.0)
    } else {
        format!("{s:.0} s")
    }
}

/// The result of a duty cycle run: figures, the curve of the winding and the brake, and what the
/// run found.
fn show_duty_result(ui: &mut egui::Ui, tag: &str, report: &DutyReport) {
    let end = match report.end {
        DutyEnd::Completed => "completed",
        DutyEnd::MotorTooHot => "stopped: the winding reached its limit",
        DutyEnd::BrakeTooHot => "stopped: the brake reached its limit",
        DutyEnd::Stuck => "stopped: the hoist did not finish a stroke (fault or stuck brake)",
        DutyEnd::TimeCap => "stopped at the 24 h cap",
    };
    ui.strong(format!("{tag}: {end}"));
    ui.label(format!(
        "{} cycles in {} \u{b7} {} starts ({:.0} per hour)",
        report.cycles_done,
        duration_text(report.time_s),
        report.starts,
        report.starts_per_hour()
    ));
    ui.label(format!(
        "Winding peak {:.0} K of {:.0} K \u{b7} brake peak {:.0} K of {:.0} K \u{b7} brake lining \
         used {:.1} % ({:.0} kJ slipped)",
        report.peak_winding_rise_k,
        report.winding_limit_k,
        report.peak_brake_rise_k,
        report.brake_limit_k,
        report.brake_wear * 100.0,
        report.brake_energy_j / 1000.0
    ));
    if let Some(t) = report.first_hot_s {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "The winding first reached its limit after {}.",
                duration_text(t)
            ),
        );
    }
    if report.curve.len() > 1 {
        let width = ui.available_width().clamp(200.0, 520.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 84.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, crate::theme::ui_palette().raised);
        let t_max = report.curve.last().map_or(1.0, |c| c.0).max(1.0);
        let y_max = (report.winding_limit_k * 1.1)
            .max(report.peak_winding_rise_k * 1.05)
            .max(report.peak_brake_rise_k * 1.05)
            .max(1.0);
        let at = |t: f64, v: f64| {
            egui::pos2(
                rect.min.x + (t / t_max) as f32 * rect.width(),
                rect.max.y - (v / y_max) as f32 * rect.height(),
            )
        };
        let limit_y = at(0.0, report.winding_limit_k).y;
        painter.line_segment(
            [
                egui::pos2(rect.min.x, limit_y),
                egui::pos2(rect.max.x, limit_y),
            ],
            egui::Stroke::new(1.0, ui.visuals().warn_fg_color),
        );
        let line = |pick: &dyn Fn(&(f64, f64, f64)) -> f64, color: egui::Color32| {
            let pts: Vec<egui::Pos2> = report.curve.iter().map(|c| at(c.0, pick(c))).collect();
            painter.add(egui::Shape::line(pts, egui::Stroke::new(1.5, color)));
        };
        line(&|c| c.1, ui.visuals().hyperlink_color);
        line(&|c| c.2, ui.visuals().text_color());
        super::window_help::add(
            ui.ctx(),
            "Blue: winding rise, grey: brake rise (K over ambient), line: winding limit. \
             Time runs left to right.",
        );
    }
    for f in report
        .findings
        .iter()
        .filter(|f| {
            matches!(
                f.kind,
                FindingKind::MotorTooHot { .. }
                    | FindingKind::BrakeHot { .. }
                    | FindingKind::BrakeWear { .. }
                    | FindingKind::DriveTrip(_)
            )
        })
        .take(6)
    {
        ui.horizontal_wrapped(|ui| {
            ui.weak(duration_text(f.time_s));
            ui.label(f.kind.text());
        });
    }
}

struct Active {
    lp: TravelLoop,
    hl: DriveHoistLoop,
    cw: ClWinchLoop,
    cp: ClPairLoop,
    acc: f64,
}

/// The open-loop drive hoists of a project: every motor with a hook load under "Drive hoist". A
/// hoist whose numbers the engine refuses is reported and left out.
pub(super) fn drive_hoists_of(project: &Project) -> (Vec<DriveHoistModule>, Vec<(Level, String)>) {
    let mut modules = Vec::new();
    let mut notes = Vec::new();
    for device in project.devices() {
        if !device
            .properties
            .contains_key(drive_hoist_spec::DRIVE_HOIST_KEY)
        {
            continue;
        }
        let tag = device.tag.to_string();
        let get = |key: &str| device.properties.get(key).map(|v: &Value| v.to_string());
        match drive_hoist_spec::drive_hoist_from_properties(&tag, &get) {
            Ok(Some((module, fit))) => {
                modules.push(module);
                notes.extend(
                    fit.into_iter()
                        .map(|n| (Level::Info, format!("{tag}: {n}"))),
                );
            }
            Ok(None) => {}
            Err(why) => notes.push((Level::Warning, format!("{tag} is left out: {why}"))),
        }
    }
    (modules, notes)
}

/// The closed-loop winches of a project: every motor with a hook load under "Closed-loop winch". A
/// winch whose numbers the engine refuses is reported and left out. The notes are the design
/// findings of its numbers.
pub(super) fn closed_winches_of(project: &Project) -> (Vec<ClWinchModule>, Vec<(Level, String)>) {
    let mut modules = Vec::new();
    let mut notes = Vec::new();
    let members = pair_members(project);
    for device in project.devices() {
        if !device
            .properties
            .contains_key(cl_winch_spec::CLOSED_WINCH_KEY)
        {
            continue;
        }
        let tag = device.tag.to_string();
        if members.contains(&tag) {
            continue;
        }
        let get = |key: &str| device.properties.get(key).map(|v: &Value| v.to_string());
        match cl_winch_spec::closed_winch_from_properties(&tag, &get) {
            Ok(Some((module, found))) => {
                modules.push(module);
                notes.extend(
                    found
                        .into_iter()
                        .map(|n| (Level::Info, format!("{tag}: {n}"))),
                );
            }
            Ok(None) => {}
            Err(why) => notes.push((Level::Warning, format!("{tag} is left out: {why}"))),
        }
    }
    (modules, notes)
}

/// The tags of the motors that belong to a pair: every motor that names a partner and the
/// partner it names. They are not single winches.
fn pair_members(project: &Project) -> std::collections::BTreeSet<String> {
    let mut members = std::collections::BTreeSet::new();
    for device in project.devices() {
        let get = |key: &str| device.properties.get(key).map(|v: &Value| v.to_string());
        if let Some(partner) = cl_winch_spec::pair_partner(&get) {
            members.insert(device.tag.to_string());
            members.insert(partner);
        }
    }
    members
}

/// The pairs of closed-loop winches of a project: every motor that names a second winch under
/// "Two winches on one beam". A pair whose partner is missing or whose numbers the engine refuses
/// is reported and left out. The notes are the design findings of its numbers.
pub(super) fn closed_pairs_of(project: &Project) -> (Vec<ClPairModule>, Vec<(Level, String)>) {
    let mut modules = Vec::new();
    let mut notes = Vec::new();
    for device in project.devices() {
        let get_a = |key: &str| device.properties.get(key).map(|v: &Value| v.to_string());
        let Some(partner) = cl_winch_spec::pair_partner(&get_a) else {
            continue;
        };
        let tag = device.tag.to_string();
        let Some(other) = project
            .devices()
            .find(|d| d.tag.to_string() == partner && d.id != device.id)
        else {
            notes.push((
                Level::Warning,
                format!(
                    "{tag} is left out: the second winch {partner} is not a device of this project"
                ),
            ));
            continue;
        };
        let get_b = |key: &str| other.properties.get(key).map(|v: &Value| v.to_string());
        match cl_winch_spec::closed_pair_from_properties(&tag, &get_a, &partner, &get_b) {
            Ok(Some((module, found))) => {
                modules.push(module);
                notes.extend(
                    found
                        .into_iter()
                        .map(|n| (Level::Info, format!("{tag} + {partner}: {n}"))),
                );
            }
            Ok(None) => {}
            Err(why) => notes.push((Level::Warning, format!("{tag} is left out: {why}"))),
        }
    }
    (modules, notes)
}

/// A one-line reading of a closed-loop winch, for the badge and the window.
pub(super) fn winch_reading(module: &ClWinchModule) -> String {
    let text = winch_text(module.snapshot());
    match module.load_pct() {
        Some(pct) if module.snapshot().is_some() => {
            let note = if module.lifting_inhibited() {
                ", lifting inhibited"
            } else {
                ""
            };
            format!("{text} \u{b7} load {pct:.0} % of rated{note}")
        }
        _ => text,
    }
}

/// The readings of a pair: a line for the beam, then one per winch.
pub(super) fn pair_readings(module: &ClPairModule) -> Vec<(String, String)> {
    let Some(s) = module.snapshot() else {
        return vec![(module.id.clone(), "waiting".to_owned())];
    };
    let mut rows = vec![(
        format!("{} + {}", module.names[0], module.names[1]),
        format!(
            "beam {:.2} m \u{b7} tilt {:.1}\u{b0} \u{b7} A carries {:.0} % \u{b7} A\u{2212}B {:.0} mm{}",
            s.height_m,
            s.tilt_deg,
            s.share_a * 100.0,
            s.position_error_m * 1000.0,
            if s.sync_fault.is_some() {
                " \u{b7} pair stopped"
            } else {
                ""
            }
        ),
    )];
    for i in 0..2 {
        rows.push((module.names[i].clone(), winch_text(Some(&s.winches[i]))));
    }
    rows
}

fn winch_text(snapshot: Option<&novo_drive::closed_loop::WinchSnapshot>) -> String {
    use novo_drive::closed_loop::ClState;
    let Some(s) = snapshot else {
        return "waiting".to_owned();
    };
    let state = match s.drive.fault {
        Some(f) => format!("tripped {}", f.code()),
        None => match s.drive.state {
            ClState::Off => "brake closed".to_owned(),
            ClState::Magnetising => "magnetising".to_owned(),
            ClState::TorqueProof => "proving torque".to_owned(),
            ClState::Releasing => "opening brake".to_owned(),
            ClState::Running => "running".to_owned(),
            ClState::Stopping => "slowing".to_owned(),
            ClState::BrakeClosing => "holding, brake closing".to_owned(),
            ClState::StoActive => "STO".to_owned(),
            ClState::Faulted => "stopped by a fault".to_owned(),
        },
    };
    format!(
        "{state} \u{b7} {:.0} rpm \u{b7} {:.0} N m \u{b7} {:.1} A \u{b7} {:.1} m/min \u{b7} {:.2} m",
        s.shaft_rpm,
        s.drive.torque_nm,
        s.drive.current_a,
        s.hook_speed_m_s * 60.0,
        s.hook_height_m
    )
}

/// A one-line reading of a drive hoist, for the badge and the window.
pub(super) fn hoist_reading(module: &DriveHoistModule) -> String {
    if let Some(why) = module.fault() {
        return why.to_owned();
    }
    let Some(s) = module.snapshot() else {
        return "waiting".to_owned();
    };
    use novo_drive::hoist_logic::LogicPhase;
    let phase = match s.logic.phase {
        LogicPhase::Idle => "brake closed",
        LogicPhase::Magnetising => "magnetising",
        LogicPhase::Releasing => "opening brake",
        LogicPhase::Running => "running",
        LogicPhase::Decelerating => "slowing",
        LogicPhase::Engaging => "closing brake",
        LogicPhase::Fault(_) => "stopped by a fault",
    };
    let rope = s.rope.map_or_else(String::new, |r| {
        if r.on_floor && r.slack_m > 0.005 {
            format!(" \u{b7} slack rope {:.0} mm", r.slack_m * 1000.0)
        } else if r.on_floor {
            " \u{b7} on the floor".to_owned()
        } else {
            format!(
                " \u{b7} rope {:.0} % of the weight",
                r.load_fraction * 100.0
            )
        }
    });
    let heat = s.heat.map_or_else(String::new, |h| {
        format!(
            " \u{b7} winding +{:.0} K \u{b7} brake +{:.0} K",
            h.winding_rise_k, h.brake_rise_k
        )
    });
    format!(
        "{phase} \u{b7} {:.1} Hz \u{b7} {:.1} A \u{b7} {:.1} m/min \u{b7} {:.2} m{rope}{heat}",
        s.drive.frequency_hz.abs(),
        s.motor.stator_current_a,
        s.speed_m_s * 60.0,
        s.height_m
    )
}

impl DriveRun {
    pub(super) fn is_running(&self) -> bool {
        self.active.is_some()
    }

    /// The ids of the closed-loop winches of the run, in order.
    pub(super) fn winch_ids(&self) -> Vec<String> {
        self.active.as_ref().map_or_else(Vec::new, |a| {
            a.cw.modules.iter().map(|m| m.id.clone()).collect()
        })
    }

    pub(super) fn winch_at(&self, index: usize) -> Option<&ClWinchModule> {
        self.active.as_ref().and_then(|a| a.cw.modules.get(index))
    }

    /// While a run goes, it says whether the motors of its axes, hoists and winches turn: their
    /// drives' run commands and brakes are its own, not the plain solve's.
    pub(super) fn turn_motors(&self, project: &Project, states: &mut novo_sim::DeviceStates) {
        let Some(a) = self.active.as_ref() else {
            return;
        };
        let mut speeds: Vec<(&str, f64)> = Vec::new();
        for m in &a.lp.modules {
            speeds.push((&m.id, m.rpm()));
        }
        for m in &a.hl.modules {
            speeds.push((&m.id, m.rpm()));
        }
        for m in &a.cw.modules {
            speeds.push((&m.id, m.snapshot().map_or(0.0, |s| s.hook_speed_m_s)));
        }
        for m in &a.cp.modules {
            for (i, name) in m.names.iter().enumerate() {
                let speed = m.snapshot().map_or(0.0, |s| s.winches[i].hook_speed_m_s);
                speeds.push((name, speed));
            }
        }
        for symbol in project.symbols().filter(|s| novo_sim::is_motor(s)) {
            let Some(tag) = symbol.device().and_then(|d| project.device(d)) else {
                continue;
            };
            let tag = tag.tag.to_string();
            let Some(&(_, speed)) = speeds.iter().find(|(id, _)| *id == tag) else {
                continue;
            };
            // The run works this drive, so nothing about its command is assumed.
            states.assumed.remove(&symbol.id);
            let run = if speed.abs() < 1e-3 {
                novo_sim::MotorRun::Stopped
            } else {
                states.waiting.remove(&symbol.id);
                novo_sim::MotorRun::Running {
                    direction: if speed > 0.0 {
                        novo_sim::Direction::Forward
                    } else {
                        novo_sim::Direction::Reverse
                    },
                    speed: 0,
                }
            };
            states.motors.insert(symbol.id, run);
        }
    }

    /// Position in metres from the start (forward positive) and speed in m/s of a travel axis of
    /// the run, `None` without a run, for an unknown axis or before its first tick.
    pub(super) fn travel_of(&self, id: &str) -> Option<(f64, f64)> {
        let module = self.active.as_ref()?.lp.module(id)?;
        let speed = module.snapshot()?.speed_m_s;
        Some((module.position_m(), speed))
    }

    /// Wind, brake and last stop of a travel axis as one line, `None` when the axis has none of
    /// the three to show or the run has not ticked yet.
    pub(super) fn travel_status(&self, id: &str) -> Option<String> {
        let s = self.active.as_ref()?.lp.module(id)?.snapshot()?;
        let mut parts = Vec::new();
        if s.wind_force_n.abs() >= 1.0 {
            parts.push(format!(
                "wind {:.0} m/s pushes with {:.0} N",
                s.wind_speed_m_s.abs(),
                s.wind_force_n
            ));
        }
        if let Some(state) = s.brake_state {
            parts.push(
                match state {
                    novo_drive::brake::BrakeState::Applied => "brake closed",
                    novo_drive::brake::BrakeState::Released => "brake open",
                }
                .to_owned(),
            );
        }
        if let Some(stop) = s.last_stop {
            parts.push(format!(
                "last stop {:.2} m from {:.2} m/s",
                stop.distance_m,
                stop.from_speed_m_s.abs()
            ));
        }
        (!parts.is_empty()).then(|| format!("{id}: {}", parts.join(" \u{b7} ")))
    }
}

/// The tags of the travel axes of a project (motors with a moving mass), without fitting their
/// motors: cheap enough to ask every frame.
pub(super) fn travel_ids(project: &Project) -> Vec<String> {
    project
        .devices()
        .filter(|d| travel_spec::is_axis(&|k| d.properties.contains_key(k)))
        .map(|d| d.tag.to_string())
        .collect()
}

/// The end limits of one travel axis as set on its motor, in metres from the axis start: `true` is
/// the forward limit, `false` the reverse one. A limit counts when both its device and its
/// distance are set; the distance may use a comma for the decimal point.
pub(super) fn travel_limits_of(project: &Project, tag: &str) -> Vec<(bool, f64)> {
    let Some(device) = project.devices().find(|d| d.tag.to_string() == tag) else {
        return Vec::new();
    };
    // A slewing axis gives its limits as angles: the overlay turns them into the arc at the ring.
    let get = |key: &str| device.properties.get(key).map(|v: &Value| v.to_string());
    let overlay = travel_spec::slew_overlay(&get)
        .ok()
        .flatten()
        .unwrap_or_default();
    let text = |key: &str| {
        overlay
            .get(key)
            .cloned()
            .or_else(|| get(key))
            .filter(|t| !t.trim().is_empty())
    };
    let mut out = Vec::new();
    for (forward, device_key, distance_key) in [
        (true, "trav_limit_fwd", "trav_limit_fwd_m"),
        (false, "trav_limit_rev", "trav_limit_rev_m"),
    ] {
        let metres = text(distance_key)
            .and_then(|t| t.trim().replace(',', ".").parse::<f64>().ok())
            .filter(|m| m.is_finite());
        if let (Some(_), Some(m)) = (text(device_key), metres) {
            out.push((forward, m));
        }
    }
    out
}

/// The pitch radius of the slew ring of a slewing axis, m; 1 for any other motor (the position of
/// a travel axis is then the arc at a radius of one metre, never used as an angle).
pub(super) fn slew_ring_m(project: &Project, tag: &str) -> f64 {
    let Some(device) = project.devices().find(|d| d.tag.to_string() == tag) else {
        return 1.0;
    };
    let get = |key: &str| device.properties.get(key).map(|v: &Value| v.to_string());
    travel_spec::slew_ring_radius_m(&get).unwrap_or(1.0)
}

/// The travel axes of a project: every motor with a moving mass set. An axis whose numbers the
/// engine refuses is reported and left out. The notes are what the motor fit assumed.
pub(super) fn axes_of(project: &Project) -> (Vec<TravelModule>, Vec<(Level, String)>) {
    let mut modules = Vec::new();
    let mut notes = Vec::new();
    for device in project.devices() {
        if !travel_spec::is_axis(&|k| device.properties.contains_key(k)) {
            continue;
        }
        let tag = device.tag.to_string();
        let get = |key: &str| device.properties.get(key).map(|v: &Value| v.to_string());
        match travel_spec::travel_from_properties(&tag, &get) {
            Ok(Some((module, fit))) => {
                modules.push(module);
                notes.extend(
                    fit.into_iter()
                        .map(|n| (Level::Info, format!("{tag}: {n}"))),
                );
            }
            Ok(None) => {}
            Err(why) => notes.push((Level::Warning, format!("{tag} is left out: {why}"))),
        }
    }
    (modules, notes)
}

/// Steps the loop for one frame. Returns whether a run is active (the frame then reads the
/// circuit without advancing its own clock again).
pub(super) fn advance(
    run: &mut DriveRun,
    live: &mut LiveView,
    project: &Project,
    frame_dt: f64,
) -> bool {
    let Some(active) = run.active.as_mut() else {
        return false;
    };
    if !live.on {
        return false;
    }
    let dt = active.lp.config.dt_s;
    active.acc += frame_dt.clamp(0.0, 0.1);
    // Machine ports bound to controller signals command the modules (lane L5b).
    let commands = live.ctl.machine_commands().clone();
    let wirings = super::controller::machine::wirings(
        &commands,
        super::controller::machine::Loops {
            hoists: &mut [],
            drive_hoists: &mut active.hl.modules,
            winches: &mut active.cw.modules,
            pairs: &mut active.cp.modules,
            axes: &mut active.lp.modules,
        },
    );
    let mut live_circuit = LiveCircuit::new(live, project);
    let mut circuit = CommandedCircuit::new(&mut live_circuit, &wirings, &commands);
    let mut ticks = 0;
    while active.acc >= dt && ticks < MAX_TICKS {
        active.lp.step(&mut circuit);
        active.hl.step(&mut circuit);
        active.cw.step(&mut circuit);
        active.cp.step(&mut circuit);
        active.acc -= dt;
        ticks += 1;
    }
    if ticks == MAX_TICKS {
        active.acc = 0.0;
    }
    true
}

/// The poles each high controller signal closes: (signal text, poles).
pub(in crate::app) type HighPoles = Vec<(String, Vec<novo_sim::pins::PoleRef>)>;

/// What the card needs to say which coil a switched-on control should pull in but did not:
/// "-K0 (for Main / start)". The pole is closed, so something between the supply and the coil is
/// open: a reset not pressed, an interlock, a tripped breaker. The coils that sit on the nets of
/// the poles are worked out once per drawing and set of high signals and kept; a frame only asks
/// which of them are energised.
#[derive(Default)]
pub(in crate::app) struct WaitingCache {
    key: Option<(u64, HighPoles)>,
    /// Coil device tag, the signal that feeds it, and the coil symbols of that device.
    candidates: Vec<(String, String, Vec<novo_core::SymbolId>)>,
    /// How often the candidates were worked out again (for the timing test).
    pub(in crate::app) rebuilds: u32,
}

impl WaitingCache {
    /// The coils (tag, signal) not pulled in, given the energised coil symbols of this frame.
    pub(in crate::app) fn not_pulled(
        &mut self,
        project: &Project,
        high: &[(String, Vec<novo_sim::pins::PoleRef>)],
        energised: &std::collections::BTreeSet<novo_core::SymbolId>,
    ) -> Vec<(String, String)> {
        if high.is_empty() {
            self.key = None;
            self.candidates.clear();
            return Vec::new();
        }
        let fresh = matches!(&self.key, Some((rev, h)) if *rev == project.revision() && h == high);
        if !fresh {
            self.candidates = coils_on_poles(project, high);
            self.key = Some((project.revision(), high.to_vec()));
            self.rebuilds += 1;
        }
        self.candidates
            .iter()
            .filter(|(_, _, ids)| !ids.iter().any(|id| energised.contains(id)))
            .map(|(tag, signal, _)| (tag.clone(), signal.clone()))
            .collect()
    }
}

/// The coils on the nets of the closed poles of the high signals, once for each tag.
fn coils_on_poles(
    project: &Project,
    high: &[(String, Vec<novo_sim::pins::PoleRef>)],
) -> Vec<(String, String, Vec<novo_core::SymbolId>)> {
    let netlist = project.netlist();
    let by_tag = novo_sim::machine::symbols_by_tag(project);
    let mut out: Vec<(String, String, Vec<novo_core::SymbolId>)> = Vec::new();
    for (signal, poles) in high {
        for pole in poles {
            let Some(symbol) = project.symbol(pole.symbol) else {
                continue;
            };
            let Some(group) = symbol.pass_through.get(pole.group) else {
                continue;
            };
            let nets: Vec<_> = group
                .iter()
                .filter_map(|&pin| netlist.net_of(novo_core::Endpoint::pin(symbol.id, pin)))
                .collect();
            for coil in project.symbols() {
                let Some(device) = coil.device() else {
                    continue;
                };
                if !(coil.pass_through.is_empty()
                    && coil.pins.len() >= 2
                    && coil.symbol.0.contains("coil"))
                {
                    continue;
                }
                let on_net = (0..coil.pins.len()).any(|pin| {
                    netlist
                        .net_of(novo_core::Endpoint::pin(coil.id, pin as u16))
                        .is_some_and(|n| nets.contains(&n))
                });
                let Some(tag) = project.device(device).map(|d| d.tag.to_string()) else {
                    continue;
                };
                if on_net && !out.iter().any(|(t, _, _)| *t == tag) {
                    let ids = by_tag.get(&tag).cloned().unwrap_or_default();
                    if !ids.is_empty() {
                        out.push((tag, signal.clone(), ids));
                    }
                }
            }
        }
    }
    out
}

/// A one-line reading of an axis, for the badge (short: the badge sits on the drawing) and the
/// window. [`travel_detail`] adds the wind and the last stop in the window.
pub(super) fn reading(module: &TravelModule) -> String {
    if let Some(why) = module.fault() {
        return why.to_owned();
    }
    let Some(s) = module.snapshot() else {
        return "waiting".to_owned();
    };
    let mut text = format!(
        "{:.1} Hz \u{b7} {:.0} rpm \u{b7} {:.1} A \u{b7} {:.2} m/s \u{b7} {:.2} m",
        s.drive.frequency_hz.abs(),
        module.rpm().abs(),
        s.motor.stator_current_a,
        s.speed_m_s.abs(),
        s.position_m
    );
    if let Some(state) = s.brake_state {
        text.push_str(match state {
            novo_drive::brake::BrakeState::Applied => " \u{b7} brake closed",
            novo_drive::brake::BrakeState::Released => " \u{b7} brake open",
        });
    }
    if let Some(f) = s.drive.fault {
        text.push_str(&format!(" \u{b7} tripped {}", f.code()));
    } else if s.drive.sto_active {
        text.push_str(" \u{b7} safe torque off");
    }
    text
}

/// What the badge leaves out, for the window row: the wind and the last stop.
pub(super) fn travel_detail(module: &TravelModule) -> String {
    let Some(s) = module.snapshot() else {
        return String::new();
    };
    let mut text = String::new();
    if s.wind_force_n.abs() >= 1.0 {
        text.push_str(&format!(
            " \u{b7} wind {:.0} N ({:.0} m/s)",
            s.wind_force_n, s.wind_speed_m_s
        ));
    }
    if let Some(stop) = s.last_stop {
        text.push_str(&format!(" \u{b7} last stop {:.2} m", stop.distance_m));
    }
    text
}

/// Where the badge under a motor goes: centred below the body, kept inside the canvas so a motor
/// near the page edge does not cut it off (the box's 6 and 3 point margins included).
pub(super) fn badge_pos(
    canvas: egui::Rect,
    centre: egui::Pos2,
    r: f32,
    size: egui::Vec2,
) -> egui::Pos2 {
    let pos = centre + egui::vec2(-size.x / 2.0, r * 3.0 + 6.0);
    let (lo, hi) = (
        canvas.left() + 6.0 + 2.0,
        canvas.right() - size.x - 6.0 - 2.0,
    );
    let x = if lo <= hi { pos.x.clamp(lo, hi) } else { lo };
    egui::pos2(x, pos.y)
}

/// Width of the device tag column in the Drive run window's rows.
const ROW_TAG_WIDTH: f32 = 110.0;

/// Badges on the motors of the axes, on the page shown.
pub(super) fn paint_badges(
    ctx: &egui::Context,
    canvas: egui::Rect,
    to_screen: &dyn Fn(egui::Vec2) -> egui::Pos2,
    project: &Project,
    library: Option<&novo_symbols::Library>,
    page: PageId,
    run: &DriveRun,
) {
    let Some(active) = run.active.as_ref() else {
        return;
    };
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            // Background: above the drawing, below every window and card (B7-82).
            egui::Order::Background,
            egui::Id::new("drive_badges"),
        ))
        .with_clip_rect(canvas);
    let palette = crate::theme::ui_palette();
    let readings: Vec<(&str, String)> = active
        .lp
        .modules
        .iter()
        .map(|m| (m.id.as_str(), reading(m)))
        .chain(
            active
                .hl
                .modules
                .iter()
                .map(|m| (m.id.as_str(), hoist_reading(m))),
        )
        .chain(
            active
                .cw
                .modules
                .iter()
                .map(|m| (m.id.as_str(), winch_reading(m))),
        )
        .collect();
    // A pair paints a badge on each of its motors (the beam line is for the window).
    let pair_badges: Vec<(&str, String)> = active
        .cp
        .modules
        .iter()
        .flat_map(|m| {
            let rows = pair_readings(m);
            (0..2).filter_map(move |i| {
                rows.get(i + 1)
                    .map(|(_, text)| (m.names[i].as_str(), text.clone()))
            })
        })
        .collect();
    let readings: Vec<(&str, String)> = readings.into_iter().chain(pair_badges).collect();
    for (id, text) in readings {
        for symbol in project.symbols().filter(|s| s.page == page && is_motor(s)) {
            let tag = symbol
                .device()
                .and_then(|d| project.device(d))
                .map(|d| d.tag.to_string());
            if tag.as_deref() != Some(id) {
                continue;
            }
            let Some((at, r)) = super::live::anim::body(library, symbol) else {
                continue;
            };
            let centre = to_screen(at);
            let galley = painter.layout_no_wrap(
                text.clone(),
                egui::FontId::proportional(12.0),
                palette.text_strong,
            );
            let pos = badge_pos(canvas, centre, r, galley.size());
            let rect = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(6.0, 3.0));
            painter.rect_filled(rect, 4.0, palette.raised);
            painter.rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(1.0, palette.border_control),
                egui::StrokeKind::Inside,
            );
            painter.galley(pos, galley, palette.text_strong);
        }
    }
    if active.lp.modules.iter().any(|m| m.snapshot().is_some())
        || active.hl.modules.iter().any(|m| m.snapshot().is_some())
        || active.cw.modules.iter().any(|m| m.snapshot().is_some())
        || active.cp.modules.iter().any(|m| m.snapshot().is_some())
    {
        ctx.request_repaint();
    }
}

/// The duty cycle form: what to lift, how often, and the result of the last run.
fn duty_cycle_form(
    ui: &mut egui::Ui,
    duty: &mut DutyUi,
    hoists: &[(String, BTreeMap<String, String>)],
) {
    super::window_help::add(
        ui.ctx(),
        "Duty cycle: lifts and lowers the chosen hoist again and again, faster than real time, with an \
         ideal operator and wiring (not the drawing), and shows how the motor winding and the \
         brake heat up. The heat numbers are generic (Drive hoist section, heat and brake \
         rows) until you enter the maker's.",
    );
    duty.choice = duty.choice.min(hoists.len() - 1);
    let running = duty.job.is_some();
    ui.add_enabled_ui(!running, |ui| {
        if hoists.len() > 1 {
            ui.horizontal(|ui| {
                ui.label("Hoist");
                let tags: Vec<&str> = hoists.iter().map(|h| h.0.as_str()).collect();
                novo_theme::kit::dropdown(ui, "duty_hoist", &mut duty.choice, &tags);
            });
        }
        egui::Grid::new("duty_form").num_columns(2).show(ui, |ui| {
            ui.label("Travel per stroke (m)");
            ui.add(
                novo_theme::kit::NumberField::new(&mut duty.travel_m)
                    .range(0.1..=100.0)
                    .step(0.1)
                    .decimals(4),
            );
            ui.end_row();
            ui.label("Speed step (1 = slowest)");
            novo_theme::kit::count_field(ui, &mut duty.step, "", 1..=4);
            ui.end_row();
            ui.label("Pause at the top (s)");
            ui.add(
                novo_theme::kit::NumberField::new(&mut duty.pause_top_s)
                    .range(0.0..=3600.0)
                    .decimals(4),
            );
            ui.end_row();
            ui.label("Pause at the bottom (s)");
            ui.add(
                novo_theme::kit::NumberField::new(&mut duty.pause_bottom_s)
                    .range(0.0..=3600.0)
                    .decimals(4),
            );
            ui.end_row();
            ui.label("Cycles (up and down)");
            novo_theme::kit::integer_field(ui, &mut duty.cycles, "", 1..=5000);
            ui.end_row();
        });
        ui.checkbox(
            &mut duty.stop_when_hot,
            "Stop when the winding or the brake reaches its limit",
        );
    });
    if let Some(job) = duty.job.as_ref() {
        let done = job.progress.load(Ordering::Relaxed);
        ui.add(
            egui::ProgressBar::new(done as f32 / job.total.max(1) as f32)
                .text(format!("{} {done} of {} cycles", job.tag, job.total)),
        );
    } else if ui.button("Run duty cycle").clicked() {
        let (tag, props) = hoists[duty.choice].clone();
        let cycle = DutyCycle {
            travel_m: duty.travel_m,
            step: duty.step,
            pause_top_s: duty.pause_top_s,
            pause_bottom_s: duty.pause_bottom_s,
            cycles: duty.cycles,
            dt_s: 0.005,
            stop_when_hot: duty.stop_when_hot,
        };
        duty.result = None;
        duty.job = Some(spawn_duty(tag, props, cycle));
    }
    match duty.result.as_ref() {
        Some((tag, Ok(report))) => show_duty_result(ui, tag, report),
        Some((tag, Err(why))) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("{tag}: {why}"));
        }
        None => {}
    }
}

impl NovoApp {
    /// `sim.drive_run`: opens the window; asked again while it is open it comes to the
    /// front (it used to close, which surprised: the close button closes it).
    pub(super) fn toggle_drive_run(&mut self) {
        let run = &mut self.wb.sim_windows.drive_run;
        if run.open {
            run.raise = true;
        } else {
            run.open = true;
        }
    }

    pub(super) fn drive_run_window(&mut self, ctx: &egui::Context) {
        let live_help = self.with_key("The run reads the live view", "sim.live");
        if !self.wb.sim_windows.drive_run.open {
            return;
        }
        if std::mem::take(&mut self.wb.sim_windows.drive_run.raise) {
            // Docked or folded it is a pane: show it open; floating it goes above the rest.
            super::panel_dock::set_folded(ctx, "window:Drive run", false);
            ctx.move_to_top(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new(Some("Drive run")),
            ));
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let (axes, _) = axes_of(doc.project());
        let (drive_hoists, _) = drive_hoists_of(doc.project());
        let (winches, _) = closed_winches_of(doc.project());
        let (pairs, _) = closed_pairs_of(doc.project());
        let live_on = self.wb.live.on;
        let hoist_props = hoist_properties(doc.project());
        let mut duty = std::mem::take(&mut self.wb.sim_windows.drive_run.duty);
        let mut hide_controller = self.wb.sim_windows.drive_run.hide_controller;
        if let Some(job) = duty.job.as_ref() {
            match job.rx.try_recv() {
                Ok(result) => {
                    duty.result = Some((job.tag.clone(), result));
                    duty.job = None;
                }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint(),
                Err(mpsc::TryRecvError::Disconnected) => {
                    duty.result = Some((job.tag.clone(), Err("the run stopped".to_owned())));
                    duty.job = None;
                }
            }
        }
        let mut open = true;
        let (mut start, mut stop, mut live_toggle) = (false, false, false);
        let drivers = self.wb.live.ctl.machine_drivers();
        let run = &self.wb.sim_windows.drive_run;
        let rows: Vec<(String, String)> = run.active.as_ref().map_or_else(Vec::new, |a| {
            a.lp.modules
                .iter()
                .map(|m| (m.id.clone(), format!("{}{}", reading(m), travel_detail(m))))
                .chain(
                    a.hl.modules
                        .iter()
                        .map(|m| (m.id.clone(), hoist_reading(m))),
                )
                .chain(
                    a.cw.modules
                        .iter()
                        .map(|m| (m.id.clone(), winch_reading(m))),
                )
                .chain(a.cp.modules.iter().flat_map(pair_readings))
                .collect()
        });
        // What the drive hoists found, newest last (the run keeps the whole list).
        let findings: Vec<(String, String)> = run.active.as_ref().map_or_else(Vec::new, |a| {
            a.hl.modules
                .iter()
                .flat_map(|m| {
                    m.findings()
                        .iter()
                        .map(|f| (format!("{} \u{b7} {:.1} s", m.id, f.time_s), f.kind.text()))
                })
                .chain(a.lp.modules.iter().flat_map(|m| {
                    m.findings()
                        .iter()
                        .map(|f| (format!("{} \u{b7} {:.1} s", m.id, f.time_s), f.kind.text()))
                }))
                .chain(a.cw.modules.iter().flat_map(|m| {
                    m.findings()
                        .iter()
                        .map(|f| (format!("{} \u{b7} {:.1} s", m.id, f.time_s), f.kind.text()))
                }))
                .chain(a.cp.modules.iter().flat_map(|m| {
                    m.findings().iter().map(|f| {
                        (
                            format!("{} + {} \u{b7} {:.1} s", m.names[0], m.names[1], f.time_s),
                            f.kind.text(),
                        )
                    })
                }))
                .chain(
                    a.cw.modules
                        .iter()
                        .filter(|m| m.findings_dropped() > 0)
                        .map(|m| {
                            (
                                m.id.clone(),
                                format!("{} more findings not shown", m.findings_dropped()),
                            )
                        }),
                )
                .chain(
                    a.cp.modules
                        .iter()
                        .filter(|m| m.findings_dropped() > 0)
                        .map(|m| {
                            (
                                m.id.clone(),
                                format!("{} more findings not shown", m.findings_dropped()),
                            )
                        }),
                )
                .collect()
        });
        let running = run.active.is_some();
        let notice = run.notice.clone();
        let sim_flags = self.sim_flags_of(super::sim::flags::DRIVE);
        let mut flag_click = None;
        let names: Vec<String> = axes
            .iter()
            .map(|a| a.id.clone())
            .chain(drive_hoists.iter().map(|h| h.id.clone()))
            .chain(winches.iter().map(|w| w.id.clone()))
            .chain(
                pairs
                    .iter()
                    .map(|p| format!("{} + {}", p.names[0], p.names[1])),
            )
            .collect();
        // The Live potentials card docks at the right edge: the window opens beside it, not on it.
        let drive_run_x = match live_card_left(ctx).filter(|_| self.wb.live.on) {
            Some(left) => {
                // The window grows with the screen: use the width it will really get.
                let width = super::panel::dialog_default_size(ctx, [560.0, 560.0])
                    .map_or(560.0, |size| size.x);
                (left - width - 8.0).max(0.0)
            }
            None => ctx.content_rect().max.x,
        };
        // Foreground: the marks of the live view (contacts, coil rings) are painted on the Middle
        // layer and must not run through the notes.
        super::panel::dialog(ctx, "Drive run", [560.0, 560.0])
            .default_pos([drive_run_x, 60.0])
            .order(egui::Order::Foreground)
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "Press the radio buttons of the drawing in the live view: the relays pull in, \
                     the drive ramps its frequency, the motor follows with its current fed back, \
                     and the end limits you bound open their contacts at their position.",
                );
                sim_section(ui, "drive_run", SimSection::Setup, true, |ui| {
                    if names.is_empty() {
                        ui.weak("No axis, drive hoist or winch yet");
                        super::window_help::add(
                            ui.ctx(),
                            "No travel axis, drive hoist or closed-loop winch yet. Select a motor and \
                             enter its moving mass under Travel drive, or its hook load under Drive \
                             hoist or Closed-loop winch, in the property sheet.",
                        );
                    } else {
                        ui.label(format!("In this project: {}", names.join(", ")));
                    }
                    if !live_on {
                        ui.horizontal(|ui| {
                            if ui.button("Switch on Live").clicked() {
                                live_toggle = true;
                            }
                            ui.weak("Live is off");
                            super::window_help::add(ui.ctx(), live_help.clone());
                        });
                    }
                });
                sim_section(ui, "drive_run", SimSection::Run, true, |ui| {
                    let state = if running {
                        SimRunState::Continuous { caption: "Running" }
                    } else {
                        SimRunState::Idle
                    };
                    let can = live_on && !names.is_empty();
                    ui.add_enabled_ui(running || can, |ui| {
                        let out = sim_run_bar(ui, "Start", None, None, state);
                        stop |= out.cancel;
                        start |= out.run;
                    });
                });
                sim_section(ui, "drive_run", SimSection::Result, true, |ui| {
                    // Solid behind the notes: marks of the drawing must not run through them.
                    let palette = crate::theme::ui_palette();
                    let fit: Vec<&str> = notice
                        .iter()
                        .filter(|(l, _)| matches!(l, Level::Info))
                        .map(|(_, t)| t.as_str())
                        .collect();
                    egui::Frame::new().fill(palette.raised).show(ui, |ui| {
                        if let Some(c) = super::sim::flags::strip(ui, &sim_flags) {
                            flag_click = Some(c);
                        }
                        if !fit.is_empty() {
                            let mut text = String::from("What the motor fit assumed:");
                            for line in &fit {
                                text.push_str(&format!("\n\u{2022} {line}"));
                            }
                            super::window_help::add(ui.ctx(), text);
                        }
                    });
                    if !rows.is_empty() {
                        ui.separator();
                        // Rows, not a Grid: a Grid column takes the width its text had last
                        // frame, and these texts change every frame while the run goes, so a
                        // wrapping value collapsed to a one-word-wide column.
                        for (tag, text) in &rows {
                            ui.horizontal_top(|ui| {
                                ui.add_sized([ROW_TAG_WIDTH, 0.0], egui::Label::new(egui::RichText::new(tag).strong()));
                                ui.vertical(|ui| {
                                    ui.label(text);
                                    if !hide_controller && let Some(list) = drivers.get(tag) {
                                        ui.weak(format!(
                                            "Controller: {}",
                                            super::controller::machine::driver_line(list)
                                        ));
                                    }
                                });
                            });
                        }
                    }
                    if !findings.is_empty() {
                        ui.separator();
                        ui.label(egui::RichText::new("What the run found").strong());
                        for (when, text) in findings.iter().rev().take(12) {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(when);
                                ui.label(text);
                            });
                        }
                    }
                    if !hoist_props.is_empty() {
                        ui.separator();
                        egui::CollapsingHeader::new("Duty cycle: heat over time")
                            .id_salt("duty_cycle")
                            .show(ui, |ui| {
                                duty_cycle_form(ui, &mut duty, &hoist_props);
                            });
                    }
                });
                sim_section(ui, "drive_run", SimSection::Display, true, |ui| {
                    let mut controller = !hide_controller;
                    switch(ui, &mut controller, "Controller line under each row");
                    hide_controller = !controller;
                });
                ui.separator();
                ui.label(egui::RichText::new("Model, not measurement. Not a safety function.").strong());
                let mut model = String::from("Model, not measurement:");
                model.push('\n');
                model.push_str(
                    "\u{2022} The drive is a generic V/f drive (ramps, current limit, trip \
                     levels); its parameters are the ones you enter, not a vendor's.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} The motor is fitted from the plate (equivalent circuit, constant \
                     rotor resistance): it can underestimate the standstill torque of large \
                     deep-bar motors.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} Travel: rolling resistance is one constant (no stiction); the wind \
                     is a uniform speed along the track with one drag coefficient and area; the \
                     travel brake has the delays and torque you enter, and its force is capped \
                     by one wheel-on-rail friction coefficient (no slip dynamics). No skew or \
                     sway of the crane. None of this is a safety function.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} The drive replaces the contactors: its output terminals are not \
                     traced through the drawing, its inputs and mains are.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} Drive hoist: the brake sequence (magnetise, open the brake on \
                     current, close it at a low frequency) is a generic model with your numbers, \
                     not a maker's firmware or parameter set. The motor flux builds with one \
                     time constant; a stuck or missing brake contactor shows as a brake that \
                     never opens.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} Rope (when a floor height is set): one spring and damper between \
                     the drum and the hook, with a stiffness and damping ratio you enter, not a \
                     measured rope. The load is taken up at the floor with a snatch; the model \
                     has no rope stretch history, no sway and no multi-fall reeving.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} Closed-loop winch: an averaged encoder drive (speed loop around a \
                     first order torque loop, current limit, constant power above rated speed). \
                     Torque is proven before the brake opens and held at zero speed; the STO \
                     channels, the encoder signal and the brake contactor are read from the \
                     drawing. Brake timing is entered, not measured; the plausibility check uses \
                     the true shaft speed. Hook movement under 5 mm is not reported; the \
                     start check ends when the hook has moved 20 mm with the command; 50 mm \
                     against the command at the start is reported at once; 20 mm of movement \
                     with the drive off is a brake slip. Not a maker's firmware.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} Two winches on one beam: a rigid beam hanging on two elastic ropes \
                     with the stiffness, damping, rope distance and centre of gravity you enter; \
                     a rope pulls only when taut, so a slack rope is modelled and flagged. The \
                     beam tilts freely (or is guided) at small angles with vertical ropes; rope \
                     sway and swing, drum grooving and the beam's own flex are not modelled. The \
                     synchronisation mode, its gains and the rope rating are entered numbers, not \
                     measurements, and the first winch's up, down and step 2 devices command both \
                     winches. Start rollback, stop travel and brake slip are reported for a \
                     single winch only.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} Rated load and overload: the load is the load cell reading, a number \
                     the drawing or you supply (weight plus the inertia of the hook mass on a rigid \
                     rope); the rated load (SWL) and the cut-out percent are numbers you enter. The \
                     model only inhibits lifting in the simulation (lowering stays allowed). It is \
                     a simulation of the behaviour, not a validated overload protection and no \
                     substitute for a rated capacity limiter to the applicable standard. A hard \
                     acceleration raises the reading, so a lift can cut out a few per cent below the cut-out.",
                );
                model.push('\n');
                model.push_str(
                    "\u{2022} Ground and slack rope (single winch): the ground height and the rope \
                     stiffness are numbers you enter. The rope is rigid while taut, so landing, \
                     slack and the paid-out length are geometry; the snatch peak is only an energy \
                     estimate, m g + v sqrt(k m), not an integrated rope. \"The rope can leave the \
                     drum groove\" only checks that more than half a metre of slack is paid out: \
                     no groove or sheave is modelled. Left out: rope bounce and mass, hook swing, \
                     friction of the hook on the ground, several falls. A slack drum keeps the \
                     inertia it has with the hook hanging.",
                );
                model.push_str("\n\u{2022} Not a safety or compliance statement.");
                super::window_help::add(ui.ctx(), model);
            });
        self.wb.sim_windows.drive_run.duty = duty;
        self.wb.sim_windows.drive_run.hide_controller = hide_controller;
        if flag_click.is_some() {
            self.wb.flags.open = flag_click;
        }
        if !open {
            self.wb.sim_windows.drive_run.open = false;
        }
        if live_toggle {
            self.toggle_live();
        }
        if stop {
            self.wb.sim_windows.drive_run.active = None;
        }
        if start {
            self.start_drive_run();
        }
    }

    /// Builds the loop from the travel axes of the project and checks their bindings.
    pub(super) fn start_drive_run(&mut self) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let (modules, mut notes) = axes_of(project);
        let (hoist_modules, hoist_notes) = drive_hoists_of(project);
        notes.extend(hoist_notes);
        let (winch_modules, winch_notes) = closed_winches_of(project);
        notes.extend(winch_notes);
        let (pair_modules, pair_notes) = closed_pairs_of(project);
        notes.extend(pair_notes);
        if modules.is_empty()
            && hoist_modules.is_empty()
            && winch_modules.is_empty()
            && pair_modules.is_empty()
        {
            notes.push((
                Level::Warning,
                "No axis can run: see the notes above.".into(),
            ));
            self.wb.sim_windows.drive_run.notice = super::sim::flags::set_notes(
                &mut self.wb.flags,
                project,
                super::sim::flags::DRIVE,
                notes,
            );
            return;
        }
        let mut lp = match TravelLoop::new(StepConfig::default()) {
            Ok(lp) => lp,
            Err(why) => {
                self.wb.sim_windows.drive_run.notice = super::sim::flags::set_notes(
                    &mut self.wb.flags,
                    project,
                    super::sim::flags::DRIVE,
                    vec![(Level::Error, why.to_string())],
                );
                return;
            }
        };
        lp.modules = modules;
        let mut hl = match DriveHoistLoop::new(StepConfig::default()) {
            Ok(hl) => hl,
            Err(why) => {
                self.wb.sim_windows.drive_run.notice = super::sim::flags::set_notes(
                    &mut self.wb.flags,
                    project,
                    super::sim::flags::DRIVE,
                    vec![(Level::Error, why.to_string())],
                );
                return;
            }
        };
        hl.modules = hoist_modules;
        let mut cw = match ClWinchLoop::new(StepConfig::default()) {
            Ok(cw) => cw,
            Err(why) => {
                self.wb.sim_windows.drive_run.notice = super::sim::flags::set_notes(
                    &mut self.wb.flags,
                    project,
                    super::sim::flags::DRIVE,
                    vec![(Level::Error, why.to_string())],
                );
                return;
            }
        };
        cw.modules = winch_modules;
        let mut cp = match ClPairLoop::new(StepConfig::default()) {
            Ok(cp) => cp,
            Err(why) => {
                self.wb.sim_windows.drive_run.notice = super::sim::flags::set_notes(
                    &mut self.wb.flags,
                    project,
                    super::sim::flags::DRIVE,
                    vec![(Level::Error, why.to_string())],
                );
                return;
            }
        };
        cp.modules = pair_modules;
        let findings = {
            let circuit = LiveCircuit::new(&mut self.wb.live, project);
            let mut f = lp.check_bindings(&circuit);
            f.extend(hl.check_bindings(&circuit));
            f.extend(cw.check_bindings(&circuit));
            f.extend(cp.check_bindings(&circuit));
            f
        };
        notes.extend(
            findings
                .into_iter()
                .map(|f| (Level::Warning, format!("{}: {}", f.module, f.message))),
        );
        self.wb.sim_windows.drive_run.notice = super::sim::flags::set_notes(
            &mut self.wb.flags,
            project,
            super::sim::flags::DRIVE,
            notes,
        );
        self.wb.sim_windows.drive_run.active = Some(Active {
            lp,
            hl,
            cw,
            cp,
            acc: 0.0,
        });
    }
}

/// The left edge of the Live potentials card: the right strip it docks in, or the card itself
/// when it floats. `None` when neither is shown.
pub(super) fn live_card_left(ctx: &eframe::egui::Context) -> Option<f32> {
    super::panel_dock::right_strip_left(ctx).or_else(|| {
        ctx.memory(|m| m.area_rect(super::panel::id("live_card")))
            .map(|card| card.left())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_for_the_open_window_again_raises_it_and_does_not_close_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
        d.app.toggle_drive_run();
        assert!(d.app.wb.sim_windows.drive_run.open);
        d.app.toggle_drive_run();
        assert!(d.app.wb.sim_windows.drive_run.open, "still open");
        d.frame();
        assert!(!d.app.wb.sim_windows.drive_run.raise, "the raise was taken");
        assert!(d.app.wb.sim_windows.drive_run.open);
    }
    use novo_core::{
        DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId,
        SymbolInstance, SymbolRole,
    };

    fn put(
        tx: &mut novo_core::Tx<'_>,
        page: PageId,
        key: &str,
        y: f64,
        role: SymbolRole,
    ) -> SymbolId {
        let id = tx
            .place_symbol(
                page,
                key,
                Placement::at(Point::new(0.0, y)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                role,
            )
            .unwrap();
        if key.contains("contact") {
            tx.update::<SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])
                .unwrap();
        }
        id
    }

    /// L1 -> button S1 -> limit S9 (NC) -> coil KF -> N; the drive's forward input is KF.
    fn axis(limit_m: Option<f64>) -> (Document, SymbolId) {
        let mut doc = Document::default();
        let (button, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let dev = |d, main| SymbolRole::Device { device: d, main };
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let n = tx.add_potential("N", PotentialKind::Neutral)?;
                let kf = tx.add_device(DeviceTag::product("KF"), "")?;
                let s1 = tx.add_device(DeviceTag::product("S1"), "")?;
                let s9 = tx.add_device(DeviceTag::product("S9"), "")?;
                let m1 = tx.add_device(DeviceTag::product("M1"), "")?;
                let feed = put(
                    tx,
                    page,
                    "t/feed",
                    0.0,
                    SymbolRole::PotentialFeed { potential: l1 },
                );
                let feed_n = put(
                    tx,
                    page,
                    "t/feed",
                    30.0,
                    SymbolRole::PotentialFeed { potential: n },
                );
                let button = put(tx, page, "t/contact/no", 80.0, dev(s1, true));
                let limit = put(tx, page, "t/contact/nc", 90.0, dev(s9, true));
                let coil = put(tx, page, "t/coil", 100.0, dev(kf, true));
                tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(button, 0))?;
                tx.connect(Endpoint::pin(button, 1), Endpoint::pin(limit, 0))?;
                tx.connect(Endpoint::pin(limit, 1), Endpoint::pin(coil, 0))?;
                tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(feed_n, 1))?;
                let m = tx.project().device(m1).map(|d| d.id).unwrap();
                tx.set_property(m, "trav_mass_kg", Some(5000.0.into()))?;
                tx.set_property(
                    m,
                    "trav_in_fwd",
                    Some(DeviceTag::product("KF").to_string().into()),
                )?;
                if let Some(at) = limit_m {
                    tx.set_property(
                        m,
                        "trav_limit_fwd",
                        Some(DeviceTag::product("S9").to_string().into()),
                    )?;
                    tx.set_property(m, "trav_limit_fwd_m", Some(at.into()))?;
                }
                Ok(button)
            })
            .unwrap();
        (doc, button)
    }

    fn run_held(doc: &Document, button: SymbolId, seconds: f64) -> DriveRun {
        let project = doc.project();
        let (modules, notes) = axes_of(project);
        assert!(
            notes.iter().all(|(l, _)| matches!(l, Level::Info)),
            "{notes:?}"
        );
        let mut lp = TravelLoop::new(StepConfig::default()).unwrap();
        lp.modules = modules;
        let mut run = DriveRun {
            active: Some(Active {
                lp,
                hl: DriveHoistLoop::new(StepConfig::default()).unwrap(),
                cw: ClWinchLoop::new(StepConfig::default()).unwrap(),
                cp: ClPairLoop::new(StepConfig::default()).unwrap(),
                acc: 0.0,
            }),
            ..Default::default()
        };
        let mut live = LiveView::default();
        live.on = true;
        live.reset_poles(project);
        live.poles.set_all(project, button, true);
        for _ in 0..(seconds / 0.016) as usize {
            advance(&mut run, &mut live, project, 0.016);
        }
        run
    }

    fn position(run: &DriveRun) -> f64 {
        run.active.as_ref().unwrap().lp.modules[0].position_m()
    }

    #[test]
    fn a_high_control_whose_coil_is_not_pulled_in_is_named() {
        use std::collections::BTreeSet;
        let (doc, _) = axis(None);
        let project = doc.project();
        // The limit switch is the contact that touches the coil.
        let limit = project
            .symbols()
            .find(|s| s.symbol.0.contains("contact/nc"))
            .map(|s| s.id)
            .expect("limit contact");
        let coil = project
            .symbols()
            .find(|s| s.symbol.0.contains("coil"))
            .map(|s| s.id)
            .expect("coil");
        let high = vec![(
            "radio/MAIN".to_owned(),
            vec![novo_sim::pins::PoleRef {
                symbol: limit,
                group: 0,
            }],
        )];
        let mut cache = WaitingCache::default();
        let named = cache.not_pulled(project, &high, &BTreeSet::new());
        assert_eq!(named.len(), 1, "{named:?}");
        assert!(
            named[0].0.contains("KF") && named[0].1 == "radio/MAIN",
            "{named:?}"
        );
        let pulled: BTreeSet<_> = [coil].into_iter().collect();
        assert!(cache.not_pulled(project, &high, &pulled).is_empty());
        assert!(cache.not_pulled(project, &[], &BTreeSet::new()).is_empty());
    }

    /// The card asks every frame while a control is high: on a drawing with thousands of coils the
    /// work is done once, and a frame only looks the coils up.
    #[test]
    fn the_card_works_the_coils_out_once_and_a_frame_only_looks_them_up() {
        use std::collections::BTreeSet;
        let mut doc = Document::default();
        let (button, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let dev = |d, main| SymbolRole::Device { device: d, main };
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let feed = put(
                    tx,
                    page,
                    "t/feed",
                    0.0,
                    SymbolRole::PotentialFeed { potential: l1 },
                );
                let s1 = tx.add_device(DeviceTag::product("S1"), "")?;
                let button = put(tx, page, "t/contact/no", 80.0, dev(s1, true));
                tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(button, 0))?;
                for n in 0..3000 {
                    let k = tx.add_device(DeviceTag::product(format!("K{n}")), "")?;
                    put(tx, page, "t/coil", 100.0 + n as f64, dev(k, true));
                }
                Ok(button)
            })
            .unwrap();
        let project = doc.project();
        let high = vec![(
            "radio/MAIN".to_owned(),
            vec![novo_sim::pins::PoleRef {
                symbol: button,
                group: 0,
            }],
        )];
        let mut cache = WaitingCache::default();
        let none = BTreeSet::new();
        cache.not_pulled(project, &high, &none);
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            cache.not_pulled(project, &high, &none);
        }
        let per_frame = start.elapsed().as_secs_f64() * 1000.0 / 1000.0;
        assert_eq!(
            cache.rebuilds, 1,
            "the same drawing and signals reuse the work"
        );
        // 3000 coils on the drawing; a frame must stay far under a 60 Hz frame (16 ms), debug build too.
        assert!(per_frame < 2.0, "{per_frame:.3} ms per frame");
    }

    #[test]
    fn the_button_in_the_drawing_drives_the_axis() {
        let (doc, button) = axis(None);
        let run = run_held(&doc, button, 20.0);
        // Step 1 is 10 Hz: about 0.15 m/s after the 4 s ramp (5 s at 50 Hz scale).
        assert!(position(&run) > 1.5, "{}", position(&run));
        assert!(reading(&run.active.as_ref().unwrap().lp.modules[0]).contains("Hz"));
    }

    #[test]
    fn an_external_fault_input_on_a_travel_axis_trips_it_and_the_badge_says_so() {
        let (mut doc, button) = axis(None);
        let motor = doc
            .project()
            .devices()
            .find(|d| d.properties.contains_key(travel_spec::TRAVEL_KEY))
            .map(|d| d.id)
            .unwrap();
        doc.transact("External fault", |tx| {
            tx.set_property(
                motor,
                "trav_ext_fault",
                Some(DeviceTag::product("KF").to_string().into()),
            )
        })
        .unwrap();
        let run = run_held(&doc, button, 4.0);
        let module = &run.active.as_ref().unwrap().lp.modules[0];
        assert!(reading(module).contains("tripped"), "{}", reading(module));
        assert!(module.findings().iter().any(|f| matches!(
            f.kind,
            novo_machine::travel_loop::TravelFindingKind::DriveTrip(_)
        )));
    }

    #[test]
    fn a_travel_brake_and_wind_show_in_the_reading_the_status_line_and_the_findings() {
        let (mut doc, button) = axis(None);
        let motor = doc
            .project()
            .devices()
            .find(|d| d.properties.contains_key(travel_spec::TRAVEL_KEY))
            .map(|d| d.id)
            .unwrap();
        doc.transact("Brake and wind", |tx| {
            for (key, value) in [
                ("trav_brake_torque_nm", 15.0),
                ("trav_wind_ms", 8.0),
                ("trav_wind_area_m2", 30.0),
            ] {
                tx.set_property(motor, key, Some(value.into()))?;
            }
            Ok(())
        })
        .unwrap();
        let run = run_held(&doc, button, 12.0);
        let module = &run.active.as_ref().unwrap().lp.modules[0];
        let text = reading(module);
        assert!(text.contains("brake open"), "{text}");
        assert!(!text.contains("wind"), "the badge stays short: {text}");
        assert!(travel_detail(module).contains("wind"));
        let id = module.id.clone();
        let line = run.travel_status(&id).expect("a status line");
        assert!(
            line.contains("pushes with") && line.contains("brake open"),
            "{line}"
        );
        // The wind pushes forward, so the axis runs further than without it.
        assert!(position(&run) > 1.0);
    }

    #[test]
    fn the_end_limits_of_an_axis_become_flags_from_the_axis_start() {
        use novo_view3d::crane::LimitFlag;
        let (doc, _) = axis(Some(1.5));
        let tag = travel_ids(doc.project()).remove(0);
        assert_eq!(travel_limits_of(doc.project(), &tag), vec![(true, 1.5)]);
        let marks = super::super::hoist_3d::travel_marks(Some(doc.project()), Some(&tag), 2.8);
        assert_eq!(marks.len(), 1);
        assert!((marks[0].position_m - 4.3).abs() < 1e-5);
        assert_eq!(marks[0].kind, LimitFlag::Upper);
        // No axis, an unknown axis or an axis without limits has nothing to draw.
        assert!(super::super::hoist_3d::travel_marks(Some(doc.project()), None, 2.8).is_empty());
        assert!(travel_limits_of(doc.project(), "=nowhere").is_empty());
        let (plain, _) = axis(None);
        let tag = travel_ids(plain.project()).remove(0);
        assert!(travel_limits_of(plain.project(), &tag).is_empty());
    }

    #[test]
    fn the_3d_picture_follows_a_travel_axis_and_the_hook_leans_back_when_it_starts() {
        let (doc, button) = axis(None);
        let ids = travel_ids(doc.project());
        assert_eq!(ids.len(), 1, "{ids:?}");
        // Drive the axis by hand, frame by frame, and feed the picture the way the window does.
        let project = doc.project();
        let (modules, _) = axes_of(project);
        let mut lp = TravelLoop::new(StepConfig::default()).unwrap();
        lp.modules = modules;
        let mut run = DriveRun {
            active: Some(Active {
                lp,
                hl: DriveHoistLoop::new(StepConfig::default()).unwrap(),
                cw: ClWinchLoop::new(StepConfig::default()).unwrap(),
                cp: ClPairLoop::new(StepConfig::default()).unwrap(),
                acc: 0.0,
            }),
            ..Default::default()
        };
        let mut live = LiveView::default();
        live.on = true;
        live.reset_poles(project);
        live.poles.set_all(project, button, true);
        let mut picture = super::super::hoist_3d::Hoist3d::default();
        let start = picture.bridge_start_m();
        let mut lean = 0.0_f32;
        let mut last = None;
        for _ in 0..1250 {
            advance(&mut run, &mut live, project, 0.016);
            let t = picture.travel(0.016, [run.travel_of(&ids[0]), None], 4.0);
            lean = lean.min(t.swing_rad[0]);
            // The trolley is not driven: it stays put and its hook does not swing.
            assert_eq!(t.swing_rad[1], 0.0);
            last = Some(t);
        }
        let t = last.unwrap();
        let moved = position(&run);
        assert!(moved > 1.5, "{moved}");
        assert!((f64::from(t.bridge_m) - (f64::from(start) + moved)).abs() < 1e-3);
        // Pulled forward, the hook trails behind: a negative lean, about atan(a/g) for the ramp.
        assert!(lean < -0.001, "{lean}");
        assert!(lean > -0.05, "{lean}");
        assert!(!t.bridge_at_end);
    }

    #[test]
    fn the_drawn_end_limit_stops_the_axis() {
        let (doc, button) = axis(Some(1.0));
        let run = run_held(&doc, button, 30.0);
        let p = position(&run);
        assert!((1.0..1.15).contains(&p), "{p}");
    }

    /// L1 -> S1 -> coil KU (up command); L1 -> KR2 (the drive's brake relay contact, written by
    /// the loop) -> coil KB (brake contactor). Motor M1 is an open-loop drive hoist on KU and KB.
    fn drive_hoist(brake_wired: bool) -> (Document, SymbolId) {
        let mut doc = Document::default();
        let (button, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let dev = |d, main| SymbolRole::Device { device: d, main };
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let n = tx.add_potential("N", PotentialKind::Neutral)?;
                let ku = tx.add_device(DeviceTag::product("KU"), "")?;
                let kb = tx.add_device(DeviceTag::product("KB"), "")?;
                let kr2 = tx.add_device(DeviceTag::product("KR2"), "")?;
                let s1 = tx.add_device(DeviceTag::product("S1"), "")?;
                let m1 = tx.add_device(DeviceTag::product("M1"), "")?;
                let feed = |tx: &mut novo_core::Tx<'_>, y, p| {
                    put(
                        tx,
                        page,
                        "t/feed",
                        y,
                        SymbolRole::PotentialFeed { potential: p },
                    )
                };
                let (f1, f2, f3, f4) = (
                    feed(tx, 0.0, l1),
                    feed(tx, 30.0, n),
                    feed(tx, 200.0, l1),
                    feed(tx, 230.0, n),
                );
                let button = put(tx, page, "t/contact/no", 80.0, dev(s1, true));
                let coil_u = put(tx, page, "t/coil", 100.0, dev(ku, true));
                let relay = put(tx, page, "t/contact/no", 280.0, dev(kr2, true));
                let coil_b = put(tx, page, "t/coil", 300.0, dev(kb, true));
                tx.connect(Endpoint::pin(f1, 1), Endpoint::pin(button, 0))?;
                tx.connect(Endpoint::pin(button, 1), Endpoint::pin(coil_u, 0))?;
                tx.connect(Endpoint::pin(coil_u, 1), Endpoint::pin(f2, 1))?;
                tx.connect(Endpoint::pin(f3, 1), Endpoint::pin(relay, 0))?;
                tx.connect(Endpoint::pin(relay, 1), Endpoint::pin(coil_b, 0))?;
                tx.connect(Endpoint::pin(coil_b, 1), Endpoint::pin(f4, 1))?;
                let m = tx.project().device(m1).map(|d| d.id).unwrap();
                tx.set_property(m, "dh_mass_kg", Some(2000.0.into()))?;
                let tag = |t: &str| Some(DeviceTag::product(t).to_string().into());
                tx.set_property(m, "dh_in_up", tag("KU"))?;
                tx.set_property(m, "dh_brake_relay", tag("KR2"))?;
                if brake_wired {
                    tx.set_property(m, "dh_brake_feed", tag("KB"))?;
                }
                Ok(button)
            })
            .unwrap();
        (doc, button)
    }

    fn run_hoist(doc: &Document, button: SymbolId, seconds: f64) -> DriveRun {
        run_hoist_pressing(doc, &[button], seconds)
    }

    /// The same, with every drawn contact of a pressed device held (a radio button is drawn once
    /// per rung).
    fn run_hoist_pressing(doc: &Document, buttons: &[SymbolId], seconds: f64) -> DriveRun {
        let project = doc.project();
        let (hoists, notes) = drive_hoists_of(project);
        assert!(
            notes.iter().all(|(l, _)| matches!(l, Level::Info)),
            "{notes:?}"
        );
        assert_eq!(hoists.len(), 1);
        let mut hl = DriveHoistLoop::new(StepConfig::default()).unwrap();
        hl.modules = hoists;
        let mut run = DriveRun {
            active: Some(Active {
                lp: TravelLoop::new(StepConfig::default()).unwrap(),
                hl,
                cw: ClWinchLoop::new(StepConfig::default()).unwrap(),
                cp: ClPairLoop::new(StepConfig::default()).unwrap(),
                acc: 0.0,
            }),
            ..Default::default()
        };
        let mut live = LiveView::default();
        live.on = true;
        live.reset_poles(project);
        for button in buttons {
            live.poles.set_all(project, *button, true);
        }
        for _ in 0..(seconds / 0.016) as usize {
            advance(&mut run, &mut live, project, 0.016);
        }
        run
    }

    #[test]
    fn the_drives_brake_relay_in_the_drawing_opens_the_brake_and_the_hook_rises() {
        let (doc, button) = drive_hoist(true);
        let run = run_hoist(&doc, button, 12.0);
        let hl = &run.active.as_ref().unwrap().hl;
        let m = &hl.modules[0];
        assert!(m.height_m() > 0.1, "{}", m.height_m());
        assert!(hoist_reading(m).contains("running"), "{}", hoist_reading(m));
    }

    #[test]
    fn a_floor_under_the_hook_shows_in_the_reading_and_in_the_findings() {
        let (mut doc, button) = drive_hoist(true);
        doc.transact("Floor", |tx| {
            let id = tx
                .project()
                .devices()
                .find(|d| d.tag.to_string() == DeviceTag::product("M1").to_string())
                .map(|d| d.id)
                .unwrap();
            tx.set_property(id, "dh_floor_m", Some(0.0.into()))?;
            Ok(())
        })
        .unwrap();
        let run = run_hoist(&doc, button, 12.0);
        let m = &run.active.as_ref().unwrap().hl.modules[0];
        assert!(m.rope().is_some());
        assert!(
            hoist_reading(m).contains("% of the weight"),
            "{}",
            hoist_reading(m)
        );
        assert!(
            m.findings().iter().any(|f| matches!(
                f.kind,
                novo_machine::drive_hoist_loop::FindingKind::LoadSnatch { .. }
            )),
            "{:?}",
            m.findings()
        );
    }

    #[test]
    fn the_drawn_slow_down_switch_and_final_limit_show_in_the_findings() {
        use novo_machine::drive_hoist_loop::FindingKind;
        let mut doc = Document::default();
        novo_tests::hoist_drive::drive_hoist_with_limits(&mut doc).unwrap();
        let s2: Vec<novo_core::SymbolId> = doc
            .project()
            .symbols()
            .filter(|s| {
                s.device()
                    .and_then(|d| doc.project().device(d))
                    .is_some_and(|d| d.tag.to_string().ends_with("RAD-S2"))
            })
            .map(|s| s.id)
            .collect();
        assert_eq!(s2.len(), 3);
        let run = run_hoist_pressing(&doc, &s2, 25.0);
        let m = &run.active.as_ref().unwrap().hl.modules[0];
        let kinds: Vec<&FindingKind> = m.findings().iter().map(|f| &f.kind).collect();
        assert!(
            kinds
                .iter()
                .any(|k| matches!(k, FindingKind::SlowDownPassed { .. })),
            "{kinds:?}"
        );
        assert!(
            kinds.iter().any(|k| matches!(
                k,
                FindingKind::FinalLimit {
                    slow_speed_m_s: Some(_),
                    ..
                }
            )),
            "{kinds:?}"
        );
        assert!(
            kinds
                .iter()
                .any(|k| matches!(k, FindingKind::LimitOvertravel { .. })),
            "{kinds:?}"
        );
    }

    #[test]
    fn the_reading_shows_the_heat_and_a_duty_cycle_runs_in_the_background() {
        let (doc, button) = drive_hoist(true);
        let run = run_hoist(&doc, button, 6.0);
        let m = &run.active.as_ref().unwrap().hl.modules[0];
        assert!(
            hoist_reading(m).contains("winding +"),
            "{}",
            hoist_reading(m)
        );
        let hoists = hoist_properties(doc.project());
        assert_eq!(hoists.len(), 1);
        let (tag, props) = hoists[0].clone();
        let cycle = DutyCycle {
            travel_m: 0.5,
            step: 3,
            pause_top_s: 0.5,
            pause_bottom_s: 0.5,
            cycles: 1,
            dt_s: 0.005,
            stop_when_hot: false,
        };
        let job = spawn_duty(tag, props, cycle);
        let report = job
            .rx
            .recv_timeout(std::time::Duration::from_secs(120))
            .expect("the job answers")
            .expect("the cycle runs");
        assert_eq!(report.cycles_done, 1);
        assert_eq!(job.progress.load(Ordering::Relaxed), 1);
        assert!(report.peak_winding_rise_k > 0.0);
    }

    #[test]
    fn a_missing_brake_contactor_wire_is_a_binding_finding_not_a_silent_run() {
        let (doc, _) = drive_hoist(false);
        let (hoists, _) = drive_hoists_of(doc.project());
        let mut hl = DriveHoistLoop::new(StepConfig::default()).unwrap();
        hl.modules = hoists;
        let mut live = LiveView::default();
        let circuit = LiveCircuit::new(&mut live, doc.project());
        let found = hl.check_bindings(&circuit);
        assert!(
            found.iter().any(|f| f.message.contains("ideal wiring")),
            "{found:?}"
        );
    }

    /// L1 -> S1 -> coil KU (up). STOA, STOB (the two STO channels) and ENC (the encoder signal
    /// monitor) are coils fed straight from L1; L1 -> KR (the drive's brake relay contact, written
    /// by the loop) -> coil KB (the brake contactor). M1 is a closed-loop winch on all of them.
    fn closed_winch() -> (Document, SymbolId) {
        let mut doc = Document::default();
        let (button, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let dev = |d, main| SymbolRole::Device { device: d, main };
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let n = tx.add_potential("N", PotentialKind::Neutral)?;
                let mut devices = std::collections::BTreeMap::new();
                for t in ["KU", "KB", "KR", "S1", "STOA", "STOB", "ENC", "M1"] {
                    devices.insert(t, tx.add_device(DeviceTag::product(t), "")?);
                }
                let feed = |tx: &mut novo_core::Tx<'_>, y, p| {
                    put(
                        tx,
                        page,
                        "t/feed",
                        y,
                        SymbolRole::PotentialFeed { potential: p },
                    )
                };
                let mut y = 0.0;
                let mut rung =
                    |tx: &mut novo_core::Tx<'_>, contact: Option<(&str, &str)>, coil: &str| {
                        let top = feed(tx, y, l1);
                        let bottom = feed(tx, y + 30.0, n);
                        let c = put(tx, page, "t/coil", y + 100.0, dev(devices[coil], true));
                        let first = match contact {
                            Some((key, tag)) => {
                                let k = put(tx, page, key, y + 80.0, dev(devices[tag], true));
                                tx.connect(Endpoint::pin(top, 1), Endpoint::pin(k, 0))?;
                                tx.connect(Endpoint::pin(k, 1), Endpoint::pin(c, 0))?;
                                Some(k)
                            }
                            None => {
                                tx.connect(Endpoint::pin(top, 1), Endpoint::pin(c, 0))?;
                                None
                            }
                        };
                        tx.connect(Endpoint::pin(c, 1), Endpoint::pin(bottom, 1))?;
                        y += 200.0;
                        Ok::<_, novo_core::ModelError>(first)
                    };
                let button = rung(tx, Some(("t/contact/no", "S1")), "KU")?.unwrap();
                rung(tx, None, "STOA")?;
                rung(tx, None, "STOB")?;
                rung(tx, None, "ENC")?;
                rung(tx, Some(("t/contact/no", "KR")), "KB")?;
                let m = tx.project().device(devices["M1"]).map(|d| d.id).unwrap();
                tx.set_property(m, "cw_mass_kg", Some(2500.0.into()))?;
                for (key, t) in [
                    ("cw_in_up", "KU"),
                    ("cw_sto_a", "STOA"),
                    ("cw_sto_b", "STOB"),
                    ("cw_encoder", "ENC"),
                    ("cw_brake_relay", "KR"),
                    ("cw_brake_feed", "KB"),
                ] {
                    tx.set_property(m, key, Some(DeviceTag::product(t).to_string().into()))?;
                }
                Ok(button)
            })
            .unwrap();
        (doc, button)
    }

    /// The same drawing with a second winch M2 on one beam with M1: STOC, STOD, ENCB and KRB -> KBB
    /// are its STO channels, encoder signal and brake contactor; M1 names M2 as its partner. L1 -> S1 -> coil KU (up). STOA, STOB (the two STO channels) and ENC (the encoder signal
    /// monitor) are coils fed straight from L1; L1 -> KR (the drive's brake relay contact, written
    /// by the loop) -> coil KB (the brake contactor). M1 is a closed-loop winch on all of them.
    fn closed_pair() -> (Document, SymbolId) {
        let mut doc = Document::default();
        let (button, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let dev = |d, main| SymbolRole::Device { device: d, main };
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let n = tx.add_potential("N", PotentialKind::Neutral)?;
                let mut devices = std::collections::BTreeMap::new();
                for t in [
                    "KU", "KB", "KR", "S1", "STOA", "STOB", "ENC", "M1", "STOC", "STOD", "ENCB",
                    "KRB", "KBB", "M2",
                ] {
                    devices.insert(t, tx.add_device(DeviceTag::product(t), "")?);
                }
                let feed = |tx: &mut novo_core::Tx<'_>, y, p| {
                    put(
                        tx,
                        page,
                        "t/feed",
                        y,
                        SymbolRole::PotentialFeed { potential: p },
                    )
                };
                let mut y = 0.0;
                let mut rung =
                    |tx: &mut novo_core::Tx<'_>, contact: Option<(&str, &str)>, coil: &str| {
                        let top = feed(tx, y, l1);
                        let bottom = feed(tx, y + 30.0, n);
                        let c = put(tx, page, "t/coil", y + 100.0, dev(devices[coil], true));
                        let first = match contact {
                            Some((key, tag)) => {
                                let k = put(tx, page, key, y + 80.0, dev(devices[tag], true));
                                tx.connect(Endpoint::pin(top, 1), Endpoint::pin(k, 0))?;
                                tx.connect(Endpoint::pin(k, 1), Endpoint::pin(c, 0))?;
                                Some(k)
                            }
                            None => {
                                tx.connect(Endpoint::pin(top, 1), Endpoint::pin(c, 0))?;
                                None
                            }
                        };
                        tx.connect(Endpoint::pin(c, 1), Endpoint::pin(bottom, 1))?;
                        y += 200.0;
                        Ok::<_, novo_core::ModelError>(first)
                    };
                let button = rung(tx, Some(("t/contact/no", "S1")), "KU")?.unwrap();
                rung(tx, None, "STOA")?;
                rung(tx, None, "STOB")?;
                rung(tx, None, "ENC")?;
                rung(tx, Some(("t/contact/no", "KR")), "KB")?;
                rung(tx, None, "STOC")?;
                rung(tx, None, "STOD")?;
                rung(tx, None, "ENCB")?;
                rung(tx, Some(("t/contact/no", "KRB")), "KBB")?;
                let m = tx.project().device(devices["M1"]).map(|d| d.id).unwrap();
                tx.set_property(m, "cw_mass_kg", Some(2500.0.into()))?;
                for (key, t) in [
                    ("cw_in_up", "KU"),
                    ("cw_sto_a", "STOA"),
                    ("cw_sto_b", "STOB"),
                    ("cw_encoder", "ENC"),
                    ("cw_brake_relay", "KR"),
                    ("cw_brake_feed", "KB"),
                ] {
                    tx.set_property(m, key, Some(DeviceTag::product(t).to_string().into()))?;
                }
                let m2 = tx.project().device(devices["M2"]).map(|d| d.id).unwrap();
                tx.set_property(m2, "cw_mass_kg", Some(2500.0.into()))?;
                for (key, t) in [
                    ("cw_sto_a", "STOC"),
                    ("cw_sto_b", "STOD"),
                    ("cw_encoder", "ENCB"),
                    ("cw_brake_relay", "KRB"),
                    ("cw_brake_feed", "KBB"),
                ] {
                    tx.set_property(m2, key, Some(DeviceTag::product(t).to_string().into()))?;
                }
                tx.set_property(
                    m,
                    "cw_pair_partner",
                    Some(DeviceTag::product("M2").to_string().into()),
                )?;
                tx.set_property(m, "cw_beam_mass_kg", Some(5000.0.into()))?;
                tx.set_property(m, "cw_beam_length_m", Some(2.0.into()))?;
                tx.set_property(m, "cw_pair_max_error_m", Some(0.0.into()))?;
                Ok(button)
            })
            .unwrap();
        (doc, button)
    }

    fn pair_run(doc: &Document) -> (DriveRun, LiveView) {
        let project = doc.project();
        let (winches, _) = closed_winches_of(project);
        assert!(winches.is_empty(), "pair members are not single winches");
        let (pairs, notes) = closed_pairs_of(project);
        assert!(
            notes.iter().all(|(l, _)| matches!(l, Level::Info)),
            "{notes:?}"
        );
        assert_eq!(pairs.len(), 1);
        let mut cp = ClPairLoop::new(StepConfig::default()).unwrap();
        cp.modules = pairs;
        let run = DriveRun {
            active: Some(Active {
                lp: TravelLoop::new(StepConfig::default()).unwrap(),
                hl: DriveHoistLoop::new(StepConfig::default()).unwrap(),
                cw: ClWinchLoop::new(StepConfig::default()).unwrap(),
                cp,
                acc: 0.0,
            }),
            ..Default::default()
        };
        let mut live = LiveView::default();
        live.on = true;
        live.reset_poles(project);
        (run, live)
    }

    fn pair(run: &DriveRun) -> &ClPairModule {
        &run.active.as_ref().unwrap().cp.modules[0]
    }

    fn winch_run(doc: &Document) -> (DriveRun, LiveView) {
        let project = doc.project();
        let (winches, notes) = closed_winches_of(project);
        assert!(
            notes.iter().all(|(l, _)| matches!(l, Level::Info)),
            "{notes:?}"
        );
        assert_eq!(winches.len(), 1);
        let mut cw = ClWinchLoop::new(StepConfig::default()).unwrap();
        cw.modules = winches;
        let run = DriveRun {
            active: Some(Active {
                lp: TravelLoop::new(StepConfig::default()).unwrap(),
                hl: DriveHoistLoop::new(StepConfig::default()).unwrap(),
                cw,
                cp: ClPairLoop::new(StepConfig::default()).unwrap(),
                acc: 0.0,
            }),
            ..Default::default()
        };
        let mut live = LiveView::default();
        live.on = true;
        live.reset_poles(project);
        (run, live)
    }

    fn seconds(run: &mut DriveRun, live: &mut LiveView, project: &Project, s: f64) {
        for _ in 0..(s / 0.016) as usize {
            advance(run, live, project, 0.016);
        }
    }

    fn winch(run: &DriveRun) -> &ClWinchModule {
        &run.active.as_ref().unwrap().cw.modules[0]
    }

    fn tag_of(t: &str) -> String {
        DeviceTag::product(t).to_string()
    }

    #[test]
    fn the_button_in_the_drawing_lifts_two_winches_on_one_beam() {
        let (doc, button) = closed_pair();
        let project = doc.project();
        let (mut run, mut live) = pair_run(&doc);
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 8.0);
        let m = pair(&run);
        assert!(m.height_m() > 0.3, "{}", m.height_m());
        assert!(m.snapshot().unwrap().tilt_deg.abs() < 0.3);
        assert!(m.findings().is_empty(), "{:?}", m.findings());
        let rows = pair_readings(m);
        assert_eq!(rows.len(), 3);
        assert!(rows[1].1.contains("running"), "{rows:?}");
        assert!(rows[2].1.contains("running"), "{rows:?}");
    }

    #[test]
    fn an_open_sto_coil_of_the_second_winch_trips_only_that_winch_and_the_link_stops_the_pair() {
        use novo_machine::cl_pair_loop::ClPairFindingKind;
        let (doc, button) = closed_pair();
        let project = doc.project();
        let (mut run, mut live) = pair_run(&doc);
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 4.0);
        live.defects.inject(novo_sim::inject::Defect::CoilOpen {
            device: tag_of("STOC"),
        });
        seconds(&mut run, &mut live, project, 3.0);
        let f = pair(&run).findings();
        assert!(
            f.iter().any(|f| matches!(
                f.kind,
                ClPairFindingKind::Trip {
                    winch: 1,
                    fault: novo_drive::closed_loop::ClFault::StoDiscrepancy
                }
            )),
            "{f:?}"
        );
        assert!(
            !f.iter()
                .any(|f| matches!(f.kind, ClPairFindingKind::Trip { winch: 0, .. })),
            "{f:?}"
        );
        assert!(pair(&run).snapshot().unwrap().winches[0].shaft_rpm.abs() < 1.0);
    }

    #[test]
    fn a_lost_encoder_signal_of_the_second_winch_is_named() {
        use novo_machine::cl_pair_loop::ClPairFindingKind;
        let (doc, button) = closed_pair();
        let project = doc.project();
        let (mut run, mut live) = pair_run(&doc);
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 4.0);
        live.defects.inject(novo_sim::inject::Defect::CoilOpen {
            device: tag_of("ENCB"),
        });
        seconds(&mut run, &mut live, project, 2.0);
        let f = pair(&run).findings();
        assert!(
            f.iter()
                .any(|f| matches!(f.kind, ClPairFindingKind::EncoderSignalLost { winch: 1 })),
            "{f:?}"
        );
    }

    #[test]
    fn the_button_in_the_drawing_lifts_the_closed_loop_winch_through_its_brake_contactor() {
        let (doc, button) = closed_winch();
        let project = doc.project();
        let (mut run, mut live) = winch_run(&doc);
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 8.0);
        let m = winch(&run);
        assert!(m.height_m() > 0.3, "{}", m.height_m());
        assert!(winch_reading(m).contains("running"), "{}", winch_reading(m));
        assert!(m.findings().is_empty(), "{:?}", m.findings());
    }

    #[test]
    fn the_3d_picture_follows_the_winch_of_the_run() {
        use super::super::hoist_3d::{winch_line, winch_state_of};
        let (doc, button) = closed_winch();
        let project = doc.project();
        let (mut run, mut live) = winch_run(&doc);
        assert_eq!(run.winch_ids().len(), 1);
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 8.0);
        let m = run.winch_at(0).unwrap();
        let state = winch_state_of(m, 3.0, 2.0);
        assert!(
            (f64::from(state.hook_m) - m.height_m()).abs() < 1e-4,
            "{}",
            state.hook_m
        );
        assert!(state.hook_m > 0.3);
        assert!(!state.warning);
        let line = winch_line(m);
        assert!(line.contains("rising"), "{line}");
        assert!(run.winch_at(1).is_none());
    }

    #[test]
    fn an_open_sto_channel_coil_trips_the_discrepancy_and_stops_the_winch() {
        let (doc, button) = closed_winch();
        let project = doc.project();
        let (mut run, mut live) = winch_run(&doc);
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 4.0);
        live.defects.inject(novo_sim::inject::Defect::CoilOpen {
            device: tag_of("STOA"),
        });
        seconds(&mut run, &mut live, project, 3.0);
        let m = winch(&run);
        assert!(
            m.findings().iter().any(|f| matches!(
                f.kind,
                novo_machine::cl_winch_loop::ClFindingKind::Trip(
                    novo_drive::closed_loop::ClFault::StoDiscrepancy
                )
            )),
            "{:?}",
            m.findings()
        );
        assert!(m.snapshot().unwrap().shaft_rpm.abs() < 1.0);
    }

    #[test]
    fn a_lost_encoder_signal_device_is_found_and_trips_the_drive() {
        let (doc, button) = closed_winch();
        let project = doc.project();
        let (mut run, mut live) = winch_run(&doc);
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 4.0);
        live.defects.inject(novo_sim::inject::Defect::CoilOpen {
            device: tag_of("ENC"),
        });
        seconds(&mut run, &mut live, project, 3.0);
        let f = winch(&run).findings();
        assert!(
            f.iter().any(|f| matches!(
                f.kind,
                novo_machine::cl_winch_loop::ClFindingKind::EncoderSignalLost
            )),
            "{f:?}"
        );
        assert!(
            f.iter()
                .any(|f| matches!(f.kind, novo_machine::cl_winch_loop::ClFindingKind::Trip(_))),
            "{f:?}"
        );
    }

    #[test]
    fn a_brake_contactor_with_an_open_coil_keeps_the_hook_down() {
        let (doc, button) = closed_winch();
        let project = doc.project();
        let (mut run, mut live) = winch_run(&doc);
        live.defects.inject(novo_sim::inject::Defect::CoilOpen {
            device: tag_of("KB"),
        });
        live.poles.set_all(project, button, true);
        seconds(&mut run, &mut live, project, 6.0);
        assert!(
            winch(&run).height_m().abs() < 0.01,
            "{}",
            winch(&run).height_m()
        );
    }

    #[test]
    fn a_released_button_leaves_the_axis_at_rest() {
        let (doc, _) = axis(None);
        let (modules, _) = axes_of(doc.project());
        assert_eq!(modules.len(), 1);
        assert_eq!(modules[0].position_m(), 0.0);
    }

    #[test]
    fn a_badge_of_a_motor_at_the_page_edge_stays_on_the_canvas() {
        let canvas = egui::Rect::from_min_max(egui::pos2(100.0, 50.0), egui::pos2(900.0, 700.0));
        let size = egui::vec2(180.0, 14.0);
        // Centred under a motor in the middle: unchanged.
        let mid = badge_pos(canvas, egui::pos2(500.0, 300.0), 20.0, size);
        assert_eq!(mid.x, 500.0 - 90.0);
        // A motor at the left edge: the box (6 points of margin each side) starts inside.
        let left = badge_pos(canvas, egui::pos2(110.0, 300.0), 20.0, size);
        assert!(left.x - 6.0 >= canvas.left(), "{left:?}");
        // A motor at the right edge.
        let right = badge_pos(canvas, egui::pos2(895.0, 300.0), 20.0, size);
        assert!(right.x + size.x + 6.0 <= canvas.right(), "{right:?}");
        // A badge wider than the canvas starts at the left edge instead of panicking.
        let wide = badge_pos(
            canvas,
            egui::pos2(500.0, 300.0),
            20.0,
            egui::vec2(2000.0, 14.0),
        );
        assert!(wide.x - 6.0 >= canvas.left(), "{wide:?}");
    }
}
