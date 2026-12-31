//! Busbar sizing and short-circuit forces for a motor control centre section (estimate).
//!
//! Physics only, no standard is quoted: the force between parallel conductors, bending of a bar
//! between its supports, and the adiabatic heating of the bar during the fault. The peak factor
//! of the fault current follows Table 7 of IEC 61439-1 (the table the program's assembly records
//! already use). Material strengths and the current density are planning values, said so in the
//! report; the rated-current heating of a busbar system is verified by test or by a rule of the
//! standard, never by this module, which gives the power loss only.

use super::LineupError;

/// Conductor material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Copper,
    Aluminium,
}

impl Material {
    fn name(self) -> &'static str {
        match self {
            Material::Copper => "copper",
            Material::Aluminium => "aluminium",
        }
    }
    /// Resistivity at 20 C, ohm m.
    fn rho20(self) -> f64 {
        match self {
            Material::Copper => 1.724e-8,
            Material::Aluminium => 2.826e-8,
        }
    }
    /// Temperature coefficient of resistance, 1/K.
    fn alpha(self) -> f64 {
        match self {
            Material::Copper => 0.0039,
            Material::Aluminium => 0.0040,
        }
    }
    /// Volumetric heat capacity, J/(m3 K): specific heat times density.
    fn heat_capacity(self) -> f64 {
        match self {
            Material::Copper => 385.0 * 8960.0,
            Material::Aluminium => 897.0 * 2700.0,
        }
    }
    /// Planning limit of the bending stress, N/mm2 (hard drawn bar; a value to replace with the
    /// maker's).
    fn yield_mpa(self) -> f64 {
        match self {
            Material::Copper => 200.0,
            Material::Aluminium => 110.0,
        }
    }
    /// Planning limit of the bar temperature at the end of the fault, C.
    fn fault_limit_c(self) -> f64 {
        match self {
            Material::Copper => 200.0,
            Material::Aluminium => 160.0,
        }
    }
    /// A typical current density to plan with for natural cooling inside an enclosure, A/mm2
    /// (planning value, not a limit).
    fn planning_density(self) -> f64 {
        match self {
            Material::Copper => 1.6,
            Material::Aluminium => 1.0,
        }
    }
}

/// What the check needs.
#[derive(Debug, Clone, PartialEq)]
pub struct BusbarInput {
    pub material: Material,
    /// Current the bars carry, A.
    pub rated_a: f64,
    /// Width of one bar (the broad side), mm.
    pub width_mm: f64,
    /// Thickness of one bar, mm.
    pub thickness_mm: f64,
    /// Bars side by side per phase (1 to 4).
    pub bars_per_phase: usize,
    /// Bars stand on their edge, the broad side facing the next phase, so the force bends them about
    /// the weak axis (the cautious reading); flat, the thin edge faces the next phase.
    pub on_edge: bool,
    /// Centre distance of two phases, mm.
    pub phase_spacing_mm: f64,
    /// Distance between two supports along the bar, mm.
    pub support_spacing_mm: f64,
    /// Prospective short-circuit current, kA rms.
    pub ik_ka: f64,
    /// Duration of the fault, s.
    pub duration_s: f64,
    /// Bar temperature before the fault, C.
    pub start_c: f64,
}

impl Default for BusbarInput {
    fn default() -> Self {
        BusbarInput {
            material: Material::Copper,
            rated_a: 630.0,
            width_mm: 60.0,
            thickness_mm: 10.0,
            bars_per_phase: 1,
            on_edge: true,
            phase_spacing_mm: 100.0,
            support_spacing_mm: 500.0,
            ik_ka: 25.0,
            duration_s: 1.0,
            start_c: 85.0,
        }
    }
}

/// Peak factor n of the short-circuit current (rms to peak) by the rms value, kA: Table 7 of
/// IEC 61439-1 as the assembly records use it.
pub fn peak_factor(ik_ka: f64) -> f64 {
    if ik_ka <= 5.0 {
        1.5
    } else if ik_ka <= 10.0 {
        1.7
    } else if ik_ka <= 20.0 {
        2.0
    } else if ik_ka <= 50.0 {
        2.1
    } else {
        2.2
    }
}

