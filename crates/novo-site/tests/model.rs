use std::collections::{BTreeMap, BTreeSet};

use novo_core::{AnyId, Document, Result as CoreResult, Tx, Value};
use novo_site::model::regen::{
    self, Accept, Action, ConflictKind, Desired, Generator, Owner, Resolution,
};
use novo_site::model::safety::{self, *};
use novo_site::model::{store, *};

fn snap(module: &str, ports: &[(&str, PortKind)]) -> DescriptorSnapshot {
    DescriptorSnapshot {
        module_id: module.into(),
        kit_id: "test-kit".into(),
        kit_version: "0.1.0".into(),
        schema: 1,
        width_mm: 2000.0,
        depth_mm: 1000.0,
        height_mm: 1500.0,
        ports: ports
            .iter()
            .map(|(i, k)| PortSnapshot::new(i, *k))
            .collect(),
        stub: false,
    }
}

fn pump(site: &mut Site, name: &str, prefix: &str, x: f64) -> InstanceId {
    site.add_instance(NewInstance {
        name: name.into(),
        tag_prefix: prefix.into(),
        area: None,
        placement: Placement::at(x, 0.0),
        wizard: BTreeMap::new(),
        snapshot: snap(
            "pump",
            &[
                ("pwr", PortKind::PowerIn),
                ("run", PortKind::SignalIn),
                ("fault", PortKind::SignalOut),
                ("estop", PortKind::Safety),
                ("out", PortKind::ProcessOut),
                ("in", PortKind::ProcessIn),
            ],
        ),
    })
    .unwrap()
}

fn feeder(site: &mut Site) -> InstanceId {
    site.add_instance(NewInstance {
        name: "MCC".into(),
        tag_prefix: "Q1".into(),
        area: None,
        placement: Placement::at(0.0, 5000.0),
        wizard: BTreeMap::new(),
        snapshot: snap(
            "mcc",
            &[("f1", PortKind::PowerOut), ("f2", PortKind::PowerOut)],
        ),
    })
    .unwrap()
}

#[test]
fn supply_defaults_are_labelled_typical() {
    let s = Site::new("Plant");
    assert!(s.supply.voltage_v.basis.is_assumed());
    assert!(s.supply.short_circuit_ka.basis.is_assumed());
}

#[test]
fn areas_codes_unique_and_removal_guarded() {
    let mut s = Site::new("Plant");
    let hall = s
        .add_area(
            "Process hall",
            "HALL",
            AreaKind::ProcessHall,
            None,
            Some(Rect::new(0.0, 0.0, 20000.0, 10000.0)),
        )
        .unwrap();
    assert!(
        s.add_area("Other", "HALL", AreaKind::Yard, None, None)
            .is_err()
    );
    assert!(
        s.add_area("Bad", "no good", AreaKind::Yard, None, None)
            .is_err()
    );
    let sub = s
        .add_area("Bay", "BAY1", AreaKind::CraneBay, Some(hall), None)
        .unwrap();
    assert!(s.remove_area(hall).is_err(), "has a sub-area");
    s.remove_area(sub).unwrap();
    let p = pump(&mut s, "Pump 1", "P1", 0.0);
    s.set_instance_area(p, Some(hall)).unwrap();
    assert!(s.remove_area(hall).is_err(), "holds a machine");
}

#[test]
fn tag_prefix_unique_and_normalised() {
    let mut s = Site::new("Plant");
    pump(&mut s, "Pump 1", "P1", 0.0);
    assert_eq!(s.instances.values().next().unwrap().tag_prefix, "-P1");
    let dup = s.add_instance(NewInstance {
        name: "Pump 2".into(),
        tag_prefix: "-P1".into(),
        area: None,
        placement: Placement::at(5000.0, 0.0),
        wizard: BTreeMap::new(),
        snapshot: snap("pump", &[]),
    });
    assert!(dup.is_err());
}

