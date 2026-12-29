//! Energy estimate: kWh per year of the motors, the standby draw of the devices that state one,
//! reactive power, and the drive against throttle comparison for a pump or fan.
//!
//! Everything here is a model, and the sheet says which input is stated and which is typical:
//! a figure the drawing does not state is the typical value for the size and is marked so.
//! No standard table is used; the physics is input power = shaft power over efficiency, energy =
//! power times hours, and the cube law with a static head share for a pump.
//!
//! | Where | Key | Meaning |
//! | --- | --- | --- |
//! | Motor | `power_kw` | shaft power at the plate (as the single-line diagram reads it) |
//! | Motor | `efficiency_pct` | efficiency at the plate load, typical for the size when missing |
//! | Motor | `power_factor` | power factor at the plate load, typical for the size when missing |
//! | Motor | `load_profile` | `hours@percent` steps, for example `4000@100, 2000@60`: hours per year at that share of the plate power |
//! | Any device | `standby_w` | power drawn while the machine is stopped, W (device or its part) |
//! | Project | `energy.price_per_kwh` | price of a kWh, in the project's currency |
//! | Project | `energy.idle_hours` | hours per year the machine is stopped; 8760 minus the profile hours when missing |
//!
//! Part-load model: the losses of the motor at its plate load are `Pn (1/eta - 1)`; 30 % of them
//! are taken as fixed (iron and friction) and 70 % as growing with the square of the load. At the
//! plate load the model gives the plate efficiency exactly. It is a planning model, not a test
//! report of the motor.

use novo_core::{DeviceId, Project};

use crate::calc::starter::{typical_cos_phi, typical_efficiency};
use crate::calc_checks::{device_number, number};

/// Hours in a year of continuous time.
pub const HOURS_PER_YEAR: f64 = 8760.0;
/// Device key: the load profile text.
pub const LOAD_PROFILE: &str = "load_profile";
/// Device key: efficiency at the plate load, percent.
pub const EFFICIENCY_PCT: &str = "efficiency_pct";
/// Device key: power factor at the plate load.
pub const POWER_FACTOR: &str = "power_factor";
/// Device key: power drawn at standby, W.
pub const STANDBY_W: &str = "standby_w";
/// Project key: price of one kWh.
pub const PRICE_PER_KWH: &str = "energy.price_per_kwh";
/// Project key: hours per year the machine is stopped.
pub const IDLE_HOURS: &str = "energy.idle_hours";
/// Share of the plate losses that stay fixed at any load.
pub const FIXED_LOSS_SHARE: f64 = 0.30;

/// One line of a load profile: hours per year at a share of the plate power.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub hours: f64,
    /// 1.0 is the plate power.
    pub load: f64,
}

/// Reads `4000@100, 2000@60` (commas or semicolons between steps, a comma as decimal sign is
/// not accepted here). The hours may not total more than a year.
pub fn parse_profile(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for part in text.split([',', ';']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if part.matches('@').count() > 1 {
            return Err(format!(
                "\"{part}\" holds more than one step: put a comma between the steps, \
                 as in 4000@100, 2000@60"
            ));
        }
        let (h, l) = part.split_once('@').ok_or_else(|| {
            format!("\"{part}\" is not a step: write hours@percent, for example 4000@100")
        })?;
        let hours: f64 = h
            .trim()
            .trim_end_matches('h')
            .trim()
            .parse()
            .map_err(|_| format!("\"{}\" is not a number of hours", h.trim()))?;
        let pct: f64 = l
            .trim()
            .trim_end_matches('%')
            .trim()
            .parse()
            .map_err(|_| format!("\"{}\" is not a percentage", l.trim()))?;
        if !(hours.is_finite() && hours > 0.0) {
            return Err(format!("hours must be above 0, not {h}"));
        }
        if !(pct.is_finite() && pct > 0.0 && pct <= 150.0) {
            return Err(format!("the load must be between 0 and 150 %, not {l}"));
        }
        steps.push(Step {
            hours,
            load: pct / 100.0,
        });
    }
    if steps.is_empty() {
        return Err("no steps: write hours@percent, for example 4000@100".to_owned());
    }
    let total: f64 = steps.iter().map(|s| s.hours).sum();
    if total > HOURS_PER_YEAR + 1e-9 {
        return Err(format!(
            "the steps add up to {total} h, a year has {HOURS_PER_YEAR} h"
        ));
    }
    Ok(steps)
}

