//! Golden cases for the rule engine, built by hand: every expected number is
//! worked out in the comment beside it.

use novo_emc::*;

fn run(id: u64, class: EmcClass, path: &[(f64, f64)], ducts: &[u64]) -> Run {
    Run {
        id,
        name: format!("W{id}"),
        class,
        origin: Origin::Derived,
        class_reason: String::new(),
        cable: None,
        shield: None,
        twisted: false,
        net: Some(id as u32),
        from: Some(1),
        to: Some(2),
        plate: Some(1),
        path: path.to_vec(),
        ducts: ducts.to_vec(),
        diameter_mm: 3.0,
        drive: None,
        leaves_cabinet: false,
    }
}

/// A motor run in a properly shielded cable, so only the segregation rules apply to it.
fn motor(id: u64, path: &[(f64, f64)], ducts: &[u64]) -> Run {
    let mut r = run(id, EmcClass::Motor, path, ducts);
    r.cable = Some(100 + id);
    r.shield = Some(full());
    r.drive = Some(5);
    r
}

fn duct(id: u64, a: (f64, f64), b: (f64, f64), width: f64) -> Duct {
    Duct {
        id,
        a,
        b,
        width_mm: width,
        divider: false,
    }
}

fn input(runs: Vec<Run>, ducts: Vec<Duct>) -> Input {
    Input {
        loops: Vec::new(),
        runs,
        ducts,
        devices: Vec::new(),
        plates: vec![Plate {
            id: 1,
            tag: "+CAB".into(),
            finish: None,
            door_bonded: None,
            shell: None,
        }],
        cables: Vec::new(),
        params: Params::default(),
    }
}

fn full() -> Shield {
    Shield {
        a: Termination::Full360,
        b: Termination::Full360,
    }
}

#[test]
fn motor_and_analog_in_one_duct_are_a_rule_finding_with_a_worked_score() {
    // One duct 0..600 mm. Motor-analog need 300 mm; both in the same duct, so
    // distance 0: s = 1; length 600 mm so lf = 0.6; w = sqrt(1.0 * 1.0) = 1.
    // victim = 100 * 1 * (0.25 + 0.75) * (0.3 + 0.7 * 0.6) = 72, aggressor 36.
    let d = duct(7, (0.0, 50.0), (600.0, 50.0), 60.0);
    let m = motor(1, &[(0.0, 50.0), (600.0, 50.0)], &[7]);
    let a = run(2, EmcClass::Analog, &[(0.0, 50.0), (600.0, 50.0)], &[7]);
    let report = analyse(&input(vec![m, a], vec![d]));
    let f: Vec<_> = report.of_rule("EMC-01").collect();
    assert_eq!(f.len(), 1, "{:#?}", report.findings);
    assert_eq!(f[0].level, Level::Fact);
    assert_eq!(
        f[0].points,
        vec![(Subject::Run(2), 72), (Subject::Run(1), 36)]
    );
    assert_eq!(report.score_of(Subject::Run(2)).unwrap().points, 72);
    assert_eq!(report.score_of(Subject::Run(2)).unwrap().band, Band::High);
    assert_eq!(report.score_of(Subject::Run(1)).unwrap().band, Band::Medium);
    // The induced voltage is shown as an estimate with its assumption.
    let v = f[0]
        .metrics
        .iter()
        .find(|m| m.label.starts_with("Induced"))
        .unwrap();
    assert!(v.value.contains("10 A/µs"), "{}", v.value);
    // The reasons of a score add up to the score.
    let s = report.score_of(Subject::Run(2)).unwrap();
    assert_eq!(s.reasons.iter().map(|r| r.points).sum::<u32>(), s.points);
}

#[test]
fn two_ducts_apart_use_the_edge_distance() {
    // Ducts 60 mm wide, centre lines 100 mm apart: edge distance 40 mm.
    // Power-control need 100 mm, so 500 mm of parallel run is short by 60 %.
    let d1 = duct(1, (0.0, 0.0), (500.0, 0.0), 60.0);
    let d2 = duct(2, (0.0, 100.0), (500.0, 100.0), 60.0);
    let p = run(1, EmcClass::Power, &[(0.0, 0.0), (500.0, 0.0)], &[1]);
    let c = run(2, EmcClass::Control, &[(0.0, 100.0), (500.0, 100.0)], &[2]);
    let report = analyse(&input(vec![p, c], vec![d1, d2]));
    let f: Vec<_> = report.of_rule("EMC-02").collect();
    assert_eq!(f.len(), 1, "{:#?}", report.findings);
    assert_eq!(f[0].level, Level::Index);
    let length = f[0]
        .metrics
        .iter()
        .find(|m| m.label == "Parallel length")
        .unwrap();
    assert_eq!(length.value, "500 mm");
    let dist = f[0]
        .metrics
        .iter()
        .find(|m| m.label == "Closest distance")
        .unwrap();
    assert_eq!(dist.value, "40 mm");
    // w = sqrt(0.7 * 0.4) = 0.529; s = (100 - 40) / 100 = 0.6; lf = 0.5:
    // 100 * 0.529 * (0.25 + 0.45) * (0.3 + 0.35) = 24.1 -> 24, info (< 25).
    assert_eq!(f[0].points[0], (Subject::Run(2), 24));
    assert_eq!(f[0].severity, Severity::Info);
}

