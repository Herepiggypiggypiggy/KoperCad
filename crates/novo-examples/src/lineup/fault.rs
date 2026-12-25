//! Short circuit at the motor end of every feeder of a lineup: the prospective current there from
//! the supply and the motor cable, compared with the breaking capacity of the motor protection,
//! and the smallest current compared with what the magnetic release needs to trip.
//!
//! Design aid, estimate. The supply is taken as a pure reactance from its short-circuit current at
//! the bus (voltage factor 1), the cable by its resistance and a reactance per metre; the
//! breaking-capacity and release limits are planning values. No short-circuit standard is held.

use std::fmt::Write as _;

use super::LineupError;

/// A feeder as the check needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct FeederFault {
    pub name: String,
    pub kw: f64,
    pub cable_mm2: f64,
    pub cable_m: f64,
    /// Largest setting of the motor protection, A; `None` when the part gives none.
    pub setting_max_a: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaultInput {
    pub volts: f64,
    /// Prospective short-circuit current at the bus, kA.
    pub ik_bus_ka: f64,
    /// Breaking capacity of the motor protection, kA (typed or from its part).
    pub breaking_ka: f64,
    /// The bus current can be this much smaller at the minimum of the supply (0 to 1).
    pub min_supply: f64,
    pub feeders: Vec<FeederFault>,
}

/// Cable resistivity of copper at 20 C and at 80 C, ohm mm2 per metre.
const RHO_COLD: f64 = 0.0172;
const RHO_HOT: f64 = 0.0225;
/// Cable reactance, ohm per metre (planning value for a multicore cable).
const X_CABLE: f64 = 0.00008;
/// Magnetic release of a motor protection breaker trips at this many times its largest setting
/// (planning value).
pub const RELEASE_X: f64 = 13.0;
/// Contribution of running motors to the bus current in the first cycles, times the rated current
/// of the motors that run (planning value).
pub const MOTOR_X: f64 = 4.5;