/// Input power in kW of a motor of `shaft_kw` at plate efficiency `eta`, running at `load`
/// (share of the plate power), with the part-load model of the module doc.
pub fn input_kw(shaft_kw: f64, eta: f64, load: f64) -> f64 {
    let rated_loss = shaft_kw * (1.0 / eta - 1.0);
    shaft_kw * load + rated_loss * (FIXED_LOSS_SHARE + (1.0 - FIXED_LOSS_SHARE) * load * load)
}

/// One motor of the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct MotorEnergy {
    pub device: DeviceId,
    pub tag: String,
    pub shaft_kw: f64,
    pub efficiency: f64,
    pub efficiency_stated: bool,
    pub power_factor: f64,
    pub power_factor_stated: bool,
    pub profile: Vec<Step>,
    /// Why the profile text could not be read, when it could not.
    pub profile_error: Option<String>,
    /// Input power at the plate load, kW.
    pub input_kw: f64,
    pub run_hours: f64,
    pub run_kwh: f64,
    /// Apparent power at the plate load, kVA, and its reactive part, kvar.
    pub kva: f64,
    pub kvar: f64,
}

/// A device that states a standby power.
#[derive(Debug, Clone, PartialEq)]
pub struct Standby {
    pub device: DeviceId,
    pub tag: String,
    pub watts: f64,
    pub kwh: f64,
}

/// The estimate for a project.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EnergySheet {
    pub motors: Vec<MotorEnergy>,
    pub standby: Vec<Standby>,
    /// Hours per year the machine is stopped and whether the project states them.
    pub idle_hours: f64,
    pub idle_stated: bool,
    pub price_per_kwh: Option<f64>,
}

impl EnergySheet {
    pub fn run_kwh(&self) -> f64 {
        self.motors
            .iter()
            .map(|m| m.run_kwh)
            .fold(0.0, |a, b| a + b)
    }
    pub fn standby_kwh(&self) -> f64 {
        self.standby.iter().map(|s| s.kwh).fold(0.0, |a, b| a + b)
    }
    pub fn total_kwh(&self) -> f64 {
        self.run_kwh() + self.standby_kwh()
    }
    pub fn cost(&self) -> Option<f64> {
        self.price_per_kwh.map(|p| p * self.total_kwh())
    }
    /// Plate-load totals: kW in, kvar and kVA (the loads add as complex power, the worst case
    /// of every motor at its plate load at once).
    pub fn plate_totals(&self) -> (f64, f64, f64) {
        let p: f64 = self.motors.iter().map(|m| m.input_kw).sum();
        let q: f64 = self.motors.iter().map(|m| m.kvar).sum();
        (p, q, (p * p + q * q).sqrt())
    }
    /// Share of the total of one figure, percent.
    pub fn share(&self, kwh: f64) -> f64 {
        let t = self.total_kwh();
        if t > 0.0 { 100.0 * kwh / t } else { 0.0 }
    }
}

