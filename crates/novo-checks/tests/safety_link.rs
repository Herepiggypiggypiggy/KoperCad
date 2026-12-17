//! Safety functions proposed from the drawing: devices around a safety relay.

use novo_checks::safety::{Role, rate};
use novo_checks::safety_link::{missing, propose};
use novo_core::*;

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

fn sym(tx: &mut Tx<'_>, page: PageId, key: &str, x: f64, pins: &[&str], d: DeviceId) -> SymbolId {
    let pins = pins
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
        .collect();
    tx.place_symbol(
        page,
        key,
        Placement::at(Point::new(x, 0.0)),
        pins,
        SymbolRole::Device {
            device: d,
            main: true,
        },
    )
    .unwrap()
}

fn wire(tx: &mut Tx<'_>, a: (SymbolId, u16), b: (SymbolId, u16)) {
    tx.connect(Endpoint::pin(a.0, a.1), Endpoint::pin(b.0, b.1))
        .unwrap();
}

/// Relay -K10 with two e-stops on the two channels, two contactors behind
/// outputs 13 and 23, and the break contacts of both in the reset path.
fn project(feedback: bool, second_contactor: bool) -> Project {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let k10 = tx.add_device(tag("-K10"), "Safety relay")?;
            let s1 = tx.add_device(tag("-S1"), "E-stop")?;
            let s2 = tx.add_device(tag("-S2"), "E-stop")?;
            let k1 = tx.add_device(tag("-K1"), "")?;
            let k2 = tx.add_device(tag("-K2"), "")?;
            let pins = [
                "A1", "A2", "S11", "S12", "S21", "S22", "S34", "13", "14", "23", "24",
            ];
            let r = sym(tx, page, "iec/safety/relay", 0.0, &pins, k10);
            let a = sym(
                tx,
                page,
                "iec/operators/emergency_stop",
                100.0,
                &["1", "2"],
                s1,
            );
            let b = sym(
                tx,
                page,
                "iec/operators/emergency_stop",
                200.0,
                &["1", "2"],
                s2,
            );
            wire(tx, (r, 2), (a, 0));
            wire(tx, (r, 3), (a, 1));
            wire(tx, (r, 4), (b, 0));
            wire(tx, (r, 5), (b, 1));
            let c1 = sym(tx, page, "iec/coils/contactor", 300.0, &["A1", "A2"], k1);
            wire(tx, (r, 7), (c1, 0));
            if second_contactor {
                let c2 = sym(tx, page, "iec/coils/contactor", 400.0, &["A1", "A2"], k2);
                wire(tx, (r, 9), (c2, 0));
            }
            if feedback {
                let n1 = sym(tx, page, "iec/contacts/nc", 500.0, &["11", "12"], k1);
                wire(tx, (r, 6), (n1, 0));
                if second_contactor {
                    let n2 = sym(tx, page, "iec/contacts/nc", 600.0, &["11", "12"], k2);
                    wire(tx, (n1, 1), (n2, 0));
                }
            }
            Ok(())
        })
        .unwrap();
    project
}

#[test]
fn a_two_channel_estop_with_two_monitored_contactors_is_found() {
    let p = project(true, true);
    let found = propose(&p);
    assert_eq!(found.len(), 1);
    let f = &found[0].function;
    assert_eq!(found[0].relay, "-K10");
    assert_eq!(f.kind, "estop");
    let by = |r: Role| f.blocks.iter().find(|b| b.role == r).unwrap();
    let dev = |l: &[novo_checks::safety::PartRef]| -> Vec<String> {
        l.iter().filter_map(|x| x.device.clone()).collect()
    };
    assert_eq!(dev(&by(Role::Sensor).channel1), ["-S1"]);
    assert_eq!(dev(&by(Role::Sensor).channel2), ["-S2"]);
    assert_eq!(by(Role::Sensor).category, "3");
    assert_eq!(dev(&by(Role::Logic).channel1), ["-K10"]);
    assert_eq!(dev(&by(Role::Actuator).channel1), ["-K1"]);
    assert_eq!(dev(&by(Role::Actuator).channel2), ["-K2"]);
    assert_eq!(by(Role::Actuator).dc_percent, 99.0);
    assert_eq!(by(Role::Actuator).category, "4");
    // Without B10d on the devices the rating says what is missing.
    assert!(
        rate(&p, f)
            .blocks
            .iter()
            .any(|b| b.binding.iter().any(|t| t.contains("no B10d")))
    );
}