/// The result.
#[derive(Debug, Clone, PartialEq)]
pub struct BusbarReport {
    pub area_mm2: f64,
    pub density_a_mm2: f64,
    /// Power loss per metre of three phases at the rated current, at 85 C, W/m (estimate).
    pub loss_w_per_m: f64,
    pub peak_factor: f64,
    pub peak_ka: f64,
    /// Largest force on the middle phase over one span, N.
    pub force_n: f64,
    /// Force on a middle support of a continuous bar, N (an end support takes half).
    pub support_n: f64,
    pub bending_mpa: f64,
    pub bending_limit_mpa: f64,
    /// Largest rms fault current the bars take mechanically at this spacing, kA.
    pub mech_limit_ka: f64,
    pub end_temp_c: f64,
    pub temp_limit_c: f64,
    /// Largest rms fault current for the duration, thermally, kA.
    pub thermal_limit_ka: f64,
    /// Smallest cross-section carrying the rated current at the planning density, mm2.
    pub area_for_current_mm2: f64,
    pub verdicts: Vec<(String, bool)>,
}

impl BusbarReport {
    pub fn ok(&self) -> bool {
        self.verdicts.iter().all(|(_, ok)| *ok)
    }
}

const MU0_OVER_2PI: f64 = 2.0e-7;
/// Peak force on the middle phase of three in one plane, as a share of the force between two
/// conductors at the same peak current and distance (conservative planning factor).
const THREE_PHASE: f64 = 0.866;

fn section_modulus_mm3(i: &BusbarInput) -> f64 {
    // On edge (the default) the bars stand on their thin side and the broad side faces the next
    // phase, so the force bends the bar about its weak axis (w t^2 / 6); flat, the thin edge faces
    // the next phase and the strong axis resists (t w^2 / 6).
    let one = if i.on_edge {
        i.width_mm * i.thickness_mm * i.thickness_mm / 6.0
    } else {
        i.thickness_mm * i.width_mm * i.width_mm / 6.0
    };
    one * i.bars_per_phase as f64
}

fn check_input(i: &BusbarInput) -> Result<(), LineupError> {
    let pos = |v: f64, what: &str| {
        if v.is_finite() && v > 0.0 {
            Ok(())
        } else {
            Err(LineupError(format!("{what} must be above 0")))
        }
    };
    pos(i.rated_a, "the rated current")?;
    pos(i.width_mm, "the bar width")?;
    pos(i.thickness_mm, "the bar thickness")?;
    pos(i.phase_spacing_mm, "the phase spacing")?;
    pos(i.support_spacing_mm, "the support spacing")?;
    pos(i.ik_ka, "the short-circuit current")?;
    pos(i.duration_s, "the fault duration")?;
    if !(1..=4).contains(&i.bars_per_phase) {
        return Err(LineupError("one to four bars per phase".into()));
    }
    if i.thickness_mm > i.width_mm {
        return Err(LineupError(format!(
            "a bar must be at least as wide as it is thick: {:.0} mm wide and {:.0} mm thick was typed",
            i.width_mm, i.thickness_mm
        )));
    }
    let room = outline_mm(i) + MIN_AIR_GAP_MM;
    if i.phase_spacing_mm < room {
        return Err(LineupError(format!(
            "the phase spacing needs at least {room:.0} mm, not {:.0} mm: the bars of one phase take {:.0} mm ({}) and the next phase needs {MIN_AIR_GAP_MM:.0} mm of air",
            i.phase_spacing_mm,
            outline_mm(i),
            if i.on_edge {
                "on edge, with a gap as thick as a bar between them"
            } else {
                "flat"
            }
        )));
    }
    Ok(())
}

/// Planning value: the air gap kept between the bars of one phase and the next phase, mm.
const MIN_AIR_GAP_MM: f64 = 10.0;