#[test]
fn links_pair_kinds_and_refuse_second_source() {
    let mut s = Site::new("Plant");
    let m = feeder(&mut s);
    let p1 = pump(&mut s, "Pump 1", "P1", 0.0);
    let p2 = pump(&mut s, "Pump 2", "P2", 4000.0);
    s.add_link(PortRef::new(m, "f1"), PortRef::new(p1, "pwr"))
        .unwrap();
    s.add_link(PortRef::new(m, "f2"), PortRef::new(p2, "pwr"))
        .unwrap();
    // A second feeder on the same input is refused.
    assert!(matches!(
        s.add_link(PortRef::new(m, "f2"), PortRef::new(p1, "pwr")),
        Err(SiteError::InUse(_))
    ));
    // Power out into a signal input does not pair.
    assert!(
        s.add_link(PortRef::new(m, "f2"), PortRef::new(p1, "run"))
            .is_err()
    );
    // Signal out to signal in works; the reverse direction does not.
    s.add_link(PortRef::new(p1, "fault"), PortRef::new(p2, "run"))
        .unwrap();
    assert!(
        s.add_link(PortRef::new(p2, "run"), PortRef::new(p1, "fault"))
            .is_err()
    );
    // Same machine, missing port.
    assert!(
        s.add_link(PortRef::new(p1, "out"), PortRef::new(p1, "in"))
            .is_err()
    );
    assert!(
        s.add_link(PortRef::new(p1, "nope"), PortRef::new(p2, "run"))
            .is_err()
    );
    // Process out to process in, and a safety pair.
    s.add_link(PortRef::new(p1, "out"), PortRef::new(p2, "in"))
        .unwrap();
    s.add_link(PortRef::new(p1, "estop"), PortRef::new(p2, "estop"))
        .unwrap();
    assert!(
        s.add_link(PortRef::new(p2, "estop"), PortRef::new(p1, "estop"))
            .is_err(),
        "duplicate"
    );
}

#[test]
fn removing_an_instance_cascades_links_but_not_through_safety() {
    let mut s = Site::new("Plant");
    let m = feeder(&mut s);
    let p1 = pump(&mut s, "Pump 1", "P1", 0.0);
    s.add_link(PortRef::new(m, "f1"), PortRef::new(p1, "pwr"))
        .unwrap();
    let f = s
        .safety
        .add_function("E-stop hall", FunctionKind::EmergencyStop);
    s.safety
        .functions
        .get_mut(&f)
        .unwrap()
        .actuations
        .push(Actuation::new(p1, SafeAction::PowerOff, StopCategory::Cat0));
    assert!(matches!(s.remove_instance(p1), Err(SiteError::InUse(_))));
    s.safety.functions.get_mut(&f).unwrap().actuations.clear();
    s.remove_instance(p1).unwrap();
    assert!(s.links.is_empty());
}

#[test]
fn footprint_rotates_and_overlap_is_found() {
    let mut s = Site::new("Plant");
    let a = pump(&mut s, "A", "A", 0.0); // 2000 x 1000 at x=0
    let b = pump(&mut s, "B", "B", 1500.0);
    let issues = validate(&s);
    assert!(
        issues.iter().any(|f| f.code == "SITE-05"),
        "1500 < 2000 overlaps"
    );
    let mut p = s.instance(b).unwrap().placement;
    p.x_mm = 2000.0; // touching edges do not overlap
    s.move_instance(b, p).unwrap();
    assert!(!validate(&s).iter().any(|f| f.code == "SITE-05"));
    let mut pa = s.instance(a).unwrap().placement;
    pa.rotation_deg = 90; // now 1000 wide, 2000 deep
    s.move_instance(a, pa).unwrap();
    let fp = s.instance(a).unwrap().footprint();
    assert_eq!((fp.w, fp.h), (1000.0, 2000.0));
    assert!(
        s.move_instance(
            a,
            Placement {
                x_mm: 0.0,
                y_mm: 0.0,
                rotation_deg: 45
            }
        )
        .is_err()
    );
}