#[test]
fn far_enough_short_or_crossing_runs_are_quiet() {
    let d1 = duct(1, (0.0, 0.0), (500.0, 0.0), 60.0);
    let d2 = duct(2, (0.0, 300.0), (500.0, 300.0), 60.0);
    // 240 mm edge distance, power-control needs 100.
    let far = analyse(&input(
        vec![
            run(1, EmcClass::Power, &[(0.0, 0.0), (500.0, 0.0)], &[1]),
            run(2, EmcClass::Control, &[(0.0, 300.0), (500.0, 300.0)], &[2]),
        ],
        vec![d1.clone(), d2],
    ));
    assert!(far.findings.is_empty(), "{:#?}", far.findings);
    // Only 200 mm side by side: under the 300 mm reporting limit.
    let short = analyse(&input(
        vec![
            motor(1, &[(0.0, 0.0), (200.0, 0.0)], &[]),
            run(2, EmcClass::Analog, &[(0.0, 20.0), (200.0, 20.0)], &[]),
        ],
        vec![],
    ));
    assert!(short.findings.is_empty(), "{:#?}", short.findings);
    // A crossing at 90 degrees has no parallel stretch.
    let cross = analyse(&input(
        vec![
            motor(1, &[(0.0, 100.0), (600.0, 100.0)], &[]),
            run(2, EmcClass::Analog, &[(300.0, 0.0), (300.0, 600.0)], &[]),
        ],
        vec![],
    ));
    assert!(cross.findings.is_empty(), "{:#?}", cross.findings);
    let _ = d1;
}

#[test]
fn a_full_shield_and_a_twisted_pair_buy_distance_back() {
    // Motor-analog need 300. Free wires 3 mm thick lying 100 mm apart centre to
    // centre: 97 mm edge to edge, so an unshielded pair is flagged.
    let mut m = motor(1, &[(0.0, 0.0), (600.0, 0.0)], &[]);
    m.shield = None;
    let mut a = run(2, EmcClass::Analog, &[(0.0, 100.0), (600.0, 100.0)], &[]);
    let n = |m: &Run, a: &Run| {
        analyse(&input(vec![m.clone(), a.clone()], vec![]))
            .of_rule("EMC-02")
            .count()
    };
    assert_eq!(n(&m, &a), 1);
    // Victim shielded all round at both ends: 300 x 0.25 = 75 mm needed.
    a.shield = Some(full());
    assert_eq!(n(&m, &a), 0);
    // A shield with unknown ends earns nothing.
    a.shield = Some(Shield {
        a: Termination::Unknown,
        b: Termination::Unknown,
    });
    assert_eq!(n(&m, &a), 1);
    // Twisting alone: 300 x 0.8 = 240 still flagged at 97 mm.
    a.shield = None;
    a.twisted = true;
    assert_eq!(n(&m, &a), 1);
    // Both: 300 x 0.25 x 0.8 = 60 mm, met.
    a.shield = Some(full());
    assert_eq!(n(&m, &a), 0);
}

#[test]
fn a_metal_divider_counts_as_a_gap() {
    let mut d = duct(7, (0.0, 0.0), (600.0, 0.0), 60.0);
    let m = motor(1, &[(0.0, 0.0), (600.0, 0.0)], &[7]);
    let a = run(2, EmcClass::Analog, &[(0.0, 0.0), (600.0, 0.0)], &[7]);
    assert_eq!(
        analyse(&input(vec![m.clone(), a.clone()], vec![d.clone()]))
            .of_rule("EMC-01")
            .count(),
        1
    );
    d.divider = true;
    // With the divider the pair is judged as 50 mm apart: an EMC-02 index, not a shared duct.
    let r = analyse(&input(vec![m, a], vec![d]));
    assert_eq!(r.of_rule("EMC-01").count(), 0);
    assert_eq!(r.of_rule("EMC-02").count(), 1, "{:#?}", r.findings);
}

#[test]
fn classes_in_one_cable_are_flagged_and_safety_with_power_is_an_error() {
    let mut p = run(1, EmcClass::Power, &[], &[]);
    let mut s = run(2, EmcClass::Safety, &[], &[]);
    p.cable = Some(9);
    s.cable = Some(9);
    let r = analyse(&input(vec![p.clone(), s], vec![]));
    let f: Vec<_> = r.of_rule("EMC-01").collect();
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].severity, Severity::Error);
    assert!(f[0].subjects.contains(&Subject::Cable(9)));
    let mut c = run(3, EmcClass::Control, &[], &[]);
    c.cable = Some(9);
    let r = analyse(&input(vec![p, c], vec![]));
    assert_eq!(
        r.of_rule("EMC-01").next().unwrap().severity,
        Severity::Warning
    );
}

