//! Metering, power quality and power factor correction of a lineup: capacitor steps for a target
//! power factor, the resonance check against the supply, detuning, the protection of the capacitor
//! feeder, and the current transformer for the meter.
//!
//! Design aid, estimate. The formulas are the textbook ones (reactive power from the two power
//! factors, resonance order from short-circuit power over capacitor power); the margins and the
//! limits (resonance window, share of non-linear load, detuning factors) are planning values we
//! chose, no standard of capacitors or of power quality is held.

use std::fmt::Write as _;

use super::LineupError;

#[derive(Debug, Clone, PartialEq)]
pub struct PfcInput {
    /// Average active power to correct, kW.
    pub p_kw: f64,
    pub pf_now: f64,
    pub pf_target: f64,
    pub volts: f64,
    /// Short-circuit power of the supply at the bank, MVA.
    pub ssc_mva: f64,
    /// Share of the load that is non-linear (drives, rectifiers), 0 to 1.
    pub nonlinear: f64,
    /// Largest line current of the lineup, A, for the current transformer.
    pub demand_a: f64,
}

impl Default for PfcInput {
    fn default() -> Self {
        PfcInput {
            p_kw: 300.0,
            pf_now: 0.78,
            pf_target: 0.96,
            volts: 400.0,
            ssc_mva: 15.0,
            nonlinear: 0.2,
            demand_a: 600.0,
        }
    }
}

/// Planning step sizes of a capacitor bank, kvar.
pub const STEP_KVAR: [f64; 5] = [6.25, 12.5, 25.0, 50.0, 100.0];

/// Standard primary currents of a current transformer, A.
pub const CT_A: [f64; 16] = [
    50.0, 75.0, 100.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0, 600.0, 800.0, 1000.0, 1250.0,
    1600.0, 2000.0, 2500.0,
];

/// How the bank is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bank {
    /// Plain capacitors.
    Plain,
    /// Capacitors with a detuning reactor (the common 7 % choice).
    Detuned,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PfcResult {
    pub q_needed_kvar: f64,
    pub step_kvar: f64,
    pub steps: usize,
    pub q_installed_kvar: f64,
    pub pf_reached: f64,
    pub resonance_order: f64,
    pub bank: Bank,
    pub reasons: Vec<String>,
    /// Rated current of the bank at its voltage, A.
    pub bank_a: f64,
    /// Protective device for one step at the planning factor 1.43, A.
    pub step_device_a: f64,
    pub ct_a: Option<f64>,
    pub notes: Vec<String>,
}

fn tan_of(pf: f64) -> f64 {
    (1.0 - pf * pf).sqrt() / pf
}

fn check(i: &PfcInput) -> Result<(), LineupError> {
    let err = |s: &str| Err(LineupError(s.to_owned()));
    if !(i.p_kw.is_finite() && i.p_kw > 0.0) {
        return err("the active power must be above 0");
    }
    if !(0.1..=1.0).contains(&i.pf_now) || !(0.1..=1.0).contains(&i.pf_target) {
        return err("a power factor is between 0.1 and 1");
    }
    if i.pf_target <= i.pf_now {
        return err("the target power factor is not above the present one: nothing to correct");
    }
    if i.pf_target > 0.99 {
        return err("a target above 0.99 over-corrects at light load; choose 0.99 or less");
    }
    if i.volts < 100.0 || i.ssc_mva <= 0.0 || !(0.0..=1.0).contains(&i.nonlinear) {
        return err("voltage, short-circuit power and the non-linear share need sensible values");
    }
    Ok(())
}

