//! Daily load profile of a lineup: the demand over 24 hours from the connected load, the working
//! pattern and a few duty factors, with the peak, the energy, the load factor and the diversity
//! that profile implies against the one the lineup was sized with.
//!
//! Design aid, estimate: the duty factors (how much of its rating a motor draws while running,
//! how many of the running motors are on at a moment) are planning values we chose.

use std::fmt::Write as _;

use super::LineupError;

/// When the plant works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shifts {
    /// 06:00 to 14:00.
    One,
    /// 06:00 to 22:00.
    Two,
    /// All day.
    Continuous,
}

impl Shifts {
    fn hours(self) -> std::ops::Range<usize> {
        match self {
            Shifts::One => 6..14,
            Shifts::Two => 6..22,
            Shifts::Continuous => 0..24,
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Shifts::One => "one shift (06 to 14)",
            Shifts::Two => "two shifts (06 to 22)",
            Shifts::Continuous => "continuous",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileInput {
    /// Connected motor power of the lineup, kW.
    pub connected_kw: f64,
    pub shifts: Shifts,
    /// Share of the connected motors that run at a moment in the shift (0 to 1).
    pub running: f64,
    /// Share of its rating a running motor draws on average (0 to 1).
    pub loading: f64,
    /// Share of the shift load that remains out of shift (heaters, ventilation, standby), 0 to 1.
    pub standby: f64,
    /// Diversity the lineup was sized with.
    pub design_diversity: f64,
    /// Motor efficiency to turn shaft power into electrical power (planning value).
    pub efficiency: f64,
    /// Power factor of the load.
    pub pf: f64,
    pub volts: f64,
}

impl Default for ProfileInput {
    fn default() -> Self {
        ProfileInput {
            connected_kw: 150.0,
            shifts: Shifts::Two,
            running: 0.75,
            loading: 0.7,
            standby: 0.1,
            design_diversity: 0.7,
            efficiency: 0.92,
            pf: 0.85,
            volts: 400.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileResult {
    /// Electrical demand per hour, kW (24 values).
    pub hourly_kw: Vec<f64>,
    pub peak_kw: f64,
    pub peak_a: f64,
    pub energy_kwh: f64,
    pub load_factor: f64,
    /// Peak over connected load: the diversity this profile shows.
    pub implied_diversity: f64,
    pub verdict: String,
}

fn check(i: &ProfileInput) -> Result<(), LineupError> {
    let unit = |v: f64| (0.0..=1.0).contains(&v);
    if !(i.connected_kw.is_finite() && i.connected_kw > 0.0) {
        return Err(LineupError("the connected power must be above 0".into()));
    }
    if !(unit(i.running) && unit(i.loading) && unit(i.standby) && unit(i.design_diversity)) {
        return Err(LineupError(
            "the shares (running, loading, standby, diversity) are between 0 and 1".into(),
        ));
    }
    if !(i.efficiency > 0.3 && i.efficiency <= 1.0 && i.pf > 0.3 && i.pf <= 1.0 && i.volts > 0.0) {
        return Err(LineupError(
            "efficiency and power factor are between 0.3 and 1, the voltage above 0".into(),
        ));
    }
    Ok(())
}

/// The profile.
pub fn profile(i: &ProfileInput) -> Result<ProfileResult, LineupError> {
    check(i)?;
    let shift_kw = i.connected_kw * i.running * i.loading / i.efficiency;
    let hourly: Vec<f64> = (0..24)
        .map(|h| {
            if i.shifts.hours().contains(&h) {
                shift_kw
            } else {
                shift_kw * i.standby
            }
        })
        .collect();
    let peak = hourly.iter().copied().fold(0.0, f64::max);
    let energy: f64 = hourly.iter().sum();
    // Nothing running (a share of 0) has no peak and no load factor to divide by.
    let load_factor = if peak > 0.0 {
        energy / 24.0 / peak
    } else {
        0.0
    };
    let peak_a = peak * 1000.0 / (3f64.sqrt() * i.volts * i.pf);
    // The diversity in the lineup check is on the connected shaft power; the profile is electrical
    // power, so the motor efficiency comes off first.
    let implied = peak * i.efficiency / i.connected_kw;
    let verdict = if implied > i.design_diversity * 1.1 {
        format!(
            "This profile peaks at {:.0} % of the connected load, above the diversity of {:.0} % the lineup was sized with: the incomer and the busbar may be too small",
            implied * 100.0,
            i.design_diversity * 100.0
        )
    } else if implied < i.design_diversity * 0.6 {
        format!(
            "This profile peaks at {:.0} % of the connected load, well under the diversity of {:.0} % the lineup was sized with: a smaller incomer would do, or the profile is too optimistic",
            implied * 100.0,
            i.design_diversity * 100.0
        )
    } else {
        format!(
            "This profile peaks at {:.0} % of the connected load, in line with the diversity of {:.0} % the lineup was sized with",
            implied * 100.0,
            i.design_diversity * 100.0
        )
    };
    Ok(ProfileResult {
        hourly_kw: hourly,
        peak_kw: peak,
        peak_a,
        energy_kwh: energy,
        load_factor,
        implied_diversity: implied,
        verdict,
    })
}

/// The report as plain text, with a bar per hour.
pub fn report_text(i: &ProfileInput, r: &ProfileResult) -> String {
    let mut out = String::new();
    out.push_str("Daily load profile (estimate, planning values)\n");
    let _ = writeln!(
        out,
        "{:.0} kW connected, {}, {:.0} % of the motors running at {:.0} % of rating, standby {:.0} %",
        i.connected_kw,
        i.shifts.text(),
        i.running * 100.0,
        i.loading * 100.0,
        i.standby * 100.0
    );
    let _ = writeln!(
        out,
        "Peak {:.1} kW = {:.0} A at {:.0} V, energy {:.0} kWh per day, load factor {:.2}",
        r.peak_kw, r.peak_a, i.volts, r.energy_kwh, r.load_factor
    );
    let _ = writeln!(out, "{}\n", r.verdict);
    for (h, kw) in r.hourly_kw.iter().enumerate() {
        let bar = "#".repeat((kw / r.peak_kw * 30.0).round() as usize);
        let _ = writeln!(out, "{h:02}:00 {kw:7.1} kW {bar}");
    }
    out.push_str("\nThe duty factors are planning values; measure the real profile with a meter on the incomer and replace them.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energy_and_peak_follow_from_the_shift() {
        let i = ProfileInput {
            shifts: Shifts::One,
            standby: 0.0,
            efficiency: 1.0,
            ..ProfileInput::default()
        };
        let r = profile(&i).unwrap();
        // 150 kW * 0.75 * 0.7 = 78.75 kW for 8 hours.
        assert!((r.peak_kw - 78.75).abs() < 1e-9);
        assert!((r.energy_kwh - 78.75 * 8.0).abs() < 1e-9);
        assert!((r.load_factor - 8.0 / 24.0).abs() < 1e-9);
        assert_eq!(r.hourly_kw[3], 0.0);
        assert_eq!(r.hourly_kw[10], 78.75);
    }

    #[test]
    fn continuous_work_has_a_load_factor_of_one() {
        let r = profile(&ProfileInput {
            shifts: Shifts::Continuous,
            ..ProfileInput::default()
        })
        .unwrap();
        assert!((r.load_factor - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_peak_current_uses_voltage_and_power_factor() {
        let r = profile(&ProfileInput::default()).unwrap();
        let expect = r.peak_kw * 1000.0 / (3f64.sqrt() * 400.0 * 0.85);
        assert!((r.peak_a - expect).abs() < 1e-9);
    }

    #[test]
    fn the_verdict_compares_with_the_design_diversity() {
        let high = profile(&ProfileInput {
            running: 1.0,
            loading: 1.0,
            design_diversity: 0.5,
            ..ProfileInput::default()
        })
        .unwrap();
        assert!(high.verdict.contains("too small"), "{}", high.verdict);
        let low = profile(&ProfileInput {
            running: 0.3,
            loading: 0.5,
            ..ProfileInput::default()
        })
        .unwrap();
        assert!(low.verdict.contains("smaller incomer"), "{}", low.verdict);
        let ok = profile(&ProfileInput {
            design_diversity: 0.57,
            ..ProfileInput::default()
        })
        .unwrap();
        assert!(ok.verdict.contains("in line"), "{}", ok.verdict);
    }

    #[test]
    fn nonsense_is_refused_and_the_report_has_a_bar_per_hour() {
        assert!(
            profile(&ProfileInput {
                connected_kw: 0.0,
                ..ProfileInput::default()
            })
            .is_err()
        );
        assert!(
            profile(&ProfileInput {
                running: 1.5,
                ..ProfileInput::default()
            })
            .is_err()
        );
        let i = ProfileInput::default();
        let t = report_text(&i, &profile(&i).unwrap());
        assert_eq!(t.lines().filter(|l| l.contains(":00 ")).count(), 24);
        assert!(t.contains("planning values"));
    }
}