#[test]
fn motor_cable_rules() {
    let mut m = run(1, EmcClass::Motor, &[], &[]);
    m.drive = Some(5);
    // A bare wire, then a cable without a shield, then each shield state.
    let r = analyse(&input(vec![m.clone()], vec![]));
    assert_eq!(r.of_rule("EMC-04").next().unwrap().fixes, vec![]);
    m.cable = Some(3);
    let r = analyse(&input(vec![m.clone()], vec![]));
    assert_eq!(
        r.of_rule("EMC-04").next().unwrap().fixes,
        vec![Fix::AddShield { cable: 3 }]
    );
    m.shield = Some(full());
    assert_eq!(
        analyse(&input(vec![m.clone()], vec![]))
            .of_rule("EMC-04")
            .count(),
        0
    );
    m.shield = Some(Shield {
        a: Termination::Full360,
        b: Termination::Open,
    });
    let f = analyse(&input(vec![m.clone()], vec![]));
    let f = f.of_rule("EMC-04").next().unwrap().clone();
    assert!(f.message.contains("not connected"), "{}", f.message);
    assert_eq!(f.fixes, vec![Fix::Terminate360 { cable: 3 }]);
    m.shield = Some(Shield {
        a: Termination::Unknown,
        b: Termination::Full360,
    });
    assert_eq!(
        analyse(&input(vec![m], vec![]))
            .of_rule("EMC-04")
            .next()
            .unwrap()
            .severity,
        Severity::Info
    );
}

#[test]
fn pigtail_impedance_is_computed_from_the_wire() {
    // 2 mm wire, 80 mm: 2e-7 H/m * 0.08 m * (ln(2 * 80 / 1) - 1) = 65.20 nH
    // (ln 160 = 5.07517); 2 pi * 10 MHz * 65.20 nH = 4.097 ohm.
    let z = geometry::pigtail_ohm(80.0, 10.0e6);
    assert!((z - 4.0966).abs() < 1e-3, "{z}");
    let mut m = run(1, EmcClass::Analog, &[], &[]);
    m.cable = Some(3);
    m.shield = Some(Shield {
        a: Termination::Pigtail(80.0),
        b: Termination::Full360,
    });
    let r = analyse(&input(vec![m.clone()], vec![]));
    let f = r.of_rule("EMC-05").next().unwrap();
    assert_eq!(f.level, Level::Estimate);
    assert!(
        f.metrics.iter().any(|m| m.value.starts_with("4.1 ohm")),
        "{:?}",
        f.metrics
    );
    m.shield = Some(Shield {
        a: Termination::Pigtail(40.0),
        b: Termination::Full360,
    });
    assert_eq!(
        analyse(&input(vec![m], vec![])).of_rule("EMC-05").count(),
        0
    );
}

#[test]
fn mutual_inductance_matches_the_image_method_closed_form() {
    // mu0/(4 pi) ln(1 + 4 h^2 / d^2) with h = 15 mm, d = 3 mm: 1e-7 * ln(101).
    let m = geometry::mutual_per_m(15.0, 3.0, 3.0);
    assert!((m - 1.0e-7 * 101f64.ln()).abs() < 1e-12, "{m}");
    // Falls with distance.
    assert!(geometry::mutual_per_m(15.0, 30.0, 3.0) < m);
    assert!(geometry::mutual_per_m(15.0, 100.0, 3.0) < geometry::mutual_per_m(15.0, 30.0, 3.0));
}

#[test]
fn loop_area_is_the_enclosed_polygon() {
    let go = [(0.0, 0.0), (200.0, 0.0)];
    let back = [(0.0, 100.0), (200.0, 100.0)];
    // 200 x 100 mm = 20000 mm2 = 200 cm2, whichever way the return is drawn.
    assert!((geometry::loop_area_cm2(&go, &back) - 200.0).abs() < 1e-9);
    let back_rev = [(200.0, 100.0), (0.0, 100.0)];
    assert!((geometry::loop_area_cm2(&go, &back_rev) - 200.0).abs() < 1e-9);
    let mut a = run(1, EmcClass::Analog, &go, &[]);
    let mut b = run(2, EmcClass::Analog, &back, &[]);
    a.from = Some(1);
    a.to = Some(2);
    b.from = Some(2);
    b.to = Some(1);
    let r = analyse(&input(vec![a.clone(), b.clone()], vec![]));
    let f = r.of_rule("EMC-09").next().unwrap();
    assert_eq!(f.level, Level::Index);
    assert_eq!(f.metrics[0].value, "200 cm2");
    // The same pair in one cable is a twisted bundle: not judged.
    a.cable = Some(4);
    b.cable = Some(4);
    assert_eq!(
        analyse(&input(vec![a, b], vec![]))
            .of_rule("EMC-09")
            .count(),
        0
    );
}

fn dev(id: u64, tag: &str, role: Role, rect: (f64, f64, f64, f64)) -> Device {
    Device {
        id,
        tag: tag.into(),
        role,
        plate: Some(1),
        rect: Some(rect),
        filter: FilterState::Unknown,
        filter_for: None,
        wired: true,
        bonded: None,
        height_mm: None,
        on_door: false,
    }
}

#[test]
fn drive_filter_rules() {
    let mut i = input(vec![], vec![]);
    i.devices = vec![dev(1, "-T1", Role::Drive, (0.0, 0.0, 100.0, 200.0))];
    let r = analyse(&i);
    let f = r.of_rule("EMC-07").next().unwrap();
    assert_eq!(f.fixes, vec![Fix::AddFilter { drive: 1 }]);
    assert_eq!(r.score_of(Subject::Device(1)).unwrap().points, 30);
    // A filter 150 mm away is fine, 400 mm away is flagged.
    i.devices
        .push(dev(2, "-Z1", Role::Filter, (250.0, 0.0, 80.0, 100.0)));
    assert_eq!(analyse(&i).of_rule("EMC-07").count(), 0);
    i.devices[1].rect = Some((500.0, 0.0, 80.0, 100.0));
    let r = analyse(&i);
    let f = r.of_rule("EMC-07").next().unwrap();
    assert!(f.message.contains("400 mm"), "{}", f.message);
    // A filter that is only in the device list (not wired) is not a filter.
    i.devices[1].rect = Some((250.0, 0.0, 80.0, 100.0));
    i.devices[1].wired = false;
    let r = analyse(&i);
    let f = r.of_rule("EMC-07").next().unwrap();
    assert!(f.message.contains("not drawn and wired"), "{}", f.message);
    assert!(f.fixes.is_empty());
    assert_eq!(r.score_of(Subject::Device(1)).unwrap().points, 30);
    // Built in, or stated: nothing to find.
    i.devices.truncate(1);
    i.devices[0].filter = FilterState::Built;
    assert_eq!(analyse(&i).of_rule("EMC-07").count(), 0);
}

