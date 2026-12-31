//! "Safe distance and safe stop" section of the Safety window: the stop time
//! of a drive axis (STO or SS1, with brake), the safe distance of a light
//! curtain or guard from it, the interlock checks and the drive wiring checks.
//! Everything is a planning estimate; see the engine's own notes.

use eframe::egui;
use novo_safety::distance::{self, Detection, ResponseTimes};
use novo_safety::interlock::{self, Coding, InterlockFacts, Lock};
use novo_safety::safestop::{self, Axis, DriveSafetyFacts, SafeStop};
use novo_theme::kit::NumberField;
use novo_theme::widgets;
use serde::{Deserialize, Serialize};

use super::stopping_sim::{self, HoistRun, Measured};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Function {
    Sto,
    Ss1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Device {
    Curtain,
    Guard,
}

/// Inputs of the section (kept while the window is open).
#[derive(Debug, Clone)]
pub(in crate::app) struct StopInputs {
    function: Function,
    ramp_s: f64,
    axis: Axis,
    device: Device,
    capability_mm: f64,
    sensor_ms: f64,
    logic_ms: f64,
    output_ms: f64,
    wear_percent: f64,
    /// Where the Wear % field was drawn last, for the lesson anchor.
    pub(in crate::app) wear_rect: Option<egui::Rect>,
    pub(in crate::app) installed_mm: f64,
    coding: Coding,
    lock: Lock,
    unlock_delay_s: f64,
    standstill: bool,
    defeat_easy: bool,
    pub(in crate::app) series: u32,
    /// Drive simulation: the hoist the stop time is measured on.
    hoist: HoistInput,
    /// Take the stop time from the last drive simulation run.
    use_sim: bool,
    measured: Option<Measured>,
    /// The hoist and stop type the run was made for; a later change makes the run stale.
    measured_key: Option<[f64; 6]>,
    inside: bool,
    restart: bool,
    two_channels: bool,
    feedback: bool,
    gravity: bool,
    brake_on_safety: bool,
    high: bool,
}

/// The user's numbers for the drive simulation run.
#[derive(Debug, Clone, Copy, PartialEq)]
struct HoistInput {
    mass_kg: f64,
    speed_rpm: f64,
    lowering: bool,
    brake_nm: f64,
    brake_delay_s: f64,
}

impl Default for HoistInput {
    fn default() -> Self {
        HoistInput {
            mass_kg: 2500.0,
            speed_rpm: 600.0,
            lowering: false,
            brake_nm: 400.0,
            brake_delay_s: 0.2,
        }
    }
}

impl Default for StopInputs {
    fn default() -> Self {
        StopInputs {
            function: Function::Ss1,
            ramp_s: 1.0,
            axis: Axis {
                inertia_kg_m2: 0.05,
                speed_rad_s: 150.0,
                friction_nm: 0.5,
                assist_nm: 0.0,
                brake_nm: 10.0,
                brake_delay_s: 0.08,
                drive_brake_nm: 15.0,
                mm_per_rad: 2.0,
            },
            device: Device::Curtain,
            capability_mm: 30.0,
            sensor_ms: 20.0,
            logic_ms: 20.0,
            output_ms: 60.0,
            wear_percent: 20.0,
            wear_rect: None,
            installed_mm: 2500.0,
            coding: Coding::High,
            lock: Lock::SpringLocked,
            unlock_delay_s: 2.0,
            standstill: false,
            defeat_easy: false,
            series: 1,
            hoist: HoistInput::default(),
            use_sim: false,
            measured: None,
            measured_key: None,
            inside: false,
            restart: false,
            two_channels: true,
            feedback: true,
            gravity: false,
            brake_on_safety: true,
            high: true,
        }
    }
}

impl StopInputs {
    fn function(&self) -> SafeStop {
        match self.function {
            Function::Sto => SafeStop::Sto,
            Function::Ss1 => SafeStop::Ss1 {
                ramp_s: self.ramp_s.max(0.01),
                max_time_s: (self.ramp_s * 3.0).max(0.1),
            },
        }
    }

    /// The report as plain lines (also used by "Copy as text" and the tests).
    pub(super) fn lines(&self) -> Vec<(bool, String)> {
        let mut out = Vec::new();
        let Some(run) = safestop::simulate(&self.axis, self.function()) else {
            out.push((false, "the axis data is not usable".to_owned()));
            return out;
        };
        let model_stop = run.stop_time_s.unwrap_or(60.0);
        out.push((
            !run.runaway,
            format!(
                "Run-down: {model_stop:.2} s, travel {:.0} mm{}",
                run.travel_mm,
                if run.runaway {
                    ", the load runs away"
                } else {
                    ""
                }
            ),
        ));
        for f in &run.findings {
            out.push((false, f.clone()));
        }
        let stale = self.measured.is_some() && self.live().is_none();
        if stale && self.use_sim {
            out.push((
                false,
                "The drive simulation is out of date: the hoist or the stop type changed since the last run. Press Run again; the distance below uses the model."
                    .to_owned(),
            ));
        }
        let stop = match (self.live(), self.use_sim) {
            (Some(m), true) => {
                out.push((
                    !m.runaway,
                    format!(
                        "Drive simulation: stop {:.2} s, hook travel {:.0} mm{} (model, used below)",
                        m.stop_s,
                        m.travel_mm,
                        if m.runaway {
                            ", the load runs away"
                        } else {
                            ""
                        }
                    ),
                ));
                m.stop_s
            }
            _ => model_stop,
        };
        let times = ResponseTimes {
            sensor_s: self.sensor_ms / 1000.0,
            logic_s: self.logic_ms / 1000.0,
            output_s: self.output_ms / 1000.0,
            machine_stop_s: stop,
            wear_margin: self.wear_percent / 100.0,
        };
        let detection = match self.device {
            Device::Curtain => Detection::Curtain {
                capability_mm: self.capability_mm,
            },
            Device::Guard => Detection::Guard,
        };
        if let Some(d) = distance::safe_distance(&times, detection) {
            let margin = distance::distance_margin_mm(&d, self.installed_mm);
            // A distance from a model that is out of date, or that cannot hold the load, must not
            // be shown as spare room (ledger CHW-190).
            let doubt = if stale && self.use_sim {
                Some("the drive simulation is out of date, press Run")
            } else if self.live().is_some_and(|m| m.runaway) {
                Some("the drive simulation says the load runs away")
            } else {
                None
            };
            out.push((
                margin >= 0.0 && doubt.is_none(),
                format!(
                    "{}; installed {:.0} mm: {}{}",
                    d.formula,
                    self.installed_mm,
                    if margin >= 0.0 {
                        format!("{margin:.0} mm to spare")
                    } else {
                        format!("{:.0} mm too close", -margin)
                    },
                    doubt.map_or(String::new(), |why| format!(" (not valid: {why})")),
                ),
            ));
            out.extend(d.warnings.into_iter().map(|w| (true, w)));
        } else {
            out.push((false, "the distance inputs are not usable".to_owned()));
        }
        if self.device == Device::Guard {
            let facts = InterlockFacts {
                coding: self.coding,
                lock: self.lock,
                stop_time_s: stop * (1.0 + self.wear_percent / 100.0),
                hazard_distance_mm: self.installed_mm,
                unlock_delay_s: self.unlock_delay_s,
                standstill_monitored: self.standstill,
                defeat_easy: self.defeat_easy,
                series_count: self.series,
                high_integrity: self.high,
                two_channels: self.two_channels,
                person_can_stay_inside: self.inside,
                restart_on_close: self.restart,
                ..Default::default()
            };
            for f in interlock::check_interlock(&facts) {
                out.push((
                    f.severity == interlock::Severity::Info,
                    format!("Interlock: {}", f.message),
                ));
            }
        }
        let drive = DriveSafetyFacts {
            two_channels: self.two_channels,
            feedback_wired: self.feedback,
            sto_response_ms: Some(self.output_ms),
            enable_only: false,
            claims_category: if self.function == Function::Sto { 0 } else { 1 },
            gravity_load: self.gravity,
            brake_on_safety: self.brake_on_safety,
            high_integrity: self.high,
            sls_limit: None,
            setup_speed: None,
        };
        out.extend(
            safestop::check_safe_stop(&drive)
                .into_iter()
                .map(|m| (false, format!("Drive: {m}"))),
        );
        out
    }
}

fn num(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> egui::Rect {
    // A pair is a group that does not wrap by itself: start a new line when it would not fit.
    let text = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    super::functions::wrap_before(ui, text.size().x + 135.0);
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(NumberField::new(v).range(range).decimals(4)).rect
    })
    .inner
}

