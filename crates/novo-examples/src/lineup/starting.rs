//! Starting several motors on one supply: the voltage dip of each start, all at once and one
//! after the other, and a staggered order with delays.
//!
//! Design aid, estimate. The dip comes from a voltage divider between the short-circuit power of
//! the supply and the apparent power drawn while the motor starts; the start current ratios, the
//! acceleration time and the dip limit are planning values we chose, no standard is quoted.

use std::fmt::Write as _;

use super::LineupError;

/// How a motor is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartKind {
    DirectOnLine,
    StarDelta,
    SoftStarter,
    Drive,
}

impl StartKind {
    pub fn text(self) -> &'static str {
        match self {
            StartKind::DirectOnLine => "direct on line",
            StartKind::StarDelta => "star-delta",
            StartKind::SoftStarter => "soft starter",
            StartKind::Drive => "frequency drive",
        }
    }

    /// Starting current over rated current (planning value).
    pub fn ratio(self) -> f64 {
        match self {
            StartKind::DirectOnLine => 6.5,
            StartKind::StarDelta => 2.2,
            // the same limit as the motor start calculation (Check > Calculations)
            StartKind::SoftStarter => novo_checks::calc::start::Method::DEFAULT_SOFT_LIMIT,
            // the same line current as the motor start calculation
            StartKind::Drive => novo_checks::calc::start::Method::DEFAULT_DRIVE_LINE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Motor {
    pub name: String,
    pub kw: f64,
    pub start: StartKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartInput {
    pub motors: Vec<Motor>,
    pub volts: f64,
    /// Short-circuit current at the bus, kA.
    pub ik_ka: f64,
    /// Largest dip of the bus voltage at a start, percent.
    pub limit_pct: f64,
    /// Pause between the end of one acceleration and the next start, s.
    pub pause_s: f64,
}

/// Rated current per kW at 400 V (planning value, the same as the lineup check uses).
pub const AMPS_PER_KW: f64 = 1.8;

/// Rated current per kW at the line voltage `volts`: the 400 V value scaled by the voltage (the same
/// power at a lower voltage takes more current).
pub fn amps_per_kw(volts: f64) -> f64 {
    AMPS_PER_KW * 400.0 / volts
}

/// Voltage dip in percent when a load of `s_kva` starts on a supply of `ssc_kva`.
pub fn dip_pct(s_kva: f64, ssc_kva: f64) -> f64 {
    100.0 * s_kva / (ssc_kva + s_kva)
}

/// Estimated acceleration time of a motor, s: 1 s plus 0.3 s per root kilowatt (planning value).
pub fn accel_s(kw: f64) -> f64 {
    1.0 + 0.3 * kw.sqrt()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub name: String,
    pub start: StartKind,
    pub at_s: f64,
    pub accel_s: f64,
    pub i_start_a: f64,
    pub dip_pct: f64,
    pub ok: bool,
    /// The cheapest starter of the four that keeps the dip within the limit, when this one does not.
    pub suggestion: Option<StartKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartPlan {
    pub ssc_mva: f64,
    pub steps: Vec<Step>,
    /// Dip when every motor starts at the same moment, percent.
    pub together_pct: f64,
    /// Largest dip of a single start in the staggered order, percent.
    pub staggered_pct: f64,
    pub total_s: f64,
}

fn check(i: &StartInput) -> Result<(), LineupError> {
    if i.motors.is_empty() {
        return Err(LineupError("no motors to start".into()));
    }
    if i.motors.iter().any(|m| !(m.kw.is_finite() && m.kw > 0.0)) {
        return Err(LineupError("every motor needs a power above 0".into()));
    }
    if !(i.ik_ka > 0.0 && i.volts > 0.0 && i.limit_pct > 0.0 && i.pause_s >= 0.0) {
        return Err(LineupError(
            "voltage, short-circuit current and the dip limit must be above 0".into(),
        ));
    }
    Ok(())
}

fn s_start_kva(m: &Motor, kind: StartKind, volts: f64) -> f64 {
    let i = m.kw * amps_per_kw(volts) * kind.ratio();
    3f64.sqrt() * volts * i / 1000.0
}

/// Plans the start: largest start first, each after the acceleration of the one before.
pub fn plan(i: &StartInput) -> Result<StartPlan, LineupError> {
    check(i)?;
    let ssc_kva = 3f64.sqrt() * i.volts * i.ik_ka;
    let mut order: Vec<&Motor> = i.motors.iter().collect();
    order.sort_by(|a, b| {
        s_start_kva(b, b.start, i.volts)
            .total_cmp(&s_start_kva(a, a.start, i.volts))
            .then(a.name.cmp(&b.name))
    });
    let mut steps = Vec::new();
    let mut t = 0.0;
    for m in &order {
        let s = s_start_kva(m, m.start, i.volts);
        let dip = dip_pct(s, ssc_kva);
        let ok = dip <= i.limit_pct;
        let suggestion = if ok {
            None
        } else {
            // the mildest remedy that is enough: the smallest cut of the starting current first
            [
                StartKind::SoftStarter,
                StartKind::StarDelta,
                StartKind::Drive,
            ]
            .into_iter()
            .find(|k| dip_pct(s_start_kva(m, *k, i.volts), ssc_kva) <= i.limit_pct)
        };
        let acc = accel_s(m.kw);
        steps.push(Step {
            name: m.name.clone(),
            start: m.start,
            at_s: t,
            accel_s: acc,
            i_start_a: m.kw * amps_per_kw(i.volts) * m.start.ratio(),
            dip_pct: dip,
            ok,
            suggestion,
        });
        t += acc + i.pause_s;
    }
    let all: f64 = i
        .motors
        .iter()
        .map(|m| s_start_kva(m, m.start, i.volts))
        .sum();
    let staggered = steps.iter().map(|s| s.dip_pct).fold(0.0_f64, f64::max);
    Ok(StartPlan {
        ssc_mva: ssc_kva / 1000.0,
        total_s: (t - i.pause_s).max(0.0),
        steps,
        together_pct: dip_pct(all, ssc_kva),
        staggered_pct: staggered,
    })
}

/// A number with up to two decimals and no trailing zeros: 2.5 stays 2.5, 25 stays 25.
fn trimmed(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The report as plain text.
pub fn report_text(i: &StartInput, p: &StartPlan) -> String {
    let mut out = String::new();
    out.push_str("Starting the motors one after the other (estimate, planning values)\n");
    let _ = writeln!(
        out,
        "{} {}, {:.0} V, short circuit {} kA = {:.1} MVA at the bus, dip limit {} %",
        i.motors.len(),
        if i.motors.len() == 1 {
            "motor"
        } else {
            "motors"
        },
        i.volts,
        trimmed(i.ik_ka),
        p.ssc_mva,
        trimmed(i.limit_pct)
    );
    let _ = writeln!(
        out,
        "All at once: bus voltage dips {:.1} %{}",
        p.together_pct,
        if p.together_pct > i.limit_pct {
            " (above the limit)"
        } else {
            ""
        }
    );
    let _ = writeln!(
        out,
        "Staggered, largest start first: worst single dip {:.1} %, all running after {:.0} s\n",
        p.staggered_pct, p.total_s
    );
    for s in &p.steps {
        let _ = write!(
            out,
            "{:6.1} s  {} ({}): start current {:.0} A, dip {:.1} %",
            s.at_s,
            s.name,
            s.start.text(),
            s.i_start_a,
            s.dip_pct
        );
        if !s.ok {
            match s.suggestion {
                Some(k) => {
                    let _ = write!(out, " ABOVE: a {} keeps it within the limit", k.text());
                }
                None => out.push_str(
                    " ABOVE: no starter keeps it within the limit; the supply is too weak",
                ),
            }
        }
        out.push('\n');
    }
    out.push_str("\nThe start current ratios, the acceleration times and the dip limit are planning values; the dip is a voltage divider between the supply and the starting motor, not a network calculation.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(motors: Vec<Motor>) -> StartInput {
        StartInput {
            motors,
            volts: 400.0,
            ik_ka: 25.0,
            limit_pct: 10.0,
            pause_s: 2.0,
        }
    }

    fn dol(name: &str, kw: f64) -> Motor {
        Motor {
            name: name.into(),
            kw,
            start: StartKind::DirectOnLine,
        }
    }

    #[test]
    fn the_report_keeps_the_decimals_of_the_current_and_the_limit() {
        let mut i = input(vec![dol("Pump", 5.5)]);
        i.ik_ka = 2.5;
        i.limit_pct = 2.5;
        let text = report_text(&i, &plan(&i).unwrap());
        assert!(text.contains("short circuit 2.5 kA"), "{text}");
        assert!(text.contains("dip limit 2.5 %"), "{text}");
        i.ik_ka = 25.0;
        i.limit_pct = 10.0;
        let text = report_text(&i, &plan(&i).unwrap());
        assert!(text.contains("short circuit 25 kA"), "{text}");
        assert!(text.contains("dip limit 10 %"), "{text}");
    }

    #[test]
    fn the_mildest_remedy_that_is_enough_is_suggested() {
        let m = dol("Mill", 30.0);
        let ssc = 3f64.sqrt() * 400.0 * 25.0;
        let soft_dip = dip_pct(s_start_kva(&m, StartKind::SoftStarter, 400.0), ssc);
        let sd_dip = dip_pct(s_start_kva(&m, StartKind::StarDelta, 400.0), ssc);
        let drive_dip = dip_pct(s_start_kva(&m, StartKind::Drive, 400.0), ssc);
        assert!(drive_dip < sd_dip && sd_dip < soft_dip);
        let mut i = input(vec![m]);
        // the soft starter is enough
        i.limit_pct = soft_dip + 0.01;
        assert_eq!(
            plan(&i).unwrap().steps[0].suggestion,
            Some(StartKind::SoftStarter)
        );
        // only star-delta is enough
        i.limit_pct = sd_dip + 0.01;
        assert_eq!(
            plan(&i).unwrap().steps[0].suggestion,
            Some(StartKind::StarDelta)
        );
        // only the drive is enough
        i.limit_pct = drive_dip + 0.01;
        assert_eq!(
            plan(&i).unwrap().steps[0].suggestion,
            Some(StartKind::Drive)
        );
    }

    #[test]
    fn the_start_ratios_are_the_ones_of_the_motor_start_calculation() {
        use novo_checks::calc::start::Method;
        assert_eq!(StartKind::SoftStarter.ratio(), Method::DEFAULT_SOFT_LIMIT);
        assert_eq!(StartKind::Drive.ratio(), Method::DEFAULT_DRIVE_LINE);
    }

    #[test]
    fn the_current_per_kw_follows_the_line_voltage() {
        assert!((amps_per_kw(400.0) - 1.8).abs() < 1e-9);
        assert!((amps_per_kw(230.0) - 1.8 * 400.0 / 230.0).abs() < 1e-9);
        assert!((amps_per_kw(690.0) - 1.8 * 400.0 / 690.0).abs() < 1e-9);
        // the apparent power of a start does not depend on the voltage a motor of the same power runs at
        let m = dol("Pump", 15.0);
        let s400 = s_start_kva(&m, StartKind::DirectOnLine, 400.0);
        assert!((s_start_kva(&m, StartKind::DirectOnLine, 230.0) - s400).abs() < 1e-9);
        assert!((s_start_kva(&m, StartKind::DirectOnLine, 690.0) - s400).abs() < 1e-9);
        // and the start current in the plan is the larger one at the lower voltage
        let mut low = input(vec![m.clone()]);
        low.volts = 230.0;
        let hi = input(vec![m]);
        let a = plan(&low).unwrap().steps[0].i_start_a;
        let b = plan(&hi).unwrap().steps[0].i_start_a;
        assert!((a / b - 400.0 / 230.0).abs() < 1e-9, "{a} {b}");
    }

    #[test]
    fn the_dip_is_a_voltage_divider() {
        assert!((dip_pct(100.0, 900.0) - 10.0).abs() < 1e-9);
        // 25 kA at 400 V is 17.3 MVA; 37 kW DOL: 37*1.8*6.5 = 433 A = 300 kVA: 1.7 %.
        let p = plan(&input(vec![dol("Mill", 37.0)])).unwrap();
        assert!((p.ssc_mva - 17.32).abs() < 0.01, "{}", p.ssc_mva);
        assert!(
            (p.steps[0].dip_pct - 1.70).abs() < 0.02,
            "{}",
            p.steps[0].dip_pct
        );
    }

    #[test]
    fn staggering_lowers_the_dip_and_orders_the_largest_first() {
        let motors: Vec<Motor> = (0..8)
            .map(|n| dol(&format!("M{n}"), 37.0 + n as f64))
            .collect();
        let p = plan(&input(motors)).unwrap();
        assert!(p.together_pct > p.staggered_pct * 3.0);
        assert_eq!(p.steps[0].name, "M7");
        // Each start waits for the acceleration of the one before plus the pause.
        let first = &p.steps[0];
        assert!((p.steps[1].at_s - (first.accel_s + 2.0)).abs() < 1e-9);
        assert!(p.total_s > 7.0 * 3.0);
    }

    #[test]
    fn a_weak_supply_suggests_a_gentler_starter() {
        let i = StartInput {
            ik_ka: 3.0,
            ..input(vec![dol("Crusher", 45.0)])
        };
        let p = plan(&i).unwrap();
        let s = &p.steps[0];
        assert!(!s.ok);
        // the mildest remedy that is enough: a soft starter at the calculation's current limit
        assert_eq!(s.suggestion, Some(StartKind::SoftStarter));
        let t = report_text(&i, &p);
        assert!(t.contains("ABOVE") && t.contains("soft starter") && t.contains("planning values"));
    }

    #[test]
    fn nothing_helps_on_a_very_weak_supply_and_nonsense_is_refused() {
        let i = StartInput {
            ik_ka: 0.3,
            ..input(vec![dol("Crusher", 110.0)])
        };
        let p = plan(&i).unwrap();
        assert_eq!(p.steps[0].suggestion, None);
        assert!(report_text(&i, &p).contains("too weak"));
        assert!(plan(&input(vec![])).is_err());
        assert!(plan(&input(vec![dol("x", 0.0)])).is_err());
    }
}