#[test]
fn painted_plate_and_close_sensitive_device() {
    let mut i = input(vec![], vec![]);
    i.devices = vec![
        dev(1, "-T1", Role::Drive, (0.0, 0.0, 100.0, 200.0)),
        dev(2, "-A1", Role::Sensitive, (150.0, 0.0, 100.0, 100.0)),
    ];
    i.devices[0].filter = FilterState::Built;
    // 50 mm gap against 100 mm: flagged; a plate with no stated finish is not.
    let r = analyse(&i);
    assert_eq!(r.of_rule("EMC-17").count(), 1);
    assert_eq!(r.of_rule("EMC-11").count(), 0);
    assert_eq!(
        r.rules.iter().find(|s| s.rule == "EMC-11").unwrap().status,
        Status::NotEvaluated
    );
    i.plates[0].finish = Some(Finish::Painted);
    let r = analyse(&i);
    assert_eq!(r.of_rule("EMC-11").count(), 1);
    assert_eq!(
        r.rules.iter().find(|s| s.rule == "EMC-11").unwrap().status,
        Status::Finding
    );
    assert_eq!(r.score_of(Subject::Plate(1)).unwrap().points, 20);
    i.plates[0].finish = Some(Finish::Conductive);
    assert_eq!(analyse(&i).of_rule("EMC-11").count(), 0);
}

#[test]
fn an_unshielded_signal_leaving_the_cabinet_is_flagged() {
    let mut a = run(1, EmcClass::Fieldbus, &[], &[]);
    a.leaves_cabinet = true;
    a.cable = Some(2);
    let r = analyse(&input(vec![a.clone()], vec![]));
    assert_eq!(
        r.of_rule("EMC-14").next().unwrap().fixes,
        vec![Fix::AddShield { cable: 2 }]
    );
    a.shield = Some(full());
    assert_eq!(
        analyse(&input(vec![a], vec![])).of_rule("EMC-14").count(),
        0
    );
}

#[test]
fn scores_cap_at_100_and_nets_take_the_worst_run() {
    let m = motor(1, &[(0.0, 0.0), (1000.0, 0.0)], &[]);
    let mut runs = vec![m];
    for k in 0..5u64 {
        runs.push(run(
            10 + k,
            EmcClass::Analog,
            &[
                (0.0, 10.0 * (k + 1) as f64),
                (1000.0, 10.0 * (k + 1) as f64),
            ],
            &[],
        ));
    }
    let r = analyse(&input(runs, vec![]));
    let motor = r.score_of(Subject::Run(1)).unwrap();
    assert!(motor.points <= 100);
    assert!(motor.points > 0);
    let net1 = r.nets.iter().find(|n| n.0 == 1).unwrap();
    assert_eq!(net1.1.points, motor.points);
    // A run with nothing against it reads "No findings".
    let q = analyse(&input(vec![run(1, EmcClass::Control, &[], &[])], vec![]));
    assert_eq!(q.score_of(Subject::Run(1)).unwrap().band, Band::None);
}

#[test]
fn the_catalogue_has_unique_ids_and_every_rule_reports_a_status() {
    let ids: std::collections::BTreeSet<_> = RULES.iter().map(|r| r.id).collect();
    assert_eq!(ids.len(), RULES.len());
    let r = analyse(&input(vec![], vec![]));
    for rule in RULES {
        let s = r.rules.iter().find(|s| s.rule == rule.id);
        assert!(s.is_some(), "{} has no status", rule.id);
    }
    assert!(NOT_CHECKED.iter().any(|t| t.contains("Compliance")));
}