/// Sizes the bank.
pub fn size(i: &PfcInput) -> Result<PfcResult, LineupError> {
    check(i)?;
    let q = i.p_kw * (tan_of(i.pf_now) - tan_of(i.pf_target));
    // The largest step that is not more than a quarter of the need, at least 6.25 kvar, gives the
    // finest control with a small step count.
    let step = STEP_KVAR
        .into_iter()
        .rev()
        .find(|s| *s <= (q / 4.0).max(6.25))
        .unwrap_or(6.25);
    let steps = (q / step).ceil() as usize;
    let installed = step * steps as f64;
    let q_load = i.p_kw * tan_of(i.pf_now);
    let pf_reached = i.p_kw / (i.p_kw.powi(2) + (q_load - installed).powi(2)).sqrt();
    let resonance = (i.ssc_mva * 1000.0 / installed).sqrt();
    let mut reasons = Vec::new();
    if i.nonlinear >= 0.2 {
        reasons.push(format!(
            "{:.0} % of the load is non-linear (planning limit 20 %): harmonic currents would load plain capacitors",
            i.nonlinear * 100.0
        ));
    }
    // The steps switch in and out with the load: the bank resonates at the order of every step
    // count, not only of the full bank.
    let near: Vec<(usize, f64)> = (1..=steps)
        .map(|k| (k, (i.ssc_mva * 1000.0 / (step * k as f64)).sqrt()))
        .filter(|(_, h)| (3.5..=7.5).contains(h))
        .collect();
    if let Some((k, h)) = near.first() {
        reasons.push(if *k == steps {
            format!(
                "the bank resonates with the supply at harmonic order {h:.1}, close to the 5th and 7th that drives produce"
            )
        } else {
            format!(
                "with {k} of the {steps} steps switched in the bank resonates with the supply at harmonic order {h:.1}, close to the 5th and 7th that drives produce"
            )
        });
    }
    let bank = if reasons.is_empty() {
        Bank::Plain
    } else {
        Bank::Detuned
    };
    let bank_a = installed * 1000.0 / (3f64.sqrt() * i.volts);
    let one = step * 1000.0 / (3f64.sqrt() * i.volts);
    let step_device_a = (one * 1.43 * 100.0).round() / 100.0;
    let ct_a = CT_A.into_iter().find(|a| *a >= i.demand_a);
    let mut notes = Vec::new();
    if installed > q * 1.15 {
        notes.push(format!(
            "the steps overshoot the need by {:.0} %: a smaller step gives a closer fit",
            (installed / q - 1.0) * 100.0
        ));
    }
    if installed > q_load {
        notes.push(format!(
            "the bank ({installed:.0} kvar) is larger than the load's reactive power ({q_load:.0} kvar): at this load the power factor is leading ({pf_reached:.3}); the steps switch out with the load"
        ));
    }
    if ct_a.is_none() {
        notes.push("the demand is above the largest planning current transformer".into());
    }
    if bank == Bank::Detuned {
        notes.push(
            "with detuning reactors the capacitor voltage rises and the bank is rated for a higher voltage than the supply (maker value); the reactor tuning is chosen below the lowest harmonic present".into(),
        );
    }
    Ok(PfcResult {
        q_needed_kvar: q,
        step_kvar: step,
        steps,
        q_installed_kvar: installed,
        pf_reached,
        resonance_order: resonance,
        bank,
        reasons,
        bank_a,
        step_device_a,
        ct_a,
        notes,
    })
}

/// Harmonic currents of the non-linear part as a share of its fundamental current, by order
/// (planning values for a six-pulse drive without a choke; they add up to about 35 %).
const HARMONICS: [(f64, f64); 4] = [(5.0, 0.30), (7.0, 0.15), (11.0, 0.08), (13.0, 0.05)];

/// Voltage distortion at the bank from the harmonic currents of the non-linear share (estimate).
/// The voltage of a harmonic is its current times the supply reactance at that order (the
/// fundamental reactance times the order): the sum of the squares over the orders, in percent.
pub fn thdv_estimate_pct(i: &PfcInput) -> f64 {
    let load_mva = i.p_kw / i.pf_now / 1000.0;
    let sum: f64 = HARMONICS.iter().map(|(h, ih)| (h * ih).powi(2)).sum();
    100.0 * i.nonlinear * load_mva / i.ssc_mva * sum.sqrt()
}

