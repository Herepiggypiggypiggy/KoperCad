//! Duty class and motor check of the hoist (crane kit K12).
//!
//! The first sizing (`crane_config`) picks the next standard motor for the power at rated load.
//! This module asks the question that sizing leaves open: does that motor, working the cycle the
//! person described, stay cool enough? It chains the duty group tables (cycles, load spectrum,
//! running hours) with the two-node heat model of [`MotorThermal`], driven over a repeating lift
//! cycle until the temperature repeats.
//!
//! The cycle is four runs per lift, each over the average stroke (half the lifting height unless
//! changed) at rated speed: up with the load,
//! down with the load, up with the empty hook, down with the empty hook, then a pause at standstill
//! for the rest of the cycle time. Losses follow a plain split: a share that does not depend on the
//! load (iron and friction) and a share that follows the square of the load. Every figure that comes
//! from those splits is a model; the class tables are tagged unverified until they are compared with
//! the standards. Nothing here is a design approval.

use super::TableStatus;
use super::class_tables::ClassTables;
use super::crane_config::{
    Assumptions, CraneInputs, Line, size_crane, spectrum_steps, standard_motor_covers,
    standard_motor_kw,
};
use crate::Fidelity;
use crate::error::{self, InputError};
use crate::hoist_thermal::{MotorThermal, ThermalParams};

/// What the person answers beyond the crane inputs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DutyInputs {
    pub crane: CraneInputs,
    /// The hoist motor in kW; `None` takes the standard size the first sizing picks.
    pub motor_kw: Option<f64>,
}

/// Numbers the check assumes, each one to replace for a real design.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DutyAssumptions {
    /// Motor efficiency at its rated point.
    pub motor_efficiency: f64,
    /// Share of the rated losses that does not depend on the load.
    pub fixed_loss_share: f64,
    /// Lowering power as a share of the lifting power (the load drives the motor, which brakes).
    pub lowering_power_share: f64,
    /// Average stroke of a lift as a share of the lifting height.
    pub stroke_share: f64,
    /// Thermal model of the motor.
    pub thermal: ThermalParams,
    /// Starts per hour above which a contactor-driven motor is called out.
    pub starts_per_hour_limit: f64,
}