#[test]
fn the_picture_carries_ribbons_loops_zones_and_the_wording_rule() {
    let d = duct(7, (0.0, 50.0), (600.0, 50.0), 60.0);
    let m = motor(1, &[(0.0, 50.0), (600.0, 50.0)], &[7]);
    let a = run(2, EmcClass::Analog, &[(0.0, 50.0), (600.0, 50.0)], &[7]);
    let mut i = input(vec![m, a], vec![d]);
    i.devices = vec![dev(1, "-T1", Role::Drive, (0.0, 0.0, 100.0, 200.0))];
    let report = analyse(&i);
    let pic = picture(&i, &report);
    assert_eq!(pic.note, "Design aid, not a test result.");
    let pair = pic.pairs.iter().find(|p| p.rule == "EMC-01").unwrap();
    assert_eq!((pair.a, pair.b), (2, 1));
    assert_eq!(pair.ribbons.len(), 1);
    assert_eq!(pair.ribbons[0].a, ((0.0, 50.0), (600.0, 50.0)));
    assert_eq!(pair.ribbons[0].length_mm, 600.0);
    assert_eq!(pic.runs.iter().find(|r| r.id == 2).unwrap().score, 72);
    assert_eq!(pic.zones.len(), 1);
    assert!(pic.assumptions.iter().all(|a| !a.user_set));
    assert!(pic.assumptions.iter().any(|a| {
        a.name.starts_with("Distance counted across a duct divider")
            && a.value == "50 mm"
            && a.origin() == "fixed in the program"
    }));
    assert!(
        pic.assumptions
            .iter()
            .any(|a| a.property == "emc.pigtail_max_mm" && a.origin() == "program default")
    );
    assert!(pic.not_checked.iter().any(|t| t.contains("Compliance")));
    // The estimate carries its band.
    let hot = pic.hotspots.iter().find(|h| h.rule == "EMC-01").unwrap();
    assert_eq!(hot.band_hz, Some((0.0, 30.0e6)));
    assert!(hot.source.contains("not verified"));
    assert!(RULES.iter().all(|r| r.verify));
}

#[test]
fn a_loop_finding_carries_its_polygon_and_no_estimate_is_given_above_the_band() {
    let go = [(0.0, 0.0), (200.0, 0.0)];
    let back = [(0.0, 100.0), (200.0, 100.0)];
    let a = run(1, EmcClass::Analog, &go, &[]);
    let mut b = run(2, EmcClass::Analog, &back, &[]);
    b.from = Some(2);
    b.to = Some(1);
    let i = input(vec![a, b], vec![]);
    let report = analyse(&i);
    let pic = picture(&i, &report);
    assert_eq!(pic.loops.len(), 1);
    assert!((pic.loops[0].area_cm2 - 200.0).abs() < 1e-9);
    // 100 MHz is above the band: no pigtail number at all.
    let mut c = run(3, EmcClass::Analog, &[], &[]);
    c.cable = Some(9);
    c.shield = Some(Shield {
        a: Termination::Pigtail(80.0),
        b: Termination::Full360,
    });
    let mut j = input(vec![c], vec![]);
    assert_eq!(analyse(&j).of_rule("EMC-05").count(), 1);
    j.params.frequency_hz = 100.0e6;
    let r = analyse(&j);
    assert_eq!(r.of_rule("EMC-05").count(), 0);
    assert_eq!(
        r.rules.iter().find(|s| s.rule == "EMC-05").unwrap().status,
        Status::NotEvaluated
    );
}

#[test]
fn not_checked_names_every_catalogue_rule_that_is_not_built() {
    let text = NOT_CHECKED.join(" ");
    for n in 1..=18 {
        let id = format!("EMC-{n:02}");
        let built = novo_emc::RULES.iter().any(|r| r.id == id);
        assert_eq!(
            text.contains(&id),
            !built,
            "{id}: built rules must not be listed as not built, and the others must be"
        );
    }
}

#[test]
fn bonds_follow_stated_finish_and_bonding() {
    use novo_emc::picture::BondQuality::{Bad, Good, Weak};
    let mut i = input(vec![], vec![]);
    let mut drive = dev(1, "-U1", Role::Drive, (100.0, 50.0, 80.0, 200.0));
    let mut filter = dev(2, "-Z1", Role::Filter, (10.0, 50.0, 60.0, 120.0));
    let other = dev(3, "-K1", Role::Noisy, (300.0, 50.0, 40.0, 40.0));
    // Nothing stated about the plate or the case: no bond is invented.
    i.plates[0].finish = None;
    i.devices = vec![drive.clone(), filter.clone(), other.clone()];
    let none = report_picture(&i);
    assert!(none.bonds.is_empty());

    // Bare plate: good for both; only drives and filters get a bond.
    i.plates[0].finish = Some(Finish::Conductive);
    i.devices = vec![drive.clone(), filter.clone(), other.clone()];
    let p = report_picture(&i);
    assert_eq!(p.bonds.len(), 2);
    assert!(p.bonds.iter().all(|b| b.quality == Good));
    // The outline is the mounting rectangle, closed.
    let b = &p.bonds[0];
    assert_eq!(b.outline.first(), b.outline.last());
    assert_eq!(b.outline[2], (180.0, 250.0));

    // Painted plate: weak, and the same fact EMC-11 reports.
    i.plates[0].finish = Some(Finish::Painted);
    let p = report_picture(&i);
    assert!(p.bonds.iter().all(|b| b.quality == Weak));
    assert!(p.bonds[0].reason.contains("painted"));

    // Stated as not bonded beats the finish; stated bonded on an unknown
    // finish is good.
    i.plates[0].finish = None;
    drive.bonded = Some(false);
    filter.bonded = Some(true);
    i.devices = vec![drive, filter, other];
    let p = report_picture(&i);
    assert_eq!(p.bonds[0].quality, Bad);
    assert_eq!(p.bonds[1].quality, Good);
}

#[test]
fn zones_carry_the_stated_height() {
    let mut i = input(vec![], vec![]);
    let mut d = dev(1, "-U1", Role::Drive, (0.0, 0.0, 80.0, 200.0));
    d.height_mm = Some(175.0);
    i.devices = vec![d, dev(2, "-Z1", Role::Filter, (100.0, 0.0, 60.0, 100.0))];
    let p = report_picture(&i);
    assert_eq!(p.zones[0].height_mm, Some(175.0));
    assert_eq!(p.zones[1].height_mm, None);
}

