//! The line planning report of the Conveyor and packaging kit: one belt and its line settings in,
//! a plain-text report out. It says what the sizing did and why (every step with its formula and
//! the reason the motor and the drive came out as they did), what a working day costs in energy
//! with each idle strategy, whether a sorter layout works, and what a zero-pressure accumulation
//! zone line stores and how fast it releases.
//!
//! Every figure is a planning value (estimate), as the report says at its end.

use super::accumulation::{Release, ZeroPressure};
use super::belt::{BeltLoad, BeltSizing, MOTORS, items_per_minute, size};
use super::energy::{Day, IdleStrategy, day_energy};
use super::sorting::{Diverter, DiverterKind, Item, Outcome, Sorter, stream};
use super::transfer::{Lift, Load, Turntable};

/// What the report is asked to cover.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanInput {
    pub name: String,
    pub belt: BeltLoad,
    pub item_mm: f64,
    pub gap_mm: f64,
    pub loaded_h: f64,
    pub empty_h: f64,
    /// Number of diverters of the sorter after the scanner; 0 leaves the sorting section out.
    pub diverters: u32,
    pub diverter_kind: DiverterKind,
    /// Distance from the scanner to the first diverter, m.
    pub first_diverter_m: f64,
    /// Distance between diverters, m.
    pub diverter_pitch_m: f64,
    pub scan_s: f64,
    pub plc_s: f64,
    /// Zero-pressure zones; 0 leaves the accumulation section out.
    pub zones: u32,
    /// Mass of one item, kg (for the lift and the turntable).
    pub item_kg: f64,
    /// Lift height in m; 0 leaves the lift out.
    pub lift_height_m: f64,
    /// Turntable disc diameter in m; 0 leaves the turntable out.
    pub turntable_m: f64,
}

/// Why the drive came out as it did: each reason in plain words.
pub fn drive_reasons(load: &BeltLoad, s: &BeltSizing) -> Vec<String> {
    let mut why = Vec::new();
    if s.motor_peak_kw / s.motor_kw > 1.6 {
        why.push(format!(
            "the start needs {:.2} kW at the shaft, {:.1} times the {} kW motor: a soft start or a drive keeps the belt and the load from jerking",
            s.motor_peak_kw,
            s.motor_peak_kw / s.motor_kw,
            s.motor_kw
        ));
    }
    if load.incline_deg > 5.0 {
        why.push(format!(
            "the belt climbs {:.0} degrees: a drive lets it start loaded without the load sliding back",
            load.incline_deg
        ));
    }
    if load.incline_deg < -5.0 {
        why.push(format!(
            "the belt runs downhill {:.0} degrees: the load can drive the motor, so the drive needs to brake or return the energy",
            -load.incline_deg
        ));
    }
    if load.length_m > 25.0 {
        why.push(format!(
            "the belt is {:.0} m long: its belt stretch makes a hard start stress the splice",
            load.length_m
        ));
    }
    if why.is_empty() {
        why.push(
            "none of the reasons for a drive applies: a direct on line starter is enough".into(),
        );
    }
    why
}

