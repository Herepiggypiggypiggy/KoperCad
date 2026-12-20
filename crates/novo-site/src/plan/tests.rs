use super::checks::run;
use super::route::route_all;
use super::*;
use crate::model::{
    AreaKind, DescriptorSnapshot, InstanceId, LinkKind, NewInstance, Placement, PortKind, PortRef,
    PortSnapshot, Rect, Site,
};

fn snap(ports: Vec<PortSnapshot>) -> DescriptorSnapshot {
    DescriptorSnapshot {
        module_id: "generic.box".into(),
        kit_id: "core".into(),
        kit_version: "1".into(),
        schema: 1,
        width_mm: 2000.0,
        depth_mm: 2000.0,
        height_mm: 2000.0,
        ports,
        stub: false,
    }
}

fn add(site: &mut Site, name: &str, x: f64, y: f64, ports: Vec<PortSnapshot>) -> InstanceId {
    site.add_instance(NewInstance {
        name: name.into(),
        tag_prefix: format!("-{name}"),
        area: None,
        placement: Placement::at(x, y),
        wizard: Default::default(),
        snapshot: snap(ports),
    })
    .unwrap()
}

fn out(id: &str, k: PortKind) -> PortSnapshot {
    PortSnapshot::new(id, k)
}

/// MCC at the left, a pump 20 m to the right, one tray between them.
fn two_machines() -> (Site, InstanceId, InstanceId) {
    let mut s = Site::new("t");
    let a = add(
        &mut s,
        "MCC",
        0.0,
        0.0,
        vec![out("p", PortKind::PowerOut), out("s", PortKind::SignalOut)],
    );
    let b = add(
        &mut s,
        "P1",
        20_000.0,
        0.0,
        vec![out("p", PortKind::PowerIn), out("s", PortKind::SignalIn)],
    );
    (s, a, b)
}

#[test]
fn a_straight_tray_gives_the_hand_length() {
    let (mut s, a, b) = two_machines();
    let l = s
        .add_link(PortRef::new(a, "p"), PortRef::new(b, "p"))
        .unwrap();
    let mut plan = PlanData::default();
    // Centres are at (1000,1000) and (21000,1000); the tray runs y=1000 from x=1000 to 21000.
    plan.add_tray(
        "T",
        TrayKind::Tray,
        vec![(1000.0, 1000.0), (21_000.0, 1000.0)],
        100_000.0,
        true,
    )
    .unwrap();
    let r = route_all(&s, &plan);
    let route = &r.routes[&l];
    assert!(!route.straight);
    // 20 m of tray plus 2 x 1.5 m slack.
    assert!((route.length_m - 23.0).abs() < 1e-6, "{}", route.length_m);
}

#[test]
fn a_branch_joins_the_main_tray_in_its_body() {
    let (mut s, a, b) = two_machines();
    let c = add(
        &mut s,
        "P2",
        10_000.0,
        10_000.0,
        vec![out("p", PortKind::PowerIn)],
    );
    let l = s
        .add_link(PortRef::new(a, "p"), PortRef::new(c, "p"))
        .unwrap();
    let _ = b;
    let mut plan = PlanData::default();
    plan.add_tray(
        "main",
        TrayKind::Tray,
        vec![(1000.0, 1000.0), (21_000.0, 1000.0)],
        100_000.0,
        true,
    )
    .unwrap();
    // Branch from the middle of the main tray up to P2's centre (11000, 11000).
    plan.add_tray(
        "branch",
        TrayKind::Tray,
        vec![(11_000.0, 1000.0), (11_000.0, 11_000.0)],
        100_000.0,
        true,
    )
    .unwrap();
    let r = route_all(&s, &plan);
    let route = &r.routes[&l];
    assert!(!route.straight);
    assert_eq!(route.trays.len(), 2);
    // 10 m along main, 10 m up the branch, plus slack.
    assert!((route.length_m - 23.0).abs() < 1e-6, "{}", route.length_m);
}

#[test]
fn no_tray_means_a_straight_flagged_link() {
    let (mut s, a, b) = two_machines();
    let l = s
        .add_link(PortRef::new(a, "p"), PortRef::new(b, "p"))
        .unwrap();
    let plan = PlanData::default();
    let r = route_all(&s, &plan);
    assert!(r.routes[&l].straight);
    let f = run(&s, &plan);
    assert!(f.iter().any(|f| f.code == "SPLAN-05"));
}