/// The report as plain text.
pub fn report_text(i: &PfcInput, r: &PfcResult) -> String {
    let mut out = String::new();
    out.push_str("Power factor correction and metering (estimate, planning values)\n");
    let _ = writeln!(
        out,
        "{:.0} kW at power factor {:.2}, target {:.2}, {:.0} V, supply {:.1} MVA short circuit",
        i.p_kw, i.pf_now, i.pf_target, i.volts, i.ssc_mva
    );
    let _ = writeln!(
        out,
        "Reactive power to correct {:.1} kvar: {} steps of {:.2} kvar = {:.1} kvar installed, power factor reached about {:.3}",
        r.q_needed_kvar, r.steps, r.step_kvar, r.q_installed_kvar, r.pf_reached
    );
    match r.bank {
        Bank::Plain => {
            let _ = writeln!(
                out,
                "Bank: plain capacitors; resonance with the supply at harmonic order {:.1}",
                r.resonance_order
            );
        }
        Bank::Detuned => {
            // With a 7 % reactor in series the bank and the supply resonate at 1 / sqrt(0.07 +
            // installed kvar / supply kVA), below the 5th harmonic.
            let detuned = 1.0 / (0.07 + r.q_installed_kvar / (i.ssc_mva * 1000.0)).sqrt();
            let _ = writeln!(
                out,
                "Bank: detuned (reactor 7 %, planning choice); resonance with the supply at harmonic order {detuned:.1}, below the 5th (without reactors it would be at order {:.1})",
                r.resonance_order
            );
        }
    }
    for why in &r.reasons {
        let _ = writeln!(out, "- {why}");
    }
    let _ = writeln!(
        out,
        "Bank current {:.0} A; protection of one step {:.0} A (1.43 times the step current, planning factor); contactors for capacitor duty",
        r.bank_a, r.step_device_a
    );
    let _ = writeln!(
        out,
        "Voltage distortion at the bank from the non-linear load about {:.1} % (rough estimate)",
        thdv_estimate_pct(i)
    );
    match r.ct_a {
        Some(a) => {
            let _ = writeln!(
                out,
                "Meter: current transformers {a:.0}/5 A for {:.0} A demand; the same for the controller of the bank, which takes its current from the incomer",
                i.demand_a
            );
        }
        None => out.push_str("Meter: no planning current transformer holds this demand\n"),
    }
    for n in &r.notes {
        let _ = writeln!(out, "- {n}");
    }
    out.push_str("\nSteps, margins and limits are planning values; the capacitor, reactor and contactor ratings come from the maker's data.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactive_power_matches_the_textbook() {
        // 300 kW from 0.78 to 0.96: tan 0.802 - tan 0.292 = 0.5099, so 153 kvar.
        let r = size(&PfcInput::default()).unwrap();
        assert!((r.q_needed_kvar - 153.0).abs() < 1.5, "{}", r.q_needed_kvar);
        assert!(r.q_installed_kvar >= r.q_needed_kvar);
        assert!(r.pf_reached >= 0.95, "{}", r.pf_reached);
    }

    #[test]
    fn resonance_order_follows_the_short_circuit_power() {
        // 15 MVA over the 175 kvar installed (7 steps of 25 kvar): sqrt(15000 / 175) = 9.3.
        let r = size(&PfcInput {
            nonlinear: 0.0,
            ..PfcInput::default()
        })
        .unwrap();
        assert_eq!(r.q_installed_kvar, 175.0);
        let expect = (15000.0f64 / 175.0).sqrt();
        assert!((r.resonance_order - expect).abs() < 1e-9);
        assert_eq!(r.bank, Bank::Plain);
    }

    #[test]
    fn nonlinear_load_or_a_resonance_near_the_fifth_asks_for_detuning() {
        let r = size(&PfcInput::default()).unwrap();
        assert_eq!(r.bank, Bank::Detuned);
        let weak = size(&PfcInput {
            nonlinear: 0.0,
            ssc_mva: 4.0,
            ..PfcInput::default()
        })
        .unwrap();
        assert_eq!(weak.bank, Bank::Detuned);
        assert!(weak.reasons[0].contains("resonates"));
    }

    #[test]
    fn a_half_switched_bank_can_resonate_though_the_full_bank_does_not() {
        let i = PfcInput {
            p_kw: 400.0,
            pf_now: 0.72,
            pf_target: 0.96,
            ssc_mva: 2.0,
            nonlinear: 0.05,
            ..PfcInput::default()
        };
        let r = size(&i).unwrap();
        // Full bank: sqrt(2000 / 300) = 2.6, outside the window; 3 of 6 steps: 3.65, inside.
        assert!(r.resonance_order < 3.5, "{}", r.resonance_order);
        assert_eq!(r.bank, Bank::Detuned, "{:?}", r.reasons);
        assert!(
            r.reasons.iter().any(|x| x.contains("steps switched in")),
            "{:?}",
            r.reasons
        );
    }

    #[test]
    fn voltage_distortion_counts_the_harmonic_order() {
        // 0.3846 MVA load, 20 % non-linear, 15 MVA supply: 20 * 0.3846 / 15 * 2.13 = 1.09 %.
        let thd = thdv_estimate_pct(&PfcInput::default());
        assert!((thd - 1.09).abs() < 0.05, "{thd}");
    }

    #[test]
    fn step_current_and_ct_come_from_the_series() {
        let r = size(&PfcInput::default()).unwrap();
        let one = r.step_kvar * 1000.0 / (3f64.sqrt() * 400.0);
        assert!((r.step_device_a - one * 1.43).abs() < 0.01);
        assert_eq!(r.ct_a, Some(600.0));
        assert_eq!(
            size(&PfcInput {
                demand_a: 3000.0,
                ..PfcInput::default()
            })
            .unwrap()
            .ct_a,
            None
        );
    }

    #[test]
    fn nonsense_is_refused_and_the_report_says_estimate() {
        assert!(
            size(&PfcInput {
                pf_target: 0.7,
                ..PfcInput::default()
            })
            .is_err()
        );
        assert!(
            size(&PfcInput {
                pf_target: 1.0,
                ..PfcInput::default()
            })
            .is_err()
        );
        let i = PfcInput::default();
        let t = report_text(&i, &size(&i).unwrap());
        assert!(t.contains("estimate") && t.contains("kvar"));
    }

    #[test]
    fn a_detuned_bank_is_reported_with_the_resonance_of_the_reactor_circuit() {
        let i = PfcInput::default();
        let r = size(&i).unwrap();
        assert_eq!(r.bank, Bank::Detuned);
        // 1 / sqrt(0.07 + 175 / 15000) = 3.5, below the 5th; the plain bank would be near 9.3.
        let text = report_text(&i, &r);
        assert!(
            text.contains("at harmonic order 3.5, below the 5th"),
            "{text}"
        );
        assert!(
            text.contains("without reactors it would be at order 9.3"),
            "{text}"
        );
    }
}
