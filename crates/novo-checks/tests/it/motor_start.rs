//! Motor starting and the voltage dip (crate::motor_start, calc::start) on the Gate 1 starter
//! with a supply added: a stiff supply is quiet, a weak one flags a direct start, and a soft
//! starter or star-delta on the same motor passes.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::{ProblemKind, check};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter};

fn starter(supply_ka: f64) -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("Supply and motor", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), supply_ka.into());
        })?;
        tx.set_property(ms.m1, "power_kw", Some(30.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))
    })
    .unwrap();
    (doc, ms)
}

fn starts(doc: &Document) -> Vec<novo_checks::Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::MotorStart)
        .collect()
}

#[test]
fn stiff_supply_is_quiet() {
    let (doc, _) = starter(50.0);
    assert!(starts(&doc).is_empty(), "{:#?}", starts(&doc));
}

#[test]
fn no_supply_no_judgement() {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("Motor", |tx| {
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))
    })
    .unwrap();
    assert!(starts(&doc).is_empty());
}

#[test]
fn weak_supply_flags_a_direct_start_and_names_what_passes() {
    // 30 kW, 7x locked current: about 270 kVA against a 2 kA (1.4 MVA) supply is a 19 % step.
    let (mut doc, ms) = starter(2.0);
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    let text = &found[0].message;
    assert!(text.contains("direct on line"), "{text}");
    assert!(text.contains("estimate"), "{text}");
    assert!(text.contains("passes"), "{text}");

    // The same motor on a soft starter (3x) or star-delta is within the limit.
    for method in ["soft", "star-delta"] {
        doc.transact("Method", |tx| {
            tx.set_property(ms.m1, "start_method", Some(method.into()))
        })
        .unwrap();
        let found = starts(&doc);
        // Soft at 3x on 2 kA: 3*55 A through 0.58 ohm... still reported only if over the limit.
        for f in &found {
            assert!(!f.message.contains("direct on line"), "{}", f.message);
        }
    }
}

#[test]
fn a_heavy_load_on_star_delta_is_flagged_for_torque() {
    let (mut doc, ms) = starter(50.0);
    doc.transact("Heavy start", |tx| {
        tx.set_property(ms.m1, "start_method", Some("star-delta".into()))?;
        tx.set_property(ms.m1, "load_torque_ratio", Some(1.0.into()))
    })
    .unwrap();
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("torque"), "{}", found[0].message);
}

#[test]
fn the_sheet_compares_all_methods_and_says_what_is_estimated() {
    let (doc, ms) = starter(2.0);
    let sheet = calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let entry = sheet
        .starters
        .iter()
        .find(|s| s.motor == ms.m1)
        .and_then(|s| s.starting.as_ref())
        .expect("starting study");
    assert_eq!(entry.compared.len(), 5);
    assert!(!entry.chosen.ok());
    assert!(entry.recommended.is_some());
    assert!(entry.notes.iter().any(|n| n.contains("typical")));
    // Direct start draws the most current, the drive the least.
    let dol = &entry.compared[0];
    let drive = &entry.compared[4];
    assert!(dol.line_a > 4.0 * drive.line_a);
}

/// The distribution board with Q3 moved behind Q2, a long thin cable from Q1 to Q2, and the
/// 12 A motor M1 behind Q2 starting direct on line.
fn sub_board() -> (Document, novo_tests::Board) {
    let mut doc = Document::default();
    let board = novo_tests::distribution_board(&mut doc).unwrap();
    let q2_sym = doc
        .project()
        .symbols()
        .find(|s| matches!(s.role, SymbolRole::Device { device, .. } if device == board.q2))
        .map(|s| s.id)
        .unwrap();
    doc.transact("Q3 behind Q2, long Q1 to Q2", |tx| {
        for (i, w) in board.wires["q3"].iter().enumerate() {
            let load = [1u16, 3, 5][i];
            tx.update::<Wire>(*w, |w| w.from = Endpoint::pin(q2_sym, load))?;
        }
        for w in board.wires["q2"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(4.0))?;
            tx.set_property(w, "length_m", Some(300.0.into()))?;
        }
        tx.set_property(board.m1, "power_kw", Some(5.5.into()))?;
        tx.set_property(board.m1, "locked_current_ratio", Some(7.0.into()))
    })
    .unwrap();
    (doc, board)
}

fn start_of(doc: &Document, motor: DeviceId) -> novo_checks::motor_start::StartEntry {
    let sheet = calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    sheet
        .starters
        .into_iter()
        .find(|s| s.motor == motor)
        .and_then(|s| s.starting)
        .expect("starting study")
}