#[test]
fn migration_lists_added_removed_and_blocks_breaking_replace() {
    let mut s = Site::new("Plant");
    let m = feeder(&mut s);
    let p1 = pump(&mut s, "Pump 1", "P1", 0.0);
    s.add_link(PortRef::new(m, "f1"), PortRef::new(p1, "pwr"))
        .unwrap();
    let mut newer = s.instance(p1).unwrap().snapshot.clone();
    newer
        .ports
        .push(PortSnapshot::new("temp", PortKind::SignalOut));
    let mig = s.migration_proposal(p1, &newer).unwrap();
    assert_eq!(mig.added, vec!["temp"]);
    assert!(mig.is_clean());
    s.replace_snapshot(p1, newer.clone()).unwrap();
    newer.ports.retain(|p| p.id != "pwr");
    let mig = s.migration_proposal(p1, &newer).unwrap();
    assert_eq!(mig.removed, vec!["pwr"]);
    assert_eq!(mig.broken_links.len(), 1);
    assert!(s.replace_snapshot(p1, newer).is_err());
}

#[test]
fn store_round_trip_and_undo() {
    let mut doc = Document::default();
    store::edit(&mut doc, "Add area", |s| {
        s.add_area("Hall", "HALL", AreaKind::ProcessHall, None, None)
            .map(|_| ())
    })
    .unwrap();
    store::edit(&mut doc, "Add area", |s| {
        s.add_area("Yard", "YARD", AreaKind::Yard, None, None)
            .map(|_| ())
    })
    .unwrap();
    assert_eq!(store::load(doc.project()).unwrap().unwrap().areas.len(), 2);
    // A refused edit writes nothing.
    assert!(
        store::edit(&mut doc, "Dup", |s| s
            .add_area("X", "HALL", AreaKind::Yard, None, None)
            .map(|_| ()))
        .is_err()
    );
    assert_eq!(store::load(doc.project()).unwrap().unwrap().areas.len(), 2);
    doc.undo().unwrap();
    assert_eq!(store::load(doc.project()).unwrap().unwrap().areas.len(), 1);
    // Survives the JSON of the project.
    let json = doc.project().to_json();
    let back = novo_core::Project::from_json(&json).unwrap();
    assert_eq!(store::load(&back).unwrap().unwrap().areas.len(), 1);
}

#[test]
fn newer_format_is_refused_not_overwritten() {
    let mut doc = Document::default();
    doc.transact("x", |tx| {
        tx.set_addon_block(
            store::ADDON,
            store::BLOCK,
            novo_core::AddonBlock {
                format: 99,
                text: "{}".into(),
            },
        )
    })
    .unwrap();
    assert!(store::load(doc.project()).is_err());
    assert!(store::edit(&mut doc, "edit", |_| Ok(())).is_err());
}

/// A generator that makes one page per desired object and renames it on update.
struct PageGen {
    titles: BTreeMap<String, String>,
}
impl Generator for PageGen {
    fn create(&mut self, tx: &mut Tx<'_>, d: &Desired) -> CoreResult<AnyId> {
        let p = tx.add_page(&d.key)?;
        tx.set_property(p, "title", Some(Value::Text(self.titles[&d.key].clone())))?;
        Ok(p.into())
    }
    fn update(&mut self, tx: &mut Tx<'_>, id: AnyId, d: &Desired) -> CoreResult<()> {
        tx.set_property(id, "title", Some(Value::Text(self.titles[&d.key].clone())))
    }
}

fn want(owner: Owner, key: &str, content: &str) -> Desired {
    Desired::new(owner, key, "pages", content)
}

fn regen_setup() -> (Document, InstanceId) {
    let mut doc = Document::default();
    let id = store::edit(&mut doc, "Machine", |s| Ok(pump(s, "Pump 1", "P1", 0.0))).unwrap();
    (doc, id)
}