/// Reads the sheet from the drawing.
pub fn energy_sheet(project: &Project) -> EnergySheet {
    let props = &project.info().properties;
    let idle_state = number(props, IDLE_HOURS).filter(|h| (0.0..=HOURS_PER_YEAR).contains(h));
    let mut sheet = EnergySheet {
        price_per_kwh: number(props, PRICE_PER_KWH).filter(|p| *p >= 0.0),
        idle_stated: idle_state.is_some(),
        ..EnergySheet::default()
    };
    for d in project.devices() {
        if !d.tag.letter_code().starts_with('M') {
            continue;
        }
        let Some(kw) = device_number(project, d.id, "power_kw")
            .or_else(|| device_number(project, d.id, "power_w").map(|w| w / 1000.0))
            .filter(|k| *k > 0.0)
        else {
            continue;
        };
        let stated_eta = device_number(project, d.id, EFFICIENCY_PCT)
            .filter(|e| *e > 0.0 && *e <= 100.0)
            .map(|e| e / 100.0);
        let stated_pf =
            device_number(project, d.id, POWER_FACTOR).filter(|p| *p > 0.0 && *p <= 1.0);
        let efficiency = stated_eta.unwrap_or_else(|| typical_efficiency(kw));
        let power_factor = stated_pf.unwrap_or_else(|| typical_cos_phi(kw));
        let profile_text = crate::calc_checks::device_text(project, d.id, LOAD_PROFILE);
        let (profile, profile_error) = match profile_text {
            Some(t) => match parse_profile(&t) {
                Ok(p) => (p, None),
                Err(e) => (Vec::new(), Some(e)),
            },
            None => (Vec::new(), None),
        };
        let run_hours: f64 = profile.iter().map(|s| s.hours).sum();
        let run_kwh = profile
            .iter()
            .map(|s| s.hours * input_kw(kw, efficiency, s.load))
            .sum();
        let p_in = input_kw(kw, efficiency, 1.0);
        let kva = p_in / power_factor;
        let kvar = (kva * kva - p_in * p_in).max(0.0).sqrt();
        sheet.motors.push(MotorEnergy {
            device: d.id,
            tag: d.tag.to_string(),
            shaft_kw: kw,
            efficiency,
            efficiency_stated: stated_eta.is_some(),
            power_factor,
            power_factor_stated: stated_pf.is_some(),
            profile,
            profile_error,
            input_kw: p_in,
            run_hours,
            run_kwh,
            kva,
            kvar,
        });
    }
    let longest = sheet
        .motors
        .iter()
        .map(|m| m.run_hours)
        .fold(0.0_f64, f64::max);
    sheet.idle_hours = idle_state.unwrap_or(HOURS_PER_YEAR - longest);
    for d in project.devices() {
        if let Some(w) = device_number(project, d.id, STANDBY_W).filter(|w| *w > 0.0) {
            sheet.standby.push(Standby {
                device: d.id,
                tag: d.tag.to_string(),
                watts: w,
                kwh: w * sheet.idle_hours / 1000.0,
            });
        }
    }
    sheet
}

/// Reactive power in kvar a capacitor bank must give to lift `p_kw` from `from_pf` to `to_pf`.
pub fn correction_kvar(p_kw: f64, from_pf: f64, to_pf: f64) -> f64 {
    let t = |pf: f64| (1.0 - pf * pf).max(0.0).sqrt() / pf;
    (p_kw * (t(from_pf) - t(to_pf))).max(0.0)
}

/// Shut-off head of the pump curve in the throttle model, as a multiple of the rated head. The
/// curve is `H = 1.2 - 0.2 q^2`, one at the rated flow.
pub const SHUTOFF_HEAD: f64 = 1.2;

/// Shaft power of a pump at flow share `q`, as a share of its plate power, throttled at fixed
/// speed (constant pump efficiency).
pub fn throttle_shaft(q: f64) -> f64 {
    q * (SHUTOFF_HEAD - (SHUTOFF_HEAD - 1.0) * q * q)
}

/// The same pump on a speed control: `static_head` is the share of the rated head that does not
/// fall with the flow (0 gives the cube law).
pub fn speed_shaft(q: f64, static_head: f64) -> f64 {
    q * (static_head + (1.0 - static_head) * q * q)
}

/// Result of the drive against throttle comparison, kWh per year.
#[derive(Debug, Clone, PartialEq)]
pub struct DriveCase {
    pub throttle_kwh: f64,
    pub drive_kwh: f64,
}

impl DriveCase {
    pub fn saving_kwh(&self) -> f64 {
        self.throttle_kwh - self.drive_kwh
    }
}