/// How far the bars of one phase reach across the line from phase to phase, mm. On edge the broad
/// side faces the next phase and the bars of the phase stand one behind the other: their
/// thicknesses plus the gaps between them (a gap as thick as a bar, a planning value). Flat, the
/// bars lie one above the other and the width faces across.
fn outline_mm(i: &BusbarInput) -> f64 {
    if i.on_edge {
        let n = i.bars_per_phase as f64;
        n * i.thickness_mm + (n - 1.0) * i.thickness_mm
    } else {
        i.width_mm
    }
}

/// End temperature of a bar heated adiabatically by `j` A/mm2 rms for `t` s from `start` C.
fn end_temperature(m: Material, j_a_mm2: f64, t: f64, start: f64) -> f64 {
    let j = j_a_mm2 * 1.0e6; // A/m2
    let rho = m.rho20();
    let a = m.alpha();
    // rho20 j^2 t = (c g / a) ln((1 + a (te - 20)) / (1 + a (ts - 20)))
    let k = rho * a * j * j * t / m.heat_capacity();
    let ratio = k.exp();
    let one = 1.0 + a * (start - 20.0);
    20.0 + (one * ratio - 1.0) / a
}

/// The largest rms current (kA) whose peak, with the peak factor of that current, is `ip_a` amperes.
fn mechanical_limit_ka(ip_a: f64) -> f64 {
    let peak = |ka: f64| peak_factor(ka) * ka * 1000.0;
    let (mut lo, mut hi) = (0.0, 1000.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if peak(mid) <= ip_a {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Checks one bar arrangement.
pub fn check(i: &BusbarInput) -> Result<BusbarReport, LineupError> {
    check_input(i)?;
    let m = i.material;
    let area = i.width_mm * i.thickness_mm * i.bars_per_phase as f64;
    let n = peak_factor(i.ik_ka);
    // Table 7's n is already the ratio of the peak to the rms value: no second factor of sqrt 2.
    let ip = n * i.ik_ka * 1000.0; // A
    let span = i.support_spacing_mm / 1000.0;
    let a = i.phase_spacing_mm / 1000.0;
    let force = THREE_PHASE * MU0_OVER_2PI * ip * ip * span / a;
    let moment = force * span / 8.0 * 1000.0; // N mm
    let z = section_modulus_mm3(i);
    let bending = moment / z;
    let limit = m.yield_mpa();
    // The largest rms current for the stress limit: stress scales with the square of the peak, and
    // the peak factor itself steps up with the current, so the limit is found for the peak that
    // gives the stress limit, not by scaling the typed current.
    let ip_limit = ip * (limit / bending).sqrt();
    let mech_limit = mechanical_limit_ka(ip_limit);
    let j = i.ik_ka * 1000.0 / area;
    let end = end_temperature(m, j, i.duration_s, i.start_c);
    // The largest rms current for the end temperature: invert the heating law.
    let one = 1.0 + m.alpha() * (i.start_c - 20.0);
    let top = 1.0 + m.alpha() * (m.fault_limit_c() - 20.0);
    let k = (top / one).ln() * m.heat_capacity() / (m.rho20() * m.alpha());
    let j_max = (k / i.duration_s).sqrt() / 1.0e6; // A/mm2
    let thermal_limit = j_max * area / 1000.0;
    // Loss at 85 C: three phases, per metre.
    let rho85 = m.rho20() * (1.0 + m.alpha() * 65.0);
    let r_per_m = rho85 / (area * 1.0e-6);
    let loss = 3.0 * i.rated_a * i.rated_a * r_per_m;
    let density = i.rated_a / area;
    let area_for_current = i.rated_a / m.planning_density();
    let mut verdicts = Vec::new();
    verdicts.push((
        format!(
            "Current density {density:.2} A/mm2 against the planning value {:.1} A/mm2 for {}",
            m.planning_density(),
            m.name()
        ),
        density <= m.planning_density(),
    ));
    verdicts.push((
        format!(
            "Bending stress {bending:.0} N/mm2 against the planning limit {limit:.0} N/mm2 (fault takes {:.0} kA, the bars hold {mech_limit:.1} kA mechanically)",
            i.ik_ka
        ),
        bending <= limit,
    ));
    verdicts.push((
        format!(
            "Bar temperature after {:.1} s at {:.0} kA: {end:.0} C against the planning limit {:.0} C (holds {thermal_limit:.1} kA)",
            i.duration_s,
            i.ik_ka,
            m.fault_limit_c()
        ),
        end <= m.fault_limit_c(),
    ));
    Ok(BusbarReport {
        area_mm2: area,
        density_a_mm2: density,
        loss_w_per_m: loss,
        peak_factor: n,
        peak_ka: ip / 1000.0,
        force_n: force,
        // A middle support of a continuous bar takes a whole span of the force, an end support half.
        support_n: force,
        bending_mpa: bending,
        bending_limit_mpa: limit,
        mech_limit_ka: mech_limit,
        end_temp_c: end,
        temp_limit_c: m.fault_limit_c(),
        thermal_limit_ka: thermal_limit,
        area_for_current_mm2: area_for_current,
        verdicts,
    })
}

/// Standard bar sizes (width x thickness, mm) offered when a size is proposed.
pub const BAR_SIZES: &[(f64, f64)] = &[
    (12.0, 5.0),
    (20.0, 5.0),
    (25.0, 5.0),
    (30.0, 5.0),
    (40.0, 5.0),
    (50.0, 5.0),
    (60.0, 5.0),
    (80.0, 5.0),
    (100.0, 5.0),
    (30.0, 10.0),
    (40.0, 10.0),
    (50.0, 10.0),
    (60.0, 10.0),
    (80.0, 10.0),
    (100.0, 10.0),
    (120.0, 10.0),
];

/// The smallest bar arrangement from [`BAR_SIZES`] (one to four bars per phase) that passes all
/// three checks with the other inputs kept, if there is one.
pub fn propose(i: &BusbarInput) -> Option<(BusbarInput, BusbarReport)> {
    let mut best: Option<(f64, BusbarInput, BusbarReport)> = None;
    for (w, t) in BAR_SIZES {
        for bars in 1..=4 {
            let cand = BusbarInput {
                width_mm: *w,
                thickness_mm: *t,
                bars_per_phase: bars,
                ..i.clone()
            };
            let Ok(r) = check(&cand) else { continue };
            if !r.ok() {
                continue;
            }
            let area = r.area_mm2;
            // The smaller cross-section wins; at an equal one, fewer bars (one 100 x 10 mm rather
            // than four 50 x 5 mm).
            if best.as_ref().is_none_or(|(a, b, _)| {
                area < *a - 1e-9 || (area < *a + 1e-9 && cand.bars_per_phase < b.bars_per_phase)
            }) {
                best = Some((area, cand, r));
            }
        }
    }
    best.map(|(_, c, r)| (c, r))
}

/// What to tell when [`propose`] finds no bar: the rated current alone can be more than the largest
/// standard arrangement carries (then spacing and supports do not help), else the fault is the
/// problem.
pub fn no_bar_advice(i: &BusbarInput) -> String {
    let (w, t) = BAR_SIZES
        .iter()
        .copied()
        .max_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)))
        .unwrap_or((120.0, 10.0));
    let area = w * t * 4.0;
    let holds = area * i.material.planning_density();
    if i.rated_a > holds {
        format!(
            "No bar of the standard sizes carries {:.0} A at the planning density: the largest, 4 x {w:.0} x {t:.0} mm of {}, holds about {holds:.0} A. A busbar system from the maker's data is needed; spacing and supports do not change that.",
            i.rated_a,
            i.material.name()
        )
    } else {
        "No bar of the standard sizes (one to four per phase) holds all three at this spacing; widen the phase spacing or shorten the support spacing.".to_owned()
    }
}