fn run(
    doc: &mut Document,
    owner: Owner,
    desired: &[Desired],
    titles: &[(&str, &str)],
    accept: impl Fn(&regen::Plan) -> Accept,
) -> (regen::Plan, regen::ApplyReport) {
    let scope: BTreeSet<Owner> = [owner].into();
    let plan = store::plan(doc.project(), desired, &scope).unwrap();
    let mut g = PageGen {
        titles: titles
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect(),
    };
    let acc = accept(&plan);
    let report = store::apply(doc, "Generate", &plan, desired, &acc, &mut g).unwrap();
    (plan, report)
}

#[test]
fn regeneration_create_keep_update_and_undo() {
    let (mut doc, inst) = regen_setup();
    let o = Owner::Instance(inst);
    let d1 = [want(o, "overview", "v1")];
    let (plan, rep) = run(
        &mut doc,
        o,
        &d1,
        &[("overview", "Overview v1")],
        Accept::all,
    );
    assert_eq!(plan.entries[0].action, Action::Create);
    assert_eq!(rep.created, 1);
    assert_eq!(doc.project().pages().count(), 1);

    // Same input again: nothing to do.
    let (plan, rep) = run(
        &mut doc,
        o,
        &d1,
        &[("overview", "Overview v1")],
        Accept::all,
    );
    assert!(plan.is_noop());
    assert_eq!(rep, Default::default());

    // Generator input changed, object untouched: update.
    let d2 = [want(o, "overview", "v2")];
    let (plan, rep) = run(
        &mut doc,
        o,
        &d2,
        &[("overview", "Overview v2")],
        Accept::all,
    );
    assert_eq!(plan.entries[0].action, Action::Update);
    assert_eq!(rep.updated, 1);

    // One undo step reverts the page and its mark together.
    doc.undo().unwrap();
    let site = store::load(doc.project()).unwrap().unwrap();
    let page = site.ownership.get(&(o, "overview".into())).unwrap().id;
    let (plan, _) = run(&mut doc, o, &d1, &[("overview", "Overview v1")], |_| {
        Accept::default()
    });
    assert!(plan.is_noop(), "after undo, v1 is current again: {plan:?}");
    assert!(doc.project().contains(page));
}

#[test]
fn hand_edit_is_kept_and_conflicts_wait_for_a_choice() {
    let (mut doc, inst) = regen_setup();
    let o = Owner::Instance(inst);
    run(
        &mut doc,
        o,
        &[want(o, "overview", "v1")],
        &[("overview", "Generated v1")],
        Accept::all,
    );
    let site = store::load(doc.project()).unwrap().unwrap();
    let id = site.ownership.get(&(o, "overview".into())).unwrap().id;
    doc.transact("hand edit", |tx| {
        tx.set_property(id, "title", Some(Value::Text("My title".into())))
    })
    .unwrap();

    // Generator unchanged: the hand edit is kept and reported.
    let (plan, rep) = run(
        &mut doc,
        o,
        &[want(o, "overview", "v1")],
        &[("overview", "Generated v1")],
        Accept::all,
    );
    assert_eq!(plan.entries[0].action, Action::Keep { hand_edited: true });
    assert_eq!(rep.hand_edited_kept.len(), 1);

    // Generator changed too: conflict, nothing overwritten without an answer.
    let d2 = [want(o, "overview", "v2")];
    let (plan, rep) = run(
        &mut doc,
        o,
        &d2,
        &[("overview", "Generated v2")],
        Accept::all,
    );
    assert_eq!(
        plan.entries[0].action,
        Action::Conflict(ConflictKind::EditedByHand)
    );
    assert_eq!(rep.unresolved.len(), 1);
    assert_eq!(title(&doc, id), "My title");

    // Keep mine: not raised again until the generator changes once more.
    let key = (o, "overview".to_string());
    run(&mut doc, o, &d2, &[("overview", "Generated v2")], |p| {
        let mut a = Accept::all(p);
        a.resolutions.insert(key.clone(), Resolution::KeepMine);
        a
    });
    assert_eq!(title(&doc, id), "My title");
    let (plan, _) = run(
        &mut doc,
        o,
        &d2,
        &[("overview", "Generated v2")],
        Accept::all,
    );
    assert!(plan.is_noop());

    // Take generated: the generator wins.
    let d3 = [want(o, "overview", "v3")];
    doc.transact("hand edit again", |tx| {
        tx.set_property(id, "title", Some(Value::Text("Mine again".into())))
    })
    .unwrap();
    run(&mut doc, o, &d3, &[("overview", "Generated v3")], |p| {
        let mut a = Accept::all(p);
        a.resolutions.insert(key.clone(), Resolution::TakeGenerated);
        a
    });
    assert_eq!(title(&doc, id), "Generated v3");
}

