//! Power quality planning figures: the harmonic current of rectifier drives
//! and the neutral of a circuit with third harmonics.
//!
//! Nothing here is a measurement. The drive figures are typical values for
//! the kind of input stage, not a standard's: the maker's data sheet has the
//! real one. The neutral rule is NEN 1010 (IEC 60364-5-52) table 52.E.1,
//! for four- and five-core cables with a balanced three-phase load.

use std::collections::BTreeSet;

use novo_core::{Project, SymbolRole};

use crate::calc_checks::device_number;

/// The input stage of a drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrontEnd {
    #[default]
    SixPulse,
    SixPulseReactor,
    TwelvePulse,
    ActiveFrontEnd,
}

impl FrontEnd {
    pub const ALL: [FrontEnd; 4] = [
        FrontEnd::SixPulse,
        FrontEnd::SixPulseReactor,
        FrontEnd::TwelvePulse,
        FrontEnd::ActiveFrontEnd,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FrontEnd::SixPulse => "6-pulse, no reactor",
            FrontEnd::SixPulseReactor => "6-pulse with line reactor or DC choke",
            FrontEnd::TwelvePulse => "12-pulse",
            FrontEnd::ActiveFrontEnd => "Active front end",
        }
    }

    /// Typical THDi at full load, percent of the fundamental: the middle
    /// and the usual range.
    pub fn typical_thdi_pct(self) -> (f64, f64, f64) {
        match self {
            FrontEnd::SixPulse => (100.0, 90.0, 120.0),
            FrontEnd::SixPulseReactor => (40.0, 35.0, 45.0),
            FrontEnd::TwelvePulse => (12.0, 8.0, 15.0),
            FrontEnd::ActiveFrontEnd => (5.0, 3.0, 5.0),
        }
    }
}

/// Device or part key: the input current of a drive, A, from its data sheet.
pub const INPUT_CURRENT_A: &str = "input_current_a";
/// Fundamental power factor times efficiency assumed when a drive's input
/// current is worked out from its power: an estimate.
pub const DRIVE_PF_EFFICIENCY: f64 = 0.95;

/// The frequency drives of a project and what they draw.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProjectDrives {
    /// Sum of the fundamental input currents, A.
    pub input_a: f64,
    /// Tag and current of every drive counted; `true` when the current was
    /// worked out from the power.
    pub drives: Vec<(String, f64, bool)>,
    /// Drives with neither an input current nor a power.
    pub unknown: Vec<String>,
}

fn is_drive(symbol: &str) -> bool {
    symbol == "iec/drives/frequency_converter" || symbol.starts_with("iec/modules/drive_vfd")
}

/// `line_voltage` is the supply the drives hang on, V.
pub fn project_drives(project: &Project, line_voltage: f64) -> ProjectDrives {
    let mut seen = BTreeSet::new();
    let mut out = ProjectDrives::default();
    for symbol in project.symbols().filter(|s| is_drive(&s.symbol.0)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !seen.insert(device) {
            continue;
        }
        let tag = project
            .device(device)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        let stated = |key| device_number(project, device, key).filter(|v| *v > 0.0);
        let current = stated(INPUT_CURRENT_A).map(|a| (a, false)).or_else(|| {
            let kw = stated("power_kw")?;
            (line_voltage > 0.0).then(|| {
                let a = kw * 1000.0 / (3.0_f64.sqrt() * line_voltage * DRIVE_PF_EFFICIENCY);
                (a, true)
            })
        });
        match current {
            Some((a, estimated)) => {
                out.input_a += a;
                out.drives.push((tag, a, estimated));
            }
            None => out.unknown.push(tag),
        }
    }
    out
}

/// The harmonic current of drives and linear loads on one supply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Harmonics {
    /// Harmonic current, A rms.
    pub harmonic_a: f64,
    /// THDi at the supply, percent of the fundamental.
    pub thdi_pct: f64,
    /// The rms current the cable and transformer carry, A.
    pub rms_a: f64,
}

/// Adds the currents without their phase angles: the fundamentals
/// arithmetically and the harmonics arithmetically. `None` for a current
/// that is negative or not a number, or no current at all.
pub fn harmonics(drive_a: f64, front_end: FrontEnd, linear_a: f64) -> Option<Harmonics> {
    let valid = |a: f64| a.is_finite() && a >= 0.0;
    if !valid(drive_a) || !valid(linear_a) || drive_a + linear_a <= 0.0 {
        return None;
    }
    let fundamental = drive_a + linear_a;
    let harmonic = drive_a * front_end.typical_thdi_pct().0 / 100.0;
    Some(Harmonics {
        harmonic_a: harmonic,
        thdi_pct: 100.0 * harmonic / fundamental,
        rms_a: fundamental.hypot(harmonic),
    })
}

/// What NEN 1010 table 52.E.1 says about a four- or five-core cable whose
/// neutral carries third harmonics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Neutral {
    /// Neutral current, A: three times the third-harmonic current of a phase.
    pub neutral_a: f64,
    /// Whether the cable is sized on the neutral current.
    pub sized_on_neutral: bool,
    /// The reduction factor of the table.
    pub factor: f64,
    /// The current the cable's ordinary three-loaded-conductor rating must
    /// reach, A.
    pub required_rating_a: f64,
}