#[test]
fn a_branch_behind_a_long_shared_cable_dips_more_than_the_busbar() {
    let (doc, board) = sub_board();
    let entry = start_of(&doc, board.m1);
    let tag = |d: DeviceId| doc.project().device(d).unwrap().tag.to_string();
    let get = |d: DeviceId| {
        entry
            .branches
            .iter()
            .find(|b| b.tag == tag(d))
            .unwrap_or_else(|| panic!("{} in {:#?}", tag(d), entry.branches))
    };
    let bus = entry.chosen.bus_pct;
    // Q4 hangs at Q1 beside Q2: it shares only the supply, so it sees the busbar voltage.
    assert!(
        (get(board.q4).pct - bus).abs() < 0.5,
        "{:?}",
        entry.branches
    );
    // Q3 hangs behind Q2, so the start current drops across the long Q1-Q2 cable first.
    assert!(get(board.q3).pct < bus - 5.0, "{:?}", entry.branches);
    assert!(!get(board.q3).ok);
    // Lowest first, and the motor's own device is not listed.
    assert_eq!(entry.branches[0].tag, tag(board.q3));
    assert!(entry.branches.iter().all(|b| b.tag != tag(board.q2)));
}

#[test]
fn the_issue_names_the_branch_that_falls_below_the_contactor_level() {
    let (doc, _) = sub_board();
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].message.contains("the branch at") && found[0].message.contains("-Q3"),
        "{}",
        found[0].message
    );
}

#[test]
fn a_method_that_leaves_a_branch_under_the_level_does_not_pass_and_a_gentler_one_is_recommended() {
    let (doc, board) = sub_board();
    let entry = start_of(&doc, board.m1);
    // Direct start passes at the busbar but not at -Q3, so it fails as a whole.
    let dol = &entry.compared[0];
    assert!(dol.dip_pct < entry.limits.max_dip_pct);
    assert!(
        dol.faults
            .contains(&novo_checks::calc::start::Fault::Branch)
    );
    assert_ne!(
        entry.recommended,
        Some(novo_checks::calc::start::Method::Dol)
    );
    assert!(entry.recommended.is_some(), "{:?}", entry.compared);
}

#[test]
fn star_delta_on_a_weak_supply_is_flagged_for_the_changeover_spike_and_names_what_passes() {
    // A star start draws a third, so the busbar stays up; closing the delta against the
    // residual rotor voltage draws more than a direct start.
    let (mut doc, ms) = starter(3.0);
    doc.transact("Star-delta", |tx| {
        tx.set_property(ms.m1, "start_method", Some("star-delta".into()))
    })
    .unwrap();
    let entry = start_of(&doc, ms.m1);
    let sd = &entry.chosen;
    assert!(sd.run.as_ref().unwrap().reached);
    let spike = sd.spike.as_ref().expect("spike");
    assert!(spike.line_x_in > entry.compared[0].line_x_in, "{spike:?}");
    assert!(sd.faults.contains(&novo_checks::calc::start::Fault::Spike));
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].message.contains("changeover"),
        "{}",
        found[0].message
    );
    // A short time off the supply keeps the field and the spike; a long one lets it fade.
    doc.transact("Slow changeover", |tx| {
        tx.set_property(ms.m1, "changeover_ms", Some(2000.0.into()))
    })
    .unwrap();
    let slow = start_of(&doc, ms.m1).chosen.spike.unwrap();
    assert!(slow.line_x_in < spike.line_x_in);
}

#[test]
fn a_big_inertia_makes_a_long_start_that_overheats_the_rotor() {
    let (mut doc, ms) = starter(50.0);
    doc.transact("Flywheel", |tx| {
        tx.set_property(ms.m1, "load_inertia_kgm2", Some(60.0.into()))?;
        tx.set_property(ms.m1, "locked_withstand_s", Some(8.0.into()))
    })
    .unwrap();
    let entry = start_of(&doc, ms.m1);
    let run = entry.chosen.run.as_ref().unwrap();
    assert!(run.time_s > 4.0, "{}", run.time_s);
    assert!(
        entry
            .chosen
            .faults
            .contains(&novo_checks::calc::start::Fault::Heat)
    );
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("rotor"), "{}", found[0].message);
    // The drive starts the same flywheel without the slip loss.
    let drive = entry.compared.last().unwrap();
    assert!(drive.run.as_ref().unwrap().heat_ratio.is_none());
    assert!(
        !drive
            .faults
            .contains(&novo_checks::calc::start::Fault::Heat)
    );
}

#[test]
fn without_load_data_the_start_time_is_shown_but_not_judged() {
    let (doc, ms) = starter(50.0);
    let entry = start_of(&doc, ms.m1);
    assert!(entry.chosen.run.as_ref().unwrap().time_s > 0.0);
    assert!(entry.chosen.ok());
    assert!(entry.notes.iter().any(|n| n.contains("start time shown")));
}

#[test]
fn a_closed_transition_removes_the_changeover_spike_that_an_open_one_has() {
    let (mut doc, ms) = starter(3.0);
    doc.transact("Star-delta", |tx| {
        tx.set_property(ms.m1, "start_method", Some("star-delta".into()))
    })
    .unwrap();
    let open = start_of(&doc, ms.m1);
    assert!(
        open.chosen
            .faults
            .contains(&novo_checks::calc::start::Fault::Spike)
    );
    doc.transact("Closed transition", |tx| {
        tx.set_property(ms.m1, "changeover_type", Some("closed".into()))
    })
    .unwrap();
    let closed = start_of(&doc, ms.m1);
    let spike = closed.chosen.spike.as_ref().expect("spike");
    assert!(spike.closed);
    assert!(spike.line_x_in < open.chosen.spike.as_ref().unwrap().line_x_in);
    assert!(
        !closed
            .chosen
            .faults
            .contains(&novo_checks::calc::start::Fault::Spike),
        "{:?}",
        closed.chosen.faults
    );
    assert!(closed.notes.iter().any(|n| n.contains("closed transition")));
    assert!(starts(&doc).is_empty(), "{:#?}", starts(&doc));
}

