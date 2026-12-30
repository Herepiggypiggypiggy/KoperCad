//! Power quality planning estimates: drive harmonics, the burden on a metering current transformer, and a
//! power factor correction bank against the supply.
//!
//! No standard for harmonic limits, capacitor banks or current transformer classes is used here (we hold no
//! readable copy of one). The burden, bank current, resonance order and detuning order are plain physics. The
//! drive distortion figures and the breaker setting factors are typical values from makers' application
//! guides, and every result built on them is an estimate that a measurement and the maker's data replace.
//! The one rule taken from a standard is the neutral with third harmonics: NEN 1010 (IEC 60364-5-52) table
//! 52.E.1, tested against the worked example of 52.E.2.

use std::collections::BTreeSet;

use novo_core::{DeviceId, Endpoint, Netlist, PotentialKind, Project, SymbolRole};

use crate::calc_checks::device_number;

/// Copper at about 30 °C, ohm mm² per metre.
pub const COPPER_OHM_MM2_PER_M: f64 = 0.0178;

/// The front end of a drive: what shapes the current it takes from the supply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontEnd {
    SixPulsePlain,
    Reactor3,
    Reactor5,
    PassiveFilter,
    TwelvePulse,
    EighteenPulse,
    ActiveFrontEnd,
}

impl FrontEnd {
    pub const ALL: [FrontEnd; 7] = [
        FrontEnd::SixPulsePlain,
        FrontEnd::Reactor3,
        FrontEnd::Reactor5,
        FrontEnd::PassiveFilter,
        FrontEnd::TwelvePulse,
        FrontEnd::EighteenPulse,
        FrontEnd::ActiveFrontEnd,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FrontEnd::SixPulsePlain => "Six-pulse, no reactor",
            FrontEnd::Reactor3 => "Six-pulse, 2 to 3 % line reactor",
            FrontEnd::Reactor5 => "Six-pulse, 5 % line reactor",
            FrontEnd::PassiveFilter => "Six-pulse, passive harmonic filter",
            FrontEnd::TwelvePulse => "12-pulse",
            FrontEnd::EighteenPulse => "18-pulse",
            FrontEnd::ActiveFrontEnd => "Active front end",
        }
    }

    /// Typical current distortion at full load, percent of the drive's fundamental current (low, high).
    pub fn typical_thdi_percent(self) -> (f64, f64) {
        match self {
            FrontEnd::SixPulsePlain => (90.0, 120.0),
            FrontEnd::Reactor3 => (35.0, 45.0),
            FrontEnd::Reactor5 => (33.0, 45.0),
            FrontEnd::PassiveFilter => (5.0, 10.0),
            FrontEnd::TwelvePulse => (9.0, 12.0),
            FrontEnd::EighteenPulse => (4.0, 6.0),
            FrontEnd::ActiveFrontEnd => (1.0, 5.0),
        }
    }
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
    // Either symbol set: match below the pack's name.
    symbol.split_once('/').is_some_and(|(_, name)| {
        name == "drives/frequency_converter" || name.starts_with("modules/drive_vfd")
    })
}

/// Motor efficiency assumed for a drive's input current, by the motor's power.
fn motor_efficiency(kw: f64) -> f64 {
    if kw <= 5.5 {
        0.85
    } else if kw <= 22.0 {
        0.90
    } else {
        0.93
    }
}

/// Whether the drive is fed from one line and the neutral.
fn single_phase(project: &Project, netlist: &Netlist, device: DeviceId) -> bool {
    let mut lines = BTreeSet::new();
    let mut neutral = false;
    for symbol in project.symbols_of_device(device) {
        for (index, pin) in symbol.pins.iter().enumerate() {
            if !pin.name.starts_with(['L', 'N']) {
                continue;
            }
            let Some(potential) = u16::try_from(index)
                .ok()
                .and_then(|i| netlist.net_of(Endpoint::pin(symbol.id, i)))
                .and_then(|n| netlist.net(n).potential())
                .and_then(|p| project.potential(p))
            else {
                continue;
            };
            match potential.kind {
                PotentialKind::Line => {
                    lines.insert(potential.id);
                }
                PotentialKind::Neutral => neutral = true,
                _ => {}
            }
        }
    }
    neutral && lines.len() == 1
}