/// `phase_a` is the design current of a phase, `third_pct` the share of the
/// third harmonic in it. `None` for values that are not positive numbers or a
/// share above 100 %.
pub fn neutral(phase_a: f64, third_pct: f64) -> Option<Neutral> {
    if !(phase_a.is_finite() && phase_a > 0.0 && (0.0..=100.0).contains(&third_pct)) {
        return None;
    }
    let neutral_a = 3.0 * phase_a * third_pct / 100.0;
    let (sized_on_neutral, factor) = if third_pct <= 15.0 {
        (false, 1.0)
    } else if third_pct <= 33.0 {
        (false, 0.86)
    } else if third_pct <= 45.0 {
        (true, 0.86)
    } else {
        (true, 1.0)
    };
    let carried = if sized_on_neutral { neutral_a } else { phase_a };
    Some(Neutral {
        neutral_a,
        sized_on_neutral,
        factor,
        required_rating_a: carried / factor,
    })
}

/// The burden on a metering current transformer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CtBurden {
    /// Resistance of both leads, ohm, copper at 40 degrees C.
    pub lead_ohm: f64,
    pub lead_va: f64,
    /// Leads and instruments together, VA.
    pub total_va: f64,
    /// Total as a percentage of the rated burden.
    pub loading_pct: f64,
    /// The longest one-way lead that stays within the rating, m; `None` when
    /// the instruments alone are above it.
    pub longest_m: Option<f64>,
}

/// `secondary_a` is the rated secondary current (1 or 5 A), `length_m` the
/// one-way lead, `section_mm2` its cross-section, `instruments_va` what the
/// meters take and `rated_va` the transformer's rated burden. The leads are
/// taken as two conductors and their reactance is left out.
pub fn ct_burden(
    secondary_a: f64,
    length_m: f64,
    section_mm2: f64,
    instruments_va: f64,
    rated_va: f64,
) -> Option<CtBurden> {
    let positive = |v: f64| v.is_finite() && v > 0.0;
    let not_negative = |v: f64| v.is_finite() && v >= 0.0;
    if !positive(secondary_a)
        || !positive(section_mm2)
        || !positive(rated_va)
        || !not_negative(length_m)
        || !not_negative(instruments_va)
    {
        return None;
    }
    let ohm_per_m = 2.0 * crate::calc::copper_resistivity(40.0) / section_mm2;
    let lead_ohm = ohm_per_m * length_m;
    let lead_va = secondary_a * secondary_a * lead_ohm;
    let total_va = lead_va + instruments_va;
    let spare = rated_va - instruments_va;
    Some(CtBurden {
        lead_ohm,
        lead_va,
        total_va,
        loading_pct: 100.0 * total_va / rated_va,
        longest_m: (spare >= 0.0).then_some(spare / (secondary_a * secondary_a * ohm_per_m)),
    })
}

/// Harmonic orders a capacitor bank must not resonate near: the large ones
/// of six-pulse rectifiers.
pub const RESONANCE_ORDERS: [u32; 4] = [5, 7, 11, 13];
/// How close to an order counts as near, as a share of the order. A planning
/// margin, not a standard's figure.
pub const RESONANCE_MARGIN: f64 = 0.10;

/// Where a power factor correction bank resonates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resonance {
    /// The order: a multiple of the mains frequency.
    pub order: f64,
    pub hz: f64,
    /// The large harmonic it is near, if any.
    pub near: Option<u32>,
}

fn resonance_at(order: f64, mains_hz: f64) -> Resonance {
    Resonance {
        order,
        hz: order * mains_hz,
        near: RESONANCE_ORDERS
            .into_iter()
            .find(|&n| (order - f64::from(n)).abs() <= RESONANCE_MARGIN * f64::from(n)),
    }
}

/// The short-circuit power at the bus behind a transformer, MVA, from its
/// rating and short-circuit voltage; the network above it is left out, which
/// puts the figure on the high side.
pub fn transformer_fault_mva(kva: f64, uk_percent: f64) -> Option<f64> {
    (kva.is_finite() && kva > 0.0 && uk_percent.is_finite() && uk_percent > 0.0)
        .then_some(kva / 1000.0 / (uk_percent / 100.0))
}

/// The parallel resonance of a capacitor bank of `bank_kvar` with a supply of
/// `fault_mva` short-circuit power: order = sqrt(Ssc / Qc).
pub fn parallel_resonance(fault_mva: f64, bank_kvar: f64, mains_hz: f64) -> Option<Resonance> {
    let positive = |v: f64| v.is_finite() && v > 0.0;
    (positive(fault_mva) && positive(bank_kvar) && positive(mains_hz))
        .then(|| resonance_at((fault_mva * 1000.0 / bank_kvar).sqrt(), mains_hz))
}