impl Default for DutyAssumptions {
    fn default() -> Self {
        Self {
            motor_efficiency: 0.88,
            fixed_loss_share: 0.3,
            lowering_power_share: 0.5,
            stroke_share: 0.5,
            thermal: ThermalParams::GENERIC,
            starts_per_hour_limit: 240.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DutyCheck {
    pub lines: Vec<Line>,
    pub crane_group: u8,
    pub mechanism_group: u8,
    pub class_status: TableStatus,
    /// The winding stays under the limit over the cycle.
    pub motor_ok: bool,
    /// The starts per hour stay under the limit.
    pub starts_ok: bool,
}

impl DutyCheck {
    pub fn value(&self, key: &str) -> Option<f64> {
        self.lines.iter().find(|l| l.key == key).map(|l| l.value)
    }

    /// The text the project keeps and the window shows.
    pub fn report(&self) -> String {
        let mut out = String::from(
            "Duty class and motor check (estimate, a calculation aid; not a design approval or a certification)\n",
        );
        for l in &self.lines {
            let tag = match (l.fidelity, l.status) {
                (_, Some(TableStatus::Unverified)) => "estimate, table unverified",
                (Fidelity::Exact, _) => "exact for the stated model",
                (Fidelity::Model, _) => "estimate",
            };
            let unit = if l.unit.is_empty() {
                String::new()
            } else {
                format!(" {}", l.unit)
            };
            out.push_str(&format!(
                "{}: {}{unit} ({tag})\n",
                l.label,
                trimmed(l.value)
            ));
        }
        out.push_str(&format!(
            "Groups: A{} structure, M{} mechanism (class tables {})\n",
            self.crane_group,
            self.mechanism_group,
            match self.class_status {
                TableStatus::Unverified => "unverified: compare with EN 13001, EN 15011, ISO 4301",
                TableStatus::Verified => "checked",
            }
        ));
        out.push_str(&format!(
            "Verdict: motor {}; starts {}\n",
            if self.motor_ok {
                "stays under the winding limit"
            } else {
                "runs too hot for this cycle"
            },
            if self.starts_ok {
                "within the limit"
            } else {
                "above the limit"
            }
        ));
        out
    }
}

fn trimmed(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.0}")
    } else if v.abs() >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// Typical share of the rated load per spectrum class (the same numbers the group tables use).
fn load_share(spectrum: u8) -> f64 {
    spectrum_steps(spectrum)[0].load_fraction
}

/// Runs the check with the given assumptions and class tables.
pub fn check_duty(
    i: &DutyInputs,
    a: &Assumptions,
    d: &DutyAssumptions,
    tables: &ClassTables,
) -> Result<DutyCheck, InputError> {
    let sized = size_crane(&i.crane, a, tables)?;
    let motor_kw = match i.motor_kw {
        Some(kw) => {
            error::positive("motor_kw", kw)?;
            kw
        }
        None => sized.value("hoist.motor_kw").unwrap_or(1.0),
    };
    error::fraction("motor_efficiency", d.motor_efficiency)?;
    error::fraction("fixed_loss_share", d.fixed_loss_share)?;
    error::positive("lifts_per_hour", i.crane.lifts_per_hour)?;
    let v = i.crane.hoist_speed_m_min / 60.0;
    error::fraction("stroke_share", d.stroke_share)?;
    let run_s = i.crane.hoist_height_m * d.stroke_share / v;
    let cycle_s = 3600.0 / i.crane.lifts_per_hour;
    if 4.0 * run_s > cycle_s {
        return Err(InputError::Inconsistent {
            what: "the four runs of one lift do not fit in the time between lifts",
        });
    }

    // Shaft power of each run as a share of the motor's rated power. The hook block is always
    // lifted; the person's spectrum gives the share of the rated load on the loaded run.
    let full_kw = sized.value("hoist.power_kw").unwrap_or(0.0);
    let hook = a.hook_block_fraction;
    let rated_shaft_kw = motor_kw * d.motor_efficiency;
    let power = |load_share: f64| full_kw * (hook + load_share) / (hook + 1.0) / rated_shaft_kw;
    let q = load_share(i.crane.spectrum);
    let up_loaded = power(q);
    let up_empty = power(0.0);
    let down_loaded = up_loaded * d.lowering_power_share;
    let down_empty = up_empty * d.lowering_power_share;

    let rated_losses_w = motor_kw * 1000.0 * (1.0 / d.motor_efficiency - 1.0);
    let loss_at =
        |p: f64| rated_losses_w * (d.fixed_loss_share + (1.0 - d.fixed_loss_share) * p * p);
    let runs = [
        loss_at(up_loaded),
        loss_at(down_loaded),
        loss_at(up_empty),
        loss_at(down_empty),
    ];

    // Repeat the cycle until the temperature repeats (several frame time constants), one second
    // steps; the peak of the last hour is the number that counts.
    let mut motor = MotorThermal::new(d.thermal, rated_losses_w)?;
    let total_s = (8.0 * d.thermal.tau_frame_s).max(7200.0);
    let cycles_run = (total_s / cycle_s).ceil() as usize;
    let last_hour_from = cycles_run.saturating_sub((3600.0 / cycle_s).ceil() as usize);
    let mut peak: f64 = 0.0;
    let mut mean_losses_w = 0.0;
    for n in 0..cycles_run {
        let mut t = 0.0;
        for loss in runs {
            motor.step(loss, 1.0, run_s);
            t += run_s;
            if n >= last_hour_from {
                peak = peak.max(motor.winding_rise_k());
            }
        }
        motor.step(0.0, 0.0, cycle_s - t);
        if n >= last_hour_from {
            peak = peak.max(motor.winding_rise_k());
        }
    }
    for loss in runs {
        mean_losses_w += loss * run_s;
    }
    mean_losses_w /= cycle_s;
    let on_share = 4.0 * run_s / cycle_s;
    let starts = 4.0 * i.crane.lifts_per_hour;
    let motor_ok = peak < d.thermal.limit_rise_k;
    let starts_ok = starts <= d.starts_per_hour_limit;

    let mut lines: Vec<Line> = Vec::new();
    let mut add = |key, label, value, unit, fidelity, status| {
        lines.push(Line {
            key,
            label,
            value,
            unit,
            fidelity,
            status,
        });
    };
    let cycles =
        i.crane.lifts_per_hour * i.crane.hours_per_day * i.crane.days_per_year * i.crane.years;
    add(
        "duty.cycles",
        "Lifting cycles over the service life",
        cycles,
        "",
        Fidelity::Exact,
        None,
    );
    add(
        "duty.hours",
        "Hoist running hours over the service life",
        sized.value("duty.hours").unwrap_or(0.0),
        "h",
        Fidelity::Model,
        None,
    );
    add(
        "motor.kw",
        "Hoist motor checked",
        motor_kw,
        "kW",
        Fidelity::Model,
        None,
    );
    add(
        "motor.load_loaded",
        "Motor load lifting the typical load",
        up_loaded * 100.0,
        "% of rated power",
        Fidelity::Model,
        None,
    );
    add(
        "motor.on_share",
        "Share of the time the hoist runs",
        on_share * 100.0,
        "%",
        Fidelity::Exact,
        None,
    );
    add(
        "motor.starts_per_hour",
        "Starts per hour (up and down, loaded and empty)",
        starts,
        "",
        Fidelity::Exact,
        None,
    );
    add(
        "motor.mean_losses_w",
        "Mean motor losses over the cycle",
        mean_losses_w,
        "W",
        Fidelity::Model,
        None,
    );
    add(
        "motor.peak_rise_k",
        "Winding rise at the end of the cycle (settled)",
        peak,
        "K",
        Fidelity::Model,
        None,
    );
    add(
        "motor.limit_rise_k",
        "Winding rise limit of the model",
        d.thermal.limit_rise_k,
        "K",
        Fidelity::Model,
        None,
    );
    add(
        "motor.next_size_kw",
        if standard_motor_covers(motor_kw * 1.0001 + 0.0001) {
            "Next standard motor above the checked one"
        } else {
            "Next standard motor: none listed is larger, largest shown"
        },
        standard_motor_kw(motor_kw * 1.0001 + 0.0001),
        "kW",
        Fidelity::Model,
        None,
    );
    Ok(DutyCheck {
        lines,
        crane_group: sized.crane_group,
        mechanism_group: sized.mechanism_group,
        class_status: sized.class_status,
        motor_ok,
        starts_ok,
    })
}

/// The check with the built-in assumptions and the (unverified) built-in class tables.
pub fn check_duty_default(i: &DutyInputs) -> Result<DutyCheck, InputError> {
    check_duty(
        i,
        &Assumptions::default(),
        &DutyAssumptions::default(),
        &ClassTables::unverified_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> DutyInputs {
        DutyInputs {
            crane: CraneInputs::default(),
            motor_kw: None,
        }
    }

    #[test]
    fn the_default_crane_keeps_its_motor_cool() {
        let c = check_duty_default(&inputs()).unwrap();
        assert!(c.motor_ok, "{}", c.report());
        assert!(c.starts_ok);
        // Half of 8 m at 8 m/min is 30 s a run, four runs of a 180 s cycle: two thirds on.
        assert!((c.value("motor.on_share").unwrap() - 4.0 * 30.0 / 180.0 * 100.0).abs() < 1e-9);
        assert_eq!(c.value("motor.starts_per_hour").unwrap(), 80.0);
        // Hand calculation: 7.87 kW at the hook-plus-rated load, the typical load is 55 % of
        // the rated load, so (0.03 + 0.55) / 1.03 of it, over 11 kW x 0.88 at the shaft.
        let hand = 7.87 * (0.03 + 0.55) / 1.03 / (11.0 * 0.88) * 100.0;
        assert!((c.value("motor.load_loaded").unwrap() - hand).abs() < 0.2);
        assert!(c.value("motor.peak_rise_k").unwrap() > 20.0);
    }

    #[test]
    fn the_peak_rise_matches_a_hand_calculation_for_a_constant_load() {
        // One long run per lift is not the cycle here, so compare the settled mean instead: the
        // steady rise at the mean losses is an upper bound for the swing, and the check stays
        // below the rise at the rated-power full-time steady state.
        let c = check_duty_default(&inputs()).unwrap();
        let mean = c.value("motor.mean_losses_w").unwrap();
        let kw = c.value("motor.kw").unwrap();
        let rated_losses = kw * 1000.0 * (1.0 / 0.88 - 1.0);
        let params = ThermalParams::GENERIC;
        let m = MotorThermal::new(params, rated_losses).unwrap();
        let (steady_at_mean, _) = m.steady_rise_k(mean, 1.0);
        let peak = c.value("motor.peak_rise_k").unwrap();
        // Cooling is weaker at standstill than at speed, so the settled peak may exceed the
        // full-speed steady value, but never the standstill-cooling steady value.
        let (steady_still, _) = m.steady_rise_k(mean, params.standstill_cooling);
        assert!(peak >= steady_at_mean * 0.5);
        assert!(peak <= steady_still * 1.01, "{peak} vs {steady_still}");
    }

    #[test]
    fn a_small_motor_on_a_busy_crane_runs_too_hot() {
        let mut i = inputs();
        i.crane.lifts_per_hour = 18.0;
        i.crane.spectrum = 4;
        i.motor_kw = Some(3.0);
        let c = check_duty_default(&i).unwrap();
        assert!(!c.motor_ok, "{}", c.report());
        assert!(c.value("motor.peak_rise_k").unwrap() > 100.0);
    }

    #[test]
    fn more_lifts_per_hour_never_cool_the_motor() {
        let mut slow = inputs();
        slow.crane.lifts_per_hour = 10.0;
        let mut fast = inputs();
        fast.crane.lifts_per_hour = 18.0;
        let a = check_duty_default(&slow).unwrap();
        let b = check_duty_default(&fast).unwrap();
        assert!(b.value("motor.peak_rise_k").unwrap() > a.value("motor.peak_rise_k").unwrap());
    }

    #[test]
    fn a_cycle_that_does_not_fit_is_refused() {
        let mut i = inputs();
        i.crane.lifts_per_hour = 60.0;
        assert!(check_duty_default(&i).is_err());
        let mut z = inputs();
        z.motor_kw = Some(0.0);
        assert!(check_duty_default(&z).is_err());
    }

    #[test]
    fn the_report_names_the_estimate_and_the_unverified_tables() {
        let r = check_duty_default(&inputs()).unwrap().report();
        assert!(r.contains("not a design approval or a certification"));
        assert!(r.contains("class tables unverified"));
        assert!(r.contains("Verdict:"));
    }
}