/// `line_voltage` is the supply the drives hang on, V.
pub fn project_drives(project: &Project, line_voltage: f64) -> ProjectDrives {
    let mut seen = BTreeSet::new();
    let mut out = ProjectDrives::default();
    let netlist = project.netlist();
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
            // Without a power of its own, the drive at its full rating.
            let kw = stated("power_kw").or_else(|| stated("rated_power_kw"))?;
            (line_voltage > 0.0).then(|| {
                // The power is the motor's shaft power: its losses come on top.
                let watts = kw * 1000.0 / motor_efficiency(kw);
                let volts = if single_phase(project, &netlist, device) {
                    line_voltage / 3.0_f64.sqrt()
                } else {
                    3.0_f64.sqrt() * line_voltage
                };
                let a = watts / (volts * DRIVE_PF_EFFICIENCY);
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

/// One front end's figures at the point of common coupling, low and high.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Distortion {
    pub front_end: FrontEnd,
    /// Harmonic current, A.
    pub harmonic_a: (f64, f64),
    /// Total demand distortion: harmonic current against the maximum demand current, percent.
    pub tdd_percent: (f64, f64),
    /// True RMS current of the drives, A.
    pub rms_a: (f64, f64),
}

/// Drive harmonics. `drive_a` is the sum of the drives' fundamental input currents (added as they are, which
/// is the unfavourable case), `demand_a` the maximum demand current at the point of common coupling.
pub fn distortion(front_end: FrontEnd, drive_a: f64, demand_a: f64) -> Option<Distortion> {
    if !(drive_a > 0.0 && demand_a > 0.0) {
        return None;
    }
    let (lo, hi) = front_end.typical_thdi_percent();
    let harmonic = (drive_a * lo / 100.0, drive_a * hi / 100.0);
    let rms = |thd: f64| drive_a * (1.0 + (thd / 100.0).powi(2)).sqrt();
    Some(Distortion {
        front_end,
        harmonic_a: harmonic,
        tdd_percent: (harmonic.0 / demand_a * 100.0, harmonic.1 / demand_a * 100.0),
        rms_a: (rms(lo), rms(hi)),
    })
}

/// The supply's short-circuit current against the demand current: a stiff supply is a large number.
pub fn supply_ratio(isc_ka: f64, demand_a: f64) -> Option<f64> {
    (isc_ka > 0.0 && demand_a > 0.0).then_some(isc_ka * 1000.0 / demand_a)
}

/// The secondary loop of a metering current transformer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CtLoop {
    /// Rated primary current, A.
    pub primary_a: f64,
    /// Rated secondary current, A (5 or 1).
    pub secondary_a: f64,
    /// Current on the primary now, A.
    pub load_a: f64,
    /// Distance from the transformer to the meter, one way, m.
    pub run_m: f64,
    pub cross_section_mm2: f64,
    /// Burden of the meter's current input, VA, from its data sheet.
    pub meter_va: f64,
    /// Rated burden of the transformer, VA, from its data sheet. Zero means not known.
    pub rated_va: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CtResult {
    /// Secondary current at the present primary current, A.
    pub secondary_now_a: f64,
    pub wire_ohm: f64,
    /// Burden at rated secondary current: wiring plus meter, VA.
    pub wire_va: f64,
    pub total_va: f64,
    /// Total against the rated burden, percent, when the rating is known.
    pub used_percent: Option<f64>,
}

pub fn ct_burden(l: &CtLoop) -> Option<CtResult> {
    if !(l.primary_a > 0.0 && l.secondary_a > 0.0 && l.cross_section_mm2 > 0.0 && l.run_m >= 0.0) {
        return None;
    }
    let wire_ohm = COPPER_OHM_MM2_PER_M * 2.0 * l.run_m / l.cross_section_mm2;
    let wire_va = l.secondary_a.powi(2) * wire_ohm;
    let total_va = wire_va + l.meter_va.max(0.0);
    Some(CtResult {
        secondary_now_a: l.load_a.max(0.0) * l.secondary_a / l.primary_a,
        wire_ohm,
        wire_va,
        total_va,
        used_percent: (l.rated_va > 0.0).then_some(total_va / l.rated_va * 100.0),
    })
}

/// The kind of capacitor bank, which sets its usual breaker factor and its tuning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankKind {
    Standard,
    HeavyDuty,
    Detuned5_7,
    Detuned7,
    Detuned14,
}

impl BankKind {
    pub const ALL: [BankKind; 5] = [
        BankKind::Standard,
        BankKind::HeavyDuty,
        BankKind::Detuned5_7,
        BankKind::Detuned7,
        BankKind::Detuned14,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BankKind::Standard => "Standard capacitors",
            BankKind::HeavyDuty => "Heavy-duty capacitors",
            BankKind::Detuned5_7 => "Detuned, 5.7 % reactor",
            BankKind::Detuned7 => "Detuned, 7 % reactor",
            BankKind::Detuned14 => "Detuned, 14 % reactor",
        }
    }

    /// Reactor share of the capacitor's reactance, zero without a reactor.
    pub fn reactor_share(self) -> f64 {
        match self {
            BankKind::Standard | BankKind::HeavyDuty => 0.0,
            BankKind::Detuned5_7 => 0.057,
            BankKind::Detuned7 => 0.07,
            BankKind::Detuned14 => 0.14,
        }
    }

    /// Typical long-time trip setting as a multiple of the bank current (maker's installation guide).
    pub fn long_time_factor(self) -> f64 {
        match self {
            BankKind::Standard => 1.5,
            BankKind::HeavyDuty => 1.8,
            BankKind::Detuned5_7 => 1.31,
            BankKind::Detuned7 => 1.19,
            BankKind::Detuned14 => 1.12,
        }
    }
}