fn report_picture(i: &Input) -> novo_emc::Picture {
    novo_emc::picture(i, &novo_emc::analyse(i))
}

#[test]
fn door_devices_and_hinge_crossings_are_flagged_with_guidance() {
    // A pushbutton (-S1) and a drive keypad module (-T9) on the door. Runs 1
    // (motor) and 2 (analog, unshielded) both go from the plate (device 3) to a
    // door device, so they share the hinge.
    let mut i = input(vec![], vec![]);
    let door = |id, tag: &str, role| {
        let mut d = dev(id, tag, role, (0.0, 0.0, 0.0, 0.0));
        d.rect = None;
        d.on_door = true;
        d
    };
    i.devices = vec![
        door(1, "-S1", Role::Other),
        door(2, "-T9", Role::Drive),
        dev(3, "-A1", Role::Sensitive, (400.0, 0.0, 60.0, 80.0)),
    ];
    let mut m = run(10, EmcClass::Motor, &[], &[]);
    (m.from, m.to) = (Some(3), Some(1));
    let mut a = run(11, EmcClass::Analog, &[], &[]);
    (a.from, a.to) = (Some(3), Some(1));
    i.runs = vec![m, a];
    let r = analyse(&i);
    let f: Vec<_> = r.of_rule("EMC-12").collect();
    // The strap is not stated: an info with the fix; the drive on the door; the
    // two classes in one hinge loop; the unshielded analog wire.
    assert_eq!(
        f.len(),
        4,
        "{:#?}",
        f.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert!(
        f.iter()
            .any(|f| f.fixes == vec![Fix::BondDoor { plate: 1 }] && f.severity == Severity::Info)
    );
    assert!(
        f.iter()
            .any(|f| f.message.contains("-T9") && f.severity == Severity::Warning)
    );
    assert!(f.iter().any(|f| f.message.contains("hinge loop")));
    assert!(f.iter().any(|f| f.message.contains("without a shield")));
    // A door device has no spot on the plate: EMC-17 does not compare it.
    assert_eq!(r.of_rule("EMC-17").count(), 0);
    // Stated as not bonded, the strap finding is a warning.
    i.plates[0].door_bonded = Some(false);
    assert!(analyse(&i).of_rule("EMC-12").any(|f| f.severity == Severity::Warning
        && f.fixes == vec![Fix::BondDoor { plate: 1 }]));
    // Bonded: no strap finding.
    i.plates[0].door_bonded = Some(true);
    assert!(
        !analyse(&i)
            .of_rule("EMC-12")
            .any(|f| f.fixes.contains(&Fix::BondDoor { plate: 1 }))
    );
    // Nothing on the door: the rule is not applicable.
    i.devices.retain(|d| !d.on_door);
    let r = analyse(&i);
    assert_eq!(r.of_rule("EMC-12").count(), 0);
}

#[test]
fn each_hinge_loop_is_judged_by_its_own_wires_and_by_the_gap_to_the_next() {
    let mut i = input(vec![], vec![]);
    let mut door = dev(1, "-S1", Role::Other, (0.0, 0.0, 0.0, 0.0));
    door.rect = None;
    door.on_door = true;
    i.devices = vec![
        door,
        dev(3, "-A1", Role::Sensitive, (400.0, 0.0, 60.0, 80.0)),
    ];
    i.plates[0].door_bonded = Some(true);
    let mut m = run(10, EmcClass::Motor, &[], &[]);
    (m.from, m.to) = (Some(3), Some(1));
    let mut s = run(11, EmcClass::Safety, &[], &[]);
    (s.from, s.to) = (Some(3), Some(1));
    i.runs = vec![m, s];
    let need = i.params.distance_mm(EmcClass::Motor, EmcClass::Safety);
    let a_loop = |name: &str, x: f64, door_x: f64, wires: Vec<u64>| novo_emc::input::HingeLoop {
        plate: 1,
        name: name.to_owned(),
        at_plate: (x, 0.0),
        at_door: (door_x, 0.0),
        dia_mm: 40.0,
        wires,
    };
    let hinge = |i: &Input| -> Vec<(String, Vec<Fix>)> {
        analyse(i)
            .of_rule("EMC-12")
            .filter(|f| !f.message.contains("shield"))
            .filter(|f| f.message.contains("hinge"))
            .map(|f| (f.message.clone(), f.fixes.clone()))
            .collect()
    };
    let add = vec![Fix::AddHingeLoop {
        plate: 1,
        class: EmcClass::Safety,
    }];

    // One mixed loop warns, and offers a loop of its own to the class more easily disturbed.
    i.loops = vec![a_loop("door", 0.0, 0.0, vec![10, 11])];
    let f = hinge(&i);
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].0.contains("Add a second hinge loop"), "{}", f[0].0);
    assert_eq!(f[0].1, add);

    // A loop each, the planning distance apart at both ends: nothing to say.
    let far = 40.0 + need;
    i.loops = vec![
        a_loop("door", 0.0, 0.0, vec![10]),
        a_loop("loop-safety", far, far, vec![11]),
    ];
    assert_eq!(hinge(&i), Vec::new());

    // Lying against each other at either end, they warn again.
    for (plate_x, door_x) in [(far - 1.0, far), (far, far - 1.0), (40.0, far)] {
        i.loops[1] = a_loop("loop-safety", plate_x, door_x, vec![11]);
        let f = hinge(&i);
        assert_eq!(f.len(), 1, "{plate_x} {door_x}: {f:#?}");
        assert!(f[0].0.contains("mm apart"), "{}", f[0].0);
    }

    // A second loop does not excuse the one that is still mixed.
    i.loops = vec![
        a_loop("door", 0.0, 0.0, vec![10, 11]),
        a_loop("loop-safety", far, far, vec![]),
    ];
    assert_eq!(hinge(&i).len(), 1);
}

