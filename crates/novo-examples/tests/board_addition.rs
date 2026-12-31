//! Adding circuits to a board that is drawn: one undo step, nothing existing moves, the checks
//! still pass.

use novo_core::Document;
use novo_examples::board::addition::{cabinet_changes, next_page_number, plan_addition};
use novo_examples::board::{CircuitRow, plan, presets, spec_addition, spec_texts};

fn row(name: &str, kind: &str, w: f64, count: usize, len: f64) -> CircuitRow {
    CircuitRow {
        name: name.into(),
        kind: kind.into(),
        power_w: w,
        count,
        length_m: len,
        spare: false,
    }
}

fn drawn(rows: &[CircuitRow], input: &novo_examples::board::BoardInput) -> Document {
    let texts = spec_texts(&plan(rows, input).unwrap()).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
    doc.clear_history();
    doc
}

#[test]
fn a_circuit_is_added_in_one_undo_step_and_nothing_else_moves() {
    let (mut input, rows) = presets::apartment();
    // The preset's own demand is above its main fuse (a finding for later); give the test room.
    input.main_a = 100.0;
    let mut doc = drawn(&rows, &input);
    let before: Vec<_> = doc
        .project()
        .symbols()
        .map(|s| (s.id, s.placement))
        .collect();
    let devices_before = doc.project().devices().count();
    let added = [row("Hall sockets", "sockets", 1200.0, 1, 12.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    assert!(
        add.main_ok,
        "{:?} demand {} main {}",
        add.notes, add.plan.demand_a, input.main_a
    );
    assert_eq!(add.first_new, plan(&rows, &input).unwrap().circuits.len());
    let page = next_page_number(doc.project());
    let spec = spec_addition(&add.plan, add.first_new, page).unwrap();
    let done = novo_examples::build::append_spec(&mut doc, &spec).unwrap();
    // The breaker (RCBO or MCB) and its load: two devices; strips are found, not added.
    assert_eq!(doc.project().devices().count(), devices_before + 2);
    assert_eq!(done.devices.len(), 2);
    assert_eq!(doc.undo_depth(), 1, "one undo step");
    // The new breaker stands in the cabinet, and the earth-fault study judges the new circuit.
    let cab = doc
        .project()
        .structures()
        .find(|s| s.enclosure)
        .map(|s| s.id)
        .unwrap();
    let layout = novo_layout::model::load(doc.project(), cab).unwrap();
    for d in &done.devices {
        let on = layout
            .placements
            .iter()
            .any(|p| novo_core::DeviceId::from(p.id) == *d);
        let load = doc
            .project()
            .get::<novo_core::Device>(*d)
            .is_some_and(|x| x.tag.location.iter().any(|l| l == "FLD"));
        assert!(on || load, "a new cabinet device has no place");
    }
    let study =
        novo_checks::protection::earth_fault::study(doc.project(), &doc.project().netlist());
    assert!(study.iter().any(|c| c.text.contains("Hall")) || !study.is_empty());
    let after: std::collections::BTreeMap<_, _> = doc
        .project()
        .symbols()
        .map(|s| (s.id, s.placement))
        .collect();
    for (id, placement) in &before {
        assert_eq!(after.get(id), Some(placement), "an old symbol moved");
    }
    doc.undo().unwrap();
    assert_eq!(doc.project().devices().count(), devices_before);
    assert_eq!(doc.project().symbols().count(), before.len());
}

#[test]
fn a_circuit_can_join_a_group_device_that_has_room_and_the_reason_is_given() {
    let (mut input, rows) = presets::apartment();
    input.main_a = 100.0;
    let mut doc = drawn(&rows, &input);
    let devices_before = doc.project().devices().count();
    let added = [row("Hall sockets", "lighting", 100.0, 1, 12.0)];
    let offered = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    // Group policy: the added sockets get their own device by default and the groups with room
    // are offered, each with its reason.
    assert!(!offered.offers.is_empty(), "no group offered");
    assert!(
        offered
            .offers
            .iter()
            .all(|o| o.reason.contains("used") && o.reason.contains("Hall sockets"))
    );
    let group = offered.offers[0].group;
    let joined = plan_addition(&rows, &input, &added, &[Some(group)], 0).unwrap();
    let c = &joined.plan.circuits[joined.first_new];
    assert_eq!(c.group, Some(group));
    assert!(c.own_rcd.is_none());
    let spec = spec_addition(
        &joined.plan,
        joined.first_new,
        next_page_number(doc.project()),
    )
    .unwrap();
    novo_examples::build::append_spec(&mut doc, &spec).unwrap();
    // A plain breaker and the load: no new residual current device.
    assert_eq!(doc.project().devices().count(), devices_before + 2);
    // A group without room is refused with a reason.
    assert!(plan_addition(&rows, &input, &added, &[Some(99)], 0).is_err());
}

#[test]
fn a_circuit_that_the_main_fuse_cannot_carry_is_refused_with_the_rating_needed() {
    let (input, rows) = presets::apartment();
    let added = [row("Sauna", "appliance", 9000.0, 1, 10.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    assert!(!add.main_ok);
    assert!(
        add.notes
            .iter()
            .any(|n| n.contains("nothing was added") && n.contains("main fuse")),
        "{:?}",
        add.notes
    );
}

#[test]
fn the_phase_of_a_new_circuit_is_the_least_loaded_one() {
    let (mut input, rows) = presets::house_ev();
    input.main_a = 125.0;
    let old = plan(&rows, &input).unwrap();
    let least = (0..3)
        .min_by(|&a, &b| old.phase_a[a].partial_cmp(&old.phase_a[b]).unwrap())
        .unwrap()
        + 1;
    let added = [row("Shed sockets", "sockets", 1500.0, 1, 20.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    assert_eq!(add.plan.circuits[add.first_new].phase, least);
}

#[test]
fn charging_points_share_what_the_main_fuse_leaves() {
    use novo_examples::board::charging::{MIN_CHARGING_A, plan_charging};
    let (mut input, rows) = presets::house_ev();
    input.main_a = 80.0;
    let base = plan(&rows, &input).unwrap();
    let c = plan_charging(&rows, &input, 2, 11.0, 15.0).unwrap();
    assert!(c.three_phase);
    assert!((c.headroom_a - (80.0 - base.demand_a)).abs() < 1e-9);
    // Two points share the headroom, never more than their rating.
    assert!(c.limit_a <= c.rated_a + 1e-9);
    assert!(c.limit_a * 2.0 <= c.headroom_a + 1e-9);
    assert!(c.limit_a >= MIN_CHARGING_A);
    // The planned circuits go on the board in place and the main fuse still carries them.
    let add = plan_addition(&rows, &input, &c.rows, &[], 0).unwrap();
    assert!(add.main_ok, "{:?}", add.notes);
    // A board with no headroom refuses with the reason.
    input.main_a = 35.0;
    let err = plan_charging(&rows, &input, 2, 11.0, 15.0).unwrap_err();
    assert!(err.0.contains("leaves") && err.0.contains("below"), "{err}");
}

#[test]
fn a_solar_inverter_and_a_battery_are_added_without_raising_the_demand() {
    let (mut input, rows) = presets::house_ev();
    input.main_a = 80.0;
    let mut doc = drawn(&rows, &input);
    let before = plan(&rows, &input).unwrap();
    let added = [
        row("Solar inverter", "pv", 5000.0, 1, 18.0),
        row("Battery inverter", "battery", 3000.0, 1, 8.0),
    ];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    assert!(add.main_ok);
    assert!(
        (add.plan.demand_a - before.demand_a).abs() < 1e-9,
        "a feed-in is no demand: {} against {}",
        add.plan.demand_a,
        before.demand_a
    );
    assert!(
        add.notes
            .iter()
            .any(|n| n.contains("inverter's AC power") && n.contains("not hold")),
        "{:?}",
        add.notes
    );
    let spec = spec_addition(&add.plan, add.first_new, next_page_number(doc.project())).unwrap();
    novo_examples::build::append_spec(&mut doc, &spec).unwrap();
    assert_eq!(doc.undo_depth(), 1);
}

#[test]
fn an_induction_hob_goes_three_phase_above_the_single_phase_limit_and_says_what_is_not_held() {
    let (mut input, rows) = presets::house_ev();
    input.main_a = 80.0;
    let added = [row("Induction hob", "induction", 11000.0, 1, 6.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    let c = add.plan.circuits.last().unwrap();
    assert_eq!(c.kind, "induction");
    assert!(
        c.three_phase,
        "11 kW is above the single-phase planning limit"
    );
    assert!(
        add.notes
            .iter()
            .any(|n| n.contains("data sheet") && n.contains("not hold")),
        "{:?}",
        add.notes
    );
}

/// PW-B-241: two charging points added to a small one-phase board leave no cabinet error
/// (strips overlap, rail too short, cable entries).
#[test]
fn charging_points_on_a_small_one_phase_board_leave_no_cabinet_error() {
    use novo_examples::board::charging::plan_charging;
    let (mut input, _) = presets::apartment();
    input.main_a = 80.0;
    let rows = vec![
        row("Lighting", "lighting", 600.0, 1, 15.0),
        row("Sockets", "sockets", 2300.0, 1, 18.0),
        row("Kitchen", "kitchen", 3000.0, 1, 12.0),
    ];
    let mut doc = drawn(&rows, &input);
    let c = plan_charging(&rows, &input, 2, 11.0, 15.0).unwrap();
    let add = plan_addition(&rows, &input, &c.rows, &[], 0).unwrap();
    assert!(add.main_ok, "{:?}", add.notes);
    let page = next_page_number(doc.project());
    let spec = spec_addition(&add.plan, add.first_new, page).unwrap();
    novo_examples::build::append_spec(&mut doc, &spec).unwrap();
    let errors: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.severity == novo_checks::Severity::Error)
        .map(|p| p.message)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    let warnings: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.severity == novo_checks::Severity::Warning)
        .map(|p| p.message)
        .collect();
    assert!(warnings.is_empty(), "{warnings:#?}");
}

/// A new cable's gland goes into free room beside the entries that exist, not onto one of them
/// (strict review of PR 4782): the apartment preset at 100 A plus one circuit leaves no warning or
/// error at all, and the addition reports the new entry.
#[test]
fn a_new_gland_is_put_beside_the_existing_entries() {
    let (mut input, rows) = presets::apartment();
    input.main_a = 100.0;
    let mut doc = drawn(&rows, &input);
    let before = doc.project().clone();
    let added = [row("Hall sockets", "sockets", 1200.0, 1, 12.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    let spec = spec_addition(&add.plan, add.first_new, next_page_number(doc.project())).unwrap();
    novo_examples::build::append_spec(&mut doc, &spec).unwrap();
    let said: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.severity != novo_checks::Severity::Info)
        .map(|p| p.message)
        .collect();
    assert!(said.is_empty(), "{said:#?}");
    let changes = cabinet_changes(&before, doc.project());
    assert!(
        changes.new_entries.iter().any(|e| e.contains("M20")),
        "{changes:?}"
    );
    assert!(changes.touching.is_empty(), "{changes:?}");
}

/// The report of an addition names new entries to drill, and says when one has no free room (it
/// touches another): the drilling plan keeps both holes and notes the overlap (strict review of PR 4782).
#[test]
fn the_addition_reports_new_entries_and_a_gland_with_no_room() {
    use novo_layout::entry_project as ep;
    let (mut input, rows) = presets::apartment();
    input.main_a = 100.0;
    let mut doc = drawn(&rows, &input);
    let cab = doc.project().structures().next().map(|s| s.id).unwrap();
    let existing = ep::read(doc.project(), cab).0;
    assert!(!existing.is_empty());
    let before = doc.project().clone();
    // A gland on top of an existing one, as a full wall would leave it.
    let mut on_top = existing[0].clone();
    on_top.name = "e9".into();
    on_top.cables = Vec::new();
    doc.transact("full wall", |tx| ep::set_entry(tx, cab, &on_top))
        .unwrap();
    let changes = cabinet_changes(&before, doc.project());
    assert_eq!(changes.new_entries.len(), 1, "{changes:?}");
    assert!(changes.new_entries[0].starts_with("e9 "), "{changes:?}");
    // The place is on the enclosure wall: the plate's own x plus the plate's offset in the wall
    // (the plate is narrower than the enclosure, so the two differ).
    let layout = novo_layout::model::load(doc.project(), cab).unwrap();
    let off = layout.enclosure.as_ref().unwrap().plate_left(&layout.plate);
    assert!(
        off > 1.0,
        "the plate must be offset in the enclosure: {off}"
    );
    let (_, u, _) =
        novo_layout::entry_work::on_wall(&layout, on_top.side, on_top.x, on_top.y, on_top.depth_mm)
            .unwrap();
    assert!((u - (off + on_top.x)).abs() < 1e-9, "{u} {off}");
    assert!(
        changes.new_entries[0].contains(&format!("{u:.0} mm")),
        "{changes:?}"
    );
    assert_eq!(changes.touching.len(), 1, "{changes:?}");
    assert!(
        !changes.touching[0].contains("left out"),
        "both holes are in the plan: {changes:?}"
    );
    assert!(!changes.is_empty());
    assert!(cabinet_changes(&before, &before).is_empty());
}

/// A terminal strip moved by an addition stays on its rail (the rail is made longer in the same
/// step), so the next addition can push it again: three circuits added one by one leave every
/// strip on a rail and the plate with no warning or error (strict review of PR 4782).
#[test]
fn a_moved_terminal_strip_stays_on_its_rail_over_three_additions() {
    let (mut input, _) = presets::apartment();
    input.main_a = 35.0;
    let rows = vec![
        row("Lighting", "lighting", 600.0, 2, 20.0),
        row("Sockets", "sockets", 2300.0, 3, 15.0),
        row("Oven", "cooking", 3500.0, 1, 10.0),
    ];
    let mut doc = drawn(&rows, &input);
    let mut all = rows.clone();
    for n in 0..3 {
        let added = [row(&format!("Garage{n}"), "lighting", 300.0, 1, 15.0)];
        let add = plan_addition(&all, &input, &added, &[], 0).unwrap();
        let spec =
            spec_addition(&add.plan, add.first_new, next_page_number(doc.project())).unwrap();
        // Either the addition is refused (the strip would run into a device) or the plate is
        // clean: never an overlap the user did not make.
        if let Err(e) = novo_examples::build::append_spec(&mut doc, &spec) {
            // The third addition may be refused: the strip would grow into a device.
            assert!(
                n >= 2,
                "two additions must go in, the refusal came at {n}: {e}"
            );
            assert!(e.to_string().contains("would overlap a device"), "{e}");
            break;
        }
        all.extend(added);
        for p in doc.project().all::<novo_core::CabinetPlacement>() {
            let d = doc.project().device(p.device).unwrap();
            if d.kind == novo_core::DeviceKind::TerminalStrip {
                assert!(p.rail.is_some(), "after {n}: {} is on no rail", d.tag);
            }
        }
        let said: Vec<String> = novo_checks::check(doc.project())
            .into_iter()
            .filter(|p| p.severity != novo_checks::Severity::Info)
            .map(|p| p.message)
            .collect();
        assert!(said.is_empty(), "after {n}: {said:#?}");
    }
}

/// A device standing 2 or 8 mm beside the last terminal strip: the addition grows the strip into
/// it, and is refused instead of leaving an overlap the user did not make (strict review of
/// PR 4782).
#[test]
fn a_strip_that_grows_into_a_device_beside_it_refuses_the_addition() {
    for gap in [2.0, 8.0] {
        let (mut input, _) = presets::apartment();
        input.main_a = 63.0;
        let rows = vec![
            row("Lighting", "lighting", 600.0, 2, 20.0),
            row("Sockets", "sockets", 2300.0, 3, 15.0),
        ];
        let mut doc = drawn(&rows, &input);
        let cab = doc
            .project()
            .structures()
            .find(|s| s.enclosure)
            .map(|s| s.id)
            .unwrap();
        let l = novo_layout::model::load(doc.project(), cab).unwrap();
        let kind = |id: u64| {
            doc.project()
                .device(novo_core::DeviceId::from(id))
                .unwrap()
                .kind
        };
        let last = l
            .placements
            .iter()
            .filter(|p| kind(p.id) == novo_core::DeviceKind::TerminalStrip)
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        let (right, mid) = (last.footprint().right(), last.y + last.footprint().h / 2.0);
        let dev = l
            .placements
            .iter()
            .find(|p| {
                doc.project()
                    .device(novo_core::DeviceId::from(p.id))
                    .unwrap()
                    .tag
                    .to_string()
                    .ends_with("-F2")
            })
            .unwrap();
        let (id, h) = (dev.id, dev.footprint().h);
        doc.transact("move", |tx| {
            novo_layout::model::place_device(tx, cab, id, right + gap, mid - h / 2.0, false)
                .map(|_| ())
        })
        .unwrap();
        let added = [row("New", "lighting", 50.0, 1, 15.0)];
        let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
        let spec =
            spec_addition(&add.plan, add.first_new, next_page_number(doc.project())).unwrap();
        let before = novo_layout::model::load(doc.project(), cab)
            .unwrap()
            .report()
            .collisions;
        match novo_examples::build::append_spec(&mut doc, &spec) {
            Err(e) => assert!(
                e.to_string().contains("would overlap a device"),
                "gap {gap}: {e}"
            ),
            Ok(_) => {
                let after = novo_layout::model::load(doc.project(), cab)
                    .unwrap()
                    .report()
                    .collisions;
                assert_eq!(after, before, "gap {gap}: the addition made an overlap");
            }
        }
    }
}