/// Throttled valve against a drive for a motor of `shaft_kw` and plate efficiency `eta`, over a
/// profile whose `load` is the flow share. The drive adds `drive_loss` (share of its output).
pub fn drive_case(
    shaft_kw: f64,
    eta: f64,
    profile: &[Step],
    static_head: f64,
    drive_loss: f64,
) -> DriveCase {
    let mut throttle = 0.0;
    let mut drive = 0.0;
    for s in profile {
        throttle += s.hours * input_kw(shaft_kw, eta, throttle_shaft(s.load));
        drive += s.hours
            * input_kw(shaft_kw, eta, speed_shaft(s.load, static_head))
            * (1.0 + drive_loss);
    }
    DriveCase {
        throttle_kwh: throttle,
        drive_kwh: drive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    #[test]
    fn plate_load_gives_the_plate_efficiency() {
        close(input_kw(2.2, 0.865, 1.0), 2.2 / 0.865);
        close(input_kw(11.0, 0.9, 1.0), 11.0 / 0.9);
    }

    #[test]
    fn part_load_efficiency_falls_below_half_load() {
        let eta = |x: f64| 2.2 * x / input_kw(2.2, 0.865, x);
        assert!(eta(0.75) > 0.85);
        assert!(eta(0.25) < eta(0.5));
        assert!(eta(0.1) < 0.70);
    }

    #[test]
    fn profile_reads_and_refuses() {
        let p = parse_profile("4000@100, 2000 h @ 60%").unwrap();
        assert_eq!(p.len(), 2);
        close(p[1].load, 0.6);
        assert!(parse_profile("").is_err());
        assert!(parse_profile("4000").is_err());
        assert!(parse_profile("9000@100").is_err());
        assert!(parse_profile("100@200").is_err());
        assert!(parse_profile("a@50").is_err());
        let why = parse_profile("1000@100 2000@70").unwrap_err();
        assert!(why.contains("put a comma between the steps"), "{why}");
    }

    #[test]
    fn the_lesson_case_is_ten_thousand_kwh() {
        // 2.2 kW motor, 86.5 % at the plate, 4000 h at the plate load: 2.2/0.865 * 4000.
        let kwh = 4000.0 * input_kw(2.2, 0.865, 1.0);
        assert!((kwh - 10_173.0).abs() < 1.0, "{kwh}");
    }

    #[test]
    fn correction_to_unity_power_is_the_reactive_power() {
        let p = 10.0;
        let kvar = correction_kvar(p, 0.8, 1.0);
        close(kvar, 7.5);
        close(correction_kvar(p, 0.95, 0.9), 0.0);
    }

    #[test]
    fn speed_control_without_static_head_is_the_cube_law() {
        for q in [0.2, 0.5, 0.8, 1.0] {
            close(speed_shaft(q, 0.0), q * q * q);
        }
        close(throttle_shaft(1.0), 1.0);
        close(speed_shaft(1.0, 0.4), 1.0);
    }

    #[test]
    fn a_drive_saves_at_part_flow_and_not_at_full_flow() {
        let full = [Step {
            hours: 1000.0,
            load: 1.0,
        }];
        let c = drive_case(5.5, 0.9, &full, 0.2, 0.03);
        // Full flow: both run at the plate power, the drive only adds its loss.
        assert!(c.saving_kwh() < 0.0);
        close(c.drive_kwh / c.throttle_kwh, 1.03);
        let half = [Step {
            hours: 4000.0,
            load: 0.5,
        }];
        let c = drive_case(5.5, 0.9, &half, 0.2, 0.03);
        assert!(c.saving_kwh() > 0.0);
        // Hand check, motor part-load at q=0.5: throttled shaft 0.575, drive shaft 0.2.
        let t = 4000.0 * input_kw(5.5, 0.9, 0.575);
        let d = 4000.0 * input_kw(5.5, 0.9, 0.2) * 1.03;
        close(c.throttle_kwh, t);
        close(c.drive_kwh, d);
    }
}