#[derive(Debug, Clone, PartialEq)]
pub struct FeederResult {
    pub name: String,
    /// Largest three-phase current at the motor end, kA.
    pub ik_max_ka: f64,
    /// Smallest current at the motor end, kA.
    pub ik_min_ka: f64,
    pub breaking_ok: bool,
    /// Smallest current against what the release needs; `None` without a setting.
    pub release_ok: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaultResult {
    pub feeders: Vec<FeederResult>,
    /// What the protection at the bus sees: the supply plus the motors (running share `running`), kA.
    pub bus_with_motors_ka: f64,
    pub notes: Vec<String>,
}

fn check(i: &FaultInput) -> Result<(), LineupError> {
    if !(i.volts > 0.0 && i.ik_bus_ka > 0.0 && i.breaking_ka > 0.0) {
        return Err(LineupError(
            "voltage, bus current and breaking capacity must be above 0".into(),
        ));
    }
    if !(0.0 < i.min_supply && i.min_supply <= 1.0) {
        return Err(LineupError(
            "the minimum supply share is above 0, at most 1".into(),
        ));
    }
    if i.feeders.is_empty() {
        return Err(LineupError("no feeders to check".into()));
    }
    if i.feeders
        .iter()
        .any(|f| !(f.cable_mm2 > 0.0 && f.cable_m >= 0.0 && f.kw > 0.0))
    {
        return Err(LineupError(
            "every feeder needs a cable section, a length and a power".into(),
        ));
    }
    Ok(())
}

fn current_ka(volts: f64, r: f64, x: f64) -> f64 {
    volts / (3f64.sqrt() * r.hypot(x)) / 1000.0
}

/// The check.
pub fn check_faults(i: &FaultInput) -> Result<FaultResult, LineupError> {
    check(i)?;
    // Supply as a reactance, at the maximum and at the minimum.
    let xs_max = i.volts / (3f64.sqrt() * i.ik_bus_ka * 1000.0);
    let xs_min = xs_max / i.min_supply;
    let mut out = Vec::new();
    for f in &i.feeders {
        let r_cold = RHO_COLD * f.cable_m / f.cable_mm2;
        let r_hot = RHO_HOT * f.cable_m / f.cable_mm2;
        let xc = X_CABLE * f.cable_m;
        let ik_max = current_ka(i.volts, r_cold, xs_max + xc);
        let ik_min = current_ka(i.volts, r_hot, xs_min + xc);
        out.push(FeederResult {
            name: f.name.clone(),
            ik_max_ka: ik_max,
            ik_min_ka: ik_min,
            breaking_ok: ik_max <= i.breaking_ka,
            release_ok: f
                .setting_max_a
                .map(|a| ik_min * 1000.0 >= RELEASE_X * a * 1.25),
        });
    }
    let running_a: f64 = i.feeders.iter().map(|f| f.kw * 1.8).sum();
    let bus_with_motors = i.ik_bus_ka + MOTOR_X * running_a / 1000.0;
    let mut notes = Vec::new();
    if out.iter().any(|f| !f.breaking_ok) {
        notes.push(format!(
            "At least one motor end sees more than the {:.0} kA breaking capacity: back-up protection, a higher rated breaker or a longer cable",
            i.breaking_ka
        ));
    }
    if out.iter().any(|f| f.release_ok == Some(false)) {
        notes.push(
            "At least one feeder is too long for its magnetic release to trip at the smallest fault current: a larger cable or a lower setting".into(),
        );
    }
    Ok(FaultResult {
        feeders: out,
        bus_with_motors_ka: bus_with_motors,
        notes,
    })
}

/// The report as plain text.
pub fn report_text(i: &FaultInput, r: &FaultResult) -> String {
    let mut out = String::new();
    out.push_str("Short circuit at the motor ends (estimate, planning values)\n");
    let _ = writeln!(
        out,
        "{:.0} V, bus current {:.1} kA (down to {:.0} % at the supply minimum), motor protection breaking capacity {:.0} kA",
        i.volts,
        i.ik_bus_ka,
        i.min_supply * 100.0,
        i.breaking_ka
    );
    let _ = writeln!(
        out,
        "With the running motors adding {:.1} times their rated current, the bus sees about {:.1} kA in the first cycles\n",
        MOTOR_X, r.bus_with_motors_ka
    );
    for (f, c) in r.feeders.iter().zip(&i.feeders) {
        let release = match f.release_ok {
            Some(true) => "release trips".to_owned(),
            Some(false) => "RELEASE MAY NOT TRIP".to_owned(),
            None => "no release value".to_owned(),
        };
        let _ = writeln!(
            out,
            "{}: {:.0} m of {:.1} mm2, max {:.2} kA ({}), min {:.2} kA ({})",
            f.name,
            c.cable_m,
            c.cable_mm2,
            f.ik_max_ka,
            if f.breaking_ok {
                "within breaking capacity"
            } else {
                "ABOVE breaking capacity"
            },
            f.ik_min_ka,
            release
        );
    }
    for n in &r.notes {
        let _ = writeln!(out, "\nAttention: {n}");
    }
    out.push_str("\nThe supply is a pure reactance, the cable has resistance and 0.08 mohm per metre of reactance, the magnetic release trips at 13 times the largest setting with a quarter margin, running motors add 4.5 times their rated current: all planning values. A network calculation and the maker's breaker data decide.\n");
    out
}

/// The conductor section of a cable article such as `CABLE-4G2.5` or `CABLE-7G1.5`: the number
/// after the `G`. `None` when the text has no such part.
pub fn mm2_of_article(article: &str) -> Option<f64> {
    let (_, rest) = article.split_once('G')?;
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.parse().ok().filter(|v: &f64| *v > 0.0)
}

/// The largest value of a setting range such as `3.5-5 A`.
pub fn setting_max_a(range: &str) -> Option<f64> {
    let (_, hi) = range.split_once('-')?;
    hi.trim().trim_end_matches('A').trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feeder(name: &str, mm2: f64, m: f64) -> FeederFault {
        FeederFault {
            name: name.into(),
            kw: 7.5,
            cable_mm2: mm2,
            cable_m: m,
            setting_max_a: Some(16.0),
        }
    }

    fn input(feeders: Vec<FeederFault>) -> FaultInput {
        FaultInput {
            volts: 400.0,
            ik_bus_ka: 25.0,
            breaking_ka: 25.0,
            min_supply: 0.6,
            feeders,
        }
    }

    #[test]
    fn at_the_bus_end_the_current_is_the_bus_current() {
        let r = check_faults(&input(vec![feeder("Short", 2.5, 0.0)])).unwrap();
        assert!((r.feeders[0].ik_max_ka - 25.0).abs() < 1e-6);
        assert!(
            (r.feeders[0].ik_min_ka - 15.0).abs() < 1e-6,
            "{}",
            r.feeders[0].ik_min_ka
        );
    }

    #[test]
    fn a_long_cable_by_hand() {
        // 50 m of 2.5 mm2 cold: R = 0.0172*50/2.5 = 0.344 ohm; X = 0.0092 + supply 0.009238.
        // Ik = 400 / (sqrt(3) * hypot(0.344, 0.018438)) = 0.671 kA.
        let r = check_faults(&input(vec![feeder("Far", 2.5, 50.0)])).unwrap();
        assert!(
            (r.feeders[0].ik_max_ka - 0.671).abs() < 0.005,
            "{}",
            r.feeders[0].ik_max_ka
        );
    }

    #[test]
    fn current_falls_with_the_length_and_the_release_stops_tripping() {
        let near = check_faults(&input(vec![feeder("N", 2.5, 10.0)])).unwrap();
        let far = check_faults(&input(vec![feeder("F", 2.5, 200.0)])).unwrap();
        assert!(near.feeders[0].ik_max_ka > far.feeders[0].ik_max_ka);
        assert_eq!(near.feeders[0].release_ok, Some(true));
        assert_eq!(far.feeders[0].release_ok, Some(false));
        assert!(far.notes.iter().any(|n| n.contains("too long")));
    }

    #[test]
    fn breaking_capacity_is_compared_with_the_largest_current() {
        let mut i = input(vec![feeder("Near", 6.0, 1.0)]);
        i.breaking_ka = 10.0;
        let r = check_faults(&i).unwrap();
        assert!(!r.feeders[0].breaking_ok);
        assert!(report_text(&i, &r).contains("ABOVE breaking capacity"));
        assert!(r.notes[0].contains("breaking capacity"));
    }

    #[test]
    fn articles_and_ranges_are_read() {
        assert_eq!(mm2_of_article("CABLE-4G2.5"), Some(2.5));
        assert_eq!(mm2_of_article("CABLE-7G1.5"), Some(1.5));
        assert_eq!(mm2_of_article("CABLE-4G10"), Some(10.0));
        assert_eq!(mm2_of_article("PLAN-XYZ"), None);
        assert_eq!(setting_max_a("3.5-5 A"), Some(5.0));
        assert_eq!(setting_max_a("14-20 A"), Some(20.0));
        assert_eq!(setting_max_a(""), None);
    }

    #[test]
    fn the_motors_add_to_the_bus_and_nonsense_is_refused() {
        let r = check_faults(&input(vec![feeder("A", 2.5, 10.0), feeder("B", 2.5, 10.0)])).unwrap();
        // two 7.5 kW: 27 A, times 4.5 = 0.1215 kA on top of 25.
        assert!((r.bus_with_motors_ka - 25.1215).abs() < 1e-6);
        assert!(check_faults(&input(vec![])).is_err());
        assert!(check_faults(&input(vec![feeder("Z", 0.0, 5.0)])).is_err());
    }
}