#[test]
fn wires_that_stay_on_the_door_or_have_no_device_end_do_not_cross_the_hinge() {
    let mut i = input(vec![], vec![]);
    let door = |id, tag: &str, role| {
        let mut d = dev(id, tag, role, (0.0, 0.0, 0.0, 0.0));
        d.rect = None;
        d.on_door = true;
        d
    };
    i.devices = vec![
        door(1, "-S1", Role::Other),
        door(2, "-H1", Role::Other),
        dev(3, "-A1", Role::Sensitive, (400.0, 0.0, 60.0, 80.0)),
    ];
    i.plates[0].door_bonded = Some(true);
    // Door to door: a motor-class and an unshielded analog wire.
    let mut m = run(10, EmcClass::Motor, &[], &[]);
    (m.from, m.to) = (Some(1), Some(2));
    let mut a = run(11, EmcClass::Analog, &[], &[]);
    (a.from, a.to) = (Some(2), Some(1));
    // One end without a device: not counted either.
    let mut n = run(12, EmcClass::Analog, &[], &[]);
    (n.from, n.to) = (Some(1), None);
    i.runs = vec![m, a, n];
    let r = analyse(&i);
    assert!(
        !r.of_rule("EMC-12").any(|f| f.message.contains("hinge")),
        "{:#?}",
        r.of_rule("EMC-12").map(|f| &f.message).collect::<Vec<_>>()
    );
    // The same wires from the plate device do cross it.
    i.runs[1].from = Some(3);
    assert!(
        analyse(&i)
            .of_rule("EMC-12")
            .any(|f| f.message.contains("without a shield"))
    );
}

// ---- computed inductance and capacitance (hand-checked) ----------------------

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1e-12), "{a} vs {b}");
}

#[test]
fn round_wire_inductance_matches_the_textbook_formula() {
    // l = 100 mm, d = 2 mm: 2e-7 * 0.1 * (ln(200) - 1) = 2e-8 * 4.29832 = 85.97 nH.
    near(geometry::round_wire_nh(100.0, 2.0), 85.966, 1e-4);
    assert_eq!(geometry::round_wire_nh(0.0, 2.0), 0.0);
}

#[test]
fn a_strap_is_far_below_a_round_wire_of_the_same_length() {
    // 100 x 20 x 0.5 mm: w + t = 20.5; ln(200 / 20.5) = 2.27780;
    // 0.2 * 100 * (2.27780 + 0.5005 + 20.5 / 300) = 20 * 2.84663 = 56.93 nH.
    let s = geometry::strap_nh(100.0, 20.0, 0.5);
    near(s, 56.93, 2e-3);
    assert!(s < 0.7 * geometry::round_wire_nh(100.0, 2.0));
    // Wider is lower.
    assert!(geometry::strap_nh(100.0, 40.0, 0.5) < s);
}

#[test]
fn wire_over_plane_loop_inductance_is_acosh() {
    // h = 15 mm, d = 3 mm, r = 1.5: acosh(10) = 2.99322; 2e-7 * 2.99322 = 598.6 nH/m.
    near(geometry::loop_over_plane_nh_per_m(15.0, 3.0), 598.64, 1e-4);
    near(geometry::loop_over_plane_nh(500.0, 15.0, 3.0), 299.32, 1e-4);
}

#[test]
fn capacitance_closed_forms_hit_their_exact_points() {
    let two_pi_eps0 = 55.6325; // pF/m
    // Coax with D/d = e and eps_r 1: exactly 2 pi eps0.
    near(
        geometry::coax_pf_per_m(std::f64::consts::E, 1.0),
        two_pi_eps0,
        1e-4,
    );
    // Wire over a plane with h/r = cosh(1): acosh = 1, so 2 pi eps0 again.
    let r = 1.0;
    let h = 1.0_f64.cosh() * r;
    near(
        geometry::wire_over_plane_pf_per_m(h, 2.0 * r),
        two_pi_eps0,
        1e-4,
    );
    // Two wires with d / (2 r) = cosh(1): pi eps0.
    near(
        geometry::two_wire_pf_per_m(2.0 * r * 1.0_f64.cosh(), 2.0 * r, 1.0),
        two_pi_eps0 / 2.0,
        1e-4,
    );
    // PVC-ish cable: D/d 2.2, eps 3: 1.6690e-10 / 0.78846 = 211.7 pF/m.
    near(geometry::coax_pf_per_m(2.2, 3.0), 211.68, 1e-3);
}

