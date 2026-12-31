//! Short circuit at the motor end of every feeder of a lineup. The breaker sits at the bus end of
//! the cable and has to clear a fault at its own terminals, so the breaking capacity is compared
//! with the current at the bus. The magnetic release is compared with the smallest current, an
//! earth fault at the motor end (phase conductor and a protective conductor of the section `pe_mm2`
//! in the loop).
//!
//! Design aid, estimate. The supply is taken as a pure reactance from its short-circuit current at
//! the bus (voltage factor 1), the cable by its resistance and a reactance per metre; the
//! breaking-capacity and release limits are planning values. No short-circuit standard is held.

use std::fmt::Write as _;

use super::LineupError;
use super::starting::StartKind;

/// A feeder as the check needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct FeederFault {
    pub name: String,
    pub kw: f64,
    pub cable_mm2: f64,
    pub cable_m: f64,
    /// Largest setting of the motor protection, A; `None` when the part gives none.
    pub setting_max_a: Option<f64>,
    /// How the motor is started. Behind a frequency drive the inverter limits the motor-end current
    /// and the motor does not feed the bus; a soft starter is bypassed when running, so it counts
    /// like a direct start.
    pub start: StartKind,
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

/// Cable resistivity of copper at 20 C and at about 98 C (0.0213 is the value at 80 C), ohm mm2
/// per metre: the hot value is a little on the safe side for the earth-fault loop.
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
/// What an inverter lets through to the motor in a fault at the motor end, times the rated current
/// of the motor (planning value: the inverter limits or switches off).
pub const DRIVE_LIMIT_X: f64 = 1.5;