/// The report.
pub fn report(i: &PlanInput) -> Result<String, String> {
    let s = size(&i.belt)?;
    let mut out = String::new();
    let b = &i.belt;
    out.push_str(&format!("Conveyor line plan: {}\n\n", i.name));
    out.push_str("1. Belt sizing\n");
    out.push_str(&format!(
        "  belt {:.1} m x {:.0} mm at {:.2} m/s, {:.0} kg/m, {:.0} degrees\n",
        b.length_m, b.width_mm, b.speed_m_s, b.load_kg_per_m, b.incline_deg
    ));
    out.push_str(&format!(
        "  friction {:.2}, belt mass {:.1} kg/m\n  running force {:.0} N, extra force at start {:.0} N\n",
        s.friction, s.belt_kg_per_m, s.running_force_n, s.accel_force_n
    ));
    out.push_str(&format!(
        "  power at the pulley {:.2} kW, at the motor shaft {:.2} kW running, {:.2} kW at the start peak\n",
        s.pulley_kw, s.motor_running_kw, s.motor_peak_kw
    ));
    let smaller = MOTORS.iter().rev().find(|(k, _)| *k < s.motor_kw);
    out.push_str(&format!(
        "  needs at least {:.2} kW (the larger of 1.15 x running and peak / 1.8): motor {} kW{}\n",
        s.required_kw,
        s.motor_kw,
        smaller.map_or(String::new(), |(k, _)| format!(
            ", because {k} kW is below the {:.2} kW needed",
            s.required_kw
        ))
    ));
    let per_min = items_per_minute(b.speed_m_s, i.item_mm, i.gap_mm);
    out.push_str(&format!(
        "  carries {per_min:.0} items per minute ({:.0} mm items, {:.0} mm gap)\n\n",
        i.item_mm, i.gap_mm
    ));
    out.push_str("2. Drive: why\n");
    for r in drive_reasons(b, &s) {
        out.push_str(&format!("  - {r}\n"));
    }
    out.push('\n');
    out.push_str("3. Energy per working day\n");
    let day = Day {
        loaded_h: i.loaded_h,
        empty_h: i.empty_h,
    };
    for (word, strat) in [
        ("runs always", IdleStrategy::RunsAlways),
        ("stops when empty", IdleStrategy::StopsWhenEmpty),
        (
            "slow (40 %) when empty on a drive",
            IdleStrategy::SlowWhenEmpty(0.4),
        ),
    ] {
        let e = day_energy(b, &day, strat)?;
        out.push_str(&format!(
            "  {word}: {:.2} kWh ({:.2} kW loaded, {:.2} kW empty)\n",
            e.kwh, e.loaded_kw, e.empty_kw
        ));
    }
    out.push('\n');
    if i.diverters > 0 {
        out.push_str("4. Sorting\n");
        let diverters = (0..i.diverters)
            .map(|n| {
                Diverter::new(
                    i.diverter_kind,
                    i.first_diverter_m + f64::from(n) * i.diverter_pitch_m,
                    n + 1,
                )
            })
            .collect::<Vec<_>>();
        let sorter = Sorter {
            speed_m_s: b.speed_m_s,
            scan_s: i.scan_s,
            plc_s: i.plc_s,
            diverters,
        };
        let findings = sorter.check_layout();
        if findings.is_empty() {
            out.push_str("  layout: every diverter is far enough from the scanner\n");
        }
        for f in &findings {
            out.push_str(&format!("  layout: {}\n", f.text));
        }
        let d = &sorter.diverters[0];
        out.push_str(&format!(
            "  one {} needs {:.0} mm between items of {:.0} mm; this line leaves {:.0} mm\n",
            i.diverter_kind.word(),
            sorter.min_gap_mm(d, i.item_mm),
            i.item_mm,
            i.gap_mm
        ));
        let dests: Vec<Option<u32>> = (1..=i.diverters).map(Some).collect();
        let pitch_s = (i.item_mm + i.gap_mm) / 1000.0 / b.speed_m_s;
        let items: Vec<Item> = stream(60, i.item_mm, pitch_s, &dests);
        let pass = sorter.pass(&items);
        let missed = pass.count(|o| matches!(o, Outcome::Missed(_)));
        out.push_str(&format!(
            "  60 items in turn for {} chutes: {} sorted, {} missed (to the reject chute)\n\n",
            i.diverters,
            60 - pass.rejected(),
            missed
        ));
    }
    if i.zones > 0 {
        out.push_str("5. Accumulation without pressure\n");
        let zp = ZeroPressure {
            zones: i.zones as usize,
            zone_length_m: (i.item_mm + 200.0) / 1000.0,
            speed_m_s: b.speed_m_s,
            item_length_mm: i.item_mm,
        };
        let (stored, slug) = zp.fill_and_release(Release::Slug);
        out.push_str(&format!(
            "  {} zones of {:.2} m store {} items; singulated release passes {:.0} per minute, a slug release empties the line in {:.0} s\n\n",
            i.zones,
            zp.zone_length_m,
            stored,
            zp.singulated_rate_per_min(),
            slug
        ));
    }
    let load = Load {
        mass_kg: i.item_kg,
        length_mm: i.item_mm,
        width_mm: (b.width_mm - 100.0).max(50.0),
    };
    if i.lift_height_m > 0.0 {
        out.push_str("6. Lift\n");
        let lift = Lift {
            height_m: i.lift_height_m,
            speed_m_s: 0.5,
            accel_m_s2: 1.0,
            carriage_kg: 40.0 + 20.0 * i.lift_height_m,
            counterweight_kg: 0.0,
            transfer_s: 4.0,
        };
        match lift.size(&load) {
            Ok(z) => out.push_str(&format!(
                "  {:.1} m at 0.5 m/s: {:.1} s per trip, {:.1} items per minute, peak {:.2} kW, average {:.2} kW, motor {} kW\n",
                i.lift_height_m, z.move_s, z.cycles_per_min, z.peak_kw, z.average_kw, z.motor_kw
            )),
            Err(e) => out.push_str(&format!("  lift: {e}\n")),
        }
        out.push('\n');
    }
    if i.turntable_m > 0.0 {
        out.push_str("7. Turntable\n");
        let t = Turntable {
            disc_diameter_m: i.turntable_m,
            disc_kg: 25.0 * i.turntable_m * i.turntable_m,
            angle_deg: 90.0,
            omega_rad_s: 2.0,
            alpha_rad_s2: 4.0,
            transfer_s: 3.0,
        };
        match t.size(&load, 0.0) {
            Ok(z) => {
                out.push_str(&format!(
                    "  {:.2} m disc, 90 degrees: {:.1} s per turn, {:.1} turns per minute, peak {:.2} kW, motor {} kW\n",
                    i.turntable_m, z.move_s, z.cycles_per_min, z.peak_kw, z.motor_kw
                ));
                for n in &z.notes {
                    out.push_str(&format!("  {n}\n"));
                }
            }
            Err(e) => out.push_str(&format!("  turntable: {e}\n")),
        }
        out.push('\n');
    }
    out.push_str(
        "All figures are planning values (estimate): friction, efficiencies, actuator times and latencies come from the data sheets of the parts finally chosen. Not a design approval.\n",
    );
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::belt::Support;
    use super::*;

    fn input() -> PlanInput {
        PlanInput {
            name: "Parcel belt".into(),
            belt: BeltLoad {
                length_m: 12.0,
                width_mm: 600.0,
                speed_m_s: 0.8,
                load_kg_per_m: 15.0,
                incline_deg: 0.0,
                support: Support::Rollers,
            },
            item_mm: 400.0,
            gap_mm: 600.0,
            loaded_h: 6.0,
            empty_h: 2.0,
            diverters: 3,
            diverter_kind: DiverterKind::Pusher,
            first_diverter_m: 2.0,
            diverter_pitch_m: 1.5,
            scan_s: 0.1,
            plc_s: 0.05,
            zones: 6,
            item_kg: 12.0,
            lift_height_m: 1.5,
            turntable_m: 1.0,
        }
    }

    #[test]
    fn the_report_has_every_section_and_the_estimate_label() {
        let r = report(&input()).unwrap();
        for part in [
            "1. Belt sizing",
            "2. Drive: why",
            "3. Energy per working day",
            "4. Sorting",
            "5. Accumulation without pressure",
            "estimate",
        ] {
            assert!(r.contains(part), "{part} missing in\n{r}");
        }
    }

    #[test]
    fn sections_left_out_are_not_in_the_report() {
        let mut i = input();
        i.diverters = 0;
        i.zones = 0;
        i.lift_height_m = 0.0;
        i.turntable_m = 0.0;
        let r = report(&i).unwrap();
        assert!(
            !r.contains("4. Sorting") && !r.contains("5. Accumulation") && !r.contains("6. Lift")
        );
    }

    #[test]
    fn a_steep_climb_names_the_incline_as_a_reason_for_a_drive() {
        let mut b = input().belt;
        b.incline_deg = 12.0;
        let s = size(&b).unwrap();
        let why = drive_reasons(&b, &s);
        assert!(
            why.iter().any(|w| w.contains("climbs 12 degrees")),
            "{why:?}"
        );
    }

    #[test]
    fn a_light_level_belt_needs_no_drive() {
        let b = input().belt;
        let s = size(&b).unwrap();
        let why = drive_reasons(&b, &s);
        assert_eq!(why.len(), 1);
        assert!(why[0].contains("direct on line"));
    }

    #[test]
    fn a_diverter_too_near_the_scanner_shows_in_the_report() {
        let mut i = input();
        i.first_diverter_m = 0.05;
        assert!(
            report(&i)
                .unwrap()
                .contains("from the scanner; the decision needs")
        );
    }

    #[test]
    fn an_impossible_belt_is_refused() {
        let mut i = input();
        i.belt.length_m = 0.0;
        assert!(report(&i).is_err());
    }
}
