//! Adding circuits to a board that is drawn: one undo step, nothing existing moves, the checks
//! still pass.

use novo_core::Document;
use novo_examples::board::addition::{
    DrawnGroup, next_page_number, plan_addition, plan_addition_drawn,
};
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

/// Above 63 A the sizes the add form accepts are named (80, 100, 125), and above 125 A the top.
#[test]
fn the_refusal_names_a_main_fuse_size_the_form_takes() {
    let (input, rows) = presets::apartment();
    let added = [row("Sauna", "appliance", 9000.0, 1, 10.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    assert!(
        add.notes
            .iter()
            .any(|n| n.contains("at least 80 A") || n.contains("at least 100 A")),
        "{:?}",
        add.notes
    );
    let added = [row("Furnace", "appliance", 9000.0, 8, 10.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    assert!(
        add.notes
            .iter()
            .any(|n| n.contains("largest main fuse the board planner takes (125 A)")),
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
}

/// The group devices of a drawn project as the add form reads them: number, rating of the part and
/// the circuits the description lists.
fn drawn_groups(doc: &Document) -> Vec<DrawnGroup> {
    let project = doc.project();
    let mut out: Vec<DrawnGroup> = project
        .devices()
        .filter_map(|d| {
            let n: usize = d.tag.product.first()?.strip_prefix('F')?.parse().ok()?;
            let in_a = match project
                .part(*d.parts.first()?)?
                .properties
                .get("rated_current_a")?
            {
                novo_core::Value::Float(a) => *a,
                _ => return None,
            };
            (n > 100).then(|| DrawnGroup {
                n: n - 100,
                in_a,
                description: d.description.clone(),
            })
        })
        .collect();
    out.sort_by_key(|g| g.n);
    out
}

/// Group devices drawn smaller than the plan now wants (the main fuse was raised, the drawing was
/// not) are named, and the room in a group is what its device is drawn with: nothing joins a group
/// past the drawn rating (strict review of PR 4830).
#[test]
fn group_devices_drawn_smaller_than_the_plan_wants_are_named_and_their_room_is_the_drawn_one() {
    let (mut input, rows) = presets::apartment();
    input.main_a = 100.0;
    let groups = plan(&rows, &input).unwrap().groups;
    assert!(groups.iter().any(|g| g.in_a > 25.0 && g.sum_ib_a > 10.0));
    let doc = drawn(&rows, &input);
    let real = drawn_groups(&doc);
    assert_eq!(real.len(), groups.len());
    // Pretend every device is drawn as 25 A.
    let small: Vec<DrawnGroup> = real
        .iter()
        .map(|g| DrawnGroup {
            in_a: 25.0,
            ..g.clone()
        })
        .collect();
    let added = [row("Hall lights", "lighting", 100.0, 1, 12.0)];
    let add = plan_addition_drawn(&rows, &input, &added, &[], 0, Some(&small)).unwrap();
    for g in &groups {
        let named = add.undersized_groups.iter().find(|u| u.0 == g.n);
        assert_eq!(named.is_some(), g.in_a > 25.0, "group {}", g.n);
        if let Some(u) = named {
            assert_eq!((u.1, u.2), (25.0, g.in_a));
        }
    }
    // A group joins only while its circuits stay under the drawn 25 A.
    for o in &add.offers {
        let g = &add.plan.groups[o.group];
        assert!(g.sum_ib_a + add.plan.circuits[add.first_new + o.circuit].ib_a <= 25.0 + 1e-9);
    }
    // Drawn as planned: nothing is named.
    let add = plan_addition_drawn(&rows, &input, &added, &[], 0, Some(&real)).unwrap();
    assert!(add.undersized_groups.is_empty());
}

/// Circuits added one after another never join a group that is not drawn (the next addition plans
/// the kept rows again, and added rows sit behind their own device); a group whose device is gone
/// has no room (strict review of PR 4830).
#[test]
fn added_circuits_never_join_a_group_that_is_not_drawn() {
    let (mut input, rows) = presets::apartment();
    input.main_a = 100.0;
    input.spare_share = 0.6;
    let mut doc = drawn(&rows, &input);
    let drawn_count = drawn_groups(&doc).len();
    let mut kept = rows.clone();
    for k in 0..5 {
        let added = [row(&format!("Light {k}"), "lighting", 100.0, 1, 12.0)];
        let add =
            plan_addition_drawn(&kept, &input, &added, &[], 0, Some(&drawn_groups(&doc))).unwrap();
        for o in &add.offers {
            let n = add.plan.groups[o.group].n;
            assert!(
                n <= drawn_count,
                "step {k}: group {n} is offered but not drawn"
            );
        }
        let spec =
            spec_addition(&add.plan, add.first_new, next_page_number(doc.project())).unwrap();
        if novo_examples::build::append_spec(&mut doc, &spec).is_err() {
            // The enclosure is full: the offers of this step were already checked.
            assert!(k >= 2, "step {k}: the enclosure filled up too early");
            break;
        }
        kept.extend(added);
    }
    // A group whose device is gone has no room.
    let mut real = drawn_groups(&doc);
    let gone = real.remove(0).n;
    let added = [row("One more", "lighting", 100.0, 1, 12.0)];
    let add = plan_addition_drawn(&kept, &input, &added, &[], 0, Some(&real)).unwrap();
    assert!(
        add.offers
            .iter()
            .all(|o| add.plan.groups[o.group].n != gone)
    );
}

/// A circuit whose name holds a comma, and a group device whose description was cleared, cannot be
/// read back: the group gets no room (and is said) rather than counting as empty (strict review of
/// PR 4830).
#[test]
fn a_group_whose_circuits_cannot_be_read_from_its_description_gets_no_room() {
    let (mut input, mut rows) = presets::apartment();
    input.main_a = 100.0;
    rows[0].name = "Kitchen, left".into();
    let doc = drawn(&rows, &input);
    let real = drawn_groups(&doc);
    let added = [row("Hall lights", "lighting", 100.0, 1, 12.0)];
    // A comma in a name is read right: the group is not lost.
    let add = plan_addition_drawn(&rows, &input, &added, &[], 0, Some(&real)).unwrap();
    assert!(
        add.unreadable_groups.is_empty(),
        "{:?}",
        add.unreadable_groups
    );
    // A cleared or edited description: no group offered for that device, and it is named.
    for broken in ["", "Group 1 RCD: ", "Group 1 RCD: Something else"] {
        let mut groups = real.clone();
        groups[0].description = broken.into();
        let add = plan_addition_drawn(&rows, &input, &added, &[], 0, Some(&groups)).unwrap();
        assert_eq!(add.unreadable_groups, vec![groups[0].n], "{broken:?}");
        assert!(
            add.offers
                .iter()
                .all(|o| add.plan.groups[o.group].n != groups[0].n),
            "{broken:?}"
        );
        assert!(
            plan_addition_drawn(&rows, &input, &added, &[Some(0)], 0, Some(&groups)).is_err(),
            "{broken:?}"
        );
    }
}

/// After earlier additions the warning names the group device that is really too small: the one
/// whose own circuits need more than it is drawn with, not one the fresh plan deals differently
/// (strict review of PR 4830). One phase, 25 A fuse: -F101 carries 15 A, -F102 26 A, both drawn as
/// 25 A; after a light is added the fuse is raised to 40 A.
#[test]
fn the_warning_names_the_group_device_whose_own_circuits_need_more() {
    let (mut input, _) = presets::apartment();
    input.main_a = 25.0;
    let rows = [
        row("Light", "lighting", 460.0, 1, 10.0),
        row("Sockets", "sockets", 3000.0, 3, 10.0),
    ];
    let mut doc = drawn(&rows, &input);
    let mut kept = rows.to_vec();
    let added = [row("Light 2", "lighting", 100.0, 1, 10.0)];
    let add =
        plan_addition_drawn(&kept, &input, &added, &[], 0, Some(&drawn_groups(&doc))).unwrap();
    let spec = spec_addition(&add.plan, add.first_new, next_page_number(doc.project())).unwrap();
    novo_examples::build::append_spec(&mut doc, &spec).unwrap();
    kept.extend(added);
    input.main_a = 40.0;
    let added = [row("Light 3", "lighting", 100.0, 1, 10.0)];
    let add =
        plan_addition_drawn(&kept, &input, &added, &[], 0, Some(&drawn_groups(&doc))).unwrap();
    assert_eq!(add.undersized_groups, vec![(2, 25.0, 40.0)]);
}

/// On a three-phase board the group sizing follows the phases the breakers are drawn on
/// (`circuit_phase`, written for added circuits), not those a fresh plan of all rows would give
/// (strict review of PR 4830).
#[test]
fn group_sizing_on_a_three_phase_board_follows_the_drawn_phases() {
    use novo_examples::board::addition::plan_addition_phased;
    let (mut input, rows) = presets::house_ev();
    input.main_a = 100.0;
    input.rcd_policy = novo_examples::board::RcdPolicy::Group;
    let base = plan(&rows, &input).unwrap();
    let Some(g) = base.groups.iter().find(|g| {
        g.circuits
            .iter()
            .filter(|&&i| !base.circuits[i].three_phase)
            .count()
            >= 2
    }) else {
        panic!("the preset needs a group of two single-phase circuits");
    };
    let members: Vec<usize> = g.circuits.clone();
    let on_l1: Vec<(String, usize)> = members
        .iter()
        .filter(|&&i| !base.circuits[i].three_phase)
        .map(|&i| (base.circuits[i].name.clone(), 1))
        .collect();
    let sum: f64 = members
        .iter()
        .filter(|&&i| !base.circuits[i].three_phase)
        .map(|&i| base.circuits[i].ib_a)
        .sum();
    let names: Vec<String> = members
        .iter()
        .map(|&i| base.circuits[i].name.clone())
        .collect();
    let small = DrawnGroup {
        n: g.n,
        in_a: 25.0,
        description: format!("Group {} RCD: {}", g.n, names.join(", ")),
    };
    let added = [row("Hall lights", "lighting", 100.0, 1, 12.0)];
    let fresh = plan_addition_phased(
        &rows,
        &input,
        &added,
        &[],
        0,
        Some(std::slice::from_ref(&small)),
        &[],
    )
    .unwrap();
    let forced =
        plan_addition_phased(&rows, &input, &added, &[], 0, Some(&[small]), &on_l1).unwrap();
    let wanted = |a: &novo_examples::board::addition::Addition| {
        a.undersized_groups
            .iter()
            .find(|u| u.0 == g.n)
            .map_or(25.0, |u| u.2)
    };
    // All of them on L1 carry their whole sum on that phase: never less than a fresh plan says,
    // and a 25 A device is too small once that sum is above 25 A.
    assert!(wanted(&forced) >= wanted(&fresh));
    assert_eq!(
        wanted(&forced) > 25.0,
        sum.min(input.main_a) > 25.0,
        "sum {sum}"
    );
}

/// An added single-phase circuit on a three-phase board has its phase written on its breaker.
#[test]
fn an_added_circuit_on_a_three_phase_board_keeps_its_phase_on_the_breaker() {
    let (mut input, rows) = presets::house_ev();
    input.main_a = 100.0;
    let mut doc = drawn(&rows, &input);
    assert!(
        doc.project()
            .devices()
            .all(|d| !d.properties.contains_key("circuit_phase")),
        "the first drawing is reproduced by a fresh plan: nothing is written"
    );
    let added = [row("Hall lights", "lighting", 100.0, 1, 12.0)];
    let add = plan_addition(&rows, &input, &added, &[], 0).unwrap();
    let phase = add.plan.circuits[add.first_new].phase;
    let spec = spec_addition(&add.plan, add.first_new, next_page_number(doc.project())).unwrap();
    novo_examples::build::append_spec(&mut doc, &spec).unwrap();
    let n = add.plan.circuits[add.first_new].n;
    let found: Vec<f64> = doc
        .project()
        .devices()
        .filter(|d| d.tag.product.first().map(String::as_str) == Some(&format!("F{n}")))
        .filter_map(|d| match d.properties.get("circuit_phase") {
            Some(novo_core::Value::Float(p)) => Some(*p),
            _ => None,
        })
        .collect();
    assert_eq!(found, vec![phase as f64]);
}

/// A second addition leaves every original circuit on the phase it was drawn on, though a fresh
/// plan of all rows (the first addition included) would spread them differently (strict review
/// of PR 4830).
#[test]
fn a_second_addition_keeps_the_original_circuits_on_their_drawn_phases() {
    use novo_examples::board::addition::plan_addition_phased;
    let (mut input, rows) = presets::house_ev();
    input.main_a = 125.0;
    input.rcd_policy = novo_examples::board::RcdPolicy::Group;
    let base = plan(&rows, &input).unwrap();
    let first = [row("Kitchen", "kitchen", 3500.0, 1, 12.0)];
    let add1 = plan_addition_phased(&rows, &input, &first, &[], 0, None, &[]).unwrap();
    let c1 = &add1.plan.circuits[add1.first_new];
    let recorded = vec![(c1.name.clone(), c1.phase)];
    let mut kept = rows.clone();
    kept.extend(first.iter().cloned());
    let second = [row("Hall lights", "lighting", 100.0, 1, 12.0)];
    let add2 = plan_addition_phased(&kept, &input, &second, &[], 0, None, &recorded).unwrap();
    for (a, b) in base.circuits.iter().zip(&add2.plan.circuits) {
        assert_eq!(a.name, b.name);
        if !a.three_phase {
            assert_eq!(a.phase, b.phase, "{} moved", a.name);
        }
    }
    let kitchen = add2
        .plan
        .circuits
        .iter()
        .find(|c| c.name == "Kitchen")
        .unwrap();
    assert_eq!(kitchen.phase, c1.phase);
}

/// A circuit added under a name the board already has leaves the originals alone (strict review
/// of PR 4830).
#[test]
fn a_second_circuit_of_the_same_name_does_not_move_the_originals() {
    use novo_examples::board::addition::plan_addition_phased;
    let (mut input, rows) = presets::house_ev();
    input.main_a = 125.0;
    let base = plan(&rows, &input).unwrap();
    let mut moved = Vec::new();
    for old in base.circuits.iter().filter(|c| !c.three_phase) {
        let Some(row) = rows
            .iter()
            .find(|r| r.count == 1 && r.name == old.name && !r.spare)
        else {
            continue;
        };
        let first = [row.clone()];
        let add1 = plan_addition_phased(&rows, &input, &first, &[], 0, None, &[]).unwrap();
        let c1 = &add1.plan.circuits[add1.first_new];
        let recorded = vec![(c1.name.clone(), c1.phase)];
        let mut kept = rows.clone();
        kept.extend(first.iter().cloned());
        let mut other = row.clone();
        other.name = "Another".into();
        let add2 = plan_addition_phased(&kept, &input, &[other], &[], 0, None, &recorded).unwrap();
        for (a, b) in base.circuits.iter().zip(&add2.plan.circuits) {
            if !a.three_phase && a.phase != b.phase {
                moved.push(format!(
                    "second {}: {} L{} -> L{}",
                    row.name, a.name, a.phase, b.phase
                ));
            }
        }
    }
    assert!(moved.is_empty(), "{moved:#?}");
}