/// The report as plain text.
pub fn report_text(i: &BusbarInput, r: &BusbarReport) -> String {
    let mut out = String::new();
    out.push_str("Busbar check (estimate, planning values, not a verified design)\n");
    out.push_str(&format!(
        "Bars of {}: {:.0} x {:.0} mm, {} per phase, {}, {:.0} A, phases {:.0} mm apart, supports {:.0} mm apart\n",
        i.material.name(),
        i.width_mm,
        i.thickness_mm,
        i.bars_per_phase,
        if i.on_edge { "on edge" } else { "flat" },
        i.rated_a,
        i.phase_spacing_mm,
        i.support_spacing_mm
    ));
    out.push_str(&format!(
        "Cross-section {:.0} mm2 per phase (at least {:.0} mm2 for {:.0} A at the planning density)\n",
        r.area_mm2, r.area_for_current_mm2, i.rated_a
    ));
    out.push_str(&format!(
        "Power loss about {:.0} W per metre of three phases at {:.0} A (estimate at 85 C); the temperature rise of the system is verified by test or by the rules of the standard, not here\n\n",
        r.loss_w_per_m, i.rated_a
    ));
    out.push_str(&format!(
        "Short circuit {:.1} kA for {:.1} s: peak factor {:.1} (Table 7 of IEC 61439-1), peak {:.1} kA\n",
        i.ik_ka, i.duration_s, r.peak_factor, r.peak_ka
    ));
    out.push_str(&format!(
        "Force on the middle phase over one span {:.0} N, on a middle support {:.0} N (an end support takes half)\n",
        r.force_n, r.support_n
    ));
    for (text, ok) in &r.verdicts {
        out.push_str(&format!("{}: {text}\n", if *ok { "OK" } else { "ABOVE" }));
    }
    out.push_str(
        "\nThe force is the force between parallel conductors with a planning factor of 0.866 for the middle phase, the stress is that of a bar on two supports. The force between the bars of one phase is not counted. The current is taken as typed: if running motors feed the bus, type the figure with their share (the fault check of a lineup gives it). The supports, the bolts and the busbar system as a whole are verified with the maker's data.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_equal_cross_section_is_proposed_with_the_fewest_bars() {
        let i = BusbarInput {
            rated_a: 1600.0,
            phase_spacing_mm: 300.0,
            ..BusbarInput::default()
        };
        let (got, _) = propose(&i).expect("a bar holds");
        for (w, t) in BAR_SIZES {
            for bars in 1..=4 {
                let cand = BusbarInput {
                    width_mm: *w,
                    thickness_mm: *t,
                    bars_per_phase: bars,
                    ..i.clone()
                };
                let Ok(r) = check(&cand) else { continue };
                if !r.ok() {
                    continue;
                }
                let (mine, theirs) = (
                    got.width_mm * got.thickness_mm * got.bars_per_phase as f64,
                    w * t * bars as f64,
                );
                assert!(mine <= theirs + 1e-9, "{w} x {t} x {bars}");
                if (mine - theirs).abs() < 1e-9 {
                    assert!(got.bars_per_phase <= bars, "{w} x {t} x {bars}");
                }
            }
        }
    }

    #[test]
    fn force_matches_the_textbook_value() {
        // Two conductors, 50 kA peak, 0.5 m span, 0.1 m apart: 2e-7 * 50000^2 * 0.5 / 0.1 = 2500 N
        // (before the 0.866 planning factor). 20 kA rms with n = 2.0 is 40 kA peak (n is peak over rms).
        let i = BusbarInput {
            ik_ka: 20.0,
            ..BusbarInput::default()
        };
        let r = check(&i).unwrap();
        let ip = 2.0 * 20.0 * 1000.0;
        assert!((r.peak_ka * 1000.0 - ip).abs() < 1.0, "{}", r.peak_ka);
        let by_hand = 0.866 * 2.0e-7 * ip * ip * 0.5 / 0.1;
        assert!((r.force_n - by_hand).abs() < 1.0, "{}", r.force_n);
        assert!((by_hand - 0.866 * 2.0e-7 * 40000.0f64.powi(2) * 5.0).abs() < 1.0);
    }

    #[test]
    fn the_peak_of_25_ka_is_52_5_ka_and_a_60_by_10_bar_on_edge_bends_about_its_weak_axis() {
        let r = check(&BusbarInput {
            ik_ka: 25.0,
            width_mm: 60.0,
            thickness_mm: 10.0,
            bars_per_phase: 1,
            on_edge: true,
            ..BusbarInput::default()
        })
        .unwrap();
        assert!((r.peak_ka - 52.5).abs() < 1e-9, "{}", r.peak_ka);
        let flat = check(&BusbarInput {
            ik_ka: 25.0,
            width_mm: 60.0,
            thickness_mm: 10.0,
            bars_per_phase: 1,
            on_edge: false,
            ..BusbarInput::default()
        })
        .unwrap();
        // w t^2 / 6 = 1000 mm3 against t w^2 / 6 = 6000 mm3: six times the stress.
        assert!((r.bending_mpa / flat.bending_mpa - 6.0).abs() < 1e-9);
        // The middle support takes a whole span of the force.
        assert!((r.support_n - r.force_n).abs() < 1e-9);
    }

    #[test]
    fn the_mechanical_limit_does_not_depend_on_the_current_typed() {
        // The same bars hold the same current whether 5 kA or 25 kA is typed: the limit is where the
        // peak, with the peak factor of that current, reaches the stress limit.
        let at = |ka: f64| {
            check(&BusbarInput {
                ik_ka: ka,
                ..BusbarInput::default()
            })
            .unwrap()
        };
        let (a, b) = (at(5.0), at(25.0));
        assert!(
            (a.mech_limit_ka - b.mech_limit_ka).abs() < 1e-6,
            "{} {}",
            a.mech_limit_ka,
            b.mech_limit_ka
        );
        // At the limit the bending stress is the planning limit: the stress at the typed current scales
        // with the square of the peak currents.
        let limit_peak = peak_factor(b.mech_limit_ka) * b.mech_limit_ka;
        let typed_peak = b.peak_ka;
        let expect = b.bending_mpa * (limit_peak / typed_peak).powi(2);
        assert!(
            (expect - b.bending_limit_mpa).abs() / b.bending_limit_mpa < 1e-3,
            "{expect}"
        );
    }

    #[test]
    fn a_current_no_bar_carries_is_not_blamed_on_the_spacing() {
        let big = BusbarInput {
            rated_a: 6300.0,
            material: Material::Aluminium,
            ..BusbarInput::default()
        };
        assert!(propose(&big).is_none());
        let text = no_bar_advice(&big);
        assert!(text.contains("carries 6300 A"), "{text}");
        assert!(!text.contains("widen the phase spacing"), "{text}");
        // A current the bars carry but a fault they do not hold is the spacing's business.
        let weak = BusbarInput {
            ik_ka: 150.0,
            phase_spacing_mm: 40.0,
            support_spacing_mm: 2000.0,
            ..BusbarInput::default()
        };
        assert!(propose(&weak).is_none(), "no bar holds 150 kA at 40 mm");
        assert!(no_bar_advice(&weak).contains("widen the phase spacing"));
    }

    #[test]
    fn peak_factor_follows_the_table() {
        assert_eq!(peak_factor(4.0), 1.5);
        assert_eq!(peak_factor(10.0), 1.7);
        assert_eq!(peak_factor(25.0), 2.1);
        assert_eq!(peak_factor(80.0), 2.2);
    }

    #[test]
    fn a_wider_spacing_lowers_the_force_and_a_stronger_bar_the_stress() {
        let a = check(&BusbarInput::default()).unwrap();
        let b = check(&BusbarInput {
            phase_spacing_mm: 200.0,
            ..BusbarInput::default()
        })
        .unwrap();
        assert!(b.force_n < a.force_n / 1.9);
        let c = check(&BusbarInput {
            bars_per_phase: 2,
            ..BusbarInput::default()
        })
        .unwrap();
        assert!(c.bending_mpa < a.bending_mpa);
    }

    #[test]
    fn heating_law_gives_a_known_temperature() {
        // Copper at 100 A/mm2 for 1 s from 85 C, worked by hand: k = 0.195, 1.2535 e^k = 1.5236,
        // so the end temperature is 20 + 0.5236 / 0.0039 = 154 C.
        let t = end_temperature(Material::Copper, 100.0, 1.0, 85.0);
        assert!((t - 154.2).abs() < 0.5, "{t}");
        // The inverse limit reproduces the limit temperature.
        let i = BusbarInput::default();
        let r = check(&i).unwrap();
        let again = end_temperature(
            Material::Copper,
            r.thermal_limit_ka * 1000.0 / r.area_mm2,
            i.duration_s,
            i.start_c,
        );
        assert!((again - 200.0).abs() < 0.5, "{again}");
    }

    #[test]
    fn a_weak_bar_fails_and_a_proposal_passes() {
        let weak = BusbarInput {
            width_mm: 20.0,
            thickness_mm: 5.0,
            rated_a: 630.0,
            ik_ka: 50.0,
            ..BusbarInput::default()
        };
        let r = check(&weak).unwrap();
        assert!(!r.ok());
        let (best, rep) = propose(&weak).expect("some size holds");
        assert!(rep.ok());
        assert!(rep.area_mm2 > r.area_mm2);
        assert!(best.width_mm >= 20.0);
        assert!(report_text(&best, &rep).contains("estimate"));
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(
            check(&BusbarInput {
                ik_ka: 0.0,
                ..BusbarInput::default()
            })
            .is_err()
        );
        assert!(
            check(&BusbarInput {
                phase_spacing_mm: 19.0,
                ..BusbarInput::default()
            })
            .is_err()
        );
        assert!(
            check(&BusbarInput {
                bars_per_phase: 5,
                ..BusbarInput::default()
            })
            .is_err()
        );
    }

    #[test]
    fn the_room_of_a_phase_is_the_bars_and_their_gaps_on_edge_and_the_width_flat() {
        let at = |w, t, bars, on_edge, spacing| BusbarInput {
            width_mm: w,
            thickness_mm: t,
            bars_per_phase: bars,
            on_edge,
            phase_spacing_mm: spacing,
            ..BusbarInput::default()
        };
        // 4 bars of 10 mm on edge with 3 gaps of 10 mm are 70 mm across: with the 10 mm air gap the
        // phases need 80 mm. 79 is refused, 80 is accepted.
        assert!(check(&at(40.0, 10.0, 4, true, 79.0)).is_err());
        assert!(check(&at(40.0, 10.0, 4, true, 80.0)).is_ok());
        // Two wide bars on edge are only 30 mm across and fit 60 mm easily although 80 mm wide.
        assert!(check(&at(80.0, 10.0, 2, true, 60.0)).is_ok());
        // Flat, the width faces across: 80 mm wide needs 90 mm.
        assert!(check(&at(80.0, 10.0, 2, false, 89.0)).is_err());
        assert!(check(&at(80.0, 10.0, 2, false, 90.0)).is_ok());
    }

    #[test]
    fn a_proposal_never_offers_bars_that_do_not_fit_the_phase_spacing() {
        // 2500 A copper at 60 mm on edge: 4 x 40 x 10 is 70 mm across and must not be offered.
        let i = BusbarInput {
            rated_a: 2500.0,
            phase_spacing_mm: 60.0,
            ..BusbarInput::default()
        };
        let (best, _) = propose(&i).expect("a bar that fits holds it");
        let across = best.bars_per_phase as f64 * best.thickness_mm
            + (best.bars_per_phase as f64 - 1.0) * best.thickness_mm;
        assert!(
            across + MIN_AIR_GAP_MM <= 60.0,
            "{best:?} is {across} mm across"
        );
    }
}