#[test]
fn leakage_and_charging_current_follow_ohms_law_for_a_capacitor() {
    // 1 nF at 230 V, 50 Hz: 2 pi 50 * 1e-9 * 230 = 72.26 uA.
    near(geometry::leakage_ma(1000.0, 230.0, 50.0), 0.07226, 1e-3);
    // 1 nF and 1 kV/us: C dV/dt = 1e-9 * 1e9 = 1 A.
    near(geometry::charging_current_a(1000.0, 1.0), 1.0, 1e-9);
}

fn motor_cable_input(len_m: Option<f64>, maker: Option<f64>) -> Input {
    let mut runs = Vec::new();
    for id in 1..=3 {
        let mut r = motor(id, &[], &[]);
        r.cable = Some(100);
        runs.push(r);
    }
    let mut i = input(runs, vec![]);
    i.cables.push(CableData {
        id: 100,
        tag: "-W1".into(),
        length_m: len_m,
        core_shield_pf_per_m: maker,
    });
    i
}

#[test]
fn motor_cable_leakage_uses_the_formula_without_maker_data() {
    // 50 m, 3 cores, 211.68 pF/m: 31.75 nF; 2 pi 50 * 31.75e-9 * 230 = 2.294 mA.
    let r = analyse(&motor_cable_input(Some(50.0), None));
    let f = r.of_rule("EMC-21").next().expect("a finding");
    assert_eq!(f.severity, Severity::Info);
    assert!(f.message.contains("2.3 mA"), "{}", f.message);
    assert!(
        f.metrics
            .iter()
            .any(|m| m.value.starts_with("31.75 nF") || m.value.starts_with("31.76 nF")),
        "{:?}",
        f.metrics
    );
    assert!(
        f.metrics
            .iter()
            .any(|m| m.label.starts_with("Charging") && m.value.starts_with("31.8 A"))
    );
}

#[test]
fn motor_cable_leakage_uses_maker_data_and_warns_over_15_ma() {
    // 1000 pF/m * 100 m * 3 = 300 nF; 2 pi 50 * 300e-9 * 230 = 21.68 mA.
    let r = analyse(&motor_cable_input(Some(100.0), Some(1000.0)));
    let f = r.of_rule("EMC-21").next().unwrap();
    assert_eq!(f.severity, Severity::Warning);
    assert!(f.message.contains("21.7 mA"), "{}", f.message);
    assert!(f.message.contains("maker data"));
}

#[test]
fn motor_cable_without_a_length_gives_no_number() {
    let r = analyse(&motor_cable_input(None, None));
    assert_eq!(r.of_rule("EMC-21").count(), 0);
    let s = r.rules.iter().find(|s| s.rule == "EMC-21").unwrap();
    assert_eq!(s.status, Status::NotEvaluated);
}

fn with_shell(inside: Result<(f64, f64, f64), String>) -> Input {
    let mut i = input(vec![], vec![]);
    i.plates[0].shell = Some(novo_emc::Shell {
        article: "T-1".into(),
        inside,
        source: "catalogue",
        notice: Some(novo_layout::spec::ESTIMATE_NOTICE),
    });
    i.devices = vec![dev(1, "-T1", Role::Drive, (0.0, 0.0, 100.0, 200.0))];
    i
}

#[test]
fn the_lowest_cavity_resonance_follows_the_inside_size() {
    // 1.0 x 0.8 m: c/2 * sqrt(1 + 1.5625) = 239.9 MHz (closed form).
    let f = novo_emc::rules::lowest_cavity_hz((1000.0, 800.0, 300.0));
    assert!((f / 1.0e6 - 239.9).abs() < 0.1, "{f}");
    // The depth only matters when it is one of the two longest sides.
    assert_eq!(f, novo_emc::rules::lowest_cavity_hz((300.0, 1000.0, 800.0)));

    // Changing the enclosure changes the result: a big box is flagged, a
    // small one resonates above the limit and is quiet.
    let big = analyse(&with_shell(Ok((1000.0, 800.0, 300.0))));
    let f21 = big.of_rule("EMC-22").next().unwrap();
    assert!(f21.message.contains("240 MHz") && f21.message.contains("catalogue"));
    let small = analyse(&with_shell(Ok((400.0, 300.0, 200.0))));
    assert_eq!(small.of_rule("EMC-22").count(), 0);
}

#[test]
fn a_chosen_enclosure_without_a_size_is_flagged_not_guessed() {
    let r = analyse(&with_shell(Err(
        "The enclosure has no wall thickness.".into()
    )));
    let f = r.of_rule("EMC-22").next().unwrap();
    assert_eq!(f.severity, novo_emc::Severity::Warning);
    assert!(f.message.contains("no wall thickness"));
    // No enclosure record, no finding, rule not applicable.
    let none = analyse(&input(vec![], vec![]));
    assert_eq!(none.of_rule("EMC-22").count(), 0);
}

#[test]
fn the_estimate_notice_ends_the_shell_message_only_while_the_record_is_an_estimate() {
    let est = analyse(&with_shell(Ok((1000.0, 800.0, 300.0))));
    assert!(
        est.of_rule("EMC-22")
            .next()
            .unwrap()
            .message
            .ends_with(novo_layout::spec::ESTIMATE_NOTICE)
    );
    let mut i = with_shell(Ok((1000.0, 800.0, 300.0)));
    i.plates[0].shell.as_mut().unwrap().notice = None;
    let measured = analyse(&i);
    assert!(
        !measured
            .of_rule("EMC-22")
            .next()
            .unwrap()
            .message
            .contains("Estimate from catalogue data")
    );
}