fn title(doc: &Document, id: AnyId) -> String {
    match doc.project().record(id).unwrap().properties().get("title") {
        Some(Value::Text(t)) => t.clone(),
        other => panic!("no title: {other:?}"),
    }
}

#[test]
fn deleted_and_no_longer_wanted_objects() {
    let (mut doc, inst) = regen_setup();
    let o = Owner::Instance(inst);
    let both = [want(o, "a", "1"), want(o, "b", "1")];
    let titles = [("a", "A"), ("b", "B")];
    run(&mut doc, o, &both, &titles, Accept::all);
    let site = store::load(doc.project()).unwrap().unwrap();
    let a = site.ownership.get(&(o, "a".into())).unwrap().id;
    let b = site.ownership.get(&(o, "b".into())).unwrap().id;

    // The user deletes page a; the generator still wants it: conflict, not recreated.
    doc.transact("delete", |tx| tx.remove(a)).unwrap();
    let (plan, _) = run(&mut doc, o, &both, &titles, Accept::all);
    let e = plan.entries.iter().find(|e| e.key.1 == "a").unwrap();
    assert_eq!(e.action, Action::Conflict(ConflictKind::DeletedByHand));
    assert!(!doc.project().contains(a));

    // Generator drops b and it is untouched: removed. a is released on KeepMine.
    let only_a = [want(o, "a", "1")];
    let key_a = (o, "a".to_string());
    let (plan, rep) = run(&mut doc, o, &only_a, &titles, |p| {
        let mut x = Accept::all(p);
        x.resolutions.insert(key_a.clone(), Resolution::KeepMine);
        x
    });
    assert!(
        plan.entries
            .iter()
            .any(|e| e.key.1 == "b" && e.action == Action::Remove)
    );
    assert_eq!(rep.removed, 1);
    assert!(!doc.project().contains(b));
    let site = store::load(doc.project()).unwrap().unwrap();
    assert!(site.ownership.get(&key_a).is_none(), "released");
}

#[test]
fn edited_object_the_generator_dropped_is_a_conflict_and_ungrouped_is_skipped() {
    let (mut doc, inst) = regen_setup();
    let o = Owner::Instance(inst);
    run(
        &mut doc,
        o,
        &[want(o, "a", "1")],
        &[("a", "A")],
        Accept::all,
    );
    let id = store::load(doc.project())
        .unwrap()
        .unwrap()
        .ownership
        .get(&(o, "a".into()))
        .unwrap()
        .id;
    doc.transact("edit", |tx| {
        tx.set_property(id, "title", Some(Value::Text("Mine".into())))
    })
    .unwrap();
    let (plan, rep) = run(&mut doc, o, &[], &[], Accept::all);
    assert_eq!(
        plan.entries[0].action,
        Action::Conflict(ConflictKind::EditedNoLongerGenerated)
    );
    assert!(doc.project().contains(id));
    assert_eq!(rep.unresolved.len(), 1);

    // A group that is not accepted is skipped.
    let (_, rep) = run(&mut doc, o, &[want(o, "new", "1")], &[("new", "N")], |_| {
        Accept::default()
    });
    assert_eq!(rep.created, 0);
    assert_eq!(
        rep.skipped_groups, 2,
        "the new page and the still-open conflict"
    );
}