#[test]
fn without_feedback_the_output_has_no_diagnostics() {
    let found = propose(&project(false, true));
    let out = &found[0].function.blocks[2];
    assert_eq!(out.dc_percent, 0.0);
    assert_eq!(out.category, "3");
    assert!(found[0].notes.iter().any(|n| n.contains("break contact")));
}

#[test]
fn one_contactor_is_one_channel_and_said_so() {
    let found = propose(&project(true, false));
    let out = &found[0].function.blocks[2];
    assert!(out.channel2.is_empty());
    assert_eq!(out.category, "1");
    assert!(found[0].notes.iter().any(|n| n.contains("One output")));
}

#[test]
fn a_function_already_bound_to_the_relay_is_not_proposed_again() {
    let p = project(true, true);
    let found = propose(&p);
    assert_eq!(missing(&p, &[]).len(), 1);
    assert!(missing(&p, &[found[0].function.clone()]).is_empty());
}

#[test]
fn a_project_without_a_safety_relay_proposes_nothing() {
    assert!(propose(&Project::default()).is_empty());
}

#[test]
fn caps_say_what_limits_the_level() {
    use novo_checks::safety::{FaultExclusion, SafetyFunction};
    use novo_safety::PerformanceLevel;
    let mut f = SafetyFunction::new("Door");
    f.kind = "protective".into();
    f.fault_exclusions.push(FaultExclusion {
        what: "contact fails to open".into(),
        reason: String::new(),
    });
    f.series_devices = 3;
    f.feedback = Some(false);
    let (cap, why) = f.limits();
    assert_eq!(cap, Some(PerformanceLevel::D));
    assert_eq!(why.len(), 4, "{why:?}");
    assert!(why.iter().any(|t| t.contains("no reason")));
    // An e-stop may exclude the contact failure.
    f.kind = "estop".into();
    f.series_devices = 0;
    f.fault_exclusions[0].reason = "direct opening contacts".into();
    f.feedback = None;
    assert_eq!(f.limits(), (None, Vec::new()));
}

#[test]
fn locking_unit_and_mirror_contacts_limit_the_claim() {
    use novo_checks::safety::SafetyFunction;
    use novo_safety::PerformanceLevel;
    let mut f = SafetyFunction::new("Door with lock");
    f.single_locking_unit = true;
    f.feedback = Some(true);
    f.mirror_contacts = Some(false);
    let (cap, why) = f.limits();
    assert_eq!(cap, Some(PerformanceLevel::D));
    assert!(why.iter().any(|t| t.contains("locking monitor")));
    assert!(why.iter().any(|t| t.contains("not mirror")));
    f.single_locking_unit = false;
    f.mirror_contacts = Some(true);
    assert_eq!(f.limits(), (None, Vec::new()));
}

#[test]
fn a_cascaded_relay_and_a_plc_input_on_a_safety_contact_are_said() {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let k10 = tx.add_device(tag("-K10"), "")?;
            let k11 = tx.add_device(tag("-K11"), "")?;
            let a1 = tx.add_device(tag("-A1"), "")?;
            let k1 = tx.add_device(tag("-K1"), "")?;
            let pins = ["A1", "A2", "S11", "S12", "S21", "S22", "S34", "13", "14"];
            let r10 = sym(tx, page, "iec/safety/relay", 0.0, &pins, k10);
            let r11 = sym(tx, page, "iec/safety/relay", 200.0, &["13", "14"], k11);
            wire(tx, (r10, 2), (r11, 0));
            let c = sym(tx, page, "iec/coils/contactor", 300.0, &["A1", "A2"], k1);
            wire(tx, (r10, 7), (c, 0));
            let di = sym(tx, page, "iec/plc/di", 400.0, &["1", "2"], a1);
            wire(tx, (r10, 7), (di, 0));
            Ok(())
        })
        .unwrap();
    let found = propose(&project);
    let k10 = found.iter().find(|p| p.relay == "-K10").unwrap();
    assert!(
        k10.notes.iter().any(|n| n.contains("cascaded")),
        "{:?}",
        k10.notes
    );
    assert!(
        k10.notes.iter().any(|n| n.contains("standard PLC input")),
        "{:?}",
        k10.notes
    );
}