#[test]
fn fill_sums_the_sections_and_trips_over_the_limit() {
    let (mut s, a, b) = two_machines();
    s.add_link(PortRef::new(a, "p"), PortRef::new(b, "p"))
        .unwrap();
    let mut plan = PlanData::default();
    // One power link takes 1200 mm2; a 2000 mm2 tray is 60 % full, above the 40 % limit.
    let t = plan
        .add_tray(
            "T",
            TrayKind::Tray,
            vec![(1000.0, 1000.0), (21_000.0, 1000.0)],
            2000.0,
            true,
        )
        .unwrap();
    let r = route_all(&s, &plan);
    assert!((r.fill(&plan, t) - 0.6).abs() < 1e-9);
    assert!(run(&s, &plan).iter().any(|f| f.code == "SPLAN-06"));
    plan.trays.get_mut(&t).unwrap().section_mm2 = 10_000.0;
    assert!(!run(&s, &plan).iter().any(|f| f.code == "SPLAN-06"));
}

#[test]
fn power_and_signal_without_divider_is_reported() {
    let (mut s, a, b) = two_machines();
    s.add_link(PortRef::new(a, "p"), PortRef::new(b, "p"))
        .unwrap();
    s.add_link(PortRef::new(a, "s"), PortRef::new(b, "s"))
        .unwrap();
    let mut plan = PlanData::default();
    let t = plan
        .add_tray(
            "T",
            TrayKind::Tray,
            vec![(1000.0, 1000.0), (21_000.0, 1000.0)],
            100_000.0,
            false,
        )
        .unwrap();
    assert!(run(&s, &plan).iter().any(|f| f.code == "SPLAN-07"));
    plan.trays.get_mut(&t).unwrap().divider = true;
    assert!(!run(&s, &plan).iter().any(|f| f.code == "SPLAN-07"));
}

#[test]
fn a_process_link_uses_only_a_pipe_corridor() {
    let mut s = Site::new("t");
    let a = add(&mut s, "TK", 0.0, 0.0, vec![out("o", PortKind::ProcessOut)]);
    let b = add(
        &mut s,
        "P1",
        10_000.0,
        0.0,
        vec![out("i", PortKind::ProcessIn)],
    );
    let l = s
        .add_link(PortRef::new(a, "o"), PortRef::new(b, "i"))
        .unwrap();
    let mut plan = PlanData::default();
    plan.add_tray(
        "cable",
        TrayKind::Tray,
        vec![(1000.0, 1000.0), (11_000.0, 1000.0)],
        1e6,
        true,
    )
    .unwrap();
    assert!(route_all(&s, &plan).routes[&l].straight);
    plan.add_tray(
        "pipes",
        TrayKind::PipeCorridor,
        vec![(1000.0, 1000.0), (11_000.0, 1000.0)],
        1e6,
        false,
    )
    .unwrap();
    assert!(!route_all(&s, &plan).routes[&l].straight);
    assert_eq!(plan.trays.len(), 2);
}

#[test]
fn overlap_outline_and_aisle() {
    let mut s = Site::new("t");
    let hall = s
        .add_area(
            "Hall",
            "HALL",
            AreaKind::ProcessHall,
            None,
            Some(Rect::new(0.0, 0.0, 9000.0, 5000.0)),
        )
        .unwrap();
    let a = add(&mut s, "A", 0.0, 0.0, vec![]);
    let b = add(&mut s, "B", 2500.0, 0.0, vec![]); // gap 500 mm
    let c = add(&mut s, "C", 1000.0, 1000.0, vec![]); // overlaps A
    for id in [a, b, c] {
        s.set_instance_area(id, Some(hall)).unwrap();
    }
    let d = add(&mut s, "D", 20_000.0, 0.0, vec![]);
    s.set_instance_area(d, Some(hall)).unwrap(); // outside the outline
    let f = run(&s, &PlanData::default());
    let has = |code: &str, text: &str| f.iter().any(|f| f.code == code && f.message.contains(text));
    assert!(has("SPLAN-04", "A and C overlap"));
    assert!(has("SPLAN-04", "D is not inside"));
    assert!(has("SPLAN-08", "500 mm"));
}