impl StopInputs {
    /// The inputs the drive simulation runs on, to tell a run that is still current.
    fn run_key(&self) -> [f64; 6] {
        [
            self.hoist.mass_kg,
            self.hoist.speed_rpm,
            f64::from(u8::from(self.hoist.lowering)),
            self.hoist.brake_nm,
            self.hoist.brake_delay_s,
            f64::from(u8::from(self.function == Function::Sto)),
        ]
    }

    /// The last run while it still matches the hoist and the stop type. A run kept from a
    /// project saved before the key existed has none and is taken as current.
    fn live(&self) -> Option<&Measured> {
        match (&self.measured, self.measured_key) {
            (Some(m), Some(k)) if k == self.run_key() => Some(m),
            (Some(m), None) => Some(m),
            _ => None,
        }
    }

    /// Whether the Wear % input reads `percent`.
    pub(super) fn wear_is(&self, percent: f64) -> bool {
        (self.wear_percent - percent).abs() < 0.001
    }
}

pub(super) fn section(
    ui: &mut egui::Ui,
    s: &mut StopInputs,
    copy: &mut Option<String>,
    anchors: &mut Vec<(&'static str, egui::Rect, &'static str)>,
) {
    widgets::section_label(ui, "Safe distance and safe stop (estimate)");
    // After a run the inputs fold, so Run and the result stay in view in a docked window.
    let live = s.live().is_some();
    let fold = if live { "safe_stop_ran" } else { "safe_stop" };
    novo_theme::kit::sim_section(ui, fold, novo_theme::kit::SimSection::Setup, !live, |ui| {
        let drive_stop = ui.horizontal_wrapped(|ui| {
            ui.label("Drive stop");
            let mut i = usize::from(s.function == Function::Ss1);
            if widgets::segmented(ui, &mut i, &["STO", "SS1"]) {
                s.function = if i == 1 { Function::Ss1 } else { Function::Sto };
            }
            if s.function == Function::Ss1 {
                num(ui, "Ramp s", &mut s.ramp_s, 0.05..=60.0);
            }
        });
        anchors.push((
            "safety.stop.function",
            drive_stop.response.rect,
            "Drive stop",
        ));
        // Each label and field is kept together and the row wraps between pairs (see `num`):
        // a row of three pairs clipped on the right in a docked pane ("Friction Nm",
        // "Brake delay s", "Output ms").
        ui.horizontal_wrapped(|ui| {
            num(ui, "Inertia kg m2", &mut s.axis.inertia_kg_m2, 1e-6..=1e5);
            num(ui, "Speed rad/s", &mut s.axis.speed_rad_s, 0.0..=1e4);
            num(ui, "Friction Nm", &mut s.axis.friction_nm, 0.0..=1e5);
        });
        ui.horizontal_wrapped(|ui| {
            num(ui, "Load assist Nm", &mut s.axis.assist_nm, -1e5..=1e5);
            num(ui, "Brake Nm", &mut s.axis.brake_nm, 0.0..=1e5);
            num(ui, "Brake delay s", &mut s.axis.brake_delay_s, 0.0..=10.0);
        });
        ui.horizontal_wrapped(|ui| {
            num(ui, "Drive brake Nm", &mut s.axis.drive_brake_nm, 0.0..=1e5);
            num(ui, "mm per rad", &mut s.axis.mm_per_rad, 0.0..=1e4);
        });
        ui.horizontal_wrapped(|ui| {
            let mut i = usize::from(s.device == Device::Guard);
            if widgets::segmented(ui, &mut i, &["Light curtain", "Guard door"]) {
                s.device = if i == 1 {
                    Device::Guard
                } else {
                    Device::Curtain
                };
            }
            if s.device == Device::Curtain {
                num(ui, "Detection mm", &mut s.capability_mm, 1.0..=500.0);
            }
            num(ui, "Installed mm", &mut s.installed_mm, 0.0..=20_000.0);
        });
        ui.horizontal_wrapped(|ui| {
            num(ui, "Sensor ms", &mut s.sensor_ms, 0.0..=5000.0);
            num(ui, "Logic ms", &mut s.logic_ms, 0.0..=5000.0);
            num(ui, "Output ms", &mut s.output_ms, 0.0..=5000.0);
            s.wear_rect = Some(num(ui, "Wear %", &mut s.wear_percent, 0.0..=200.0));
        });
        if s.device == Device::Guard {
            ui.horizontal_wrapped(|ui| {
                let mut i = s.coding as usize;
                if widgets::segmented(ui, &mut i, &["Low", "Medium", "High"]) {
                    s.coding = [Coding::Low, Coding::Medium, Coding::High][i];
                }
                let mut l = match s.lock {
                    Lock::None => 0,
                    Lock::SpringLocked => 1,
                    Lock::PowerLocked => 2,
                };
                if widgets::segmented(ui, &mut l, &["No lock", "Spring lock", "Power lock"]) {
                    s.lock = [Lock::None, Lock::SpringLocked, Lock::PowerLocked][l];
                }
            });
            num(ui, "Unlock delay s", &mut s.unlock_delay_s, 0.0..=600.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut s.standstill, "Standstill release");
                ui.checkbox(&mut s.defeat_easy, "Easy to defeat");
                ui.checkbox(&mut s.inside, "Person can stay inside");
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut s.restart, "Close restarts");
                ui.label("In series");
                novo_theme::kit::integer_field(ui, &mut s.series, "", 1..=64);
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.two_channels, "Two channels");
            ui.checkbox(&mut s.feedback, "STO feedback");
            ui.checkbox(&mut s.gravity, "Load moves when off");
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.brake_on_safety, "Brake on safety function");
            ui.checkbox(&mut s.high, "PL d or better");
        });
        ui.weak("Drive simulation (crane hoist)");
        ui.horizontal_wrapped(|ui| {
            num(ui, "Load kg", &mut s.hoist.mass_kg, 1.0..=1e6);
            num(ui, "Speed rpm", &mut s.hoist.speed_rpm, 1.0..=1400.0);
            num(ui, "Hoist brake Nm", &mut s.hoist.brake_nm, 0.0..=1e6);
        });
        ui.horizontal_wrapped(|ui| {
            num(
                ui,
                "Hoist brake delay s",
                &mut s.hoist.brake_delay_s,
                0.0..=10.0,
            );
            ui.checkbox(&mut s.hoist.lowering, "Lowering");
        });
    });
    novo_theme::kit::sim_section(ui, fold, novo_theme::kit::SimSection::Run, true, |ui| {
        let out =
            novo_theme::kit::sim_run_bar(ui, "Run", None, None, novo_theme::kit::SimRunState::Idle);
        if out.run {
            s.measured = stopping_sim::measure(&HoistRun {
                mass_kg: s.hoist.mass_kg,
                speed_rpm: s.hoist.speed_rpm,
                lowering: s.hoist.lowering,
                brake_nm: s.hoist.brake_nm,
                brake_delay_s: s.hoist.brake_delay_s,
                sto: s.function == Function::Sto,
            });
            s.use_sim = s.measured.is_some();
            s.measured_key = s.measured.is_some().then(|| s.run_key());
        }
    });
    novo_theme::kit::sim_section(ui, fold, novo_theme::kit::SimSection::Result, true, |ui| {
        let palette = crate::theme::ui_palette();
        let mut shown = egui::Rect::NOTHING;
        for (ok, line) in s.lines() {
            let color = if ok { palette.success } else { palette.error };
            shown = shown.union(ui.colored_label(color, line).rect);
        }
        anchors.push(("safety.stop.result", shown, "Result of the safe stop"));
        ui.weak("Planning values: confirm in licensed editions");
        if ui.button("Copy as text").clicked() {
            *copy = Some(
                s.lines()
                    .into_iter()
                    .map(|(_, l)| l)
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    });
    novo_theme::kit::sim_section(ui, fold, novo_theme::kit::SimSection::Display, true, |ui| {
        let (live, stale) = (
            s.live().is_some(),
            s.measured.is_some() && s.live().is_none(),
        );
        ui.add_enabled_ui(live, |ui| {
            novo_theme::kit::switch(ui, &mut s.use_sim, "Use for the distance");
        });
        if stale {
            ui.weak("The hoist or the stop type changed since the last run: press Run again.");
        } else if !live {
            ui.weak("Needs a drive simulation run first: press Run above.");
        }
    });
}

#[cfg(test)]
mod alu303_claims_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_axis_gets_a_safe_distance_with_a_verdict() {
        let s = StopInputs::default();
        let lines = s.lines();
        assert!(lines[0].1.starts_with("Run-down:"), "{lines:?}");
        assert!(
            lines.iter().any(|(_, l)| l.starts_with("S = ")),
            "{lines:?}"
        );
    }

    #[test]
    fn a_door_too_close_with_a_slow_stop_says_so() {
        let mut s = StopInputs {
            device: Device::Guard,
            function: Function::Sto,
            lock: Lock::None,
            installed_mm: 300.0,
            ..StopInputs::default()
        };
        s.axis.brake_nm = 0.0;
        let lines = s.lines();
        assert!(
            lines.iter().any(|(ok, l)| !ok && l.contains("too close")),
            "{lines:?}"
        );
        assert!(
            lines.iter().any(|(_, l)| l.contains("add guard locking")),
            "{lines:?}"
        );
    }
}

