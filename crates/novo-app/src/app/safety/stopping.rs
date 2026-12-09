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
    installed_mm: f64,
    coding: Coding,
    lock: Lock,
    unlock_delay_s: f64,
    standstill: bool,
    defeat_easy: bool,
    series: u32,
    inside: bool,
    restart: bool,
    two_channels: bool,
    feedback: bool,
    gravity: bool,
    brake_on_safety: bool,
    high: bool,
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
            installed_mm: 1500.0,
            coding: Coding::High,
            lock: Lock::SpringLocked,
            unlock_delay_s: 2.0,
            standstill: false,
            defeat_easy: false,
            series: 1,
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
        let stop = run.stop_time_s.unwrap_or(60.0);
        out.push((
            !run.runaway,
            format!(
                "Run-down: {stop:.2} s, travel {:.0} mm{}",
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
            out.push((
                margin >= 0.0,
                format!(
                    "{}; installed {:.0} mm: {}",
                    d.formula,
                    self.installed_mm,
                    if margin >= 0.0 {
                        format!("{margin:.0} mm to spare")
                    } else {
                        format!("{:.0} mm too close", -margin)
                    }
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

fn num(ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    ui.add(NumberField::new(v).range(range).decimals(4));
}

pub(super) fn section(ui: &mut egui::Ui, s: &mut StopInputs, copy: &mut Option<String>) {
    widgets::collapsing_section(
        ui,
        "safe_stopping",
        "Safe distance and safe stop (estimate)",
        "",
        false,
        |ui| {
            ui.horizontal(|ui| {
                ui.label("Drive stop");
                let mut i = usize::from(s.function == Function::Ss1);
                if widgets::segmented(ui, &mut i, &["STO", "SS1"]) {
                    s.function = if i == 1 { Function::Ss1 } else { Function::Sto };
                }
                if s.function == Function::Ss1 {
                    num(ui, "Ramp s", &mut s.ramp_s, 0.05..=60.0);
                }
            });
            ui.horizontal_wrapped(|ui| {
                num(ui, "Inertia kg m2", &mut s.axis.inertia_kg_m2, 1e-6..=1e5);
                num(ui, "Speed rad/s", &mut s.axis.speed_rad_s, 0.0..=1e4);
                num(ui, "Friction Nm", &mut s.axis.friction_nm, 0.0..=1e5);
                num(ui, "Load assist Nm", &mut s.axis.assist_nm, -1e5..=1e5);
                num(ui, "Brake Nm", &mut s.axis.brake_nm, 0.0..=1e5);
                num(ui, "Brake delay s", &mut s.axis.brake_delay_s, 0.0..=10.0);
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
                num(ui, "Sensor ms", &mut s.sensor_ms, 0.0..=5000.0);
                num(ui, "Logic ms", &mut s.logic_ms, 0.0..=5000.0);
                num(ui, "Output ms", &mut s.output_ms, 0.0..=5000.0);
                num(ui, "Brake wear %", &mut s.wear_percent, 0.0..=200.0);
                num(ui, "Installed mm", &mut s.installed_mm, 0.0..=20_000.0);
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
                    num(ui, "Unlock delay s", &mut s.unlock_delay_s, 0.0..=600.0);
                    ui.checkbox(&mut s.standstill, "Standstill release");
                    ui.checkbox(&mut s.defeat_easy, "Easy to defeat");
                    ui.checkbox(&mut s.inside, "Person can stay inside");
                    ui.checkbox(&mut s.restart, "Close restarts");
                    ui.label("In series");
                    novo_theme::kit::integer_field(ui, &mut s.series, "", 1..=64);
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut s.two_channels, "Two channels");
                ui.checkbox(&mut s.feedback, "STO feedback");
                ui.checkbox(&mut s.gravity, "Load moves when off");
                ui.checkbox(&mut s.brake_on_safety, "Brake on safety function");
                ui.checkbox(&mut s.high, "PL d or better");
            });
            let palette = crate::theme::ui_palette();
            for (ok, line) in s.lines() {
                ui.colored_label(if ok { palette.success } else { palette.error }, line);
            }
            ui.weak(format!(
                "Coefficients and rules are planning values, confirm them in licensed editions. {}",
                novo_safety::DISCLAIMER
            ));
            if ui.button("Copy as text").clicked() {
                *copy = Some(
                    s.lines()
                        .into_iter()
                        .map(|(_, l)| l)
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
        },
    );
}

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