/// Characteristic harmonic orders of a six-pulse rectifier that a plain bank is checked against.
pub const CHECKED_ORDERS: [u32; 4] = [5, 7, 11, 13];

/// A resonance order closer than this share to a checked order counts as near it.
pub const NEAR_ORDER: f64 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bank {
    pub kind: BankKind,
    pub kvar: f64,
    /// Line voltage, V.
    pub volts: f64,
    pub hz: f64,
    /// Short-circuit current at the bank's busbar, kA.
    pub isc_ka: f64,
    /// The lowest harmonic order present in the installation (3 when single-phase loads make much third).
    pub lowest_harmonic: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BankResult {
    pub current_a: f64,
    pub long_time_a: f64,
    /// Short-circuit power at the busbar, MVA.
    pub ssc_mva: f64,
    /// Natural resonance order of a plain bank with the supply.
    pub resonance_order: Option<f64>,
    /// Order a detuned bank is tuned to.
    pub tuning_order: Option<f64>,
    /// The checked order the plain bank resonates near.
    pub near: Option<u32>,
    /// A detuned bank tuned at or above the lowest harmonic present.
    pub tuned_too_high: bool,
    /// Voltage across the capacitors with the reactor in series, V.
    pub capacitor_volts: f64,
}

pub fn bank(b: &Bank) -> Option<BankResult> {
    if !(b.kvar > 0.0 && b.volts > 0.0 && b.isc_ka > 0.0 && b.hz > 0.0) {
        return None;
    }
    let current_a = b.kvar * 1000.0 / (3f64.sqrt() * b.volts);
    let ssc_mva = 3f64.sqrt() * b.volts * b.isc_ka * 1000.0 / 1.0e6;
    let share = b.kind.reactor_share();
    let resonance_order = (share == 0.0).then(|| (ssc_mva * 1000.0 / b.kvar).sqrt());
    let tuning_order = (share > 0.0).then(|| (1.0 / share).sqrt());
    let near = resonance_order.and_then(|h| {
        CHECKED_ORDERS
            .into_iter()
            .find(|&o| (h - f64::from(o)).abs() <= NEAR_ORDER * f64::from(o))
    });
    Some(BankResult {
        current_a,
        long_time_a: current_a * b.kind.long_time_factor(),
        ssc_mva,
        resonance_order,
        tuning_order,
        near,
        tuned_too_high: tuning_order.is_some_and(|t| t >= f64::from(b.lowest_harmonic)),
        capacitor_volts: b.volts / (1.0 - share),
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

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} against {b}");
    }

    #[test]
    fn distortion_at_full_load_and_at_half_load() {
        // 40 % of a drive's current is 40 % TDD at full demand and 20 % when the drive is half of it.
        let full = distortion(FrontEnd::Reactor3, 100.0, 100.0).unwrap();
        near(full.tdd_percent.0, 35.0, 1e-9);
        let half = distortion(FrontEnd::Reactor3, 100.0, 200.0).unwrap();
        near(half.tdd_percent.0, 17.5, 1e-9);
        near(full.rms_a.1, 100.0 * (1.0 + 0.45f64 * 0.45).sqrt(), 1e-9);
        assert!(distortion(FrontEnd::Reactor3, 0.0, 10.0).is_none());
        near(supply_ratio(10.0, 250.0).unwrap(), 40.0, 1e-9);
    }

    #[test]
    fn every_front_end_has_an_ordered_range() {
        for f in FrontEnd::ALL {
            let (lo, hi) = f.typical_thdi_percent();
            assert!(lo > 0.0 && lo < hi, "{}", f.label());
        }
    }

    #[test]
    fn a_long_secondary_run_at_5_a_and_at_1_a() {
        let l = CtLoop {
            primary_a: 100.0,
            secondary_a: 5.0,
            load_a: 60.0,
            run_m: 20.0,
            cross_section_mm2: 2.5,
            meter_va: 0.5,
            rated_va: 5.0,
        };
        let five = ct_burden(&l).unwrap();
        near(five.secondary_now_a, 3.0, 1e-9);
        near(five.wire_ohm, 0.285, 1e-3);
        near(five.wire_va, 7.12, 0.01);
        assert!(five.used_percent.unwrap() > 100.0);
        let one = ct_burden(&CtLoop {
            secondary_a: 1.0,
            ..l
        })
        .unwrap();
        near(five.wire_va / one.wire_va, 25.0, 1e-9);
        assert!(one.used_percent.unwrap() < 100.0);
    }

    #[test]
    fn a_plain_bank_near_the_fifth_and_a_detuned_one_below_it() {
        // 350 kvar on a 10 MVA busbar at 400 V: order sqrt(10000/350) = 5.35.
        let b = Bank {
            kind: BankKind::Standard,
            kvar: 350.0,
            volts: 400.0,
            hz: 50.0,
            isc_ka: 10.0e6 / (3f64.sqrt() * 400.0) / 1000.0,
            lowest_harmonic: 5,
        };
        let r = bank(&b).unwrap();
        near(r.ssc_mva, 10.0, 1e-9);
        near(r.resonance_order.unwrap(), 5.345, 0.001);
        assert_eq!(r.near, Some(5));
        let d = bank(&Bank {
            kind: BankKind::Detuned7,
            ..b
        })
        .unwrap();
        near(d.tuning_order.unwrap(), 3.78, 0.001);
        assert!(!d.tuned_too_high && d.near.is_none());
        near(d.capacitor_volts, 430.1, 0.1);
        let third = bank(&Bank {
            kind: BankKind::Detuned7,
            lowest_harmonic: 3,
            ..b
        })
        .unwrap();
        assert!(third.tuned_too_high);
    }

    #[test]
    fn a_50_kvar_bank_draws_72_a() {
        let r = bank(&Bank {
            kind: BankKind::Detuned5_7,
            kvar: 50.0,
            volts: 400.0,
            hz: 50.0,
            isc_ka: 10.0,
            lowest_harmonic: 5,
        })
        .unwrap();
        near(r.current_a, 72.17, 0.01);
        near(r.long_time_a, 94.5, 0.1);
    }
}