/// Project property holding the section's inputs (JSON text).
pub(in crate::app) const STOPPING_KEY: &str = "safety.stopping";

/// Stored form: plain numbers and short codes, so it stays readable when the
/// engine types change. Unknown or unreadable values fall back to defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    function: String,
    ramp_s: f64,
    inertia: f64,
    speed: f64,
    friction: f64,
    assist: f64,
    brake: f64,
    brake_delay: f64,
    drive_brake: f64,
    mm_per_rad: f64,
    device: String,
    capability_mm: f64,
    sensor_ms: f64,
    logic_ms: f64,
    output_ms: f64,
    wear_percent: f64,
    installed_mm: f64,
    coding: String,
    lock: String,
    unlock_delay_s: f64,
    flags: Vec<String>,
    series: u32,
    hoist_mass: f64,
    hoist_rpm: f64,
    hoist_lowering: bool,
    hoist_brake: f64,
    hoist_delay: f64,
    use_sim: bool,
    measured: Option<(f64, f64, bool)>,
    measured_key: Option<Vec<f64>>,
}

impl Default for Stored {
    fn default() -> Self {
        StopInputs::default().to_stored()
    }
}

impl StopInputs {
    fn flags(&self) -> [(&'static str, bool); 9] {
        [
            ("standstill", self.standstill),
            ("defeat_easy", self.defeat_easy),
            ("inside", self.inside),
            ("restart", self.restart),
            ("two_channels", self.two_channels),
            ("feedback", self.feedback),
            ("gravity", self.gravity),
            ("brake_on_safety", self.brake_on_safety),
            ("high", self.high),
        ]
    }

    fn to_stored(&self) -> Stored {
        Stored {
            function: if self.function == Function::Sto {
                "sto"
            } else {
                "ss1"
            }
            .into(),
            ramp_s: self.ramp_s,
            inertia: self.axis.inertia_kg_m2,
            speed: self.axis.speed_rad_s,
            friction: self.axis.friction_nm,
            assist: self.axis.assist_nm,
            brake: self.axis.brake_nm,
            brake_delay: self.axis.brake_delay_s,
            drive_brake: self.axis.drive_brake_nm,
            mm_per_rad: self.axis.mm_per_rad,
            device: if self.device == Device::Guard {
                "guard"
            } else {
                "curtain"
            }
            .into(),
            capability_mm: self.capability_mm,
            sensor_ms: self.sensor_ms,
            logic_ms: self.logic_ms,
            output_ms: self.output_ms,
            wear_percent: self.wear_percent,
            installed_mm: self.installed_mm,
            coding: match self.coding {
                Coding::Low => "low",
                Coding::Medium => "medium",
                Coding::High => "high",
            }
            .into(),
            lock: match self.lock {
                Lock::None => "none",
                Lock::SpringLocked => "spring",
                Lock::PowerLocked => "power",
            }
            .into(),
            unlock_delay_s: self.unlock_delay_s,
            flags: self
                .flags()
                .iter()
                .filter(|(_, on)| *on)
                .map(|(n, _)| (*n).to_owned())
                .collect(),
            series: self.series,
            hoist_mass: self.hoist.mass_kg,
            hoist_rpm: self.hoist.speed_rpm,
            hoist_lowering: self.hoist.lowering,
            hoist_brake: self.hoist.brake_nm,
            hoist_delay: self.hoist.brake_delay_s,
            use_sim: self.use_sim,
            measured: self
                .measured
                .as_ref()
                .map(|m| (m.stop_s, m.travel_mm, m.runaway)),
            measured_key: self.measured_key.map(|k| k.to_vec()),
        }
    }

    fn from_stored(s: &Stored) -> Self {
        let on = |n: &str| s.flags.iter().any(|f| f == n);
        let fin =
            |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        let d = StopInputs::default();
        StopInputs {
            function: if s.function == "sto" {
                Function::Sto
            } else {
                Function::Ss1
            },
            ramp_s: fin(s.ramp_s, 0.05, 60.0, d.ramp_s),
            axis: Axis {
                inertia_kg_m2: fin(s.inertia, 1e-6, 1e5, d.axis.inertia_kg_m2),
                speed_rad_s: fin(s.speed, 0.0, 1e4, d.axis.speed_rad_s),
                friction_nm: fin(s.friction, 0.0, 1e5, d.axis.friction_nm),
                assist_nm: fin(s.assist, -1e5, 1e5, d.axis.assist_nm),
                brake_nm: fin(s.brake, 0.0, 1e5, d.axis.brake_nm),
                brake_delay_s: fin(s.brake_delay, 0.0, 10.0, d.axis.brake_delay_s),
                drive_brake_nm: fin(s.drive_brake, 0.0, 1e5, d.axis.drive_brake_nm),
                mm_per_rad: fin(s.mm_per_rad, 0.0, 1e4, d.axis.mm_per_rad),
            },
            device: if s.device == "guard" {
                Device::Guard
            } else {
                Device::Curtain
            },
            capability_mm: fin(s.capability_mm, 1.0, 500.0, d.capability_mm),
            sensor_ms: fin(s.sensor_ms, 0.0, 5000.0, d.sensor_ms),
            logic_ms: fin(s.logic_ms, 0.0, 5000.0, d.logic_ms),
            output_ms: fin(s.output_ms, 0.0, 5000.0, d.output_ms),
            wear_percent: fin(s.wear_percent, 0.0, 200.0, d.wear_percent),
            wear_rect: None,
            installed_mm: fin(s.installed_mm, 0.0, 20_000.0, d.installed_mm),
            coding: match s.coding.as_str() {
                "low" => Coding::Low,
                "medium" => Coding::Medium,
                _ => Coding::High,
            },
            lock: match s.lock.as_str() {
                "none" => Lock::None,
                "power" => Lock::PowerLocked,
                _ => Lock::SpringLocked,
            },
            unlock_delay_s: fin(s.unlock_delay_s, 0.0, 600.0, d.unlock_delay_s),
            standstill: on("standstill"),
            defeat_easy: on("defeat_easy"),
            series: s.series.clamp(1, 64),
            hoist: HoistInput {
                mass_kg: fin(s.hoist_mass, 1.0, 1e6, d.hoist.mass_kg),
                speed_rpm: fin(s.hoist_rpm, 1.0, 1400.0, d.hoist.speed_rpm),
                lowering: s.hoist_lowering,
                brake_nm: fin(s.hoist_brake, 0.0, 1e6, d.hoist.brake_nm),
                brake_delay_s: fin(s.hoist_delay, 0.0, 10.0, d.hoist.brake_delay_s),
            },
            use_sim: s.use_sim,
            measured: s.measured.and_then(|(t, d, r)| {
                (t.is_finite() && d.is_finite() && t >= 0.0).then_some(Measured {
                    stop_s: t,
                    travel_mm: d,
                    runaway: r,
                })
            }),
            measured_key: s
                .measured_key
                .as_ref()
                .and_then(|k| <[f64; 6]>::try_from(k.as_slice()).ok())
                .filter(|k| k.iter().all(|v| v.is_finite())),
            inside: on("inside"),
            restart: on("restart"),
            two_channels: on("two_channels"),
            feedback: on("feedback"),
            gravity: on("gravity"),
            brake_on_safety: on("brake_on_safety"),
            high: on("high"),
        }
    }

    /// The stored form, or `None` while the inputs equal the defaults.
    pub(super) fn encode(&self) -> Option<novo_core::Value> {
        let now = self.to_stored();
        if now == StopInputs::default().to_stored() {
            return None;
        }
        serde_json::to_string(&now).ok().map(novo_core::Value::Text)
    }

    fn held(project: &novo_core::Project) -> Stored {
        match project.info().properties.get(STOPPING_KEY) {
            Some(novo_core::Value::Text(t)) => serde_json::from_str(t).unwrap_or_default(),
            _ => Stored::default(),
        }
    }

    /// Replaces the inputs with the ones stored in the project.
    pub(super) fn load(&mut self, project: &novo_core::Project) {
        *self = StopInputs::from_stored(&Self::held(project));
    }

    /// Whether the inputs differ from what the project holds.
    pub(super) fn differs(&self, project: &novo_core::Project) -> bool {
        self.to_stored() != Self::held(project)
    }
}

#[cfg(test)]
mod store_tests {
    use super::*;