#[test]
fn relay_data_sets_the_input_coverage_and_the_fuse_note() {
    let mut p = project(true, true);
    let k10 = p
        .devices()
        .find(|d| d.tag.to_string() == "-K10")
        .unwrap()
        .id;
    p.transact("relay data", |tx| {
        tx.set_property(k10, "dc_input_percent", Some(Value::Float(99.0)))?;
        tx.set_property(k10, "max_fuse_a", Some(Value::Float(6.0)))?;
        Ok(())
    })
    .unwrap();
    let found = propose(&p);
    assert_eq!(found[0].function.blocks[0].dc_percent, 99.0);
    assert!(
        found[0]
            .notes
            .iter()
            .any(|n| n.contains("from the data of -K10"))
    );
    assert!(
        found[0]
            .notes
            .iter()
            .any(|n| n.contains("No fuse or breaker"))
    );
}

#[test]
fn a_failsafe_plc_with_two_inputs_and_monitored_contactors_is_found() {
    use novo_checks::safety_link::propose_plc;
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let f = tx.add_device(tag("-A1"), "F-DI")?;
            let q = tx.add_device(tag("-A2"), "F-DO")?;
            let s1 = tx.add_device(tag("-S1"), "")?;
            let s2 = tx.add_device(tag("-S2"), "")?;
            let k1 = tx.add_device(tag("-K1"), "")?;
            let k2 = tx.add_device(tag("-K2"), "")?;
            let rd = tx.add_device(tag("-A3"), "standard DI")?;
            tx.set_property(f, "failsafe", Some(Value::Bool(true)))?;
            tx.set_property(q, "failsafe", Some(Value::Bool(true)))?;
            let di1 = sym(tx, page, "iec/plc/digital_input", 0.0, &["1"], f);
            let di2 = sym(tx, page, "iec/plc/digital_input", 20.0, &["1"], f);
            let a = sym(
                tx,
                page,
                "iec/operators/emergency_stop",
                100.0,
                &["1", "2"],
                s1,
            );
            let b = sym(
                tx,
                page,
                "iec/operators/emergency_stop",
                200.0,
                &["1", "2"],
                s2,
            );
            wire(tx, (di1, 0), (a, 0));
            wire(tx, (di2, 0), (b, 0));
            let do1 = sym(tx, page, "iec/plc/digital_output", 300.0, &["1"], q);
            let do2 = sym(tx, page, "iec/plc/digital_output", 320.0, &["1"], q);
            let c1 = sym(tx, page, "iec/coils/contactor", 400.0, &["A1", "A2"], k1);
            let c2 = sym(tx, page, "iec/coils/contactor", 500.0, &["A1", "A2"], k2);
            wire(tx, (do1, 0), (c1, 0));
            wire(tx, (do2, 0), (c2, 0));
            let r = sym(tx, page, "iec/plc/digital_input", 600.0, &["1"], rd);
            let n1 = sym(tx, page, "iec/contacts/nc", 700.0, &["21", "22"], k1);
            let n2 = sym(tx, page, "iec/contacts/nc", 800.0, &["21", "22"], k2);
            wire(tx, (r, 0), (n1, 0));
            wire(tx, (n1, 1), (n2, 0));
            Ok(())
        })
        .unwrap();
    let found = propose_plc(&project);
    assert_eq!(found.len(), 1);
    let f = &found[0].function;
    assert_eq!(f.kind, "estop");
    assert_eq!(f.blocks[0].channel1[0].device.as_deref(), Some("-S1"));
    assert_eq!(f.blocks[0].channel2[0].device.as_deref(), Some("-S2"));
    assert_eq!(f.blocks[2].category, "4");
    assert_eq!(f.feedback, Some(true));
}