/// A bank with a series reactor of `reactor_pct` of the capacitor's reactance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detuned {
    /// Series resonance of reactor and capacitor: order = 1 / sqrt(p).
    pub tuned: Resonance,
    /// The capacitor sees more than the mains voltage: U / (1 - p).
    pub capacitor_voltage_pct: f64,
}

pub fn detuned(reactor_pct: f64, mains_hz: f64) -> Option<Detuned> {
    if !(reactor_pct.is_finite() && reactor_pct > 0.0 && reactor_pct < 50.0) || mains_hz <= 0.0 {
        return None;
    }
    let p = reactor_pct / 100.0;
    Some(Detuned {
        tuned: resonance_at(1.0 / p.sqrt(), mains_hz),
        capacitor_voltage_pct: 100.0 / (1.0 - p),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example of NEN 1010 52.E.2: a 39 A load.
    #[test]
    fn neutral_rule_gives_the_standards_worked_example() {
        for (share, wanted) in [(20.0, 45.3), (40.0, 54.4), (50.0, 58.5)] {
            let n = neutral(39.0, share).unwrap();
            assert!(
                (n.required_rating_a - wanted).abs() < 0.1,
                "{share} %: {}",
                n.required_rating_a
            );
        }
        assert_eq!(neutral(39.0, 15.0).unwrap().required_rating_a, 39.0);
        assert!(neutral(39.0, 101.0).is_none());
        assert!(neutral(0.0, 20.0).is_none());
    }

    #[test]
    fn linear_load_dilutes_the_distortion_and_a_reactor_lowers_it() {
        let alone = harmonics(10.0, FrontEnd::SixPulse, 0.0).unwrap();
        assert_eq!(alone.thdi_pct, 100.0);
        assert!((alone.rms_a - 14.142).abs() < 0.001);
        let mixed = harmonics(10.0, FrontEnd::SixPulse, 30.0).unwrap();
        assert_eq!(mixed.thdi_pct, 25.0);
        let choked = harmonics(10.0, FrontEnd::SixPulseReactor, 0.0).unwrap();
        assert_eq!(choked.thdi_pct, 40.0);
        assert!(harmonics(0.0, FrontEnd::SixPulse, 0.0).is_none());
        assert!(harmonics(-1.0, FrontEnd::SixPulse, 3.0).is_none());
    }

    /// 5 A, 2.5 mm2 and 20 m: 40 m of copper is 0.298 ohm at 40 degrees C,
    /// 7.44 VA at 25 times the resistance.
    #[test]
    fn five_amp_leads_eat_the_burden() {
        let b = ct_burden(5.0, 20.0, 2.5, 1.0, 5.0).unwrap();
        assert!((b.lead_ohm - 0.2975).abs() < 0.001, "{}", b.lead_ohm);
        assert!((b.total_va - 8.44).abs() < 0.01, "{}", b.total_va);
        assert!(b.loading_pct > 100.0);
        let longest = b.longest_m.unwrap();
        let at_limit = ct_burden(5.0, longest, 2.5, 1.0, 5.0).unwrap();
        assert!((at_limit.loading_pct - 100.0).abs() < 1e-6);
        // 1 A takes a 25th of the lead burden.
        let one = ct_burden(1.0, 20.0, 2.5, 1.0, 5.0).unwrap();
        assert!((b.lead_va / one.lead_va - 25.0).abs() < 1e-9);
        assert!(
            ct_burden(5.0, 20.0, 2.5, 6.0, 5.0)
                .unwrap()
                .longest_m
                .is_none()
        );
        assert!(ct_burden(5.0, 20.0, 0.0, 1.0, 5.0).is_none());
    }

    /// 630 kVA with uk 6 % is 10.5 MVA; with 420 kvar the bank resonates on
    /// the fifth harmonic, with 100 kvar near the eleventh.
    #[test]
    fn a_bank_resonates_where_the_square_root_says() {
        let ssc = transformer_fault_mva(630.0, 6.0).unwrap();
        assert!((ssc - 10.5).abs() < 1e-9);
        let bad = parallel_resonance(ssc, 420.0, 50.0).unwrap();
        assert!((bad.order - 5.0).abs() < 1e-9 && bad.near == Some(5));
        assert!((bad.hz - 250.0).abs() < 1e-9);
        let fine = parallel_resonance(ssc, 100.0, 50.0).unwrap();
        assert!((fine.order - 10.247).abs() < 0.001, "{}", fine.order);
        assert_eq!(fine.near, Some(11));
        assert!(parallel_resonance(ssc, 0.0, 50.0).is_none());
    }

    /// The usual 7 % reactor tunes to 189 Hz, under the fifth harmonic.
    #[test]
    fn a_seven_percent_reactor_tunes_below_the_fifth() {
        let d = detuned(7.0, 50.0).unwrap();
        assert!((d.tuned.hz - 188.98).abs() < 0.05, "{}", d.tuned.hz);
        assert_eq!(d.tuned.near, None);
        assert!((d.capacitor_voltage_pct - 107.53).abs() < 0.01);
        assert!(detuned(0.0, 50.0).is_none());
    }
}