#[test]
fn an_interlock_cycle_is_an_error_and_a_chain_is_not() {
    let mut s = Site::new("t");
    let il = || vec![out("a", PortKind::Interlock), out("b", PortKind::Interlock)];
    let a = add(&mut s, "A", 0.0, 0.0, il());
    let b = add(&mut s, "B", 5000.0, 0.0, il());
    let c = add(&mut s, "C", 10_000.0, 0.0, il());
    s.add_link(PortRef::new(a, "a"), PortRef::new(b, "a"))
        .unwrap();
    s.add_link(PortRef::new(b, "b"), PortRef::new(c, "a"))
        .unwrap();
    assert!(
        !run(&s, &PlanData::default())
            .iter()
            .any(|f| f.code == "SPLAN-21")
    );
    s.add_link(PortRef::new(c, "b"), PortRef::new(a, "b"))
        .unwrap();
    let f = run(&s, &PlanData::default());
    let cycle = f
        .iter()
        .find(|f| f.code == "SPLAN-21")
        .expect("cycle found");
    assert!(
        cycle.message.contains("A -> B -> C -> A"),
        "{}",
        cycle.message
    );
}

#[test]
fn typical_supply_is_labelled_and_entered_is_not() {
    let mut s = Site::new("t");
    assert!(
        run(&s, &PlanData::default())
            .iter()
            .any(|f| f.code == "SPLAN-11")
    );
    s.supply.voltage_v = crate::model::Quantity::entered(400.0);
    s.supply.frequency_hz = crate::model::Quantity::entered(50.0);
    s.supply.short_circuit_ka = crate::model::Quantity::entered(25.0);
    assert!(
        !run(&s, &PlanData::default())
            .iter()
            .any(|f| f.code == "SPLAN-11")
    );
}

#[test]
fn tray_edits_are_validated() {
    let mut p = PlanData::default();
    assert!(
        p.add_tray("x", TrayKind::Tray, vec![(0.0, 0.0)], 1.0, false)
            .is_err()
    );
    assert!(
        p.add_tray(
            "x",
            TrayKind::Tray,
            vec![(0.0, 0.0), (0.0, 0.0)],
            1.0,
            false
        )
        .is_err()
    );
    assert!(
        p.add_tray(
            "x",
            TrayKind::Tray,
            vec![(0.0, 0.0), (f64::NAN, 1.0)],
            1.0,
            false
        )
        .is_err()
    );
    assert!(
        p.add_tray(
            "x",
            TrayKind::Tray,
            vec![(0.0, 0.0), (1000.0, 0.0)],
            0.0,
            false
        )
        .is_err()
    );
    let id = p
        .add_tray(
            "x",
            TrayKind::Tray,
            vec![(0.0, 0.0), (1000.0, 0.0)],
            10.0,
            false,
        )
        .unwrap();
    p.move_point(id, 1, (2000.0, 0.0)).unwrap();
    assert!((p.trays[&id].length_mm() - 2000.0).abs() < 1e-9);
    assert!(p.move_point(id, 5, (0.0, 0.0)).is_err());
    p.remove_tray(id).unwrap();
    assert!(p.remove_tray(id).is_err());
    let _ = LinkKind::Power;
}

#[test]
fn plan_block_round_trips_and_undoes_beside_the_site_block() {
    use novo_core::Document;
    let mut doc = Document::default();
    assert!(store::load(doc.project()).unwrap().is_none());
    let id = store::edit(&mut doc, "Add tray", |p| {
        p.add_tray(
            "T",
            TrayKind::Trench,
            vec![(0.0, 0.0), (5000.0, 0.0)],
            5000.0,
            true,
        )
    })
    .unwrap();
    let back = store::load(doc.project()).unwrap().unwrap();
    assert_eq!(back.trays[&id].kind, TrayKind::Trench);
    // A refused edit writes nothing.
    assert!(store::edit(&mut doc, "Bad", |p| p.remove_tray(TrayId(99))).is_err());
    assert_eq!(store::load(doc.project()).unwrap().unwrap().trays.len(), 1);
    doc.undo().unwrap();
    assert!(store::load(doc.project()).unwrap().is_none());
}