#[test]
fn an_unknown_transition_falls_back_to_open_and_says_so() {
    let (mut doc, ms) = starter(3.0);
    doc.transact("Odd", |tx| {
        tx.set_property(ms.m1, "start_method", Some("star-delta".into()))?;
        tx.set_property(ms.m1, "changeover_type", Some("slow".into()))
    })
    .unwrap();
    let e = start_of(&doc, ms.m1);
    assert!(!e.chosen.spike.as_ref().unwrap().closed);
    assert!(e.notes.iter().any(|n| n.contains("not recognised")));
}

fn with_duty(doc: &mut Document, ms: &MotorStarter, inertia: f64, starts: Option<f64>) {
    doc.transact("Duty", |tx| {
        tx.set_property(ms.m1, "load_inertia_kgm2", Some(inertia.into()))?;
        tx.set_property(ms.m1, "starts_per_hour", starts.map(Into::into))
    })
    .unwrap();
}

#[test]
fn too_many_starts_per_hour_overheat_the_winding_and_name_what_fits() {
    let (mut doc, ms) = starter(50.0);
    with_duty(&mut doc, &ms, 3.0, Some(60.0));
    let entry = start_of(&doc, ms.m1);
    let h = entry.chosen.heating.as_ref().expect("heating");
    assert!(h.peak_c > h.limit_c, "{h:?}");
    assert!(
        entry
            .chosen
            .faults
            .contains(&novo_checks::calc::start::Fault::Starts)
    );
    let permissible = h.permissible.expect("some rate fits");
    assert!((10.0..60.0).contains(&permissible), "{permissible}");
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    let text = &found[0].message;
    assert!(text.contains("starts per hour heat the winding"), "{text}");
    assert!(text.contains("estimate"), "{text}");
    // The rate it names fits.
    with_duty(&mut doc, &ms, 3.0, Some(permissible));
    assert!(start_of(&doc, ms.m1).chosen.ok());
    assert!(starts(&doc).is_empty());
}

#[test]
fn without_a_stated_rate_the_permissible_rate_is_shown_and_nothing_is_judged() {
    let (mut doc, ms) = starter(50.0);
    with_duty(&mut doc, &ms, 3.0, None);
    let entry = start_of(&doc, ms.m1);
    assert!(entry.chosen.heating.as_ref().unwrap().permissible.is_some());
    assert!(entry.chosen.ok());
    assert!(
        entry
            .notes
            .iter()
            .any(|n| n.contains("starts per hour not stated"))
    );
    assert!(starts(&doc).is_empty());
}

#[test]
fn the_plate_value_limits_the_rate_too() {
    let (mut doc, ms) = starter(50.0);
    with_duty(&mut doc, &ms, 1.5, Some(30.0));
    assert!(start_of(&doc, ms.m1).chosen.ok());
    doc.transact("Plate", |tx| {
        tx.set_property(ms.m1, "max_starts_per_hour", Some(20.0.into()))
    })
    .unwrap();
    let entry = start_of(&doc, ms.m1);
    assert!(!entry.chosen.ok());
    let found = starts(&doc);
    assert!(
        found[0].message.contains("the plate allows"),
        "{}",
        found[0].message
    );
}

#[test]
fn a_drive_takes_more_starts_than_a_direct_start() {
    let (mut doc, ms) = starter(50.0);
    with_duty(&mut doc, &ms, 3.0, Some(10.0));
    let entry = start_of(&doc, ms.m1);
    let rate = |key: &str| {
        entry
            .compared
            .iter()
            .find(|o| o.method.key() == key)
            .and_then(|o| o.heating.as_ref())
            .and_then(|h| h.permissible)
            .unwrap_or(0.0)
    };
    assert!(
        rate("drive") > rate("dol"),
        "{} vs {}",
        rate("drive"),
        rate("dol")
    );
}

#[test]
fn a_hotter_room_and_a_lower_class_cut_the_rate() {
    let (mut doc, ms) = starter(50.0);
    with_duty(&mut doc, &ms, 3.0, Some(10.0));
    let base = start_of(&doc, ms.m1)
        .chosen
        .heating
        .unwrap()
        .permissible
        .unwrap();
    doc.transact("Hot room, class B", |tx| {
        tx.set_property(ms.m1, "ambient_c", Some(55.0.into()))?;
        tx.set_property(ms.m1, "thermal_class", Some("B".into()))
    })
    .unwrap();
    let hot = start_of(&doc, ms.m1)
        .chosen
        .heating
        .unwrap()
        .permissible
        .unwrap_or(0.0);
    assert!(hot < base, "{hot} vs {base}");
}