#[test]
fn owners_outside_the_scope_are_left_alone() {
    let (mut doc, inst) = regen_setup();
    let o = Owner::Instance(inst);
    run(
        &mut doc,
        o,
        &[want(o, "a", "1")],
        &[("a", "A")],
        Accept::all,
    );
    // Regenerating the site-level owner with nothing wanted must not touch instance marks.
    let (plan, _) = run(&mut doc, Owner::Site, &[], &[], Accept::all);
    assert!(plan.entries.is_empty());
}

// ---------- safety ----------

fn safety_site() -> (Site, InstanceId, InstanceId, FunctionId) {
    let mut s = Site::new("Plant");
    let a = pump(&mut s, "Pump 1", "P1", 0.0);
    let b = pump(&mut s, "Pump 2", "P2", 4000.0);
    let f = s
        .safety
        .add_function("E-stop hall", FunctionKind::EmergencyStop);
    let func = s.safety.functions.get_mut(&f).unwrap();
    func.sensors.push(PortRef::new(a, "estop"));
    func.reset_point = Some(PortRef::new(a, "estop"));
    func.safe_state = "Pumps de-energised".into();
    func.required_pl = Some(PerformanceLevel::D);
    func.feedback_monitored = true;
    func.actuations
        .push(Actuation::new(a, SafeAction::PowerOff, StopCategory::Cat0));
    func.actuations
        .push(Actuation::new(b, SafeAction::Ss1, StopCategory::Cat1));
    (s, a, b, f)
}

fn codes(s: &Site) -> Vec<&'static str> {
    safety::check(s).into_iter().map(|f| f.code).collect()
}