    #[test]
    fn inputs_survive_the_stored_form() {
        let mut s = StopInputs {
            function: Function::Sto,
            device: Device::Guard,
            lock: Lock::PowerLocked,
            coding: Coding::Low,
            series: 3,
            gravity: true,
            high: false,
            ..StopInputs::default()
        };
        s.axis.assist_nm = -4.0;
        let back = StopInputs::from_stored(&s.to_stored());
        assert_eq!(back.to_stored(), s.to_stored());
        assert_eq!(back.function, Function::Sto);
        assert!(back.gravity && !back.high);
        assert!(StopInputs::default().encode().is_none());
        assert!(s.encode().is_some());
    }

    #[test]
    fn unreadable_values_fall_back_to_defaults() {
        let bad: Stored = serde_json::from_str(r#"{"speed": 1e99, "coding": "x"}"#).unwrap();
        let s = StopInputs::from_stored(&bad);
        assert_eq!(s.axis.speed_rad_s, 1e4);
        assert_eq!(s.coding, Coding::High);
    }

    #[test]
    fn a_drive_simulation_stop_time_replaces_the_model_and_is_kept() {
        let mut s = StopInputs::default();
        let model_line = s
            .lines()
            .into_iter()
            .find(|(_, l)| l.starts_with("S = "))
            .unwrap()
            .1;
        s.measured = Some(Measured {
            stop_s: 3.0,
            travel_mm: 900.0,
            runaway: false,
        });
        s.use_sim = true;
        let lines = s.lines();
        assert!(
            lines
                .iter()
                .any(|(_, l)| l.starts_with("Drive simulation: stop 3.00 s")),
            "{lines:?}"
        );
        let sim_line = lines
            .iter()
            .find(|(_, l)| l.starts_with("S = "))
            .unwrap()
            .1
            .clone();
        assert_ne!(model_line, sim_line);
        let back = StopInputs::from_stored(&s.to_stored());
        assert_eq!(back.measured, s.measured);
        assert!(back.use_sim);
        s.use_sim = false;
        assert!(
            !s.lines()
                .iter()
                .any(|(_, l)| l.starts_with("Drive simulation"))
        );
    }

    #[test]
    fn a_drive_simulation_run_goes_stale_when_the_hoist_or_stop_type_changes() {
        // Ledger B7-1224: changing the load after a Run kept the old stop time, in green.
        let mut s = StopInputs::default();
        s.measured = Some(Measured {
            stop_s: 0.2,
            travel_mm: 44.0,
            runaway: false,
        });
        s.measured_key = Some(s.run_key());
        s.use_sim = true;
        let used = |s: &StopInputs| {
            s.lines()
                .iter()
                .any(|(_, l)| l.starts_with("Drive simulation: stop"))
        };
        assert!(used(&s), "a run that still matches is used");
        s.hoist.mass_kg = 8000.0;
        assert!(!used(&s), "a heavier load makes the run stale");
        assert!(
            s.lines()
                .iter()
                .any(|(ok, l)| !ok && l.starts_with("The drive simulation is out of date")),
            "{:?}",
            s.lines()
        );
        s.hoist.mass_kg = StopInputs::default().hoist.mass_kg;
        assert!(
            used(&s),
            "putting the load back makes the run current again"
        );
        s.function = if s.function == Function::Sto {
            Function::Ss1
        } else {
            Function::Sto
        };
        assert!(!used(&s), "the other stop type makes the run stale");
        let back = StopInputs::from_stored(&s.to_stored());
        assert_eq!(back.measured_key, s.measured_key);
    }

    #[test]
    fn the_distance_is_not_green_while_the_drive_simulation_is_out_of_date_or_runs_away() {
        // Ledger CHW-190: at 8000 kg the run says the load runs away, yet the line below it
        // kept saying "292 mm to spare" in green.
        let mut s = StopInputs::default();
        s.hoist.mass_kg = 8000.0;
        s.measured = stopping_sim::measure(&stopping_sim::HoistRun {
            mass_kg: s.hoist.mass_kg,
            speed_rpm: s.hoist.speed_rpm,
            lowering: s.hoist.lowering,
            brake_nm: s.hoist.brake_nm,
            brake_delay_s: s.hoist.brake_delay_s,
            sto: s.function == Function::Sto,
        });
        s.measured_key = Some(s.run_key());
        let run = s.measured.clone().expect("a run");
        assert!(run.runaway, "8000 kg on the 400 Nm brake runs away");
        let dist = |s: &StopInputs| {
            s.lines()
                .into_iter()
                .find(|(_, l)| l.starts_with("S = "))
                .expect("a distance line")
        };
        // Run says runaway, the model does not use it: the model distance is not shown green.
        s.use_sim = false;
        s.installed_mm = 100_000.0;
        let (ok, line) = dist(&s);
        assert!(
            !ok && line.contains("not valid") && line.contains("runs away"),
            "{line}"
        );
        // Stale: the load is changed after the run and the run is in use.
        s.use_sim = true;
        s.measured = Some(Measured {
            runaway: false,
            ..run
        });
        s.hoist.mass_kg = 100.0;
        let (ok, line) = dist(&s);
        assert!(!ok && line.contains("out of date"), "{line}");
        // Current and no runaway: green again.
        s.hoist.mass_kg = 8000.0;
        let (ok, line) = dist(&s);
        assert!(ok && !line.contains("not valid"), "{line}");
    }
}