#[derive(Debug, Clone, PartialEq)]
pub struct FeederResult {
    pub name: String,
    /// Largest three-phase current at the motor end, kA (information: the breaker itself sees the
    /// bus current).
    pub ik_max_ka: f64,
    /// Smallest current at the motor end, kA: an earth fault through the phase conductor and a
    /// protective conductor of the section `pe_mm2` gives, at the supply minimum.
    pub ik_min_ka: f64,
    /// The highest current the report gives (the bus with the running motors) is within the breaking
    /// capacity.
    pub breaking_ok: bool,
    /// Smallest current against what the release needs; `None` without a setting, and behind a
    /// frequency drive, where the breaker at the bus does not see a fault at the motor.
    pub release_ok: Option<bool>,
    /// The motor hangs on a frequency drive: the currents above are what the inverter lets through.
    pub behind_drive: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaultResult {
    pub feeders: Vec<FeederResult>,
    /// What the protection at the bus sees: the supply plus the running motors that are not behind a frequency drive, kA.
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

/// Section of the protective conductor of a motor cable for a phase section, mm2 (planning rule).
pub fn pe_mm2(phase_mm2: f64) -> f64 {
    if phase_mm2 <= 16.0 {
        phase_mm2
    } else if phase_mm2 <= 35.0 {
        16.0
    } else {
        phase_mm2 / 2.0
    }
}

/// The check.
pub fn check_faults(i: &FaultInput) -> Result<FaultResult, LineupError> {
    check(i)?;
    // Supply as a reactance, at the maximum and at the minimum.
    let xs_max = i.volts / (3f64.sqrt() * i.ik_bus_ka * 1000.0);
    let xs_min = xs_max / i.min_supply;
    // What the protection at the bus sees: the supply plus the running motors. Motors behind a
    // frequency drive do not feed the bus (the rectifier blocks it).
    let running_a: f64 = i
        .feeders
        .iter()
        .filter(|f| f.start != StartKind::Drive)
        .map(|f| f.kw * super::starting::amps_per_kw(i.volts))
        .sum();
    let bus_with_motors = i.ik_bus_ka + MOTOR_X * running_a / 1000.0;
    let mut out = Vec::new();
    for f in &i.feeders {
        let r_cold = RHO_COLD * f.cable_m / f.cable_mm2;
        let r_hot = RHO_HOT * f.cable_m / f.cable_mm2;
        let xc = X_CABLE * f.cable_m;
        let ik_max = current_ka(i.volts, r_cold, xs_max + xc);
        // Earth fault: phase to PE through the cable. The protective conductor is as big as the phase
        // conductor up to 16 mm2, 16 mm2 up to 35 mm2 and half the phase section above (the usual
        // reduced conductor of a power cable; a planning rule, the cable's data decides), so the loop
        // resistance is the phase's plus the protective conductor's; the reactance counts twice
        // (planning); the voltage is phase to earth.
        let r_pe = RHO_HOT * f.cable_m / pe_mm2(f.cable_mm2);
        let ik_min = i.volts / 3f64.sqrt() / (r_hot + r_pe).hypot(xs_min + 2.0 * xc) / 1000.0;
        let behind_drive = f.start == StartKind::Drive;
        let drive_ka = DRIVE_LIMIT_X * f.kw * super::starting::amps_per_kw(i.volts) / 1000.0;
        out.push(FeederResult {
            name: f.name.clone(),
            ik_max_ka: if behind_drive {
                drive_ka.min(ik_max)
            } else {
                ik_max
            },
            ik_min_ka: if behind_drive {
                drive_ka.min(ik_min)
            } else {
                ik_min
            },
            // The breaker clears a fault at its own terminals, where the bus current is with the
            // running motors; the report states that figure, so the check judges it.
            breaking_ok: bus_with_motors <= i.breaking_ka,
            release_ok: if behind_drive {
                None
            } else {
                f.setting_max_a
                    .map(|a| ik_min * 1000.0 >= RELEASE_X * a * 1.25)
            },
            behind_drive,
        });
    }
    let mut notes = Vec::new();
    if out.iter().any(|f| !f.breaking_ok) {
        notes.push(format!(
            "The bus current with the running motors, {:.1} kA, is above the {:.1} kA breaking capacity of the motor protection, which has to clear a fault at its own terminals: back-up protection or a breaker with a higher breaking capacity (a longer cable does not help)",
            shown_above(bus_with_motors, i.breaking_ka),
            i.breaking_ka
        ));
    }
    if out.iter().any(|f| f.release_ok == Some(false)) {
        notes.push(
            "At least one feeder is too long for its magnetic release to trip at the smallest fault current (an earth fault at the motor): a larger cable, or a breaker whose setting range ends lower (the release is judged at 13 times the largest setting of the range, so turning the setting down changes nothing)".into(),
        );
    }
    Ok(FaultResult {
        feeders: out,
        bus_with_motors_ka: bus_with_motors,
        notes,
    })
}

/// A feeder the fault check could not take, for the sentence about its motor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeftOut {
    /// The motor power in kW when it is known.
    pub kw: Option<f64>,
    /// Whether the motor sits behind a frequency drive (it adds nothing to the bus current).
    pub drive: bool,
}

/// The sentence that says which motors the bus current leaves out because their feeder could not
/// be checked. Drives add nothing to the bus current, so only the other feeders count: none, no
/// sentence; otherwise the known power and how many have no known power.
pub fn left_out_motors_text(left: &[LeftOut]) -> Option<String> {
    let direct: Vec<&LeftOut> = left.iter().filter(|f| !f.drive).collect();
    if direct.is_empty() {
        return None;
    }
    let known: f64 = direct.iter().filter_map(|f| f.kw).sum();
    let unknown = direct.iter().filter(|f| f.kw.is_none()).count();
    let mut parts = Vec::new();
    if known > 0.0 {
        parts.push(format!("{known:.1} kW of them known"));
    }
    if unknown > 0 {
        parts.push(format!("{unknown} with no known power"));
    }
    Some(format!(
        "The motors of these feeders are not in the bus current above: {}.\n",
        parts.join(", ")
    ))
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
        "With the running motors adding {:.1} times their rated current (not those behind a frequency drive), the bus sees about {:.1} kA in the first cycles\n",
        MOTOR_X,
        shown(r.bus_with_motors_ka, i.breaking_ka)
    );
    for (f, c) in r.feeders.iter().zip(&i.feeders) {
        let release = match f.release_ok {
            Some(true) => "release trips".to_owned(),
            Some(false) => "RELEASE MAY NOT TRIP".to_owned(),
            None => "no release value".to_owned(),
        };
        let breaking = if f.breaking_ok {
            "bus current with the motors within breaking capacity"
        } else {
            "bus current with the motors ABOVE breaking capacity"
        };
        if f.behind_drive {
            let _ = writeln!(
                out,
                "{}: {:.0} m of {:.1} mm2, behind a frequency drive: the inverter limits a fault at the motor end to about {:.2} kA ({:.1} times the rated current), the breaker at the bus does not see it and the motor does not feed the bus; {}",
                f.name, c.cable_m, c.cable_mm2, f.ik_max_ka, DRIVE_LIMIT_X, breaking
            );
            continue;
        }
        let _ = writeln!(
            out,
            "{}: {:.0} m of {:.1} mm2, three-phase {:.2} kA at the motor end ({}), earth fault {:.2} kA ({})",
            f.name, c.cable_m, c.cable_mm2, f.ik_max_ka, breaking, f.ik_min_ka, release
        );
    }
    for n in &r.notes {
        let _ = writeln!(out, "\nAttention: {n}");
    }
    out.push_str("\nThe supply is a pure reactance, the cable has resistance and 0.08 mohm per metre of reactance, the earth-fault loop is the phase conductor and a protective conductor of the same section up to 16 mm2, 16 mm2 up to 35 mm2 and half the phase section above, the magnetic release trips at 13 times the largest setting with a quarter margin (where only a motor current or a set point is known, that value stands for the largest setting, and the breaker's range can end higher: then the release is less sure than it says), running motors add 4.5 times their rated current (motors behind a frequency drive add nothing, and the inverter limits the current at the motor end to 1.5 times the rated current; soft starters are bypassed when running and count like direct starts): all planning values. A network calculation and the maker's breaker data decide.\n");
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
pub fn setting_max_a(text: &str) -> Option<f64> {
    // The number at the start of a piece of text: "10 A" is 10.
    fn first_number(s: &str) -> Option<f64> {
        let s = s.trim_start();
        let end = s
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(s.len());
        s[..end].parse().ok().filter(|v: &f64| *v > 0.0)
    }
    // "7-10 A, set 8.5 A" is a range with its set point: the range's largest value counts.
    // "7.6 A (motor current)" is one value; "set 8.5 A" alone is the set point.
    let head = text.split(',').next()?.trim();
    let head = head.strip_prefix("set ").unwrap_or(head);
    match head.split_once('-') {
        Some((_, hi)) => first_number(hi),
        None => first_number(head),
    }
}

/// A current shown with one decimal that is known to be above `limit_ka`: rounded to the nearest
/// 0.1 kA, or up to the next one when the nearest would read as not above the limit
/// (25.04 kA against 25 kA reads "25.1 kA", not "25.0 kA"; 25.1215 kA reads "25.1 kA").
fn shown_above(ka: f64, limit_ka: f64) -> f64 {
    let near = (ka * 10.0).round() / 10.0;
    if near > limit_ka {
        near
    } else {
        (ka * 10.0 - 1e-9).ceil() / 10.0
    }
}

/// A current for a report line: as it is, unless it is above `limit_ka`, then [`shown_above`].
fn shown(ka: f64, limit_ka: f64) -> f64 {
    if ka > limit_ka {
        shown_above(ka, limit_ka)
    } else {
        ka
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_out_feeders_that_are_drives_alone_make_no_sentence() {
        let drive = LeftOut {
            kw: Some(7.5),
            drive: true,
        };
        assert_eq!(left_out_motors_text(&[drive]), None);
        assert_eq!(left_out_motors_text(&[]), None);
    }

    #[test]
    fn left_out_feeders_say_the_known_power_and_how_many_are_unknown() {
        let direct = |kw| LeftOut { kw, drive: false };
        assert_eq!(
            left_out_motors_text(&[direct(Some(7.5)), direct(Some(2.2))]).unwrap(),
            "The motors of these feeders are not in the bus current above: 9.7 kW of them known.\n"
        );
        assert_eq!(
            left_out_motors_text(&[direct(None), direct(None)]).unwrap(),
            "The motors of these feeders are not in the bus current above: 2 with no known power.\n"
        );
        // A drive in the mix adds nothing and is not counted either way.
        let drive = LeftOut {
            kw: Some(11.0),
            drive: true,
        };
        assert_eq!(
            left_out_motors_text(&[direct(Some(4.0)), direct(None), drive]).unwrap(),
            "The motors of these feeders are not in the bus current above: 4.0 kW of them known, 1 with no known power.\n"
        );
    }

    fn feeder(name: &str, mm2: f64, m: f64) -> FeederFault {
        FeederFault {
            name: name.into(),
            kw: 7.5,
            cable_mm2: mm2,
            cable_m: m,
            setting_max_a: Some(16.0),
            start: StartKind::DirectOnLine,
        }
    }

    fn drive(name: &str, mm2: f64, m: f64) -> FeederFault {
        FeederFault {
            start: StartKind::Drive,
            ..feeder(name, mm2, m)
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
    fn the_running_motors_add_more_current_at_a_lower_voltage() {
        let f = feeder("Pump", 2.5, 10.0);
        let mut low = input(vec![f.clone()]);
        low.volts = 230.0;
        let a = check_faults(&low).unwrap().bus_with_motors_ka - low.ik_bus_ka;
        let b = check_faults(&input(vec![f.clone()]))
            .unwrap()
            .bus_with_motors_ka
            - 25.0;
        assert!((a / b - 400.0 / 230.0).abs() < 1e-9, "{a} {b}");
        let mut high = input(vec![f]);
        high.volts = 690.0;
        let c = check_faults(&high).unwrap().bus_with_motors_ka - high.ik_bus_ka;
        assert!((c / b - 400.0 / 690.0).abs() < 1e-9, "{c} {b}");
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
        // 50 m of 2.5 mm2 cold: R = 0.0172*50/2.5 = 0.344 ohm; X = cable 50*0.00008 = 0.004 + supply
        // 400/(sqrt(3)*25000) = 0.009238, so 0.013238. Ik = 400 / (sqrt(3) * hypot(0.344, 0.013238))
        // = 0.671 kA.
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
        assert!(
            report_text(&i, &r).contains("about 25.1 kA"),
            "same rounding as the note"
        );
        assert!(r.notes[0].contains("breaking capacity"));
    }

    #[test]
    fn the_breaker_clears_a_fault_at_its_own_terminals_so_a_long_cable_does_not_help() {
        // A 25 kA breaker on a 50 kA bus is above its breaking capacity however long the cable.
        let mut i = input(vec![feeder("Far", 2.5, 150.0)]);
        i.ik_bus_ka = 50.0;
        i.breaking_ka = 25.0;
        let r = check_faults(&i).unwrap();
        assert!(!r.feeders[0].breaking_ok);
        assert!(
            r.notes[0].contains("a longer cable does not help"),
            "{:?}",
            r.notes
        );
        // The same bus current within a 63 kA breaker is fine, with the motors' share on top.
        i.breaking_ka = 63.0;
        assert!(check_faults(&i).unwrap().feeders[0].breaking_ok);
    }

    #[test]
    fn a_reduced_protective_conductor_lowers_the_earth_fault_current() {
        assert_eq!(pe_mm2(10.0), 10.0);
        assert_eq!(pe_mm2(25.0), 16.0);
        assert_eq!(pe_mm2(70.0), 35.0);
        // 100 m of 70 mm2 against 100 m of 35 mm2 phase with a full-size PE of 35 mm2: the same loop
        // resistance (the 70 mm2 cable has the 35 mm2 PE), so the same current to within the phase part.
        let big = check_faults(&input(vec![feeder("Big", 70.0, 100.0)])).unwrap();
        let r = RHO_HOT * 100.0;
        let loop_r = r / 70.0 + r / 35.0;
        let full = RHO_HOT * 100.0 * 2.0 / 70.0;
        assert!(loop_r > full);
        let xs = 400.0 / (3f64.sqrt() * 25.0 * 1000.0) / 0.6;
        let expect = 400.0 / 3f64.sqrt() / loop_r.hypot(xs + 2.0 * X_CABLE * 100.0) / 1000.0;
        assert!(
            (big.feeders[0].ik_min_ka - expect).abs() < 1e-9,
            "{}",
            big.feeders[0].ik_min_ka
        );
    }

    #[test]
    fn the_smallest_current_is_an_earth_fault_about_half_the_three_phase_one() {
        // 80 m of 4 mm2 hot: R = 0.45 ohm; three-phase about 513 A, the earth-fault loop (phase plus
        // an equal PE) 0.9 ohm: about 256 A at phase voltage.
        let r = check_faults(&input(vec![feeder("Motor", 4.0, 80.0)])).unwrap();
        let min = r.feeders[0].ik_min_ka * 1000.0;
        assert!((min - 256.0).abs() < 4.0, "{min}");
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
        // What the lineup documents write: a range with its set point, a motor current, a set point.
        assert_eq!(setting_max_a("7-10 A, set 8.5 A"), Some(10.0));
        assert_eq!(setting_max_a("7.6 A (motor current)"), Some(7.6));
        assert_eq!(setting_max_a("set 8.5 A"), Some(8.5));
    }

    #[test]
    fn the_motors_add_to_the_bus_and_nonsense_is_refused() {
        let r = check_faults(&input(vec![feeder("A", 2.5, 10.0), feeder("B", 2.5, 10.0)])).unwrap();
        // two 7.5 kW: 27 A, times 4.5 = 0.1215 kA on top of 25.
        assert!((r.bus_with_motors_ka - 25.1215).abs() < 1e-6);
        assert!(check_faults(&input(vec![])).is_err());
        assert!(check_faults(&input(vec![feeder("Z", 0.0, 5.0)])).is_err());
    }

    #[test]
    fn the_breaking_capacity_is_judged_with_the_motors_the_report_names() {
        // 25 kA bus and a 25 kA breaker: two 7.5 kW motors run, 2 x 7.5 x 1.8 = 27 A, times 4.5 = 121.5 A,
        // so the bus sees 25.1215 kA, above the breaker's 25 kA.
        let i = input(vec![feeder("A", 2.5, 10.0), feeder("B", 2.5, 10.0)]);
        let r = check_faults(&i).unwrap();
        assert!((r.bus_with_motors_ka - 25.1215).abs() < 1e-6);
        assert!(r.feeders.iter().all(|f| !f.breaking_ok));
        assert!(r.notes[0].contains("25.1 kA"), "{:?}", r.notes);
        assert!(report_text(&i, &r).contains("ABOVE breaking capacity"));
        // A 36 kA breaker holds with and without the motors.
        let mut ok = i.clone();
        ok.breaking_ka = 36.0;
        assert!(
            check_faults(&ok)
                .unwrap()
                .feeders
                .iter()
                .all(|f| f.breaking_ok)
        );
    }

    #[test]
    fn a_motor_behind_a_drive_neither_feeds_the_bus_nor_counts_for_the_release() {
        // Two 7.5 kW motors on drives add nothing to the bus: 25 kA stays 25 kA, within a 25 kA breaker.
        let i = input(vec![drive("A", 2.5, 100.0), drive("B", 2.5, 100.0)]);
        let r = check_faults(&i).unwrap();
        assert!((r.bus_with_motors_ka - 25.0).abs() < 1e-9);
        assert!(r.feeders.iter().all(|f| f.breaking_ok && f.behind_drive));
        // The inverter lets through 1.5 times the rated current: 1.5 x 7.5 x 1.8 = 20.25 A.
        assert!((r.feeders[0].ik_max_ka - 0.02025).abs() < 1e-9);
        assert!((r.feeders[0].ik_min_ka - 0.02025).abs() < 1e-9);
        // The breaker at the bus does not see a fault behind the drive: no release verdict.
        assert_eq!(r.feeders[0].release_ok, None);
        assert!(r.notes.is_empty(), "{:?}", r.notes);
        let text = report_text(&i, &r);
        assert!(text.contains("behind a frequency drive"), "{text}");
        assert!(!text.contains("RELEASE MAY NOT TRIP"), "{text}");
        // One drive and one direct motor: only the direct one (13.5 A x 4.5) adds to the bus.
        let mixed =
            check_faults(&input(vec![drive("A", 2.5, 10.0), feeder("B", 2.5, 10.0)])).unwrap();
        assert!((mixed.bus_with_motors_ka - 25.06075).abs() < 1e-9);
    }
}

#[cfg(test)]
mod shown_above_tests {
    use super::shown_above;

    #[test]
    fn a_current_above_a_limit_is_shown_above_it() {
        assert_eq!(format!("{:.1}", shown_above(25.04, 25.0)), "25.1");
        assert_eq!(format!("{:.1}", shown_above(25.1215, 25.0)), "25.1");
        assert_eq!(format!("{:.1}", shown_above(30.26, 30.0)), "30.3");
    }
}