#[test]
fn a_complete_estop_has_no_errors() {
    let (s, ..) = safety_site();
    let bad: Vec<_> = safety::check(&s)
        .into_iter()
        .filter(|f| f.severity == Severity::Error)
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn uncovered_machine_and_wrong_categories_are_errors() {
    let (mut s, a, _, f) = safety_site();
    let c = pump(&mut s, "Pump 3", "P3", 8000.0);
    assert!(
        codes(&s).contains(&"SAF-03"),
        "pump 3 has no emergency stop"
    );
    s.instance_mut(c).unwrap().needs_estop = false;
    assert!(!codes(&s).contains(&"SAF-03"));
    // Category 2 on an emergency stop.
    s.safety.functions.get_mut(&f).unwrap().actuations[0] =
        Actuation::new(a, SafeAction::Ss2, StopCategory::Cat2);
    assert!(codes(&s).contains(&"SAF-04"));
    // Action and category disagree.
    s.safety.functions.get_mut(&f).unwrap().actuations[0] =
        Actuation::new(a, SafeAction::Sto, StopCategory::Cat1);
    assert!(codes(&s).contains(&"SAF-09"));
}

#[test]
fn automatic_reset_on_estop_is_an_error() {
    let (mut s, _, _, f) = safety_site();
    s.safety.functions.get_mut(&f).unwrap().reset = ResetKind::Automatic;
    assert!(codes(&s).contains(&"SAF-05"));
}

#[test]
fn guard_locking_waits_for_the_stop_time() {
    // Known case: a drive that needs 4.0 s to stop behind a guard that unlocks after 3.0 s.
    let (mut s, a, _, _) = safety_site();
    let g = s
        .safety
        .add_function("Guard door", FunctionKind::GuardLocking);
    let func = s.safety.functions.get_mut(&g).unwrap();
    func.sensors.push(PortRef::new(a, "estop"));
    func.reset_point = Some(PortRef::new(a, "estop"));
    func.safe_state = "Door locked until stopped".into();
    let mut act = Actuation::new(a, SafeAction::Ss1, StopCategory::Cat1);
    act.stop_time_s = Some(Quantity::estimate(4.0));
    func.actuations.push(act);
    func.unlock_delay_s = Some(Quantity::entered(3.0));
    assert!(codes(&s).contains(&"SAF-10"));
    s.safety.functions.get_mut(&g).unwrap().unlock_delay_s = Some(Quantity::entered(5.0));
    assert!(!codes(&s).contains(&"SAF-10"));
    s.safety.functions.get_mut(&g).unwrap().unlock_delay_s = None;
    assert!(codes(&s).contains(&"SAF-10"));
}

#[test]
fn muting_only_on_curtains_with_two_sensors() {
    let (mut s, a, _, _) = safety_site();
    let l = s
        .safety
        .add_function("Pallet curtain", FunctionKind::LightCurtain);
    let func = s.safety.functions.get_mut(&l).unwrap();
    func.sensors.push(PortRef::new(a, "estop"));
    func.reset_point = Some(PortRef::new(a, "estop"));
    func.safe_state = "Conveyor stopped".into();
    func.actuations
        .push(Actuation::new(a, SafeAction::PowerOff, StopCategory::Cat0));
    func.muting = Some(Muting {
        sensors: 1,
        max_time_s: None,
        override_allowed: false,
    });
    let c = codes(&s);
    assert!(c.iter().filter(|c| **c == "SAF-06").count() == 2, "{c:?}");
    s.safety.functions.get_mut(&l).unwrap().kind = FunctionKind::EmergencyStop;
    assert!(codes(&s).contains(&"SAF-06"), "muting on a non-curtain");
}

#[test]
fn response_limit_and_controller_capacity() {
    let (mut s, a, _, f) = safety_site();
    let ctl = s.safety.add_controller("Safety PLC", None, 2, 1);
    let func = s.safety.functions.get_mut(&f).unwrap();
    func.logic = Logic::Controller(ctl);
    func.response_limit_ms = Some(Quantity::entered(100.0));
    func.actuations[0].response_ms = Some(Quantity::estimate(150.0));
    let c = codes(&s);
    assert!(c.contains(&"SAF-11"));
    // 1 sensor x 2 channels = 2 inputs fits; 2 actuations x 2 channels = 4 outputs does not.
    assert!(c.contains(&"SAF-14"));
    s.safety.controllers.get_mut(&ctl).unwrap().max_outputs = 4;
    assert!(!codes(&s).contains(&"SAF-14"));
    let _ = a;
}

#[test]
fn stop_matrix_strictest_unreachable_and_csv() {
    let (mut s, a, b, f) = safety_site();
    let c = pump(&mut s, "Pump 3", "P3", 8000.0);
    let g = s.safety.add_function("Guard", FunctionKind::GuardInterlock);
    s.safety
        .functions
        .get_mut(&g)
        .unwrap()
        .actuations
        .push(Actuation::new(b, SafeAction::PowerOff, StopCategory::Cat0));
    let m = safety::stop_matrix(&s);
    assert_eq!(m.cell(f, b).unwrap().stop, StopCategory::Cat1);
    assert_eq!(
        m.strictest(b),
        Some(StopCategory::Cat0),
        "category 0 beats 1"
    );
    assert_eq!(m.strictest(a), Some(StopCategory::Cat0));
    assert_eq!(m.unreachable(), vec![c]);
    let csv = m.to_csv(&s);
    let mut lines = csv.lines();
    assert_eq!(
        lines.next().unwrap(),
        "Safety function,Pump 1,Pump 2,Pump 3"
    );
    assert_eq!(lines.next().unwrap(), "E-stop hall,0,1,");
    assert_eq!(lines.next().unwrap(), "Guard,,0,");
}

#[test]
fn every_safety_rule_names_its_basis_and_unheld_norms_are_marked() {
    assert!(safety::basis("SAF-10").contains("not held"));
    assert!(safety::basis("SAF-06").contains("norm not held"));
    assert!(safety::basis("SAF-07").contains("norm not held"));
    assert!(safety::basis("SAF-04").contains("IEC 60204-1"));
    let (mut s, a, _, _) = safety_site();
    s.safety.functions.values_mut().next().unwrap().actuations[0] =
        Actuation::new(a, SafeAction::Ss2, StopCategory::Cat2);
    assert!(safety::check(&s).iter().all(|f| !f.basis.is_empty()));
}
